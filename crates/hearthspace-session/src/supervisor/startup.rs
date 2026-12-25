//! Startup is complete only after the shell's committed desktop is presented.
use super::*;

impl Supervisor {
    pub(crate) fn restore_audio(&mut self) {
        let mut spec = self.binary_spec("hearthspace-settings", &["--restore-audio"], true);
        // Like other ordinary login clients, use the host's user manager.
        spec.envs.push((
            "XDG_RUNTIME_DIR".into(),
            self.paths.host_runtime_dir.display().to_string(),
        ));
        match ManagedProcess::spawn(spec, 0) {
            Ok(process) => self.audio_restore = Some(process),
            Err(error) => warn!(%error, "could not start headphone EQ restore"),
        }
    }

    pub(super) fn poll_audio_restore(&mut self) {
        match poll_process(&mut self.audio_restore) {
            Ok(Some(status)) => {
                self.audio_restore = None;
                if !status.success() {
                    warn!(%status, "headphone EQ restore failed");
                }
            }
            Ok(None) => {}
            Err(error) => warn!(%error, "could not check headphone EQ restore"),
        }
    }

    pub(super) fn prepare_development_locker(&self) -> Result<(), Box<dyn std::error::Error>> {
        if self.mode != RunMode::DevCargo {
            return Ok(());
        }
        // Neither locking nor starting the private X11 bridge may trigger an
        // unprepared build after the compositor has acquired native resources.
        // The C server is prepared explicitly outside the startup deadline.
        for binary in ["hearthspace-lock", "hearthspace-satellite"] {
            crate::dev_cargo::prepare_helper(
                binary,
                &crate::session_env::repo_root(),
                &self.paths.session_dir,
                self.startup_deadline,
                &self.shutdown_requested,
            )?;
        }
        Ok(())
    }

    pub(super) fn wait_for_desktop_ready(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let native = match self.backend {
            Some(Backend::Native) => true,
            Some(Backend::Nested) => false,
            None => select_compositor_backend() == CompositorBackend::NativeTty,
        };
        info!("waiting for mapped shell and desktop presentation");
        let mut last_error = None;
        loop {
            if let Err(error) = self.check_startup_deadline("desktop presentation") {
                return Err(format!("{error}; last readiness response: {last_error:?}").into());
            }
            for (name, process) in [
                ("shell", &mut self.shell),
                ("compositor", &mut self.compositor),
                ("settingsd", &mut self.settingsd),
            ] {
                if let Some(status) = poll_process(process)? {
                    return Err(format!("{name} exited before desktop readiness: {status}").into());
                }
            }
            let deadline = self
                .startup_deadline
                .min(Instant::now() + Duration::from_secs(3));
            match crate::readiness::desktop::probe(
                &self.paths.shell_command_socket,
                native,
                deadline,
                &self.shutdown_requested,
            ) {
                Ok(true) => {
                    info!("desktop ready: shell mapped and every output presented");
                    return Ok(());
                }
                Ok(false) => last_error = Some("desktop is not yet mapped and active".to_owned()),
                Err(error) => last_error = Some(error.to_string()),
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
