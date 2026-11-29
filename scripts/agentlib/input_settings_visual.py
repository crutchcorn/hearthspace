"""Retain native input-page themes, narrow layout, and keyboard focus for review."""

from .control import ControlError
from .daily_checks import a11y
from .favorite_ui import SETTINGS
from .input import Input


def action(smoke, name):
    target = f"{SETTINGS}//*[@name='{name}' and @focusable='true' and @showing='true']"
    smoke.until(name, lambda: a11y(smoke, "find", target)["elements"])
    a11y(smoke, "activate", target, capture=False)


def resize(smoke, width, height):
    smoke.control.request(f"resize-window {smoke.settings_id} {width} {height}")

    def ready():
        window = smoke.window(smoke.settings_id)
        return (
            window
            if window and window["width"] == width and window["height"] >= height
            else None
        )

    smoke.until("Settings resize", ready)


def inspect(smoke):
    # Import only after the smoke module has initialized its shared helpers.
    from .input_settings_smoke import focus_toggle, selector

    for mode in ("Light", "Dark"):
        resize(smoke, 680, 600)
        action(smoke, "Appearance")
        action(smoke, mode)
        selected = f"{SETTINGS}//*[@name='{mode}' and @pressed='true']"
        smoke.until(
            f"saved {mode} mode",
            lambda selected=selected: a11y(smoke, "find", selected)["elements"],
        )
        action(smoke, "Mouse & Touchpad")
        smoke.until(
            "input page after theme change",
            lambda: a11y(smoke, "find", selector("Two-finger right-click"))["elements"],
        )
        focus_toggle(smoke, "Two-finger right-click")
        smoke.capture(f"input-{mode.lower()}-wide-focus")
        resize(smoke, 400, 600)
        focus_toggle(smoke, "Mouse natural scrolling")
        smoke.capture(f"input-{mode.lower()}-narrow-focus")
        resize(smoke, 680, 600)
    resize(smoke, 400, 420)
    # Move focus after resizing so the scroll container reveals the whole row.
    with Input(smoke.control) as inputs:
        inputs.chord("shift+tab")
        inputs.chord("tab")
    focus_toggle(smoke, "Mouse natural scrolling")
    smoke.capture("input-minimum-scrolled-focus")
    with Input(smoke.control) as inputs:
        inputs.chord("shift+tab")
    if not a11y(
        smoke, "find", selector("Touchpad natural scrolling", " and @focused='true'")
    )["elements"]:
        raise ControlError("minimum-size input page lost reverse keyboard navigation")
    smoke.record(
        "input-visual-states",
        modes=["light", "dark"],
        widths=[680, 400],
        minimum=[400, 420],
    )
