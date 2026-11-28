#!/usr/bin/env bash
# Compile Ladybird (preset Release, sans son interface Qt) avec le pont de Brawzer, puis installe le tout
# dans un préfixe : processus auxiliaires dans libexec/, bibliothèques dans lib/, ressources dans share/Lagom/.
#
#   CC=clang-20 CXX=clang++-20 scripts/build-ladybird.sh [préfixe]      (défaut : dist/ladybird)
#
# À lancer en utilisateur normal (Ladybird refuse de se compiler en root). Prérequis : clang 19+ ou gcc 14+,
# CMake 3.30+, ninja, nasm, Rust (rust-toolchain.toml de Ladybird), et les paquets de
# ladybird/Documentation/BuildInstructionsLadybird.md (Qt n'est pas nécessaire). Dans un environnement où
# les archives GitHub sont bloquées, lancer d'abord scripts/local/prepare.sh.
# Durée mesurée sur 4 cœurs : environ 40 minutes pour les dépendances, 1 heure pour Ladybird.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PREFIX="$(realpath -m "${1:-$ROOT/dist/ladybird}")"
LADYBIRD="$ROOT/ladybird"
CC="${CC:-clang-20}"
CXX="${CXX:-clang++-20}"

[[ "$(id -u)" != 0 ]] || { echo "Ladybird refuse de se compiler en root : lance ce script avec un autre utilisateur." >&2; exit 1; }

git -C "$ROOT" submodule update --init --depth 1 ladybird

# Option BRAWZER_NO_UI et branchement du pont dans l'arbre de build de Ladybird.
python3 "$ROOT/scripts/local/patch-ladybird.py" "$LADYBIRD"
if ! grep -qF "Brawzer : pont Rust" "$LADYBIRD/CMakeLists.txt"; then
    cat >> "$LADYBIRD/CMakeLists.txt" <<'CMAKE'

# Brawzer : pont Rust ↔ Ladybird (ajouté par scripts/build-ladybird.sh de Brawzer)
if (DEFINED ENV{BRAWZER_BRIDGE_DIR})
    add_subdirectory("$ENV{BRAWZER_BRIDGE_DIR}" "${CMAKE_BINARY_DIR}/brawzer_bridge")
endif()
CMAKE
fi
export BRAWZER_BRIDGE_DIR="$ROOT/crates/engine/bridge"
export LADYBIRD_SOURCE_DIR="$LADYBIRD"

# Ladybird prend un sous-module git pour un « worktree » et en déduit de mauvais dossiers de build :
# on masque le fichier .git du sous-module pendant la compilation.
if [[ -f "$LADYBIRD/.git" ]]; then
    mv "$LADYBIRD/.git" "$LADYBIRD/.git.submodule"
    trap 'mv "$LADYBIRD/.git.submodule" "$LADYBIRD/.git"' EXIT
fi

cd "$LADYBIRD"
PYBIN="$(python3 Meta/Utils/python_environment.py --print-bin | tr -d '\r')"
export VCPKG_FORCE_SYSTEM_BINARIES=1

# 1. Dépendances (vcpkg), dans Build/release/vcpkg_installed.
python3 Meta/ladybird.py deps --preset Release --cc "$CC" --cxx "$CXX"

# 2. Configuration.
BUILD="$LADYBIRD/Build/release"
if [[ ! -f "$BUILD/build.ninja" ]]; then
    cmake --preset Release -S "$LADYBIRD" -B "$BUILD" \
        -DVCPKG_MANIFEST_INSTALL=OFF -DVCPKG_TARGET_TRIPLET=x64-linux-dynamic -DVCPKG_HOST_TRIPLET=x64-linux-dynamic \
        -DCMAKE_C_COMPILER="$CC" -DCMAKE_CXX_COMPILER="$CXX" -DCMAKE_BUILD_TYPE=Release \
        -DLADYBIRD_BASELINE_CPU_TARGET=ON -DBUILD_TESTING=OFF -DBRAWZER_NO_UI=ON \
        -DPython3_EXECUTABLE="$PYBIN/python"
fi

# 3. Compilation et installation.
cmake --build "$BUILD"
cmake --install "$BUILD" --prefix "$PREFIX" --strip

test -f "$PREFIX/lib/libbrawzer_bridge.so" || { echo "libbrawzer_bridge.so absent de $PREFIX/lib" >&2; exit 1; }
echo "Ladybird et le pont installés dans $PREFIX"
echo "Pour compiler Brawzer : LADYBIRD_PREFIX=$PREFIX cargo build --release --features ladybird"
