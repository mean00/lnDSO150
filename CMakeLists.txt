#-----------------------------------------------------------------------------
#
# CMakeLists for lnDSO
# An opensource firmware for the DSO SHELL 150
# With optional hardware mods :
#   - Alternative rotary encoder wiring : MUCH Better, almost mandatory
#
#-----------------------------------------------------------------------------

cmake_minimum_required(VERSION 3.10)
message(STATUS "===============")
message(STATUS "Starting lnDSO")
message(STATUS "===============")
cmake_policy(SET CMP0079 NEW)
#____________________
# Options
#____________________
set(USE_CLANG True)
#set(USE_GD32F3 True)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

set(LN_ENABLE_I2C  OFF CACHE INTERNAL "")
set(LN_ENABLE_SPI  OFF CACHE INTERNAL "")
#set(LN_ENABLE_FLOAT_PRINTF ON CACHE INTERNAL "")

OPTION(USE_ROTARY_FULL_STEP     "Use full step for rotary encoder, else half step"  FALSE)
OPTION(USE_USB                  "Enable USB support"                                FALSE)
OPTION(USE_SMALLFOOTPRINT       "Build for 64k flash targets"                       FALSE)
OPTION(USE_FNIRSI_BUTTON        "Use FNIRSI button layout"                          FALSE)
OPTION(SIMPLER_ILI9341_2BPP_SUPPORT "Use grey colors"                               FALSE)
OPTION(SIMPLER_ILI9341_FONT_COMPRESSION  "Use font compression"                     FALSE )
OPTION(USE_RUST                  "Use rust "                                        TRUE )
OPTION(USE_SHOW_FPS              "Display live FPS above coupling pill"             TRUE )

set(LN_USB_NB_CDC  1 CACHE INTERNAL "")
set(LN_USB_NB_HID  0 CACHE INTERNAL "")
set(LN_USB_DFU_RUNTIME 1 CACHE INTERNAL "")


set(LN_ENABLE_I2C   FALSE CACHE INTERNAL "")
set(LN_ENABLE_SPI   TRUE CACHE INTERNAL "")
set(USE_48PIN_PACKAGE TRUE CACHE INTERNAL "")


if(LN_ENABLE_USBD)
  add_definitions("-DSTM32F103xB")
  set(LN_ENABLE_USBD  True CACHE INTERNAL "")
endif()


find_program(CCACHE_FOUND ccache)
if(CCACHE_FOUND)
  message(STATUS "Using CCACHE as ${CCACHE_FOUND}")
  set(CMAKE_C_COMPILER_LAUNCHER ${CCACHE_FOUND})
  set(CMAKE_CXX_COMPILER_LAUNCHER ${CCACHE_FOUND})
endif()
find_program(SCCACHE_FOUND sccache)
if(SCCACHE_FOUND)
  message(STATUS "Using SCCACHE as ${SCCACHE_FOUND}")
  set(ENV{CARGO_BUILD_RUSTC_WRAPPER} "sccache")
  set(ENV{RUSTC_WRAPPER} "sccache")
  set(ENV{SCCACHE_DIR} "${CMAKE_SOURCE_DIR}/.sccache")
  set(ENV{SCCACHE_RUSTC_WRAPPER_HASHING} "1")
  set(ENV{CARGO_INCREMENTAL} "0")
endif()

find_program(GRAPHVIZ_DOT_EXECUTABLE dot)

if(FALSE)
  if(GRAPHVIZ_DOT_EXECUTABLE)

    message(STATUS "Generating dependency graph.")
    set(DOT_FILE "${CMAKE_BINARY_DIR}/deps.dot")
    set(PNG_FILE "dso_deps.png")
    add_custom_target(graph ALL
    COMMAND ${CMAKE_COMMAND} "--graphviz=${DOT_FILE}" ..
    COMMAND ${GRAPHVIZ_DOT_EXECUTABLE} -Tpng deps.dot -o ${PNG_FILE}
    WORKING_DIRECTORY ${CMAKE_BINARY_DIR}
    COMMENT "Generating ${PNG_FILE}"
    VERBATIM
)
  else()
    message(STATUS "Graphviz 'dot' executable not found. Dependency graph target disabled.")
  endif()
