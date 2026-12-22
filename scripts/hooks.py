#!/usr/bin/env python3
"""Accroche Brawzer à Ladybird.

Chaque accroche vise UNE ligne précise, sans dépendre des lignes voisines : bien plus tolérant qu'un patch quand
Ladybird bouge. Une accroche introuvable ou ambiguë arrête tout, plutôt que de produire un navigateur à moitié modifié.
"""
import pathlib
import sys

L = pathlib.Path(sys.argv[1])
UPDATES = "https://raw.githubusercontent.com/Antitic/brawzer/mises-a-jour"
errors = []


def hook(path, anchor, new, mode="after"):
    file = L / path
    text = file.read_text() if file.exists() else ""
    if (count := text.count(anchor)) != 1:
        errors.append(f"{path} : {count} occurrence(s) de {anchor!r}")
        return
    file.write_text(text.replace(anchor, {"after": anchor + new, "before": new + anchor, "replace": new}[mode]))


def either(*variants):
    """Pose la première variante dont toutes les lignes visées existent : la version stable et celle de développement
    de Ladybird n'écrivent pas toujours les choses pareil."""
    for variant in variants:
        if all((L / path).exists() and (L / path).read_text().count(anchor) == 1 for path, anchor, *_ in variant):
            for arguments in variant:
                hook(*arguments)
            return
    errors.append("aucune variante ne convient : " + " | ".join(variant[0][0] + " " + repr(variant[0][1]) for variant in variants))


# --- Interface
hook("UI/Qt/CMakeLists.txt", "    Autocomplete.cpp\n",
     "    Brawzer/Eye.cpp\n    Brawzer/Search.cpp\n    Brawzer/Tor.cpp\n")
hook("UI/Qt/BrowserWindow.cpp", "#include <UI/Qt/BrowserWindow.h>\n", "#include <UI/Qt/Brawzer/Brawzer.h>\n")
hook("UI/Qt/BrowserWindow.cpp", "void BrowserWindow::open_new_tab(TabLocation location)\n{\n",
     "    if (Brawzer::open_search(*this, location))\n        return;\n")
hook("UI/Qt/WindowToolbar.cpp", "#include <UI/Qt/WindowToolbar.h>\n", "#include <UI/Qt/Brawzer/Brawzer.h>\n")
for layout in ("toolbar_layout", "footer_layout"):
    hook("UI/Qt/WindowToolbar.cpp", f"    {layout}->addWidget(m_downloads_button, 0, Qt::AlignVCenter);\n",
         f"    {layout}->addWidget(Brawzer::eye_of(*this), 0, Qt::AlignVCenter);\n", "before")
PRIVATE = "QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_P)"
either(
    [("UI/Qt/ApplicationActions.cpp", "visit(m_new_private_window_action, { QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_N) });",
      f"visit(m_new_private_window_action, {{ {PRIVATE} }});", "replace")],
    [("UI/Qt/ApplicationActions.cpp", "m_new_private_window_action->setShortcut(QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_N));",
      f"m_new_private_window_action->setShortcut({PRIVATE});", "replace")],
)

# Suggestions : la ligne choisie est grise, comme le reste de l'interface, au lieu du bleu vif.
A = "UI/Qt/Autocomplete.cpp"
hook(A, "selected ? Theme::selected_row() : panel.control", "selected ? panel.pressed : panel.control", "replace")
hook(A, "auto text_color = selected ? QColor(Qt::white) : panel.text;", "auto text_color = panel.text;", "replace")
hook(A, "auto detail_color = selected ? QColor(255, 255, 255, 224) : panel.muted;", "auto detail_color = panel.muted;", "replace")
hook(A, "auto icon_color = selected ? QColor(Qt::white) : panel.muted;", "auto icon_color = panel.muted;", "replace")

# --- Réglages par défaut (tout reste modifiable dans les réglages)
S = "Libraries/LibWebView/Settings.h"
hook(S, "bool vertical_tabs_enabled { false };", "bool vertical_tabs_enabled { true };", "replace")
hook(S, "bool everything_in_sidebar { false };", "bool everything_in_sidebar { true };", "replace")
hook(S, "bool show_all_tabs_button { true };", "bool show_all_tabs_button { false };", "replace")
hook(S, "bool m_content_blocker_enabled { false };", "bool m_content_blocker_enabled { true };", "replace")
S = "Libraries/LibWebView/Settings.cpp"
hook(S, "URL::Parser::basic_parse(url), false, true, category",
     'URL::Parser::basic_parse(url), identifier.is_one_of("easyList"sv, "easyPrivacy"sv, "easyListCookie"sv, "fanboyAnnoyances"sv, "fanboySocial"sv, "adblockWarningRemoval"sv, "listeFR"sv, "easyListItaly"sv), true, category',
     "replace")
hook(S, "    m_languages = Web::default_preferred_languages();\n",
     '    m_search_engine_settings.engine = find_search_engine_by_name("DuckDuckGo"sv);\n')
