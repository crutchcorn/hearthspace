use smithay::{
    desktop::utils::bbox_from_surface_tree,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Size},
    wayland::{
        compositor::{TraversalAction, with_states, with_surface_tree_downward},
        selection::{data_device::set_data_device_focus, primary_selection::set_primary_focus},
        shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData},
    },
};
use tracing::{debug, trace};
use wayland_protocols::xdg::{
    decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode,
    shell::server::xdg_toplevel,
};
use wayland_server::protocol::wl_surface::{self, WlSurface};

use crate::{accessibility::ManagedWindowAccessibilityInfo, config::*, geometry::CanvasPoint};
use hearthspace_common::{
    control_osd_output_name_from_app_id, shell_bar_output_name_from_app_id,
    shell_panel_output_name_from_app_id,
};

mod bounds;
mod control_osd;
mod geometry;
mod hit_testing;
pub(super) mod identity;
mod lifecycle;
mod ordering;
pub(in crate::compositor) mod overlays;
mod power_confirmation;
pub(super) use power_confirmation::PowerConfirmation;
mod state;
pub(super) use lifecycle::RetirementCause;
use ordering::normal_insert_index_for_kinds;
pub(super) use state::State;
mod resize;
mod resize_grid;
mod resize_limits;
pub(super) use resize::PendingResize;
mod shell_corners;
mod shell_panels;
mod shell_position;
mod shell_size;
mod titlebar_controls;

pub(super) use geometry::{ResizeEdges, resize_cursor_icon};
pub(super) use titlebar_controls::{TitlebarButton, titlebar_button_rect};

use geometry::{content_canvas_origin_for, title_bar_canvas_rect_for, window_canvas_rect_for};

use super::{
    App, ManagedSurface, ManagedWindow, ManagedWindowKind, WindowDecoration,
    focus::KeyboardFocusTarget,
    idle::ActivityReason,
    rendering::{toplevel_geometry_loc, toplevel_geometry_size},
};

fn configure_server_side_decoration(toplevel: &ToplevelSurface) {
    toplevel.with_pending_state(|state| {
        state.decoration_mode = Some(DecorationMode::ServerSide);
    });
    if toplevel.is_initial_configure_sent() {
        crate::compositor::gtk_shell::send_configure(toplevel);
    }
}

fn configure_client_side_decoration(toplevel: &ToplevelSurface) {
    toplevel.with_pending_state(|state| {
        state.decoration_mode = Some(DecorationMode::ClientSide);
    });
    if toplevel.is_initial_configure_sent() {
        crate::compositor::gtk_shell::send_configure(toplevel);
    }
}

pub(super) fn window_kind_for_toplevel(surface: &ToplevelSurface) -> ManagedWindowKind {
    // X11 class names remain application metadata, even when they resemble
    // a shell role. Satellite exposes all of them through its private client.
    if super::client::is_x11_surface(surface.wl_surface()) {
        return if overlays::hint_for_toplevel(surface).is_some() {
            ManagedWindowKind::X11Overlay
        } else {
            ManagedWindowKind::Normal
        };
    }
    let app_id = toplevel_app_id(surface);
    if app_id
        .as_deref()
        .is_some_and(|s| s.starts_with(hearthspace_common::soft_keyboard::PREFIX))
    {
        return ManagedWindowKind::SoftKeyboard;
    }
    if app_id.as_deref().is_some_and(is_frame_shell_app_id) {
        return ManagedWindowKind::ShellBar;
    }
    if app_id
        .as_deref()
        .and_then(hearthspace_common::desktop_item_id_from_app_id)
        .is_some()
    {
        return ManagedWindowKind::DesktopItem;
    }
    if app_id
        .as_deref()
        .and_then(shell_bar_output_name_from_app_id)
        .is_some()
    {
        return ManagedWindowKind::ShellBar;
    }
    if app_id
        .as_deref()
        .and_then(hearthspace_common::window_switcher_caption_from_app_id)
        .is_some()
    {
        return ManagedWindowKind::Launcher;
    }
    if app_id
        .as_deref()
        .and_then(hearthspace_common::canvas_search_result_from_app_id)
        .is_some()
    {
        return ManagedWindowKind::Launcher;
    }
    if app_id
        .as_deref()
        .and_then(shell_panel_output_name_from_app_id)
        .is_some()
    {
        return ManagedWindowKind::Launcher;
    }
    if app_id
        .as_deref()
        .and_then(control_osd_output_name_from_app_id)
        .is_some()
    {
        return ManagedWindowKind::ControlOsd;
    }
    if app_id.as_deref() == Some(SHELL_OUTPUT_WATCHER_APP_ID) {
        return ManagedWindowKind::ShellWatcher;
    }
    ManagedWindowKind::Normal
}

