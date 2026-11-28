# Pont Brawzer ↔ Ladybird.
#
# Compilé dans l'arbre de build de Ladybird (scripts/build-ladybird.sh l'y ajoute) : il voit
# ainsi toutes les bibliothèques de Ladybird et leurs dépendances vcpkg, et s'installe dans
# <préfixe>/lib avec elles.

add_library(brawzer_bridge SHARED brawzer_bridge.cpp)
target_link_libraries(brawzer_bridge PRIVATE LibWebView LibWeb LibCore LibGfx LibURL LibMain)
# Un avertissement du pont ne doit pas casser la compilation de tout Ladybird.
target_compile_options(brawzer_bridge PRIVATE -Wno-error)
# Les bibliothèques de Ladybird sont installées dans le même dossier.
set_target_properties(brawzer_bridge PROPERTIES INSTALL_RPATH "$ORIGIN")
install(TARGETS brawzer_bridge LIBRARY DESTINATION "${CMAKE_INSTALL_LIBDIR}")
