# Pont Brawzer ↔ Ladybird.
#
# Compilé dans l'arbre de build de Ladybird (scripts/build-ladybird.sh l'y ajoute) : il voit
# ainsi toutes les bibliothèques de Ladybird et leurs dépendances vcpkg, et s'installe dans
# <préfixe>/lib avec elles.
#
# Brawzer construit Ladybird sans l'interface Qt (BRAWZER_NO_UI) : les règles d'installation de
# cette interface ne servent donc pas, et ce fichier installe ce qu'il faut à la place
# (équivalent de UI/cmake/InstallRules.cmake) : les processus auxiliaires dans libexec/, leurs
# bibliothèques vcpkg dans lib/ et les ressources dans share/Lagom/.

include(GNUInstallDirs)
include(install_vcpkg_libraries)
include("${LADYBIRD_SOURCE_DIR}/UI/cmake/ResourceFiles.cmake")

add_library(brawzer_bridge SHARED brawzer_bridge.cpp)
target_link_libraries(brawzer_bridge PRIVATE LibWebView LibWeb LibIPC LibCore LibGfx LibURL LibMain)
# Un avertissement du pont ne doit pas casser la compilation de tout Ladybird.
target_compile_options(brawzer_bridge PRIVATE -Wno-error)
# Les bibliothèques de Ladybird sont installées dans le même dossier.
set_target_properties(brawzer_bridge PROPERTIES INSTALL_RPATH "$ORIGIN")

install(TARGETS brawzer_bridge
    LIBRARY DESTINATION "${CMAKE_INSTALL_LIBDIR}" COMPONENT ladybird_Runtime)
install(TARGETS ${ladybird_helper_processes}
    RUNTIME DESTINATION "${CMAKE_INSTALL_LIBEXECDIR}" COMPONENT ladybird_Runtime)
install_ladybird_resources("${CMAKE_INSTALL_DATADIR}/Lagom" ladybird_Runtime)
if (LADYBIRD_INSTALLS_VCPKG_LIBRARIES)
    # La résolution automatique des dépendances n'embarque qu'une partie des bibliothèques de vcpkg (ICU,
    # libjpeg, cpptrace… manquent) : on les installe toutes, liens symboliques compris.
    ladybird_vcpkg_library_directory(brawzer_vcpkg_lib)
    install(DIRECTORY "${brawzer_vcpkg_lib}/" DESTINATION "${CMAKE_INSTALL_LIBDIR}" COMPONENT ladybird_Runtime
        FILES_MATCHING PATTERN "*.so" PATTERN "*.so.*")
endif()
