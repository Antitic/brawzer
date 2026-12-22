#!/bin/sh
# mac-publier.sh <dossier des paquets> <version> : publie le .dmg, puis l'annonce aux brawzer déjà installés.
set -eu
DIR=$1; VERSION=$2; NAME="brawzer-$VERSION-macOS-arm64.dmg"
BASE="https://github.com/$GITHUB_REPOSITORY/releases/download"
W=$(mktemp -d); mkdir "$W/envoi" "$W/sparkle" && cp "$DIR/$NAME" "$W/envoi/"

curl -fsSL https://github.com/sparkle-project/Sparkle/releases/download/2.10.1/Sparkle-2.10.1.tar.xz | tar -xJ -C "$W/sparkle"
printf '%s' "$SPARKLE_KEY" | "$W/sparkle/bin/generate_appcast" --ed-key-file - --maximum-deltas 0 \
    --download-url-prefix "$BASE/$VERSION/" "$W/envoi"
grep -q 'sparkle:edSignature' "$W/envoi/appcast.xml"

python3 - "$VERSION" "$NAME" "$DIR/image/brawzer.app/Contents/Info.plist" > "$W/envoi/releases.json" <<'PY'
import json, plistlib, sys
version, name, plist = sys.argv[1:]
minimum = plistlib.load(open(plist, "rb"))["LSMinimumSystemVersion"]
json.dump({"releases": [{"version": version, "downloads": [
    {"name": name, "platform": "macOS", "architecture": "arm64", "minimum_macos_version": minimum}]}]}, sys.stdout, indent=1)
PY

gh release create "$VERSION" "$DIR/$NAME" -R "$GITHUB_REPOSITORY" --target "$GITHUB_SHA" --latest \
    --title "brawzer $VERSION" --notes "Mac Apple Silicon. Moteur : Ladybird ${VERSION%.*}."

# L'annonce part en dernier : personne ne se voit proposer un fichier absent.
cd "$W" && git init -q annonce && cd annonce && cp ../envoi/appcast.xml ../envoi/releases.json .
git add -A && git -c user.name=brawzer -c user.email=brawzer@users.noreply.github.com commit -qm "$VERSION"
git push -qf "https://x-access-token:$GH_TOKEN@github.com/$GITHUB_REPOSITORY" HEAD:refs/heads/mises-a-jour
