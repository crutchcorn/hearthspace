//! One-shot editor snapshots. Never predict edits against unacknowledged text.
use crate::dictionary::ENGLISH;
use std::collections::HashMap;

#[derive(Default)]
pub struct Predictor {
    revision: u64,
    current: Option<Context>,
    expected: Option<Echo>,
    suggestions: Vec<String>,
    pub(crate) letters: [f64; 26],
    learning: bool,
    personal: HashMap<String, u32>,
}

struct Context {
    text: String,
    cursor: usize,
    spell: bool,
    complete: bool,
    history: History,
}

#[derive(Default)]
enum History {
    #[default]
    None,
    Typed,
    Swipe {
        choices: Vec<String>,
        inserted: u32,
    },
    Undo(String, u32),
    Rejected,
}

struct Echo {
    // GTK can echo the deletion separately before echoing the insertion.
    pending_insert: Option<(usize, usize)>,
    text: String,
    cursor: usize,
    history: History,
}

#[derive(Debug, PartialEq)]
pub struct Replacement {
    pub before: u32,
    pub text: String,
}

fn boundary(c: char) -> bool {
    c.is_whitespace() || ",.!?;:()“”\"".contains(c)
}

impl Context {
    fn tokens(&self) -> Option<(&str, &str)> {
        let (left, right) = self.text.split_at(self.cursor);
        if right.starts_with(|c| !boundary(c)) {
            return None;
        }
        let (prior, word) = left.split_at(
            left.trim_end_matches(|c: char| c.is_ascii_alphabetic())
                .len(),
        );
        if word.len() > 20
            || (!prior.is_empty()
                && !prior.ends_with(|c: char| c.is_whitespace() || "(“\"".contains(c)))
        {
            return None;
        }
        let previous = prior
            .trim_end_matches([' ', '\t'])
            .rsplit(boundary)
            .next()
            .unwrap_or("");
        if word.is_empty()
            && (previous.is_empty() || !previous.bytes().all(|c| c.is_ascii_alphabetic()))
        {
            return None;
        }
        Some((previous, word))
    }
    fn echo(&self, edit: &Replacement, history: History) -> Echo {
        let mut text = self.text.clone();
        let start = self.cursor - edit.before as usize;
        text.replace_range(start..self.cursor, &edit.text);
        Echo {
            pending_insert: (edit.before > 0 && !edit.text.is_empty())
                .then_some((start, edit.text.len())),
            text,
            cursor: start + edit.text.len(),
            history,
        }
    }
}

// Only high-confidence common mistakes are changed without a tap.
// Other distance-one spellings are always explicit choices.
fn automatic(word: &str) -> Option<&'static str> {
    Some(match word {
        "teh" => "the",
        "adn" => "and",
        "taht" => "that",
        "thsi" => "this",
        "wiht" => "with",
        "woudl" => "would",
        "hte" => "the",
        "yuo" => "you",
        "becuase" => "because",
        "recieve" => "receive",
        "freind" => "friend",
        "tommorow" => "tomorrow",
        "definately" => "definitely",
        "thier" => "their",
        "wierd" => "weird",
        "dont" => "don't",
        "cantt" => "can't",
        _ => return None,
    })
}

