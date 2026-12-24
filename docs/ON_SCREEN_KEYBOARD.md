# On-screen keyboard

Choose **On-screen keyboard** in the Canvas tools chooser or press
**Super+F8**. **Hide** closes the keyboard. Super+K still opens canvas
search. The keyboard targets the focused app. Tap the field first if the app
doesn't have focus.

Touching an app surface opens the keyboard automatically if Wayland
text-input-v3 is active on that surface or becomes active within one second.
The signal identifies the surface, so a tap outside an active field on the
same surface can also open the keyboard. Disabling text input or leaving that
app closes an automatically opened keyboard. A manually opened keyboard can
stay visible while you change focus. Use the manual toggle for apps that
don't signal editable focus, including X11 apps.

## Layouts

- **Dock** pins the keyboard to the bottom of the display. Windows move
  up to clear it. Taller windows temporarily scale down to fit above it.
  Closing the keyboard restores the desktop without changing saved positions.
- **Float** lets you drag **Move** or **Resize**. You can also drag the
  bottom or right edge to resize. Changes take effect on release. This mode
  floats over the app and releases the space reserved by Dock or Split.
- **Split** keeps the bottom space reserved and separates the keys for two
  thumbs. Adjust the gap with **Gap−** and **Gap+** on the letters page.

Changing layout cancels unfinished touches. Other displays keep their
existing work areas.

## Typing

The first layout targets English with a US keymap. **ABC**, **#+=** and
**Fn** switch between letters, symbols and function/navigation keys.
Hold a modifier and tap another key, or tap modifiers in sequence. For
example, tap Ctrl, then C. Tap a pending modifier again to clear it.

Hold a vowel for accents, slide to a choice in the second row and release.
Lift away from the choices to cancel. Drag horizontally on Space to move
the caret. Hold Back to repeat deletion.

**Emoji** opens a local picker. Type a name to filter results, use **Group**
to cycle categories and **Prev** or **Next** to page. Select a result to
insert the whole sequence. **ABC** returns to typing. Clients supporting
text-input-v3 receive a single text commit. Other clients get temporary
keysym input through Smithay. Support for this fallback and glyph coverage
varies across applications and fonts.

**Media** provides [volume and brightness](AUDIO_AND_BRIGHTNESS.md) with the
usual on-screen feedback. Playback uses an MPRIS player on the session bus.
A dot before a transport label indicates an unavailable action. When several
players are open the first discovered player supplies the controls.

## Implementation and checks

The compositor keeps the keyboard surface out of keyboard focus and sends
layout snapshots to the shell. The shell draws the rows defined by the shared
keyboard model. Each contact belongs to the seat until release or cancellation.
A latched or held modifier becomes part of the next complete key stroke on
a dedicated Smithay source. The keyboard works with remote input disabled.

The [headless tests](E2E_TESTING.md) include a text-input-v3 client and check
focus, simultaneous fingers, cancellation and Unicode delivery. For physical
acceptance, also exercise combined hardware and touch input, output changes,
locking mid-press, and hardware feedback under the
[native harness](NATIVE_TESTING.md).
