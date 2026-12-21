//! Helpers for tests that discover widgets through accessibility instead of tags.
//!
//! Masonry 0.5's convenience helpers take preassigned WidgetTags. Our semantic
//! finders discover live WidgetIds; these helpers use the same real tree/input.
use accesskit_consumer::NodeRef;
use masonry::{
    accesskit::{Action, ActionRequest, NodeId, TreeId},
    core::{Widget, WidgetId, pointer::PointerButton},
    testing::TestHarness,
};

pub trait HarnessExt {
    fn access_node_by_id(&self, id: WidgetId) -> Option<NodeRef<'_>>;
    fn focus_on_id(&mut self, id: Option<WidgetId>);
    fn mouse_move_to_id(&mut self, id: WidgetId);
    fn mouse_move_to_unchecked_id(&mut self, id: WidgetId);
    fn mouse_click_on_id(&mut self, id: WidgetId, button: Option<PointerButton>);
    fn scroll_into_view_by_id(&mut self, id: WidgetId);
}

impl<W: Widget> HarnessExt for TestHarness<W> {
    fn access_node_by_id(&self, id: WidgetId) -> Option<NodeRef<'_>> {
        self.access_tree()
            .state()
            .node_by_tree_local_id(NodeId::from(id), TreeId::ROOT)
    }

    #[track_caller]
    fn focus_on_id(&mut self, id: Option<WidgetId>) {
        if let Some(id) = id {
            let widget = self.get_widget_with_id(id);
            assert!(
                !widget.ctx().is_stashed(),
                "Cannot focus stashed widget {id}"
            );
            assert!(
                !widget.ctx().is_disabled(),
                "Cannot focus disabled widget {id}"
            );
        }
        assert!(
            self.render_root().focus_on(id),
            "Widget {id:?} refused focus"
        );
        // Flush harness signals using its public mutation boundary. The no-op
        // edit leaves the widget state untouched and processes focus actions.
        self.edit_root_widget(|_| {});
    }

    #[track_caller]
    fn mouse_move_to_id(&mut self, id: WidgetId) {
        let widget = self.get_widget_with_id(id);
        assert!(
            widget.ctx().accepts_pointer_interaction(),
            "Widget {id} is not interactive"
        );
        assert!(!widget.ctx().is_stashed(), "Widget {id} is stashed");
        let center = widget.ctx().window_transform() * widget.ctx().border_box().center();
        let hit = self
            .render_root()
            .get_subwindow_root(0)
            .find_widget_under_pointer(center)
            .map(|widget| widget.id());
        assert_eq!(hit, Some(id), "Widget {id} is not visible at its center");
        self.mouse_move(center);
    }

    #[track_caller]
    fn mouse_move_to_unchecked_id(&mut self, id: WidgetId) {
        let widget = self.get_widget_with_id(id);
        assert!(!widget.ctx().is_stashed(), "Widget {id} is stashed");
        let center = widget.ctx().window_transform() * widget.ctx().border_box().center();
        self.mouse_move(center);
    }

    fn mouse_click_on_id(&mut self, id: WidgetId, button: Option<PointerButton>) {
        self.mouse_move_to_id(id);
        self.mouse_button_press(button);
        self.mouse_button_release(button);
    }

    fn scroll_into_view_by_id(&mut self, id: WidgetId) {
        self.process_access_event(ActionRequest {
            action: Action::ScrollIntoView,
            target_tree: TreeId::ROOT,
            target_node: id.into(),
            data: None,
        });
    }
}
