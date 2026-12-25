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
your layout, preferred hand, split gap and floating bounds until it exits.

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

Tap **History** beside **Paste** or press **Super+C** for
[clipboard history](CLIPBOARD.md#clipboard-history). Tap a previous copy
to paste it. Choose **Done** to return without pasting.

The first layout targets English with a US keymap. Tap **123** for numbers,
**#+=** for more symbols and **ABC** to return to letters. You can also hold
a top-row letter and slide to a digit.

Swipe the toolbar left for Media or right for function keys. Tap the dots to
cycle pages. The letter keys stay in place. Choose **Edit** for clipboard
commands and navigation, then **Done** to return. On narrow layouts swipe
through the commands, or use the dots to skip directly to the next page.
Tap **Alt** before **Copy** or **Paste** to [remove rich formatting and
known URL tracking parameters](CLIPBOARD.md#clean-copy-and-paste).
The same shortcuts work with **Ctrl+Alt+C** and **Ctrl+Alt+V**.

Hold a modifier and tap another key, or tap modifiers in sequence. For
example, tap Ctrl, then C. Tap a pending modifier again to clear it.

Hold a vowel for accents, slide to a choice in the second row and release.
Lift away from the choices to cancel. Drag horizontally on Space to move
the caret. Hold Back to repeat deletion. Wayland editors with active
text-input-v3 receive a temporary preview as you slide, followed by the chosen
text on release. Other apps receive only the final character.

### Emoji

With an editor focused, press **Super+.** (Super and the period key).
Type a name such as `rocket` to filter the grid. Use Backspace to edit the
search, arrow keys to move the highlight and Page Up or Page Down to browse.
Press **Enter** or tap a result to insert it. **Escape**, **Done** or the
same shortcut dismisses the picker. The editor keeps focus. If the keyboard
was already visible, it returns to its previous view.

On the touch keyboard, the smile opens the emoji toolbar. Type a name to
filter results, tap the category to change it and use the arrows to page. Tap the search text
to clear it. Select a result to insert the whole sequence. Tap the smile
again to return to typing. Clients supporting
text-input-v3 receive a single text commit. Other clients receive key events.
Under XWayland, tap an emoji or choose a long-press accent normally.
Support for Unicode key events and glyph coverage varies across applications
and fonts.

If an emoji disappears in a GTK editor under XWayland, open the touch
keyboard’s emoji toolbar, tap **Ctrl** and **Shift** on the keyboard, then tap the emoji.
**U+** appears while the shortcut is armed. This sends GTK's Ctrl+Shift+U
entry sequence for each Unicode code point and leaves the clipboard alone.
The next unmodified selection uses normal emoji insertion again. Use this
only in editors that support GTK Unicode entry. Other apps may interpret
the sequence as commands or literal digits.

### Media controls

**Media** provides [volume and brightness](AUDIO_AND_BRIGHTNESS.md) with the
usual on-screen feedback. Playback uses an MPRIS player on the session bus.
Unavailable transport buttons are dimmed. When several
players are open the first discovered player supplies the controls.

## Suggestions and corrections

In a compatible Wayland editor, tap a word between **Edit** and **Paste** to
complete the current word. Space starts a new word and shows likely next words.
Up to three choices fit, depending on the layout. The offline dictionary
covers common English words using unaccented letters.

When an editor requests spellchecking, the keyboard offers spelling alternatives.
A short list of common lowercase mistakes such as `teh` changes automatically
on Space or punctuation. Press Back immediately to restore the original text,
including after a manual choice. Pressing Space again keeps the rejected spelling.
Undo requires an editor that confirms the exact replacement and caret position.

To personalize completions, turn on **Learn words** in **Settings → Keyboard**.
This remembers up to 512 lowercase words typed entirely on this keyboard
in fields requesting completion. **Forget learned words** clears them
while keeping learning enabled. Switching learning off or restarting the keyboard
also clears them. The keyboard starts with learning off.

## Predictive touch targets

**Smart taps** is on by default. Turn it off in **Settings → Keyboard**
to use fixed targets. The choice lasts until the keyboard exits. This
setting leaves word suggestions, correction and learning unchanged.

After two or more lowercase letters in a field requesting completion, a tap
near a letter's edge can enter the more likely neighboring letter. For example,
after `th`, a touch just inside the left edge of R can produce E. To enter R
deliberately, tap its center. The keys stay still.

The central 70% of each letter's width and height stays fixed. Gaps remain
inert. Mouse clicks, modifiers, shortcuts, long presses, capitalized prefixes
and private fields keep their usual targets. Fixed taps can help with unusual
names and code in editors that request word completions. See the
[paired tap replay](../crates/hearthspace-keyboard-engine/data/README.md#touch-target-replay)
for the scoring rules and measured tradeoffs.

## Swipe typing

On the letter page, touch the first letter, slide through the word and lift
on its last letter. A colored trail follows your finger. Cross a double
letter once, as in H → E → L → O for “hello”. To cancel, move outside the
keyboard or lift over a control. Start moving before the long-press menu
opens. Mouse input, modifier chords and Space drags keep their usual behavior.

The keyboard inserts its first choice and adds a leading space when needed.
After the editor confirms the insertion, tap an alternative in the toolbar to
replace just that word. Press Back immediately to remove the swipe and any
space it added. After picking an alternative, Back restores the first choice.
Moving the caret or changing fields ends the replacement opportunity.

Swipe typing requires a public text or alphabetic field with a fresh
text-input-v3 surrounding-text update, the completion hint and no selection.
It works at the end of text or before a word boundary. It currently targets
lowercase English. Use individual taps for names and words outside the
dictionary. Turning off **Smart taps** leaves swipe typing enabled.

The built-in decoder works offline. For better recognition and a larger
vocabulary, install the [optional FUTO Swipe encoder](DEPENDENCIES.md#optional-swipe-encoder).
**Settings → Keyboard** shows **Powered by FUTO Swipe** after the first
model-assisted swipe. The keyboard uses the built-in decoder while the model starts
or if it fails. The local model process receives only normalized coordinates
and key centers. Text context stays in the Rust engine.

The keyboard starts the optional worker in the background on first show.
The native worker loads an ExecuTorch program and uses one XNNPACK thread.
It accepts 64 touch points and 26 key centers over a private socket and
returns 32 frames of letter and blank scores. Older Python installations
use the same protocol. The Rust decoder handles word ranking in both cases.

[Window grouping](WINDOW_GROUPS.md#optional-local-model) sends titles to a
D1 GGUF model through Ollama. Its decision API does not expose the tensor
inputs and outputs that the swipe model needs. The two features share
streaming SHA-256 hashing in `hearthspace-common` and load independently.
Swipe typing never starts Ollama or sends it a gesture.

See the [recorded gesture replay](../crates/hearthspace-keyboard-engine/data/README.md#swipe-replay)
for accuracy, latency and limitations.

## Application compatibility

The native checks use the docked keyboard and injected touch contacts.
For text editors the test types a letter, selects an accent or emoji,
then selects all, copies, deletes and pastes. It checks the actual text
and focus after paste. Each automatic keyboard must dismiss on client exit.

| Client | Keyboard opening and input | Observed result |
| --- | --- | --- |
| GTK 4 TextView on Wayland | Automatic, text-input-v3 | Long-press E for é, emoji and Ctrl+A/C/V restored `qé😀a`. |
| GTK 4 TextView on XWayland | Manual, key events and optional GTK Unicode entry | Long-press E and a normal emoji tap produced `qé😀a`. The optional GTK shortcut and another A extended it to `qé😀a😀a`. Copy and paste restored the full string. |
| Qt 6 QPlainTextEdit | Automatic, Qt Wayland | The editor restored `qé😀a`. |
| Firefox textarea | Automatic, native Wayland | The page reported `qé😀a` after paste. |
| Electron textarea | Automatic, Wayland with IME and text-input-v3 enabled | The renderer reported `qé😀a` after paste. |
| foot | Manual, terminal keyboard input | Ctrl+C delivered SIGINT to the foreground process. |
| Fullscreen SDL game | Manual, Wayland with text input disabled | A moved the player 40 pixels and Ctrl+C changed its color. The game retained focus. |

The game fixture uses SDL's direct Wayland path. With libdecor enabled,
the fixture stalled before presenting its first game frame. The test
requests fullscreen through Hearthspace if the initial window is floating.
Results apply to the tested widgets and configurations. See the
[native environment and limits](TESTED_ENVIRONMENTS.md#on-screen-keyboard-compatibility).

### Repeating the checks

Follow the [clipboard build instructions](CLIPBOARD.md#regression-workflow),
[native prerequisites](NATIVE_TESTING.md) and
[optional client setup](DEPENDENCIES.md#keyboard-compatibility-clients).
Use one output with at least 1024×720 logical pixels at the selected scale.
Choose a fresh evidence directory for each run.

```sh
scripts/clipboard-smoke --keyboard --session "$PWD/artifacts/keyboard-basic"
scripts/clipboard-smoke --keyboard-apps gtk foot qt firefox electron game \
  --keyboard-scale 1.5 --session "$PWD/artifacts/keyboard-scaled"
```

The first command runs GTK on both backends and foot. The second runs
all fixtures. Pass a subset of the names for individual checks. Scaling
applies only to the isolated test profile. The launcher records PNGs,
capture metadata and `artifacts/results.json` in the session directory.
Both GTK backends must insert 🚀 from a physical keyboard search without
changing the clipboard. They must also accept a long-press accent and an
ordinary emoji tap. Both must paste an older copy after the current clipboard
is replaced. Wayland checks the history shortcut and XWayland checks the
toolbar button.
XWayland also exercises the optional GTK shortcut. The unlocked
control status reports `soft_keyboard` geometry, output and activation mode only when mapped.
It contains no typed text.

The compositor tests use simulated outputs to exercise negative origins,
mixed density, caret movement, connector replacement and removal. Only the
target output reserves space. A held contact cannot activate a new target
after a display change, even if its logical bounds match the old display.

## Implementation and checks

The session runs `hearthspace-keyboard` as a separate Wayland application.
It owns the Xilem windows, local emoji search, media controls and the
input-method-v2 client. The shell provides the toggle and hardware feedback.
The session can restart the keyboard independently up to three times. After
a restart, tap the editor or use Super+F8 to reopen it. Layout preferences
last for the lifetime of the keyboard process.

The compositor places the surface without giving it keyboard focus. It owns
each contact through release or cancellation and sends local coordinates to
the keyboard. The renderer-independent `hearthspace-keyboard-engine` crate
interprets gestures, modifiers, repeats and composition. The application
sends printable text to the active text-input-v3 editor. Shortcuts, navigation
and function keys go back to the compositor for delivery on a dedicated
Smithay source. The keyboard works with remote input disabled.

The session passes a private socket to the compositor and keyboard at startup.
Each launch supplies a fresh control socket and a private Wayland connection.
Only that connection can bind the input method. Smithay validates the serial
before forwarding an edit batch. The compositor rejects delayed key requests
after focus changes, dismissal and lock. An ordinary Wayland client cannot
gain these privileges by copying the keyboard app ID.

The keyboard waits for the complete Wayland update before using context.
Only ordinary and alphabetic fields qualify. Hidden, sensitive, password,
PIN and unclassified fields are excluded. Backspace consumes a fresh grapheme
length once, falling back to a key event when unavailable. Prediction requires
the [text-input-v3](https://wayland.app/protocols/text-input-unstable-v3)
completion or spellcheck hint and a valid caret without a selection.
The engine keeps the current or expected surrounding text in memory for
ranking and undo. Focus changes discard that state. The keyboard neither
logs text nor sends it to an online service. See the [dictionary sources
and benchmarks](../crates/hearthspace-keyboard-engine/data/README.md).

The [headless tests](E2E_TESTING.md) include a text-input-v3 client and check
focus, simultaneous fingers, cancellation and Unicode delivery. With the
headless test shell disabled, the test adapter runs the same engine and
input-method client inline and reports snapshots to the fixture. Exercise
the separate processes in a managed session too. Check that restarting the
keyboard during a press drops the release, removes the inset and leaves the
shell, compositor and editor running. For physical
acceptance, also exercise combined hardware and touch input, output changes,
locking mid-press, and hardware feedback under the
[native harness](NATIVE_TESTING.md).

### XWayland keysym delivery

X11 applications can look up a keycode after the compositor has sent its
release. Restoring the keymap immediately can change what they read.
The small Smithay injection map also loses its compatibility section when
compiled by `xkbcomp`. XWayland requires that section and can fall back to
the default map, where code 9 means Escape.

For the focused Satellite connection, Hearthspace extends the seat map with
temporary bindings on unbound, unheld X11 keycodes. It keeps recent bindings
stable across taps while space permits. The bindings are visible to other
clients sharing that X server. The compositor restores the seat map after
500 ms without another text injection, when focus leaves the target,
on lock or when a real event needs a borrowed code. Closing a temporary
picker leaves this brief window open for the final key event.

The timeout bounds how long idle bindings remain visible. A stalled client
can miss that window. A sequence requiring more distinct symbols than there
are spare codes is skipped as a whole. The headless GTK regression checks
rapid taps, the next letter and restoration of the X11 mapping.
