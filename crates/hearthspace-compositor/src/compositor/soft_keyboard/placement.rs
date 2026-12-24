use super::*;
use smithay::wayland::input_method::InputMethodSeat;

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
}
