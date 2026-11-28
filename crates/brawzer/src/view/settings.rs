//! about:settings : une liste à gauche, des groupes arrondis à droite, comme les Réglages Système.

use brawzer_settings::{Action, Animations, Channel, ForceDark, Layout, SearchEngine, Theme as ThemeSetting};
use brawzer_shield::{CATALOG, Category};
use iced::alignment::Vertical;
use iced::widget::{Space, button, column, container, row, rule, scrollable, text, text_input};
use iced::{Color, Element, Length, Padding};

use crate::app::{App, Edit, ListsState, Message, SETTINGS_SEARCH_ID, Section, UpdateState};
use crate::chord;
use crate::ui::controls::{accent_button, dot, keycap, pill_button, segmented, slider_control, switch};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self, MONO, SANS_BOLD, SANS_MEDIUM, SANS_SEMIBOLD, mix, pal};

/// Icône et couleur de la pastille de chaque section.
fn section_style(s: Section) -> (Icon, Color) {
    match s {
        Section::General => (Icon::Gear, Color::from_rgb8(0x8e, 0x8e, 0x93)),
        Section::Appearance => (Icon::Contrast, Color::from_rgb8(0x0a, 0x84, 0xff)),
        Section::Tabs => (Icon::Tabs, Color::from_rgb8(0xbf, 0x5a, 0xf2)),
        Section::Shield => (Icon::Shield, Color::from_rgb8(0x34, 0xc7, 0x59)),
        Section::Privacy => (Icon::EyeOff, Color::from_rgb8(0x30, 0xb0, 0xc7)),
        Section::Dns => (Icon::Globe, Color::from_rgb8(0xff, 0x9f, 0x0a)),
        Section::ProtonPass => (Icon::Key, Color::from_rgb8(0x6d, 0x4a, 0xff)),
        Section::Shortcuts => (Icon::Keyboard, Color::from_rgb8(0x63, 0x63, 0x66)),
        Section::Updates => (Icon::Download, Color::from_rgb8(0xff, 0x45, 0x3a)),
        Section::Snowflakes => (Icon::Globe, Color::from_rgb8(0x5a, 0xc8, 0xfa)),
        Section::History => (Icon::Reload, Color::from_rgb8(0xff, 0x9f, 0x0a)),
        Section::Tor => (Icon::Circuit, Color::from_rgb8(0x7d, 0x46, 0x98)),
        Section::AboutPages => (Icon::Gear, Color::from_rgb8(0x8e, 0x8e, 0x93)),
    }
}

/// `radius` : arrondi de la carte de la page, que les deux moitiés de la fenêtre prolongent.
pub fn view(app: &App, radius: f32) -> Element<'_, Message> {
    let p = pal();

    let search = container(
        row![
            icon(Icon::Search, 14.0, p.fg2),
            text_input("Rechercher", &app.settings_query)
                .id(SETTINGS_SEARCH_ID)
                .size(13)
                .padding(0)
                .style(theme::input)
                .on_input(Message::SettingsSearch),
        ]
        .spacing(7)
        .align_y(Vertical::Center),
    )
    .padding([0, 10])
    .height(30)
    .align_y(Vertical::Center)
    .style(theme::field(9.0));

    let mut nav = column![search, Space::new().height(8)].spacing(2).padding(Padding { top: 18.0, right: 12.0, bottom: 18.0, left: 12.0 });
    for s in Section::ALL {
        let active = s == app.section;
        let (glyph, color) = section_style(s);
        let tile = container(icon(glyph, 14.0, Color::WHITE)).center(22).style(theme::round_fill(color, 6.0));
        let label = text(s.label()).size(13.5).font(if active { SANS_MEDIUM } else { theme::SANS });
        let content = row![tile, label].spacing(10).align_y(Vertical::Center);
        let b = button(container(content).padding([0, 8]).height(Length::Fill).align_y(Vertical::Center))
            .padding(0)
            .width(Length::Fill)
            .height(34)
            .on_press(Message::Section(s));
        nav = nav.push(if active { b.style(theme::accent_item) } else { b.style(theme::item(false, 9.0)) });
    }
    let nav = container(scrollable(nav).style(theme::scroll))
        .width(232)
        .height(Length::Fill)
        .style(theme::solid(mix(p.page, p.fg, 0.025), [radius, 0.0, 0.0, radius]));

    let mut main = column![].spacing(22).padding(Padding { top: 22.0, right: 40.0, bottom: 48.0, left: 40.0 }).max_width(780);
    if app.restart_needed {
        main = main.push(
            container(
                row![
                    text("Certains changements s'appliquent au prochain démarrage de Brawzer.").size(13).width(Length::Fill),
                    accent_button(text("Redémarrer").size(12.5).font(SANS_MEDIUM)).on_press(Message::Restart),
                ]
                .spacing(12)
                .align_y(Vertical::Center),
            )
            .padding([10, 14])
            .style(theme::banner),
        );
    }
    main = main.push(match app.section {
        Section::General => general(app),
        Section::Appearance => appearance(app),
        Section::Tabs => tabs(app),
        Section::Shield => shield(app),
        Section::Privacy => privacy(app),
        Section::Dns => dns(app),
        Section::ProtonPass => proton_pass(app),
        Section::Shortcuts => shortcuts(app),
        Section::Updates => updates(app),
        Section::Snowflakes => snowflakes(app),
        Section::History => history(app),
        Section::Tor => tor(app),
        Section::AboutPages => about_pages(app),
    });
    let main = container(scrollable(main).width(Length::Fill).height(Length::Fill).style(theme::scroll))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::solid(p.grouped, [0.0, radius, radius, 0.0]));

    row![nav, rule::vertical(1).style(theme::line), main].into()
}

