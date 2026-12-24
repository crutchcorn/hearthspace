// Private, host-endian protocol shared with futo.rs. No text crosses this socket.
#include <executorch/runtime/platform/runtime.h>
#include <executorch/extension/module/module.h>
#include <executorch/extension/tensor/tensor.h>
#include <executorch/extension/threadpool/threadpool.h>
#include <algorithm>
#include <cstdio>

int main(int argc, char **argv) {
  using namespace executorch::extension;
  using executorch::aten::ScalarType;
  if (argc != 2)
    return 1;
  executorch::runtime::runtime_init();
  threadpool::get_threadpool()->_unsafe_reset_threadpool(1);
  Module encoder(argv[1]);
  if (encoder.load_method("forward") != executorch::runtime::Error::Ok)
    return 1;

  float path[128], keys[128] = {};
  bool mask[64] = {};
  std::fill_n(mask, 26, true);
  auto points = from_blob(path, {1, 2, 64}, ScalarType::Float);
  auto centers = from_blob(keys, {1, 64, 2}, ScalarType::Float);
  auto valid = from_blob(mask, {1, 64}, ScalarType::Bool);
  std::putchar('R');
  std::fflush(stdout);
  float packet[128 + 52];
  while (std::fread(packet, sizeof(packet), 1, stdin) == 1) {
    for (int i = 0; i < 64; ++i) {
      path[i] = packet[2 * i];
      path[i + 64] = packet[2 * i + 1];
    }
    std::copy_n(packet + 128, 52, keys);
    auto result = encoder.forward({*points, *centers, *valid});
    if (!result.ok() || result->empty() || !result->front().isTensor())
      return 1;
    auto tensor = result->front().toTensor();
    if (tensor.scalar_type() != ScalarType::Float || tensor.dim() != 3 ||
        tensor.size(0) != 1 || tensor.size(1) != 32 || tensor.size(2) != 65)
      return 1;
    auto data = tensor.const_data_ptr<float>();
    float reply[32][27];
    for (int i = 0; i < 32; ++i) {
      std::copy_n(data + 65 * i, 26, reply[i]);
      reply[i][26] = data[65 * i + 64]; // CTC blank
    }
    if (std::fwrite(reply, sizeof(reply), 1, stdout) != 1 || std::fflush(stdout))
      return 1;
  }
  return std::ferror(stdin) ? 1 : 0;
}
