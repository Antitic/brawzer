# Brawzer

Navigateur web pour Linux, écrit en Rust, qui utilise le moteur de rendu
[Ladybird](https://ladybird.org). Bloque les pubs (YouTube compris) et les trackers, force le
mode sombre sur les sites qui n'en ont pas, et se met à jour, moteur compris, depuis ses réglages.

> **État : première version, à tester.** L'interface, les réglages, le bouclier, la vie privée
> et le système de mise à jour sont écrits et testés. Le pont C++ vers Ladybird est écrit mais
> n'a **pas encore été compilé** : Ladybird demande un compilateur plus récent que celui de
> l'environnement de développement. La CI de release est la première à le compiler (voir plus bas).

![Réglages (thème sombre)](design/screenshots/reglages-sombre.png)

![Recherche Ctrl+T](design/screenshots/recherche-sombre.png)

![Sidebar, thème clair, fenêtre teintée par le site](design/screenshots/sidebar-clair.png)

![Bouclier](design/screenshots/bouclier-clair.png)

![Onglets en haut](design/screenshots/onglets-en-haut-clair.png)

Maquette interactive du design : [design/apple/maquette.html](design/apple/maquette.html).

## Fonctionnalités

| | État |
|---|---|
| Onglets en haut (deux lignes fines) ou en sidebar (largeur réglable à la souris ou dans les réglages) | ✅ |
| Recherche Ctrl+T façon Zen, avec raccourcis `!yt`, `!w`, `!gh`… | ✅ |
| Espaces d'onglets colorés ; espace éphémère (sans cookies persistants) | ✅ |
| Panneaux épinglés dans la sidebar, mode zen, restauration de session | ✅ |
| `about:settings` façon Réglages Système : liste à gauche, groupes arrondis, interrupteurs, curseurs et sélecteurs | ✅ |
| Thème clair, sombre ou celui du système ; la fenêtre prend la teinte du site ouvert | ✅ |
| Bouclier : 14 listes (EasyList, EasyPrivacy, uBlock Origin, AdGuard, Liste FR, bandeaux cookies…) | ✅ |
| Pubs YouTube : script qui retire les pubs des réponses du lecteur et saute celles qui passent | ✅ |
| Bouclier par site, statistiques par page et tableau de bord, zappeur (sélecteur CSS) | ✅ |
| Mode sombre forcé (algorithme de Ladybird) : jamais / si absent / toujours, et par site | ✅ |
| HTTPS uniquement, nettoyage des URL, anti-fingerprinting (identité de navigateur commune) | ✅ |
| DNS chiffré (DNS over TLS) avec les 3 serveurs dnsforge.de par défaut | ✅ |
| Mise à jour de Brawzer **et de Ladybird** depuis `about:settings`, vérifiée (SHA-256, minisign) | ✅ |
| Proton Pass : préremplissage | ⏳ voir [ROADMAP.md](ROADMAP.md) |
| Vue scindée, aperçu de lien, mode lecture, Picture-in-Picture, téléchargements | ⏳ voir [ROADMAP.md](ROADMAP.md) |

## Architecture

```
crates/
  brawzer/    l'application : interface iced, onglets, espaces, about:settings
  engine/     pilotage du moteur : trait Engine, moteur factice, et pont C++ vers Ladybird (bridge/)
  shield/     listes de filtres, cache, moteur adblock (crate de Brave), script YouTube
  privacy/    nettoyage des URL, HTTPS, DNS chiffré, anti-fingerprinting
  settings/   réglages, stockés dans ~/.config/brawzer/settings.toml
  updater/    mises à jour depuis les releases GitHub
ladybird/     le moteur, en sous-module git, épinglé sur un commit
```

Ladybird tourne sur son propre fil. Chaque onglet est une vue Ladybird sans fenêtre : le pont
(`crates/engine/bridge/brawzer_bridge.cpp`) copie ses images en mémoire et les passe à Rust, qui
les dessine dans l'interface, et lui renvoie la souris et le clavier. Le blocage réseau et le
mode sombre sont faits par Ladybird lui-même, que Brawzer configure (listes, DNS, User-Agent).

## Compiler

### L'interface seule (moteur factice)

Pour travailler sur l'interface sans compiler Ladybird. Les pages ne sont pas dessinées.

```bash
cargo run -p brawzer
```

Dépendances système : `libxkbcommon-dev`, `libwayland-dev`.

### Avec Ladybird

1. Installer les prérequis de Ladybird :
   [ladybird/Documentation/BuildInstructionsLadybird.md](ladybird/Documentation/BuildInstructionsLadybird.md)
   (clang 22 ou gcc 16, CMake 3.30+, nasm…). Qt n'est pas nécessaire.
2. Compiler et installer le moteur avec le pont (plusieurs heures la première fois) :

```bash
CC=clang CXX=clang++ scripts/build-ladybird.sh dist/ladybird
```

3. Compiler Brawzer :

```bash
LADYBIRD_PREFIX=$PWD/dist/ladybird cargo build --release --features ladybird
```

4. Assembler le paquet (Ladybird + Brawzer dans un même dossier) :

```bash
LADYBIRD_PREFIX=$PWD/dist/ladybird scripts/package.sh 0.1.0
```

## Mises à jour

La CI (`.github/workflows/release.yml`) compile Ladybird et Brawzer ensemble et publie une release
GitHub : à chaque tag `vX.Y.Z` (Ladybird épinglé), et chaque nuit avec le Ladybird le plus récent
(canal « Nightly »). Dans `about:settings` → Mises à jour, Brawzer télécharge le paquet, vérifie
son empreinte SHA-256 et sa signature minisign, l'installe dans `~/.local/share/brawzer/versions/`
et bascule dessus au redémarrage. L'ancienne version reste installée.

Pour signer les releases : créer une paire de clés minisign, mettre la clé secrète dans le secret
`MINISIGN_SECRET_KEY` du dépôt et la clé publique dans la variable `MINISIGN_PUBLIC_KEY`. Les
versions compilées avec une clé publique refusent toute release non signée.

## Limites connues

- Ladybird est encore en alpha : certains sites s'affichent mal, quel que soit Brawzer.
- Le script YouTube agit après le début du chargement de la page : la toute première pub d'une
  page ouverte directement peut passer, puis être sautée. Les navigations suivantes sur YouTube
  sont nettoyées.
- Le nettoyage des URL et le passage en HTTPS s'appliquent aux adresses tapées ou ouvertes dans
  Brawzer, pas aux liens suivis à l'intérieur des pages.
- Deux espaces persistants partagent encore leurs cookies ; seul un espace éphémère est isolé.
- Les descriptions des serveurs dnsforge.de sont à revérifier sur leur site.

## Licence

BSD 2 clauses, comme Ladybird. Polices IBM Plex sous licence SIL OFL (`assets/fonts/OFL.txt`).