// ---------- Briques ----------

fn header<'a>(title: &'a str, lead: &'a str) -> Element<'a, Message> {
    column![text(title).font(SANS_BOLD).size(28), text(lead).size(13).color(pal().fg2)].spacing(6).into()
}

/// Un groupe de lignes sur une carte arrondie, avec un filet entre chaque ligne.
fn group<'a>(label: Option<&'a str>, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut col = column![];
    let last = rows.len().saturating_sub(1);
    for (i, r) in rows.into_iter().enumerate() {
        col = col.push(r);
        if i != last {
            col = col.push(container(rule::horizontal(1).style(theme::line)).padding(Padding { left: 14.0, ..Padding::ZERO }));
        }
    }
    let card = container(col).width(Length::Fill).style(theme::group);
    match label {
        Some(l) => column![container(text(l).size(12).font(SANS_MEDIUM).color(pal().fg2)).padding(Padding { left: 14.0, ..Padding::ZERO }), card]
            .spacing(6)
            .into(),
        None => card.into(),
    }
}

fn item<'a>(label: impl Into<String>, sub: Option<String>, control: Element<'a, Message>) -> Element<'a, Message> {
    let mut left = column![text(label.into()).size(13.5)].spacing(2);
    if let Some(sub) = sub {
        left = left.push(text(sub).size(12).color(pal().fg2));
    }
    container(row![left.width(Length::Fill), control].spacing(16).align_y(Vertical::Center)).padding([8, 14]).align_y(Vertical::Center).into()
}

fn toggle<'a>(app: &App, label: &'a str, sub: Option<&'a str>, key_name: &str, on: bool, edit: Edit) -> Element<'a, Message> {
    item(label, sub.map(str::to_owned), switch(app.switch_t(key_name, on), Message::Edit(edit)))
}

/// Fonctions prévues mais pas encore dans cette version : listées comme telles, sans faux réglage.
fn planned<'a>(items: &[&'a str]) -> Element<'a, Message> {
    let rows = items
        .iter()
        .map(|i| {
            container(row![dot(pal().fg3, 6.0), text(*i).size(12.5).color(pal().fg2)].spacing(10).align_y(Vertical::Center)).padding([9, 14]).into()
        })
        .collect();
    group(Some("Prévu"), rows)
}

// ---------- Sections ----------

fn general(app: &App) -> Element<'_, Message> {
    let engines: Vec<(SearchEngine, &str)> = SearchEngine::BUILT_IN.iter().map(|e| (e.clone(), e.name())).collect();
    column![
        header("Général", "Démarrage, moteur de recherche et téléchargements."),
        group(
            None,
            vec![
                item(
                    "Moteur de recherche",
                    Some("Utilisé par la barre d'adresse et la recherche Ctrl+T".into()),
                    segmented(&engines, &app.settings.general.search_engine, |e| Message::Edit(Edit::SearchEngine(e)))
                ),
                toggle(
                    app,
                    "Restaurer la session",
                    Some("Rouvre les onglets et les espaces au démarrage"),
                    "restore",
                    app.settings.general.restore_session,
                    Edit::RestoreSession(!app.settings.general.restore_session)
                ),
            ]
        ),
        planned(&["Gestionnaire de téléchargements avec reprise et dossier par type de fichier"]),
    ]
    .spacing(22)
    .into()
}

