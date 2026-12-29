//! The optional worker starts dormant. Settings publishes the source explicitly.
use super::*;
use crate::process::ProcessSpec;

impl Supervisor {
    pub(super) fn start_camera(&mut self) -> std::io::Result<()> {
        let Some(base) = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
        else {
            return Ok(());
        };
        let directory = base.join("hearthspace/camera");
        let program = directory.join("env/bin/python");
        if !program.is_file() || !directory.join("service.py").is_file() {
            return Ok(());
        }
        let spec = ProcessSpec {
            name: "hearthspace-camera",
            program: program.to_string_lossy().into_owned(),
            args: vec!["-E".into(), "-s".into(), "service.py".into()],
            envs: self.child_env(false),
            env_removals: Vec::new(),
            current_dir: Some(directory),
        };
        match ManagedProcess::spawn_parent_bound(spec) {
            Ok(worker) => {
                self.camera = Some(worker);
                self.record_processes()?;
            }
            Err(error) => warn!(%error, "optional camera effects unavailable"),
        }
        Ok(())
    }
}
