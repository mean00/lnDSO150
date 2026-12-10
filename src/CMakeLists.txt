

add_library(sourceLib STATIC main.cpp)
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
target_compile_definitions(sourceLib PRIVATE LN_ENABLE_RUST)
SET_NO_OPTION(USE_VANILLA_HW USE_RXTX_PIN_FOR_ROTARY)
SET_NO_OPTION(USE_ROTARY_FULL_STEP DSO_ROTARY_FULL_STEP)

if("${LN_ARCH}" STREQUAL "RISCV")
  message(STATUS "ILI9341 : Using PB8 instead of PB3 for LCD")
  target_compile_options(sourceLib PRIVATE "-DUSE_PB8_INSTEAD_OF_PB3")
endif()