fn appearance(app: &App) -> Element<'_, Message> {
    let a = &app.settings.appearance;
    column![
        header("Apparence", "Thème, disposition, taille et mode sombre."),
        group(
            Some("Interface"),
            vec![
                item(
                    "Thème",
                    None,
                    segmented(&[(ThemeSetting::System, "Système"), (ThemeSetting::Light, "Clair"), (ThemeSetting::Dark, "Sombre")], &a.theme, |t| {
                        Message::Edit(Edit::Theme(t))
                    })
                ),
                item(
                    "Disposition des onglets",
                    None,
                    segmented(&[(Layout::Sidebar, "Sidebar"), (Layout::Top, "En haut")], &a.layout, |l| Message::Edit(Edit::Layout(l)))
                ),
                item(
                    "Largeur de la sidebar",
                    Some("Aussi réglable en tirant sur son bord".into()),
                    slider_control(
                        brawzer_settings::Appearance::SIDEBAR_MIN..=brawzer_settings::Appearance::SIDEBAR_MAX,
                        a.sidebar_width,
                        " px",
                        |v| Message::Edit(Edit::SidebarWidth(v))
                    )
                ),
                item(
                    "Taille de l'interface",
                    None,
                    slider_control(brawzer_settings::Appearance::SCALE_MIN..=brawzer_settings::Appearance::SCALE_MAX, a.ui_scale, " %", |v| {
                        Message::Edit(Edit::UiScale(v))
                    })
                ),
                toggle(
                    app,
                    "Teinte du site",
                    Some("La fenêtre prend la couleur de la page ouverte"),
                    "tint",
                    a.site_tint_line,
                    Edit::TintLine(!a.site_tint_line)
                ),
                toggle(
                    app,
                    "Boutons de fenêtre Brawzer",
                    Some("Remplace la barre de titre du système (au prochain démarrage)"),
                    "winbtn",
                    a.custom_window_buttons,
                    Edit::WindowButtons(!a.custom_window_buttons)
                ),
                item(
                    "Animations",
                    None,
                    segmented(&[(Animations::None, "Aucune"), (Animations::Subtle, "Subtiles"), (Animations::Rich, "Riches")], &a.animations, |v| {
                        Message::Edit(Edit::Animations(v))
                    })
                ),
            ]
        ),
        group(
            Some("Mode sombre forcé"),
            vec![item(
                "Appliquer",
                Some("Ladybird recalcule les couleurs des pages ; un site qui a son propre thème sombre l'affiche".into()),
                segmented(
                    &[(ForceDark::Never, "Jamais"), (ForceDark::IfMissing, "Si absent"), (ForceDark::Always, "Toujours")],
                    &a.force_dark,
                    |v| Message::Edit(Edit::ForceDark(v))
                )
            )]
        ),
        planned(&["Intensité du mode sombre (dépend d'un réglage que Ladybird n'expose pas encore)", "Thèmes importables"]),
    ]
    .spacing(22)
    .into()
}

fn tabs(app: &App) -> Element<'_, Message> {
    let mut spaces = Vec::new();
    for (i, s) in app.settings.tabs.spaces.iter().enumerate() {
        let sub =
            if s.keep_session_cookies { "Garde les cookies de session" } else { "Éphémère : cookies et historique effacés à la fermeture" };
        spaces.push(item(
            s.name.clone(),
            Some(sub.into()),
            row![
                dot(Color::from_rgb8(s.color.0, s.color.1, s.color.2), 10.0),
                switch(app.switch_t(&format!("cookies-{i}"), s.keep_session_cookies), Message::Edit(Edit::SpaceCookies(i, !s.keep_session_cookies)))
            ]
            .spacing(12)
            .align_y(Vertical::Center)
            .into(),
        ));
    }
    let pins: Vec<Element<'_, Message>> = app.settings.tabs.pins.iter().map(|u| item(u.clone(), None, Space::new().into())).collect();
    column![
        header("Onglets et espaces", "Chaque espace a sa couleur. Un espace éphémère ne garde rien après sa fermeture."),
        group(Some("Espaces"), spaces),
        group(Some("Panneaux épinglés"), pins),
        planned(&[
            "Séparation complète des cookies entre deux espaces persistants",
            "Aperçu de lien (Maj+clic)",
            "Vue scindée",
            "Mise en veille des onglets inactifs",
            "Mode lecture et Picture-in-Picture",
        ]),
    ]
    .spacing(22)
    .into()
}

