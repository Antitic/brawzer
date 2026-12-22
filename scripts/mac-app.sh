#!/bin/sh
# mac-app.sh <Ladybird.app> <dossier de sortie> <version> : ajoute Tor, renomme, signe, essaie et emballe.
set -eu
OUT=$2; VERSION=$3; APP="$OUT/image/brawzer.app"
mkdir -p "$OUT/image" && ditto "$1" "$APP"

# Tor officiel, dont la signature du projet Tor est vérifiée.
SITE=https://dist.torproject.org/torbrowser
TOR=$(curl -fsS "$SITE/" | grep -oE 'href="[0-9]+\.[0-9.]+/"' | tr -d 'href="/' | sort -V | tail -1)
FILE="tor-expert-bundle-macos-aarch64-$TOR.tar.gz"
W=$(mktemp -d)
curl -fsS -o "$W/$FILE" "$SITE/$TOR/$FILE"
curl -fsS -o "$W/$FILE.asc" "$SITE/$TOR/$FILE.asc"
command -v gpg >/dev/null || brew install gnupg
export GNUPGHOME="$W/gpg"; mkdir -m 700 "$GNUPGHOME"
curl -fsS "https://keys.openpgp.org/vks/v1/by-fingerprint/EF6E286DDA85EA2A4BA7DE684E2C6E8793298290" | gpg --quiet --import
gpg --status-fd 1 --verify "$W/$FILE.asc" "$W/$FILE" | grep -q "VALIDSIG.*EF6E286DDA85EA2A4BA7DE684E2C6E8793298290"
mkdir -p "$APP/Contents/Resources/tor" && tar -xzf "$W/$FILE" -C "$APP/Contents/Resources/tor"
rm -rf "$APP/Contents/Resources/tor/docs"

plutil -replace CFBundleName -string brawzer "$APP/Contents/Info.plist"
plutil -replace CFBundleDisplayName -string brawzer "$APP/Contents/Info.plist"

# De l'intérieur vers l'extérieur. Sans compte développeur Apple, la signature est locale (« ad hoc »).
find "$APP/Contents" -type f \( -perm -100 -o -name '*.dylib' \) | while read -r f; do
    case "$f" in */Frameworks/*) continue ;; esac
    file -b "$f" | grep -q Mach-O || continue
    codesign -f -s - --preserve-metadata=entitlements,flags "$f"
done
codesign -f -s - --preserve-metadata=entitlements,flags "$APP"
codesign --verify --deep --strict "$APP"

"$APP/Contents/Resources/tor/tor/tor" --version | head -1
"$APP/Contents/MacOS/ladybird" --version

ln -s /Applications "$OUT/image/Applications"
hdiutil create -quiet -volname brawzer -srcfolder "$OUT/image" -format ULFO "$OUT/brawzer-$VERSION-macOS-arm64.dmg"
