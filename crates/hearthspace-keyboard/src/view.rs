//! Keycaps share geometry with the interaction engine.
use super::State;
use hearthspace_keyboard_engine::{Cell, MODS, Mode, Page, Panel, Role};
use hearthspace_ui_components::{
    ButtonSurface, Palette, button_surface,
    icons::{Icon, icon},
    semantic_button,
};
use xilem::WindowOptionsExtLinux;
use xilem::{
    AnyWidgetView, WidgetView, WindowId, WindowView,
    dpi::LogicalSize,
    masonry::{
        layout::{AsUnit, UnitPoint},
        properties::LineBreaking,
    },
    style::Style,
    view::{flex_row, label, sized_box, transformed, zstack},
};

type View = Box<AnyWidgetView<State>>;

fn caption(panel: &Panel, key: &str) -> String {
    if let Some(picker) = &panel.emoji
        && key == "Clear"
    {
        return if picker.query.is_empty() {
            "Search emoji".into()
        } else {
            format!("{}  ×", picker.query)
        };
    }
    if let Some(page) = &panel.history {
        if key == "History title" {
            return if page.total == 0 {
                "History".into()
            } else {
                format!("History  {}/{}", page.selected + 1, page.total)
            };
        }
        if let Some(id) = key
            .strip_prefix("Clip:")
            .and_then(|s| s.parse::<u64>().ok())
            && let Some((_, text)) = page.rows.iter().find(|(row, _)| *row == id)
        {
            return text.clone();
        }
    }
    if let Some(word) = key.strip_prefix("Suggest:") {
        return word.to_owned();
    }
    match key {
        "Copy" if matches!(panel.mods, 2 | 3) => "Clean copy",
        "Paste" if matches!(panel.mods, 2 | 3) => "Clean paste",
        "Dock" => "Docked",
        "Float" => "Floating",
        "Enter" => "↵",
        "Back" => "⌫",
        "Shift" => "⇧",
        "Super" => "❖",
        "Space" => "English",
        "Emoji" => "☺",
        "Previous" => "◀|",
        "Play/Pause" => {
            if panel.playing {
                "Ⅱ"
            } else {
                "▶"
            }
        }
        "Track" => {
            return if panel.title.is_empty() {
                "Media".into()
            } else {
                panel
                    .title
                    .chars()
                    .take(if panel.key_width() < 520. { 8 } else { 23 })
                    .collect()
            };
        }
        "Skip" => "|▶",
        "Dim" => "☀−",
        "Bright" => "☀+",
        "Mute" => "Muted",
        "Group" => return panel.category_name(),
        "Clear" if panel.mods == hearthspace_keyboard_engine::CTRL_SHIFT => "U+",
        "Clear" => {
            return if panel.search.is_empty() {
                "Search".into()
            } else {
                panel.search.clone()
            };
        }
        "Prev" => "‹",
        "Next" => "›",
        "Select" => "All",
        "Move" => "━━━━━━",
        k if k.len() == 1 && panel.mods & 8 != 0 => return k.to_uppercase(),
        k => k,
    }
    .into()
}
fn view(panel: &Panel, c: &Cell, p: Palette) -> View {
    let key = c.key.as_str();
    let compact = panel.key_width() < 600.;
    let special = MODS.contains(&key) || matches!(key, "Enter" | "Back" | "ABC" | "123" | "#+=");
    let selected = matches!(
        (panel.mode, key),
        (Mode::Dock, "Dock")
            | (Mode::Split, "Split")
            | (Mode::Float, "Float")
            | (Mode::OneHanded, "One-handed")
    );
    let latched = MODS
        .iter()
        .position(|k| *k == key)
        .is_some_and(|i| panel.mods & (1 << i) != 0);
    let disabled = match key {
        "Next" if panel.emoji.is_some() => panel.emoji.as_ref().is_some_and(|p| !p.more),
        "Prev" if panel.emoji.is_some() => panel.emoji.as_ref().is_some_and(|p| p.offset == 0),
        "Clear all" => panel.history.as_ref().is_some_and(|p| p.total == 0),
        "Next" if panel.history.is_some() => panel.history.as_ref().is_some_and(|p| {
            p.selected / hearthspace_keyboard_engine::HISTORY_ROWS + 1
                >= p.total.div_ceil(hearthspace_keyboard_engine::HISTORY_ROWS)
        }),
        "Prev" if panel.history.is_some() => panel
            .history
            .as_ref()
            .is_some_and(|p| p.selected < hearthspace_keyboard_engine::HISTORY_ROWS),
        "Previous" => !panel.media[0],
        "Play/Pause" => !panel.media[1],
        "Skip" => !panel.media[2],
        _ => false,
    };
    let active = key == "Enter"
        || latched
        || (!disabled && panel.pressed.contains(&c.key) && !key.is_empty());
    let hovered = panel.hover.as_deref() == Some(key) && !disabled && !active;
    let highlighted = panel.history.as_ref().is_some_and(|page| {
        page.rows
            .get(page.selected % hearthspace_keyboard_engine::HISTORY_ROWS)
            .is_some_and(|(id, _)| key == format!("Clip:{id}"))
    });
    let marked = panel
        .emoji
        .as_ref()
        .is_some_and(|p| p.results.get(p.selected) == Some(&c.key))
        || highlighted
        || (hovered && c.role == Role::Hint)
        || selected
        || (key == "Layout" && panel.menu)
        || (key == "Emoji" && panel.page == Page::Emoji);
    let bg = if active {
        p.accent_base
    } else if marked {
        p.accent_soft
    } else if special
        || c.role == Role::Switch
        || matches!(key, "Edit" | "Done" | "History" | "Paste" | "Gap+" | "Gap−")
    {
        p.utility_key()
    } else if matches!(c.role, Role::Key | Role::Backdrop) {
        p.surface_raised
    } else {
        p.surface.with_alpha(0.)
    };
    let fg = if active {
        p.accent_ink
    } else if marked {
        p.accent_strong
    } else if disabled {
        p.muted.with_alpha(0.4)
    } else if matches!(key, "Space" | "Move" | "Hand" | "Clear") {
        p.muted
    } else {
        p.text
    };
    let glyph = match key {
        "Enter" => Some(Icon::CornerDownLeft),
        "Back" => Some(Icon::Backspace),
        "Layout" => Some(Icon::FrameLayout),
        "Hide" => Some(Icon::ChevronDown),
        "Hand" => Some(if panel.left {
            Icon::ChevronRight
        } else {
            Icon::ChevronLeft
        }),
        "Mute" => Some(Icon::VolumeMuted),
        _ => None,
    };
    let title = caption(panel, key);
    let size = match key {
        _ if panel.emoji.is_some() && c.role == Role::Key => 30.,
        "History title" | "Clear all" | "History" if compact => 11.,
        _ if key.starts_with("Clip:") => 15.,
        _ if key.starts_with("Suggest:") => (c.w * 1.4 / title.len() as f64).clamp(9., 16.),
        "Space" if compact => 10.,
        "Shift" | "Back" | "Super" | "Emoji" => 21.,
        "Enter" => 20.,
        _ if c.role == Role::Hint => 21.,
        _ if c.role == Role::Tool
            && key.chars().next().is_some_and(|c| c as u32 >= 0x2600)
            && !matches!(key, "Dim" | "Bright") =>
        {
            22.
        }
        _ if c.role != Role::Key => 13.,
        _ if special || key == "Space" => (panel.key_width() * 0.017).clamp(11., 17.),
        _ => (panel.key_width() * 0.024).clamp(15., 28.),
    };
    let content: View = if let Some(kind) = glyph {
        icon(kind, if key == "Hand" { 24. } else { 18. })
            .color(fg)
            .boxed()
    } else if key == "Dots" {
        let which = match panel.page {
            Page::Media => 0,
            Page::Navigation => 1,
            _ => 2,
        };
        flex_row(
            (0..3)
                .map(|i| {
                    label("●")
                        .text_size(if compact { 6. } else { 9. })
                        .color(if i == which {
                            p.accent_base
                        } else {
                            p.control_track
                        })
                })
                .collect::<Vec<_>>(),
        )
        .gap(if compact { 1.px() } else { 4.px() })
        .boxed()
    } else {
        let text = if selected {
            format!("✓  {title}")
        } else {
            title.clone()
        };
        let glyphs = if panel.emoji.is_some() && c.role == Role::Key {
            1
        } else {
            text.chars().count().max(1)
        };
        let size = size.min(c.h * 0.78).min(c.w * 1.65 / glyphs as f64).max(7.);
        label(text)
            .font(if panel.emoji.is_some() && c.role == Role::Key {
                "Noto Color Emoji"
            } else {
                "Liberation Sans"
            })
            .text_size(size as f32)
            .line_break_mode(LineBreaking::Clip)
            .color(fg)
            .boxed()
    };
    let name = match key {
        _ if panel.emoji.is_some() && c.role == Role::Key => {
            hearthspace_keyboard_engine::EmojiPicker::name(key).unwrap_or(key)
        }
        "Copy" | "Paste" if matches!(panel.mods, 2 | 3) => title.as_str(),
        "Dots" => "Switch toolbar",
        "Layout" => "Keyboard layout",
        "Hand" if panel.left => "Move keyboard to the right",
        "Hand" => "Move keyboard to the left",
        "Clear" => "Clear emoji search",
        "Hide" => "Hide keyboard",
        k if k.starts_with("Clip:") => title.as_str(),
        k => k.strip_prefix("Suggest:").unwrap_or(k),
    };
    let control = button_surface(
        semantic_button(
            content,
            name,
            MODS.contains(&key).then_some(latched),
            |_: &mut State| {},
        )
        .background_color(bg)
        .border_color(if marked || hovered {
            p.accent_border
        } else {
            p.border.with_alpha(0.)
        })
        .border_width(if marked || hovered { 1.px() } else { 0.px() })
        .padding(0.px())
        .width(c.w.px())
        .height(c.h.px())
        .corner_radius(10.px()),
        if active {
            ButtonSurface::Primary
        } else if c.role == Role::Key {
            ButtonSurface::Raised
        } else {
            ButtonSurface::Bare
        },
        active,
    );
    let cap = sized_box(control)
        .fixed_width(c.w.px())
        .fixed_height(c.h.px());
    transformed(cap).translate((c.x, c.y)).boxed()
}

