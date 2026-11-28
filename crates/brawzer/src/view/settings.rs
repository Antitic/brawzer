//! about:settings : menu à gauche, recherche en haut, réglages à droite.

use brawzer_settings::{Action, Animations, Channel, ForceDark, Layout, SearchEngine};
use brawzer_shield::{CATALOG, Category};
use iced::alignment::Vertical;
use iced::widget::{Space, button, column, container, row, rule, scrollable, text, text_input};
use iced::{Color, Element, Length, Padding};

use crate::app::{App, Edit, ListsState, Message, SETTINGS_SEARCH_ID, Section, UpdateState};
use crate::chord;
use crate::ui::controls::{dot, key, key_brass, knob_slider, rocker, switch};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self, BRASS, FAINT, FG, LED_OFF, MONO, MONO_MEDIUM, MUTED, SANS_SEMIBOLD, WARN};

fn section_icon(s: Section) -> Icon {
    match s {
        Section::General => Icon::Gear,
        Section::Appearance => Icon::Contrast,
        Section::Tabs => Icon::Tabs,
        Section::Shield => Icon::Shield,
        Section::Privacy => Icon::EyeOff,
        Section::Dns => Icon::Globe,
        Section::ProtonPass => Icon::Key,
        Section::Shortcuts => Icon::Keyboard,
        Section::Updates => Icon::Download,
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let mut nav = column![
        container(
            row![
                container(icon(Icon::Gear, 11.0, Color::from_rgb8(0x15, 0x13, 0x0f))).center(16).style(theme::fill(BRASS)),
                text("Brawzer").font(SANS_SEMIBOLD).size(14)
            ]
            .spacing(10)
            .align_y(Vertical::Center)
        )
        .padding([16, 14]),
        rule::horizontal(1).style(theme::line),
    ];
    for s in Section::ALL {
        let active = s == app.section;
        let marker: Element<'_, Message> = if active {
            container(Space::new()).width(2).height(Length::Fill).style(theme::fill(BRASS)).into()
        } else {
            Space::new().width(2).into()
        };
        nav = nav.push(
            button(row![
                marker,
                container(
                    row![icon(section_icon(s), 16.0, if active { FG } else { MUTED }), text(s.label()).size(13)]
                        .spacing(10)
                        .align_y(Vertical::Center)
                )
                .padding([0, 12])
                .height(Length::Fill)
                .align_y(Vertical::Center),
            ])
            .padding(0)
            .height(36)
            .width(Length::Fill)
            .style(theme::item(active))
            .on_press(Message::Section(s)),
        );
    }
    let nav = container(nav).width(210).height(Length::Fill).style(theme::chrome);

    let search = container(
        row![
            icon(Icon::Search, 14.0, MUTED),
            text_input("Rechercher un réglage (dns, cookies, sombre…)", &app.settings_query)
                .id(SETTINGS_SEARCH_ID)
                .size(13)
                .padding([6, 0])
                .style(theme::input)
                .on_input(Message::SettingsSearch),
        ]
        .spacing(8)
        .align_y(Vertical::Center),
    )
    .padding([0, 10])
    .max_width(520)
    .style(theme::address);

    let mut main = column![search].spacing(18);
    if app.restart_needed {
        main = main.push(
            container(
                row![
                    dot(WARN, 7.0),
                    text("Certains changements s'appliquent au prochain démarrage de Brawzer.").size(13).width(Length::Fill),
                    key_brass(text("Redémarrer").size(12)).on_press(Message::Restart),
                ]
                .spacing(10)
                .align_y(Vertical::Center),
            )
            .padding([8, 12])
            .style(theme::outlined),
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
    });

    row![
        nav,
        rule::vertical(1).style(theme::line),
        scrollable(container(main).padding(Padding { top: 20.0, right: 32.0, bottom: 40.0, left: 32.0 }).max_width(900))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::scroll),
    ]
    .into()
}

// ---------- Briques ----------

