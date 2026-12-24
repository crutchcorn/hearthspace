# On-screen keyboard

## Stage 1 — Desktop and touch keyboard (Easy and Moderate)

Stage 1 has a [first implementation](../docs/ON_SCREEN_KEYBOARD.md).
Dock and Split reserve space at the bottom of the display. Float can move
and resize over the desktop.

Physical touch, output changes and hardware feedback still need native
acceptance. Stages 2–6 remain proposals.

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
