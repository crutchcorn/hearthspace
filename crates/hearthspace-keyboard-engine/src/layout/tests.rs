use super::*;
#[test]
fn all_key_centers_route_correctly_in_both_hands_and_across_pages() {
    for width in [320, 390, 720, 1280, 2560] {
        for mode in [Mode::Dock, Mode::Split, Mode::OneHanded, Mode::Float] {
            for left in [true, false] {
                for page in [
                    Page::Letters,
                    Page::Navigation,
                    Page::Edit,
                    Page::Media,
                    Page::Emoji,
                ] {
                    let p = Panel {
                        mode,
                        left,
                        width,
                        page,
                        ..Default::default()
                    };
                    for c in p.cells() {
                        assert!(c.x >= 0. && c.x + c.w <= width as f64 + 0.01, "{c:?}");
                        assert_eq!(
                            p.hit((c.x + 0.5 * c.w) as i32, (c.y + 0.5 * c.h) as i32)
                                .as_deref(),
                            Some(c.key.as_str()),
                            "{c:?} in {mode:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn history_controls_and_all_rows_are_reachable_in_every_mode() {
    for width in [320, 390, 720, 1280, 2560] {
        for mode in [Mode::Dock, Mode::Split, Mode::OneHanded, Mode::Float] {
            let panel = Panel {
                width,
                mode,
                history: Some(crate::HistoryPage {
                    selected: 0,
                    total: 5,
                    rows: (1..=4).map(|id| (id, format!("copy {id}"))).collect(),
                }),
                ..Panel::default()
            };
            let cells = panel.cells();
            for name in [
                "Done",
                "Clear all",
                "Prev",
                "Next",
                "Clip:1",
                "Clip:2",
                "Clip:3",
                "Clip:4",
            ] {
                let c = cells.iter().find(|c| c.key == name).unwrap();
                assert_eq!(
                    panel
                        .hit((c.x + c.w / 2.) as i32, (c.y + c.h / 2.) as i32)
                        .as_deref(),
                    Some(name)
                );
            }
        }
    }
}
