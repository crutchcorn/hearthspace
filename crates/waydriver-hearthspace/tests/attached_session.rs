//! Opt-in integration against the built compositor, without changing host sessions.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::ChildStdout,
    time::{Instant, sleep, timeout},
};
use waydriver::{CaptureBackend, CompositorRuntime};
use waydriver_hearthspace::{
    HearthspaceCapture, HearthspaceCompositor, SessionOwnership,
    accessibility::SessionAccessibility,
};

#[path = "support/private_accessibility.rs"]
mod private_accessibility;

#[path = "attached_session/owned_process.rs"]
mod owned_process;
use owned_process::OwnedProcess;

#[tokio::test]
async fn attach_discovers_shell_on_private_bus_and_preserves_the_desktop() {
    if std::env::var("HEARTHSPACE_E2E").as_deref() != Ok("1") {
        eprintln!("set HEARTHSPACE_E2E=1 to test against the built compositor");
        return;
    }
    let binary = std::env::var_os("HEARTHSPACE_BINARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/hearthspace")
        });
    let runtime = tempfile::tempdir().unwrap();
    let socket = runtime.path().join("attached.sock");

    let mut bus = OwnedProcess::spawn(
        Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .env("XDG_RUNTIME_DIR", runtime.path())
            .env_remove("AT_SPI_BUS_ADDRESS")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
    .unwrap();
    let stdout = ChildStdout::from_std(bus.take_stdout().unwrap()).unwrap();
    let mut lines = BufReader::new(stdout).lines();
    let address = timeout(Duration::from_secs(5), lines.next_line())
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let helpers = private_accessibility::PrivateAccessibility::start(runtime.path(), &address)
        .await
        .unwrap();
    let mut desktop = OwnedProcess::spawn(
        Command::new(binary)
            .args(["--headless", "--headless-size", "800x600"])
            .env("XDG_RUNTIME_DIR", runtime.path())
            .env("HEARTHSPACE_WAYLAND_DISPLAY", "wayland-attached")
            .env("HEARTHSPACE_COMMAND_SOCKET", &socket)
            .env("DBUS_SESSION_BUS_ADDRESS", &address)
            .env("HEARTHSPACE_SESSION_BUS_ADDRESS", &address)
            .env_remove("AT_SPI_BUS_ADDRESS")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    )
    .unwrap();

    let mut adapter = HearthspaceCompositor::attach(runtime.path(), "wayland-attached", &socket);
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if adapter.start(None, None).await.is_ok() {
            break;
        }
        assert!(
            desktop.is_running().unwrap(),
            "desktop exited during startup"
        );
        assert!(Instant::now() < deadline, "desktop startup timed out");
        sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(adapter.ownership(), SessionOwnership::Attached);
    let accessibility = SessionAccessibility::new(&address).unwrap();
    accessibility.enable(Duration::from_secs(5)).await.unwrap();
    for selector in [
        // Popup triggers expose their pressed state; Zoom in is momentary.
        "//ToggleButton[@name='Canvas map' and @focusable='true']",
        "//Button[@name='Zoom in' and @focusable='true']",
    ] {
        loop {
            let matches = accessibility
                .find(selector, Duration::from_secs(5))
                .await
                .unwrap();
            if !matches.is_empty() {
                assert_eq!(matches.len(), 1);
                break;
            }
            assert!(
                Instant::now() < deadline,
                "shell accessibility startup timed out: {selector}"
            );
            sleep(Duration::from_millis(50)).await;
        }
        accessibility
            .activate(selector, Duration::from_secs(5))
            .await
            .unwrap();
    }
    timeout(Duration::from_secs(5), async {
        loop {
            let mut stream = tokio::net::UnixStream::connect(&socket).await.unwrap();
            stream.write_all(b"status\n").await.unwrap();
            let mut reader = BufReader::new(stream);
            let mut header = String::new();
            reader.read_line(&mut header).await.unwrap();
            let size: usize = header.strip_prefix("ok ").unwrap().trim().parse().unwrap();
            assert!(size < 64 * 1024);
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes).await.unwrap();
            let status: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            if status["viewport"]["scale"] == 1.25 {
                break;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("semantic Zoom in action changed viewport scale");
    let capture = HearthspaceCapture::new(adapter.state().unwrap());
    let stream = capture.start_stream().await.unwrap();
    assert!(
        capture
            .grab_screenshot(&stream)
            .await
            .unwrap()
            .starts_with(b"\x89PNG")
    );

    adapter.stop().await.unwrap();
    drop(adapter);
    assert!(
        desktop.is_running().unwrap(),
        "detach killed an external compositor"
    );
    assert!(socket.exists(), "detach removed external runtime files");
    assert!(
        capture
            .grab_screenshot(&stream)
            .await
            .unwrap()
            .starts_with(b"\x89PNG")
    );

    desktop.stop().unwrap();
    drop(helpers);
    bus.stop().unwrap();
}
