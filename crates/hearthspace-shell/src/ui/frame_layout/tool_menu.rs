//! Primary canvas choices share one picker; compact layouts include every tool.
use super::{ShellState, focus};
use crate::ui::{quick_panel::Kind, search_focus::Record, state::ShellOutputInstance};
use hearthspace_ipc::{command::CanvasTool, shortcuts::CanvasAction};
use hearthspace_ui_components::{
    self as components,
    icons::{Icon, icon},
};
use xilem::{
    AnyWidgetView, WidgetView,
    dpi::LogicalSize,
    masonry::{
        layout::AsUnit,
        properties::{LineBreaking, Padding},
    },
    style::Style,
    view::{CrossAxisAlignment, FlexExt, flex_col, flex_row, label, sized_box},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Tool(CanvasTool),
    Map,
    Keyboard,
}

impl Choice {
    fn shortcut(self) -> String {
        match self {
            Self::Tool(tool) => CanvasAction::Tool(tool).shortcut().chord(),
            Self::Map => CanvasAction::Map.shortcut().chord(),
            Self::Keyboard => "Super+F8".into(),
        }
    }
}

struct Entry {
    title: &'static str,
    glyph: Icon,
    choice: Choice,
}

const KEYBOARD: Entry = Entry {
    title: "On-screen keyboard",
    glyph: Icon::AppsGrid,
    choice: Choice::Keyboard,
};

const TOOLS: [Entry; 7] = [
    Entry {
        title: "Select desktop items",
        glyph: Icon::Cursor,
        choice: Choice::Tool(CanvasTool::Select),
    },
    Entry {
        title: "Pan canvas",
        glyph: Icon::Pan,
        choice: Choice::Tool(CanvasTool::Pan),
    },
    Entry {
        title: "Search canvas",
        glyph: Icon::Search,
        choice: Choice::Tool(CanvasTool::Search),
    },
    KEYBOARD,
    Entry {
        title: "Select window group",
        glyph: Icon::Lasso,
        choice: Choice::Tool(CanvasTool::Group),
    },
    Entry {
        title: "Change layout",
        glyph: Icon::FrameLayout,
        choice: Choice::Tool(CanvasTool::Layout),
    },
    Entry {
        title: "Canvas map",
        glyph: Icon::Map,
        choice: Choice::Map,
    },
];
const ROW_HEIGHT: f64 = 44.0;
const INSET: f64 = 6.0;
const ERROR_HEIGHT: f64 = 64.0;

fn index(tool: CanvasTool) -> usize {
    TOOLS
        .iter()
        .position(|entry| entry.choice == Choice::Tool(tool))
        .unwrap()
}

pub(in crate::ui) fn primary(state: &ShellState) -> CanvasTool {
    match state.frame_layout.snapshot.canvas_tool {
        Some(tool @ (CanvasTool::Select | CanvasTool::Pan | CanvasTool::Search)) => tool,
        _ => state
            .frame_layout
            .last_primary_tool
            .unwrap_or(CanvasTool::Select),
    }
}

pub(super) fn compact(state: &ShellState, output: &str) -> bool {
    state
        .frame_layout
        .snapshot
        .outputs
        .iter()
        .any(|item| item.output == output && item.compact)
}

fn entries(state: &ShellState, output: &str) -> &'static [Entry] {
    &TOOLS[..if compact(state, output) {
        TOOLS.len()
    } else {
        4
    }]
}

pub(in crate::ui) fn size(state: &ShellState, output: &ShellOutputInstance) -> LogicalSize<f64> {
    let mut size = LogicalSize::new(
        260.0,
        ROW_HEIGHT * entries(state, output.key()).len() as f64
            + 2.0 * INSET
            + if output.tool_error.is_some() {
                ERROR_HEIGHT
            } else {
                0.0
            },
    );
    if let Some(frame) = state
        .frame_layout
        .snapshot
        .outputs
        .iter()
        .find(|frame| frame.output == output.key())
    {
        if frame.rect.width > 0.0 {
            size.width = size.width.min((frame.rect.width - 24.0).max(1.0));
        }
        if frame.rect.height > 0.0 {
            size.height = size.height.min((frame.rect.height - 24.0).max(1.0));
        }
    }
    size
}

pub(super) fn trigger(
    state: &ShellState,
    output: &ShellOutputInstance,
    instance: &str,
    chain: &focus::Chain,
) -> impl WidgetView<ShellState> + use<> {
    let key = output.key().to_owned();
    let compact = compact(state, output.key());
    let primary = primary(state);
    let active = state.frame_layout.snapshot.canvas_tool;
    let displayed = if compact {
        active.unwrap_or(primary)
    } else {
        primary
    };
    let entry = &TOOLS[index(displayed)];
    let open = output.show_controls
        && output.quick_panel == Kind::Tools
        && super::popups::is_widget_owner(state, output.key(), instance, "tools");
    let name = if compact {
        "Canvas tools".into()
    } else {
        format!("{}, choose canvas tool", entry.title)
    };
    let selected = active == Some(displayed);
    focus::item(
        crate::ui::corner_button::focus(components::button_surface(
            components::semantic_button(
                flex_row((
                    icon(entry.glyph, 20.0),
                    icon(
                        if open {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronUp
                        },
                        6.0,
                    ),
                ))
                .gap(0.0.px()),
                name,
                Some(selected || open),
                move |state: &mut ShellState| {
                    if !compact && state.frame_layout.snapshot.canvas_tool != Some(primary) {
                        super::select_tool(state, primary);
                    } else {
                        state.toggle_quick_panel(&key, Kind::Tools);
                    }
                },
            )
            .width(44.0.px())
            .height(44.0.px())
            .padding(7.0.px())
            .corner_radius(15.0.px()),
            components::ButtonSurface::Bare,
            selected || open,
        )),
        chain,
        0,
    )
}

