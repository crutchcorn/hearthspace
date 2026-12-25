use super::{Request, State, curve::PRESETS};
use std::{collections::BTreeMap, fs, path::Path};

pub(super) type Presets = BTreeMap<String, [i8; 5]>;

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= 24
        && !name.chars().any(char::is_control)
        && !name.eq_ignore_ascii_case("Custom")
        && !PRESETS
            .iter()
            .any(|(builtin, _)| name.eq_ignore_ascii_case(builtin))
}

pub(super) fn load(dir: &Path) -> Result<Presets, String> {
    let bytes = match fs::read(dir.join("presets.json")) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Presets::new()),
        Err(e) => return Err(e.to_string()),
    };
    let presets: Presets = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if presets
        .iter()
        .any(|(name, gains)| !valid_name(name) || gains.iter().any(|g| !(-6..=6).contains(g)))
    {
        return Err("Invalid saved tone preset.".into());
    }
    Ok(presets)
}

pub(super) fn save(dir: &Path, presets: &Presets) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("presets.tmp");
    fs::write(&tmp, serde_json::to_vec(presets).unwrap())
        .and_then(|_| fs::rename(tmp, dir.join("presets.json")))
        .map_err(|e| format!("Could not save tone presets: {e}"))
}

impl State {
    pub(super) fn options(&self) -> impl Iterator<Item = (&str, [i8; 5])> {
        PRESETS.into_iter().chain(
            self.presets
                .iter()
                .map(|(name, gains)| (name.as_str(), *gains)),
        )
    }

    pub(super) fn save_preset(&mut self) {
        let name = self.preset_name.trim();
        if !valid_name(name) || self.presets.keys().any(|p| p.eq_ignore_ascii_case(name)) {
            self.message = "Choose a unique preset name of up to 24 characters.".into();
            return;
        }
        let mut presets = self.presets.clone();
        presets.insert(name.into(), self.curve.gains);
        self.request(Request::Presets(presets));
    }

    pub(super) fn delete_preset(&mut self, name: &str) {
        let mut presets = self.presets.clone();
        presets.remove(name);
        self.request(Request::Presets(presets));
    }
}