fn header<'a>(title: &'a str, lead: &'a str) -> Element<'a, Message> {
    column![text(title).font(SANS_SEMIBOLD).size(20), text(lead).size(13).color(MUTED)].spacing(4).into()
}

fn group<'a>(title: &'a str, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut col = column![
        rule::horizontal(1).style(theme::line),
        container(text(title.to_uppercase()).font(MONO_MEDIUM).size(10).color(FAINT)).padding(Padding { top: 14.0, bottom: 4.0, ..Padding::ZERO }),
    ];
    for r in rows {
        col = col.push(r);
    }
    col.into()
}

fn item<'a>(label: impl Into<String>, sub: Option<String>, control: Element<'a, Message>) -> Element<'a, Message> {
    let mut left = column![text(label.into()).size(13)].spacing(2);
    if let Some(sub) = sub {
        left = left.push(text(sub).size(11).color(MUTED));
    }
    container(row![left.width(Length::Fill), control].spacing(16).align_y(Vertical::Center)).padding([10, 0]).into()
}

fn toggle<'a>(app: &App, label: &'a str, sub: Option<&'a str>, key_name: &str, on: bool, edit: Edit) -> Element<'a, Message> {
    item(label, sub.map(str::to_owned), switch(app.switch_t(key_name, on), Message::Edit(edit)))
}

/// Fonctions prévues mais pas encore dans cette version : affichées comme telles, sans faux réglage.
fn planned<'a>(items: &[&'a str]) -> Element<'a, Message> {
    let mut col = column![text("PRÉVU").font(MONO_MEDIUM).size(10).color(FAINT)].spacing(6);
    for i in items {
        col = col.push(row![dot(LED_OFF, 6.0), text(*i).size(12).color(MUTED)].spacing(8).align_y(Vertical::Center));
    }
    container(col).padding(12).width(Length::Fill).style(theme::outlined).into()
}

// ---------- Sections ----------

fn general(app: &App) -> Element<'_, Message> {
    let engines: Vec<(SearchEngine, &str)> = SearchEngine::BUILT_IN.iter().map(|e| (e.clone(), e.name())).collect();
    column![
        header("Général", "Démarrage, moteur de recherche et téléchargements."),
        group(
            "Recherche",
            vec![item(
                "Moteur de recherche",
                Some("Utilisé par la barre d'adresse et la recherche Ctrl+T".into()),
                rocker(&engines, &app.settings.general.search_engine, |e| Message::Edit(Edit::SearchEngine(e)))
            )]
        ),
        group(
            "Démarrage",
            vec![toggle(
                app,
                "Restaurer la session",
                Some("Rouvre les onglets et les espaces au démarrage"),
                "restore",
                app.settings.general.restore_session,
                Edit::RestoreSession(!app.settings.general.restore_session)
            )]
        ),
        planned(&["Gestionnaire de téléchargements avec reprise et dossier par type de fichier"]),
    ]
    .spacing(18)
    .into()
}