endif()


set(ESPRIT_ROOT  ${CMAKE_SOURCE_DIR}/esprit/)
include(./mcuSelect.cmake)

set(CMAKE_TOOLCHAIN_FILE ${ESPRIT_ROOT}/esprit.cmake)
set(CMAKE_MODULE_PATH ${CMAKE_MODULE_PATH} ${CMAKE_CURRENT_SOURCE_DIR}/cmake ${ESPRIT_ROOT}/cmake CACHE INTERNAL "")

include(./FindGitSvn.cmake)
set(CMAKE_TOOLCHAIN_FILE ${ESPRIT_ROOT}/esprit.cmake)

PROJECT(lnDSO NONE) # the NONE is very important !

enable_language(C CXX ASM) # this is important too!

#
#
include_directories(${CMAKE_SOURCE_DIR})
include_directories(${CMAKE_SOURCE_DIR}/include)

set(LN_INITIAL_STACK_SIZE 1600 CACHE INTERNAL "")
set(LN_INITIAL_TASK_PRIORITY 4 CACHE INTERNAL "")
if(USE_RUST)
  set(LN_ENABLE_RUST TRUE)
endif()

add_subdirectory(${ESPRIT_ROOT})

include(${ESPRIT_ROOT}/setup.cmake)
include(colorFormatting)
admGetGitRevision(${CMAKE_SOURCE_DIR} git_rev)

set(EXTENSION "_${LN_MCU}")

if(USE_VANILLA_HW)
  set(EXTENSION "${EXTENSION}_vanilla")
else(USE_VANILLA_HW)
  add_definitions("-DUSE_RXTX_PIN_FOR_ROTARY")
  set(EXTENSION "${EXTENSION}_mod")
endif(USE_VANILLA_HW)

if(USE_FNIRSI_BUTTON)
  set(EXTENSION "${EXTENSION}_fnirsi")
  set(USE_ROTARY_FULL_STEP True CACHE INTERNAL "")
endif()

if(USE_ROTARY_FULL_STEP)
  set(EXTENSION "${EXTENSION}_fstep")
else(USE_ROTARY_FULL_STEP)
  add_definitions("-DDSO_ROTARY_FULL_STEP")
  set(EXTENSION "${EXTENSION}_hstep")
endif(USE_ROTARY_FULL_STEP)


math(EXPR MCU_SPEED_M "${LN_MCU_SPEED}/1000000")
set(EXTENSION "${EXTENSION}_${MCU_SPEED_M}M")

include_directories(src)

#_______________________
# FPU
#_______________________
if("${LN_ARCH}" STREQUAL "RISCV")
  set(FP_LIB rvfp)
elseif("${LN_ARCH}" STREQUAL "ARM")
  if("${LN_MCU}" STREQUAL "M3")
    set(FP_LIB qfpm3)
  endif("${LN_MCU}" STREQUAL "M3")
endif("${LN_ARCH}" STREQUAL "RISCV")
add_subdirectory(fp)
include_directories(fp)
# FreeRTOS
set(USE_TRIGGER True)
#_______________________
#  Display
#_______________________
if(USE_SMALLFOOTPRINT)
  set(EXTENSION "${EXTENSION}_small")
else()
  set(SIMPLER_ILI9341_FONT_COMPRESSION ON CACHE INTERNAL "")
  set(SIMPLER_ILI9341_2BPP_SUPPORT     ON CACHE INTERNAL "")
endif()
include_directories(externals/simplerILI9341/cpp/platformExample/esprit)
set(ILI9341_DRIVER  platformExample/esprit/ili_ln8bits.cpp)
add_subdirectory(externals/simplerILI9341/cpp)

target_link_libraries( simplerILI9341 PRIVATE esprit_dev)


include_directories(externals/simplerILI9341/cpp)
#target_link_libraries(simplerILI9341  PRIVATE esprit)
#
include_directories(capture)
USE_LIBRARY(NeVerMind)

