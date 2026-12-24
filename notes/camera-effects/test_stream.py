"""Fixture-free tests for I420 framing, compositing and recurrent state."""

import unittest
from io import BytesIO

import cv2 as cv
import numpy as np
from rvm_stream import stream


class Mask:
    def reset(self):
        self.frames = 0

    def __call__(self, frame):
        self.frames += 1
        return np.full((4, 4), self.frames - 1, np.float32)


class StreamTests(unittest.TestCase):
    def setUp(self):
        self.model = Mask()
        self.frame = np.full((18, 32, 3), (20, 50, 200), np.uint8)
        self.data = cv.cvtColor(self.frame, cv.COLOR_BGR2YUV_I420).tobytes()

    def test_restart_and_frame_order(self):
        for _ in range(2):
            output = BytesIO()
            stream(BytesIO(self.data * 2), output, self.model, 18, "green")
            frames = np.frombuffer(output.getvalue(), np.uint8).reshape(2, 27, 32)
            for frame, color in zip(frames, [(0, 255, 0), (20, 50, 200)], strict=True):
                actual = cv.cvtColor(frame, cv.COLOR_YUV2BGR_I420)
                np.testing.assert_allclose(actual, np.full_like(actual, color), atol=2)
            self.assertEqual(self.model.frames, 0)

    def test_truncation_drops_only_incomplete_frame_and_resets(self):
        output = BytesIO()
        with self.assertRaisesRegex(ValueError, "Truncated"):
            stream(BytesIO(self.data + b"x"), output, self.model, 18, "green")
        self.assertEqual(len(output.getvalue()), len(self.data))
        self.assertEqual(self.model.frames, 0)


if __name__ == "__main__":
    unittest.main()
