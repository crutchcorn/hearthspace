//! The shortcut picker and touch toolbar share the same Unicode catalog.
use super::*;

pub(super) fn matches(
    search: &str,
    group: Option<emojis::Group>,
) -> impl Iterator<Item = &'static emojis::Emoji> + '_ {
    emojis::iter()
        .filter(move |e| {
            group.is_none_or(|g| g == e.group())
                && (e.name().to_lowercase().contains(search)
                    || e.shortcodes().any(|alias| alias.contains(search)))
        })
        .flat_map(|e| e.skin_tones().map_or_else(|| vec![e], Iterator::collect))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EmojiKey {
    Open,
    Close,
    Type(char),
    Backspace,
    Clear,
    Horizontal(i32),
    Vertical(i32),
    Page(i32),
    Accept,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmojiPicker {
    pub query: String,
    pub results: Vec<String>,
    pub selected: usize,
    pub offset: usize,
    pub more: bool,
    #[serde(skip)]
    committed: bool,
}

impl EmojiPicker {
    pub fn name(text: &str) -> Option<&'static str> {
        emojis::get(text).map(|emoji| emoji.name())
    }

    fn columns(width: f64) -> usize {
        (width / 56.).floor().clamp(5., 10.) as usize
    }

    fn refresh(&mut self, index: usize, width: f64) {
        let count = Self::columns(width) * 4;
        let offset = index / count * count;
        let mut page = matches(&self.query, None)
            .skip(offset)
            .take(count + 1)
            .map(|e| e.as_str().to_owned())
            .collect::<Vec<_>>();
        if page.is_empty() && offset != 0 {
            return;
        }
        self.more = page.len() > count;
        page.truncate(count);
        self.offset = offset;
        self.selected = (index - offset).min(page.len().saturating_sub(1));
        self.results = page;
    }

    pub(super) fn cells(&self, [x, w, top, bottom]: [f64; 4], height: f64, gap: f64) -> Vec<Cell> {
        let columns = Self::columns(w);
        let width = w.min(760.);
        let left = x + (w - width) / 2.;
        let button = (width / 5.).min(80.);
        let mut cells = Vec::new();
        let mut edge = left + width;
        for (key, size) in [
            ("Done", button),
            ("Next", button * 0.65),
            ("Prev", button * 0.65),
        ] {
            edge -= size;
            cells.push(Cell::new(key, Role::Tool, edge, 8., size, top - 12.));
        }
        cells.push(Cell::new(
            "Clear",
            Role::Tool,
            left,
            8.,
            edge - left,
            top - 12.,
        ));
        if self.results.is_empty() {
            cells.push(Cell::new(
                "No matching emoji",
                Role::Backdrop,
                left,
                top,
                width,
                bottom - top,
            ));
        }
        let step = (width + gap) / columns as f64;
        for (i, key) in self.results.iter().enumerate() {
            cells.push(Cell::new(
                key,
                Role::Key,
                left + (i % columns) as f64 * step,
                top + (i / columns) as f64 * (height + gap),
                step - gap,
                height,
            ));
        }
        cells
    }
}

impl Controller {
    pub(super) fn pick_emoji(&mut self, key: &str) {
        if let Some(p) = &mut self.panel.emoji
            && !p.committed
            && p.results.iter().any(|e| e == key)
        {
            p.committed = true;
            self.commit_string(key);
            self.actions.push(Action::CloseEmoji);
        }
    }

    pub(super) fn emoji_key(&mut self, key: EmojiKey) {
        if matches!(key, EmojiKey::Open | EmojiKey::Close) || !self.held.is_empty() {
            self.cancel();
        }
        self.dirty = true;
        let width = self.panel.key_width();
        let columns = EmojiPicker::columns(width) as i32;
        if key == EmojiKey::Close {
            self.panel.emoji = None;
            return;
        }
        if key == EmojiKey::Open {
            self.panel.menu = false;
            self.panel.history = None;
            self.panel.emoji = Some(EmojiPicker::default());
        }
        let Some(p) = &mut self.panel.emoji else {
            return;
        };
        let delta = match key {
            EmojiKey::Horizontal(n) => n,
            EmojiKey::Vertical(n) => n * columns,
            EmojiKey::Page(n) => n * columns * 4,
            EmojiKey::Accept => {
                if let Some(value) = p.results.get(p.selected).cloned() {
                    self.pick_emoji(&value)
                }
                return;
            }
            _ => {
                match key {
                    EmojiKey::Type(c) if p.query.len() < 36 => p.query.push(c.to_ascii_lowercase()),
                    EmojiKey::Backspace => {
                        p.query.pop();
                    }
                    EmojiKey::Clear => p.query.clear(),
                    _ => {}
                }
                p.refresh(0, width);
                return;
            }
        };
        let index = (p.offset + p.selected).saturating_add_signed(delta as isize);
        p.refresh(index, width);
    }
    pub(super) fn resize_emoji(&mut self) {
        let width = self.panel.key_width();
        if let Some(p) = &mut self.panel.emoji {
            p.refresh(p.offset + p.selected, width)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_pages_and_resizes_keep_the_highlight_on_a_reachable_cell() {
        let mut c = Controller::default();
        c.process(Input::Emoji(EmojiKey::Open));
        c.emoji_key(EmojiKey::Page(1));
        c.emoji_key(EmojiKey::Vertical(1));
        let p = c.panel.emoji.as_ref().unwrap();
        assert_eq!((p.offset, p.selected), (40, 10));
        let chosen = p.results[p.selected].clone();
        c.panel.width = 320;
        c.panel.mode = Mode::OneHanded;
        c.resize_emoji();
        let p = c.panel.emoji.as_ref().unwrap();
        assert_eq!(p.results[p.selected], chosen);
        for cell in c.panel.cells() {
            assert_eq!(
                c.panel
                    .hit((cell.x + cell.w / 2.) as i32, (cell.y + cell.h / 2.) as i32),
                Some(cell.key)
            );
        }
    }

    #[test]
    fn no_match_stays_open_and_a_joined_emoji_is_committed_only_once() {
        let mut c = Controller::default();
        c.process(Input::Emoji(EmojiKey::Open));
        for ch in "qqqqqq".chars() {
            c.emoji_key(EmojiKey::Type(ch));
        }
        assert!(c.process(Input::Emoji(EmojiKey::Accept)).is_empty());
        c.emoji_key(EmojiKey::Clear);
        for ch in "technologist".chars() {
            c.emoji_key(EmojiKey::Type(ch));
        }
        let actions = c.process(Input::Emoji(EmojiKey::Accept));
        assert!(
            matches!(&actions[..],[Action::Text(s),Action::CloseEmoji] if s.contains('\u{200d}'))
        );
        assert!(c.process(Input::Emoji(EmojiKey::Accept)).is_empty());
    }
}
