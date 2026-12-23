# On-screen keyboard

Proposed 2026-12-23. All six stages are pending. Start with an English
touchscreen keyboard for Hearthspace. The first milestone should let someone
write a message, insert an emoji, copy text and adjust playback without a
physical keyboard. The later stages each address one harder problem.

## Stage 1 — Desktop and touch keyboard (Easy and Moderate)

Build the keyboard as a shell client using the [existing UI stack](../docs/UI.md).
Keep placement, focus and input authorization in the compositor. A tap on
the keyboard must leave the destination app focused. Give the keyboard its
own authorized input source and keep [remote input](../docs/REMOTE_DESKTOP.md)
disabled unless separately requested.

| Difficulty | Work | Observable result |
| --- | --- | --- |
| Easy | Basic touchscreen keyboard | Type letters, punctuation and spaces, switch case, press Enter and hold Backspace to repeat. |
| Easy | Responsive layouts and resizing | Resize or rotate the display without clipping keys or moving the active touch to another key. |
| Moderate | Resizable floating keyboard | Drag a handle to move the keyboard and resize it from the edges. Keep the handle and keys reachable after rotation or output removal. |
| Moderate | Split keyboard | Separate the keys into left and right groups for thumb typing. Adjust the gap and hold a modifier on one half while typing on the other. |
| Moderate | Full-screen keyboard | Fill the chosen display with the keyboard while the app retains keyboard focus. Provide a visible control to restore the previous layout. |
| Easy | Long-press symbols and accents | Hold a key, slide to an alternate and release to insert it once. Sliding away cancels. |
| Moderate | Multitouch and held modifiers | Hold Ctrl with one finger and tap C with another. Releasing either finger first leaves no stuck keys. |
| Easy | Sticky Ctrl, Alt, Super and Shift | Tap modifiers in sequence for one-handed shortcuts. Show pending modifiers and allow cancellation. |
| Easy | Function and navigation keys | Reach F1–F12, Escape, Tab, arrows, Home, End, Page Up, Page Down and Delete. |
| Easy | Volume, mute, brightness and OSD | Reuse [hardware-key actions and feedback](../docs/AUDIO_AND_BRIGHTNESS.md). Repeat level changes, toggle mute once and keep the OSD visible above the keyboard. |
| Moderate | Media playback | Use [MPRIS](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) for play/pause and previous/next. Disable unavailable actions and handle players exiting. |
| Moderate | Searchable emoji picker | Search by name, browse categories and insert a complete sequence, including joined emoji and skin tones. |
| Easy | Spacebar cursor gestures | Tap for a space or drag horizontally to move the caret without inserting a space. |
| Moderate | Automatic visibility | Open on touch focus in known editable fields, dismiss when editing ends and respect manual dismissal. Keep a manual toggle for apps without field hints. |

Stage 1 needs a way to commit Unicode and detect editable focus. Prove both
early with Hearthspace fields and a representative external app. Use existing
field signals where available and bring forward the minimum protocol support
needed for those cases. A physical key event alone cannot express every emoji.
Document which apps still require the manual toggle or lack text insertion.

Offer a mode switch on the keyboard itself. Start docked and remember the
floating position and size separately from the split gap. Switch modes while
editing and confirm text still reaches the same field. Cancel active touches
before moving the keys so lifting a finger cannot activate a newly placed key.
Keep the exit control and OSD visible in full-screen mode.

Test simultaneous physical and touch input. Switch apps, close the target,
hide the keyboard and lock the session mid-press. Cancel repeats and modifiers
without passing a release to the next target. Verify touch behavior and
device feedback on a native session before claiming hardware support.

## Stage 2 — Wayland text input integration (Hard)

Complete the application-facing [text-input-v3](https://wayland.app/protocols/text-input-unstable-v3)
and keyboard-facing [input-method-v2](https://wayland.app/protocols/input-method-unstable-v2)
integration using the pinned Smithay adapters. Route shortcuts as key events
and composed text as commits. Use cursor bounds to keep the field visible.

Verify preedit, commit, replacement and cancellation across focus changes.
Discard stale updates. Suppress prediction and learning for sensitive fields
and when field privacy is unknown. Keep typed content out of logs.

## Stage 3 — Word prediction and autocorrection (Hard)

Keep the Rust typing engine independent of rendering. Evaluate offline
dictionaries and their redistribution terms. Rank completions and next words,
offer alternatives and let Backspace undo a correction. Make personal learning
optional and erasable. Test names, punctuation, manual corrections and private
fields with synthetic text.

## Stage 4 — Predictive touch targets (Hard)

Keep visible keys fixed. Combine distance from neighboring key centers with
the likelihood of each next letter. Preserve deliberate center taps, bound
the influence of predictions and allow disabling the feature. Replay the same
taps with and without prediction, comparing errors on prose, names and code.
Check that shortcuts and password entry retain fixed targets.

## Stage 5 — Swipe typing (Very hard)

Distinguish a word gesture from a tap, long press or spacebar drag. Resample
the path, shortlist words by endpoints and rank them by shape, location and
language context. Show a trail and alternatives. Verify cancellation, repeated
letters and replacement of the last swipe. Measure first-choice accuracy,
top-three accuracy and release-to-result latency on held-out gestures.

## Stage 6 — Cross-application compatibility and polish (Very hard)

Record the app, toolkit, input path and observed results for GTK, Qt,
browsers, Electron, terminals, games and XWayland. Exercise automatic opening,
emoji, composition, shortcuts, fullscreen, scaling, multiple displays and
keyboard recovery after a client exits. Check that Ctrl+C copies in an editor
and interrupts in a terminal. Track unsupported cases and fallback behavior.

Run deterministic regressions throughout development. Use the
[E2E guide](../docs/E2E_TESTING.md) for integration coverage and retain native
acceptance evidence for physical input and display behavior. Move verified
usage into maintained guides as stages ship and retire completed notes.