fn appearance(app: &App) -> Element<'_, Message> {
    let a = &app.settings.appearance;
    column![
        header("Apparence", "Disposition, taille et mode sombre."),
        group(
            "Interface",
            vec![
                item(
                    "Disposition des onglets",
                    None,
                    rocker(&[(Layout::Top, "En haut"), (Layout::Sidebar, "Sidebar")], &a.layout, |l| Message::Edit(Edit::Layout(l)))
                ),
                item(
                    "Largeur de la sidebar",
                    Some("Aussi réglable en tirant sur son bord".into()),
                    knob_slider(brawzer_settings::Appearance::SIDEBAR_MIN..=brawzer_settings::Appearance::SIDEBAR_MAX, a.sidebar_width, " px", |v| {
                        Message::Edit(Edit::SidebarWidth(v))
                    })
                ),
                item(
                    "Taille de l'interface",
                    None,
                    knob_slider(brawzer_settings::Appearance::SCALE_MIN..=brawzer_settings::Appearance::SCALE_MAX, a.ui_scale, " %", |v| {
                        Message::Edit(Edit::UiScale(v))
                    })
                ),
                toggle(
                    app,
                    "Liseré à la couleur du site",
                    Some("Un trait de 2 px sur l'onglet actif"),
                    "tint",
                    a.site_tint_line,
                    Edit::TintLine(!a.site_tint_line)
                ),
                item(
                    "Animations",
                    None,
                    rocker(&[(Animations::None, "Aucune"), (Animations::Subtle, "Subtiles"), (Animations::Rich, "Riches")], &a.animations, |v| {
                        Message::Edit(Edit::Animations(v))
                    })
                ),
            ]
        ),
        group(
            "Mode sombre forcé",
            vec![item(
                "Appliquer",
                Some("Ladybird recalcule les couleurs des pages ; un site qui a son propre thème sombre l'affiche".into()),
                rocker(&[(ForceDark::Never, "Jamais"), (ForceDark::IfMissing, "Si absent"), (ForceDark::Always, "Toujours")], &a.force_dark, |v| {
                    Message::Edit(Edit::ForceDark(v))
                })
            )]
        ),
        planned(&["Intensité du mode sombre (dépend d'un réglage que Ladybird n'expose pas encore)", "Thèmes importables"]),
    ]
    .spacing(18)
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
                container(Space::new()).width(10).height(10).style(theme::fill(Color::from_rgb8(s.color.0, s.color.1, s.color.2))),
                switch(app.switch_t(&format!("cookies-{i}"), s.keep_session_cookies), Message::Edit(Edit::SpaceCookies(i, !s.keep_session_cookies)))
            ]
            .spacing(12)
            .align_y(Vertical::Center)
            .into(),
        ));
    }
    let mut pins = column![].spacing(4);
    for url in &app.settings.tabs.pins {
        pins = pins.push(text(url.clone()).font(MONO).size(12).color(MUTED));
    }
    column![
        header("Onglets et espaces", "Chaque espace a sa couleur. Un espace éphémère ne garde rien après sa fermeture."),
        group("Espaces", spaces),
        group("Panneaux épinglés", vec![container(pins).padding([10, 0]).into()]),
        planned(&[
            "Séparation complète des cookies entre deux espaces persistants",
            "Aperçu de lien (Maj+clic)",
            "Vue scindée",
            "Mise en veille des onglets inactifs",
            "Mode lecture et Picture-in-Picture",
        ]),
    ]
    .spacing(18)
    .into()
}

fn shield(app: &App) -> Element<'_, Message> {
    let s = &app.settings.shield;
    let cache = crate::blocker::cache();

    let mut groups = vec![
        header("Bouclier", "Bloque les pubs, y compris sur YouTube, et les trackers avant qu'ils ne se chargent."),
        group("Général", vec![toggle(app, "Activer le bouclier", None, "shield", s.enabled, Edit::ShieldEnabled(!s.enabled))]),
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
        groups.push(group(category.label(), rows));
    }

    let state = match &app.lists_state {
        ListsState::Idle => String::new(),
        ListsState::Updating => "Mise à jour en cours…".into(),
        ListsState::Done { downloaded, errors } if errors.is_empty() => format!("{downloaded} liste(s) mise(s) à jour"),
        ListsState::Done { downloaded, errors } => {
            format!("{downloaded} liste(s) mise(s) à jour, {} erreur(s) : {}", errors.len(), errors.join(" ; "))
        }
    };
    groups.push(group(
        "Listes",
        vec![
            item(
                "Mettre à jour maintenant",
                (!state.is_empty()).then_some(state),
                key(row![icon(Icon::Reload, 14.0, FG), text("Mettre à jour").size(12)].spacing(6).align_y(Vertical::Center))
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
        rules.push(item(rule.clone(), None, key(text("Retirer").size(12)).on_press(Message::RemoveRule(i)).into()));
    }
    if rules.is_empty() {
        rules.push(item("Aucune règle", Some("Ajoute-en depuis le bouclier d'un site (sélecteur CSS à masquer)".into()), Space::new().into()));
    }
    groups.push(group("Zappeur : règles personnelles", rules));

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
            .spacing(24),
        )
        .padding([12, 0])
        .into(),
    ];
    for (host, stats) in top.into_iter().take(8) {
        dash.push(item(
            host.clone(),
            Some(format!("{} pubs · {} trackers", stats.ads, stats.trackers)),
            text(stats.total().to_string()).font(MONO_MEDIUM).color(BRASS).into(),
        ));
    }
    groups.push(group("Tableau de bord (cette session)", dash));

    column(groups).spacing(18).into()
}

