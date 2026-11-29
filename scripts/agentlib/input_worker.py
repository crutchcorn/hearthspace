"""CLI boundary for the owned native session's temporary input devices."""

import argparse
import json
import subprocess
from pathlib import Path

from .control import ControlError
from .touchpad import worker


def worker_main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    for kind in ("touchpad", "touchscreen", "mouse"):
        group.add_argument(f"--{kind}", type=Path)
    args = parser.parse_args(argv)
    try:
        kind = next(
            kind for kind in ("touchpad", "touchscreen", "mouse") if getattr(args, kind)
        )
        session = getattr(args, kind).resolve()
        worker(session, kind)
        return 0
    except (
        ControlError,
        OSError,
        ValueError,
        KeyError,
        subprocess.SubprocessError,
    ) as error:
        print(json.dumps({"ok": False, "error": str(error)}), flush=True)
        return 1
