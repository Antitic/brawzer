# Brawzer

Ladybird + overlay C++ (Qt). Ladybird reste intact en sous-module ; nos ajouts sont dans `Brawzer/` + `patches/` (crochets minimes).

- `scripts/apply.sh` : copie l'overlay, applique les patchs
- `scripts/build.sh` : apply + build (ccache)
- `scripts/bump.sh` : mise à jour de Ladybird, rollback si échec

Fait : barre fine (44 px), Ctrl+T = recherche Zen en mode fin, menu « Mettre à jour Brawzer… » (releases GitHub).
À faire : reskin (thème), shield, vie privée, Tor (Arti). Ancien code Rust : branche `rust-legacy`.
Non compilé pour l'instant (Qt 6.10 indisponible dans l'env de dev).
