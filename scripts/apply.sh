#!/bin/sh
# Applique Brawzer sur Ladybird : remet le moteur à neuf, copie nos fichiers, pose les accroches.
set -e
R=$(cd "$(dirname "$0")/.." && pwd); L="${1:-$R/ladybird}"
git -C "$L" checkout -q -- .
rm -rf "$L/UI/Qt/Brawzer"
cp -r "$R/Brawzer" "$L/UI/Qt/Brawzer"
cp "$R/Brawzer/pages/newtab.html" "$L/Base/res/ladybird/about-pages/newtab.html"
python3 "$R/scripts/hooks.py" "$L"

# Paquets que Ladybird demande en plus sur la machine Linux de GitHub.
if [ "${GITHUB_ACTIONS:-}" = true ] && [ "$(uname)" = Linux ]; then
    sudo apt-get install -y -q libpipewire-0.3-dev libglib2.0-dev libdbus-1-dev glslang-tools
fi
