#!/bin/sh
# Build Brawzer = Ladybird + overlay. Nécessite Qt 6.10+ (CMAKE_PREFIX_PATH=/opt/qt/6.10.0/gcc_64), cmake 3.30+.
set -e
R=$(cd "$(dirname "$0")/.." && pwd)
"$R/scripts/apply.sh"
cd "$R/ladybird"
cmake --preset Release -DCMAKE_C_COMPILER_LAUNCHER=ccache -DCMAKE_CXX_COMPILER_LAUNCHER=ccache
cmake --build Build/release
