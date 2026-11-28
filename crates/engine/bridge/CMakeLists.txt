# Pont Brawzer ↔ Ladybird.
#
# Se compile contre une installation de Ladybird (cmake --install) :
#   cmake -B build -G Ninja -DCMAKE_PREFIX_PATH=<préfixe Ladybird>
# Le préfixe doit contenir share/Lagom/LagomConfig.cmake (ENABLE_INSTALL_HEADERS=ON).

cmake_minimum_required(VERSION 3.30)
project(brawzer_bridge LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

find_package(Lagom REQUIRED)

add_library(brawzer_bridge SHARED brawzer_bridge.cpp)
target_link_libraries(brawzer_bridge PRIVATE Lagom::LibWebView Lagom::LibWeb Lagom::LibCore Lagom::LibGfx Lagom::LibURL Lagom::LibMain)
# Les bibliothèques de Ladybird sont installées à côté, dans <préfixe>/lib.
set_target_properties(brawzer_bridge PROPERTIES INSTALL_RPATH "$ORIGIN" BUILD_WITH_INSTALL_RPATH OFF)

install(TARGETS brawzer_bridge LIBRARY DESTINATION lib)