pub(super) fn window(id: WindowId, panel: &Panel, p: Palette) -> WindowView<State> {
    let mut layers = vec![];
    for cell in panel.cells() {
        if matches!(cell.role, Role::Key | Role::Backdrop) {
            layers.push(
                transformed(
                    sized_box(label(""))
                        .fixed_width(cell.w.px())
                        .fixed_height(cell.h.px())
                        .background_color(p.border.with_alpha(0.08))
                        .corner_radius(10.px()),
                )
                .translate((cell.x, cell.y + 2.))
                .boxed(),
            );
        }
        layers.push(view(panel, &cell, p));
        if cell.role == Role::Key
            && panel.key_width() >= 600.
            && cell.key.len() == 1
            && let Some(i) = "qwertyuiop".find(&cell.key)
        {
            layers.push(
                transformed(
                    label(((i + 1) % 10).to_string())
                        .text_size((panel.key_width() * 0.011).clamp(9., 13.) as f32)
                        .color(p.muted),
                )
                .translate((cell.x + cell.w * 0.9 - 8., cell.y + cell.h * 0.07))
                .boxed(),
            );
        }
    }
    let w = panel.width as f64;
    let h = panel.height as f64;
    if !panel.trail.is_empty() {
        use xilem::masonry::{
            imaging::Painter,
            kurbo::{BezPath, Cap, Circle, Join, Stroke},
        };
        let points = panel.trail.clone();
        let trail = xilem::view::canvas(move |_: &mut State, _, scene, _| {
            let mut path = BezPath::new();
            for (i, &[x, y]) in points.iter().enumerate() {
                let pt = (x as f64, y as f64);
                if i == 0 {
                    path.move_to(pt)
                } else {
                    path.line_to(pt)
                }
            }
            let mut painter = Painter::new(scene);
            let stroke = Stroke::new(7.).with_caps(Cap::Round).with_join(Join::Round);
            painter
                .stroke(&path, &stroke, p.accent_base.with_alpha(0.75))
                .draw();
            if let Some(&[x, y]) = points.last() {
                painter
                    .fill(Circle::new((x as f64, y as f64), 10.), p.accent_base)
                    .draw();
            }
        });
        layers.push(
            sized_box(trail)
                .fixed_width(w.px())
                .fixed_height(h.px())
                .boxed(),
        );
    }
    let content = sized_box(zstack(layers).alignment(UnitPoint::TOP_LEFT))
        .fixed_width(w.px())
        .fixed_height(h.px());
    let app_id = panel.id.clone();
    let size = LogicalSize::new(w, h);
    xilem::window(id, "Keyboard", content)
        .with_options(move |options| {
            options
                .with_name(&app_id, &app_id)
                .with_transparent(true)
                .with_decorations(false)
                .with_resizable(false)
                .with_initial_inner_size(size)
                .with_min_inner_size(size)
                .with_max_inner_size(size)
                .on_close(|_| {})
        })
        .with_base_color(p.surface)
}
