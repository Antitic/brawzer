//! Ce que l'on tape dans la barre d'adresse ou dans la recherche Ctrl+T : une adresse, une
//! recherche, ou un raccourci de recherche (« bang ») comme `!yt chats`.

use brawzer_settings::SearchEngine;
use url::Url;

/// Raccourcis de recherche : `!yt`, `!w`… Traités localement, sans passer par un service tiers.
pub const BANGS: &[(&str, &str, &str)] = &[
    ("yt", "YouTube", "https://www.youtube.com/results?search_query={q}"),
    ("w", "Wikipédia", "https://fr.wikipedia.org/w/index.php?search={q}"),
    ("wen", "Wikipedia (anglais)", "https://en.wikipedia.org/w/index.php?search={q}"),
    ("gh", "GitHub", "https://github.com/search?q={q}"),
    ("crates", "crates.io", "https://crates.io/search?q={q}"),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q={q}"),
    ("sp", "Startpage", "https://www.startpage.com/do/search?q={q}"),
    ("b", "Brave Search", "https://search.brave.com/search?q={q}"),
    ("osm", "OpenStreetMap", "https://www.openstreetmap.org/search?query={q}"),
    ("r", "Reddit", "https://www.reddit.com/search/?q={q}"),
    ("wr", "WordReference", "https://www.wordreference.com/fren/{q}"),
];

/// Une page `about:` connue de Brawzer ou de Ladybird.
pub struct AboutPage {
    pub id: &'static str,
    pub default_name: &'static str,
    pub target: &'static str,
    pub label: &'static str,
}

pub const ABOUT_PAGES: [AboutPage; 7] = [
    AboutPage { id: "settings", default_name: "settings", target: "about:settings", label: "Réglages de Brawzer" },
    AboutPage { id: "tor", default_name: "tor", target: "about:settings#tor", label: "Tor : connexion, ponts" },
    AboutPage { id: "snowflakes", default_name: "snowflakes", target: "about:settings#snowflakes", label: "Proxy Snowflake" },
    AboutPage { id: "blank", default_name: "blank", target: "about:blank", label: "Page vide" },
    AboutPage { id: "history", default_name: "history", target: "about:settings#history", label: "Historique de navigation" },
    AboutPage { id: "support", default_name: "support", target: "about:support", label: "Informations techniques (Ladybird)" },
    AboutPage { id: "about", default_name: "about", target: "about:about", label: "Liste des pages about: (Ladybird)" },
];

/// Applique les noms personnalisés : `about:perso` mène à la page renommée, et l'ancien nom d'une page
/// renommée ne mène plus nulle part. Rend l'entrée telle quelle si elle ne concerne aucune page.
pub fn map_about(input: &str, names: &std::collections::BTreeMap<String, String>) -> String {
    let trimmed = input.trim();
    let Some(rest) = trimmed.get(..6).filter(|p| p.eq_ignore_ascii_case("about:")).map(|_| &trimmed[6..]) else {
        return input.to_owned();
    };
    let (name, fragment) = rest.split_once('#').map_or((rest, ""), |(n, f)| (n, f));
    let name = name.to_ascii_lowercase();
    for page in &ABOUT_PAGES {
        let custom = names.get(page.id).filter(|n| !n.is_empty());
        if custom.is_some_and(|c| c.eq_ignore_ascii_case(&name)) {
            return page.target.to_owned();
        }
        if custom.is_some() && page.default_name == name {
            return format!("about:{name}-renomme{}", if fragment.is_empty() { String::new() } else { format!("#{fragment}") });
        }
    }
    input.to_owned()
}

/// Préfixe interne d'une demande de téléchargement (`dl https://…` dans la barre d'adresse).
pub const DOWNLOAD_PREFIX: &str = "brzdl:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Une adresse à charger.
    Url(String),
    /// Une page interne de Brawzer (`about:settings`…).
    Internal(String),
}

impl Target {
    pub fn as_str(&self) -> &str {
        match self {
            Target::Url(u) | Target::Internal(u) => u,
        }
    }
}

fn encode(query: &str) -> String {
    url::form_urlencoded::byte_serialize(query.as_bytes()).collect()
}

fn search(template: &str, query: &str) -> String {
    template.replace("{q}", &encode(query.trim()))
}

/// L'adresse de recherche de cette saisie avec ce moteur.
pub fn search_url(engine: &SearchEngine, query: &str) -> String {
    search(engine.template(), query)
}

/// Cherche un bang au début ou à la fin : `!yt chats` ou `chats !yt`.
fn bang(input: &str) -> Option<String> {
    let words: Vec<&str> = input.split_whitespace().collect();
    let (name, rest) = match (words.first(), words.last()) {
        (Some(first), _) if first.starts_with('!') => (&first[1..], words[1..].join(" ")),
        (_, Some(last)) if last.starts_with('!') && words.len() > 1 => (&last[1..], words[..words.len() - 1].join(" ")),
        _ => return None,
    };
    let (_, _, template) = BANGS.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(name))?;
    Some(search(template, &rest))
}

