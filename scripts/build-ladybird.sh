#!/usr/bin/env bash
# Compile Ladybird (preset Release, sans infos de débogage) avec le pont de Brawzer dans son
# arbre de build, puis installe le tout dans un préfixe.
#
#   CC=clang CXX=clang++ scripts/build-ladybird.sh [préfixe]      (défaut : dist/ladybird)
#
# Prérequis : ceux de Ladybird (ladybird/Documentation/BuildInstructionsLadybird.md) : clang 22
# ou gcc 16, CMake 3.30+, Qt 6.10+… Le premier passage compile les dépendances vcpkg : compter
# plusieurs heures. Les suivants réutilisent ladybird/Build/caches et ccache.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PREFIX="$(realpath -m "${1:-$ROOT/dist/ladybird}")"
LADYBIRD="$ROOT/ladybird"
CC="${CC:-clang}"
CXX="${CXX:-clang++}"

git -C "$ROOT" submodule update --init --depth 1 ladybird

# Le pont est ajouté à l'arbre de build de Ladybird, seulement quand BRAWZER_BRIDGE_DIR est défini.
MARKER="# Brawzer : pont Rust"
if ! grep -qF "$MARKER" "$LADYBIRD/CMakeLists.txt"; then
    cat >> "$LADYBIRD/CMakeLists.txt" <<'CMAKE'

# Brawzer : pont Rust ↔ Ladybird (ajouté par scripts/build-ladybird.sh de Brawzer)
if (DEFINED ENV{BRAWZER_BRIDGE_DIR})
    add_subdirectory("$ENV{BRAWZER_BRIDGE_DIR}" "${CMAKE_BINARY_DIR}/brawzer_bridge")
endif()
CMAKE
fi
export BRAWZER_BRIDGE_DIR="$ROOT/crates/engine/bridge"

cd "$LADYBIRD"
export LADYBIRD_SOURCE_DIR="$LADYBIRD"
PYTHON=python3
if bin="$(python3 Meta/Utils/python_environment.py --print-bin 2>/dev/null)" && [[ -x "$bin/python3" ]]; then
    PYTHON="$bin/python3"
fi

# 1. Dépendances vcpkg (comme `ladybird.py build`, mais sans configurer : on le fait nous-mêmes).
"$PYTHON" Meta/ladybird.py deps --preset Release --cc "$CC" --cxx "$CXX"

# 2. Configuration : les mêmes options que ladybird.py, sans infos de débogage ni tests.
case "$(uname -m)" in
    x86_64) TRIPLET=x64-linux-dynamic ;;
    aarch64) TRIPLET=arm64-linux-dynamic ;;
    *) echo "architecture non prise en charge : $(uname -m)" >&2; exit 1 ;;
esac
BUILD="$LADYBIRD/Build/release"
if [[ ! -f "$BUILD/build.ninja" ]]; then
    cmake --preset Release -S "$LADYBIRD" -B "$BUILD" \
        -DCMAKE_C_COMPILER="$CC" \
        -DCMAKE_CXX_COMPILER="$CXX" \
        -DVCPKG_MANIFEST_INSTALL=OFF \
        -DVCPKG_TARGET_TRIPLET="$TRIPLET" \
        -DVCPKG_HOST_TRIPLET="$TRIPLET" \
        -DCMAKE_BUILD_TYPE=Release \
        -DLADYBIRD_BASELINE_CPU_TARGET=ON \
        -DBUILD_TESTING=OFF
fi

# 3. Compilation et installation.
cmake --build "$BUILD"
cmake --install "$BUILD" --prefix "$PREFIX" --strip

test -f "$PREFIX/lib/libbrawzer_bridge.so" || { echo "libbrawzer_bridge.so absent de $PREFIX/lib" >&2; exit 1; }
echo "Ladybird et le pont installés dans $PREFIX"
echo "Pour compiler Brawzer : LADYBIRD_PREFIX=$PREFIX cargo build --release --features ladybird"
