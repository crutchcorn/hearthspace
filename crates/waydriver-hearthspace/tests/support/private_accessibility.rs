//! Accessibility helpers for a test-owned session bus, never the host bus.
use atspi::{
    proxy::bus::{BusProxy, StatusProxy},
    zbus,
};
use rustix::process::{Pid, Signal, kill_process_group};
use std::{
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
};

#[derive(Default)]
pub struct PrivateAccessibility(Vec<Child>);

impl PrivateAccessibility {
    pub async fn start(runtime: &Path, session: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let mut helpers = Self::default();
        let connection = zbus::connection::Builder::address(session)?.build().await?;
        let status = StatusProxy::new(&connection).await?;
        match status.set_is_enabled(true).await {
            Ok(()) => return Ok(helpers),
            Err(zbus::Error::FDO(error))
                if matches!(*error, zbus::fdo::Error::SpawnExecFailed(_)) => {}
            Err(error) => return Err(error.into()),
        }
        // Some systems permit the session owner to launch AT-SPI but deny
        // activation by dbus-daemon. Use the same private bus in either case.
        helpers.spawn(
            runtime,
            session,
            "/usr/libexec/at-spi-bus-launcher",
            "org.a11y.Bus",
            session,
        )?;
        status.set_is_enabled(true).await?;
        let address = BusProxy::new(&connection).await?.get_address().await?;
        helpers.spawn(
            runtime,
            session,
            "/usr/libexec/at-spi2-registryd",
            "org.a11y.atspi.Registry",
            &address,
        )?;
        Ok(helpers)
    }

    fn spawn(
        &mut self,
        runtime: &Path,
        session: &str,
        binary: &str,
        name: &str,
        bus: &str,
    ) -> std::io::Result<()> {
        let helper = Command::new(binary)
            .env("XDG_RUNTIME_DIR", runtime)
            .env("DBUS_SESSION_BUS_ADDRESS", session)
            .env("GIO_USE_VFS", "local")
            .env("ATSPI_DBUS_IMPLEMENTATION", "dbus-daemon")
            .env_remove("AT_SPI_BUS_ADDRESS")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()?;
        self.0.push(helper);
        if !Command::new("gdbus")
            .args(["wait", "--timeout", "5", "--address", bus, name])
            .status()?
            .success()
        {
            return Err(std::io::Error::other(format!("{name} did not register")));
        }
        Ok(())
    }
}

impl Drop for PrivateAccessibility {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            // Each unreaped leader pins its own group, including the
            // accessibility dbus-daemon spawned by the launcher.
            let _ = kill_process_group(Pid::from_child(child), Signal::KILL);
            let _ = child.wait();
        }
    }
}
