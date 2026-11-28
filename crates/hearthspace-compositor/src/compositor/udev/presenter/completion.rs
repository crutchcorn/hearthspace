//! DRM acknowledgements may themselves submit work and block in the driver.
use super::{PresenterEvent, output::Completion, worker::Worker};
use smithay::{backend::drm::DrmEventMetadata, reexports::drm::control::crtc};

impl Worker {
    pub(super) fn vblank(&mut self, crtc: crtc::Handle, metadata: Option<&DrmEventMetadata>) {
        let control = self.mailbox.current();
        let Some(output) = self
            .outputs
            .values_mut()
            .find(|output| output.config.key.crtc == crtc)
        else {
            return;
        };
        tracing::trace!(target: "hearthspace::presenter", key = ?output.config.key,
            pending = output.schedule.pending, ?metadata, "received native page flip");
        let completed = output.schedule.complete(metadata, || {
            let operation = self.mailbox.operations.begin([output.config.key]);
            let result = output
                .compositor
                .frame_submitted()
                .map_err(|error| error.to_string());
            if result.is_ok() {
                operation.completed();
            }
            result
        });
        let submission = match completed {
            Ok(Completion::Presented(submission)) => submission,
            Ok(Completion::Ignored) => return,
            Ok(Completion::Untimed) => {
                output.compositor.reset_buffer_ages();
                if let Some(scene) = output.scene.as_mut() {
                    scene.capture_taken = false;
                }
                return;
            }
            Err(error) => {
                output.schedule.failed = true;
                let _ = self.events.send(PresenterEvent::Failed {
                    output: Some(output.config.key),
                    error,
                });
                return;
            }
        };
        if !self.mailbox.permits(&control)
            || submission.security_epoch != control.security_epoch
            || submission.lock_generation != control.lock_generation
            || control.configuration != self.configured
        {
            return;
        }
        output.presented.completed(
            submission.scene_sequence,
            submission.lock_generation.is_some(),
        );
        tracing::trace!(target: "hearthspace::presenter", key = ?output.config.key,
            submission_sequence = submission.sequence, scene_sequence = submission.scene_sequence,
            cursor_sequence = submission.cursor_sequence, cursor_image = ?submission.cursor_image,
            security_epoch = submission.security_epoch, lock_generation = ?submission.lock_generation,
            cursor_plane = submission.diagnostics.cursor_plane,
            primary_scanout = submission.diagnostics.primary_scanout,
            primary_buffer = ?submission.diagnostics.primary.map(|(buffer, _)| buffer),
            primary_damage_commit = ?submission.diagnostics.primary.map(|(_, commit)| commit),
            primary_reused = submission.diagnostics.primary_reused,
            render_us = submission.diagnostics.render_us,
            completion_us = submission.diagnostics.queue_started.elapsed().as_micros() as u64,
            metadata = ?metadata, "verified native device completion");
        let _ = self.events.send(PresenterEvent::Presented {
            key: output.config.key,
            submission_sequence: submission.sequence,
            scene_sequence: submission.scene_sequence,
            cursor_sequence: submission.cursor_sequence,
            cursor_image: submission.cursor_image,
            security_epoch: submission.security_epoch,
            lock_generation: submission.lock_generation,
            metadata: *metadata.unwrap(),
            scene_changed: submission.scene_changed,
            planes: super::super::scanout_status::PresentedPlanes::new(
                submission.diagnostics.primary_scanout,
                submission.diagnostics.window_id,
                submission.diagnostics.cursor_plane,
            ),
            capture: submission.capture,
        });
    }
}
