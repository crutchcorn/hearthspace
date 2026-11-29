//! Driver work is synchronous on the worker, not a missing completion on main.
use super::OutputKey;
use std::{collections::HashMap, sync::Mutex, time::Instant};

#[derive(Default)]
struct State {
    busy: bool,
    finished: HashMap<OutputKey, Instant>,
}

#[derive(Default)]
pub(super) struct Operations(Mutex<State>);

pub(in crate::compositor::udev) struct WorkProgress {
    pub busy: bool,
    pub finished_at: Option<Instant>,
}

pub(super) struct Operation<'a> {
    owner: &'a Operations,
    outputs: Vec<OutputKey>,
    completed: bool,
}

impl Operations {
    pub fn configure(&self, outputs: impl Iterator<Item = OutputKey>) -> Operation<'_> {
        let outputs: Vec<_> = outputs.collect();
        let mut state = self.0.lock().unwrap();
        debug_assert!(!state.busy, "driver operations belong to one worker thread");
        state.finished.retain(|key, _| outputs.contains(key));
        state.busy = true;
        Operation {
            owner: self,
            outputs,
            completed: false,
        }
    }

    pub fn begin(&self, outputs: impl IntoIterator<Item = OutputKey>) -> Operation<'_> {
        let mut state = self.0.lock().unwrap();
        debug_assert!(!state.busy, "driver operations belong to one worker thread");
        state.busy = true;
        Operation {
            owner: self,
            outputs: outputs.into_iter().collect(),
            completed: false,
        }
    }

    pub fn snapshot(&self, outputs: impl Iterator<Item = OutputKey>) -> WorkProgress {
        let state = self.0.lock().unwrap();
        WorkProgress {
            busy: state.busy,
            finished_at: outputs
                .filter_map(|key| state.finished.get(&key).copied())
                .max(),
        }
    }
}

impl Operation<'_> {
    pub fn completed(mut self) {
        self.completed = true;
    }
}

impl Drop for Operation<'_> {
    fn drop(&mut self) {
        let mut state = self.owner.0.lock().unwrap();
        if self.completed {
            let now = Instant::now();
            for key in &self.outputs {
                state.finished.insert(*key, now);
            }
        }
        state.busy = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::udev::{
        connector_policy::{ConfigurationProgress, refresh_after_configuration},
        identity::DeviceToken,
        recovery::CONFIRMATION_GRACE,
    };
    use std::{num::NonZeroU32, time::Duration};

    fn key(id: u32) -> OutputKey {
        OutputKey {
            device: DeviceToken {
                id: 1,
                incarnation: 1,
            },
            crtc: NonZeroU32::new(id).unwrap().into(),
            generation: 1,
        }
    }

    #[test]
    fn slow_live_modeset_is_not_replaced_and_completion_gets_a_flip_grace() {
        let work = Operations::default();
        let target = key(1);
        let queued = Instant::now() - Duration::from_secs(2);
        let operation = work.begin([target]);
        let busy = work.snapshot([target].into_iter());
        let targets = [target];
        let deferred = refresh_after_configuration(
            &targets,
            &targets,
            true,
            true,
            Instant::now(),
            ConfigurationProgress {
                in_flight: busy.busy,
                not_before: Some(queued),
            },
            || panic!("replaced a modeset still executing in the driver"),
        );
        assert!(!deferred.rebuilt);
        operation.completed();
        let complete = work.snapshot([target].into_iter());
        assert!(!complete.busy);
        let finished = complete.finished_at.unwrap();
        let grace = refresh_after_configuration(
            &targets,
            &targets,
            true,
            true,
            finished,
            Some(finished + CONFIRMATION_GRACE),
            || panic!("replaced an output before its post-ioctl flip grace"),
        );
        assert!(!grace.rebuilt);
        let retry = refresh_after_configuration(
            &targets,
            &targets,
            true,
            true,
            finished + CONFIRMATION_GRACE,
            Some(finished + CONFIRMATION_GRACE),
            || true,
        );
        assert!(
            retry.rebuilt,
            "a genuinely missing first flip still needs recovery"
        );
    }

    #[test]
    fn healthy_output_work_does_not_renew_another_outputs_missing_flip_deadline() {
        let work = Operations::default();
        let missing = key(1);
        let healthy = key(2);
        work.begin([healthy]).completed();
        let progress = work.snapshot([missing].into_iter());
        assert!(!progress.busy);
        assert!(progress.finished_at.is_none());
        let now = Instant::now();
        let targets = [missing];
        assert!(
            refresh_after_configuration(
                &targets,
                &targets,
                true,
                true,
                now,
                ConfigurationProgress {
                    in_flight: progress.busy,
                    not_before: Some(now)
                },
                || true,
            )
            .rebuilt
        );
    }

    #[test]
    fn failed_or_revoked_work_releases_busy_without_claiming_driver_completion() {
        let work = Operations::default();
        let target = key(1);
        drop(work.begin([target]));
        let progress = work.snapshot([target].into_iter());
        assert!(!progress.busy);
        assert!(progress.finished_at.is_none());
    }

    #[test]
    fn configuration_retirement_removes_old_generation_progress() {
        let work = Operations::default();
        let old = key(1);
        let next = OutputKey {
            generation: 2,
            ..old
        };
        work.begin([old]).completed();
        let config = work.configure([next].into_iter());
        assert!(work.snapshot([next].into_iter()).busy);
        assert!(work.snapshot([old].into_iter()).finished_at.is_none());
        config.completed();
        assert!(work.snapshot([next].into_iter()).finished_at.is_some());
    }
}
