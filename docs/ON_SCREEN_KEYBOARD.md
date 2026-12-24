# On-screen keyboard

Choose **On-screen keyboard** in the Canvas tools chooser or press
**Super+F8**. The down chevron hides it. Super+K still opens canvas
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

Open **Keyboard layout** at the left of the toolbar. The keyboard remembers
your layout, preferred hand, split gap and floating bounds until logout.

- **Docked** pins the keyboard to the bottom of the display. Windows move
  up to clear it. Taller windows temporarily scale down to fit above it.
  Closing the keyboard restores the desktop without changing saved positions.
- **Floating** releases the reserved space. Drag the bar beneath the keys
  to move the keyboard. Drag an edge or the bottom-right corner to resize.
  Changes take effect on release. When an app reports its caret position,
  the floating panel moves clear if there is room and returns to your chosen
  position when the caret moves away.
- **Split** separates the keys for two thumbs. Open the layout menu again
  for **Gap−** and **Gap+**. Space spans both halves.
- **One-handed** puts the keys on the right. Tap the chevron beside the
  keys to switch sides. As in Split, the whole bottom strip stays reserved.

Changing layout cancels unfinished touches. Other displays keep their
existing work areas.

## Typing

The first layout targets English with a US keymap. Tap **123** for numbers,
**#+=** for more symbols and **ABC** to return to letters. You can also hold
a top-row letter and slide to a digit.

Swipe the toolbar left for Media or right for function keys. Tap the dots to
cycle pages. The letter keys stay in place. Choose **Edit** for clipboard
commands and navigation, then **Done** to return. On narrow layouts swipe
through the commands, or use the dots to skip directly to the next page.
Clipboard actions send the usual Ctrl shortcuts to the app.

Hold a modifier and tap another key, or tap modifiers in sequence. For
example, tap Ctrl, then C. Tap a pending modifier again to clear it.

Hold a vowel for accents, slide to a choice in the second row and release.
Lift away from the choices to cancel. Drag horizontally on Space to move
the caret. Hold Back to repeat deletion. Wayland editors with active
text-input-v3 receive a temporary preview as you slide, followed by the chosen
text on release. Other apps receive only the final character.

The smile opens a local emoji picker. Type a name to filter results,
tap the category to change it and use the arrows to page. Tap the search text
to clear it. Select a result to insert the whole sequence. Tap the smile
again to return to typing. Clients supporting
text-input-v3 receive a single text commit. Other clients get temporary
keysym input through Smithay. Support for this fallback and glyph coverage
varies across applications and fonts.

**Media** provides [volume and brightness](AUDIO_AND_BRIGHTNESS.md) with the
usual on-screen feedback. Playback uses an MPRIS player on the session bus.
Unavailable transport buttons are dimmed. When several
players are open the first discovered player supplies the controls.

## Implementation and checks

The compositor keeps the keyboard surface out of keyboard focus and sends
layout snapshots to the shell. The shell draws the rows defined by the shared
keyboard model. Each contact belongs to the seat until release or cancellation.
A latched or held modifier becomes part of the next complete key stroke on
a dedicated Smithay source. The keyboard works with remote input disabled.

The compositor connects a private input-method-v2 client over a socket pair.
Only that connection can bind the manager. The keyboard sends printable text
as commits to the active text-input-v3 editor. Shortcuts, navigation and
function keys remain key events. Smithay checks the input method serial before
forwarding an edit batch and sends the editor its own commit count. Leaving a
field invalidates unfinished edits.

For ordinary text and alphabetic fields, the keyboard can use a fresh
surrounding-text update to delete one grapheme. It retains only a byte count,
consumes it once and falls back to a Backspace key event for selections,
missing context and private or unclassified fields. Hidden text, sensitive
data, passwords and PINs cannot opt into context use. The keyboard does not
predict, learn or log typed text.

The [headless tests](E2E_TESTING.md) include a text-input-v3 client and check
focus, simultaneous fingers, cancellation and Unicode delivery. For physical
acceptance, also exercise combined hardware and touch input, output changes,
locking mid-press, and hardware feedback under the
[native harness](NATIVE_TESTING.md).
