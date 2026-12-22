cmake_minimum_required(VERSION 3.21)
project(smoothie-ui LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
if(NOT CMAKE_BUILD_TYPE)
    set(CMAKE_BUILD_TYPE Release)
endif()
find_program(CCACHE ccache)
if(CCACHE)
    set(CMAKE_C_COMPILER_LAUNCHER ${CCACHE})
    set(CMAKE_CXX_COMPILER_LAUNCHER ${CCACHE})
endif()
if(NOT EMSCRIPTEN)
    find_program(MOLD mold)
    if(MOLD)
        set(CMAKE_LINKER_TYPE MOLD)
    endif()
endif()

set(QT_NO_PRIVATE_MODULE_WARNING ON)
if(EMSCRIPTEN)
    find_package(Qt6 6.12 REQUIRED COMPONENTS Core Gui GuiPrivate Qml Quick QuickPrivate ShaderTools Svg Network)
else()
    find_package(Qt6 6.12 REQUIRED COMPONENTS Core DBus Gui GuiPrivate Network Qml Quick QuickPrivate ShaderTools Test WaylandClient WaylandClientPrivate)
    find_package(LayerShellQt REQUIRED)
    find_package(PkgConfig REQUIRED)
    pkg_check_modules(WAYLAND REQUIRED IMPORTED_TARGET wayland-client)
    pkg_check_modules(CAPTURE REQUIRED IMPORTED_TARGET gbm libdrm egl)
    pkg_check_modules(POPPLER REQUIRED IMPORTED_TARGET poppler-cpp)
    pkg_check_modules(VIDEO REQUIRED IMPORTED_TARGET gstreamer-1.0 gstreamer-app-1.0 gstreamer-video-1.0 gstreamer-allocators-1.0)
    pkg_get_variable(WL_PROTOCOLS wayland-protocols pkgdatadir)
endif()

qt_standard_project_setup(REQUIRES 6.12)
if(NOT EMSCRIPTEN)
    qt_policy(SET QTP0006 NEW)
endif()

if(EMSCRIPTEN)
    set(SMOOTHIE_UI_BROWSER_ASSETS "${CMAKE_CURRENT_SOURCE_DIR}/../../../www/tools/web-smoothie" CACHE PATH
        "browser build: the folder with fonts/, icons/ and qmlstubs/")
    set(SMOOTHIE_UI_BROWSER_LEFT_OUT "" CACHE FILEPATH
        "browser build: a file listing the QML files to leave out, one path per line")
    set(SMOOTHIE_UI_BUILD "web")
else()
    set(SMOOTHIE_UI_BUILD "$ENV{SMOOTHIE_BUILD}")
endif()

if(EMSCRIPTEN)
    qt_add_executable(smoothie-ui src/browser/main.cpp)
else()
    qt_add_executable(smoothie-ui src/main.cpp)
endif()

if(NOT SMOOTHIE_UI_BUILD)
    execute_process(COMMAND git -C ${CMAKE_SOURCE_DIR} rev-parse --short HEAD
                    OUTPUT_VARIABLE SMOOTHIE_UI_BUILD OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
endif()
if(NOT SMOOTHIE_UI_BUILD)
    set(SMOOTHIE_UI_BUILD "dev")
endif()

set_source_files_properties(
    qml/Main.qml
    qml/settings/SettingsApp.qml
    qml/panels/explorer/ExplorerApp.qml
    qml/store/StoreApp.qml
    qml/calculator/CalculatorApp.qml
    qml/viewer/ViewerApp.qml
    PROPERTIES QT_QML_SINGLETON_TYPE FALSE)
set_source_files_properties(
    qml/design/base/Tokens.qml
    qml/design/base/Tip.qml
    qml/design/base/Format.qml
    qml/design/base/ListKeys.qml
    qml/design/base/EmojiAsk.qml
    qml/design/base/StorePlanning.qml
    qml/design/base/StoreShots.qml
    qml/design/motion/DepthHandoff.qml
    qml/design/surfaces/HungPanels.qml
    qml/installer/InstallerWords.qml
    qml/installer/InstallerCodeWords.qml
    PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

file(GLOB SMOOTHIE_QML RELATIVE ${CMAKE_SOURCE_DIR} CONFIGURE_DEPENDS
     qml/*.qml qml/design/*/*.qml qml/design/parts/*/*.qml qml/design/parts/*/*.js qml/bar/*.qml qml/dev/*.qml
     qml/osd/*.qml qml/sound/*.qml qml/notifications/*.qml qml/calendar/*.qml qml/bluetooth/*.qml
     qml/emoji/*.qml qml/launcher/*.qml qml/power/*.qml qml/lock/*.qml qml/panels/*/*.qml
     qml/panels/*/*/*.qml qml/panels/*/*/*/*.qml qml/clipboard/*.qml qml/session/*.qml qml/polkit/*.qml qml/tripwire/*.qml qml/openwith/*.qml qml/lens/*.qml qml/overview/*.qml qml/dock/*.qml qml/settings/*.qml qml/settings/*/*.qml qml/settings/*/*/*.qml qml/setup/*.qml qml/store/*.qml qml/welcome/*.qml qml/wallpaper/*.qml qml/calculator/*.qml qml/viewer/*.qml qml/installer/*.qml qml/share/*.qml)
if(EMSCRIPTEN)
    file(GLOB SMOOTHIE_BROWSER_QML RELATIVE ${CMAKE_SOURCE_DIR} CONFIGURE_DEPENDS qml/browser/*.qml)
    list(APPEND SMOOTHIE_QML ${SMOOTHIE_BROWSER_QML})
    if(SMOOTHIE_UI_BROWSER_LEFT_OUT)
        file(STRINGS ${SMOOTHIE_UI_BROWSER_LEFT_OUT} SMOOTHIE_LEFT_OUT_QML)
        list(REMOVE_ITEM SMOOTHIE_QML ${SMOOTHIE_LEFT_OUT_QML})
        set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${SMOOTHIE_UI_BROWSER_LEFT_OUT})
    endif()
endif()

set(SMOOTHIE_UI_QML_CACHEGEN "$ENV{SMOOTHIE_UI_QML_CACHEGEN}" CACHE STRING "off: QML is not compiled to C++")
set(SMOOTHIE_UI_RIG "$ENV{SMOOTHIE_UI_RIG}" CACHE STRING "on: the build can run offscreen and hot reload its QML")
set(qml_cachegen)
if(SMOOTHIE_UI_QML_CACHEGEN STREQUAL "off")
    set(qml_cachegen NO_CACHEGEN)
endif()
set(qml_lint)
if(EMSCRIPTEN)
    set(qml_lint NO_LINT)
endif()

set(SMOOTHIE_UI_SHARED_SOURCES
    src/core/client.h src/core/client.cpp
    src/core/rowmodel.h src/core/rowmodel.cpp
    src/core/clienttopics.cpp
    src/core/clientlog.h
    src/core/corehandle.h src/core/corehandle.cpp
    src/core/patch.h src/core/patch.cpp
    src/core/topic.h src/core/topic.cpp
    src/core/replylog.h src/core/replylog.cpp
    src/shell/shell.h src/shell/shell.cpp
    src/shell/shellfiles.cpp
    src/shell/enginesetup.h src/shell/enginesetup.cpp
    src/shell/hands.h src/shell/hands.cpp
    src/shell/measurementswitches.h src/shell/measurementswitches.cpp
    src/shell/surfaceitems.h src/shell/surfaceitems.cpp
    src/shell/blurarea.h src/shell/blurarea.cpp
    src/shell/fileoffer.h src/shell/fileoffer.cpp
    src/shell/keptselection.h src/shell/keptselection.cpp
    src/shell/pipewriter.h src/shell/pipewriter.cpp
    src/shell/calculatorupdate.h src/shell/calculatorupdate.cpp
    src/shell/framepacer.h src/shell/framepacer.cpp
    src/shell/sparebuffers.h src/shell/sparebuffers.cpp
    src/motion/spring.h src/motion/spring.cpp
    src/motion/frameclock.cpp
    src/motion/frameticker.cpp
    src/motion/feels.cpp
    src/motion/springmath.h src/motion/springmath.cpp
    src/motion/throw.h src/motion/throw.cpp
    src/design/theme.h src/design/theme.cpp
    src/design/savedlook.h src/design/savedlook.cpp
    src/design/wallclock.h src/design/wallclock.cpp
    src/design/textzoom.h src/design/textzoom.cpp
    src/design/coffeecup.h src/design/coffeecup.cpp
    src/design/arc.h src/design/arc.cpp
    src/design/fingerprintprint.h src/design/fingerprintprint.cpp
    src/design/leveltrace.h src/design/leveltrace.cpp
    src/design/icons.h src/design/icons.cpp
    src/design/oklab.h src/design/oklab.cpp
    src/design/iconfile.h src/design/iconfile.cpp
    src/design/appiconjudge.h src/design/appiconjudge.cpp
    src/design/appiconpicture.h src/design/appiconpicture.cpp
    src/design/appiconshelf.h src/design/appiconshelf.cpp
    src/design/appiconimage.h src/design/appiconimage.cpp
    src/design/keptappiconimage.h src/design/keptappiconimage.cpp
    src/design/tintedicons.h src/design/tintedicons.cpp
    src/design/paletteimage.h src/design/paletteimage.cpp
    src/design/blurhashimage.h src/design/blurhashimage.cpp
    src/design/osdicon.h src/design/osdicon.cpp
    src/design/coast.h src/design/coast.cpp
    src/design/softstrip.h src/design/softstrip.cpp
    src/design/inkstroke.h src/design/inkstroke.cpp
    src/design/columnfit.h src/design/columnfit.cpp
    src/design/barlayout.h src/design/barlayout.cpp
    src/design/barfaces.h src/design/barfaces.cpp
    src/design/columnmath.h src/design/columnmath.cpp
    src/design/cornermath.h src/design/cornermath.cpp
    src/design/concentric.h src/design/concentric.cpp
    src/design/pilllimit.h src/design/pilllimit.cpp
    src/design/roundedbox.h src/design/roundedbox.cpp
    src/design/roundedboxborder.h src/design/roundedboxborder.cpp
    src/design/roundedboxmaterial.h src/design/roundedboxmaterial.cpp
    src/design/rowchoice.h src/design/rowchoice.cpp
    src/design/rowlines.h src/design/rowlines.cpp
    src/design/pixelsnap.h src/design/pixelsnap.cpp
    src/design/onscreen.h src/design/onscreen.cpp
    src/design/terminalpicture.h src/design/terminalpicture.cpp
    src/design/wholetextedit.h src/design/wholetextedit.cpp
    src/motion/zoom.h src/motion/zoom.cpp
    src/overview/dmabufplanes.h
    src/overview/picturematerial.h src/overview/picturematerial.cpp
    src/overview/livepicture.h src/overview/livepicture.cpp
    src/overview/cardgrid.h src/overview/cardgrid.cpp
    src/overview/pinchstate.h src/overview/pinchstate.cpp
    src/overview/pinchmath.h
    src/video/camerawant.h src/video/camerawant.cpp
    src/video/videostream.h
    src/arrangement/snapmath.h src/arrangement/snapmath.cpp
    src/arrangement/snap.h src/arrangement/snap.cpp
)

set(SMOOTHIE_UI_DESKTOP_SOURCES
    src/installer/installerapp.h src/installer/installerapp.cpp
    src/installer/engineclient.h src/installer/engineclient.cpp
    src/installer/installerlook.h src/installer/installerlook.cpp
    src/installer/installerhost.h src/installer/installerhost.cpp
    src/installer/zoneclock.h src/installer/zoneclock.cpp
    src/installer/qrmatrix.h src/installer/qrmatrix.cpp
    src/installer/handsfeed.h src/installer/handsfeed.cpp
    src/installer/catalog.h src/installer/catalog.cpp
    src/installer/wifi.h src/installer/wifi.cpp
    src/installer/wifiagent.h src/installer/wifiagent.cpp
    src/installer/livekeyboard.h src/installer/livekeyboard.cpp
    src/shell/qmlhotreload.h src/shell/qmlhotreload.cpp
    src/shell/arguments.h src/shell/arguments.cpp
    src/shell/instancelock.h src/shell/instancelock.cpp
    src/shell/wayland.cpp
    src/overview/capturesession.h src/overview/capturesession.cpp
    src/overview/captureclient.h src/overview/captureclient.cpp
    src/overview/dmabuftextures.h src/overview/dmabuftextures.cpp
    src/video/videostream.cpp
    src/video/videonode.h src/video/videonode.cpp
    src/pdf/pdfshelf.h src/pdf/pdfshelf.cpp
    src/pdf/pdfdocument.h src/pdf/pdfdocument.cpp
    src/pdf/pdfpageimage.h src/pdf/pdfpageimage.cpp
)

set(SMOOTHIE_UI_BROWSER_SOURCES
    src/browser/jslinesocket.h src/browser/jslinesocket.cpp
    src/browser/webdesktop.h src/browser/webdesktop.cpp
    src/browser/terminalview.h src/browser/terminalview.cpp
    src/browser/windowrim.h src/browser/windowrim.cpp
)

set(SMOOTHIE_UI_PLATFORM_PARTS
    shell/layersurface
    shell/calculatorstart
    shell/keygrab
    shell/frametiming
    shell/appsurface
    shell/locksurface
    shell/desktopapplication
    shell/keptclipboard
    shell/backgroundeffect
    shell/launch
    shell/sessionlock
    overview/livecapture
    video/videofeed
    design/tipwindow
)
set(SMOOTHIE_UI_PLATFORM_SOURCES)
foreach(part IN LISTS SMOOTHIE_UI_PLATFORM_PARTS)
    get_filename_component(part_name ${part} NAME)
    list(APPEND SMOOTHIE_UI_PLATFORM_SOURCES src/${part}.h)
    if(EMSCRIPTEN)
        list(APPEND SMOOTHIE_UI_PLATFORM_SOURCES src/browser/${part_name}.cpp)
    else()
        list(APPEND SMOOTHIE_UI_PLATFORM_SOURCES src/${part}.cpp)
    endif()
endforeach()

if(EMSCRIPTEN)
    set(SMOOTHIE_UI_TARGET_SOURCES ${SMOOTHIE_UI_BROWSER_SOURCES})
else()
    set(SMOOTHIE_UI_TARGET_SOURCES ${SMOOTHIE_UI_DESKTOP_SOURCES})
endif()

qt_add_qml_module(smoothie-ui
    URI Smoothie
    VERSION 1.0
    ${qml_cachegen}
    ${qml_lint}
    SOURCES
        ${SMOOTHIE_UI_SHARED_SOURCES}
        ${SMOOTHIE_UI_PLATFORM_SOURCES}
        ${SMOOTHIE_UI_TARGET_SOURCES}
    QML_FILES ${SMOOTHIE_QML}
)
qt_add_resources(smoothie-ui "feels" PREFIX "/" FILES feels.json)
qt_add_resources(smoothie-ui "fonts" PREFIX "/" FILES fonts/NunitoBlack-Digits.ttf fonts/SmoothieIcons.ttf
    fonts/PromptSymbols-Regular.ttf fonts/PromptSymbols-Bold.ttf)

set(corners_file "${CMAKE_CURRENT_SOURCE_DIR}/../../../theme/corners.toml")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${corners_file}")
file(STRINGS "${corners_file}" corner_power REGEX "^power = [0-9.]+$")
string(REGEX REPLACE "^power = " "" corner_power "${corner_power}")
set(corner_shape CORNER_POWER=${corner_power}.0 CORNER_CIRCLE_FROM=0.75)

set(shader_options NOHLSL NOMSL BATCHABLE)
if(EMSCRIPTEN)
    list(APPEND shader_options GLSL "300es,100es")
endif()
qt_add_shaders(smoothie-ui "shaders"
    PREFIX "/"
    ${shader_options}
    DEFINES ${corner_shape}
    FILES
        shaders/shadow.frag
        shaders/edgefade.frag
        shaders/pill.frag
        shaders/tint.frag
        shaders/appicon.frag
        shaders/round.frag
        shaders/roundmask.frag
        shaders/expand.frag
        shaders/grey.frag
        shaders/dent.frag
        shaders/glow.frag
        shaders/fadeends.frag
        shaders/fadeedges.frag
        shaders/seekbar.frag
        shaders/hills.frag
        shaders/wipe.frag
        shaders/coverwash.frag
        shaders/glass.frag
        shaders/glassdigits.frag
        shaders/vignette.frag
        shaders/spotlight.frag
        shaders/cornermarks.frag
        shaders/wash.frag
        shaders/aurora.frag
        shaders/picture.vert
        shaders/picture.frag
        shaders/roundedbox.vert
        shaders/roundedbox.frag
        shaders/ring.frag
        shaders/edgelight.frag
        shaders/blur.frag
        shaders/recolour.frag
        shaders/flow.frag
        shaders/planet.frag
)

if(EMSCRIPTEN)
    file(GLOB browser_shaders RELATIVE ${CMAKE_CURRENT_SOURCE_DIR} CONFIGURE_DEPENDS
         src/browser/shaders/*.frag src/browser/shaders/*.vert)
    if(browser_shaders)
        qt_add_shaders(smoothie-ui "browsershaders"
            PREFIX "/"
            BASE src/browser
            ${shader_options}
            DEFINES ${corner_shape}
            FILES ${browser_shaders})
    endif()
endif()

if(NOT EMSCRIPTEN)
    qt_generate_wayland_protocol_client_sources(smoothie-ui
        FILES
            ${WL_PROTOCOLS}/staging/ext-background-effect/ext-background-effect-v1.xml
            ${WL_PROTOCOLS}/staging/ext-data-control/ext-data-control-v1.xml
            ${WL_PROTOCOLS}/stable/presentation-time/presentation-time.xml
            ${WL_PROTOCOLS}/staging/ext-session-lock/ext-session-lock-v1.xml
            ${WL_PROTOCOLS}/staging/xdg-activation/xdg-activation-v1.xml
            ${WL_PROTOCOLS}/unstable/keyboard-shortcuts-inhibit/keyboard-shortcuts-inhibit-unstable-v1.xml
    )

    find_program(WAYLAND_SCANNER wayland-scanner REQUIRED)
    foreach(protocol
            staging/ext-foreign-toplevel-list/ext-foreign-toplevel-list-v1
            staging/ext-image-capture-source/ext-image-capture-source-v1
            staging/ext-image-copy-capture/ext-image-copy-capture-v1
            stable/linux-dmabuf/linux-dmabuf-v1)
        get_filename_component(name ${protocol} NAME)
        set(xml ${WL_PROTOCOLS}/${protocol}.xml)
        set(header ${CMAKE_CURRENT_BINARY_DIR}/wayland-${name}-client-protocol.h)
        set(code ${CMAKE_CURRENT_BINARY_DIR}/wayland-${name}-protocol.c)
        add_custom_command(OUTPUT ${header} COMMAND ${WAYLAND_SCANNER} client-header ${xml} ${header} DEPENDS ${xml})
        add_custom_command(OUTPUT ${code} COMMAND ${WAYLAND_SCANNER} private-code ${xml} ${code} DEPENDS ${xml})
        target_sources(smoothie-ui PRIVATE ${header} ${code})
    endforeach()
endif()

target_include_directories(smoothie-ui PRIVATE src src/core src/shell src/motion src/design src/overview src/video src/arrangement)
target_include_directories(smoothie-ui PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../../hypr/plugins/shared)
if(EMSCRIPTEN)
    target_include_directories(smoothie-ui BEFORE PRIVATE src/browser/include)
    target_include_directories(smoothie-ui PRIVATE src/browser)
else()
    target_include_directories(smoothie-ui PRIVATE src/installer src/pdf)
endif()
target_compile_definitions(smoothie-ui PRIVATE QT_NO_KEYWORDS)
if(SMOOTHIE_UI_RIG STREQUAL "on")
    target_compile_definitions(smoothie-ui PRIVATE SMOOTHIE_UI_RIG=1)
else()
    target_compile_definitions(smoothie-ui PRIVATE SMOOTHIE_UI_RIG=0)
endif()
set_source_files_properties(src/core/client.cpp PROPERTIES COMPILE_DEFINITIONS SMOOTHIE_UI_BUILD="${SMOOTHIE_UI_BUILD}")
set_source_files_properties(src/design/cornermath.cpp src/design/appiconjudge.cpp PROPERTIES COMPILE_DEFINITIONS "${corner_shape}")

if(EMSCRIPTEN)
    if(NOT SMOOTHIE_AOT)
        set_target_properties(smoothie-ui PROPERTIES QT_QMLCACHEGEN_ARGUMENTS "--only-bytecode")
    endif()
    target_link_libraries(smoothie-ui PRIVATE Qt6::Core Qt6::Gui Qt6::GuiPrivate Qt6::Qml Qt6::Quick Qt6::QuickPrivate Qt6::Svg Qt6::Network)
    target_link_options(smoothie-ui PRIVATE -sINITIAL_MEMORY=128MB -sALLOW_MEMORY_GROWTH=1 -lembind -Oz)

    file(GLOB web_fonts CONFIGURE_DEPENDS ${SMOOTHIE_UI_BROWSER_ASSETS}/fonts/*)
    qt_add_resources(smoothie-ui "webfonts" PREFIX "/webfonts" BASE ${SMOOTHIE_UI_BROWSER_ASSETS}/fonts FILES ${web_fonts})
    file(GLOB MULTIMEDIA_STUB CONFIGURE_DEPENDS ${SMOOTHIE_UI_BROWSER_ASSETS}/qmlstubs/QtMultimedia/*)
    qt_add_resources(smoothie-ui "multimediastub" PREFIX "/qt/qml/QtMultimedia"
        BASE ${SMOOTHIE_UI_BROWSER_ASSETS}/qmlstubs/QtMultimedia FILES ${MULTIMEDIA_STUB})
    file(GLOB_RECURSE web_icons CONFIGURE_DEPENDS ${SMOOTHIE_UI_BROWSER_ASSETS}/icons/*)
    qt_add_resources(smoothie-ui "webicons" PREFIX "/icons" BASE ${SMOOTHIE_UI_BROWSER_ASSETS}/icons FILES ${web_icons})
    qt_import_plugins(smoothie-ui EXCLUDE Qt::QGifPlugin Qt::QICOPlugin Qt::QTlsBackendCertOnlyPlugin)
else()
    file(STRINGS "${corners_file}" installer_corner_lines REGEX "^[a-z]+ = [0-9]+$")
    list(FILTER installer_corner_lines EXCLUDE REGEX "^power ")
    list(TRANSFORM installer_corner_lines REPLACE " = " "=")
    list(JOIN installer_corner_lines "," installer_corners)
    set_source_files_properties(src/installer/installerlook.cpp PROPERTIES
        COMPILE_DEFINITIONS "SMOOTHIE_INSTALLER_CORNERS=\"${installer_corners}\"")
    pkg_check_modules(QRENCODE REQUIRED IMPORTED_TARGET libqrencode)
    target_link_libraries(smoothie-ui PRIVATE
        Qt6::Core Qt6::DBus Qt6::Gui Qt6::GuiPrivate Qt6::Network Qt6::Qml Qt6::Quick Qt6::QuickPrivate Qt6::WaylandClient Qt6::WaylandClientPrivate
        LayerShellQt::Interface PkgConfig::WAYLAND PkgConfig::CAPTURE PkgConfig::VIDEO PkgConfig::POPPLER PkgConfig::QRENCODE)
    target_link_options(smoothie-ui PRIVATE -Wl,--export-dynamic-symbol=wl_proxy_get_listener)

    set(SMOOTHIE_QML_INSTALL_DIR lib/smoothie/qml)
    install(TARGETS smoothie-ui RUNTIME DESTINATION bin)

    file(GLOB SMOOTHIE_KIT_QML RELATIVE ${CMAKE_SOURCE_DIR} CONFIGURE_DEPENDS kit/*.qml)
    set_source_files_properties(kit/Kit.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)
    qt_add_library(smoothie-kit STATIC)
    qt_add_qml_module(smoothie-kit
        URI Smoothie.Kit
        VERSION 1.0
        ${qml_cachegen}
        SOURCES kit/extension.h kit/extension.cpp
        QML_FILES ${SMOOTHIE_KIT_QML}
    )
    target_include_directories(smoothie-kit PRIVATE kit src)
    target_compile_definitions(smoothie-kit PRIVATE QT_NO_KEYWORDS)
    target_link_libraries(smoothie-kit PRIVATE Qt6::Core Qt6::Qml Qt6::Quick)
    target_link_libraries(smoothie-ui PRIVATE smoothie-kitplugin)

    add_subdirectory(calculator)
    add_dependencies(smoothie-ui smoothie-calculator)

    qt_add_executable(smoothie-calculator-update-check tests/calculatorupdatecheck.cpp
        src/shell/calculatorupdate.h src/shell/calculatorupdate.cpp)
    set_target_properties(smoothie-calculator-update-check PROPERTIES EXCLUDE_FROM_ALL TRUE)
    target_include_directories(smoothie-calculator-update-check PRIVATE src)
    target_compile_definitions(smoothie-calculator-update-check PRIVATE QT_NO_KEYWORDS)
    target_link_libraries(smoothie-calculator-update-check PRIVATE Qt6::Core Qt6::Test)
endif()
