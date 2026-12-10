include(rnCmake)
set(DSO_RUST_FEATURES "")
if(SIMPLER_ILI9341_2BPP_SUPPORT)
  list(APPEND DSO_RUST_FEATURES "font_2bpp")
endif()
if(SIMPLER_ILI9341_FONT_COMPRESSION)
  list(APPEND DSO_RUST_FEATURES "font_compression")
endif()
if(USE_FNIRSI_BUTTON)
  list(APPEND DSO_RUST_FEATURES "fnirsi_button")
endif()
if(NOT USE_ROTARY_FULL_STEP)
  list(APPEND DSO_RUST_FEATURES "rotary_full_step")
endif()
if(USE_SHOW_FPS AND NOT USE_SMALLFOOTPRINT)
  list(APPEND DSO_RUST_FEATURES "show_fps")
endif()
if(USE_SMALLFOOTPRINT)
  list(APPEND DSO_RUST_FEATURES "no_logger")
endif()

if(DSO_RUST_FEATURES)
  RUST_ADD(dso_wrapper ${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml ${DSO_RUST_FEATURES})
else()
  RUST_ADD(dso_wrapper ${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml)
endif()

if(USE_SMALLFOOTPRINT)
  corrosion_set_env_vars(
    dso_wrapper
    "LN_GIT_REV=${git_rev}"
    "CARGO_PROFILE_DEV_OPT_LEVEL=z"
    "CARGO_PROFILE_RELEASE_OPT_LEVEL=z"
  )
else()
  corrosion_set_env_vars(
    dso_wrapper
    "LN_GIT_REV=${git_rev}"
  )
endif()

set(_DSO_CLIPPY_ENV
  "LN_GIT_REV=${git_rev}"
)
if(DEFINED LN_MCU_SPEED)
  list(APPEND _DSO_CLIPPY_ENV "LN_MCU_SPEED=${LN_MCU_SPEED}")
endif()
if(DEFINED LN_INITIAL_STACK_SIZE)
  list(APPEND _DSO_CLIPPY_ENV "LN_INITIAL_STACK_SIZE=${LN_INITIAL_STACK_SIZE}")
endif()
if(DEFINED LN_INITIAL_TASK_PRIORITY)
  list(APPEND _DSO_CLIPPY_ENV "LN_INITIAL_TASK_PRIORITY=${LN_INITIAL_TASK_PRIORITY}")
endif()
if(TARGET freertos_struct_header)
  list(APPEND _DSO_CLIPPY_ENV "LN_FREERTOS_GENERATED_RS=${CMAKE_BINARY_DIR}/freertos_generated.rs")
endif()

set(_DSO_CLIPPY_ARGS --offline --no-default-features)
if(DSO_RUST_FEATURES)
  set(_DSO_CLIPPY_FEATURES "")
  foreach(_feat IN LISTS DSO_RUST_FEATURES)
    list(APPEND _DSO_CLIPPY_FEATURES "dso_wrapper/${_feat}")
  endforeach()
  string(REPLACE ";" "," _DSO_CLIPPY_FEATURES_STR "${_DSO_CLIPPY_FEATURES}")
  list(APPEND _DSO_CLIPPY_ARGS --features "${_DSO_CLIPPY_FEATURES_STR}")
endif()

add_custom_target(
  clippy
  COMMAND ${CMAKE_COMMAND} -E env ${_DSO_CLIPPY_ENV}
    cargo clippy --manifest-path ${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml
    --target ${Rust_CARGO_TARGET} -p dso -p dso_wrapper ${_DSO_CLIPPY_ARGS}
  WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
  USES_TERMINAL
  COMMENT "Running cargo clippy on dso and dso_wrapper"
)
if(TARGET freertos_struct_header)
  add_dependencies(clippy freertos_struct_header)
endif()

add_custom_target(
  rustfmt
  COMMAND cargo fmt --manifest-path ${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml --all
  WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
  USES_TERMINAL
  COMMENT "Running cargo fmt on Rust workspace"
)
