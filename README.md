# brawzer

Ladybird reste intact dans `ladybird/` (sous-module). Tout ce qui est à nous tient dans `Brawzer/` et `scripts/hooks.py`.

- `Brawzer/Search.cpp` : barre flottante de Cmd+T
- `Brawzer/Eye.cpp` : l'œil, ouvert sans Tor, fermé avec (clic droit : bridges)
- `Brawzer/Tor.cpp` : lance et surveille le programme Tor officiel
- `Brawzer/pages/newtab.html` : pluie Matrix de l'onglet vide
- `scripts/hooks.py` : accroches dans le code de Ladybird, une ligne visée à la fois
- `scripts/apply.sh [dossier]` : pose le tout sur une copie de Ladybird

Mettre le moteur à jour revient à reposer ces fichiers sur la version suivante. Si une accroche ne trouve plus sa
ligne, la compilation s'arrête en disant laquelle, et la version déjà installée continue de marcher.