fn shield(app: &App) -> Element<'_, Message> {
    let s = &app.settings.shield;
    let cache = crate::blocker::cache();

    let mut sections = vec![
        header("Bouclier", "Bloque les pubs, y compris sur YouTube, et les trackers avant qu'ils ne se chargent."),
        group(None, vec![toggle(app, "Activer le bouclier", None, "shield", s.enabled, Edit::ShieldEnabled(!s.enabled))]),
    ];

    for category in [Category::Base, Category::UBlock, Category::French, Category::Annoyances] {
        let rows = CATALOG
            .iter()
            .filter(|l| l.category == category)
            .map(|l| {
                let on = s.list_enabled(l.id, l.default_enabled);
                let meta =
                    cache.as_ref().and_then(|c| c.meta(l.id)).map_or("pas encore téléchargée".to_owned(), |m| format!("{} règles", m.rule_count));
                item(
                    l.name,
                    Some(format!("{} · {meta}", l.description)),
                    switch(app.switch_t(&format!("list-{}", l.id), on), Message::Edit(Edit::List(l.id, !on))),
                )
            })
            .collect();
        sections.push(group(Some(category.label()), rows));
    }

    let state = match &app.lists_state {
        ListsState::Idle => String::new(),
        ListsState::Updating => "Mise à jour en cours…".into(),
        ListsState::Done { downloaded, errors } if errors.is_empty() => format!("{downloaded} liste(s) mise(s) à jour"),
        ListsState::Done { downloaded, errors } => {
            format!("{downloaded} liste(s) mise(s) à jour, {} erreur(s) : {}", errors.len(), errors.join(" ; "))
        }
    };
    sections.push(group(
        Some("Listes"),
        vec![
            item(
                "Mettre à jour maintenant",
                (!state.is_empty()).then_some(state),
                pill_button(
                    row![icon(Icon::Reload, 14.0, pal().fg), text("Mettre à jour").size(12.5).font(SANS_MEDIUM)].spacing(6).align_y(Vertical::Center),
                )
                .on_press_maybe((app.lists_state != ListsState::Updating).then_some(Message::UpdateLists))
                .into(),
            ),
            toggle(
                app,
                "Mise à jour automatique",
                Some("Une fois par jour, au démarrage"),
                "autolists",
                s.auto_update_lists,
                Edit::AutoUpdateLists(!s.auto_update_lists),
            ),
        ],
    ));

    let mut rules = Vec::new();
    for (i, rule) in s.custom_rules.iter().enumerate() {
        rules.push(item(rule.clone(), None, pill_button(text("Retirer").size(12.5).font(SANS_MEDIUM)).on_press(Message::RemoveRule(i)).into()));
    }
    if rules.is_empty() {
        rules.push(item("Aucune règle", Some("Ajoute-en depuis le bouclier d'un site (sélecteur CSS à masquer)".into()), Space::new().into()));
    }
    sections.push(group(Some("Zappeur : règles personnelles"), rules));

    // Tableau de bord de la session.
    let st = app.session_stats;
    let mut top: Vec<_> = app.site_stats.iter().filter(|(h, _)| !h.is_empty()).collect();
    top.sort_by_key(|(_, s)| std::cmp::Reverse(s.total()));
    let mut dash = vec![
        container(
            row![
                stat(st.ads.to_string(), "pubs"),
                stat(st.trackers.to_string(), "trackers"),
                stat(format!("{:.1}", st.estimated_bytes_saved() as f64 / 1e6).replace('.', ","), "Mo gagnés (estimation)"),
            ]
            .spacing(28),
        )
        .padding([16, 14])
        .into(),
    ];
    for (host, stats) in top.into_iter().take(8) {
        dash.push(item(
            host.clone(),
            Some(format!("{} pubs · {} trackers", stats.ads, stats.trackers)),
            text(stats.total().to_string()).font(SANS_SEMIBOLD).color(pal().accent).into(),
        ));
    }
    sections.push(group(Some("Tableau de bord (cette session)"), dash));

    column(sections).spacing(22).into()
}

fn stat<'a>(value: String, label: &'a str) -> Element<'a, Message> {
    column![text(value).font(SANS_BOLD).size(30), text(label).size(12).color(pal().fg2)].into()
}

