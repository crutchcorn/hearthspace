use super::*;
use crate::compositor::{
    ManagedWindowKind,
    canvas_preview::{Pose, rect},
    windows::window_title,
};
use hearthspace_common::canvas_search::{park, window_switcher_layout};
use std::collections::{HashMap, HashSet};

impl Session {
    fn window_at(
        &self,
        preview: &crate::compositor::canvas_preview::State,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> Option<u64> {
        self.ids.iter().find_map(|id| {
            let (r, alpha) = preview.pose(*id)?;
            (alpha > 0.05
                && location.x >= r.x
                && location.x < r.x + r.width
                && location.y >= r.y
                && location.y < r.y + r.height)
                .then_some(*id)
        })
    }
}

impl App {
    pub(in crate::compositor) fn window_switcher_output(
        &self,
    ) -> smithay::utils::Rectangle<i32, smithay::utils::Logical> {
        self.window_switcher
            .session
            .as_ref()
            .and_then(|s| self.output_logical_rect_for_name(s.output.as_deref()))
            .unwrap_or_else(|| self.primary_output_logical_rect())
    }
    fn switcher_targets(&self) -> HashMap<u64, Rect> {
        let Some(s) = self.window_switcher.session.as_ref() else {
            return HashMap::new();
        };
        let size_by_id: HashMap<_, _> = self
            .windows
            .iter()
            .enumerate()
            .filter(|(index, _)| self.is_navigable_window(*index))
            .map(|(index, window)| {
                let r = self.window_canvas_rect(index);
                (window.id, (f64::from(r.size.w), f64::from(r.size.h)))
            })
            .collect();
        let sizes: Vec<_> = s
            .ids
            .iter()
            .map(|id| size_by_id.get(id).copied().unwrap_or((1., 1.)))
            .collect();
        s.ids
            .iter()
            .zip(window_switcher_layout(s.view, &sizes))
            .zip(sizes)
            .map(|((id, p), (w, h))| {
                (
                    *id,
                    Rect {
                        x: p.x,
                        y: p.y,
                        width: w * p.scale,
                        height: h * p.scale,
                    },
                )
            })
            .collect()
    }
    pub(super) fn rebuild_window_switcher(&mut self) {
        let view = rect(self.window_switcher_output());
        let Some(s) = self.window_switcher.session.as_mut() else {
            return;
        };
        s.view = view;
        let selected = s.selected;
        let targets = self.switcher_targets();
        let now = self.canvas_preview_motion_start();
        let mut changed = false;
        for (i, w) in self.windows.iter().enumerate() {
            if !w.mapped
                || (w.kind != ManagedWindowKind::DesktopItem && !self.is_navigable_window(i))
            {
                continue;
            }
            let natural = rect(self.base_window_screen_bounds(i));
            let matches = targets.contains_key(&w.id);
            let target = targets.get(&w.id).copied().unwrap_or_else(|| {
                let p = park(natural, view);
                Rect {
                    x: p.x,
                    y: p.y,
                    ..natural
                }
            });
            let opacity = if matches { 1. } else { 0. };
            let previous = self.canvas_preview.poses.get(&w.id);
            if previous
                .is_some_and(|p| p.to == target && p.natural == natural && p.to_opacity == opacity)
            {
                continue;
            }
            let (from, from_opacity) = previous.map(|p| p.current(now)).unwrap_or((natural, 1.));
            self.canvas_preview.poses.insert(
                w.id,
                Pose {
                    from,
                    to: target,
                    from_opacity,
                    to_opacity: opacity,
                    started: now,
                    natural,
                    matches,
                    reveal: false,
                },
            );
            changed = true;
        }
        let live: HashSet<_> = self
            .windows
            .iter()
            .filter(|w| w.mapped)
            .map(|w| w.id)
            .collect();
        self.canvas_preview.poses.retain(|id, _| live.contains(id));
        let title = self
            .windows
            .iter()
            .find(|w| w.id == selected)
            .and_then(|w| window_title(&w.surface))
            .unwrap_or_else(|| "Untitled window".into())
            .chars()
            .take(4096)
            .collect::<String>();
        let preview = targets.get(&selected).copied().unwrap_or_default();
        let s = self.window_switcher.session.as_mut().unwrap();
        if s.caption_preview != preview || s.caption_title != title {
            s.caption_preview = preview;
            s.caption_title = title;
            // Keep the current buffer centered until the shell measures this
            // revision. Animated titles would otherwise flash the default width.
            self.window_switcher_changed();
        } else if changed {
            self.request_redraw();
        }
    }
    pub(in crate::compositor) fn window_switcher_window_at(
        &self,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> Option<u64> {
        self.window_switcher
            .session
            .as_ref()?
            .window_at(&self.canvas_preview, location)
    }
}

#[cfg(test)]
mod sampling_tests {
    use super::*;
    use crate::compositor::canvas_preview::test_support::held_preview;

    fn session() -> Session {
        Session {
            id: 1,
            source: SwitcherSource::Keyboard,
            output: None,
            view: Rect::default(),
            ids: vec![99, 7],
            selected: 7,
            previous_focus: None,
            caption_width: None,
            caption_title: String::new(),
            caption_preview: Rect::default(),
        }
    }

    #[test]
    fn switcher_selection_holds_fractional_frame_bounds_after_wall_time_advances() {
        let session = session();
        let (mut preview, now) = held_preview();
        let (bounds, _) = preview.pose(7).unwrap();
        let p = (bounds.x + 0.001, bounds.y + bounds.height / 2.).into();
        assert!(bounds.x + 0.001 < preview.poses[&7].current(now).0.x);
        assert_eq!(session.window_at(&preview, p), Some(7));
        assert_eq!(
            session.window_at(&preview, (bounds.x - 0.001, p.y).into()),
            None
        );
        assert_eq!(
            session.window_at(&preview, (bounds.x + bounds.width - 0.001, p.y).into()),
            Some(7)
        );
        assert_eq!(
            session.window_at(&preview, (bounds.x + bounds.width, p.y).into()),
            None
        );
        preview.advance(now, true);
        assert_eq!(session.window_at(&preview, p), None);
        let endpoint = preview.pose(7).unwrap().0;
        assert_eq!(
            session.window_at(&preview, (endpoint.x + 0.001, endpoint.y + 0.001).into()),
            Some(7)
        );
    }

    #[test]
    fn switcher_selection_uses_sampled_opacity_and_skips_missing_poses() {
        let session = session();
        let (mut preview, now) = held_preview();
        let pose = preview.poses.get_mut(&7).unwrap();
        pose.from = pose.to;
        pose.from_opacity = 0.;
        pose.to_opacity = 1.;
        let started = pose.started;
        let p = (pose.to.x + 0.001, pose.to.y + 0.001).into();
        preview.advance(started, true);
        assert_eq!(preview.poses[&7].current(now).1, 1.);
        assert_eq!(session.window_at(&preview, p), None);
        preview.advance(now, true);
        assert_eq!(session.window_at(&preview, p), Some(7));
    }
}
