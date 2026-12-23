# Camera effects investigation

The goal is to select **Hearthspace Camera** once in a call and switch between
the original feed, solid green, an image and blur while the call continues.
Keep physical cameras selectable. Apps that remember a physical device can
bypass effects. No privacy mode or device restrictions are planned.

## First experiment

Compare a pass-through baseline with both MediaPipe selfie segmenters on the
same recorded frames at 720p and 1080p. Measure warm median and p95 processing
time, process CPU time and frames over the 33.3 ms budget at 30 fps.
Include color conversion, mask scaling and composition. Compare full-size
blur against downsampling first. Check for degenerate masks and compare
moving edges before committing to a model. Keep capture and delivery separate
so the experiment can run without opening a camera.

## Integration sequence

1. Prototype a per-user worker outside the compositor. Publish a stable
   PipeWire video source and explicitly bind capture to a physical camera.
   Exclude our own outputs and distinguish color from IR. Keep a single
   latest frame, share processing across consumers and release capture after
   the last consumer or preview disconnects.
2. Verify discovery through the camera portal and native PipeWire clients.
   Offer default selection through WirePlumber. Test an optional V4L2
   loopback bridge for direct-device clients, including how to detect demand
   without holding capture open. Avoid duplicate entries in PipeWire.
3. Add settings for input, preview, effect and background image. Put live
   controls and a camera activity indicator in the shell. Send preferences
   and status over existing settings and IPC boundaries. Keep frames off
   control IPC. Apply changes between frames without changing stream format.
4. Test two simultaneous consumers, switching effects mid-call, device
   removal, suspend, worker failure and logout. Verify idle camera release,
   bounded latency, A/V sync, CPU and battery cost in a sustained call.
   Check browser, sandboxed and direct V4L2 clients individually. Record
   which require manual selection. Review model licensing before distribution.

See [architecture](../../docs/ARCHITECTURE.md) for ownership and
[screen sharing](../../docs/SCREEN_SHARING.md) for the separate screencast path.
