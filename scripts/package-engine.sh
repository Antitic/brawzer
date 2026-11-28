#!/usr/bin/env bash
# Archive le moteur installé (sans les en-têtes) pour la release « engine-… ».
#
#   scripts/package-engine.sh <préfixe Ladybird> <identifiant> <dossier de sortie>

set -euo pipefail

PREFIX="$(realpath "${1:?préfixe attendu}")"
ID="${2:?identifiant attendu}"
OUT="$(realpath -m "${3:?dossier de sortie attendu}")"
NAME="ladybird-engine-$ID-linux-$(uname -m)"

mkdir -p "$OUT"
tar -C "$PREFIX" --exclude=./include --exclude='./lib/cmake' --exclude='./share/Lagom/*.cmake' -czf "$OUT/$NAME.tar.gz" bin lib libexec share
ls -l "$OUT"
