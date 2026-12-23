//! Shared logical keyboard geometry. The shell paints the same cells that own touches.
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
    Full,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Letters,
    Symbols,
    Navigation,
    Emoji,
    Media,
}
pub const MODS: [&str; 4] = ["Ctrl", "Alt", "Super", "Shift"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panel {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub mode: Mode,
    pub page: Page,
    pub mods: u8,
    pub gap: usize,
    pub search: String,
    pub category: usize,
    pub offset: usize,
    pub choices: String,
    pub media: [bool; 3],
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            id: instance(),
            width: 800,
            height: 320,
            mode: Mode::Dock,
            page: Page::Letters,
            mods: 0,
            gap: 2,
            search: String::new(),
            category: 0,
            offset: 0,
            choices: String::new(),
            media: [false; 3],
        }
    }
}
impl Panel {
    pub fn rows(&self) -> Vec<Vec<String>> {
        let mut rows = vec![words("Dock Float Split Full ABC #+= Fn Emoji Media Hide")];
        let shift = self.mods & 8 != 0;
        let mut special = match self.mode {
            Mode::Float => words("Move Resize"),
            Mode::Split => words("Gap− Gap+"),
            _ => vec![],
        };
        if !self.choices.is_empty() {
            rows.push(self.choices.chars().map(|c| c.to_string()).collect());
        } else if self.page == Page::Emoji {
            let mut picks = self.results();
            rows.push(vec![
                "Group".into(),
                self.category_name(),
                "Prev".into(),
                "Next".into(),
                format!("?{}", self.search),
                "Clear".into(),
            ]);
            picks.resize(10, String::new());
            rows.push(picks);
        } else {
            special.extend(words("Esc Tab Home End ← ↑ ↓ → Del"));
            rows.push(special);
        }
        let mut body = match self.page {
            Page::Letters | Page::Emoji => vec![
                words("1 2 3 4 5 6 7 8 9 0 Back"),
                words("q w e r t y u i o p"),
                words("a s d f g h j k l Enter"),
                words("Shift z x c v b n m , ."),
            ],
            Page::Symbols => vec![
                words("! @ # $ % ^ & * ( ) Back"),
                words("- _ = + [ ] { } | \\"),
                words("; : ' \" / ? < > Enter"),
                words("Shift ~ ` , . € £ ¥ ©"),
            ],
            Page::Navigation => vec![
                words("F1 F2 F3 F4 F5 F6"),
                words("F7 F8 F9 F10 F11 F12"),
                words("Home End PgUp PgDn Ins Del"),
                words("Shift ← ↑ ↓ → Enter Back"),
            ],
            Page::Media => vec![
                words("Dim Bright"),
                words("Vol− Mute Vol+"),
                ["Previous", "Play/Pause", "Skip"]
                    .into_iter()
                    .zip(self.media)
                    .map(|(s, enabled)| {
                        if enabled {
                            s.to_owned()
                        } else {
                            format!("·{s}")
                        }
                    })
                    .collect(),
                words("Shift Back Enter"),
            ],
        };
        body.push(words("Ctrl Alt Super Space / ?"));
        for row in &mut body {
            if shift && self.page == Page::Letters {
                for key in row.iter_mut() {
                    if key.len() == 1 {
                        key.make_ascii_uppercase();
                    }
                }
            }
            if self.mode == Mode::Split {
                let i = row.len().div_ceil(2);
                row.splice(i..i, vec![String::new(); self.gap.min(6)]);
            }
        }
        rows.extend(body);
        rows
    }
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
    pub fn hit(&self, x: i32, y: i32) -> Option<String> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let rows = self.rows();
        let row = &rows[y as usize * rows.len() / self.height as usize];
        let key = &row[x as usize * row.len() / self.width as usize];
        (!key.is_empty()).then(|| key.clone())
    }
}
fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

pub fn alternatives(key: &str) -> String {
    let s = match key.to_ascii_lowercase().as_str() {
        "a" => "áàâäãåæ",
        "e" => "éèêë",
        "i" => "íìîï",
        "o" => "óòôöõøœ",
        "u" => "úùûü",
        "c" => "ç",
        "n" => "ñ",
        "s" => "ß",
        "y" => "ýÿ",
        "." => "…!?",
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
    if key.chars().any(char::is_uppercase) {
        s.to_uppercase()
    } else {
        s.into()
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
        assert_eq!(p.hit(0, 160).as_deref(), Some("q"));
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