fn privacy(app: &App) -> Element<'_, Message> {
    let p = &app.settings.privacy;
    column![
        header("Vie privée", "Protections réseau et anti-pistage."),
        group(
            Some("Protections"),
            vec![
                toggle(
                    app,
                    "HTTPS uniquement",
                    Some("Les adresses tapées ou ouvertes passent en HTTPS (sauf réseau local)"),
                    "https",
                    p.https_only,
                    Edit::HttpsOnly(!p.https_only)
                ),
                toggle(
                    app,
                    "Nettoyage des liens",
                    Some("Retire utm_*, fbclid, gclid… et contourne les redirections de pistage"),
                    "clean",
                    p.clean_urls,
                    Edit::CleanUrls(!p.clean_urls)
                ),
                toggle(
                    app,
                    "Anti-fingerprinting",
                    Some("Se présente comme un navigateur très répandu. Peut casser certains sites."),
                    "fp",
                    p.anti_fingerprinting,
                    Edit::AntiFingerprinting(!p.anti_fingerprinting)
                ),
            ]
        ),
        planned(&["Uniformisation de l'écran, des polices et du canvas (en plus de l'identité du navigateur)"]),
    ]
    .spacing(22)
    .into()
}

fn dns(app: &App) -> Element<'_, Message> {
    let p = pal();
    let d = &app.settings.dns;
    let mut servers = Vec::new();
    for preset in brawzer_privacy::dns::PRESETS.iter() {
        let selected = d.provider == preset.provider;
        let body = row![
            column![
                row![
                    text(preset.name).size(13.5),
                    container(text(preset.tag).size(11).font(SANS_MEDIUM).color(p.fg2)).padding([1, 8]).style(theme::round_fill(p.fill, 999.0))
                ]
                .spacing(8)
                .align_y(Vertical::Center),
                text(preset.description).size(12).color(p.fg2),
                text(preset.host).font(MONO).size(11.5).color(p.accent),
            ]
            .spacing(3)
            .width(Length::Fill),
            container(if selected { Element::from(icon(Icon::Check, 18.0, p.accent)) } else { Space::new().width(18).into() })
                .padding(Padding { top: 1.0, ..Padding::ZERO }),
        ]
        .spacing(12);
        servers.push(
            button(container(body).padding([11, 14]))
                .padding(0)
                .width(Length::Fill)
                .style(theme::row_button)
                .on_press(Message::Edit(Edit::DnsProvider(preset.provider.clone())))
                .into(),
        );
    }
    column![
        header("DNS chiffré", "Chiffre les requêtes DNS pour que ton fournisseur d'accès ne voie pas les sites que tu visites."),
        group(None, vec![toggle(app, "Chiffrer le DNS", Some("DNS over TLS, port 853"), "dns", d.encrypted, Edit::DnsEncrypted(!d.encrypted))]),
        group(Some("Serveur"), servers),
        text("Descriptions des serveurs dnsforge.de à revérifier sur leur site.").size(11.5).color(p.fg2),
        planned(&["Serveur DNS personnalisé depuis cette page (possible dès maintenant dans settings.toml)"]),
    ]
    .spacing(22)
    .into()
}

fn proton_pass(app: &App) -> Element<'_, Message> {
    let p = &app.settings.proton_pass;
    column![
        header(
            "Proton Pass",
            "Coffre d'identifiants intégré à Brawzer, rempli par import de ton export Proton Pass. Aucun programme à installer."
        ),
        group(
            Some("Préférences"),
            vec![
                toggle(
                    app,
                    "Proposer mes identifiants",
                    Some("Une notification en haut à gauche quand tu cliques dans un formulaire, et pour enregistrer un nouveau mot de passe"),
                    "autofill",
                    p.autofill,
                    Edit::PassAutofill(!p.autofill)
                ),
            ]
        ),
        text("Dans Proton Pass : Paramètres → Exporter (CSV ou JSON non chiffré), puis indique ici le chemin du fichier.").size(12).color(pal().fg2),
        row![
            text_input("/chemin/vers/export-proton-pass.csv", &app.vault_path).on_input(Message::VaultPath).on_submit(Message::ImportVault).size(13).width(Length::Fill),
            accent_button(text("Importer").size(12.5)).on_press(Message::ImportVault),
        ]
        .spacing(10)
        .align_y(Vertical::Center),
        text(app.pass_message.clone().or_else(|| app.pass_error.clone()).unwrap_or_else(|| "Le coffre est un fichier lisible par toi seul (~/.local/share/brawzer/vault.json). Il n'est pas chiffré : supprime ton export après l'import.".into()))
            .size(12)
            .color(pal().fg2),
        text("Ctrl+Maj+L remplit le formulaire de la page avec l'identifiant du site.").size(12).color(pal().fg2),
    ]
    .spacing(18)
    .into()
}