hook(S, '''.description = "Show the button for sending feedback at the end of the toolbar."sv,
        .default_value = true,''', '''.description = "Show the button for sending feedback at the end of the toolbar."sv,
        .default_value = false,''', "replace")

# --- Tor : l'interface donne au Hub le port SOCKS, le Hub relance tout ce qui touche au réseau
hook("Services/Hub/HubServer.ipc", "    toggle_devtools_enabled() =|\n", "    brawzer_set_tor_port(u16 port) =|\n")
either(
    [("Services/Hub/Rust/src/commands.rs", "        toggle_devtools_enabled => ToggleDevtoolsEnabled,\n",
      "        brawzer_set_tor_port => BrawzerSetTorPort,\n"),
     ("Services/Hub/Operations.cpp", "void hub_toggle_devtools_enabled()\n", """void hub_brawzer_set_tor_port(Arguments::BrawzerSetTorPort& arguments)
{
    Application::the().brawzer_set_tor_port(arguments.port);
}

""", "before")],
    [("Services/Hub/ConnectionFromUI.h", "    virtual void toggle_devtools_enabled() override;\n",
      "    virtual void brawzer_set_tor_port(u16) override;\n"),
     ("Services/Hub/ConnectionFromUI.cpp", "void ConnectionFromUI::toggle_devtools_enabled()\n", """void ConnectionFromUI::brawzer_set_tor_port(u16 port)
{
    Application::the().brawzer_set_tor_port(port);
}

""", "before")],
)
hook("Libraries/LibWebView/Application.h", "    ErrorOr<void> toggle_devtools_enabled();\n",
     "    // Brawzer : fait passer tout le réseau par le port SOCKS local de Tor. 0 : connexion directe.\n"
     "    void brawzer_set_tor_port(u16);\n")
hook("Libraries/LibWebView/Application.cpp", "ErrorOr<void> Application::toggle_devtools_enabled()\n", """void Application::brawzer_set_tor_port(u16 port)
{
    Optional<HTTP::Proxy> proxy;
    if (port != 0)
        proxy = HTTP::Proxy { .type = HTTP::Proxy::Type::SOCKS5Hostname, .host = "127.0.0.1", .port = port, .userinfo = {} };
    m_request_server_options.proxy_configuration = HTTP::ProxyConfiguration { proxy, proxy, {} };

    // Les connexions déjà ouvertes garderaient l'ancienne route. Les processus réseau sont donc arrêtés : ils
    // redémarrent avec la nouvelle, et les onglets s'y reconnectent. WebRTC n'a plus de réseau tant que Tor est actif.
    Vector<u64> child_ids;
    process_manager().for_each_process([&](Process& process) {
        if (process.type() == ProcessType::RequestServer || process.type() == ProcessType::WebRTCClient)
            child_ids.append(process.child_id());
    });
    for (auto child_id : child_ids)
        (void)process_manager().terminate_child(child_id, Core::Process::TerminationMode::Forceful);
}

""", "before")

# Tor était actif à la fermeture : le réseau démarre bloqué (le port 9 local ne répond pas), jusqu'à ce que Tor soit prêt.
hook("Libraries/LibWebView/Application.cpp", ".proxy_configuration = HTTP::ProxyConfiguration::from_environment(),", """.proxy_configuration = [] {
            if (!Core::Environment::has("BRAWZER_WAITS_FOR_TOR"sv))
                return HTTP::ProxyConfiguration::from_environment();
            HTTP::Proxy blocked { .type = HTTP::Proxy::Type::SOCKS5Hostname, .host = "127.0.0.1", .port = 9, .userinfo = {} };
            return HTTP::ProxyConfiguration { blocked, blocked, {} };
        }(),""", "replace")
hook("UI/Qt/main.cpp", "#include <UI/Qt/BrowserWindow.h>\n", "#include <UI/Qt/Brawzer/Brawzer.h>\n")
hook("UI/Qt/main.cpp", "    OwnPtr<Ladybird::Application> app = TRY(", "    Brawzer::prepare_network();\n", "before")

# --- Mises à jour : les nôtres, pas celles de Ladybird
hook("Libraries/LibWebView/UpdateCheck.h", "https://download.ladybird.org/releases.json", f"{UPDATES}/releases.json", "replace")
hook("Libraries/LibWebView/UpdateCheck.cpp", "https://github.com/LadybirdBrowser/ladybird/releases/tag/{}",
     "https://github.com/Antitic/brawzer/releases/tag/{}", "replace")
hook("Meta/CMake/cmake_options.cmake", 'set(LADYBIRD_BUNDLE_IDENTIFIER "org.ladybird.Ladybird")',
     'set(LADYBIRD_BUNDLE_IDENTIFIER "xyz.dipherant.brawzer")', "replace")

if errors:
    sys.exit("Accroches à revoir :\n  " + "\n  ".join(errors))
print("Accroches posées.")
