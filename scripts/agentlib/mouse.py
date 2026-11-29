"""Temporary uinput wheel mouse for an explicitly owned native acceptance VT."""

import json
import subprocess
import sys
import time

from .control import ControlError
from .touchpad import require_owned_vt


def worker(session):
    from evdev import UInput
    from evdev import ecodes as e

    capabilities = {
        e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT],
        e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL, e.REL_WHEEL_HI_RES],
    }
    with UInput(
        capabilities,
        name="Hearthspace input acceptance mouse",
        phys="hearthspace/input/mouse",
    ) as device:
        subprocess.run(["udevadm", "settle", "--timeout=5"], timeout=6, check=True)
        properties = subprocess.check_output(
            ["udevadm", "info", "--query=property", f"--name={device.device.path}"],
            text=True,
            timeout=5,
        )
        if "ID_INPUT_MOUSE=1" not in properties.splitlines():
            raise ControlError("udev did not classify the virtual mouse")
        time.sleep(0.5)  # Match the touch fixture's libinput discovery interval.
        print(
            json.dumps({"ok": True, "device": device.device.path, "udev": properties}),
            flush=True,
        )
        for line in sys.stdin:
            require_owned_vt(session)
            request = json.loads(line)
            if request.get("operation") != "scroll":
                raise ControlError("virtual mouse supports only scroll")
            clicks = request.get("clicks")
            if type(clicks) is not int or not 1 <= abs(clicks) <= 10:
                raise ControlError("mouse scroll needs 1–10 wheel clicks")
            device.write(e.EV_REL, e.REL_WHEEL, clicks)
            device.write(e.EV_REL, e.REL_WHEEL_HI_RES, clicks * 120)
            device.syn()
            print(json.dumps({"ok": True, "operation": "scroll"}), flush=True)
