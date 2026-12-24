# On-screen keyboard

Stages 1 and 2 are covered by the [on-screen keyboard guide](../docs/ON_SCREEN_KEYBOARD.md).
Physical touch, output changes and hardware feedback still need acceptance.
Stages 3–6 remain proposals.

## Stage 2.5 — Dedicated keyboard application and engine

Implemented in `hearthspace-keyboard` and `hearthspace-keyboard-engine`.
The [keyboard guide](../docs/ON_SCREEN_KEYBOARD.md#implementation-and-checks)
covers the process boundary, private input connection, and recovery checks.
Use the engine for Stage 3 so prediction stays independent of Wayland and Xilem.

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
