use super::*;
use smithay::wayland::input_method::InputMethodSeat;

impl Keyboard {
    pub(super) fn place_on_output(
        &mut self,
        outputs: &[super::super::capture::OutputMetadata],
        pointer: Location,
    ) {
        let at = |point| {
            outputs.iter().find(|o| {
                Rectangle::new(
                    (o.logical_x, o.logical_y).into(),
                    (o.logical_width, o.logical_height).into(),
                )
                .contains(point)
            })
        };
        let target = self
            .cursor
            .and_then(|rect| at(rect.loc))
            .or_else(|| {
                outputs
                    .iter()
                    .find(|o| self.output.as_ref() == Some(&o.name))
            })
            .or_else(|| at(self.anchor.unwrap_or(pointer)))
            .or_else(|| outputs.first());
        if let Some(o) = target {
            // A replacement connector may have exactly the same coordinates.
            // Its contacts must still belong to the old surface until release.
            if self.output.as_ref() != Some(&o.name) {
                if self.output.is_some() {
                    self.cancel_touches();
                    self.dirty = true;
                }
                self.output = Some(o.name.clone());
            }
            self.place(
                (o.logical_x, o.logical_y).into(),
                o.logical_width,
                o.logical_height,
            );
        } else {
            self.hide();
        }
    }
}

impl App {
    pub(super) fn editor_cursor(&self) -> Option<Rectangle<i32, Logical>> {
        let (_, Some(rect)) = self._seat.input_method().context()? else {
            return None;
        };
        let focus = self._seat.text_input().focus()?;
        let index = self.window_index_for_surface(&focus)?;
        let pose = self.window_projection(index);
        // Discard malformed or off-surface geometry before doing integer arithmetic.
        let loc = pose.surface_to_screen(rect.loc.to_f64()).to_i32_round();
        if !pose.bounds.contains(loc) || rect.size.w < 0 || rect.size.h < 0 {
            return None;
        }
        let size = rect.size.to_f64().upscale(pose.scale).to_i32_ceil::<i32>();
        Some(Rectangle::new(
            loc,
            (
                size.w.clamp(1, pose.bounds.size.w),
                size.h.clamp(1, pose.bounds.size.h),
            )
                .into(),
        ))
    }
}

// Prefer the user's position. If covered, choose the nearest free side of
// the caret without writing the temporary displacement back to preferences.
pub(super) fn avoid(
    panel: Rectangle<i32, Logical>,
    area: Rectangle<i32, Logical>,
    cursor: Rectangle<i32, Logical>,
) -> Location {
    if !panel.overlaps(cursor) {
        return panel.loc;
    }
    let (x, y) = (panel.loc.x, panel.loc.y);
    [
        (x, cursor.loc.y - panel.size.h - 8),
        (x, cursor.loc.y + cursor.size.h + 8),
        (cursor.loc.x - panel.size.w - 8, y),
        (cursor.loc.x + cursor.size.w + 8, y),
    ]
    .into_iter()
    .map(Location::from)
    .filter(|&loc| area.contains_rect(Rectangle::new(loc, panel.size)))
    .min_by_key(|loc| loc.x.abs_diff(x) + loc.y.abs_diff(y))
    .unwrap_or(panel.loc)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_moves_float_only_while_obstructed() {
        let mut keyboard = Keyboard::default();
        keyboard.panel.mode = Mode::Float;
        let origin = (-1280, 0).into();
        keyboard.cursor = Some(Rectangle::new((-1100, 205).into(), (1, 20).into()));
        keyboard.place(origin, 1280, 800);
        assert_eq!(keyboard.origin, (-1230, 233).into());
        keyboard.cursor = None;
        keyboard.place(origin, 1280, 800);
        assert_eq!(keyboard.origin, (-1230, 120).into());
    }

    #[test]
    fn mixed_density_outputs_follow_the_editor_and_retire_previous_contacts() {
        use super::super::super::capture::OutputMetadata;
        use hearthspace_ipc::OutputScale;
        let output = |name: &str, x, scale: OutputScale| OutputMetadata {
            name: name.into(),
            width: 1920,
            height: 1200,
            scale,
            logical_x: x,
            logical_y: 0,
            logical_width: scale.logical(1920),
            logical_height: scale.logical(1200),
            transform: "normal",
            frame_id: 0,
        };
        let screens = [
            output("left", -1280, OutputScale::quarters(6)),
            output("right", 0, OutputScale::ONE),
        ];
        let mut k = Keyboard {
            visible: true,
            anchor: Some((-1, 400).into()),
            ..Default::default()
        };
        let pointer = (100, 300).into();
        k.place_on_output(&screens, pointer);
        assert_eq!(k.output.as_deref(), Some("left"));
        assert_eq!(k.origin, (-1280, 456).into());
        assert_eq!((k.panel.width, k.panel.height), (1280, 344));
        k.held.insert(("test".into(), Some(2).into()), true);
        k.cursor = Some(Rectangle::new((0, 250).into(), (1, 20).into()));
        k.place_on_output(&screens, pointer);
        assert_eq!(k.output.as_deref(), Some("right"));
        assert_eq!(k.origin, (0, 770).into());
        assert_eq!(k.panel.width, 1920);
        assert_eq!(k.held.values().next(), Some(&false));
        k.place_on_output(&screens[..1], pointer);
        assert_eq!(k.output.as_deref(), Some("left"));
        let replacement = [output("replacement", -1280, OutputScale::quarters(6))];
        k.held.insert(("test".into(), Some(3).into()), true);
        k.place_on_output(&replacement, pointer);
        assert_eq!(k.output.as_deref(), Some("replacement"));
        assert!(k.held.values().all(|held| !held));
        k.place_on_output(&[], pointer);
        assert!(!k.visible);
    }

    #[test]
    fn dock_reserves_only_the_target_output_and_releases_it_on_hide() {
        use crate::compositor::{CalloopData, frame_callbacks::test_support::app::new_app};
        use smithay::reexports::calloop::EventLoop;
        let display = wayland_server::Display::<App>::new().unwrap();
        let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
        let mut app = new_app(&display.handle(), event_loop.handle());
        let outputs = app.capture_outputs();
        let left = app.output_logical_rect_for_name(Some("A")).unwrap();
        let right = app.output_logical_rect_for_name(Some("B")).unwrap();
        app.soft.visible = true;
        app.soft.place_on_output(&outputs, (850, 200).into());
        assert_eq!(app.above_keyboard(left), left);
        assert_eq!(app.above_keyboard(right).size.h, 290);
        app.soft.cursor = Some(Rectangle::new((10, 10).into(), (1, 16).into()));
        app.soft.place_on_output(&outputs, (850, 200).into());
        assert_eq!(app.above_keyboard(right), right);
        assert_eq!(app.above_keyboard(left).size.h, 290);
        app.soft.hide();
        assert_eq!(app.above_keyboard(left), left);
    }
}
