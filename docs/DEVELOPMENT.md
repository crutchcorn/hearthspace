# Development workflows

Start with [CONTRIBUTING](../CONTRIBUTING.md) for dependencies and the full check
sequence. These commands run from the repository root as the normal user.

## Prebuild the development runtime

Before the first session launch, build the runtime packages outside the
supervisor's 120-second startup budget. A fresh build can exceed that budget
while preparing helpers or waiting for the desktop to become ready.

Use the same inventory-driven commands as the native development harness:

```sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
PYTHONPATH=scripts python3 - <<'PY'
import os
import subprocess

from runtime_artifacts import development_commands

for command in development_commands(os.environ["CARGO_TARGET_DIR"]):
    subprocess.run(command, check=True)
PY
```

This builds each runtime package serially with its development feature selection,
including the native backend. Keep `CARGO_TARGET_DIR` consistent when launching
the session. Repeat the prebuild after dependency changes or clearing build
artifacts; incremental startup builds still count toward the deadline.

After the Rust build, [prepare Satellite's private Xwayland](SATELLITE.md#prepare-the-private-server)
beside the actual compositor executable. This explicit normal-user step stays
outside the startup budget. Repeat it after the pinned server requirements change;
missing or mismatched receipts are rejected, without using the system server.

The runtime binary/package inventory is
[`scripts/runtime-artifacts.json`](../scripts/runtime-artifacts.json).
Installer, harness, and development bootstrap consume it. If you add a required
helper, update that contract and its tests. Development launchers use Cargo's
reported executable rather than assuming `target/debug`; installed releases use
adjacent binaries and don't depend on a checkout.

## Prepare an installable runtime

Build the optimized runtime from the same inventory:

```sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
PYTHONPATH=scripts python3 - <<'PYBUILD'
import os
import subprocess
from runtime_artifacts import runtime_build_command

command = runtime_build_command(os.environ["CARGO_TARGET_DIR"], release=True)
subprocess.run(command, check=True)
PYBUILD
```

Then [prepare the private server](SATELLITE.md#prepare-the-private-server) with
`--compositor "$CARGO_TARGET_DIR/release/hearthspace-compositor"`. Install using
`--no-build --binary-dir "$CARGO_TARGET_DIR/release"` as described in
[graphical login](LOGIN_SESSION.md). Neither preparation nor these builds change
the installed session; installation is an explicit separate operation.

After an unclean reboot, preserve the logs and inspect build artifacts before
using them. A file's name, size, or modification time does not establish that
its contents survived. Remove only affected build-cache entries and rebuild;
never run an invalid executable or treat a successful earlier test suite as
validation of the interrupted build.

## Run the complete desktop

```sh
cargo run --locked -- --dev
cargo run --locked -- --dev --no-watch-apps
cargo run --locked -- --dev --dry-run --print-env
```

The root package is the session supervisor. It starts the compositor, shell,
settings daemon, and optional Settings build watcher with session-specific
runtime paths. The watcher requires `cargo-watch` or `watchexec` on PATH; without
either, Settings builds when first launched. `--no-watch-apps` disables the
watcher explicitly. Development startup prepares required helpers before using
them, within the startup budget described above. On a real TTY it chooses the
native backend; inside another graphical desktop it chooses nested mode.
Backend selection is explicit in the child command, so stale inherited display
variables don't choose it accidentally.

Native development starts its own session bus, so it can run from a TTY while
another desktop is still logged in. Notifications, portals, and application
activation use that private bus without taking over the other desktop's
services. The supervisor stops its bus when the session ends. A small observer
watches the supervisor and broker through Linux process file descriptors so a
supervisor crash also terminates the owned broker, even when an exec transition
clears the parent-death signal. An explicitly supplied `--private-session-bus`
remains externally owned.

Installed login sessions continue using the standard user bus, where Hearthspace
provides `org.freedesktop.Notifications`. Development isolation does not disable
notifications or change that installed-session binding.

Nested mode is useful for fast UI work, but the host can intercept keys and
mouse gestures. It doesn't establish native display, power, or lock behavior.
Prefer an explicit host-shortcut change you can undo over copying a global
collection of desktop settings. `--scroll-zooms` on a direct compositor run can
help when the host intercepts modifiers.

## Isolate a compositor behavior

```sh
cargo run --locked -p hearthspace-compositor --bin hearthspace -- --winit
cargo run --locked -p hearthspace-compositor -- --headless --no-shell
cargo run --locked -p hearthspace-compositor -- --headless --no-shell --headless-size 1280x720 --headless-scale 2
```

Use `--bin hearthspace` when the direct run should start a shell. Shell startup
re-executes the current binary with `--shell`; the default `hearthspace-compositor`
binary doesn't handle that mode, so direct runs of it need `--no-shell`. The
complete session starts its shell separately.

`--winit`, `--headless`, and `--tty` are mutually exclusive. Headless uses an
offscreen output, defaulting to 1280×720 at scale 1. `--no-shell` lets a fixture
supply only the clients under test. The native `--tty` path requires the `udev`
feature; use the [owned native harness](NATIVE_TESTING.md) for automated runs.

`--exit-after-ms` asks the compositor to exit from its event loop, but can't
recover a stuck loop. The native harness's independent watchdog owns that case.
Native emergency exit chords are Ctrl+Alt+Backspace and Ctrl+Alt+Esc.

For a focused regression:

```sh
cargo test --locked -p hearthspace-compositor --features e2e,test-apps --test headless_control canvas_search
```

Follow [E2E testing](E2E_TESTING.md) for graphics/accessibility setup and required
checks. Private socket fixtures should not attach to the host desktop's bus or
Wayland display.

## Settings and shared UI

For standalone Settings work, run the daemon and app in separate terminals:

```sh
cargo run --locked -p hearthspace-settingsd
cargo run --locked -p hearthspace-settings
```

These defaults use the normal settings profile, including
`~/.config/hearthspace/config.toml`. Use an isolated session when a test should
not modify your own preferences. [Settings](SETTINGS.md) documents overrides,
transactions, and live refresh.

Inspect reusable controls in the storybook:

```sh
cargo run --locked -p hearthspace-ui-storybook
cargo check --locked -p hearthspace-ui-components -p hearthspace-ui-storybook
```

The Shared Controls entries cover buttons, text fields, switches, checkboxes,
select menus, level bars, and sliders. Use the Light/Dark button and Accent menu
to inspect the same values in each theme. Preview interactions update the
Controls panel; changing stories retains edits. The Password and Invalid entries
are explicitly marked masked visual samples: the current Masonry editor has no
password-masking mode, so these samples do not accept text.

Put reusable primitives and theme properties in `crates/ui-components`, keep
feature state in its consumer, and add a story for new shared controls.
`xilem-storybook` remains independent of Hearthspace's theme. See [UI](UI.md)
for sizing, focus, interaction, and accessibility conventions.

The `test-apps` feature includes GTK and clipboard fixtures. It is unnecessary
for ordinary desktop use:

```sh
cargo run --locked -p hearthspace-compositor --bin hearthspace --features test-apps -- --gtk-test-app
```

## Assets and native input

[Cursor assets](CURSOR.md#cursor-assets) documents editable artwork, hotspots,
and regeneration. [UI](UI.md#icons-and-artwork) covers shared native glyphs and
application artwork. Keep generated assets beside their editable sources and
check the result at the actual output density.

Virtual-input fixtures exercise the native gesture path without relying on a
particular laptop. Follow [pinch and touch](PINCH_ZOOM.md#verification-boundaries),
[GTK touch testing](GTK_TOUCH_TESTING.md), and [native testing](NATIVE_TESTING.md)
for owned device creation, sequence cancellation, and cleanup. Build before
claiming a VT; these workflows are separate from headless regressions.

```sh
scripts/pinch-smoke --session "$(mktemp -d -t hearthspace-pinch.XXXXXX)"
scripts/pan-smoke --session "$(mktemp -d -t hearthspace-pan.XXXXXX)"
```

Run them serially. Both default to touchpad and touchscreen coverage; use
`--device touchpad` or `--device touchscreen` for a focused run. Each run owns
its session and temporary input devices and must restore the original VT.

## Read the right logs

Tracing is enabled without an extra Cargo feature. Start broad, then narrow the
module when investigating a noisy path:

```sh
RUST_LOG=info cargo run --locked -- --dev --no-watch-apps
RUST_LOG=hearthspace_compositor=debug,smithay=warn cargo run --locked -p hearthspace-compositor -- --headless --no-shell
RUST_LOG=hearthspace_compositor::compositor::input=trace cargo run --locked -p hearthspace-compositor -- --headless --no-shell
```

Native runs retain `session.json`, `session.log`, binary hashes, and command
results in their explicit artifact directory. Keep the original failed run when
retrying; a later pass doesn't diagnose the earlier failure.

The private control socket is passed through `HEARTHSPACE_COMMAND_SOCKET`.
Use the typed clients in `hearthspace-ipc` or the documented agent commands
instead of adding another framing implementation. Ordinary replies use `ok`
or `err`; payload replies carry a bounded byte count. Launch acceptance has
separate deadline/cancellation semantics. See [architecture](ARCHITECTURE.md)
and [native testing](NATIVE_TESTING.md).

## Dependency work

Cargo fetches pinned upstream revisions, with local repairs selected by the
workspace's patch table. Inspect [`patches/README.md`](../patches/README.md)
and the affected vendor provenance before updating them. Check upstream for an
existing repair before building another workaround.

Xilem, Masonry, rendering dependencies, and feature-enabling dependencies must
remain compatible. Changing one major version independently can create a second
copy that doesn't enable the intended features. Use `cargo tree` to inspect the
actual graph, then run the full checks after a dependency change.

The toolkit is pinned to Xilem/Masonry 0.5.0 at release revision `07621435`, which
requires Rust 1.100. Its Parley/Fontique and Imaging/WGPU versions must move
together; feature-enabling dependencies must target the version actually used
by the toolkit. In particular, enable Fontique's Fontconfig loader on 0.12, not
on an additional newer or older copy. The former Naga 28 feature workaround is
no longer needed by this renderer stack.

Masonry's testing helpers now use explicit widget tags. Tests that discover
widgets by accessible name use `hearthspace_ui_components::testing::HarnessExt`
with the `test-support` feature. Those helpers retain real widget geometry, hit
checks, focusability and complete pointer sequences; they do not substitute
application handlers. Masonry 0.5's raster test harness uses Vello CPU, while
real-window fixtures use the same Imaging Vello renderer as Xilem. Both boundaries
need coverage during toolkit refreshes.

The 0.5 raster harness applies the render root's output scale. Do not add a
second widget transform in compositor raster embeddings. A simulated live
rescale must also send the physical-size resize event, as the window host does,
so layout uses the new logical dimensions.

Rounded shell popups still bracket descendant painting with a rounded clip in
`paint`/`post_paint`; the released layout clip API accepts rectangles only.
The debug validator reports each partial fragment as unbalanced, although the
composed scene is balanced and validated before CPU rendering. The full-bleed
popup regressions check the complete scene and transparent corners. Preserve
that behavior while upstream's [shape-clipping work](https://github.com/linebender/xilem/pull/1629)
remains outside the released API; replacing the mask with a rectangle would
change the visible popup corners.

Some direct dependency versions remain intentionally coupled: Fontique follows
Parley; the AT-SPI/Waydriver stack still requires Zbus 5; X11 fixtures match the
X11rb version used by Smithay/Satellite; and PAM's build-time Bindgen feature bridge
must match PAM's 0.69 dependency even though the compositor uses newer Bindgen.
Hugging Face Hub 1.0 replaces the cache/client API; its migration is separate from
this toolkit refresh, so the existing model cache remains on 0.4.3.
