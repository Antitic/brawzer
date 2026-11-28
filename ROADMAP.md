# Feuille de route

## 0.1 — à valider

- [ ] Compiler le pont C++ contre Ladybird en CI et corriger ce qui doit l'être (`crates/engine/bridge`).
- [ ] Vérifier sur de vraies pages : rendu, défilement, saisie, nouvelles fenêtres, bouclier.
- [ ] Vérifier les descriptions et adresses des serveurs dnsforge.de.

## Suite

Chaque point dépend parfois d'une fonction que Ladybird n'expose pas encore au processus de
l'interface ; c'est indiqué entre parenthèses.

- **Proton Pass** : préremplissage des formulaires et du code 2FA (lire et remplir les champs de
  la page depuis l'interface).
- **YouTube** : injecter le script avant les scripts de la page (scripts utilisateur au
  démarrage du document).
- **Conteneurs** : cookies séparés entre deux espaces persistants (un profil par espace).
- **Vue scindée** et **aperçu de lien** (Maj+clic).
- **Mise en veille des onglets** inactifs (Ladybird a un `TabDiscarder` à brancher).
- **Mode lecture** et **Picture-in-Picture** (Ladybird a un `PictureInPictureManager`).
- **Téléchargements** : gestionnaire avec reprise.
- **Mode sombre** : intensité réglable (seuils de `LocalNavigable`).
- **Anti-fingerprinting** : écran, polices, canvas.
- **Zappeur** : sélection d'un élément à la souris dans la page.
- **Raccourcis** modifiables depuis `about:settings`, mode Vim.
- **Favicons** et couleur dominante du site pour le liseré.
- **Flou réel** de l'arrière-plan (la sidebar est aujourd'hui un voile translucide sur la couleur du site, sans flou).
- **Boutons de fenêtre** dessinés par Brawzer (la fenêtre utilise ceux du système).
- **macOS**, puis **Windows**.
