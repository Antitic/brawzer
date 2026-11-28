#!/usr/bin/env bash
# Télécharge et extrait le moteur Ladybird déjà compilé (release « engine-… » de ce dépôt).
#
#   GH_TOKEN=… scripts/fetch-engine.sh <tag> <dossier>
#
# Le dossier obtenu est un LADYBIRD_PREFIX utilisable par `cargo build --features ladybird`.

set -euo pipefail

TAG="${1:?tag attendu, par exemple engine-0123456789ab-89abcdef}"
DEST="$(realpath -m "${2:?dossier attendu}")"
REPO="${GITHUB_REPOSITORY:-Antitic/brawzer}"
AUTH=()
[[ -n "${GH_TOKEN:-}" ]] && AUTH=(-H "Authorization: Bearer $GH_TOKEN")

json="$(curl -fsSL "${AUTH[@]}" -H "Accept: application/vnd.github+json" "https://api.github.com/repos/$REPO/releases/tags/$TAG")" \
    || { echo "Release $TAG introuvable : lance d'abord le workflow « Moteur »." >&2; exit 1; }
url="$(printf '%s' "$json" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(next(a["url"] for a in d["assets"] if a["name"].endswith(".tar.gz")))')"

mkdir -p "$DEST"
curl -fsSL "${AUTH[@]}" -H "Accept: application/octet-stream" "$url" | tar -xz -C "$DEST"
test -f "$DEST/lib/libbrawzer_bridge.so" || { echo "$TAG ne contient pas libbrawzer_bridge.so" >&2; exit 1; }
echo "Moteur $TAG extrait dans $DEST"
