//! Immutable English counts shared by all fields in this process.
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::LazyLock,
};

pub(crate) static ENGLISH: LazyLock<Dictionary> = LazyLock::new(|| {
    let mut model = Dictionary::default();
    for line in include_str!("../data/english.txt").lines() {
        let (entry, n) = line.rsplit_once(' ').unwrap();
        let count = n.parse().unwrap();
        if let Some((previous, word)) = entry.split_once(' ') {
            model.next.entry(previous).or_default().insert(word, count);
        } else {
            model.words.insert(entry, count);
            for key in keys(entry) {
                model.index.entry(key).or_default().push(entry);
            }
        }
    }
    model
});

#[derive(Default)]
pub(crate) struct Dictionary {
    words: BTreeMap<&'static str, u32>,
    next: HashMap<&'static str, HashMap<&'static str, u32>>,
    index: HashMap<String, Vec<&'static str>>,
}

// At distance one the two spellings share a key after removing at most
// one character from each. Only ASCII tokens enter the index.
fn keys(word: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::once(word.to_owned()).chain((0..word.len()).map(|i| {
        let mut key = word.to_owned();
        key.remove(i);
        key
    }))
}

impl Dictionary {
    pub(super) fn swipe_words<'a>(
        &'a self,
        previous: &str,
    ) -> impl Iterator<Item = (&'a str, f32)> + 'a {
        let context = self.next.get(previous);
        self.words
            .iter()
            .filter(|(w, _)| (2..=20).contains(&w.len()))
            .map(move |(&word, &count)| {
                let pair = context
                    .and_then(|c| c.get(word))
                    .copied()
                    .unwrap_or_default();
                (word, (count + 100 * pair) as f32)
            })
    }
    pub fn known(&self, word: &str) -> bool {
        self.words.contains_key(word)
    }

    fn completions<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = (&'static str, u32)> + 'a {
        self.words
            .range::<str, _>((
                std::ops::Bound::Included(prefix),
                std::ops::Bound::Unbounded,
            ))
            .take_while(move |(w, _)| w.starts_with(prefix))
            .map(|(&w, &n)| (w, n))
    }

    // Count all matching continuations, including words outside the toolbar.
    pub fn letters(&self, previous: &str, prefix: &str) -> [f64; 26] {
        let mut counts = [0.; 26];
        let context = self.next.get(previous);
        for (word, n) in self.completions(prefix) {
            if let Some(&letter) = word.as_bytes().get(prefix.len()) {
                let pair = context
                    .and_then(|c| c.get(word))
                    .copied()
                    .unwrap_or_default();
                counts[(letter - b'a') as usize] += f64::from(n + 100 * pair);
            }
        }
        let total = counts.iter().sum::<f64>();
        // Discount rare prefixes instead of treating a single obscure match as certain.
        counts.map(|n| n / (total + 25.))
    }

    pub fn rank(
        &self,
        previous: &str,
        prefix: &str,
        personal: &HashMap<String, u32>,
        complete: bool,
        spell: bool,
    ) -> Vec<String> {
        let context = self.next.get(previous);
        let mut scores = BTreeMap::new();
        let mut add = |word: &str, exact: bool| {
            if word != prefix {
                let pair = context
                    .and_then(|c| c.get(word))
                    .copied()
                    .unwrap_or_default();
                scores.insert(
                    word.to_owned(),
                    self.words[word] + pair * 100 + if exact { 100_000 } else { 0 },
                );
            }
        };
        if spell && prefix.len() >= 3 && !self.known(prefix) && !personal.contains_key(prefix) {
            let mut seen = HashSet::new();
            for word in keys(prefix).filter_map(|k| self.index.get(&k)).flatten() {
                if seen.insert(word) && strsim::osa_distance(prefix, word) == 1 {
                    add(word, false);
                }
            }
        }
        if complete {
            if prefix.is_empty() {
                for word in context.into_iter().flat_map(|c| c.keys()) {
                    add(word, true);
                }
            } else {
                for (word, _) in self.completions(prefix) {
                    add(word, true);
                }
                for (word, n) in personal {
                    if word.starts_with(prefix) && word != prefix {
                        scores.insert(word.clone(), 1_000_000 + n);
                    }
                }
            }
        }
        let mut ranked: Vec<_> = scores.into_iter().collect();
        ranked.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
        ranked.into_iter().take(3).map(|(word, _)| word).collect()
    }
}