fn stat<'a>(value: String, label: &'a str) -> Element<'a, Message> {
    column![text(value).font(MONO_MEDIUM).size(22).color(BRASS), text(label).size(11).color(MUTED)].spacing(2).into()
}

fn privacy(app: &App) -> Element<'_, Message> {
    let p = &app.settings.privacy;
    column![
        header("Vie privée", "Protections réseau et anti-pistage."),
        group(
            "Protections",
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
                    "Nettoyage des URL",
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
    .spacing(18)
    .into()
}

fn dns(app: &App) -> Element<'_, Message> {
    let d = &app.settings.dns;
    let mut cards = row![].spacing(0);
    for (i, preset) in brawzer_privacy::dns::PRESETS.iter().enumerate() {
        let selected = d.provider == preset.provider;
        if i > 0 {
            cards = cards.push(rule::vertical(1).style(theme::line));
        }
        let card = column![
            row![
                dot(if selected { BRASS } else { LED_OFF }, 8.0),
                text(preset.name).font(SANS_SEMIBOLD).size(14).width(Length::Fill),
                text(preset.tag.to_uppercase()).font(MONO).size(10).color(FAINT)
            ]
            .spacing(8)
            .align_y(Vertical::Center),
            text(format!("{}:853", preset.host)).font(MONO).size(11).color(BRASS),
            text(preset.description).size(12).color(MUTED),
        ]
        .spacing(6);
        cards = cards.push(
            button(card)
                .padding(14)
                .width(Length::FillPortion(1))
                .style(move |t, s| {
                    let mut style = theme::item(false)(t, s);
                    if selected {
                        style.background = Some(theme::CHROME_2.into());
                    }
                    style.text_color = FG;
                    style
                })
                .on_press(Message::Edit(Edit::DnsProvider(preset.provider.clone()))),
        );
    }
    column![
        header("DNS chiffré", "Chiffre les requêtes DNS pour que ton fournisseur d'accès ne voie pas les sites que tu visites."),
        group("Général", vec![toggle(app, "Chiffrer le DNS", Some("DNS over TLS, port 853"), "dns", d.encrypted, Edit::DnsEncrypted(!d.encrypted))]),
        container(cards).style(theme::outlined),
        text("Descriptions des serveurs dnsforge.de à revérifier sur leur site.").size(11).color(WARN),
        planned(&["Serveur DNS personnalisé depuis cette page (possible dès maintenant dans settings.toml)"]),
    ]
    .spacing(18)
    .into()
}

fn proton_pass(app: &App) -> Element<'_, Message> {
    let p = &app.settings.proton_pass;
    let cli = std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|d| d.join("pass-cli").is_file()));
    column![
        header("Proton Pass", "Préremplissage des identifiants et des codes 2FA depuis ton coffre Proton Pass."),
        group(
            "État",
            vec![item(
                "Proton Pass CLI",
                Some(if cli {
                    "Détecté sur ce système".into()
                } else {
                    "Non détecté : installe l'outil en ligne de commande de Proton Pass".into()
                }),
                dot(if cli { theme::LED } else { LED_OFF }, 8.0)
            )]
        ),
        group(
            "Préférences",
            vec![
                toggle(
                    app,
                    "Préremplir automatiquement",
                    Some("Sur les pages de connexion reconnues"),
                    "autofill",
                    p.autofill,
                    Edit::PassAutofill(!p.autofill)
                ),
                toggle(app, "Copier le code 2FA après remplissage", None, "totp", p.copy_totp_after_fill, Edit::PassTotp(!p.copy_totp_after_fill)),
            ]
        ),
        planned(&["Préremplissage dans les pages (demande un accès aux formulaires que le pont avec Ladybird n'a pas encore)"]),
    ]
    .spacing(18)
    .into()
}

