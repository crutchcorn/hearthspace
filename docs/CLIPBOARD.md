# Clipboard

Copy and paste between Wayland and X11 applications with their usual shortcuts.
Selecting text and middle-clicking uses a separate primary selection, leaving
the ordinary clipboard unchanged.

## Clean copy and paste

* **Ctrl+Alt+C** copies the selection as plain text. The next ordinary
  paste uses the cleaned version.
* **Ctrl+Alt+V** pastes a plain-text version of the current clipboard.

Release all keys to finish. On the on-screen keyboard you can also tap
**Edit**, **Alt**, **Copy** or tap **Alt**, **Paste**. Alt applies once.

Both commands use the app’s plain text, dropping rich formatting while
keeping line breaks and literal text such as Markdown. They remove known
tracking parameters like `utm_source`, `fbclid` and `gclid` from HTTP(S)
and www links, including links in paragraphs. For example,
`https://example.org/watch?id=4&utm_medium=email#intro` becomes
`https://example.org/watch?id=4#intro`. Recognized signed links are left
intact. This cannot remove every form of tracking.

Clean Paste leaves the clipboard intact for an active Wayland text input
when the result fits in a 4,000-byte commit. Otherwise it replaces the
clipboard with the cleaned text and sends **Ctrl+V**. Clean Copy requires
the app to support **Ctrl+C**. Both commands process up to 16 KiB of UTF-8
text and skip file lists and marked secrets. If cleaning fails, the app’s
original copy may remain on the clipboard.

## Clipboard history

Press **Super+C** or tap **History** beside **Paste** on the
[on-screen keyboard](ON_SCREEN_KEYBOARD.md). Release the shortcut keys,
then use **↑** and **↓** to highlight a copy and **Enter** to paste.
The chevrons move between pages of four. You can also tap an entry.
**Escape** or **Done** dismisses the picker. If the keyboard was already
open, it returns to its previous view. **Super+V** still selects desktop
items on the canvas.

Choosing an entry puts its full text on the ordinary clipboard and sends
**Ctrl+V** to the focused app. If your app uses a different paste binding,
use its own shortcut after choosing. **Clear all** removes the saved copies
and cancels pending reads. It leaves the current clipboard intact.

History holds the last 20 distinct UTF-8 text copies of up to 16 KiB each,
newest first. It lives in session memory and clears on lock or exit.
Hearthspace skips primary selections, file lists, image-only offers,
recognized password-manager markers and fields identified as sensitive
when Wayland text input activates. Apps can copy secrets without marking
them. Clear history after copying sensitive data from such apps.

The compositor reads history directly into locked memory and wipes each
buffer before releasing it, including canceled transfers and evicted entries.
Linux excludes these pages from swap, core dumps and forked children.
If the compositor cannot secure a new buffer, it skips that entry. Clean
Copy and Clean Paste also need a protected buffer to read from another
app. Ordinary copy and paste remain available.

History is still plaintext in memory. These protections apply to the
compositor’s history buffers. The live clipboard, picker previews, apps
and system hibernation images can contain separate copies.

The compositor requests plain text asynchronously without taking ownership.
Once saved, a copy can be selected even if the original app exits. A source
that closes too early or takes more than two seconds to finish can be
missed. Only the visible page of shortened previews goes to the keyboard
client while the picker is open.

## Selection ownership

Hearthspace uses Smithay's `wl_data_device` handling for ordinary Wayland
copy/paste. [Satellite](SATELLITE.md) owns the X11 selection bridge. Keyboard
focus controls which Wayland client receives clipboard and primary offers, so
reading a host selection through X11 requires an X11 window to have focus.
Applications in that X server share its trust boundary.

X11 owners can publish clipboard or primary data before any X11 window has
keyboard focus. A client-restricted standard data-control manager permits that
export. Satellite ignores the manager's host offers and reads host selections
through ordinary clipboard/primary offers. Each transfer retains its source
identity; a cancelled or destroyed source cannot serve a newer owner's data.
Window metadata contains no clipboard contents or history.

Desktop-file drags use Smithay's host offers. Satellite translates URI-list Copy
offers into XDND for X11 destinations, using the X backing origin rather than
the window's canvas home. Only a matching target response accepts a drop. A new
drag gets a distinct selection-owner window, so delayed status, finish and
selection requests cannot act on its successor. Escape, lock, source removal and
target destruction cancel the operation; releasing the held pointer must not
click a replacement window. The original desktop icons are not moved by an
application drop, including rejection. Other formats/actions and general
application-to-application cross-protocol drag-and-drop remain unsupported.

