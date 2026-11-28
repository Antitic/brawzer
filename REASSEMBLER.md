# Brawzer 0.1.0 (Linux x86_64)

GitHub limite les fichiers à 100 Mo : l'archive est découpée en plusieurs parties.

```bash
cat brawzer-0.1.0-linux-x86_64.tar.gz.part* > brawzer-0.1.0-linux-x86_64.tar.gz
sha256sum -c SHA256SUMS --ignore-missing
tar xzf brawzer-0.1.0-linux-x86_64.tar.gz
```

Puis lancer `bin/brawzer` depuis le dossier extrait. Paquet non signé, compilé sur Ubuntu 24.04 (clang 20).
