#!/usr/bin/env bash
# Assemble le paquet de Brawzer pour une release : le moteur Ladybird installé, le pont et le
# binaire Brawzer, dans une archive brawzer-<version>-linux-<arch>.tar.gz, avec release.json,
# SHA256SUMS et, si MINISIGN_SECRET_KEY est défini, SHA256SUMS.minisig.
#
#   LADYBIRD_PREFIX=dist/ladybird scripts/package.sh <version> [dossier de sortie]

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${1:?version attendue, par exemple 0.1.0}"
OUT="$(realpath -m "${2:-$ROOT/dist/release}")"
PREFIX="$(realpath "${LADYBIRD_PREFIX:?LADYBIRD_PREFIX attendu}")"
ARCH="$(uname -m)"
NAME="brawzer-$VERSION-linux-$ARCH"
STAGE="$OUT/$NAME"

rm -rf "$STAGE"
mkdir -p "$STAGE"
# Le moteur : bin/, lib/, libexec/ (processus WebContent, RequestServer…) et share/Lagom (ressources).
cp -a "$PREFIX/bin" "$PREFIX/lib" "$PREFIX/libexec" "$PREFIX/share" "$STAGE/" 2>/dev/null || true
rm -rf "$STAGE/include" "$STAGE/share/Lagom/cmake" "$STAGE/lib/cmake"

BRIDGE="$(find "$ROOT/target/release/build" -name 'libbrawzer_bridge.so' -path '*/out/lib/*' | head -1)"
[[ -n "$BRIDGE" ]] || { echo "libbrawzer_bridge.so introuvable : compile d'abord avec --features ladybird" >&2; exit 1; }
install -Dm755 "$BRIDGE" "$STAGE/lib/libbrawzer_bridge.so"
install -Dm755 "$ROOT/target/release/brawzer" "$STAGE/bin/brawzer"
install -Dm644 "$ROOT/packaging/brawzer.desktop" "$STAGE/share/applications/brawzer.desktop"
install -Dm644 "$ROOT/assets/fonts/OFL.txt" "$STAGE/share/doc/brawzer/fonts-OFL.txt"
install -Dm644 "$ROOT/LICENSE" "$STAGE/share/doc/brawzer/LICENSE"

LADYBIRD_COMMIT="$(git -C "$ROOT/ladybird" rev-parse HEAD)"
cat > "$OUT/release.json" <<JSON
{"version": "$VERSION", "ladybird_commit": "$LADYBIRD_COMMIT", "date": "$(date -u +%Y-%m-%d)"}
JSON

tar -C "$STAGE" -czf "$OUT/$NAME.tar.gz" .
rm -rf "$STAGE"
(cd "$OUT" && sha256sum "$NAME.tar.gz" release.json > SHA256SUMS)

if [[ -n "${MINISIGN_SECRET_KEY:-}" ]]; then
    KEYFILE="$(mktemp)"
    trap 'rm -f "$KEYFILE"' EXIT
    printf '%s\n' "$MINISIGN_SECRET_KEY" > "$KEYFILE"
    minisign -S -s "$KEYFILE" -m "$OUT/SHA256SUMS" -x "$OUT/SHA256SUMS.minisig" < /dev/null
fi

echo "Paquet prêt dans $OUT"
ls -l "$OUT"
