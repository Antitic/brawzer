#!/usr/bin/env bash
# Compile Ladybird (preset Release, sans infos de débogage, comme la CI de Ladybird) avec le pont de Brawzer dans son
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

# Ladybird prend un sous-module git pour un « worktree » et en déduit de mauvais dossiers de
# build : on masque le fichier .git du sous-module pendant la compilation.
if [[ -f "$LADYBIRD/.git" ]]; then
    mv "$LADYBIRD/.git" "$LADYBIRD/.git.submodule"
    trap 'mv "$LADYBIRD/.git.submodule" "$LADYBIRD/.git"' EXIT
fi

cd "$LADYBIRD"
export LADYBIRD_SOURCE_DIR="$LADYBIRD"
PYBIN="$(python3 Meta/Utils/python_environment.py --print-bin | tr -d '\r')"

# 1. vcpkg (la commande `vcpkg` de ladybird.py, qui fonctionne aussi en root, comme dans la CI
#    de Ladybird). Les dépendances sont ensuite compilées par CMake à la configuration.
python3 Meta/ladybird.py vcpkg --preset Release

# 2. Configuration : preset Release, mais sans infos de débogage.
BUILD="$LADYBIRD/Build/release"
if [[ ! -f "$BUILD/build.ninja" ]]; then
    cmake --preset Release -S "$LADYBIRD" -B "$BUILD" \
        -DPython3_EXECUTABLE="$PYBIN/python" \
        -DCMAKE_C_COMPILER="$CC" \
        -DCMAKE_CXX_COMPILER="$CXX" \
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
