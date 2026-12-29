// PipeWire owns the graph thread. Only the caller touches the physical camera.
// One instance per worker process, with a generation per streaming interval.
#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <string.h>

enum { WIDTH = 1280, HEIGHT = 720, SIZE = WIDTH * HEIGHT * 3 / 2 };
static struct pw_thread_loop *loop;
static struct pw_stream *stream;
static int generation, demand;
static bool connected;

static void state_changed(void *data, enum pw_stream_state old,
                          enum pw_stream_state state, const char *error) {
  (void)data;
  (void)old;
  (void)error;
  if (state == PW_STREAM_STATE_PAUSED)
    connected = true;
  if (state == PW_STREAM_STATE_ERROR ||
      (connected && state == PW_STREAM_STATE_UNCONNECTED))
    demand = -1;
  else if (state == PW_STREAM_STATE_STREAMING)
    demand = ++generation;
  else
    demand = 0;
}

static void format_changed(void *data, uint32_t id,
                           const struct spa_pod *format) {
  (void)data;
  if (id != SPA_PARAM_Format || !format)
    return;
  uint8_t buf[512];
  struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buf, sizeof(buf));
  const struct spa_pod *params[] = {spa_pod_builder_add_object(
      &b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers,
      SPA_PARAM_BUFFERS_buffers, SPA_POD_CHOICE_RANGE_Int(4, 2, 16),
      SPA_PARAM_BUFFERS_blocks, SPA_POD_Int(1), SPA_PARAM_BUFFERS_size,
      SPA_POD_Int(SIZE), SPA_PARAM_BUFFERS_stride, SPA_POD_Int(WIDTH))};
  pw_stream_update_params(stream, params, 1);
}

static const struct pw_stream_events events = {
    .version = PW_VERSION_STREAM_EVENTS,
    .state_changed = state_changed,
    .param_changed = format_changed,
};

void camera_close(void) {
  if (!loop)
    return;
  pw_thread_loop_stop(loop);
  if (stream)
    pw_stream_destroy(stream);
  pw_thread_loop_destroy(loop);
  stream = NULL;
  loop = NULL;
  connected = false;
  demand = 0;
}

int camera_open(void) {
  pw_init(NULL, NULL);
  loop = pw_thread_loop_new("camera", NULL);
  if (!loop)
    return -1;
  struct pw_properties *props = pw_properties_new(
      PW_KEY_MEDIA_TYPE, "Video", PW_KEY_MEDIA_CATEGORY, "Capture",
      PW_KEY_MEDIA_ROLE, "Camera", PW_KEY_MEDIA_CLASS, "Video/Source",
      PW_KEY_NODE_NAME, "hearthspace.camera", PW_KEY_NODE_DESCRIPTION,
      "Hearthspace Camera", PW_KEY_NODE_VIRTUAL, "true",
      PW_KEY_NODE_PAUSE_ON_IDLE, "true", NULL);
  stream = pw_stream_new_simple(pw_thread_loop_get_loop(loop),
                                "Hearthspace Camera", props, &events, NULL);
  if (!stream)
    goto fail;
  uint8_t buf[512];
  struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buf, sizeof(buf));
  struct spa_video_info_raw video = {.format = SPA_VIDEO_FORMAT_I420,
                                     .size = SPA_RECTANGLE(WIDTH, HEIGHT),
                                     .framerate = SPA_FRACTION(30, 1)};
  const struct spa_pod *params[] = {
      spa_format_video_raw_build(&b, SPA_PARAM_EnumFormat, &video)};
  if (pw_stream_connect(stream, PW_DIRECTION_OUTPUT, PW_ID_ANY,
                        PW_STREAM_FLAG_DRIVER | PW_STREAM_FLAG_MAP_BUFFERS,
                        params, 1) < 0 ||
      pw_thread_loop_start(loop) < 0)
    goto fail;
  return 0;
fail:
  camera_close();
  return -1;
}

int camera_demand(void) {
  pw_thread_loop_lock(loop);
  int result = demand;
  pw_thread_loop_unlock(loop);
  return result;
}

int camera_submit(int owner, const void *pixels, size_t length) {
  if (length != SIZE || !pixels || owner <= 0)
    return -1;
  int result = 0;
  pw_thread_loop_lock(loop);
  if (demand == owner) {
    struct pw_buffer *buffer = pw_stream_dequeue_buffer(stream);
    if (buffer) {
      struct spa_data *plane = &buffer->buffer->datas[0];
      if (!plane->data || plane->maxsize < SIZE) {
        pw_stream_return_buffer(stream, buffer);
        result = -1;
      } else {
        memcpy(plane->data, pixels, SIZE);
        *plane->chunk = (struct spa_chunk){.size = SIZE, .stride = WIDTH};
        buffer->size = 1;
        result = pw_stream_queue_buffer(stream, buffer);
      }
    }
    if (result >= 0)
      result = pw_stream_trigger_process(stream);
  }
  pw_thread_loop_unlock(loop);
  return result;
}
