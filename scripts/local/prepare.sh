#!/usr/bin/env bash
# Prépare vcpkg et les correctifs pour compiler Ladybird sans accès aux archives GitHub.
# À lancer une fois, en tant qu'utilisateur normal (Ladybird refuse de se compiler en root), après
#   sudo apt install clang-20 g++-14 ninja-build nasm … libfmt-dev libcurl4-openssl-dev ; pip install cmake
# L'outil vcpkg est compilé depuis ses sources : fmt ≥ 11 et CMakeRC sont pris par git.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LB="$ROOT/ladybird"
WORK="${WORK:-$ROOT/.local-build}"
BASELINE="$(python3 -c "import json;print(json.load(open('$LB/vcpkg.json'))['builtin-baseline'])")"
mkdir -p "$WORK"

clone() { [[ -d "$2" ]] || git clone -q --depth 1 --branch "$3" "$1" "$2"; }

# 1. Dépendances de l'outil vcpkg.
clone https://github.com/fmtlib/fmt.git "$WORK/fmt" 11.1.4
cmake -S "$WORK/fmt" -B "$WORK/fmt/b" -G Ninja -DCMAKE_BUILD_TYPE=Release -DFMT_TEST=OFF -DFMT_DOC=OFF \
    -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DCMAKE_INSTALL_PREFIX="$WORK/fmt-inst" >/dev/null
cmake --build "$WORK/fmt/b" >/dev/null && cmake --install "$WORK/fmt/b" >/dev/null
clone https://github.com/vector-of-bool/cmrc.git "$WORK/cmrc" 2.0.1

# 2. L'outil vcpkg, à la version attendue par le dépôt vcpkg.
TAG="$(git ls-remote --tags https://github.com/microsoft/vcpkg-tool.git >/dev/null; echo 2026-10-29)"
clone https://github.com/microsoft/vcpkg-tool.git "$WORK/vcpkg-tool" "$TAG"
(cd "$WORK/cmrc" && git apply "$WORK/vcpkg-tool/cmake/CMakeRC_cmake_4.patch" 2>/dev/null || true)
mkdir -p "$WORK/cmrc-inst/share/cmakerc"
cp "$WORK/cmrc/CMakeRC.cmake" "$WORK/cmrc-inst/share/cmakerc/"
echo 'include("${CMAKE_CURRENT_LIST_DIR}/CMakeRC.cmake")' > "$WORK/cmrc-inst/share/cmakerc/CMakeRCConfig.cmake"
cmake -S "$WORK/vcpkg-tool" -B "$WORK/vcpkg-tool/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DVCPKG_DEPENDENCY_EXTERNAL_FMT=ON -DCMAKE_PREFIX_PATH="$WORK/fmt-inst" -DVCPKG_DEPENDENCY_CMAKERC=ON \
    -DCMakeRC_DIR="$WORK/cmrc-inst/share/cmakerc" -DVCPKG_LIBCURL_DLSYM=OFF -DVCPKG_BUILD_TLS12_DOWNLOADER=OFF >/dev/null
cmake --build "$WORK/vcpkg-tool/build" --target vcpkg >/dev/null

# 3. Le dépôt vcpkg (historique complet : vcpkg relit les anciennes versions des ports).
VCPKG="$LB/Build/vcpkg-release"
if [[ ! -d "$VCPKG/.git" ]]; then
    mkdir -p "$LB/Build" && git init -q "$VCPKG" && git -C "$VCPKG" remote add origin https://github.com/microsoft/vcpkg.git
    git -C "$VCPKG" fetch -q origin master && git -C "$VCPKG" checkout -q "$BASELINE"
fi
cp "$WORK/vcpkg-tool/build/vcpkg" "$VCPKG/vcpkg"

# 4. Correctifs.
cp "$ROOT/scripts/local/vcpkg_from_github.cmake" "$VCPKG/scripts/cmake/vcpkg_from_github.cmake"
OV="$LB/Meta/CMake/vcpkg/overlay-ports"
cp "$ROOT/scripts/local/overlay/llvm-libc/portfile.cmake" "$OV/llvm-libc/portfile.cmake"
sed -i 's#https://github.com/WebKit/WebKit/raw/#https://raw.githubusercontent.com/WebKit/WebKit/#' "$OV/angle/portfile.cmake"
rm -rf "$OV/vcpkg-tool-meson" && mkdir -p "$OV/vcpkg-tool-meson"
git -C "$VCPKG" archive 86a0d388e3e72719eadc392e359ee80f2f8d8a16 | tar -x -C "$OV/vcpkg-tool-meson"
cp "$ROOT/scripts/local/overlay/vcpkg-tool-meson/vcpkg-port-config.cmake" "$OV/vcpkg-tool-meson/vcpkg-port-config.cmake"
echo "Prêt. Ensuite : (cd ladybird && mv .git .git.submodule) puis python3 Meta/ladybird.py deps --preset Release --cc clang-20 --cxx clang++-20"