pub(super) fn shell_output_name_for_toplevel(surface: &ToplevelSurface) -> Option<String> {
    if super::client::is_x11_surface(surface.wl_surface()) {
        return None;
    }
    let app_id = toplevel_app_id(surface)?;
    hearthspace_common::frame_layout::frame_widget_from_app_id(&app_id)
        .map(|(output, _)| output)
        .or_else(|| {
            hearthspace_common::frame_layout::frame_group_from_app_id(&app_id)
                .map(|(output, _)| output)
        })
        .or_else(|| {
            hearthspace_common::frame_layout::frame_group_grip_from_app_id(&app_id)
                .map(|(output, _)| output)
        })
        .or_else(|| {
            hearthspace_common::frame_layout::layout_editor_from_app_id(&app_id)
                .map(|(_, output)| output)
        })
        .or_else(|| {
            hearthspace_common::frame_layout::layout_confirm_from_app_id(&app_id)
                .map(|(_, output)| output)
        })
        .or_else(|| {
            hearthspace_common::frame_layout::layout_tooltip_from_app_id(&app_id)
                .map(|(_, output)| output)
        })
        .or_else(|| shell_bar_output_name_from_app_id(&app_id))
        .or_else(|| shell_panel_output_name_from_app_id(&app_id))
        .or_else(|| control_osd_output_name_from_app_id(&app_id))
        .flatten()
}

fn is_frame_shell_app_id(id: &str) -> bool {
    use hearthspace_common::frame_layout::*;
    frame_widget_from_app_id(id).is_some()
        || frame_group_from_app_id(id).is_some()
        || frame_group_grip_from_app_id(id).is_some()
        || layout_editor_from_app_id(id).is_some()
        || layout_confirm_from_app_id(id).is_some()
        || layout_tooltip_from_app_id(id).is_some()
        || pinned_window_reveal_from_app_id(id).is_some()
}

fn toplevel_app_id(surface: &ToplevelSurface) -> Option<String> {
    with_states(surface.wl_surface(), |states| {
        states
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .and_then(|data| data.lock().ok()?.app_id.clone())
    })
}

pub(super) fn toplevel_title(surface: &ToplevelSurface) -> Option<String> {
    with_states(surface.wl_surface(), |states| {
        states
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .and_then(|data| data.lock().ok()?.title.clone())
    })
}

pub(super) fn window_title(surface: &ManagedSurface) -> Option<String> {
    match surface {
        ManagedSurface::Xdg(surface) => toplevel_title(surface),
    }
}

pub(super) fn position_for_new_window(
    kind: ManagedWindowKind,
    fallback: CanvasPoint,
) -> CanvasPoint {
    match kind {
        ManagedWindowKind::Normal | ManagedWindowKind::DesktopItem => fallback,
        ManagedWindowKind::ShellBar => CanvasPoint { x: 0, y: 0 },
        ManagedWindowKind::ShellWatcher
        | ManagedWindowKind::SoftKeyboard
        | ManagedWindowKind::ControlOsd
        | ManagedWindowKind::X11Overlay => CanvasPoint { x: 0, y: 0 },
        ManagedWindowKind::Launcher => CanvasPoint {
            x: 0,
            y: CONTROL_BAR_HEIGHT,
        },
    }
}

pub(super) fn decoration_for_new_window(kind: ManagedWindowKind) -> WindowDecoration {
    match kind {
        ManagedWindowKind::Normal
        | ManagedWindowKind::DesktopItem
        | ManagedWindowKind::ShellBar
        | ManagedWindowKind::Launcher
        | ManagedWindowKind::ShellWatcher
        | ManagedWindowKind::SoftKeyboard
        | ManagedWindowKind::ControlOsd
        | ManagedWindowKind::X11Overlay => WindowDecoration::ClientSide,
    }
}

