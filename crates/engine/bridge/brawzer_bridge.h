/*
 * Pont entre Brawzer (Rust) et le moteur Ladybird (C++).
 *
 * Interface C pure, pour rester indépendante des types AK de Ladybird.
 * brz_run() fait tourner la boucle d'événements de Ladybird sur le fil qui l'appelle.
 * Toutes les autres fonctions peuvent être appelées depuis n'importe quel fil : elles
 * confient leur travail à cette boucle. Les rappels sont appelés depuis le fil du moteur.
 */

#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef uint64_t BrzView;

typedef struct BrzCallbacks {
    void* user;
    void (*ready)(void* user);
    /* Pixels BGRA 8 bits (format de Gfx::Bitmap BGRx8888), valables pendant l'appel seulement. */
    void (*frame)(void* user, BrzView view, uint8_t const* bgra, int32_t width, int32_t height, int32_t stride);
    void (*title)(void* user, BrzView view, char const* utf8);
    void (*url)(void* user, BrzView view, char const* utf8);
    void (*load_start)(void* user, BrzView view);
    void (*load_finish)(void* user, BrzView view, char const* url);
    void (*new_view)(void* user, BrzView opener, BrzView view);
    void (*blocked)(void* user, BrzView view, char const* host, char const* kind);
    /* 0 : flèche, 1 : main, 2 : texte, 3 : autre. */
    void (*cursor)(void* user, BrzView view, int32_t cursor);
    void (*crashed)(void* user, BrzView view);
    /* Icône du site, pixels BGRA ; bgra == NULL si la page n'en a plus. */
    void (*favicon)(void* user, BrzView view, uint8_t const* bgra, int32_t width, int32_t height, int32_t stride);
} BrzCallbacks;

/* argv[0] est ignoré ; les options suivantes sont celles de la ligne de commande de Ladybird. */
int32_t brz_run(int32_t argc, char const* const* argv, BrzCallbacks const* callbacks);
void brz_quit(void);

BrzView brz_view_create(int32_t width, int32_t height, int32_t is_private);
void brz_view_close(BrzView);
void brz_view_load(BrzView, char const* url);
void brz_view_traverse_history(BrzView, int32_t delta);
void brz_view_reload(BrzView);
void brz_view_stop(BrzView);
void brz_view_resize(BrzView, int32_t width, int32_t height, double device_pixel_ratio);
void brz_view_set_visible(BrzView, int32_t visible);
/* type : 0 appui, 1 relâchement, 2 déplacement, 3 sortie, 5 molette. */
void brz_view_mouse(BrzView, int32_t type, int32_t x, int32_t y, int32_t button, int32_t buttons, int32_t modifiers,
    double wheel_x, double wheel_y, int32_t click_count);
/* type : 0 appui, 1 relâchement. key : valeur de Web::UIEvents::KeyCode. */
void brz_view_key(BrzView, int32_t type, uint32_t key, uint32_t code_point, int32_t modifiers, int32_t repeat);
void brz_view_run_javascript(BrzView, char const* script);
void brz_view_set_force_dark(BrzView, int32_t enabled);
void brz_set_force_dark_default(int32_t enabled);
void brz_set_content_blocker_for_site(char const* host, int32_t enabled);

#ifdef __cplusplus
}
#endif
