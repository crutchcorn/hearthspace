use super::*;

impl Supervisor {
    pub(crate) fn prepare_activation_environment(
        &mut self,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self
            .session_env
            .vars
            .iter()
            .any(|(key, _)| key == "HEARTHSPACE_SESSION_BUS_ADDRESS")
        {
            self.activation_environment = crate::session_bus::update_activation_environment(
                &self.paths,
                &self.session_env,
                self.private_session_bus,
                self.startup_deadline,
                &self.shutdown_requested,
            )?;
        }
        // Publish the ready Wayland display before graphical units can launch.
        if !self.private_session_bus
            && let Some(guard) = &self.login_guard
        {
            crate::login_session::start_graphical_session(
                &self.paths,
                guard,
                self.startup_deadline,
                &self.shutdown_requested,
            )?;
        }
        Ok(())
    }
}
