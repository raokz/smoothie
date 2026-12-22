cmake_minimum_required(VERSION 3.21)
project(smoothie-saved-look-check LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.12 REQUIRED COMPONENTS Core Qml Quick Test)
qt_standard_project_setup(REQUIRES 6.12)

set(ui_source ${CMAKE_CURRENT_SOURCE_DIR}/../../src)
qt_add_executable(smoothie-saved-look-check savedlookcheck.cpp)
qt_add_qml_module(smoothie-saved-look-check
    URI Smoothie
    VERSION 1.0
    OUTPUT_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/Smoothie
    SOURCES ${ui_source}/design/savedlook.h ${ui_source}/design/savedlook.cpp
    QML_FILES HeldItem.qml ItemHolder.qml
)
target_include_directories(smoothie-saved-look-check PRIVATE ${ui_source} ${ui_source}/design)
target_compile_definitions(smoothie-saved-look-check PRIVATE QT_NO_KEYWORDS)
target_link_libraries(smoothie-saved-look-check PRIVATE Qt6::Core Qt6::Qml Qt6::Quick Qt6::Test)
