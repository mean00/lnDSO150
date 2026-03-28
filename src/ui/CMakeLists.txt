

add_library(uiLib STATIC
                dso_settingMenu.cpp  
                dso_menuEngine.cpp 
                dso_calibrate.cpp
                dso_gfx.cpp
                )
target_link_libraries(uiLib PRIVATE esprit_dev)
target_compile_definitions(uiLib PRIVATE "-DLN_GIT_REV=\"${git_rev}\"")
#
target_include_directories(uiLib PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

