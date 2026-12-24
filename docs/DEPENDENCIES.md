# Development dependencies

The examples use Ubuntu 26.04 package names unless marked for Fedora.
Install only the optional groups needed for your work.
Run builds as your normal user. Use `sudo` for package installation and the
specific native session operations that need it.

## Fedora 45

Install Rust through rustup as described below. For the development runtime,
including the GTK locker, build dependencies for Satellite and its private
Xwayland, and the desktop tools described below, install these Fedora packages.

```sh
sudo dnf install \
  gcc gcc-c++ make pkgconf-pkg-config clang clang-devel \
  wayland-devel wayland-protocols-devel wayland-utils libinput-devel \
  libxkbcommon-devel libxkbcommon-x11-devel systemd-devel libseat-devel \
  mesa-libgbm-devel libglvnd-devel libdrm-devel libxcvt-devel \
  glib2-devel gtk4-devel gtk4-layer-shell-devel pam-devel \
  gstreamer1-devel gstreamer1-plugins-base-devel xcb-util-cursor-devel \
  libxcb-devel python3 dbus-daemon xdg-utils liberation-sans-fonts \
  mate-polkit xdg-desktop-portal xdg-desktop-portal-gtk fuse3 \
  gsettings-desktop-schemas pulseaudio-utils upower foot zenity xkbcomp \
  curl patch meson ninja-build libXfont2-devel libxkbfile-devel \
  libxshmfence-devel libmd-devel libtirpc-devel libfontenc-devel \
  mesa-libGL-devel mesa-libEGL-devel xorg-x11-proto-devel \
  xorg-x11-xtrans-devel libepoxy-devel libXdmcp-devel pipewire-devel inih-devel
```