impl Predictor {
    pub fn clear(&mut self) {
        self.current = None;
        self.expected = None;
        self.suggestions.clear();
        self.letters = [0.; 26];
    }
    pub fn update(&mut self, text: String, cursor: u32, anchor: u32, complete: bool, spell: bool) {
        let expected = self.expected.take();
        self.clear();
        if cursor != anchor
            || !text.is_char_boundary(cursor as usize)
            || text.len() > 4000
            || !(spell || complete)
        {
            return;
        }
        let cursor = cursor as usize;
        let mut history = History::None;
        if let Some(mut echo) = expected {
            if echo.cursor == cursor && echo.text == text {
                history = echo.history;
            } else if let Some((start, len)) = echo.pending_insert.take()
                && cursor == start
                && text[..cursor] == echo.text[..start]
                && text[cursor..] == echo.text[start + len..]
            {
                self.expected = Some(echo);
            }
        }
        self.revision = self.revision.wrapping_add(1);
        self.current = Some(Context {
            text,
            cursor,
            complete,
            spell,
            history,
        });
        self.rank();
    }
    fn rank(&mut self) {
        self.suggestions.clear();
        let Some(c) = &self.current else { return };
        if let History::Swipe { choices, .. } = &c.history
            && c.complete
        {
            self.suggestions = choices.iter().skip(1).cloned().collect();
            return;
        }
        let Some((prior, word)) = c.tokens() else {
            return;
        };
        if word.bytes().skip(1).any(|b| b.is_ascii_uppercase()) {
            return;
        }
        let lower = word.to_ascii_lowercase();
        self.letters = if c.complete
            && word.len() >= 2
            && word == lower
            && !matches!(c.history, History::Rejected)
        {
            ENGLISH.letters(&prior.to_ascii_lowercase(), word)
        } else {
            [0.; 26]
        };
        let mut results = ENGLISH.rank(
            &prior.to_ascii_lowercase(),
            &lower,
            &self.personal,
            c.complete,
            c.spell,
        );
        if let Some(fix) = self.correction(c, word) {
            results.retain(|x| x != fix);
            results.insert(0, fix.into());
            results.truncate(3);
        }
        for candidate in &mut results {
            if candidate == "i" || word.starts_with(|c: char| c.is_ascii_uppercase()) {
                candidate[..1].make_ascii_uppercase();
            }
        }
        self.suggestions = results;
    }
    fn correction(&self, c: &Context, word: &str) -> Option<&'static str> {
        if !c.spell
            || matches!(c.history, History::Rejected)
            || self.personal.contains_key(word)
            || ENGLISH.known(word)
        {
            return None;
        }
        automatic(word)
    }
    pub fn suggestions(&self) -> &[String] {
        &self.suggestions
    }
    pub fn learning(&self) -> bool {
        self.learning
    }
    pub fn toggle_learning(&mut self) {
        self.learning = !self.learning;
        self.forget();
    }
    pub fn forget(&mut self) {
        self.personal.clear();
        self.expected = None;
        if let Some(c) = &mut self.current {
            c.history = History::None;
        }
        self.rank();
    }
    pub(crate) fn swipe_context(&self) -> Option<(u64, String)> {
        let c = self.current.as_ref()?;
        let (left, right) = c.text.split_at(c.cursor);
        if !c.complete || right.starts_with(|ch| !boundary(ch)) || self.expected.is_some() {
            return None;
        }
        let previous = left
            .trim_end_matches([' ', '\t'])
            .rsplit(boundary)
            .next()
            .unwrap_or("");
        Some((self.revision, previous.to_ascii_lowercase()))
    }

    pub fn swipe(&mut self, choices: Vec<String>) -> Option<Replacement> {
        self.swipe_context()?;
        let c = self.current.as_ref()?;
        let first = choices.first()?;
        let left = &c.text[..c.cursor];
        let space = left.ends_with(|ch: char| ch.is_alphanumeric() || ",.!?;:".contains(ch));
        let edit = Replacement {
            before: 0,
            text: format!("{}{first}", if space { " " } else { "" }),
        };
        let echo = c.echo(
            &edit,
            History::Swipe {
                choices,
                inserted: edit.text.len() as u32,
            },
        );
        self.clear();
        self.expected = Some(echo);
        Some(edit)
    }

    pub fn choose(&mut self, word: &str) -> Option<Replacement> {
        if !self.suggestions.iter().any(|w| w == word) {
            return None;
        }
        let c = self.current.as_ref()?;
        let (_, original) = c.tokens()?;
        let edit = Replacement {
            before: original.len() as u32,
            text: word.into(),
        };
        self.expected = Some(c.echo(&edit, History::Undo(original.into(), word.len() as u32)));
        self.current = None;
        self.letters = [0.; 26];
        self.suggestions.clear();
        Some(edit)
    }
    pub fn undo(&mut self) -> Option<Replacement> {
        let c = self.current.take();
        self.clear();
        let c = c?;
        if let History::Swipe { inserted, .. } = &c.history {
            return Some(Replacement {
                before: *inserted,
                text: String::new(),
            });
        }
        let History::Undo(original, before) = &c.history else {
            return None;
        };
        let edit = Replacement {
            before: *before,
            text: original.clone(),
        };
        self.expected = Some(c.echo(&edit, History::Rejected));
        Some(edit)
    }

    pub fn printable(&mut self, input: &str) -> Replacement {
        let mut edit = Replacement {
            before: 0,
            text: input.into(),
        };
        let context = self.current.take();
        self.clear();
        let Some(c) = context else { return edit };
        let left = &c.text[..c.cursor];
        if matches!(input, " " | "," | "." | "!" | "?" | ";" | ":") {
            if let Some((_, word)) = c.tokens() {
                if let Some(fix) = self.correction(&c, word) {
                    edit.before = word.len() as u32;
                    edit.text.insert_str(0, fix);
                    self.expected =
                        Some(c.echo(&edit, History::Undo(word.into(), edit.text.len() as u32)));
                } else if self.learning
                    && c.complete
                    && matches!(c.history, History::Typed)
                    && word.len() >= 3
                    && word.bytes().all(|b| b.is_ascii_lowercase())
                    && (self.personal.len() < 512 || self.personal.contains_key(word))
                {
                    let n = self.personal.entry(word.into()).or_default();
                    *n = (*n + 1).min(10000);
                }
            }
        } else if self.learning
            && c.complete
            && input.len() == 1
            && input.as_bytes()[0].is_ascii_alphabetic()
            && (left.is_empty() || left.ends_with(boundary) || matches!(c.history, History::Typed))
        {
            self.expected = Some(c.echo(&edit, History::Typed));
        }
        edit
    }
}
