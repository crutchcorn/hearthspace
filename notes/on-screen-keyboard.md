# On-screen keyboard

Stages 1 and 2 are covered by the [on-screen keyboard guide](../docs/ON_SCREEN_KEYBOARD.md).
Physical touch, output changes and hardware feedback still need acceptance.
Stage 6 is in progress.

## Stage 2.5 — Dedicated keyboard application and engine

Implemented in `hearthspace-keyboard` and `hearthspace-keyboard-engine`.
The [keyboard guide](../docs/ON_SCREEN_KEYBOARD.md#implementation-and-checks)
covers the process boundary, private input connection, and recovery checks.

## Stage 3 — Word prediction and autocorrection

Implemented in the renderer-independent engine and the keyboard input method.
See [suggestions and corrections](../docs/ON_SCREEN_KEYBOARD.md#suggestions-and-corrections)
for editor requirements, limitations, undo and optional session learning.

## Stage 4 — Predictive touch targets

Implemented in the keyboard engine. See [predictive touch targets](../docs/ON_SCREEN_KEYBOARD.md#predictive-touch-targets)
for the toggle, fixed regions and paired replay results.

## Stage 5 — Swipe typing

Implemented in the Rust engine with an optional local FUTO Swipe encoder.
See [swipe typing](../docs/ON_SCREEN_KEYBOARD.md#swipe-typing) for gestures,
editor support, setup and recorded test results.

## Stage 6 — Cross-application compatibility and polish (Very hard)

The [native compatibility matrix](../docs/ON_SCREEN_KEYBOARD.md#application-compatibility)
covers GTK 4 on Wayland and XWayland, editor exit, Ctrl+C copy and a foot
interrupt. Investigate the missing XWayland emoji without replacing the
user's clipboard. Extend coverage to Qt, browsers, Electron, games,
fullscreen windows, scaling and multiple displays. Record opening, emoji,
composition, shortcuts, client exit and fallback behavior for each path.

Run deterministic regressions throughout development. Use the
[E2E guide](../docs/E2E_TESTING.md) for integration coverage and retain native
acceptance evidence for physical input and display behavior. Move verified
usage into maintained guides as stages ship and retire completed notes.