impl App {
    pub(super) fn set_keyboard_focus_to_window(&mut self, window_index: usize, surface: WlSurface) {
        if matches!(
            self.windows[window_index].kind,
            ManagedWindowKind::SoftKeyboard
                | ManagedWindowKind::ControlOsd
                | ManagedWindowKind::ShellWatcher
                | ManagedWindowKind::X11Overlay
        ) || self.session_locked()
            || (self.canvas_search_active() && !self.canvas_search_panel_allowed(window_index))
            || self.window_switcher_active()
            || self.is_window_switcher_caption(window_index)
            || self.is_layout_tooltip(window_index)
            || (self.modal_confirmation_active() && !self.modal_confirmation_surface(window_index))
            || (self.is_layout_surface(window_index) && !self.layout_surface_visible(window_index))
        {
            return;
        }
        debug!(window_id = self.windows[window_index].id, kind = ?self.windows[window_index].kind, "setting keyboard focus to window");
        let focus = KeyboardFocusTarget::from(surface);
        let keyboard = self.keyboard.clone();
        let previous = keyboard.current_focus();
        keyboard.set_focus(self, Some(focus), SERIAL_COUNTER.next_serial());
        let current = keyboard.current_focus();
        // X11 may request activation before its first buffer maps. Smithay
        // skips focus_changed when the target stays the same, so refresh the
        // mapped/activated bookkeeping even on that transition.
        if current == previous {
            self.sync_window_activation(current.as_ref().map(KeyboardFocusTarget::surface));
        }
    }

    pub(super) fn clear_keyboard_focus(&mut self) {
        debug!("clearing keyboard focus");
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(
            self,
            Option::<KeyboardFocusTarget>::None,
            SERIAL_COUNTER.next_serial(),
        );
        // This Smithay revision calls focus_changed only for a new surface,
        // not when clearing focus. A grab may defer the keyboard change, so
        // revoke clipboard focus only once the keyboard is actually unfocused.
        if keyboard.current_focus().is_none() {
            self.sync_window_activation(None);
            set_data_device_focus(&self.display_handle, &self._seat, None);
            set_primary_focus(&self.display_handle, &self._seat, None);
        }
    }

    pub(super) fn record_client_activity_for_window_index(
        &self,
        window_index: usize,
        reason: ActivityReason,
    ) {
        if self.session_locked() {
            return;
        }
        let Some(window) = self.windows.get(window_index) else {
            return;
        };
        if window.kind == ManagedWindowKind::Normal {
            self.idle_daemon.record_activity(window.id, reason);
        }
    }

    pub(super) fn record_focused_client_activity(&self, reason: ActivityReason) {
        if let Some(window_id) = self.focused_normal_window_id {
            self.idle_daemon.record_activity(window_id, reason);
        }
    }

    pub(super) fn window_index_for_surface(&self, surface: &WlSurface) -> Option<usize> {
        self.windows.iter().position(|window| {
            window
                .surface
                .wl_surface()
                .as_ref()
                .is_some_and(|root| surface_tree_contains(root, surface))
        })
    }

    pub(super) fn window_mut_by_id(&mut self, window_id: u64) -> Option<&mut ManagedWindow> {
        self.windows.by_id_mut(window_id)
    }

    pub(super) fn managed_normal_window_id_for_surface(&self, surface: &WlSurface) -> Option<u64> {
        self.windows.iter().find_map(|window| {
            (window.kind == ManagedWindowKind::Normal
                && window
                    .surface
                    .wl_surface()
                    .as_ref()
                    .is_some_and(|root| surface_tree_contains(root, surface)))
            .then_some(window.id)
        })
    }

