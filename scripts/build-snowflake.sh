#!/usr/bin/env bash
# Compile le proxy Snowflake officiel du projet Tor (Go, binaire statique) dans dist/snowflake/.
# scripts/package.sh l'ajoute ensuite au paquet : Brawzer n'a besoin d'aucune installation en plus.
#
#   scripts/build-snowflake.sh [version]      (défaut : v2.15.4)
set -euo pipefail
VERSION="${1:-v2.15.4}"
OUT="$(cd "$(dirname "$0")/.." && pwd)/dist/snowflake"
mkdir -p "$OUT"
GOBIN="$OUT" CGO_ENABLED=0 go install -trimpath -ldflags "-s -w" \
    "gitlab.torproject.org/tpo/anti-censorship/pluggable-transports/snowflake/v2/proxy@$VERSION"
mv "$OUT/proxy" "$OUT/snowflake-proxy"
echo "Proxy Snowflake $VERSION dans $OUT/snowflake-proxy"

# Transports enfichables de Tor (ponts) : snowflake-client et lyrebird (obfs4, meek, webtunnel…).
GOBIN="$OUT/pt" CGO_ENABLED=0 go install -trimpath -ldflags "-s -w" \
    "gitlab.torproject.org/tpo/anti-censorship/pluggable-transports/snowflake/v2/client@$VERSION"
GOBIN="$OUT/pt" CGO_ENABLED=0 go install -trimpath -ldflags "-s -w" \
    "gitlab.torproject.org/tpo/anti-censorship/pluggable-transports/lyrebird/cmd/lyrebird@latest"
mv "$OUT/pt/client" "$OUT/snowflake-client"
mv "$OUT/pt/lyrebird" "$OUT/lyrebird"
rmdir "$OUT/pt"
