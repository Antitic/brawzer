#!/bin/sh
# Passe Ladybird à la dernière version ; si les patchs ne s'appliquent plus ou le build échoue, revient en arrière.
set -e
R=$(cd "$(dirname "$0")/.." && pwd); L="$R/ladybird"; OLD=$(git -C "$L" rev-parse HEAD)
git -C "$L" fetch -q origin master && git -C "$L" checkout -q FETCH_HEAD
if "$R/scripts/build.sh"; then git -C "$R" add ladybird && echo "ok: $(git -C "$L" rev-parse --short HEAD)"
else git -C "$L" checkout -q "$OLD"; echo "échec, retour à $OLD"; exit 1; fi
