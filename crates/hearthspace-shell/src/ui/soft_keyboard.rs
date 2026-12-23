//! Paint only. The seat owns contacts, including releases outside this surface.
use super::{popup, state::ShellState};
use hearthspace_common::soft_keyboard::{MODS, Panel};
use hearthspace_ui_components::{ButtonSurface, button_surface};
use xilem::{
    WindowId, WindowView,
    dpi::LogicalSize,
    masonry::{layout::AsUnit, properties::LineBreaking},
    style::Style,
    view::{button, flex_col, flex_row, label, sized_box},
};

pub(super) fn window(
    id: WindowId,
    panel: &Panel,
    palette: hearthspace_ui_components::Palette,
) -> WindowView<ShellState> {
    let rows = panel.rows();
    let h = f64::from(panel.height) / rows.len() as f64;
    let w = f64::from(panel.width);
    let content = flex_col(
        rows.into_iter()
            .map(|row| {
                let width = w / row.len() as f64;
                flex_row(
                    row.into_iter()
                        .map(|name| {
                            let active = MODS
                                .iter()
                                .position(|m| *m == name)
                                .is_some_and(|i| panel.mods & (1 << i) != 0)
                                || name == format!("{:?}", panel.mode);
                            let size = (width * 1.6 / name.chars().count().max(2) as f64)
                                .min(h * 0.5)
                                .clamp(8., 20.);
                            sized_box(button_surface(
                                button(
                                    label(name)
                                        .text_size(size as f32)
                                        .line_break_mode(LineBreaking::Clip),
                                    |_: &mut ShellState| {},
                                )
                                .background_color(if active {
                                    palette.accent
                                } else {
                                    palette.surface_raised
                                })
                                .border_color(palette.border)
                                .border_width(1.px())
                                .padding(0.px())
                                .width(width.px())
                                .height(h.px())
                                .corner_radius(5.px()),
                                ButtonSurface::Raised,
                                active,
                            ))
                            .fixed_width(width.px())
                            .fixed_height(h.px())
                        })
                        .collect::<Vec<_>>(),
                )
                .gap(0.px())
            })
            .collect::<Vec<_>>(),
    )
    .gap(0.px());
    popup::window(
        id,
        "Keyboard",
        panel.id.clone(),
        LogicalSize::new(w, panel.height.into()),
        content,
        |_| {},
    )
    .with_base_color(palette.app_background)
}
