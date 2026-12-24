//! A single touch can become a word before the long-press deadline.
use super::*;
use std::time::Instant;

pub(crate) struct Trace {
    owner: Contact,
    points: Vec<[i32; 2]>,
    pitch: glam::Vec2,
}

impl Controller {
    pub fn install_encoder(&mut self, encoder: Box<dyn swipe::Encoder>) {
        self.encoder = Some(encoder);
    }

    pub(crate) fn stop_trace(&mut self) {
        self.trace = None;
        if !self.panel.trail.is_empty() {
            self.panel.trail.clear();
            self.dirty = true;
        }
    }

    pub(crate) fn prune_trace(&mut self) {
        if self
            .trace
            .as_ref()
            .is_some_and(|trace| !self.held.contains_key(&trace.owner))
        {
            self.stop_trace();
        }
    }

    pub(crate) fn start_trace(&mut self, id: &Contact, key: &str, pos: Location, modified: bool) {
        self.stop_trace();
        if self.swipe_context.is_none()
            || !self.held.is_empty()
            || id.0.is_empty()
            || modified
            || self.panel.mods != 0
            || self.panel.page != Page::Letters
            || self.panel.layer != Layer::Letters
            || key.len() != 1
            || !key.as_bytes()[0].is_ascii_lowercase()
        {
            return;
        }
        let Some(cell) = self.panel.cells().into_iter().find(|c| c.key == key) else {
            return;
        };
        self.trace = Some(Trace {
            owner: id.clone(),
            points: vec![pos.to_array()],
            pitch: glam::Vec2::new(cell.w as f32, cell.h as f32),
        });
    }

    pub(crate) fn extend_trace(&mut self, id: &Contact, at: Location) {
        let Some(trace) = self.trace.as_mut().filter(|t| &t.owner == id) else {
            return;
        };
        let Some(press) = self.held.get_mut(id) else {
            return;
        };
        if press.choosing
            || (!press.used && Instant::now() >= press.next)
            || at.x < 0
            || at.y < 0
            || at.x >= self.panel.width
            || at.y >= self.panel.height
        {
            self.stop_trace();
            return;
        }
        if trace.points.last() == Some(&at.to_array()) {
            return;
        }
        if trace.points.len() == 256 {
            trace.points = trace.points.iter().step_by(2).copied().collect();
        }
        trace.points.push(at.to_array());
        if !press.used
            && (((at.as_vec2() - press.start.as_vec2()) / trace.pitch).length() < 0.85
                || self.panel.hit(at.x, at.y).as_deref() == Some(&press.key))
        {
            return;
        }
        press.used = true;
        self.panel.trail.clone_from(&trace.points);
        self.dirty = true;
    }

    pub(crate) fn finish_trace(&mut self, id: &Contact) -> bool {
        if !self.trace.as_ref().is_some_and(|t| &t.owner == id) {
            return false;
        }
        let mut trace = self.trace.take().unwrap();
        let active = !self.panel.trail.is_empty();
        self.stop_trace();
        if !active {
            return false;
        }
        let Some((_, previous)) = &self.swipe_context else {
            return true;
        };
        let [x, y] = *trace.points.last().unwrap();
        if !self
            .panel
            .hit(x, y)
            .is_some_and(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_lowercase())
        {
            return true;
        }
        if trace.points.len() == 2 {
            let mid = (Location::from(trace.points[0]) + Location::from(trace.points[1])) / 2;
            trace.points.insert(1, mid.to_array());
        }
        let result = swipe::decode(
            &self.panel,
            &trace.points,
            previous,
            self.encoder.as_deref_mut(),
        );
        self.panel.futo = self.encoder.as_ref().is_some_and(|model| model.active());
        if !result.is_empty() {
            self.actions.push(Action::Swipe(result));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn holding_for_accents_cannot_turn_into_a_word() {
        let mut c = Controller::default();
        let mut p = prediction::Predictor::default();
        p.update(String::new(), 0, 0, true, true);
        c.refresh_predictions(&p);
        let e = c.panel.cells().into_iter().find(|k| k.key == "e").unwrap();
        c.process(Input::Down(
            "touch".into(),
            0,
            [(e.x + 10.) as i32, (e.y + 10.) as i32],
        ));
        assert!(c.trace.is_some());
        c.repeat_keyboard(Instant::now() + Duration::from_secs(1));
        assert!(!c.panel.choices.is_empty());
        assert!(c.trace.is_none());
        c.process(Input::Motion("touch".into(), 0, [520, 160]));
        assert!(c.panel.trail.is_empty());
        assert!(
            !c.process(Input::Up("touch".into(), 0))
                .iter()
                .any(|a| matches!(a, Action::Swipe(_)))
        );
    }
}