Agents can explicitly replace the clipboard with `hearthspace-agent clipboard-set`
or replace it and send a paste shortcut with `hearthspace-agent paste`. These
commands support Unicode, multiline text, and UTF-8 input files up to 16 KiB.
`paste --shortcut ctrl+shift+v` supports terminals using that binding. This changes
the ordinary clipboard; it does not change primary selection. The compositor owns
that explicit payload until replaced, and serves it through bounded asynchronous
transfers so a stalled paste recipient cannot freeze the desktop. The `type`
command retains its keyboard-event behavior and US ASCII mapping.

Selecting a calculator answer in [canvas search](CANVAS_SEARCH.md) also copies
compositor-owned text. Only the displayed answer replaces the ordinary clipboard;
editing or dismissing the query does not change it. The answer remains available
after the search field closes. The shell's native text fields, including canvas
search, use the clipboard provider for their actual Winit display. Wayland
copy, cut and paste use the focused client's Wayland connection and do not
require an X11 display. Clipboard-provider initialization and connection lifetime
are described in the [patch ledger](../patches/README.md#masonry-native-wayland-clipboard).

Large X11 transfers use Satellite's INCR implementation. Desktop-file transfers
use at most 64 KiB per X property chunk and verify both requestor window and
property when consuming an acknowledgment. The compatibility repairs and
refresh conditions are in the [dependency patch ledger](../patches/README.md).

## Regression workflow

The GTK fixture is a real editor running once with `GDK_BACKEND=wayland` and once
with `GDK_BACKEND=x11`. Tests send ordinary Ctrl+A/C/V through the compositor's
seat and compare the destination editor's exact text after GTK reports a
completed paste. Fixture JSON includes the actual backend and keyboard focus.
F5 reloads an input file into the editor so Unicode and long payloads do not
depend on the automation CLI's ASCII typing support.

For X11 Ctrl+C selections larger than 64 KiB, the fixture offers UTF-8 bytes
through GDK's normal clipboard API. This avoids a GTK 4.22 string serializer
deadlock addressed by [GTK commit `420845f7`](https://github.com/GNOME/gtk/commit/420845f7bd4ede96d72d175d159110a5b48181af).
The transfer still uses X11 INCR and ordinary destination paste;
small copies, cuts, and Wayland copies retain GtkTextView's standard bindings.
Fixture JSON records the last copy/cut's `clipboard_serialization` as
`gdk-utf8-bytes` or `gtk-text-view` (`none` before the first copy/cut). This is
test compatibility coverage, not a compositor workaround or validation of the
affected GTK string serializer.

Build the native session and test fixture:

```sh
cargo build --workspace --all-targets --features udev,e2e,test-apps
```

Run the headless regression with a private runtime and D-Bus session:

```sh
HEARTHSPACE_E2E=1 python3 -m unittest discover -s scripts/tests -p test_clipboard_headless.py -v
```

Set `HEARTHSPACE_CLIPBOARD_EVIDENCE` to a fresh directory to retain headless
artifacts. Without it, the test uses a temporary directory. The fixture binary, Satellite and its verified private Xwayland must be built; missing prerequisites fail an
enabled test. The headless bus has no service activation directories, and fixture
clients disable portals and GVfs so clipboard tests cannot create unrelated
desktop services or document-portal mounts in their temporary runtime.

Run the same clipboard workflow on a spare native VT, separately from headless
GPU tests:

```sh
scripts/clipboard-smoke --session "$PWD/artifacts/clipboard-native-1" --timeout 120
```

Choose a fresh session path. This command uses the binaries already built above,
starts an owned native session, and stops it on success or failure. The launcher retains its independent
watchdog. It preserves app logs, input text, observed editor state, command/results
JSON, and PNG/metadata captures; the final result requires VT restoration and
complete session cleanup. See [Native Testing](NATIVE_TESTING.md) for host
requirements and recovery.

The shared workflow covers primary-selection middle-click paste in both
directions and independence from the ordinary clipboard, copy and cut with Unicode/multiline text, large
transfers in both directions, clipboard replacement, source process exit, and
native Wayland copy/paste. A changed screenshot alone is not accepted as a
successful transfer. Source-exit cases occur after completed transfers; they do
not cover interruption during a transfer or an XWayland server crash. Cancellation
of in-flight transfers on XWayland disconnection remains an upstream limitation.
