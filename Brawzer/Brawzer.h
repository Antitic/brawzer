#pragma once
namespace Ladybird { class BrowserWindow; }
namespace Brawzer {
// Retourne true si Ctrl+T a été géré (barre fine : recherche Zen, pas d'onglet).
bool open_zen_search(Ladybird::BrowserWindow&);
// Couleur d'accent Brawzer.
constexpr unsigned accent_rgb = 0x7c5cff;
}