fn looks_like_host(input: &str) -> bool {
    if input.contains(char::is_whitespace) || input.starts_with('.') || input.ends_with('.') {
        return false;
    }
    let host_part = input.split(['/', '?', '#']).next().unwrap_or("");
    let host =
        host_part.rsplit_once(':').filter(|(_, port)| port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty()).map_or(host_part, |(h, _)| h);
    if host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    let Some((_, tld)) = host.rsplit_once('.') else { return false };
    tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()) && host.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '.')
}

fn is_local(input: &str) -> bool {
    let host = input.split(['/', ':']).next().unwrap_or("");
    host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok()
}

/// Transforme la saisie en adresse à ouvrir.
pub fn resolve(input: &str, engine: &SearchEngine, https_only: bool, clean_urls: bool) -> Option<Target> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if input.eq_ignore_ascii_case("about:history") {
        return Some(Target::Internal("about:settings#history".into()));
    }
    if input.eq_ignore_ascii_case("about:tor") {
        return Some(Target::Internal("about:settings#tor".into()));
    }
    if input.eq_ignore_ascii_case("about:snowflakes") || input.eq_ignore_ascii_case("about:snowflake") {
        return Some(Target::Internal("about:settings#snowflakes".into()));
    }
    if input.starts_with("about:settings#") && !input.eq_ignore_ascii_case("about:settings#tor") && !input.eq_ignore_ascii_case("about:settings#snowflakes") {
        return Some(Target::Internal(input.to_ascii_lowercase()));
    }
    if input.eq_ignore_ascii_case("about:settings#tor") || input.eq_ignore_ascii_case("about:settings#snowflakes") || input.eq_ignore_ascii_case("about:settings#history") {
        return Some(Target::Internal(input.to_ascii_lowercase()));
    }
    if input.eq_ignore_ascii_case("about:settings") || input.starts_with("about:settings#") {
        return Some(Target::Internal(input.to_ascii_lowercase()));
    }
    if let Some(rest) = input.strip_prefix("dl ")
        && Url::parse(rest.trim()).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
    {
        return Some(Target::Url(format!("{DOWNLOAD_PREFIX}{}", rest.trim())));
    }
    if let Some(url) = bang(input) {
        return Some(Target::Url(url));
    }

    let raw = if let Some(url) = Url::parse(input).ok().filter(|u| matches!(u.scheme(), "http" | "https" | "file" | "about" | "data" | "view-source"))
    {
        url.to_string()
    } else if looks_like_host(input) {
        let scheme = if is_local(input) { "http" } else { "https" };
        match Url::parse(&format!("{scheme}://{input}")) {
            Ok(url) => url.to_string(),
            Err(_) => search(engine.template(), input),
        }
    } else {
        search(engine.template(), input)
    };

    let mut url = raw;
    if https_only && let Some(upgraded) = brawzer_privacy::upgrade_to_https(&url) {
        url = upgraded;
    }
    if clean_urls && let Some(cleaned) = brawzer_privacy::clean_url(&url) {
        url = cleaned;
    }
    Some(Target::Url(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(input: &str) -> String {
        resolve(input, &SearchEngine::DuckDuckGo, true, true).unwrap().as_str().to_owned()
    }

    #[test]
    fn addresses() {
        assert_eq!(r("ladybird.org"), "https://ladybird.org/");
        assert_eq!(r("github.com/Antitic/brawzer"), "https://github.com/Antitic/brawzer");
        assert_eq!(r("http://example.com"), "https://example.com/");
        assert_eq!(r("localhost:8080"), "http://localhost:8080/");
        assert_eq!(r("192.168.1.10/admin"), "http://192.168.1.10/admin");
        assert_eq!(r("https://news.fr/a?utm_source=x"), "https://news.fr/a");
    }

    #[test]
    fn searches() {
        assert_eq!(r("navigateur rust"), "https://duckduckgo.com/?q=navigateur+rust");
        assert_eq!(r("rust"), "https://duckduckgo.com/?q=rust");
        assert_eq!(r("version 1.2"), "https://duckduckgo.com/?q=version+1.2");
        assert_eq!(r("C++"), "https://duckduckgo.com/?q=C%2B%2B");
    }

    #[test]
    fn bangs() {
        assert_eq!(r("!yt chats mignons"), "https://www.youtube.com/results?search_query=chats+mignons");
        assert_eq!(r("Ladybird !w"), "https://fr.wikipedia.org/w/index.php?search=Ladybird");
        // Un bang inconnu reste une recherche.
        assert_eq!(r("!zzz test"), "https://duckduckgo.com/?q=%21zzz+test");
    }

    #[test]
    fn internal_pages() {
        assert_eq!(resolve("about:settings", &SearchEngine::Brave, true, true), Some(Target::Internal("about:settings".into())));
        assert_eq!(resolve("   ", &SearchEngine::Brave, true, true), None);
    }

    #[test]
    fn about_names_are_remapped() {
        let mut names = std::collections::BTreeMap::new();
        assert_eq!(map_about("about:tor", &names), "about:tor");
        names.insert("tor".to_owned(), "oignon".to_owned());
        assert_eq!(map_about("about:oignon", &names), "about:settings#tor");
        assert_eq!(map_about("about:tor", &names), "about:tor-renomme");
        assert_eq!(map_about("https://x.org", &names), "https://x.org");
    }
}
