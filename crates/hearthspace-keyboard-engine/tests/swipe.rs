use hearthspace_keyboard_engine::{
    Action, Controller, Input, Mode, Panel, prediction::Predictor, swipe,
};

fn key(p: &Panel, name: &str) -> [i32; 2] {
    let cell = p.cells().into_iter().find(|c| c.key == name).unwrap();
    [(cell.x + cell.w / 2.) as i32, (cell.y + cell.h / 2.) as i32]
}
fn path(p: &Panel, word: &str) -> Vec<[i32; 2]> {
    word.chars().map(|ch| key(p, &ch.to_string())).collect()
}
fn field(c: &mut Controller, word: &str) -> Predictor {
    let mut p = Predictor::default();
    let n = word.len() as u32;
    p.update(word.into(), n, n, true, true);
    c.refresh_predictions(&p);
    p
}
fn down(c: &mut Controller, k: &str) {
    c.process(Input::Down("finger".into(), 0, key(&c.panel, k)));
}
fn motion(c: &mut Controller, k: &str) {
    c.process(Input::Motion("finger".into(), 0, key(&c.panel, k)));
}
fn up(c: &mut Controller) -> Vec<Action> {
    c.process(Input::Up("finger".into(), 0))
}

#[test]
fn repeated_letters_do_not_need_a_detour() {
    for mode in [Mode::Dock, Mode::Float, Mode::Split, Mode::OneHanded] {
        let p = Panel {
            mode,
            ..Default::default()
        };
        for (gesture, word) in [
            ("helo", "hello"),
            ("leter", "letter"),
            ("bok", "book"),
            ("world", "world"),
        ] {
            let words = swipe::decode(&p, &path(&p, gesture), "", None);
            assert_eq!(words[0], word, "{mode:?} {words:?}");
        }
    }
}

#[test]
fn recognized_gesture_owns_release_and_drops_its_trail() {
    let mut c = Controller::default();
    field(&mut c, "");
    down(&mut c, "h");
    for k in ["e", "l", "o"] {
        motion(&mut c, k);
    }
    assert_eq!(c.panel.trail.len(), 4);
    assert!(matches!(&up(&mut c)[..],[Action::Swipe(words)] if words[0]=="hello"));
    assert!(c.panel.trail.is_empty());
    assert!(up(&mut c).is_empty());
}

#[test]
fn cancellation_and_privacy_transitions_never_commit_the_trace() {
    for cancel in [
        Input::Cancel,
        Input::CancelContact("finger".into(), 0),
        Input::CancelDevice("finger".into()),
        Input::Hide,
        Input::Tick,
    ] {
        let mut c = Controller::default();
        field(&mut c, "");
        down(&mut c, "h");
        motion(&mut c, "e");
        assert!(!c.panel.trail.is_empty());
        if matches!(cancel, Input::Tick) {
            c.refresh_predictions(&Predictor::default());
        }
        c.process(cancel);
        assert!(c.panel.trail.is_empty());
        motion(&mut c, "h");
        assert!(up(&mut c).is_empty());
    }
    let mut c = Controller::default();
    down(&mut c, "h");
    motion(&mut c, "e");
    assert!(c.panel.trail.is_empty());
    assert!(up(&mut c).is_empty());
}

#[test]
fn choice_and_undo_require_fresh_acknowledgements() {
    let mut c = Controller::default();
    let mut p = field(&mut c, "say");
    let choices = || vec!["hello".to_string(), "help".to_string()];
    assert_eq!(p.swipe(choices()).unwrap().text, " hello");
    assert!(p.choose("help").is_none());
    p.update("say hello".into(), 9, 9, true, true);
    assert_eq!(p.suggestions(), &["help"]);
    let edit = p.choose("help").unwrap();
    assert_eq!((edit.before, edit.text.as_str()), (5, "help"));
    p.update("say help".into(), 8, 8, true, true);
    assert_eq!(p.undo().unwrap().text, "hello");
    p.update("say".into(), 3, 3, true, true);
    p.swipe(choices()).unwrap();
    p.update("say hello".into(), 9, 9, true, true);
    assert_eq!(p.undo().unwrap().before, 6);
    p.update("say".into(), 3, 3, true, true);
    p.swipe(choices()).unwrap();
    p.update("say hello!".into(), 10, 10, true, true);
    assert!(p.choose("help").is_none());
    assert!(p.undo().is_none());
}

#[test]
fn ordinary_taps_spacebar_drag_and_moving_outside_are_distinct() {
    let mut c = Controller::default();
    field(&mut c, "");
    down(&mut c, "a");
    assert!(matches!(&up(&mut c)[..],[Action::Printable(s,..)] if s=="a"));
    down(&mut c, "Space");
    let result = c.process(Input::Motion("finger".into(), 0, key(&c.panel, "x")));
    assert!(matches!(result.first(), Some(Action::Stroke(105, 0))));
    assert!(up(&mut c).is_empty());
    down(&mut c, "a");
    motion(&mut c, "s");
    c.process(Input::Motion("finger".into(), 0, [-1, 0]));
    assert!(up(&mut c).is_empty());
}