    /// Recompute and cache the surface-tree bounding box for the window owning
    /// `surface`. Called once per commit so the per-frame rendering and
    /// hit-testing paths can read `content_bbox_size` instead of re-walking the
    /// tree multiple times.
    pub(super) fn refresh_window_content_bbox(&mut self, surface: &WlSurface) {
        let Some(window_index) = self.window_index_for_surface(surface) else {
            return;
        };
        if let Some(root) = self.windows[window_index].surface.wl_surface() {
            let bbox = bbox_from_surface_tree(&root, Point::<i32, Logical>::from((0, 0)));
            self.windows[window_index].content_bbox_size = bbox.size;
            self.windows[window_index].content_bbox_loc = bbox.loc;
        }
    }

    pub(super) fn refresh_normal_window_outputs(&self) {
        for (window_index, window) in self.windows.iter().enumerate() {
            if matches!(
                window.kind,
                ManagedWindowKind::DesktopItem | ManagedWindowKind::X11Overlay
            ) && window.mapped
            {
                if let Some(surface) = window.surface.wl_surface() {
                    self.enter_outputs_intersecting(
                        &surface,
                        self.window_screen_bounds(window_index),
                    );
                }
                continue;
            }
            if window.kind != ManagedWindowKind::Normal {
                continue;
            }
            let Some(rect) = self.normal_window_screen_rect(window_index) else {
                continue;
            };
            if let Some(surface) = window.surface.wl_surface() {
                self.enter_outputs_intersecting(&surface, rect);
            }
        }
    }

    pub(super) fn handle_idle_transitions(&self) {
        for transition in self.idle_daemon.drain_transitions() {
            super::log_idle_transition(transition);
        }
    }

    pub(super) fn accessibility_window_snapshot(&self) -> Vec<ManagedWindowAccessibilityInfo> {
        self.windows
            .iter()
            .filter(|window| window.kind == ManagedWindowKind::Normal)
            .map(|window| ManagedWindowAccessibilityInfo {
                id: window.id,
                app_id: window_app_id(&window.surface),
                title: window_title(&window.surface),
            })
            .collect()
    }

    /// Compatibility adapter for synchronous hit-test callers. Capture identity
    /// before mutation and resolve its new index immediately afterwards.
    pub(super) fn raise_window(&mut self, window_index: usize) -> usize {
        let id = self.windows[window_index].id;
        self.raise_window_id(id)
            .expect("raised window remains live")
    }

    pub(in crate::compositor) fn raise_window_id(&mut self, id: u64) -> Option<usize> {
        let index = self.windows.index(id)?;
        if self.windows[index].kind != ManagedWindowKind::Normal
            && self.layout_render_layer(index) != Some(10)
        {
            return Some(index);
        }
        let mut family = vec![id];
        family.extend(
            self.windows
                .iter()
                .enumerate()
                .filter(|(index, _)| self.transient_descendant_of(*index, id))
                .map(|(_, window)| window.id),
        );
        let before = self.normal_stack_boundary(&family);
        self.windows.restack(&family, before);
        self.request_redraw();
        self.windows.index(id)
    }