fn shortcuts(app: &App) -> Element<'_, Message> {
    let rows = Action::ALL
        .iter()
        .map(|a| {
            let mut caps = row![].spacing(4).align_y(iced::Alignment::Center);
            if app.recording == Some(*a) {
                caps = caps.push(text("Appuie sur les touches…").size(13));
            } else {
                for k in chord::display(app.settings.shortcuts.get(*a)) {
                    caps = caps.push(keycap(k));
                }
            }
            caps = caps
                .push(pill_button(text(if app.recording == Some(*a) { "Annuler" } else { "Modifier" }).size(12)).on_press(Message::RecordShortcut(*a)))
                .push(pill_button(text("Défaut").size(12)).on_press(Message::ResetShortcut(*a)));
            item(a.label(), None, caps.into())
        })
        .collect();
    column![
        header("Raccourcis", "Clique sur « Modifier » puis appuie sur la nouvelle combinaison."),
        group(None, rows),
        planned(&["Mode Vim"]),
    ]
    .spacing(22)
    .into()
}

fn updates(app: &App) -> Element<'_, Message> {
    let u = &app.settings.updates;
    let white = Color::WHITE;
    let (status, action): (String, Element<'_, Message>) = match &app.update_state {
        UpdateState::Idle => {
            ("Pas encore vérifié".into(), pill_button(text("Vérifier").size(12.5).font(SANS_MEDIUM)).on_press(Message::CheckUpdates).into())
        }
        UpdateState::Checking => ("Vérification…".into(), pill_button(text("Vérifier").size(12.5).font(SANS_MEDIUM)).into()),
        UpdateState::UpToDate => (
            "Brawzer et Ladybird sont à jour".into(),
            pill_button(text("Vérifier").size(12.5).font(SANS_MEDIUM)).on_press(Message::CheckUpdates).into(),
        ),
        UpdateState::Available { version, ladybird, date } => (
            format!(
                "Disponible : Brawzer {version}{} ({date})",
                ladybird.as_ref().map(|l| format!(" · Ladybird {}", &l[..l.len().min(9)])).unwrap_or_default()
            ),
            accent_button(
                row![icon(Icon::Download, 14.0, white), text("Mettre à jour").size(12.5).font(SANS_MEDIUM)].spacing(6).align_y(Vertical::Center),
            )
            .on_press(Message::InstallUpdate)
            .into(),
        ),
        UpdateState::Installing => {
            ("Téléchargement et vérification…".into(), accent_button(text("Mise à jour…").size(12.5).font(SANS_MEDIUM)).into())
        }
        UpdateState::Installed { version } => (
            format!("Brawzer {version} est installé. Redémarre pour l'utiliser."),
            accent_button(text("Redémarrer").size(12.5).font(SANS_MEDIUM)).on_press(Message::Restart).into(),
        ),
        UpdateState::Failed(e) => {
            (format!("Échec : {e}"), pill_button(text("Réessayer").size(12.5).font(SANS_MEDIUM)).on_press(Message::CheckUpdates).into())
        }
    };
    let installed =
        format!("Brawzer {} · Ladybird {} · moteur : {}", brawzer_updater::CURRENT_VERSION, brawzer_updater::LADYBIRD_COMMIT, app.engine.name());
    column![
        header("Mises à jour", "Brawzer et le moteur Ladybird sont compilés ensemble, publiés sur GitHub et vérifiés avant installation."),
        group(None, vec![item(installed, Some(status), action)]),
        group(
            Some("Préférences"),
            vec![
                toggle(app, "Vérifier automatiquement", Some("Au démarrage"), "autoupdate", u.auto_check, Edit::AutoCheckUpdates(!u.auto_check)),
                item(
                    "Canal",
                    Some("Nightly : le Ladybird le plus récent, moins testé".into()),
                    segmented(&[(Channel::Stable, "Testé"), (Channel::Nightly, "Nightly")], &u.channel, |c| Message::Edit(Edit::Channel(c)))
                ),
            ]
        ),
    ]
    .spacing(22)
    .into()
}

