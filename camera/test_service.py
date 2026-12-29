"""Exercise capture ownership without a physical camera or Vulkan device."""

import unittest
from unittest.mock import Mock, patch

from service import Service


class Lifecycle(unittest.TestCase):
    def setUp(self):
        self.source = Mock()
        self.source.camera_open.return_value = 0
        self.source.camera_submit.return_value = 0
        self.effects = Mock()
        self.service = Service(self.source, "fixture", self.effects)
        self.service.change({"mode": "green"})

    @patch("service.capture")
    @patch("service.cv.VideoCapture")
    def test_only_a_live_consumer_owns_capture(self, video, capture):
        video.waitAny.return_value = True, [0]
        first, second = Mock(), Mock()
        capture.side_effect = [first, second]
        first.retrieve.return_value = True, Mock()
        second.retrieve.return_value = True, Mock()
        self.source.camera_demand.side_effect = [0, 1, 1, 2, 0]
        self.service.tick()
        capture.assert_not_called()
        self.service.tick()
        self.service.change({"mode": "blur"})
        self.service.tick()
        first.release.assert_not_called()
        self.assertEqual(self.effects.apply.call_args.args[1], "blur")
        self.service.tick()
        first.release.assert_called_once()
        self.assertEqual(self.source.camera_submit.call_args.args[0], 2)
        self.service.tick()
        second.release.assert_called_once()
        self.assertEqual(self.effects.reset.call_count, 2)
        self.service.change({"mode": "off"})
        self.source.camera_close.assert_called_once()
        self.service.tick()
        self.assertEqual(capture.call_count, 2)

    def test_invalid_background_does_not_corrupt_live_selection(self):
        with self.assertRaises(ValueError):
            self.service.change({"mode": "image", "path": "relative.png"})
        self.assertEqual(self.service.mode, "green")
        self.source.camera_open.assert_called_once()

    def test_pipewire_failure_releases_camera_and_allows_republish(self):
        camera = Mock()
        self.service.camera = camera
        self.source.camera_demand.return_value = -1
        self.service.tick()
        camera.release.assert_called_once()
        self.source.camera_close.assert_called_once()
        self.assertEqual(self.service.mode, "off")
        self.service.change({"mode": "original"})
        self.assertEqual(self.source.camera_open.call_count, 2)


if __name__ == "__main__":
    unittest.main()
