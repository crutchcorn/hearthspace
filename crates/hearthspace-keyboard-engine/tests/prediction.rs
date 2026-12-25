use hearthspace_keyboard_engine::{Action, Controller, Input, prediction::Predictor};

fn show(p: &mut Predictor, s: &str) {
    let n = s.len() as u32;
    p.update(s.into(), n, n, true, true);
}

#[test]
fn correction_undo_requires_an_exact_echo_and_respects_rejection() {
    let mut p = Predictor::default();
    show(&mut p, "🙂 teh");
    assert_eq!(p.suggestions()[0], "the");
    let fix = p.printable(",");
    assert_eq!((fix.before, fix.text.as_str()), (3, "the,"));
    show(&mut p, "🙂 "); // GTK reports the deletion first.
    assert!(p.suggestions().is_empty());
    show(&mut p, "🙂 the,");
    let back = p.undo().unwrap();
    assert_eq!((back.before, back.text.as_str()), (4, "teh"));
    show(&mut p, "🙂 teh");
    assert_eq!(p.printable(" ").text, " ");
    for different in ["the ", "🙂 teh ", "🙂 the !"] {
        show(&mut p, "🙂 teh");
        p.printable(" ");
        show(&mut p, different);
        assert!(p.undo().is_none());
    }
    show(&mut p, "teh");
    p.printable(" ");
    assert!(p.undo().is_none());
    show(&mut p, "the ");
    assert!(p.undo().is_none());
}

#[test]
fn manual_choices_are_validated_and_undoable() {
    let mut p = Predictor::default();
    show(&mut p, "good ");
    assert!(p.suggestions().contains(&"morning".into()));
    assert!(p.choose("anything").is_none());
    assert_eq!(p.choose("morning").unwrap().before, 0);
    show(&mut p, "good morning");
    assert_eq!(p.undo().unwrap().text, "");
    show(&mut p, "Wrold");
    assert_eq!(p.choose("World").unwrap().before, 5);
    show(&mut p, "World");
    assert_eq!(p.undo().unwrap().text, "Wrold");
    show(&mut p, "hel");
    assert!(p.suggestions().len() > 1);
    let second = p.suggestions()[1].clone();
    assert_eq!(p.choose(&second).unwrap().before, 3);
    assert!(p.choose(&second).is_none());
}

#[test]
fn protect_names_other_languages_and_nonprose() {
    for s in [
        "Teh",
        "McTeh",
        "Avery",
        "Zoë",
        "éteh",
        "foo.teh",
        "a@teh",
        "/teh",
        "a_teh",
        "it's",
        "their",
        "hello",
        "こんにちは",
    ] {
        let mut p = Predictor::default();
        show(&mut p, s);
        assert_eq!(p.printable(" ").before, 0, "{s}");
    }
    for (s, i, j) in [("teh", 2, 3), ("tehy", 3, 3), ("é", 1, 1), ("foo", 7, 7)] {
        let mut p = Predictor::default();
        p.update(s.into(), i, j, true, true);
        assert!(p.suggestions().is_empty());
        assert_eq!(p.printable(".").before, 0);
    }
}

#[test]
fn learning_needs_opt_in_and_contiguous_keyboard_input() {
    let mut p = Predictor::default();
    for enabled in [false, true] {
        if enabled {
            p.toggle_learning();
        }
        show(&mut p, "quux");
        p.printable(" ");
        show(&mut p, "quu");
        assert!(!p.suggestions().contains(&"quux".into()));
        show(&mut p, "");
        for (i, c) in "quux".char_indices() {
            p.printable(&c.to_string());
            show(&mut p, &"quux"[..=i]);
        }
        p.printable(" ");
        show(&mut p, "quu");
        assert_eq!(p.suggestions().contains(&"quux".into()), enabled);
    }
    p.forget();
    show(&mut p, "quu");
    assert!(!p.suggestions().contains(&"quux".into()));
}

#[test]
fn hints_independently_enable_completion_and_spelling() {
    let mut p = Predictor::default();
    p.update("teh".into(), 3, 3, true, false);
    assert_eq!(p.printable(" ").text, " ");
    p.update("good ".into(), 5, 5, false, true);
    assert!(p.suggestions().is_empty());
    p.update("teh".into(), 3, 3, false, true);
    assert_eq!(p.printable(" ").text, "the ");
}

#[test]
fn suggestion_contacts_do_not_retarget() {
    let mut c = Controller::default();
    let mut p = Predictor::default();
    show(&mut p, "teh");
    c.refresh_predictions(&p);
    let cell = c
        .panel
        .cells()
        .into_iter()
        .find(|c| c.key == "Suggest:the")
        .unwrap();
    let down = || {
        Input::Down(
            "test".into(),
            0,
            [(cell.x + cell.w / 2.) as i32, (cell.y + cell.h / 2.) as i32],
        )
    };
    c.process(down());
    let up = || Input::Up("test".into(), 0);
    assert!(matches!(&c.process(up())[..],[Action::Suggest(word)] if word=="the"));
    c.process(down());
    show(&mut p, "wiht");
    c.refresh_predictions(&p);
    assert!(c.process(up()).is_empty());
}

#[test]
fn learning_toggle_keeps_the_caret_and_erases_personal_choices_when_disabled() {
    let mut p = Predictor::default();
    show(&mut p, "name ");
    p.toggle_learning();
    for (i, c) in "zorblax".char_indices() {
        p.printable(&c.to_string());
        show(&mut p, &format!("name {}", &"zorblax"[..=i]));
    }
    p.printable(" ");
    show(&mut p, "zor");
    assert_eq!(p.suggestions()[0], "zorblax");
    p.toggle_learning();
    assert!(!p.suggestions().contains(&"zorblax".into()));
    p.toggle_learning();
    assert!(!p.suggestions().contains(&"zorblax".into()));
}

#[test]
fn interrupted_two_step_replacement_drops_undo() {
    let mut p = Predictor::default();
    show(&mut p, "one teh");
    p.printable(" ");
    show(&mut p, "one ");
    show(&mut p, "one two");
    show(&mut p, "one the ");
    assert!(p.undo().is_none());
}