fn snowflakes(app: &App) -> Element<'_, Message> {
    let p = pal();
    let installed = crate::snowflake::program().is_some();
    let on = app.settings.snowflake.enabled && app.snowflake_running;
    let activity = match (&app.snowflake_summary, on) {
        (Some(s), _) => s.clone(),
        (None, true) => "En attente de personnes à aider…".to_owned(),
        (None, false) => "Inactif".to_owned(),
    };
    column![
        header(
            "Snowflakes",
            "Prête une petite partie de ta connexion à des personnes dont l'accès à Internet est censuré. Le trafic passe par le réseau Tor, chiffré : tu ne vois pas ce qu'il contient."
        ),
        group(
            Some("Proxy"),
            vec![
                item(
                    "Proxy Snowflake (projet Tor)",
                    Some(if installed {
                        "Inclus dans Brawzer, rien à installer".into()
                    } else {
                        "Introuvable : ce Brawzer a été compilé sans le proxy (scripts/build-snowflake.sh)".into()
                    }),
                    dot(if installed { p.green } else { p.fg3 }, 9.0)
                ),
                toggle(
                    app,
                    "Être un proxy Snowflake",
                    Some("Lancé avec Brawzer tant que le réglage est activé"),
                    "snowflake",
                    app.settings.snowflake.enabled,
                    Edit::SnowflakeEnabled(!app.settings.snowflake.enabled)
                ),
                item("Activité", Some(activity), dot(if on { p.green } else { p.fg3 }, 9.0)),
                item("Personnes aidées", Some("Connexions terminées depuis le lancement".into()), Element::from(text(app.snowflake_stats.connections.to_string()).size(14).font(SANS_SEMIBOLD))),
                item("Données relayées", Some("Reçues ↓ / envoyées ↑ depuis le lancement".into()), Element::from(text(format!("↓ {}   ↑ {}", human_bytes(app.snowflake_stats.down_bytes), human_bytes(app.snowflake_stats.up_bytes))).size(13))),
                item("Type de NAT", Some("« unrestricted » aide le plus de monde".into()), Element::from(text(app.snowflake_stats.nat.clone().unwrap_or_else(|| "pas encore mesuré".into())).size(13))),
                item("En marche depuis", None, Element::from(text(app.snowflake_uptime.map_or("—".to_owned(), human_duration)).size(13))),
            ]
        ),
        text(match &app.snowflake_error {
            Some(e) => format!("Erreur : {e}"),
            None => "Un proxy Snowflake est sans risque pour toi : les sites visités par les personnes aidées ne voient pas ton adresse, et toi tu ne vois pas leur contenu.".to_owned(),
        })
        .size(12)
        .color(p.fg2),
    ]
    .spacing(22)
    .into()
}

fn tor(app: &App) -> Element<'_, Message> {
    use crate::tor::Status;
    let p = pal();
    let enabled = app.settings.tor.enabled;
    let (status, color) = match (crate::tor::get().is_some(), &app.tor_status) {
        (false, _) => ("Indisponible : le routeur local n'a pas pu démarrer".to_owned(), p.fg3),
        (true, Some(Status::Connected)) => ("Connecté au réseau Tor".to_owned(), p.green),
        (true, Some(Status::Connecting(pct))) => (format!("Connexion au réseau Tor… {pct} %"), p.accent),
        (true, Some(Status::Starting)) => ("Démarrage…".to_owned(), p.accent),
        (true, Some(Status::Failed(e))) => (format!("Échec : {e}"), p.fg3),
        (true, _) => ("Désactivé : Brawzer se connecte directement".to_owned(), p.fg3),
    };
    let connected = matches!(app.tor_status, Some(Status::Connected));
    let mut col = column![
        header(
            "Tor",
            "Fait passer tout le navigateur par le réseau Tor : les sites ne voient pas ton adresse IP et ton fournisseur d'accès ne voit pas les sites. Les pages se chargent plus lentement."
        ),
        group(
            Some("Connexion"),
            vec![
                item("État", Some(status), dot(color, 9.0)),
                toggle(
                    app,
                    "Passer tout le navigateur par Tor",
                    Some("S'applique tout de suite ; les pages ouvertes se rechargent. Le DNS passe aussi par Tor."),
                    "tor",
                    enabled,
                    Edit::TorEnabled(!enabled)
                ),
                item(
                    "Circuit",
                    Some(format!("{} circuit(s) utilisé(s) depuis le démarrage", app.tor_circuits)),
                    Element::from(pill_button(text("Nouveau circuit").size(12)).on_press_maybe(connected.then_some(Message::TorNewCircuit)))
                ),
            ]
        ),
        group(
            Some("Ponts"),
            vec![toggle(
                app,
                "Utiliser des ponts",
                Some("Pour les réseaux où Tor est bloqué"),
                "tor-bridges",
                app.settings.tor.use_bridges,
                Edit::TorBridges(!app.settings.tor.use_bridges)
            )]
        ),
    ]
    .spacing(22);
    col = col.push(
        iced::widget::text_editor(&app.bridges_content)
            .placeholder("Un pont par ligne, par exemple :\nBridge obfs4 192.0.2.1:443 EMPREINTE cert=… iat-mode=0\nBridge snowflake 192.0.2.3:80 EMPREINTE url=… fronts=…")
            .on_action(Message::BridgesAction)
            .height(130)
            .size(12.5),
    );
    col = col.push(pill_button(text("Appliquer les ponts").size(12)).on_press(Message::ApplyBridges));
    if let Some(e) = &app.tor_error {
        col = col.push(text(format!("Erreur : {e}")).size(12).color(p.fg2));
    }
    col.push(
        text("Prend en charge obfs4, meek, webtunnel et Snowflake (programmes livrés avec Brawzer). Obtiens des ponts sur bridges.torproject.org.")
            .size(12)
            .color(p.fg2),
    )
    .into()
}

