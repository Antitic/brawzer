//! Vie privée.
//!
//! - [`clean_url`] retire les paramètres de pistage des liens et déballe les redirections.
//! - [`upgrade_to_https`] passe les adresses `http://` en `https://`.
//! - [`dns`] décrit les serveurs DNS chiffrés proposés (dnsforge.de) et leurs options Ladybird.
//! - [`fingerprint`] donne l'identité de navigateur commune utilisée par l'anti-fingerprinting.

use std::net::IpAddr;

use url::Url;

/// Paramètres de requête qui ne servent qu'à suivre l'utilisateur.
const TRACKING_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "igshid",
    "igsh",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "__hssc",
    "__hstc",
    "__hsfp",
    "hsCtaTracking",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_conv",
    "vero_id",
    "wickedid",
    "rb_clickid",
    "s_cid",
    "srsltid",
    "_openstat",
    "spm",
    "scm",
    "ncid",
    "sr_share",
    "ref_src",
    "ref_url",
    "cmpid",
    "ito",
];

/// Préfixes de paramètres de pistage (`utm_source`, `pk_campaign`…).
const TRACKING_PREFIXES: &[&str] = &["utm_", "pk_", "mtm_", "piwik_", "matomo_", "hmb_", "ga_", "_ga"];

/// Paramètres de pistage propres à un site : (suffixe d'hôte, paramètre).
const SITE_PARAMS: &[(&str, &str)] = &[
    ("youtube.com", "si"),
    ("youtu.be", "si"),
    ("youtube.com", "pp"),
    ("spotify.com", "si"),
    ("amazon.fr", "tag"),
    ("amazon.com", "tag"),
    ("twitter.com", "s"),
    ("twitter.com", "t"),
    ("x.com", "s"),
    ("x.com", "t"),
    ("instagram.com", "utm_medium"),
];

/// Redirecteurs connus : (hôte, chemin, paramètre qui contient la vraie destination).
const REDIRECTORS: &[(&str, &str, &str)] = &[
    ("www.google.com", "/url", "q"),
    ("www.google.com", "/url", "url"),
    ("www.google.fr", "/url", "q"),
    ("l.facebook.com", "/l.php", "u"),
    ("lm.facebook.com", "/l.php", "u"),
    ("l.instagram.com", "/", "u"),
    ("out.reddit.com", "/", "url"),
    ("www.youtube.com", "/redirect", "q"),
    ("t.umblr.com", "/redirect", "z"),
    ("steamcommunity.com", "/linkfilter/", "url"),
    ("slack-redir.net", "/link", "url"),
];

fn host_matches(host: &str, suffix: &str) -> bool {
    host == suffix || host.ends_with(&format!(".{suffix}"))
}

fn is_tracking_param(host: &str, name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    TRACKING_PARAMS.iter().any(|p| p.eq_ignore_ascii_case(name))
        || TRACKING_PREFIXES.iter().any(|p| lower.starts_with(p))
        || SITE_PARAMS.iter().any(|(h, p)| host_matches(host, h) && *p == name)
}

/// Nettoie une URL. Renvoie `None` si elle est déjà propre ou n'est pas une URL web.
pub fn clean_url(input: &str) -> Option<String> {
    let mut url = Url::parse(input).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }

    // Une redirection de pistage : on va directement à la destination, nettoyée elle aussi.
    for (host, path, param) in REDIRECTORS {
        if url.host_str() == Some(host)
            && url.path().starts_with(path)
            && let Some((_, target)) = url.query_pairs().find(|(k, _)| k == param)
            && let Ok(target) = Url::parse(&target)
            && matches!(target.scheme(), "http" | "https")
        {
            let target = target.to_string();
            return Some(clean_url(&target).unwrap_or(target));
        }
    }

    let host = url.host_str().unwrap_or_default().to_owned();
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let kept: Vec<&(String, String)> = pairs.iter().filter(|(k, _)| !is_tracking_param(&host, k)).collect();
    let fragment_is_tracking = url.fragment().is_some_and(|f| f.starts_with("utm_"));

    if kept.len() == pairs.len() && !fragment_is_tracking {
        return None;
    }
    if kept.is_empty() {
        url.set_query(None);
    } else {
        url.query_pairs_mut().clear().extend_pairs(kept.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    }
    if fragment_is_tracking {
        url.set_fragment(None);
    }
    Some(url.to_string())
}

/// Adresses qui restent en HTTP : machine locale, réseau privé, noms `.local`/`.lan`.
fn is_local(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || IpAddr::V6(ip).is_loopback(),
        Some(url::Host::Domain(d)) => {
            d == "localhost"
                || d.ends_with(".localhost")
                || d.ends_with(".local")
                || d.ends_with(".lan")
                || d.ends_with(".home.arpa")
                || !d.contains('.')
        }
        None => true,
    }
}

/// Passe une adresse `http://` en `https://`. Renvoie `None` si rien ne change.
pub fn upgrade_to_https(input: &str) -> Option<String> {
    let mut url = Url::parse(input).ok()?;
    if url.scheme() != "http" || is_local(&url) {
        return None;
    }
    url.set_scheme("https").ok()?;
    if url.port() == Some(80) {
        url.set_port(None).ok()?;
    }
    Some(url.to_string())
}

pub mod dns {
    //! Serveurs DNS chiffrés.
    //!
    //! Ladybird chiffre le DNS avec DNS over TLS (port 853). Les trois serveurs de
    //! dnsforge.de sont proposés par défaut.

