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
    pub fn known(&self, word: &str) -> bool {
        self.words.contains_key(word)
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
                for (&word, _) in self
                    .words
                    .range::<str, _>((
                        std::ops::Bound::Included(prefix),
                        std::ops::Bound::Unbounded,
                    ))
                    .take_while(|(w, _)| w.starts_with(prefix))
                {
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