    /// First surviving shell layer; canvas/background controls belong with apps.
    fn normal_stack_boundary(&self, excluded: &[u64]) -> Option<u64> {
        let remaining: Vec<_> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, window)| !excluded.contains(&window.id))
            .map(|(index, window)| {
                let kind = if self
                    .layout_render_layer(index)
                    .is_some_and(|layer| layer <= 10)
                {
                    ManagedWindowKind::Normal
                } else {
                    window.kind
                };
                (window.id, kind)
            })
            .collect();
        let index = normal_insert_index_for_kinds(remaining.iter().map(|(_, kind)| *kind));
        remaining.get(index).map(|(id, _)| *id)
    }

    pub(super) fn configure_toplevel(
        &self,
        surface: &ToplevelSurface,
        kind: ManagedWindowKind,
        shell_output_name: Option<&str>,
    ) {
        trace!(?kind, "configuring xdg toplevel");
        let normal_bounds = (kind == ManagedWindowKind::Normal)
            .then(|| self.normal_toplevel_bounds(surface))
            .flatten();
        // Both reading cached hints and changing pending state lock Smithay's
        // surface data, so resolve the hints before entering that callback.
        let desktop_size = (kind == ManagedWindowKind::DesktopItem).then(|| {
            shell_size::fixed_size(surface.wl_surface()).unwrap_or(
                (
                    hearthspace_common::DESKTOP_SURFACE_WIDTH,
                    hearthspace_common::DESKTOP_SURFACE_HEIGHT,
                )
                    .into(),
            )
        });
        let bar_size = (kind == ManagedWindowKind::ShellBar).then(|| {
            let output = self
                .output_client_logical_size_for_name(shell_output_name)
                .unwrap_or_else(|| (self.minimum_output_client_logical_width(), 800).into());
            let corner = toplevel_app_id(surface)
                .as_deref()
                .and_then(hearthspace_common::shell_corner_from_app_id);
            corner
                .map(|corner| {
                    shell_corners::corner_size(
                        corner,
                        shell_size::fixed_size(surface.wl_surface()),
                        output,
                    )
                })
                .unwrap_or_else(|| {
                    if toplevel_app_id(surface)
                        .as_deref()
                        .is_some_and(is_frame_shell_app_id)
                    {
                        shell_size::fixed_size(surface.wl_surface()).unwrap_or((54, 54).into())
                    } else {
                        (output.w, CONTROL_BAR_HEIGHT).into()
                    }
                })
        });
        surface.with_pending_state(|state| {
            state
                .capabilities
                .replace(if kind == ManagedWindowKind::Normal {
                    vec![
                        xdg_toplevel::WmCapabilities::Maximize,
                        xdg_toplevel::WmCapabilities::Fullscreen,
                    ]
                } else {
                    Vec::new()
                });
            match kind {
                ManagedWindowKind::ShellBar => {
                    state.size = bar_size;
                    state.bounds = bar_size;
                    state.decoration_mode = Some(DecorationMode::ServerSide);
                }
                ManagedWindowKind::Launcher
                | ManagedWindowKind::SoftKeyboard
                | ManagedWindowKind::ControlOsd
                | ManagedWindowKind::X11Overlay => {
                    // Content measurements arrive as fixed min/max hints. The
                    // palette sizing path then applies the output bounds and
                    // responsive search width.
                    state.decoration_mode = Some(DecorationMode::ServerSide);
                }
                ManagedWindowKind::ShellWatcher => {
                    state.size = Some((1, 1).into());
                    state.bounds = Some((1, 1).into());
                    state.decoration_mode = Some(DecorationMode::ServerSide);
                }
                ManagedWindowKind::DesktopItem => {
                    state.size = desktop_size;
                    state.bounds = desktop_size;
                    state.decoration_mode = Some(DecorationMode::ServerSide);
                }
                ManagedWindowKind::Normal => state.bounds = normal_bounds,
            }
        });
        // The initial empty wl_surface.commit establishes the client's parent,
        // decoration and size hints before its first configure is sent.
        if surface.is_initial_configure_sent() {
            crate::compositor::gtk_shell::send_configure(surface);
        }
    }

    #[cfg_attr(not(feature = "winit"), allow(dead_code))]
    pub(super) fn configure_shell_bars(&mut self) {
        for window in &self.windows {
            if window.kind.is_shell_chrome()
                && let Some(surface) = window.surface.wl_surface()
            {
                self.enter_shell_output(&surface, window.shell_output_name.as_deref());
            }
            if window.kind == ManagedWindowKind::ShellBar
                && let Some(surface) = window.surface.xdg_toplevel()
            {
                self.configure_toplevel(surface, window.kind, window.shell_output_name.as_deref());
            }
            if matches!(
                window.kind,
                ManagedWindowKind::ShellBar
                    | ManagedWindowKind::Launcher
                    | ManagedWindowKind::SoftKeyboard
                    | ManagedWindowKind::ControlOsd
                    | ManagedWindowKind::DesktopItem
            ) && let Some(surface) = window.surface.wl_surface()
            {
                self.configure_shell_palette_size(&surface);
            }
        }
        self.reconcile_window_presentations();
        self.reconfigure_lock_outputs();
    }

    pub(super) fn request_redraw(&mut self) {
        self.needs_redraw = true;
    }

    pub(super) fn set_window_decoration(
        &mut self,
        toplevel: &ToplevelSurface,
        decoration: WindowDecoration,
    ) {
        if window_kind_for_toplevel(toplevel) != ManagedWindowKind::Normal {
            // The compositor owns these surfaces' presentation. Negotiating
            // server decorations avoids a hidden client-side frame (including
            // its portal/font lookups) for every tile, panel and control. Only
            // Normal windows receive a titlebar in has_compositor_chrome.
            configure_server_side_decoration(toplevel);
            return;
        }

        if let Some(window) = self
            .windows
            .iter_mut()
            .find(|window| window.surface.same_xdg(toplevel))
        {
            window.decoration = decoration;
        }

        match decoration {
            WindowDecoration::ServerSide => configure_server_side_decoration(toplevel),
            WindowDecoration::ClientSide => configure_client_side_decoration(toplevel),
        }
    }

    pub(super) fn title_bar_rect(&self, window_index: usize) -> Rectangle<i32, Logical> {
        if self.canvas_preview_pose(window_index).is_some() {
            let rect = self.window_screen_bounds(window_index);
            return Rectangle::new(
                rect.loc,
                (
                    rect.size.w,
                    (f64::from(TITLE_BAR_HEIGHT) * self.window_render_scale(window_index)).round()
                        as i32,
                )
                    .into(),
            );
        }
        if self.window_uses_output_coordinates(window_index) {
            let rect = self.window_screen_bounds(window_index);
            return Rectangle::new(rect.loc, (rect.size.w, TITLE_BAR_HEIGHT).into());
        }
        let canvas_rect = self.title_bar_canvas_rect(window_index);
        let origin = (self.canvas_to_screen(canvas_rect.loc.to_f64())
            + self.canvas_peek_offset(window_index))
        .to_i32_round();
        Rectangle::new(
            origin,
            (
                (f64::from(canvas_rect.size.w) * self.viewport_scale).round() as i32,
                (f64::from(canvas_rect.size.h) * self.viewport_scale).round() as i32,
            )
                .into(),
        )
    }

    pub(super) fn title_bar_canvas_rect(&self, window_index: usize) -> Rectangle<i32, Logical> {
        if let Some(rect) = self.canvas_maximized_rect(window_index) {
            return Rectangle::new(
                rect.loc,
                (self.window_geometry_size(window_index).w, TITLE_BAR_HEIGHT).into(),
            );
        }
        let window = &self.windows[window_index];
        title_bar_canvas_rect_for(window.position, self.window_geometry_size(window_index).w)
    }

    pub(super) fn titlebar_button_screen_rect(
        &self,
        window_index: usize,
        button: TitlebarButton,
    ) -> Rectangle<f64, Logical> {
        let titlebar = self.title_bar_rect(window_index);
        let scale = self.window_render_scale(window_index);
        let width = if self.window_uses_output_coordinates(window_index) {
            titlebar.size.w
        } else {
            self.title_bar_canvas_rect(window_index).size.w
        };
        let button = titlebar_button_rect(width, button);
        Rectangle::new(
            (
                f64::from(titlebar.loc.x) + f64::from(button.loc.x) * scale,
                f64::from(titlebar.loc.y) + f64::from(button.loc.y) * scale,
            )
                .into(),
            (
                f64::from(button.size.w) * scale,
                f64::from(button.size.h) * scale,
            )
                .into(),
        )
    }

    pub(super) fn content_canvas_origin(&self, window_index: usize) -> Point<i32, Logical> {
        if self.windows[window_index].kind == ManagedWindowKind::DesktopItem {
            let point = self.windows[window_index].position;
            return (
                point.x - hearthspace_common::DESKTOP_ITEM_MARGIN,
                point.y - hearthspace_common::DESKTOP_ITEM_MARGIN,
            )
                .into();
        }
        if let Some(rect) = self.canvas_maximized_rect(window_index) {
            let chrome = if self.has_compositor_chrome(window_index) {
                crate::config::TITLE_BAR_HEIGHT
            } else {
                0
            };
            return rect.loc + Point::from((0, chrome))
                - self.window_surface_geometry_loc(window_index);
        }
        let chrome = self.has_compositor_chrome(window_index);
        let origin = content_canvas_origin_for(self.windows[window_index].position, chrome);
        if chrome {
            origin - self.window_surface_geometry_loc(window_index)
        } else {
            origin
        }
    }

    pub(super) fn has_compositor_chrome(&self, window_index: usize) -> bool {
        let window = &self.windows[window_index];
        window.kind == ManagedWindowKind::Normal
            && window.decoration == WindowDecoration::ServerSide
            && !window.presentation.fullscreen
    }

    /// The window's interactive size: the xdg window geometry size when the
    /// client has set one (client-side-decorated apps inset their visible window
    /// from the surface bounds with shadow margins), falling back to the
    /// surface-tree bounding box otherwise.
    pub(super) fn window_geometry_size(&self, window_index: usize) -> Size<i32, Logical> {
        let window = &self.windows[window_index];
        self.window_surface_geometry_size(window_index)
            .filter(|size| size.w > 0 && size.h > 0)
            .unwrap_or(window.content_bbox_size)
    }

    /// Full canvas-space bounds of a window's interactive area, including its
    /// server-side title bar when present. For client-side-decorated windows the
    /// rect tracks the *visible* window geometry (excluding shadow margins) so
    /// resize handles land on the visible edge rather than out in the shadow.
    pub(super) fn window_canvas_rect(&self, window_index: usize) -> Rectangle<i32, Logical> {
        if self.windows[window_index].kind == ManagedWindowKind::DesktopItem {
            return self.desktop_tile_rect(window_index);
        }
        let window = &self.windows[window_index];
        if let Some(rect) = self.canvas_maximized_rect(window_index) {
            let size = self.window_geometry_size(window_index);
            let chrome = if self.has_compositor_chrome(window_index) {
                crate::config::TITLE_BAR_HEIGHT
            } else {
                0
            };
            return Rectangle::new(rect.loc, (size.w, size.h + chrome).into());
        }
        if self.has_compositor_chrome(window_index) {
            return window_canvas_rect_for(
                window.position,
                self.window_geometry_size(window_index),
                true,
            );
        }
        let surface_origin = self.content_canvas_origin(window_index);
        let geometry_loc = self.window_surface_geometry_loc(window_index);
        Rectangle::new(
            surface_origin + geometry_loc,
            self.window_geometry_size(window_index),
        )
    }

    pub(super) fn normal_window_screen_rect(
        &self,
        window_index: usize,
    ) -> Option<Rectangle<i32, Logical>> {
        if self.windows[window_index].kind != ManagedWindowKind::Normal
            || !self.windows[window_index].mapped
        {
            return None;
        }

        let rect = self.window_screen_bounds(window_index);
        if rect.size.w <= 0 || rect.size.h <= 0 {
            return None;
        }
        Some(rect)
    }

    pub(super) fn window_surface_geometry_loc(&self, window_index: usize) -> Point<i32, Logical> {
        match &self.windows[window_index].surface {
            ManagedSurface::Xdg(surface) => toplevel_geometry_loc(
                surface.wl_surface(),
                Rectangle::new(
                    self.windows[window_index].content_bbox_loc,
                    self.windows[window_index].content_bbox_size,
                ),
            ),
        }
    }

    fn window_surface_geometry_size(&self, window_index: usize) -> Option<Size<i32, Logical>> {
        match &self.windows[window_index].surface {
            ManagedSurface::Xdg(surface) => toplevel_geometry_size(
                surface.wl_surface(),
                Rectangle::new(
                    self.windows[window_index].content_bbox_loc,
                    self.windows[window_index].content_bbox_size,
                ),
            ),
        }
    }
}

pub(super) fn window_app_id(surface: &ManagedSurface) -> Option<String> {
    match surface {
        ManagedSurface::Xdg(surface) => toplevel_app_id(surface),
    }
}

fn surface_tree_contains(root: &wl_surface::WlSurface, target: &wl_surface::WlSurface) -> bool {
    let mut contains = false;
    with_surface_tree_downward(
        root,
        (),
        |surface, _, &()| {
            if surface == target {
                contains = true;
                TraversalAction::Break
            } else {
                TraversalAction::DoChildren(())
            }
        },
        |_, _, &()| {},
        |_, _, &()| true,
    );
    contains
}
