"""Checks for the native keyboard acceptance driver without taking a seat."""

import sys
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from agentlib.control import ControlError
from agentlib.keyboard_smoke import scaled_output, tap, targets


class KeyboardSmokeTests(unittest.TestCase):
    @patch("agentlib.keyboard_smoke.read_line")
    def test_scale_requires_isolation_and_a_confirmed_change(self, request):
        smoke = Mock()
        output = {"name": "panel", "width": 1920, "height": 1200}
        with self.assertRaisesRegex(ControlError, "isolated"):
            scaled_output(smoke, {}, output, 1.5)
        request.assert_not_called()
        manifest = {"isolated_profile": True, "settings_socket": "private"}
        request.return_value = "err invalid display layout"
        with self.assertRaisesRegex(ControlError, "invalid display layout"):
            scaled_output(smoke, manifest, output, 1.5)
        smoke.until.assert_not_called()
        request.return_value = "ok test false"
        smoke.control.status.return_value = {"outputs": [{**output, "scale": 1.5}]}
        smoke.until.side_effect = lambda _, condition: condition()
        self.assertEqual(scaled_output(smoke, manifest, output, 1.5)["scale"], 1.5)

    def test_logical_output_origin_moves_all_targets(self):
        for width, height in [(1024, 720), (1280, 800), (2560, 1600)]:
            output = {
                "logical_width": width,
                "logical_height": height,
                "logical_x": 0,
                "logical_y": 0,
            }
            points = targets(output)
            shifted = targets(dict(output, logical_x=-width, logical_y=60))
            for key, (x, y) in points.items():
                self.assertEqual(shifted[key], (x - width, y + 60))
                self.assertTrue(0 < x < width and height * 0.55 < y < height)
            self.assertLess(points["é"][1], points["e"][1])
            self.assertLess(points["c"][0], points["v"][0])

    def test_input_failure_releases_the_touch_and_flushes_it(self):
        control = Mock()
        control.request.side_effect = [None, ControlError("frame failed"), None, None]
        with self.assertRaisesRegex(ControlError, "frame failed"):
            tap(control, 100, 200)
        self.assertEqual(
            [call.args[0] for call in control.request.call_args_list],
            [
                "touch-down keyboard-smoke 1 100 200",
                "touch-frame keyboard-smoke",
                "touch-up keyboard-smoke 1",
                "touch-frame keyboard-smoke",
            ],
        )
