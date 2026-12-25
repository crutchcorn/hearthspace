//! Deterministic paired replay. Each trial starts with the same correct
//! prefix, so an earlier miss cannot change the next comparison.
use hearthspace_keyboard_engine::{Action, Controller, Input, prediction::Predictor};

const SAMPLES: [(&str, &str); 3] = [
    (
        "prose",
        "the children were playing outside when the rain began. please bring another chair and put it beside the window. i thought we could walk through the garden before dinner. she will write a letter about their journey home.",
    ),
    (
        "names",
        "Theodore Thalia Thomas Rhys Priya Uma James Audrey Chandra Xavier Ellis Grace Shreya Louis Andrea Mateo Tobias Fatima Eleanor Willow Morgan Amelia George Daphne Sage",
    ),
    (
        "code",
        "fn thread_count(value: usize) -> usize { let mut result = 0; for item in values.iter() { result += item.length(); } return result; } const theKey = getKeyboardState(); if (user.isActive) sendRequest();",
    ),
];

fn tap(c: &mut Controller, point: [i32; 2], fixed: bool) -> Option<String> {
    c.panel.fixed_targets = fixed;
    c.process(Input::Down("touch".into(), 0, point));
    c.process(Input::Up("touch".into(), 0))
        .into_iter()
        .find_map(|a| match a {
            Action::Printable(s, ..) => Some(s),
            _ => None,
        })
}

fn main() {
    let lower = SAMPLES[1].1.to_ascii_lowercase();
    for (label, text) in SAMPLES
        .into_iter()
        .chain([("lowercase names", lower.as_str())])
    {
        let mut p = Predictor::default();
        let mut c = Controller::default();
        let mut counts = [0; 5];
        for (i, ch) in text
            .char_indices()
            .filter(|(_, ch)| ch.is_ascii_alphabetic())
        {
            p.update(text[..i].into(), i as u32, i as u32, true, true);
            c.refresh_predictions(&p);
            let expected = ch.to_ascii_lowercase().to_string();
            let key = c
                .panel
                .cells()
                .into_iter()
                .find(|k| k.key == expected)
                .unwrap();
            // Sweep both axes from the intended center through the gap and
            // into the neighboring key. Only letter strikes enter the error rate.
            for (dx, dy) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                for step in 0..=14 {
                    let drift = step as f64 * 0.05;
                    let point = [
                        (key.x + key.w * (0.5 + drift * dx)).round() as i32,
                        (key.y + key.h * (0.5 + drift * dy)).round() as i32,
                    ];
                    if !c
                        .panel
                        .hit(point[0], point[1])
                        .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase())
                    {
                        continue;
                    }
                    let fixed = tap(&mut c, point, true).unwrap() == expected;
                    let smart = tap(&mut c, point, false).unwrap() == expected;
                    counts[0] += 1;
                    counts[1] += usize::from(!fixed);
                    counts[2] += usize::from(!smart);
                    counts[3] += usize::from(!fixed && smart);
                    counts[4] += usize::from(fixed && !smart);
                }
            }
        }
        println!("{label}: [taps, fixed errors, smart errors, repaired, introduced] {counts:?}");
    }
}
