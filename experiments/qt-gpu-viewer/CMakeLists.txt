cmake_minimum_required(VERSION 3.24)
project(qt_gpu_viewer LANGUAGES CXX OBJCXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_AUTOMOC ON)
find_package(Qt6 REQUIRED COMPONENTS Gui Qml Quick)

# The Rust renderer is built by cargo first (see run.sh).
set(RENDERER_LIB ${CMAKE_SOURCE_DIR}/renderer/target/release/libviewer_renderer.a)

qt_add_executable(viewer app/main.mm)
set_source_files_properties(app/main.mm PROPERTIES COMPILE_FLAGS "-fobjc-arc")
target_link_libraries(viewer PRIVATE
    Qt6::Gui Qt6::Qml Qt6::Quick
    ${RENDERER_LIB}
    "-framework Metal" "-framework QuartzCore" "-framework Foundation" "-framework CoreGraphics" objc)
