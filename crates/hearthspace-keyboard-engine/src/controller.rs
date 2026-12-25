use super::*;
pub(crate) use glam::IVec2 as Location;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

pub(crate) type Contact = (String, i32);
pub(crate) struct Press {
    pub(crate) key: String,
    pub(crate) target: Option<char>,
    pub(crate) start: Location,
    pub(crate) last: Location,
    pub(crate) next: Instant,
    pub(crate) used: bool,
    pub(crate) choosing: bool,
    pub(crate) mods: u8,
}

#[derive(Serialize, Deserialize)]
pub enum Input {
    Emoji(EmojiKey),
    History(Option<HistoryPage>),
    Show {
        id: String,
        width: i32,
        height: i32,
        mode: Mode,
    },
    Hide,
    Cancel,
    CancelTouches,
    CancelDevice(String),
    CancelContact(String, i32),
    Down(String, i32, [i32; 2]),
    Motion(String, i32, [i32; 2]),
    Up(String, i32),
    Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CleanClipboard {
    Copy,
    Paste,
}

#[derive(Serialize, Deserialize)]
pub enum Action {
    Clean(CleanClipboard),
    CloseEmoji,
    History(HistoryAction),
    Hide,
    Layout(Mode),
    Adjust(String, [i32; 2]),
    Device(String),
    Media(String),
    Stroke(u32, u8),
    Text(String),
    Preedit(String),
    Back,
    Swipe(Vec<String>),
    Suggest(String),
    Printable(String, u32, u8),
}

#[derive(Default)]
pub struct Controller {
    pub panel: Panel,
    pub dirty: bool,
    pub(crate) held: HashMap<Contact, Press>,
    pub(crate) sticky: u8,
    pub(crate) swipe_context: Option<(u64, String)>,
    pub(crate) trace: Option<tracing::Trace>,
    pub(crate) encoder: Option<Box<dyn swipe::Encoder>>,
    pub(crate) letters: [f64; 26],
    pub(crate) actions: Vec<Action>,
}

impl Controller {
    pub fn encoder_active(&self) -> bool {
        self.encoder.as_ref().is_some_and(|model| model.active())
    }
    pub fn set_smart_taps(&mut self, enabled: bool) {
        self.panel.fixed_targets = !enabled;
        for press in self.held.values_mut() {
            press.target = None;
        }
    }
    pub fn refresh_predictions(&mut self, predictor: &prediction::Predictor) {
        let context = predictor.swipe_context();
        if self.swipe_context != context {
            self.stop_trace();
            self.swipe_context = context;
        }
        if self.letters != predictor.letters {
            self.letters = predictor.letters;
            for press in self.held.values_mut() {
                press.target = None;
            }
        }
        if self.panel.suggestions != predictor.suggestions() {
            self.panel.suggestions = predictor.suggestions().to_vec();
            self.dirty = true;
        }
    }
    pub fn process(&mut self, input: Input) -> Vec<Action> {
        self.process_with_modifiers(input, false)
    }
    pub fn process_with_modifiers(&mut self, input: Input, modified: bool) -> Vec<Action> {
        if modified {
            self.stop_trace();
            for press in self.held.values_mut() {
                press.target = None;
            }
        }
        match input {
            Input::Emoji(key) => self.emoji_key(key),
            Input::History(page) => {
                self.cancel();
                self.panel.menu = false;
                if page.is_some() {
                    self.panel.emoji = None;
                }
                self.panel.history = page;
            }
            Input::Show {
                id,
                width,
                height,
                mode,
            } => {
                self.cancel();
                self.panel.id = id;
                self.panel.width = width;
                self.panel.height = height;
                self.panel.mode = mode;
                self.resize_emoji();
            }
            Input::Hide => {
                self.cancel();
                self.panel = Panel {
                    mode: self.panel.mode,
                    left: self.panel.left,
                    gap: self.panel.gap,
                    fixed_targets: self.panel.fixed_targets,
                    ..Panel::default()
                };
            }
            Input::Cancel | Input::CancelTouches => self.cancel(),
            Input::CancelContact(device, slot) => self.cancel_contact(&device, slot),
            Input::CancelDevice(device) => self.cancel_device(&device),
            Input::Down(device, slot, pos) => self.down((device, slot), pos.into(), modified),
            Input::Motion(device, slot, pos) => self.motion(&device, slot, pos.into()),
            Input::Up(device, slot) => self.up(&device, slot),
            Input::Tick => self.repeat_keyboard(Instant::now()),
        }
        self.prune_trace();
        std::mem::take(&mut self.actions)
    }
    pub(crate) fn stroke(&mut self, c: u32, mods: u8) {
        self.actions.push(Action::Stroke(c, mods));
    }
    pub(crate) fn commit_string(&mut self, value: &str) {
        self.actions.push(Action::Text(value.into()));
    }
    pub(crate) fn cancel_preedit(&mut self) {
        self.actions.push(Action::Preedit(String::new()));
    }
    pub fn timeout(&self) -> Option<Duration> {
        let now = Instant::now();
        self.held
            .values()
            .map(|press| press.next.saturating_duration_since(now))
            .chain((self.panel.page == Page::Media).then_some(Duration::from_millis(300)))
            .min()
    }
    pub(crate) fn cancel(&mut self) {
        self.cancel_preedit();
        self.stop_trace();
        self.held.clear();
        self.sticky = 0;
        self.panel.mods = 0;
        self.panel.pressed.clear();
        self.panel.hover = None;
        self.panel.choices.clear();
        self.dirty = true;
    }
    pub(super) fn cancel_contact(&mut self, device: &str, slot: i32) {
        if slot < 0 {
            self.cancel_device(device);
            return;
        }
        if let Some(press) = self.held.remove(&(device.into(), slot)) {
            if press.choosing {
                self.cancel_preedit();
                self.panel.choices.clear();
                self.dirty = true;
            }
            self.refresh_mods();
        }
    }
    pub(super) fn cancel_device(&mut self, device: &str) {
        if self
            .held
            .iter()
            .any(|((name, _), p)| name == device && p.choosing)
        {
            self.cancel_preedit();
            self.panel.choices.clear();
            self.dirty = true;
        }
        self.held.retain(|(name, _), _| name != device);
        self.refresh_mods();
    }
}
// Retain only a deletion length, never the surrounding string. An absent
// type (including immediately after enable) denies all context use.
#[derive(Default, Clone, Copy)]
pub struct Field {
    allow_context: bool,
    pending_permission: Option<bool>,
    pending_length: Option<u32>,
    previous: Option<u32>,
}

impl Field {
    pub fn content_type(&mut self, ordinary_text: bool, sensitive: bool) {
        self.pending_permission = Some(ordinary_text && !sensitive);
    }
    pub fn done(&mut self) {
        if let Some(allowed) = self.pending_permission.take() {
            self.allow_context = allowed;
        }
        self.previous = self.pending_length.take().filter(|_| self.allow_context);
    }
    pub fn allows_context(&self) -> bool {
        self.allow_context
    }
    pub fn take_previous(&mut self) -> Option<u32> {
        self.previous.take()
    }
    pub fn surrounding(&mut self, text: &str, cursor: u32, anchor: u32) {
        self.pending_length = (cursor == anchor)
            .then(|| text.get(..cursor as usize))
            .flatten()
            .and_then(|prefix| prefix.graphemes(true).next_back())
            .map(|g| g.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_is_one_shot_and_field_changes_fail_closed() {
        let mut field = Field::default();
        field.surrounding("é", 2, 2);
        field.done();
        assert_eq!(field.take_previous(), None);
        field.content_type(true, false);
        field.surrounding("é", 2, 2);
        assert!(!field.allows_context());
        field.done();
        assert_eq!(field.take_previous(), Some(2));
        assert_eq!(field.take_previous(), None);
        field.surrounding("é", 2, 2);
        field.content_type(true, true);
        field.done();
        assert!(!field.allows_context());
        assert_eq!(field.take_previous(), None);
    }

    #[test]
    fn cancel_retires_repeats_and_previews_before_a_late_release() {
        let mut c = Controller::default();
        for key in ["Back", "e"] {
            let cell = c
                .panel
                .cells()
                .into_iter()
                .find(|cell| cell.key == key)
                .unwrap();
            let center = [(cell.x + cell.w / 2.) as i32, (cell.y + cell.h / 2.) as i32];
            c.process(Input::Down("touch".into(), 4, center));
            c.repeat_keyboard(Instant::now() + Duration::from_secs(1));
            assert!(
                c.actions
                    .iter()
                    .any(|action| matches!(action, Action::Back | Action::Preedit(_)))
            );
            c.actions.clear();
            assert!(matches!(&c.process(Input::Cancel)[..],[Action::Preedit(s)] if s.is_empty()));
            assert_eq!(c.timeout(), None);
            assert!(c.process(Input::Up("touch".into(), 4)).is_empty());
            assert!(c.process(Input::Tick).is_empty());
        }
    }
}
