//! Only a successful Apply binds a curve to a login output. A missing binding
//! also covers older settings, which never distinguished Apply from Turn off.
use super::{
    Curve,
    pipeline::{self, Output},
};
use std::{
    fs::{self, File},
    path::Path,
    thread,
    time::{Duration, Instant},
};

pub(super) fn load(dir: &Path) -> Result<(Curve, Option<Output>), String> {
    let bytes = match fs::read(dir.join("curve.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Curve::default(), None)),
        Err(e) => return Err(e.to_string()),
    };
    let (model, gains, binding) = serde_json::from_slice(&bytes)
        .or_else(|_| serde_json::from_slice(&bytes).map(|(model, gains)| (model, gains, None)))
        .map_err(|e| e.to_string())?;
    let curve = Curve { model, gains };
    curve.validate()?;
    Ok((curve, binding))
}

fn save(dir: &Path, curve: &Curve, binding: Option<Output>) -> Result<(), String> {
    let data = serde_json::to_vec(&(&curve.model, curve.gains, binding)).unwrap();
    let tmp = dir.join("curve.tmp");
    fs::write(&tmp, data)
        .and_then(|_| fs::rename(tmp, dir.join("curve.json")))
        .map_err(|e| format!("Could not save login EQ: {e}"))
}

// Serialize the one-shot login process with an already open Settings window.
fn lock(dir: &Path) -> Result<File, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = File::options()
        .create(true)
        .append(true)
        .open(dir.join("eq.lock"))
        .map_err(|e| e.to_string())?;
    file.lock().map_err(|e| e.to_string())?;
    Ok(file)
}

pub(super) fn apply(dir: &Path, curve: &Curve) -> Result<String, String> {
    let _guard = lock(dir)?;
    let binding = pipeline::apply(dir, curve, None)?;
    save(dir, curve, Some(binding))
        .map_err(|e| format!("EQ applied for this session only. {e}"))?;
    Ok("EQ applied. It will return at login on this output.".into())
}

pub(super) fn disable(dir: &Path) -> Result<String, String> {
    let _guard = lock(dir)?;
    // Keep the opt-out even if the audio server is currently unavailable.
    let status = match load(dir) {
        Ok((curve, Some(_))) => save(dir, &curve, None),
        Ok((_, None)) => Ok(()),
        Err(error) => Err(error),
    };
    let message = pipeline::disable()?;
    status?;
    Ok(message)
}

pub(super) fn restore(dir: &Path) -> Result<(), String> {
    let (curve, Some(binding)) = load(dir)? else {
        return Ok(());
    };
    pipeline::require_local_session()?;
    let deadline = Instant::now() + Duration::from_secs(15);
    // Only retry discovery. Never replay a mutation with an uncertain result.
    while !pipeline::ready(&binding) {
        if Instant::now() >= deadline {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    let _guard = lock(dir)?;
    if load(dir)? == (curve.clone(), Some(binding.clone())) {
        pipeline::apply(dir, &curve, Some(&binding))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_disabled_curves_are_editable_but_never_auto_applied() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        restore(path).unwrap();
        fs::write(
            path.join("curve.json"),
            r#"["Sennheiser HD 600",[4,2,0,0,0]]"#,
        )
        .unwrap();
        let (curve, binding) = load(path).unwrap();
        assert_eq!(binding, None);
        assert_eq!(curve.gains, [4, 2, 0, 0, 0]);
        restore(path).unwrap();
        let output = Some(("analog".into(), Some("headphones".into())));
        save(path, &curve, output.clone()).unwrap();
        assert_eq!(load(path).unwrap(), (curve.clone(), output));
        save(path, &curve, None).unwrap();
        restore(path).unwrap();
        assert_eq!(load(path).unwrap(), (curve, None));
    }
}
