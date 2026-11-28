# Compiler Ladybird dans un environnement aux téléchargements restreints

Ces fichiers servent quand les archives GitHub (`/archive/…tar.gz`) sont bloquées mais que `git clone`
des dépôts publics fonctionne (cas de l'environnement de développement de Brawzer).

- `vcpkg_from_github.cmake` : remplace le script du même nom dans le dépôt vcpkg. Il récupère les
  sources par `git fetch` et fabrique l'archive attendue (le contrôle SHA512 de l'archive est sauté).
- `overlay/llvm-libc/portfile.cmake` : même idée pour llvm-libc (seul `libc/` est archivé).
- `overlay/vcpkg-tool-meson/vcpkg-port-config.cmake` : prend Meson 1.9.0 sur PyPI. Le reste du port est
  l'arbre git `86a0d388e3e72719eadc392e359ee80f2f8d8a16` du dépôt vcpkg.
- `prepare.sh` : enchaîne tout (outil vcpkg, historique complet de vcpkg, correctifs).

Hôtes à autoriser : github.com, raw.githubusercontent.com, objects/release-assets.githubusercontent.com,
chromium/android/skia.googlesource.com, chrome-infra-packages.appspot.com, gitlab.com,
gitlab.freedesktop.org, sqlite.org, thrysoee.dk, ftp.gnu.org, sourceware.org, cfhcable.dl.sourceforge.net,
phoenixnap.dl.sourceforge.net, files.pythonhosted.org (PyPI).
