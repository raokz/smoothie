cmake_minimum_required(VERSION 3.21)
project(smoothie-qt-theme LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_VISIBILITY_PRESET hidden)
set(CMAKE_AUTOMOC ON)
set(QT_NO_PRIVATE_MODULE_WARNING ON)

find_package(Qt6 6.12 REQUIRED COMPONENTS Core Gui GuiPrivate)

add_library(smoothie-qt-theme MODULE plugin.cpp theme.cpp theme_file.cpp look.cpp)
target_compile_options(smoothie-qt-theme PRIVATE -Wall -Wextra)
target_link_libraries(smoothie-qt-theme PRIVATE Qt6::Core Qt6::Gui Qt6::GuiPrivate)