pub(in crate::ui) fn button(
    state: &ShellState,
    tool: CanvasTool,
) -> impl WidgetView<ShellState> + use<> {
    let entry = &TOOLS[index(tool)];
    let selected = state.frame_layout.snapshot.canvas_tool == Some(tool);
    crate::ui::corner_button::focus(components::button_surface(
        components::semantic_button(
            icon(entry.glyph, 20.0),
            entry.title,
            Some(selected),
            move |state: &mut ShellState| super::select_tool(state, tool),
        )
        .width(44.0.px())
        .height(44.0.px())
        .padding(11.0.px())
        .corner_radius(15.0.px()),
        components::ButtonSurface::Bare,
        selected,
    ))
}

pub(in crate::ui) fn panel(
    state: &ShellState,
    output: &ShellOutputInstance,
) -> impl WidgetView<ShellState> + use<> {
    let entries = entries(state, output.key());
    let active = state.frame_layout.snapshot.canvas_tool;
    let focus_index = active
        .map(index)
        .filter(|index| *index < entries.len())
        .unwrap_or_else(|| index(primary(state)));
    let palette = state.appearance.palette;
    let targets = &output.tool_menu_targets[..entries.len()];
    let size = size(state, output);
    let rows: Vec<Box<AnyWidgetView<ShellState>>> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let key = output.key().to_owned();
            let choice = entry.choice;
            let selected = active.is_some_and(|tool| choice == Choice::Tool(tool));
            let button = components::semantic_button(
                flex_row((
                    icon(entry.glyph, 18.0),
                    label(entry.title)
                        .font("Liberation Sans")
                        .text_size(12.0)
                        .line_break_mode(LineBreaking::WordWrap)
                        .flex(1.0),
                    label(choice.shortcut())
                        .text_size(11.0)
                        .color(palette.muted),
                    sized_box(icon(Icon::Check, 14.0).color(if selected {
                        palette.accent
                    } else {
                        xilem::Color::TRANSPARENT
                    }))
                    .fixed_width(14.0.px()),
                ))
                .gap(10.0.px()),
                entry.title,
                matches!(choice, Choice::Tool(_)).then_some(selected),
                move |state: &mut ShellState| {
                    if choice == Choice::Keyboard {
                        state.dismiss_panels();
                        super::submit(
                            state,
                            hearthspace_ipc::command::ShellCommand::ToggleKeyboard.wire_name(),
                        );
                    } else if let Choice::Tool(tool) = choice {
                        super::tool_selection::choose(state, &key, tool);
                    } else {
                        // A popup action continues from its original widget,
                        // rather than falling back to the first tools instance.
                        let origin = state
                            .frame_layout
                            .popup_origin
                            .clone()
                            .filter(|origin| origin.output == key);
                        let previous =
                            std::mem::replace(&mut state.frame_layout.activation_origin, origin);
                        state.dismiss_panels();
                        state.toggle_map(&key);
                        state.frame_layout.activation_origin = previous;
                    }
                },
            )
            .height(ROW_HEIGHT.px())
            .padding(Padding::from_vh(8.0.px(), 10.0.px()))
            .background_color(xilem::Color::TRANSPARENT)
            .border_width(0.0.px())
            .corner_radius(10.0.px());
            crate::ui::canvas_search::material::control(
                Record {
                    inner: button,
                    target: targets[index].clone(),
                },
                selected,
                palette,
            )
            .boxed()
        })
        .collect();
    let error = output.tool_error.as_ref().map(|error| {
        crate::ui::popup_group::group(
            error.clone(),
            label(error.clone())
                .font("Liberation Sans")
                .text_size(12.0)
                .line_break_mode(LineBreaking::WordWrap)
                .padding(8.0.px()),
        )
        .status()
        .height(ERROR_HEIGHT.px())
    });
    // Handle choice keys before they bubble to the portal's scrolling keys.
    let choices = crate::ui::search_focus::focus_on_activation(
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(0.0.px()),
        targets[focus_index].clone(),
        output.key().to_owned(),
    )
    .with_arrow_navigation(targets.to_vec())
    .with_dismiss(ShellState::dismiss_controls)
    .dismiss_directly();
    crate::ui::canvas_search::material::shell(
        sized_box(
            flex_col((
                error,
                components::touch_portal(
                    crate::ui::popup_group::group("Canvas tools", choices)
                        .without_accessibility_bounds(),
                )
                .constrain_horizontal(true)
                .must_fill(false)
                .flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(0.0.px()),
        )
        .padding(INSET.px())
        .width(size.width.px())
        .height(size.height.px()),
        palette,
    )
}
