#!/usr/bin/env bash
# Compile et installe le moteur Ladybird (sans son interface Qt) dans un préfixe, avec ses
# en-têtes, pour que Brawzer puisse s'y lier.
#
#   scripts/build-ladybird.sh [préfixe]      (défaut : dist/ladybird)
#
# Prérequis : ceux de Ladybird (ladybird/Documentation/BuildInstructionsLadybird.md), dont un
# compilateur C++23 récent (clang 22 ou gcc 16). Le premier passage télécharge et compile les
# dépendances vcpkg : compter une à plusieurs heures.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PREFIX="$(realpath -m "${1:-$ROOT/dist/ladybird}")"
BUILD="$ROOT/ladybird/Build/brawzer"

git -C "$ROOT" submodule update --init --depth 1 ladybird

cd "$ROOT/ladybird"
cmake --preset Release -B "$BUILD" \
    -DENABLE_GUI_TARGETS=OFF \
    -DENABLE_INSTALL_HEADERS=ON \
    -DLADYBIRD_BASELINE_CPU_TARGET=ON \
    -DCMAKE_INSTALL_PREFIX="$PREFIX" \
    ${CC:+-DCMAKE_C_COMPILER="$CC"} \
    ${CXX:+-DCMAKE_CXX_COMPILER="$CXX"}
cmake --build "$BUILD"
cmake --install "$BUILD" --strip

echo "Ladybird installé dans $PREFIX"
echo "Pour compiler Brawzer avec : LADYBIRD_PREFIX=$PREFIX cargo build --release --features ladybird"