Fedora packages the GTK 4 session lock API with `gtk4-layer-shell-devel`.
Check it with `pkg-config --modversion gtk4-layer-shell-0`. Native startup also
requires the [patched portal backend](SCREEN_SHARING.md#runtime-requirements),
even if you do not intend to share a screen. The Fedora packages above cover
its build dependencies. Start at `hearthspace_checkout="$PWD"` in that guide
and complete the backend installation before switching VTs.

Follow the
[development prebuild](DEVELOPMENT.md#prebuild-the-development-runtime)
and private server preparation steps as your regular user. The PAM service
and native automation requirements below still apply. To undo the package
installation, review the transaction and use `dnf remove` only for newly
installed packages that other software no longer needs.

## Rust and native libraries

Install Rust through [rustup](https://rustup.rs/). The repository's
[`rust-toolchain.toml`](../rust-toolchain.toml) selects the toolchain, Clippy,
rustfmt, rust-analyzer, and Rust sources automatically. Check it with
`rustup show` from the repository root; changing your global default isn't needed.

```sh
sudo apt-get update
sudo apt-get install -y \
  build-essential pkg-config clang libclang-dev \
  libwayland-dev wayland-protocols wayland-utils libinput-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libudev-dev libseat-dev \
  libgbm-dev libegl1-mesa-dev libgles2-mesa-dev libdrm-dev libxcvt-dev \
  libsystemd-dev libglib2.0-dev libglib2.0-bin libgtk-4-dev \
  libgtk4-session-lock-dev libgtk4-layer-shell-dev libpam0g-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  libxcb-cursor-dev libxcb-composite0-dev libxcb-res0-dev \
  python3 python3-venv dbus xdg-utils fonts-liberation
```

The locker requires GTK 4.12 or newer and the native `gtk4-session-lock` library;
use version 1.3 or newer for its lifecycle fixes. These are separate from the
Rust bindings fetched by Cargo. The GStreamer development libraries support
workspace test targets. `fonts-liberation` supplies the shell's intended font.
The pkg-config name for xkbcommon is `xkbcommon`, not `libxkbcommon`.

The XCB cursor, Composite, and X-Resource development packages build the pinned
Satellite compatibility helper. They add headers and linker metadata, without
changing the running X server. Remove these development packages with
`sudo apt-get remove libxcb-cursor-dev libxcb-composite0-dev libxcb-res0-dev`
when this checkout no longer needs to build the helper.

The compositor and shell need working graphics drivers. For software-rendered
headless tests, install `libgl1-mesa-dri` and `mesa-vulkan-drivers`, then follow
[the E2E environment setup](E2E_TESTING.md).

## Desktop runtime

A full native session uses logind/libseat and these runtime packages:

```sh
sudo apt-get install -y \
  mate-polkit xdg-desktop-portal xdg-desktop-portal-gtk fuse3 \
  gsettings-desktop-schemas pulseaudio-utils upower foot zenity \
  x11-xkb-utils libxfont2 libxcvt0 libxshmfence1 libxcb-cursor0
```

- MATE polkit supplies a Wayland-capable authentication agent. Don't substitute
  an agent that assumes X11 window handles.
- The GTK portal backend provides file dialogs and related desktop integration.
  `zenity` provides the explicit screen/window sharing chooser and the optional
  file-dialog fallback. Screen sharing also requires portal-wlr 0.8.4 with the
  Hearthspace backend patches and PipeWire; follow
  [screen-sharing setup](SCREEN_SHARING.md#runtime-requirements) to build and
  install the pinned backend.
- `pactl` from `pulseaudio-utils` must support JSON output (version 16 or newer).
  It works with PulseAudio or PipeWire's PulseAudio service; no second audio
  server is needed. See [sound and brightness](AUDIO_AND_BRIGHTNESS.md).
- UPower supplies battery/UPS status. Systems without a battery need no fake
  indicator. The bundled Satellite helper and private Xwayland enable X11 applications;
  prepare them using the workflow below. `x11-xkb-utils` supplies `xkbcomp`,
  which the private server uses to compile keyboard maps. The Xfont, xcvt,
  xshmfence and XCB cursor libraries support that server and Satellite at runtime.
  Removing these packages reverses this dependency installation; retain any
  also used by other desktops.
- Super+Return launches `foot` directly, so the terminal shortcut requires it.
  The same terminal is also used by integration tests.
- Installed GSettings schemas and `glib-compile-schemas` let the supervisor
  prepare private GTK window-control defaults. Existing user overrides remain
  authoritative; no host dconf settings are rewritten.

On multi-GPU systems, the optional `switcheroo-control` package supplies the
system-bus GPU information used by the per-application graphics preference.
Hearthspace queries that service when preparing a requested offloaded launch;
it does not change the host's GPU mode or publish those variables to the whole
session. Without an eligible service result, the application launches normally.
The saved preference remains available for a later launch. See
[application graphics preferences](APPS.md#application-graphics-preference).

The [installer](LOGIN_SESSION.md) provisions the dedicated `hearthspace-lock`
PAM service through a checked transaction and preserves custom policies.
For a source-tree native run, use
`scripts/install-session install-lock` to install only the lock policy. It
includes the system login authentication and account rules. The command
preserves existing policies and installs no graphical session. Remove the
unchanged development policy with `scripts/install-session uninstall-lock`
once no session depends on it. Graphical installations leave an existing
development policy under separate ownership. A missing or unreadable policy
makes locking unavailable. Never add an authentication bypass for development.

Shared permission/document and GTK/frontend portals remain user-manager services.
The screen-sharing backend is session-owned in both modes. Private test sessions
own their separate helpers and profiles. Read [application integration](APPS.md)
before diagnosing bus, audio, or portal routing by changing global environment
variables. Hearthspace doesn't require persistent logind configuration, new
backlight permissions, or disabling application sandboxes.

## Satellite's private Xwayland build

Satellite uses a separately prepared Xwayland with surface-target
input routing. Development additionally needs these tools and headers:

```sh
sudo apt-get install -y --no-install-recommends \
  curl patch x11-xkb-utils meson ninja-build libxfont-dev libxcvt-dev libxkbfile-dev \
  libxshmfence-dev libmd-dev mesa-common-dev libtirpc-dev
```

These packages do not replace the running Xwayland executable or change host
configuration. `libxfont-dev` also installs `libfontenc-dev`. Remove the same
packages with `apt-get remove` when no longer needed; remove that transitive
header package only if it was newly installed and is no longer needed.

The exact source archive and input patch hashes are recorded in
[`data/xwayland-requirements.json`](../data/xwayland-requirements.json).
Preparation is explicit and runs as the normal user, never during session
startup. [Preparation and packaging](SATELLITE.md#prepare-the-private-server)
retain the build inputs and stage verified companions beside the compositor.
The installer includes the private binary and notices; it never replaces the
system Xwayland package.

## Test and recording tools

```sh
sudo apt-get install -y \
  at-spi2-core libayatana-appindicator3-1 libgtk-3-0t64 \
  libinput-tools python3-evdev ffmpeg
```

AT-SPI and AppIndicator support are needed for the corresponding required
integration tests. `python3-evdev` and `libinput-tools` are for native input
fixtures; these use temporary owned
uinput devices, without persistent udev rules. FFmpeg supplies `ffmpeg` and
`ffprobe` for [recordings](NATIVE_RECORDING.md).

For optional [GTK touch and titlebar acceptance](GTK_TOUCH_TESTING.md), also
install:

```sh
sudo apt-get install -y python3-gi gir1.2-gtk-3.0 gnome-calculator
```

The fixtures use Python's PyGObject bindings and GTK 3 introspection data; the
touch workflow also exercises GNOME Calculator. The titlebar matrix needs GTK 4
introspection data (`gir1.2-gtk-4.0`), provided by the `libgtk-4-dev` dependency
above.

Native automation additionally requires systemd/logind, login PAM, `util-linux`,
a spare VT on `seat0`, and authorized noninteractive sudo. The agent must stay
outside the desktop under test. Don't make a blanket sudoers or lingering change
as part of setup; have the machine's administrator choose an appropriate access
policy. See [native testing](NATIVE_TESTING.md).

Use Ruff 0.17.0, matching CI, in a virtual environment outside the repository or
a tool runner:

```sh
ruff_env="${XDG_DATA_HOME:-$HOME/.local/share}/hearthspace-dev/ruff-venv"
python3 -m venv "$ruff_env"
"$ruff_env/bin/pip" install ruff==0.17.0
"$ruff_env/bin/ruff" check scripts
"$ruff_env/bin/ruff" format --check scripts
```

Use that executable in place of `ruff` in the contributor checks unless it's on
PATH. On Fedora, `sudo dnf install cargo-deny` supplies the dependency audit tool.
Alternatively, install `cargo-deny` through its
[upstream instructions](https://github.com/EmbarkStudios/cargo-deny#installation).
Neither tool needs a system Python override or root-owned Cargo files.

## Optional integrations

- **Settings development watcher:** put either `cargo-watch` or `watchexec` on
  PATH to rebuild Settings as you edit. The supervisor prefers `cargo-watch` when
  both are available. Use `--no-watch-apps` to disable it; neither tool is needed
  for an ordinary desktop session.
- **Remote desktop:** WayVNC 0.9 or newer, with the capture protocols used by
  Hearthspace. Follow [remote desktop](REMOTE_DESKTOP.md) for localhost binding,
  authentication, and SSH transport.
- **Local AI:** an already-installed Ollama service supporting the D1
  `POST /v1/systemone` endpoint. Ordinary `/api/chat` support isn't sufficient.
  Hearthspace's opt-in manages its model, not the host service. See
  [window groups](WINDOW_GROUPS.md).
- **Application acceptance:** install the actual apps you intend to test. Use
  private profiles and the [daily-app workflow](DAILY_APPS_TESTING.md). Browser
  package choices and Snap constraints belong to [app compatibility](APPS.md)
  and [Snap applications](SNAP_APPLICATIONS.md), not a required package downgrade.
- **Cursor editing:** install `x11-apps` for `xcursorgen` and ImageMagick; follow
  [cursor assets](CURSOR.md).

### Confined notification tools

A distribution's `notify-send` AppArmor policy may omit notification capability
queries or action/closure signals. If denials establish that problem, inspect
[`scripts/setup/notify-send.apparmor`](../scripts/setup/notify-send.apparmor).
Merge its narrow rules into `/etc/apparmor.d/local/notify-send`, preserving any
existing local rules, then reload the owning profile:

```sh
sudo apparmor_parser -r /etc/apparmor.d/notify-send
```

The profile remains enforced. To undo the addition, remove only the added rules
and reload it again. Don't replace an administrator's local override or disable
AppArmor to make a notification test pass. See [notifications](NOTIFICATIONS.md).


Native display-mode fallbacks use the system **libxcvt** timing generator.
`libxcvt-dev` is required when building the compositor with `udev`;
`libxcvt0` is required at runtime (also used by the owned Xwayland server).
No display settings, driver parameters, or kernel modules need changing.

## Keyboard compatibility clients

The [keyboard acceptance checks](ON_SCREEN_KEYBOARD.md#repeating-the-checks)
use the native clipboard fixture and foot. The extended checks use Firefox,
Qt for Python, Electron and pygame-ce. For the latter three, use a private
test directory with Python 3.12, venv, pip, Node.js and npm. Run these
commands as your desktop user in the shell that will run the checks.

```sh
clients=$(mktemp -d)
python3.12 -m venv "$clients/venv"
"$clients/venv/bin/python" -m pip install --only-binary=:all: \
  PySide6-Essentials==6.12.1 pygame-ce==2.5.8
npm install --prefix "$clients" --no-audit --no-fund electron@45.8.2
export KEYBOARD_TEST_PYTHON="$clients/venv/bin/python"
export PATH="$clients/node_modules/.bin:$PATH"
electron --version
```

The version check lets Electron finish downloading before taking the VT.
Keep the browser sandbox enabled. The tests open a local page in dedicated
profiles. After the tests, close the shell and remove the temporary client
directory. The desktop itself does not require these fixture dependencies.

## Optional swipe encoder

[Swipe typing](ON_SCREEN_KEYBOARD.md#swipe-typing) includes an offline Rust
decoder. To add the [FUTO Swipe Model](https://huggingface.co/futo-org/futo-swipe),
review the [model terms](https://huggingface.co/futo-org/futo-swipe/blob/main/LICENSE.md).
The weights require visible attribution. Keep the Settings → Keyboard notice in builds
using the encoder. The repository contains neither weights nor Android code.

The recommended Linux x86-64 worker links ExecuTorch and XNNPACK into a
standalone executable. The installed directory takes about 10 MiB. Building
it needs Git, a C++17 toolchain, CMake 3.31, Ninja, strip and a temporary
Python 3.12 environment with venv and pip for kernel generation. Both
installers need curl, sha256sum and network access. Run as the desktop user
from the Hearthspace checkout.

```bash
work=$(mktemp -d)
git clone --depth 1 --branch v1.2.0 https://github.com/pytorch/executorch "$work/executorch"
git -C "$work/executorch" submodule update --init --depth 1 \
  backends/xnnpack/third-party/{XNNPACK,pthreadpool,FP16,FXdiv,cpuinfo} \
  third-party/{flatbuffers,gflags,pocketfft,json,flatcc}
scripts/swipe-build-env "$work/venv"
PATH="$work/venv/bin:$PATH" scripts/build-swipe-encoder "$work/executorch" "$work/build"
scripts/install-swipe-encoder --native "$work/build/swipe-encoder"
```

You can remove the temporary build directory after installation. For a
Python installation without a C++ build, run `scripts/install-swipe-encoder`
without arguments. Allow about 1.1 GiB plus download caches for that option.

The installer creates `$XDG_DATA_HOME/hearthspace/swipe` (normally
`~/.local/share/hearthspace/swipe`) and refuses to replace an existing
directory. It checks the model, vocabulary and license against pinned hashes.
The keyboard checks for this installation when first shown. Restart the
keyboard or start a new session after installing.

To revert, move that directory outside the lookup path and restart the
keyboard. Remove the moved directory when no longer needed. A failed install
can leave a partial directory. Move it aside before retrying. No system
service or elevated privileges are required.
