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
