# Feuille de route

## 0.1 — à valider

- [x] Compiler le pont C++ contre Ladybird (fait, voir `scripts/build-ladybird.sh`).
- [ ] Vérifier sur de vraies pages : rendu, défilement, saisie, nouvelles fenêtres, bouclier.
- [ ] Vérifier les descriptions et adresses des serveurs dnsforge.de.

## Fait depuis 0.1

- Zappeur à la souris, mode lecture, Picture-in-Picture (scripts injectés, `pagejs.rs` ; PiP dépend de la prise en charge par Ladybird).
- Mise en veille des onglets inactifs (réglage `sleep_after_minutes`, la vue est fermée puis rouverte au retour).
- Anti-fingerprinting par script (écran, processeur, langues, bruit sur le canvas).
- Raccourcis modifiables depuis `about:settings`.

- Vue scindée (Ctrl+Maj+E) et aperçu de lien (Maj+clic : le lien s'ouvre dans le second panneau ; la page renvoie l'adresse par le titre du document).
- Gestionnaire de téléchargements avec reprise (Ctrl+Maj+J, ou `dl https://…` dans la barre d'adresse). Les téléchargements lancés depuis une page par Ladybird ne passent pas encore par lui.
- Luminosité réglable du mode sombre (filtre CSS injecté).
- Boutons de fenêtre dessinés par Brawzer (option, au redémarrage).

- Notification Proton Pass en haut à gauche : identifiants proposés au clic sur un formulaire, enregistrement d'un nouvel identifiant (commandes `pass-cli`, réglables). Les clés d'accès (passkeys/WebAuthn) ne sont pas gérées.
- Onglets de navigation privée (Ctrl+Maj+P), jamais restaurés.
- Page `about:snowflakes` : proxy Snowflake via `snowflake-proxy`.

- Tor intégré (Arti) : tout le navigateur par Tor (about:tor), ponts obfs4/meek/webtunnel/Snowflake au choix, bouton « nouveau circuit » visible seulement quand Tor est connecté. Pas encore testé contre le vrai réseau Tor (réseau bloqué dans l'environnement de développement).
- Historique de navigation (about:history), jamais alimenté par les onglets privés.
- Réglage « Pages about: » : liste de toutes les pages about: et noms personnalisés.

## Suite

Chaque point dépend parfois d'une fonction que Ladybird n'expose pas encore au processus de
l'interface ; c'est indiqué entre parenthèses.

- **Proton Pass** : préremplissage des formulaires et du code 2FA (lire et remplir les champs de
  la page depuis l'interface).
- **YouTube** : injecter le script avant les scripts de la page (scripts utilisateur au
  démarrage du document).
- **Conteneurs** : cookies séparés entre deux espaces persistants (un profil par espace).
- **Anti-fingerprinting** strict au démarrage du document (aujourd'hui : script injecté après le chargement).
- **Mode Vim** pour les raccourcis.
- **Favicons** et couleur dominante du site pour le liseré.
- **Flou réel** de l'arrière-plan (la sidebar est aujourd'hui un voile translucide sur la couleur du site, sans flou).
- **macOS**, puis **Windows**.
