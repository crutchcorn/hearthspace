# Camera effects

After [preparing the worker](DEPENDENCIES.md#optional-camera-effects),
start a new Hearthspace session and open **Settings → System → Camera effects**.
Choose a mode, then select **Hearthspace Camera** in your application's
camera menu. If the menu was open before you chose a mode, reopen it.

| Control | What the app receives |
| --- | --- |
| Original | The color camera through the virtual source |
| Blur | A sharp foreground over a softened background |
| Green screen | A solid green background for chroma keying |
| Choose image… | A local photo stretched to fill the background |
| Off | The virtual source disappears and capture stops |

Switch modes during a call. Every client of this source sees the same
effect. Closing Settings leaves the selection active until you turn it
off or end the session. Each session starts with the source off.

**Waiting for an app** means the source is available. **Streaming** means
the worker is processing frames. A camera preview can keep the camera
active. Close all consumers to release it. If another program holds the
physical webcam exclusively, close that program's capture or switch it
to Hearthspace Camera. The worker retries while a viewer remains connected.

## Compatibility

The source publishes I420 video at 1280×720 and 30 fps over PipeWire.
Applications using only direct V4L2 device files will not see it. Camera
portals and sandbox policies can also affect discovery. Physical cameras
remain selectable and the worker does not change the default camera.
An app may remember its previous input or switch inputs when a camera
disappears. Check the preview before joining a call.

Segmentation runs locally. The session supervisor owns the optional worker,
and Settings sends changes over a session-local Unix socket. The worker
opens the chosen V4L2 device on demand. It uses one recurrent model per
streaming interval and discards its history when capture ends. A new
consumer after an idle interval gets a fresh capture. Segmentation can
miss hair, hats or moving objects. It is a visual effect and cannot
guarantee that the room will stay hidden.

## Verification

Run from the checkout after preparation. The first command uses fake
devices. The second opens the **real webcam** twice on a private PipeWire
graph, switches effects, checks that the device is released after each
reader exits and discards all video. Close other camera users first.

```sh
"${XDG_DATA_HOME:-$HOME/.local/share}/hearthspace/camera/env/bin/python" -m unittest discover -s camera
python3 camera/live_smoke.py --use-webcam
```

For a desktop check, choose Green screen in Settings, look for Hearthspace
Camera in `wpctl status` and open the following viewer. Switch to Blur,
close the viewer and check that Settings returns to Waiting for an app.

```sh
gst-launch-1.0 pipewiresrc target-object=hearthspace.camera ! videoconvert ! autovideosink
```

For repeated Off and on tests, run `python3 camera/preview.py` from a terminal
in the session. This optional viewer needs PyGObject, GTK 4 and GStreamer
with the PipeWire plugin. Off clears the picture and keeps the viewer open.
Choosing a new mode reconnects to the new source. Closing the preview releases
its stream and leaves any other consumers connected.

To try the same controls on another Wayland desktop with systemd, build
Settings with `cargo build --locked -p hearthspace-settings`, prepare the
worker and run `scripts/try-camera`. It opens Settings and the preview in
a temporary user service with the camera off. Closing Settings ends this
demo and stops its worker. You can also stop it with
`systemctl --user stop hearthspace-camera-try`.
