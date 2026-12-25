//! Two transient user units let us confirm a replacement sink before retiring
//! the previous graph. PipeWire and the session manager own all audio streams.
use super::curve::Curve;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

const SINKS: [&str; 2] = ["hearthspace_eq_a", "hearthspace_eq_b"];

fn config(curve: &Curve, name: &str, target: &str) -> String {
    let args = json!({
        "node.description": "Hearthspace EQ",
        "media.name": "Hearthspace EQ",
        "audio.channels": 2,
        "audio.position": ["FL", "FR"],
        "filter.graph": curve.graph(),
        "capture.props": {
            "node.name": name,
            "media.class": "Audio/Sink",
            "priority.session": 1,
            "hearthspace.target": target
        },
        "playback.props": {
            "node.name": format!("{name}.output"),
            "node.passive": true,
            "target.object": target,
            "node.dont-fallback": true,
            "node.linger": true
        }
    });
    format!(
        r#"
context.spa-libs = {{
 audio.convert.* = audioconvert/libspa-audioconvert
 support.* = support/libspa-support
}}
context.modules = [
 {{ name = libpipewire-module-protocol-native }}
 {{ name = libpipewire-module-client-node }}
 {{ name = libpipewire-module-adapter }}
 {{ name = libpipewire-module-filter-chain args = {args} }}
]
"#
    )
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("timeout")
        .args(["-k", "1", "4", program])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("Could not run {program}: {e}"))?;
    if !out.status.success() {
        let reason = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "{program} failed ({}). {}",
            out.status,
            reason.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn default_sink() -> Result<String, String> {
    run("pactl", &["get-default-sink"])
}

fn sinks() -> Result<Vec<Value>, String> {
    serde_json::from_str(&run("pactl", &["--format=json", "list", "sinks"])?)
        .map_err(|_| "Could not read audio outputs.".into())
}

fn eq_target(sinks: &[Value], name: &str) -> Option<String> {
    if !SINKS.contains(&name) {
        return None;
    }
    sinks.iter().find(|s| s["name"] == name)?["properties"]["hearthspace.target"]
        .as_str()
        .map(str::to_owned)
}

fn stop(name: &str) -> Result<(), String> {
    run("systemctl", &["--user", "stop", &format!("{name}.service")]).map(|_| ())
}

fn switch(from: &str, to: &str) -> Result<(), String> {
    let current = default_sink()?;
    // WirePlumber can remember the virtual sink and select it as it appears.
    if current == to {
        return Ok(());
    }
    if current != from {
        return Err("The default output changed. Try again.".into());
    }
    run("pactl", &["set-default-sink", to])?;
    if default_sink()? != to {
        return Err("The audio service did not select the requested output.".into());
    }
    Ok(())
}

// Hearthspace publishes explicit socket paths even for ordinary local audio.
// Compare them with the same defaults used at launch and activation.
fn local_session(runtime: &str, get: impl Fn(&str) -> Option<String>) -> bool {
    use hearthspace_desktop::environment::audio;
    audio(runtime, get) == audio(runtime, |_| None)
}

pub(super) fn require_local_session() -> Result<(), String> {
    let runtime = std::env::var(hearthspace_common::HOST_RUNTIME_DIR_ENV)
        .or_else(|_| std::env::var("XDG_RUNTIME_DIR"))
        .map_err(|_| "No local audio session.")?;
    if !local_session(&runtime, |name| std::env::var(name).ok()) {
        return Err("EQ requires the local default PipeWire session.".into());
    }
    Ok(())
}

pub(super) fn disable() -> Result<String, String> {
    require_local_session()?;
    let current = default_sink()?;
    let outputs = sinks()?;
    if let Some(target) = eq_target(&outputs, &current)
        && outputs.iter().any(|s| s["name"] == target)
    {
        switch(&current, &target)?;
    }
    for name in SINKS {
        if eq_target(&outputs, name).is_some() {
            stop(name)?;
        }
    }
    Ok("Hearthspace EQ is off.".into())
}

pub(super) type Output = (String, Option<String>);

fn output(outputs: &[Value], name: &str) -> Option<Output> {
    let sink = outputs.iter().find(|s| s["name"] == name)?;
    Some((name.into(), sink["active_port"].as_str().map(str::to_owned)))
}

pub(super) fn ready(expected: &Output) -> bool {
    default_sink().as_ref() == Ok(&expected.0)
        && sinks()
            .ok()
            .and_then(|list| output(&list, &expected.0))
            .as_ref()
            == Some(expected)
}

pub(super) fn apply(
    dir: &Path,
    curve: &Curve,
    expected: Option<&Output>,
) -> Result<Output, String> {
    require_local_session()?;
    curve.validate()?;
    let current = default_sink()?;
    let outputs = sinks()?;
    let target = eq_target(&outputs, &current).unwrap_or_else(|| current.clone());
    if SINKS.contains(&target.as_str()) || !outputs.iter().any(|s| s["name"] == target) {
        return Err("Select a connected audio output before applying EQ.".into());
    }
    let binding = output(&outputs, &target).ok_or("Output unavailable.")?;
    if let Some(expected) = expected
        && (binding != *expected || current != target)
    {
        return Err("Audio output changed during login.".into());
    }
    let name = SINKS[usize::from(current == SINKS[0])];
    if eq_target(&outputs, name).is_some() {
        stop(name)?;
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{name}.conf"));
    fs::write(&path, config(curve, name, &target)).map_err(|e| e.to_string())?;
    run(
        "systemd-run",
        &[
            "--user",
            "--collect",
            "--quiet",
            "--service-type=exec",
            "--unit",
            name,
            "pipewire",
            "-c",
            path.to_str().ok_or("Invalid configuration path.")?,
        ],
    )?;
    if let Err(error) = activate(name, &binding, &current) {
        let cleanup = stop(name);
        return Err(match cleanup {
            Ok(()) => error,
            Err(e) => format!("{error} {e}"),
        });
    }
    for old in SINKS {
        if old != name && eq_target(&outputs, old).is_some() {
            stop(old)?;
        }
    }
    Ok(binding)
}

fn activate(name: &str, binding: &Output, current: &str) -> Result<(), String> {
    let target = binding.0.as_str();
    for _ in 0..30 {
        let outputs = sinks()?;
        if output(&outputs, target).as_ref() != Some(binding) {
            return Err("Audio output disconnected.".into());
        }
        if eq_target(&outputs, name).as_deref() == Some(target) {
            if eq_target(&outputs, current).is_some() {
                let old = outputs.iter().find(|s| s["name"] == current).unwrap();
                let (left, right, mute) = levels(old)?;
                run(
                    "pactl",
                    &[
                        "set-sink-volume",
                        name,
                        &left.to_string(),
                        &right.to_string(),
                    ],
                )?;
                run(
                    "pactl",
                    &["set-sink-mute", name, if mute { "1" } else { "0" }],
                )?;
            }
            return switch(current, name);
        }
        thread::sleep(Duration::from_millis(75));
    }
    Err("EQ did not appear. Check PipeWire filter-chain and PipeWire Pulse.".into())
}

fn levels(sink: &Value) -> Result<(u64, u64, bool), String> {
    let volume = &sink["volume"];
    match (
        volume["front-left"]["value"].as_u64(),
        volume["front-right"]["value"].as_u64(),
        sink["mute"].as_bool(),
    ) {
        (Some(left), Some(right), Some(mute)) => Ok((left, right, mute)),
        _ => Err("Could not preserve EQ volume and mute.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_launch_and_hearthspace_activation_resolve_the_same_session() {
        let runtime = "/run/user/1000";
        let vars: std::collections::HashMap<_, _> =
            hearthspace_desktop::environment::audio(runtime, |_| None)
                .into_iter()
                .collect();
        assert!(local_session(runtime, |_| None));
        assert!(local_session(runtime, |k| vars.get(k).cloned()));
        assert!(!local_session(runtime, |k| (k == "PULSE_SERVER")
            .then(|| "tcp:other".into())));
        assert!(!local_session(runtime, |k| (k == "PIPEWIRE_REMOTE")
            .then(|| "pipewire-1".into())));
    }

    #[test]
    fn headphones_and_speakers_on_one_sink_are_distinct_login_outputs() {
        let mut list = [json!({"name":"analog","active_port":"headphones"})];
        let headphones = output(&list, "analog").unwrap();
        assert_eq!(headphones.1.as_deref(), Some("headphones"));
        list[0]["active_port"] = json!("speakers");
        assert_ne!(output(&list, "analog"), Some(headphones));
        assert_eq!(output(&list, "bluetooth"), None);
    }

    #[test]
    fn only_our_named_virtual_outputs_can_restore_a_target() {
        let outputs = [
            json!({"name": SINKS[0], "properties":{"hearthspace.target":"headphones"}}),
            json!({"name": SINKS[1], "properties":{}}),
            json!({"name":"other", "properties":{"hearthspace.target":"headphones"}}),
        ];
        assert_eq!(eq_target(&outputs, SINKS[0]).as_deref(), Some("headphones"));
        assert_eq!(eq_target(&outputs, SINKS[1]), None);
        assert_eq!(eq_target(&outputs, "other"), None);
        assert_eq!(eq_target(&[], SINKS[0]), None);
    }

    #[test]
    fn reapplying_requires_both_channels_and_mute() {
        let mut sink = json!({"volume":{"front-left":{"value":21000},"front-right":{"value":32000}},"mute":true});
        assert_eq!(levels(&sink).unwrap(), (21000, 32000, true));
        sink["volume"]["front-left"] = Value::Null;
        assert!(levels(&sink).is_err());
    }
}
