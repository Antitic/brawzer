//! Blocage des pubs YouTube.
//!
//! Les listes bloquent les requêtes publicitaires, mais YouTube sert ses pubs depuis les
//! mêmes serveurs que ses vidéos. Il faut donc retirer les pubs des réponses du lecteur
//! dans la page elle-même : c'est le rôle de ce script, injecté sur les pages YouTube.

use url::Url;

pub const SCRIPT: &str = include_str!("../scripts/youtube.js");

const HOSTS: &[&str] = &["youtube.com", "youtube-nocookie.com"];

/// Le script à injecter dans cette page, si c'est une page YouTube.
pub fn script_for(page_url: &str) -> Option<&'static str> {
    let url = Url::parse(page_url).ok()?;
    let host = url.host_str()?;
    HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))).then_some(SCRIPT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_youtube_only() {
        assert!(script_for("https://www.youtube.com/watch?v=x").is_some());
        assert!(script_for("https://m.youtube.com/").is_some());
        assert!(script_for("https://music.youtube.com/").is_some());
        assert!(script_for("https://www.youtube-nocookie.com/embed/x").is_some());
        assert!(script_for("https://notyoutube.com/").is_none());
        assert!(script_for("https://youtube.com.evil.example/").is_none());
        assert!(script_for("pas une url").is_none());
    }

    #[test]
    fn script_is_guarded() {
        assert!(SCRIPT.contains("__brawzerYouTube"));
    }
}
