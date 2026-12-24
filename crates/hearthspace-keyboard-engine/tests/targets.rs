use hearthspace_keyboard_engine::{Action, Controller, Input, Mode, prediction::Predictor};

fn context(c: &mut Controller, prefix: &str, complete: bool) {
    let mut predictor = Predictor::default();
    let n = prefix.len() as u32;
    predictor.update(prefix.into(), n, n, complete, true);
    c.refresh_predictions(&predictor);
}

fn point(c: &Controller, key: &str, fraction: f64) -> [i32; 2] {
    let k = c.panel.cells().into_iter().find(|k| k.key == key).unwrap();
    [
        (k.x + k.w * fraction).ceil() as i32,
        (k.y + k.h / 2.) as i32,
    ]
}

fn tap(c: &mut Controller, device: &str, at: [i32; 2]) -> Vec<Action> {
    c.process(Input::Down(device.into(), 0, at));
    c.process(Input::Up(device.into(), 0))
}
fn typed(actions: Vec<Action>) -> String {
    match &actions[..] {
        [Action::Printable(s, ..)] => s.clone(),
        _ => panic!("expected a single printable key"),
    }
}

#[test]
fn same_edge_tap_changes_only_for_a_strong_lowercase_completion() {
    let mut c = Controller::default();
    let edge = point(&c, "r", 0.);
    for (prefix, complete, expected) in [
        ("th", true, "e"),
        ("Th", true, "r"),
        ("t", true, "r"),
        ("th", false, "r"),
        ("_th", true, "r"),
        ("th", true, "e"),
    ] {
        context(&mut c, prefix, complete);
        assert_eq!(typed(tap(&mut c, "touch", edge)), expected);
        assert_eq!(typed(tap(&mut c, "", edge)), "r");
    }
    let center = point(&c, "r", 0.5);
    c.process(Input::Down("touch".into(), 0, edge));
    c.process(Input::Motion("touch".into(), 0, center));
    assert_eq!(typed(c.process(Input::Up("touch".into(), 0))), "r");
    c.process(Input::Down("touch".into(), 0, edge));
    c.refresh_predictions(&Predictor::default());
    assert_eq!(typed(c.process(Input::Up("touch".into(), 0))), "r");
}

#[test]
fn centers_and_gaps_stay_fixed_across_layouts() {
    for mode in [Mode::Dock, Mode::Float, Mode::OneHanded, Mode::Split] {
        for width in [320, 800, 1920] {
            let mut c = Controller::default();
            c.panel.mode = mode;
            c.panel.width = width;
            context(&mut c, "th", true);
            for key in 'a'..='z' {
                let name = key.to_string();
                for fraction in [0.25, 0.5, 0.75] {
                    let at = point(&c, &name, fraction);
                    assert_eq!(typed(tap(&mut c, "touch", at)), name);
                }
            }
            let [x, y] = point(&c, "r", 0.);
            assert!(tap(&mut c, "touch", [x - 2, y]).is_empty());
        }
    }
}

#[test]
fn modifiers_and_cancellation_cannot_redirect_a_contact() {
    let mut c = Controller::default();
    context(&mut c, "th", true);
    let edge = point(&c, "r", 0.);
    for (down, up) in [(true, false), (false, true), (true, true)] {
        c.process_with_modifiers(Input::Down("test".into(), 0, edge), down);
        assert_eq!(
            typed(c.process_with_modifiers(Input::Up("test".into(), 0), up)),
            "r"
        );
    }
    let ctrl = point(&c, "Ctrl", 0.5);
    tap(&mut c, "test", ctrl);
    assert!(matches!(
        &tap(&mut c, "test", edge)[..],
        [Action::Stroke(19, 1)]
    ));
    c.process(Input::Down("test".into(), 0, edge));
    c.process(Input::Cancel);
    assert!(c.process(Input::Up("test".into(), 0)).is_empty());
}

#[test]
fn toggle_survives_hide_without_changing_key_geometry() {
    let mut c = Controller::default();
    let edge = point(&c, "r", 0.);
    for fixed in [true, false] {
        c.set_smart_taps(!fixed);
        c.process(Input::Hide);
        assert_eq!(c.panel.fixed_targets, fixed);
        context(&mut c, "th", true);
        assert_eq!(point(&c, "r", 0.), edge);
        assert_eq!(
            typed(tap(&mut c, "test", edge)),
            if fixed { "r" } else { "e" }
        );
    }
}

#[test]
fn changing_target_policy_drops_a_pending_prediction() {
    let mut c = Controller::default();
    context(&mut c, "th", true);
    let edge = point(&c, "r", 0.);
    c.process(Input::Down("test".into(), 0, edge));
    c.set_smart_taps(false);
    assert_eq!(typed(c.process(Input::Up("test".into(), 0))), "r");
}
