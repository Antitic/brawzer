#!/usr/bin/env bash
# Assemble le paquet de Brawzer pour une release : le moteur Ladybird installé, le pont et le
# binaire Brawzer, dans une archive brawzer-<version>-linux-<arch>.tar.gz, avec release.json,
# SHA256SUMS et, si MINISIGN_SECRET_KEY est défini, SHA256SUMS.minisig.
#
#   LADYBIRD_PREFIX=dist/ladybird [LADYBIRD_COMMIT=…] scripts/package.sh <version> [dossier de sortie]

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
# Le proxy Snowflake (scripts/build-snowflake.sh), s'il a été compilé.
SNOWFLAKE="${SNOWFLAKE_PROXY:-dist/snowflake/snowflake-proxy}"
if [[ -f "$SNOWFLAKE" ]]; then
    mkdir -p "$STAGE/libexec"
    install -m 755 "$SNOWFLAKE" "$STAGE/libexec/snowflake-proxy"
    for pt in snowflake-client lyrebird; do
        [[ -f "$(dirname "$SNOWFLAKE")/$pt" ]] && install -m 755 "$(dirname "$SNOWFLAKE")/$pt" "$STAGE/libexec/$pt"
    done
fi
rm -rf "$STAGE/include" "$STAGE/lib/cmake" "$STAGE"/share/Lagom/*.cmake "$STAGE/bin/js" "$STAGE/bin/wasm"

test -f "$STAGE/lib/libbrawzer_bridge.so" || { echo "libbrawzer_bridge.so absent de $PREFIX/lib : lance scripts/build-ladybird.sh" >&2; exit 1; }
install -Dm755 "$ROOT/target/release/brawzer" "$STAGE/bin/brawzer"
install -Dm644 "$ROOT/packaging/brawzer.desktop" "$STAGE/share/applications/brawzer.desktop"
install -Dm644 "$ROOT/assets/fonts/OFL.txt" "$STAGE/share/doc/brawzer/fonts-OFL.txt"
install -Dm644 "$ROOT/LICENSE" "$STAGE/share/doc/brawzer/LICENSE"

LADYBIRD_COMMIT="${LADYBIRD_COMMIT:-$(git -C "$ROOT/ladybird" rev-parse HEAD)}"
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
