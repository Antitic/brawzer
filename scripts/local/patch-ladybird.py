#!/usr/bin/env python3
"""Ajoute à Ladybird l'option BRAWZER_NO_UI : pas d'interface Qt (Brawzer a la sienne), mais les processus
auxiliaires (Services) et les bibliothèques sont construits. Idempotent."""
import pathlib, sys

root = pathlib.Path(sys.argv[1])

def edit(path, old, new):
    p = root / path
    s = p.read_text()
    if new in s:
        return
    assert old in s, f"{path}: motif introuvable"
    p.write_text(s.replace(old, new, 1))

edit("Meta/CMake/check_for_dependencies.cmake",
     "if (ENABLE_GUI_TARGETS AND NOT ANDROID)\n    set(LADYBIRD_QT_COMPONENTS",
     "if (ENABLE_GUI_TARGETS AND NOT ANDROID AND NOT BRAWZER_NO_UI)\n    set(LADYBIRD_QT_COMPONENTS")
edit("CMakeLists.txt",
     "    add_subdirectory(Services)\n    add_subdirectory(UI)\n\n    include(check_skia_confinement)\n    set(processes_without_skia ${ladybird_helper_processes} ladybird WebDriver)\n    list(REMOVE_ITEM processes_without_skia Compositor)\n    ladybird_check_skia_confinement(${processes_without_skia})\n",
     "    add_subdirectory(Services)\n    if (NOT BRAWZER_NO_UI)\n    add_subdirectory(UI)\n\n    include(check_skia_confinement)\n    set(processes_without_skia ${ladybird_helper_processes} ladybird WebDriver)\n    list(REMOVE_ITEM processes_without_skia Compositor)\n    ladybird_check_skia_confinement(${processes_without_skia})\n    endif()\n")
print("Ladybird : option BRAWZER_NO_UI en place")