fn shortcuts(app: &App) -> Element<'_, Message> {
    let rows = Action::ALL
        .iter()
        .map(|a| {
            let keys = chord::display(app.settings.shortcuts.get(*a));
            let mut keycaps = row![].spacing(4);
            for k in keys {
                keycaps = keycaps.push(container(text(k).font(MONO_MEDIUM).size(11)).padding([2, 6]).style(theme::readout));
            }
            item(a.label(), None, keycaps.into())
        })
        .collect();
    column![
        header("Raccourcis", "Modifiables dans settings.toml, section [shortcuts]."),
        group("Clavier", rows),
        planned(&["Modification des raccourcis depuis cette page", "Mode Vim"]),
    ]
    .spacing(18)
    .into()
}

fn updates(app: &App) -> Element<'_, Message> {
    let u = &app.settings.updates;
    let (status, action): (String, Element<'_, Message>) = match &app.update_state {
        UpdateState::Idle => ("Pas encore vérifié".into(), key(text("Vérifier").size(12)).on_press(Message::CheckUpdates).into()),
        UpdateState::Checking => ("Vérification…".into(), key(text("Vérifier").size(12)).into()),
        UpdateState::UpToDate => ("Brawzer et Ladybird sont à jour".into(), key(text("Vérifier").size(12)).on_press(Message::CheckUpdates).into()),
        UpdateState::Available { version, ladybird, date } => (
            format!(
                "Disponible : Brawzer {version}{} ({date})",
                ladybird.as_ref().map(|l| format!(" · Ladybird {}", &l[..l.len().min(9)])).unwrap_or_default()
            ),
            key_brass(
                row![icon(Icon::Download, 14.0, Color::from_rgb8(0x2a, 0x1f, 0x0c)), text("Mettre à jour").size(12)]
                    .spacing(6)
                    .align_y(Vertical::Center),
            )
            .on_press(Message::InstallUpdate)
            .into(),
        ),
        UpdateState::Installing => ("Téléchargement et vérification…".into(), key_brass(text("Mise à jour…").size(12)).into()),
        UpdateState::Installed { version } => (
            format!("Brawzer {version} est installé. Redémarre pour l'utiliser."),
            key_brass(text("Redémarrer").size(12)).on_press(Message::Restart).into(),
        ),
        UpdateState::Failed(e) => (format!("Échec : {e}"), key(text("Réessayer").size(12)).on_press(Message::CheckUpdates).into()),
    };
    let installed =
        format!("Brawzer {} · Ladybird {} · moteur : {}", brawzer_updater::CURRENT_VERSION, brawzer_updater::LADYBIRD_COMMIT, app.engine.name());
    column![
        header("Mises à jour", "Brawzer et le moteur Ladybird sont compilés ensemble par la CI, publiés sur GitHub et vérifiés avant installation."),
        group("Version", vec![item(installed, Some(status), action)]),
        group(
            "Préférences",
            vec![
                toggle(app, "Vérifier automatiquement", Some("Au démarrage"), "autoupdate", u.auto_check, Edit::AutoCheckUpdates(!u.auto_check)),
                item(
                    "Canal",
                    Some("Nightly : le Ladybird le plus récent, moins testé".into()),
                    rocker(&[(Channel::Stable, "Testé"), (Channel::Nightly, "Nightly")], &u.channel, |c| Message::Edit(Edit::Channel(c)))
                ),
            ]
        ),
    ]
    .spacing(18)
    .into()
}
