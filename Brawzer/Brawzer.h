#pragma once

#include <UI/Qt/BrowserWindow.h>

class QWidget;

namespace Brawzer {

// Ouvre la barre de recherche flottante au lieu d'un onglet vide. Faux pour une fenêtre qui n'a pas encore d'onglet.
bool open_search(Ladybird::BrowserWindow&, Ladybird::BrowserWindow::TabLocation);

// L'œil de la fenêtre, créé au premier appel : ouvert sans Tor, fermé avec.
QWidget* eye_of(QWidget& toolbar);

// À appeler avant tout le reste. Si Tor était actif à la fermeture, le réseau démarre bloqué, jusqu'à ce que Tor réponde.
void prepare_network();

}
