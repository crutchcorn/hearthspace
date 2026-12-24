//! Renderer-independent keyboard interaction, layout and editing policy.
mod controller;
mod gestures;
mod keys;
pub mod swipe;
mod targets;
mod tracing;
pub use controller::*;
mod layout;
pub use layout::{Cell, Role};
use serde::{Deserialize, Serialize};
pub const PREFIX: &str = "org.hearthspace.Keyboard.";
pub fn instance() -> String {
    format!("{PREFIX}{}", uuid::Uuid::new_v4())
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Dock,
    Float,
    Split,
    OneHanded,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Letters,
    Edit,
    Navigation,
    Emoji,
    Media,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layer {
    #[default]
    Letters,
    Numbers,
    Symbols,
}
pub const CTRL_SHIFT: u8 = 1 | 8;
pub const MODS: [&str; 4] = ["Ctrl", "Alt", "Super", "Shift"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryPage {
    pub rows: Vec<(u64, String)>,
    pub selected: usize,
    pub total: usize,
}

pub const HISTORY_ROWS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistoryAction {
    Toggle,
    Close,
    Clear,
    Move(i32),
    Choose(u64),
    Accept,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<HistoryPage>,
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub mode: Mode,
    pub page: Page,
    pub left: bool,
    pub menu: bool,
    pub layer: Layer,
    pub hover: Option<String>,
    pub pressed: Vec<String>,
    pub mods: u8,
    pub gap: usize,
    pub search: String,
    pub category: usize,
    pub offset: usize,
    pub choices: String,
    pub title: String,
    pub playing: bool,
    pub strip: usize,
    #[serde(default)]
    pub suggestions: Vec<String>,
    #[serde(default)]
    pub fixed_targets: bool,
    #[serde(default)]
    pub trail: Vec<[i32; 2]>,
    pub media: [bool; 3],
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            history: None,
            id: instance(),
            width: 800,
            height: 320,
            mode: Mode::Dock,
            page: Page::Letters,
            left: false,
            menu: false,
            layer: Layer::Letters,
            hover: None,
            pressed: vec![],
            mods: 0,
            gap: 2,
            search: String::new(),
            category: 0,
            offset: 0,
            choices: String::new(),
            title: String::new(),
            playing: false,
            strip: 0,
            suggestions: vec![],
            fixed_targets: false,
            trail: vec![],
            media: [false; 3],
        }
    }
}
impl Panel {
    pub fn category_name(&self) -> String {
        self.category
            .checked_sub(1)
            .and_then(|i| emojis::Group::iter().nth(i))
            .map_or("All".into(), |g| format!("{g:?}"))
    }
    pub fn groups() -> usize {
        1 + emojis::Group::iter().count()
    }
    fn results(&self) -> Vec<String> {
        let group = self
            .category
            .checked_sub(1)
            .and_then(|i| emojis::Group::iter().nth(i));
        emojis::iter()
            .filter(|e| {
                group.is_none_or(|g| g == e.group())
                    && e.name().to_lowercase().contains(&self.search)
            })
            .flat_map(|e| e.skin_tones().map_or_else(|| vec![e], Iterator::collect))
            .skip(self.offset)
            .take(10)
            .map(|e| e.as_str().to_owned())
            .collect()
    }
}
pub fn alternatives(key: &str) -> String {
    let lower = key.to_ascii_lowercase();
    let digit = match lower.as_str() {
        "q" => "1",
        "w" => "2",
        "e" => "3",
        "r" => "4",
        "t" => "5",
        "y" => "6",
        "u" => "7",
        "i" => "8",
        "o" => "9",
        "p" => "0",
        _ => "",
    };
    let s = match lower.as_str() {
        "a" => "áàâäãåæ",
        "e" => "éèêë",
        "i" => "íìîï",
        "o" => "óòôöõøœ",
        "u" => "úùûü",
        "c" => "çćč",
        "n" => "ñń",
        "s" => "ßśš",
        "y" => "ýÿ",
        "." => "…!?",
        "l" => "ł",
        "t" => "þ",
        "d" => "ð",
        "z" => "žź",
        "," => ";:",
        "$" => "€£¥¢",
        "1" => "!",
        "2" => "@",
        "3" => "#",
        "4" => "$",
        "5" => "%",
        "6" => "^",
        "7" => "&",
        "8" => "*",
        "9" => "(",
        "0" => ")",
        _ => "",
    };
    let s = format!("{s}{digit}");
    if key.chars().any(char::is_uppercase) {
        s.to_uppercase()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_gap_and_edges_are_inert() {
        let p = Panel {
            mode: Mode::Split,
            ..Panel::default()
        };
        assert_eq!(p.hit(400, 160), None);
        assert_eq!(p.hit(800, 0), None);
        assert_eq!(p.hit(40, 85).as_deref(), Some("q"));
    }
    #[test]
    fn emoji_sequences_stay_intact() {
        let mut p = Panel {
            page: Page::Emoji,
            search: "technologist".into(),
            ..Panel::default()
        };
        assert!(
            p.results()
                .iter()
                .any(|s| s.contains('\u{200d}') && s.chars().count() >= 4)
        );
        p.search = "nonexistent".into();
        assert!(p.results().is_empty());
    }
}

mod dictionary;
pub mod prediction;
