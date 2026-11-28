"""Real keyboard clipboard editing in the native canvas-search field."""

import time

from .control import ControlError, Deadline
from .daily_checks import a11y
from .input import Input
from .shell_checks import button_selector


def query_is(smoke, expected):
    deadline = Deadline(min(20, smoke.control.deadline.remaining()))
    while True:
        status = smoke.control.query("canvas-search-status")
        if status["active"] and status["query"] == expected:
            return status
        try:
            time.sleep(min(0.05, deadline.remaining()))
        except ControlError as error:
            raise ControlError(
                f"search clipboard query: expected {expected!r}, got {status['query']!r}"
            ) from error


def open_field(smoke):
    with Input(smoke.control) as inputs:
        inputs.chord("super+k")
    smoke.until(
        "visible native search editor",
        lambda: (
            "Search apps, windows, files, folders, widgets, controls, and tools"
            in a11y(smoke, "snapshot")["snapshot"]
        ),
    )


def run(smoke):
    smoke.until(
        "responsive native shell",
        lambda: a11y(smoke, "find", button_selector("Apps List"))["elements"],
    )
    text = "5 ft to m"
    smoke.control.request(f"clipboard-set {text.encode().hex()}")
    open_field(smoke)
    with Input(smoke.control) as inputs:
        inputs.chord("ctrl+v")
    query_is(smoke, text)
    smoke.record("search-external-paste", query=text)

    with Input(smoke.control) as inputs:
        inputs.chord("ctrl+a")
        inputs.chord("ctrl+x")
    query_is(smoke, "")
    with Input(smoke.control) as inputs:
        inputs.chord("ctrl+v")
    query_is(smoke, text)
    smoke.record("search-cut-paste", query=text)

    previous = smoke.control.query("canvas-search-status")["session"]
    with Input(smoke.control) as inputs:
        inputs.chord("ctrl+a")
        inputs.chord("ctrl+c")
        inputs.chord("esc")
    smoke.until(
        "closed field before clipboard reuse",
        lambda: not smoke.control.query("canvas-search-status")["active"],
    )
    open_field(smoke)
    smoke.until(
        "fresh search field",
        lambda: (
            (status := smoke.control.query("canvas-search-status"))["active"]
            and status["session"] != previous
        ),
    )
    with Input(smoke.control) as inputs:
        inputs.chord("ctrl+v")
    query_is(smoke, text)
    smoke.record("search-copy-survives-field-close", query=text)

    # Replacing an existing selection must use the ordinary UTF-8 clipboard,
    # not the last locally cut text or an X11-only clipboard connection.
    text = "100°C to °F"
    smoke.control.request(f"clipboard-set {text.encode().hex()}")
    with Input(smoke.control) as inputs:
        inputs.chord("ctrl+a")
        inputs.chord("ctrl+v")
    status = query_is(smoke, text)
    smoke.until(
        "converted pasted query",
        lambda: any(
            result["kind"] == "calculation" and result["title"] == "212 °F"
            for result in smoke.control.query("canvas-search-status")["results"]
        ),
    )
    smoke.record("search-unicode-paste", query=text, session=status["session"])
    with Input(smoke.control) as inputs:
        inputs.chord("esc")
    smoke.until(
        "dismissed canvas search",
        lambda: not smoke.control.query("canvas-search-status")["active"],
    )
