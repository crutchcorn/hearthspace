# Loaded by ExecuTorch's project() via CMAKE_PROJECT_executorch_INCLUDE.
function(add_swipe_encoder)
  add_executable(swipe-encoder "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/worker.cpp")
  target_link_libraries(swipe-encoder PRIVATE extension_module extension_tensor
    extension_threadpool xnnpack_backend portable_ops_lib executorch)
  target_link_options_gc_sections(swipe-encoder)
endfunction()
cmake_language(DEFER CALL add_swipe_encoder)