add_subdirectory(assets)
add_subdirectory(src)
if(USE_RUST)
  add_subdirectory(rs)
endif()
add_subdirectory(capture)
#add_subdirectory(testFunc)
#
if(LN_ENABLE_USBD)
  USE_LIBRARY(tinyUsb)
  set(EXTENSION "${EXTENSION}_USB")
endif(LN_ENABLE_USBD)

if(LN_ENABLE_USBD)
  set(NPB ${CMAKE_SOURCE_DIR}/externals/nanopb)
  include_directories( ${NPB} )
  #ADD_LIBRARY(nanopb ${NPB}/pb_decode.c ${NPB}/pb_encode.c )
  add_subdirectory( ${NPB} )
endif(LN_ENABLE_USBD)

if(USE_CLANG)
  set(EXTENSION "${EXTENSION}_CLANG")
else()
  set(EXTENSION "${EXTENSION}_GCC")
endif()

#____________________
# Build
#____________________
GENERATE_GD32_FIRMWARE(lnDSO)
target_link_libraries( lnDSO  PRIVATE captureLib )
target_link_libraries( lnDSO  PRIVATE sourceLib )
if(USE_RUST)
  target_link_libraries( lnDSO  PRIVATE dso_wrapper )
endif()
if(LN_ENABLE_USBD)
  target_link_libraries( lnDSO  PRIVATE nanopb)
endif()
target_link_libraries( lnDSO  PRIVATE simplerILI9341 ${DSO_EXTRA_LIB} assets ${FP_LIB} )

HASH_GD32_FIRMWARE(lnDSO)
# Build
message(STATUS "Build:")

function(SUMMARY val name)
  if("${${val}}")
    set(col GREEN)
  else()
    set(col RED)
  endif()
  #messageWithColor(COLOR ${col} "\t"  ${name} ${val} ${${val}} )
  messageWithColor(COLOR ${col} "\t"  ${name})
endfunction()

SUMMARY(USE_GD32F3               "Build for GD32F303")
SUMMARY(USE_ROTARY_FULL_STEP     "Use full step for rotary encoder, else half step")
SUMMARY(USE_USB                  "Enable USB support"                              )
SUMMARY(USE_SMALLFOOTPRINT       "Build for 64k flash targets"                     )
SUMMARY(USE_FNIRSI_BUTTON        "Use FNIRSI button layout"                        )
SUMMARY(SIMPLER_ILI9341_2BPP_SUPPORT "Use grey colors"                             )
SUMMARY(SIMPLER_ILI9341_FONT_COMPRESSION  "Use font compression"                   )
SUMMARY(USE_SHOW_FPS             "Display live FPS counter"                        )


# Summary
message(STATUS "Configuration:")
message(STATUS "\tBuild folder ${CMAKE_BINARY_DIR}")
message(STATUS "\tUsing ${LN_MCU} based MCU at ${LN_MCU_SPEED} Hz")
message(STATUS "\tUsing ${LN_MCU_FLASH_SIZE} kB of flash (small = ${USE_SMALLFOOTPRINT})")
message(STATUS "\tUSB control enabled : ${LN_ENABLE_USBD}")
message(STATUS "\t2BPP font  : ${SIMPLER_ILI9341_2BPP_SUPPORT}")
message(STATUS "\tfont compression  : ${SIMPLER_ILI9341_FONT_COMPRESSION}")
message(STATUS "\tSmall Footprint : ${USE_SMALLFOOTPRINT}")
if(USE_VANILLA_HW)
  message(STATUS "\tUsing vanilla HW")
else(USE_VANILLA_HW)
  message(STATUS "\tUsing rotary encoder modification (PB14/PB15) ")
endif(USE_VANILLA_HW)
if(USE_ROTARY_FULL_STEP)
  message(STATUS "\tUsing rotary encoder Full step ")
else()
  message(STATUS "\tUsing rotary encoder Half step ")
endif()
#

set_target_properties(lnDSO PROPERTIES OUTPUT_NAME lnDSO${EXTENSION})

message(STATUS "\tFinal name is ${EXTENSION}")
