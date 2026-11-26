if(USE_RUST)
  ADD_LIBRARY(captureLib STATIC
                dso_capture_const.cpp
                dso_adc_gain.cpp
                dso_adc_rust.cpp
                dso_frequency.cpp
                )
else()
  ADD_LIBRARY(captureLib STATIC
                dso_capture_const.cpp
                dso_adc_gain.cpp
                dso_capture.cpp
                dso_adc.cpp
                dso_frequency.cpp
                )
endif()
target_link_libraries(captureLib esprit_dev)
if(USE_RUST)
  target_compile_definitions(captureLib PRIVATE LN_ENABLE_RUST)
endif()

