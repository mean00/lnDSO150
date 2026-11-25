
include(${ESPRIT_ROOT}/cpp/libraries/tinyUsb/tiny.cmake)

add_library(  usbLib STATIC
               dso_usbd.cpp
                dso_usbd_api.cpp
   ${CMAKE_SOURCE_DIR}/python_usb_control/pb_c/messaging.pb.cpp
              )
target_compile_definitions(usbLib PRIVATE DSO_ENABLE_USB)
target_include_directories(usbLib PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_include_directories(usbLib PRIVATE ${CMAKE_SOURCE_DIR}/externals/nanopb/)
target_include_directories(usbLib PRIVATE ${CMAKE_SOURCE_DIR}/python_usb_control/pb_c)
target_link_libraries(usbLib PUBLIC tinyUsb)


