#!/bin/sh
# Applique Brawzer sur Ladybird : copie l'overlay + applique les patchs.
set -e
R=$(cd "$(dirname "$0")/.." && pwd); L="$R/ladybird"
git -C "$L" checkout -q -- . ; git -C "$L" clean -fdq UI/Qt/Brawzer
cp -r "$R/Brawzer" "$L/UI/Qt/Brawzer"
for p in "$R"/patches/*.patch; do git -C "$L" apply "$p" && echo "ok $p"; done
