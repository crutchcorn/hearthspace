//! Clock labels and live format choices for Change layout.
use super::ShellState;
use hearthspace_common::frame_layout::{ClockDateFormat, ClockDisplay, ClockTimeFormat};
use hearthspace_ui_components::{self as components, Palette};
use xilem::{
    AnyWidgetView, WidgetView,
    masonry::{
        imaging::Painter,
        kurbo::{Circle, Stroke},
        layout::AsUnit,
        parley::style::LineHeight,
        properties::{LineBreaking, Padding},
    },
    style::Style,
    view::{
        CrossAxisAlignment, FlexExt, canvas, flex_col, flex_row, label, radio_group, sized_box,
    },
};

const FORMATS: [(ClockDateFormat, &str); 5] = [
    (ClockDateFormat::None, "Time only"),
    (ClockDateFormat::Weekday, "Weekday"),
    (ClockDateFormat::Short, "Short date"),
    (ClockDateFormat::Numeric, "Numeric date"),
    (ClockDateFormat::Long, "Long date"),
];

pub(in crate::ui) fn preview(format: ClockDisplay) -> String {
    format_at(format, chrono::Local::now().naive_local())
}

fn format_at(format: ClockDisplay, now: chrono::NaiveDateTime) -> String {
    let time = now.format(match format.time {
        ClockTimeFormat::TwentyFourHour => "%H:%M",
        ClockTimeFormat::TwelveHour => "%-I:%M %p",
    });
    let date = match format.date {
        ClockDateFormat::None => return time.to_string(),
        ClockDateFormat::Weekday => "%a",
        ClockDateFormat::Short => "%b %-d",
        ClockDateFormat::Numeric => "%m/%d/%Y",
        ClockDateFormat::Long => "%B %-d, %Y",
    };
    format!("{} · {time}", now.format(date))
}

pub(super) fn choices<F>(
    selected: ClockDisplay,
    palette: Palette,
    on_select: F,
) -> impl WidgetView<ShellState> + use<F>
where
    F: Fn(&mut ShellState, ClockDateFormat) + Clone + Send + Sync + 'static,
{
    let rows: Vec<Box<AnyWidgetView<ShellState>>> = FORMATS
        .into_iter()
        .map(|(format, title)| {
            let on_select = on_select.clone();
            let checked = selected.date == format;
            let indicator = sized_box(canvas(move |_: &mut ShellState, _, scene, _| {
                let mut painter = Painter::new(scene);
                let color = if checked {
                    palette.accent
                } else {
                    palette.muted
                };
                painter
                    .fill(Circle::new((7.0, 7.0), 6.5), palette.surface_control)
                    .draw();
                painter
                    .stroke(Circle::new((7.0, 7.0), 6.0), &Stroke::new(1.0), color)
                    .draw();
                if checked {
                    painter
                        .fill(Circle::new((7.0, 7.0), 4.0), palette.accent)
                        .draw();
                }
            }))
            .fixed_width(14.0.px())
            .fixed_height(14.0.px());
            // The browser's Linux sans-serif resolves to Liberation Sans; its
            // default digits are tabular, keeping these live time samples aligned.
            let text = |text| {
                label(text)
                    .font("Liberation Sans")
                    .text_size(12.0)
                    .line_height(LineHeight::FontSizeRelative(1.4))
                    .line_break_mode(LineBreaking::WordWrap)
            };
            let content = flex_row((
                indicator,
                flex_col((
                    text(title.to_string()).color(if checked {
                        palette.accent
                    } else {
                        palette.text
                    }),
                    text(preview(ClockDisplay {
                        date: format,
                        ..selected
                    }))
                    .color(palette.muted),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(3.0.px())
                .flex(1.0),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(10.0.px());
            let choice = components::semantic_radio_button(
                content,
                title,
                checked,
                move |state: &mut ShellState| on_select(state, format),
            )
            .height(52.0.px())
            .padding(Padding::from_vh(8.0.px(), 10.0.px()))
            .corner_radius(15.0.px())
            .background_color(xilem::Color::TRANSPARENT)
            .border_width(0.0.px());
            crate::ui::canvas_search::material::choice(choice, checked, palette).boxed()
        })
        .collect();
    radio_group(
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(0.0.px()),
    )
}

pub(super) fn time_choices<F>(
    selected: ClockTimeFormat,
    palette: Palette,
    narrow: bool,
    on_select: F,
) -> impl WidgetView<ShellState> + use<F>
where
    F: Fn(&mut ShellState, ClockTimeFormat) + Clone + Send + Sync + 'static,
{
    let choice = |format, name: &'static str| {
        let checked = selected == format;
        let on_select = on_select.clone();
        let button = components::semantic_radio_button(
            label(if narrow && format == ClockTimeFormat::TwelveHour {
                "12-hour\n(AM/PM)"
            } else {
                name
            })
            .text_alignment(xilem::TextAlign::Center)
            .font("Liberation Sans")
            .text_size(12.0)
            .color(if checked {
                palette.accent_strong
            } else {
                palette.text
            })
            .line_break_mode(LineBreaking::WordWrap),
            name,
            checked,
            move |state: &mut ShellState| on_select(state, format),
        )
        .height(44.0.px())
        .padding(Padding::from_vh(4.0.px(), 2.0.px()))
        .corner_radius(15.0.px())
        .background_color(xilem::Color::TRANSPARENT)
        .border_width(0.0.px());
        crate::ui::canvas_search::material::choice(button, checked, palette).flex(1.0)
    };
    radio_group(
        flex_row((
            choice(ClockTimeFormat::TwentyFourHour, "24-hour"),
            choice(ClockTimeFormat::TwelveHour, "12-hour (AM/PM)"),
        ))
        .gap(4.0.px()),
    )
}

#[test]
fn twelve_hour_clock_handles_midnight_noon_and_afternoon_with_or_without_date() {
    let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
    for (hour, expected) in [
        (0, "12:05 AM"),
        (9, "9:05 AM"),
        (12, "12:05 PM"),
        (17, "5:05 PM"),
    ] {
        let now = day.and_hms_opt(hour, 5, 0).unwrap();
        let format = ClockDisplay {
            time: ClockTimeFormat::TwelveHour,
            ..Default::default()
        };
        assert_eq!(format_at(format, now), expected);
        assert_eq!(
            format_at(
                ClockDisplay {
                    date: ClockDateFormat::Numeric,
                    ..format
                },
                now
            ),
            format!("01/02/2026 · {expected}")
        );
        assert_eq!(
            format_at(ClockDisplay::default(), now),
            format!("{hour:02}:05")
        );
    }
}