fn about_pages(app: &App) -> Element<'_, Message> {
    let rows = crate::omnibox::ABOUT_PAGES
        .iter()
        .map(|page| {
            let current = app.settings.about_names.get(page.id).cloned().unwrap_or_default();
            item(
                page.label,
                Some(match app.settings.about_names.get(page.id) {
                    Some(n) if !n.is_empty() => format!("about:{n} (au lieu de about:{})", page.default_name),
                    _ => format!("about:{}", page.default_name),
                }),
                Element::from(text_input("nom personnalisé", &current).on_input(move |n| Message::AboutName(page.id.to_owned(), n)).size(13).width(170)),
            )
        })
        .collect();
    column![
        header("Pages about:", "Toutes les pages about: de Brawzer et de Ladybird. Donne un autre nom à une page : l'ancien nom ne l'ouvrira plus. Laisse vide pour garder le nom d'origine."),
        group(None, rows),
    ]
    .spacing(22)
    .into()
}

fn history(app: &App) -> Element<'_, Message> {
    let p = pal();
    let q = app.history_query.trim().to_lowercase();
    let now = crate::history::now();
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    for e in app.history.iter().rev().filter(|e| q.is_empty() || e.url.to_lowercase().contains(&q) || e.title.to_lowercase().contains(&q)).take(200) {
        let title = if e.title.is_empty() { e.url.clone() } else { e.title.clone() };
        rows.push(
            button(
                row![
                    column![text(title).size(13.5), text(e.url.clone()).size(11.5).color(p.fg2)].spacing(2).width(Length::Fill),
                    text(crate::history::ago(e.time, now)).size(12).color(p.fg2),
                ]
                .spacing(12)
                .align_y(Vertical::Center),
            )
            .padding([8, 14])
            .width(Length::Fill)
            .style(theme::flat)
            .on_press(Message::OpenUrl(e.url.clone()))
            .into(),
        );
    }
    if rows.is_empty() {
        rows.push(container(text(if app.history.is_empty() { "Aucune page visitée." } else { "Aucun résultat." }).size(13).color(p.fg2)).padding(14).into());
    }
    column![
        header("Historique", "Les pages visitées, de la plus récente à la plus ancienne. Les onglets privés n'y apparaissent jamais."),
        row![
            text_input("Rechercher dans l'historique", &app.history_query).on_input(Message::HistoryQuery).size(13).width(Length::Fill),
            pill_button(text("Tout effacer").size(12)).on_press(Message::ClearHistory),
        ]
        .spacing(10)
        .align_y(Vertical::Center),
        group(None, rows),
    ]
    .spacing(18)
    .into()
}

fn human_bytes(b: u64) -> String {
    let (v, u) = match b {
        0..=999 => return format!("{b} o"),
        1_000..=999_999 => (b as f64 / 1e3, "Ko"),
        1_000_000..=999_999_999 => (b as f64 / 1e6, "Mo"),
        _ => (b as f64 / 1e9, "Go"),
    };
    format!("{v:.1} {u}").replace('.', ",")
}

fn human_duration(d: std::time::Duration) -> String {
    let s = d.as_secs();
    match s {
        0..=59 => format!("{s} s"),
        60..=3599 => format!("{} min", s / 60),
        _ => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}