    use brawzer_settings::{Dns, DnsProvider};

    pub struct Preset {
        pub provider: DnsProvider,
        pub name: &'static str,
        pub host: &'static str,
        pub tag: &'static str,
        pub description: &'static str,
    }

    // Descriptions à revérifier sur https://dnsforge.de avant chaque version.
    pub const PRESETS: [Preset; 3] = [
        Preset {
            provider: DnsProvider::DnsforgeNormal,
            name: "dnsforge Normal",
            host: "dnsforge.de",
            tag: "Conseillé",
            description: "Bloque les pubs, les trackers et les domaines malveillants. Le bon choix au quotidien.",
        },
        Preset {
            provider: DnsProvider::DnsforgeClean,
            name: "dnsforge Clean",
            host: "clean.dnsforge.de",
            tag: "Famille",
            description: "Comme Normal, et bloque en plus les contenus pour adultes. Pratique pour un poste familial.",
        },
        Preset {
            provider: DnsProvider::DnsforgeHard,
            name: "dnsforge Hard",
            host: "hard.dnsforge.de",
            tag: "Strict",
            description: "Le blocage le plus strict : beaucoup plus de domaines publicitaires et de télémétrie, quitte à casser certains sites.",
        },
    ];

    pub const DOT_PORT: u16 = 853;

    /// Hôte et port DNS over TLS du réglage, ou `None` pour le DNS du système.
    pub fn server(dns: &Dns) -> Option<(String, u16)> {
        if !dns.encrypted {
            return None;
        }
        match &dns.provider {
            DnsProvider::Custom { host, port } => Some((host.clone(), *port)),
            p => PRESETS.iter().find(|preset| &preset.provider == p).map(|preset| (preset.host.to_owned(), DOT_PORT)),
        }
    }

    /// Options de ligne de commande Ladybird correspondantes.
    pub fn ladybird_args(dns: &Dns) -> Vec<String> {
        match server(dns) {
            Some((host, port)) => vec!["--dot".into(), "--dns-server".into(), host, "--dns-port".into(), port.to_string()],
            None => Vec::new(),
        }
    }
}

pub mod fingerprint {
    //! Anti-fingerprinting.
    //!
    //! Le navigateur se présente avec une identité très répandue plutôt qu'avec celle,
    //! rare, de Ladybird, ce qui le rend moins reconnaissable d'un site à l'autre.

    /// Préréglage d'User-Agent de Ladybird utilisé quand l'anti-fingerprinting est actif.
    pub const USER_AGENT_PRESET: &str = "Chrome Linux Desktop";

    pub fn ladybird_args(enabled: bool) -> Vec<String> {
        if enabled { vec!["--user-agent-preset".into(), USER_AGENT_PRESET.into()] } else { Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brawzer_settings::{Dns, DnsProvider};

    #[test]
    fn removes_tracking_params() {
        assert_eq!(
            clean_url("https://news.fr/article?id=42&utm_source=tw&utm_medium=social&fbclid=abc").as_deref(),
            Some("https://news.fr/article?id=42")
        );
        assert_eq!(clean_url("https://shop.com/?gclid=1").as_deref(), Some("https://shop.com/"));
        assert_eq!(clean_url("https://www.youtube.com/watch?v=abc&si=XYZ").as_deref(), Some("https://www.youtube.com/watch?v=abc"));
        // `si` n'est un traceur que sur certains sites.
        assert_eq!(clean_url("https://example.com/?si=1"), None);
        assert_eq!(clean_url("https://example.com/?q=rust"), None);
        assert_eq!(clean_url("about:settings"), None);
    }

    #[test]
    fn unwraps_redirectors() {
        assert_eq!(clean_url("https://www.google.com/url?q=https://site.fr/page?utm_campaign=x&sa=D").as_deref(), Some("https://site.fr/page"));
        assert_eq!(clean_url("https://l.facebook.com/l.php?u=https%3A%2F%2Fexample.org%2F&h=AT0").as_deref(), Some("https://example.org/"));
    }

    #[test]
    fn https_upgrade() {
        assert_eq!(upgrade_to_https("http://example.com/a").as_deref(), Some("https://example.com/a"));
        assert_eq!(upgrade_to_https("http://example.com:80/").as_deref(), Some("https://example.com/"));
        assert_eq!(upgrade_to_https("https://example.com/"), None);
        assert_eq!(upgrade_to_https("http://localhost:8080/"), None);
        assert_eq!(upgrade_to_https("http://192.168.1.1/"), None);
        assert_eq!(upgrade_to_https("http://nas.local/"), None);
        assert_eq!(upgrade_to_https("http://routeur/"), None);
    }

    #[test]
    fn dns_args() {
        let mut d = Dns::default();
        assert_eq!(dns::ladybird_args(&d), ["--dot", "--dns-server", "dnsforge.de", "--dns-port", "853"]);
        d.provider = DnsProvider::DnsforgeHard;
        assert_eq!(dns::server(&d), Some(("hard.dnsforge.de".into(), 853)));
        d.provider = DnsProvider::Custom { host: "dns.quad9.net".into(), port: 853 };
        assert_eq!(dns::server(&d).unwrap().0, "dns.quad9.net");
        d.encrypted = false;
        assert!(dns::ladybird_args(&d).is_empty());
    }
}
