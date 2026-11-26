

if(USE_RUST)
  add_library(sourceLib STATIC main.cpp)
else()
  add_library(  sourceLib STATIC
                  main.cpp dso_test_signal.cpp dso_control.cpp
                  dso_display.cpp
                  DSO_portBArbitrer.cpp
                  dso_mainLoop.cpp dso_uiFunctions.cpp
                  dso_autoSetup.cpp
                  dso_show_capture.cpp
                  dso_test.cpp
                  dso_captureState.cpp
                  )
endif()
target_link_libraries(sourceLib PRIVATE esprit_dev)

macro(SET_OPTION cond flag)
  if(${cond})
    target_compile_definitions(sourceLib PRIVATE ${flag})
  endif()
endmacro()

macro(SET_NO_OPTION cond flag)
  if(NOT ${cond})
    target_compile_definitions(sourceLib PRIVATE ${flag})
  endif()
endmacro()



target_compile_definitions(sourceLib PRIVATE "-DLN_GIT_REV=\"${git_rev}\"")

SET_OPTION(USE_FNIRSI_BUTTON USE_FNIRSI_BUTTON)
SET_OPTION(USE_RUST LN_ENABLE_RUST)
SET_NO_OPTION(USE_VANILLA_HW USE_RXTX_PIN_FOR_ROTARY)
SET_NO_OPTION(USE_ROTARY_FULL_STEP DSO_ROTARY_FULL_STEP)

if("${LN_ARCH}" STREQUAL "RISCV")
  message(STATUS "ILI9341 : Using PB8 instead of PB3 for LCD")
  target_compile_options(sourceLib PRIVATE "-DUSE_PB8_INSTEAD_OF_PB3")
endif()

add_subdirectory(ui)
target_link_libraries(sourceLib PUBLIC uiLib)
if(LN_ENABLE_USBD)
  add_subdirectory(usb)
  target_link_libraries(sourceLib PUBLIC usbLib)
endif()

