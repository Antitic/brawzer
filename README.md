# Brawzer

Ladybird + overlay C++ (Qt). Ladybird reste intact en sous-module ; nos ajouts sont dans `Brawzer/` + `patches/` (crochets minimes).

- `scripts/apply.sh` : copie l'overlay, applique les patchs
- `scripts/build.sh` : apply + build (ccache)
- `scripts/bump.sh` : mise à jour de Ladybird, rollback si échec

Fait : barre latérale fine (44 px) ; en mode fin, Ctrl+T ouvre une recherche Zen sans créer d'onglet.
À faire : reskin (thème), shield, vie privée, Tor (Arti). Ancien code Rust : branche `rust-legacy`.
Non compilé pour l'instant (Qt 6.10 indisponible dans l'env de dev).
