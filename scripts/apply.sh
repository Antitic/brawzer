#!/bin/sh
# Applique Brawzer sur Ladybird : remet le moteur à neuf, copie nos fichiers, pose les accroches.
set -e
R=$(cd "$(dirname "$0")/.." && pwd); L="${1:-$R/ladybird}"
git -C "$L" checkout -q -- .
rm -rf "$L/UI/Qt/Brawzer"
cp -r "$R/Brawzer" "$L/UI/Qt/Brawzer"
cp "$R/Brawzer/pages/newtab.html" "$L/Base/res/ladybird/about-pages/newtab.html"
python3 "$R/scripts/hooks.py" "$L"
