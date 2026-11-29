//! Preview against the pointer's screen; change durable ownership only on release.
use super::*;

impl App {
    pub(in crate::compositor::layout_editor) fn layout_output_geometry(
        &self,
    ) -> BTreeMap<String, Rect> {
        self.capture_outputs()
            .into_iter()
            .filter_map(|output| {
                self.frame_output_rect(&output.name)
                    .map(|rect| (output.name, rect))
            })
            .collect()
    }

    pub(in crate::compositor::layout_editor) fn cancel_layout_drag_on_output_change(&mut self) {
        if self.layout_editor.drag.as_ref().is_some_and(|drag| {
            drag.popup_epoch != self.layout_editor.popup_epoch
                || drag.outputs != self.layout_output_geometry()
        }) {
            // A disconnected output must keep its last committed arrangement,
            // not the intermediate pose from an interrupted pointer sequence.
            self.cancel_layout_drag();
        }
    }

    pub(in crate::compositor::layout_editor) fn layout_drag_output(&self, drag: &Drag) -> String {
        let point = Point {
            x: self.pointer_location.x,
            y: self.pointer_location.y,
        };
        self.layout_output_geometry()
            .into_iter()
            .find(|(_, view)| contains(*view, point))
            .map(|(output, _)| output)
            .unwrap_or_else(|| drag.target.output.clone())
    }

    pub(in crate::compositor::layout_editor) fn layout_preview_output(&self) -> Option<String> {
        let session = self.layout_editor.session.as_ref()?;
        self.layout_editor
            .drag
            .as_ref()
            .filter(|drag| drag.moved)
            .map(|drag| self.layout_drag_output(drag))
            .or_else(|| {
                session
                    .selected
                    .as_ref()
                    .map(|target| target.output.clone())
            })
            .or_else(|| Some(session.output.clone()))
    }

    pub(super) fn transfer_layout_drag(&mut self, drag: &Drag, output: &str) -> Option<Drag> {
        let mut source = self.layout_editor.layouts.get(&drag.target.output)?.clone();
        let mut destination = self.layout_editor.layouts.get(output)?.clone();
        let canonical = self.canonical_layout_target(&drag.target.target);
        let moved = source
            .transfer_target_to(&canonical, &mut destination)
            .ok()?;
        self.layout_editor
            .layouts
            .insert(drag.target.output.clone(), source);
        self.layout_editor
            .layouts
            .insert(output.into(), destination);
        let mut moved_drag = drag.clone();
        moved_drag.target = Target {
            output: output.into(),
            target: moved,
        };
        self.layout_editor.session.as_mut()?.selected = Some(moved_drag.target.clone());
        self.layout_editor.placed = self.frame_placements();
        Some(moved_drag)
    }
}
