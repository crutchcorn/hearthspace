use serde_json::{Value, json};
use std::sync::LazyLock;

const DATA: &str = include_str!("../../../../assets/autoeq/profiles.tsv");
pub(super) const BANDS: [(&str, u32); 5] = [
    ("60 Hz", 60),
    ("250 Hz", 250),
    ("1 kHz", 1000),
    ("4 kHz", 4000),
    ("12 kHz", 12000),
];
pub(super) const PRESETS: [(&str, [i8; 5]); 4] = [
    ("Flat", [0; 5]),
    ("Bass boost", [4, 2, 0, 0, 0]),
    ("Vocal clarity", [-2, -1, 2, 2, 0]),
    ("Treble boost", [0, 0, 0, 1, 3]),
];

pub(super) struct Profile {
    pub name: &'static str,
    pub source: &'static str,
    search: String,
    preamp: f64,
    filters: &'static str,
}

static PROFILES: LazyLock<Vec<Profile>> = LazyLock::new(|| {
    DATA.lines()
        .map(|row| {
            let mut columns = row.splitn(4, '\t');
            let name = columns.next().unwrap();
            Profile {
                name,
                search: normalize(name),
                source: columns.next().unwrap(),
                preamp: columns.next().unwrap().parse().unwrap(),
                filters: columns.next().unwrap(),
            }
        })
        .collect()
});

fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn matches(query: &str) -> impl Iterator<Item = &'static Profile> {
    let words = query
        .split_whitespace()
        .map(normalize)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    PROFILES
        .iter()
        .filter(move |p| !words.is_empty() && words.iter().all(|word| p.search.contains(word)))
}

#[derive(Default, Clone, Debug, PartialEq)]
pub(super) struct Curve {
    pub model: Option<String>,
    pub gains: [i8; 5],
}

impl Curve {
    pub fn profile(&self) -> Option<&'static Profile> {
        let name = self.model.as_deref()?;
        PROFILES.iter().find(|p| p.name == name)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.model.is_some() && self.profile().is_none() {
            return Err("Choose a known headphone model.".into());
        }
        if self.gains.iter().any(|g| !(-6..=6).contains(g)) {
            return Err("Invalid tone adjustment.".into());
        }
        Ok(())
    }

    pub fn graph(&self) -> Value {
        let profile = self.profile();
        // Each peaking filter can contribute at most its positive gain.
        let headroom: f64 = self.gains.iter().map(|&g| f64::from(g.max(0))).sum();
        let db = profile.map_or(0., |p| p.preamp) - headroom;
        let mut nodes = vec![json!({
            "type": "builtin",
            "name": "eq0",
            "label": "linear",
            "control": {"Mult": 10f64.powf(db/20.)}
        })];
        let mut links = vec![];
        let mut add = |kind: &str, freq: u32, gain: f64, q: f64| {
            let i = nodes.len();
            nodes.push(json!({
                "type": "builtin",
                "name": format!("eq{i}"),
                "label": kind,
                "control": {"Freq": freq, "Gain": gain, "Q": q}
            }));
            links.push(json!({"output":format!("eq{}:Out",i-1),"input":format!("eq{i}:In")}));
        };
        if let Some(profile) = profile {
            for filter in profile.filters.split('\t') {
                let mut fields = filter.split(',');
                let kind = match fields.next().unwrap() {
                    "LSC" => "bq_lowshelf",
                    "HSC" => "bq_highshelf",
                    "PK" => "bq_peaking",
                    _ => unreachable!(),
                };
                add(
                    kind,
                    fields.next().unwrap().parse().unwrap(),
                    fields.next().unwrap().parse().unwrap(),
                    fields.next().unwrap().parse().unwrap(),
                );
            }
        }
        for ((_, freq), gain) in BANDS.into_iter().zip(self.gains) {
            if gain != 0 {
                add("bq_peaking", freq, f64::from(gain), 0.8);
            }
        }
        json!({"nodes":nodes,"links":links})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_unique_and_all_filters_decode() {
        let mut seen = std::collections::HashSet::new();
        for profile in PROFILES.iter() {
            assert!(seen.insert(profile.name));
            let curve = Curve {
                model: Some(profile.name.into()),
                ..Default::default()
            };
            assert_eq!(curve.graph()["nodes"].as_array().unwrap().len(), 11);
        }
        assert_eq!(seen.len(), 6033);
    }
    #[test]
    fn boost_follows_correction_and_preserves_preamp_headroom() {
        let model = matches("hd600 SENNheiser")
            .find(|p| p.name == "Sennheiser HD 600")
            .unwrap();
        let mut curve = Curve {
            model: Some(model.name.into()),
            ..Default::default()
        };
        let original = curve.graph();
        curve.gains = PRESETS[1].1;
        let graph = curve.graph();
        let nodes = graph["nodes"].as_array().unwrap();
        assert_eq!(&nodes[1..11], &original["nodes"].as_array().unwrap()[1..]);
        assert_eq!(nodes[1]["label"], "bq_lowshelf");
        assert_eq!(nodes[6]["label"], "bq_highshelf");
        assert_eq!(nodes[11]["control"]["Gain"], 4.);
        assert_eq!(
            graph["links"][10],
            json!({"output":"eq10:Out","input":"eq11:In"})
        );
        assert!(
            (nodes[0]["control"]["Mult"].as_f64().unwrap() - 10f64.powf(-12.3 / 20.)).abs() < 1e-6
        );
    }
}
