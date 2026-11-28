//! Proton Pass : récupère l'identifiant d'un site avec l'outil en ligne de commande de Proton Pass
//! et prépare le script qui remplit le formulaire de la page.
//!
//! La commande est celle de `proton_pass.command` (par défaut `pass-cli item list --output json`).
//! Elle doit afficher du JSON ; on y cherche, partout, un objet qui a une adresse du site, un
//! identifiant (`username`/`email`) et un `password`, sans dépendre de la forme exacte.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

pub fn lookup(command: &str, host: &str) -> Result<Credentials, String> {
    lookup_all(command, host)?.into_iter().next().ok_or_else(|| format!("aucun identifiant pour {host}"))
}

/// Tous les identifiants enregistrés pour ce site.
pub fn lookup_all(command: &str, host: &str) -> Result<Vec<Credentials>, String> {
    let mut parts = command.split_whitespace();
    let program = parts.next().ok_or("commande vide")?;
    let out = std::process::Command::new(program)
        .args(parts)
        .output()
        .map_err(|e| format!("{program} : {e} (Proton Pass CLI est-il installé et connecté ?)"))?;
    if !out.status.success() {
        return Err(format!("{program} : {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let json: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("sortie illisible : {e}"))?;
    let mut all = Vec::new();
    find_all(&json, host, &mut all);
    Ok(all)
}

/// Enregistre un nouvel identifiant avec `save_command` (lancée par `sh -c`, valeurs dans l'environnement).
pub fn save(command: &str, host: &str, c: &Credentials) -> Result<(), String> {
    let out = std::process::Command::new("sh")
        .arg("-c")
        .arg(command)
        .env("BRZ_HOST", host)
        .env("BRZ_USER", &c.username)
        .env("BRZ_PASS", &c.password)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
}

fn host_matches(value: &str, host: &str) -> bool {
    let h = url::Url::parse(value).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_else(|| value.to_owned());
    let h = h.trim_start_matches("www.");
    let host = host.trim_start_matches("www.");
    !h.is_empty() && (h == host || host.ends_with(&format!(".{h}")))
}

#[cfg(test)]
fn find(v: &Value, host: &str) -> Option<Credentials> {
    let mut all = Vec::new();
    find_all(v, host, &mut all);
    all.into_iter().next()
}

fn find_all(v: &Value, host: &str, out: &mut Vec<Credentials>) {
    match v {
        Value::Object(map) => {
            let mut urls = vec![];
            let (mut user, mut pass) = (None, None);
            collect(v, &mut urls, &mut user, &mut pass);
            if let (Some(u), Some(p)) = (user, pass)
                && urls.iter().any(|x| host_matches(x, host))
            {
                let c = Credentials { username: u, password: p };
                if !out.contains(&c) {
                    out.push(c);
                }
                return;
            }
            map.values().for_each(|c| find_all(c, host, out));
        }
        Value::Array(items) => items.iter().for_each(|c| find_all(c, host, out)),
        _ => {}
    }
}

/// Parcourt un élément pour y trouver ses adresses, son identifiant et son mot de passe.
fn collect(v: &Value, urls: &mut Vec<String>, user: &mut Option<String>, pass: &mut Option<String>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                let k = k.to_ascii_lowercase();
                match val {
                    Value::String(s) if !s.is_empty() => {
                        if k.contains("url") || k.contains("website") || k == "urls" {
                            urls.push(s.clone());
                        } else if k == "password" {
                            *pass = Some(s.clone());
                        } else if (k == "username" || k == "email") && (user.is_none() || k == "username") {
                            *user = Some(s.clone());
                        }
                    }
                    _ if k.contains("url") || k.contains("website") => collect_strings(val, urls),
                    _ => collect(val, urls, user, pass),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|c| collect(c, urls, user, pass)),
        _ => {}
    }
}

fn collect_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|c| collect_strings(c, out)),
        Value::Object(m) => m.values().for_each(|c| collect_strings(c, out)),
        _ => {}
    }
}

/// Script qui remplit le champ de mot de passe de la page et l'identifiant qui le précède.
pub fn fill_script(c: &Credentials) -> String {
    let user = serde_json::to_string(&c.username).unwrap_or_default();
    let pass = serde_json::to_string(&c.password).unwrap_or_default();
    format!(
        r#"((u,p)=>{{const set=(e,v)=>{{const s=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;s.call(e,v);e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}))}};
const ins=[...document.querySelectorAll('input')].filter(i=>i.type!=='hidden'&&i.offsetParent!==null);
const pw=ins.find(i=>i.type==='password');
const us=ins.filter(i=>['text','email','tel',''].includes(i.type)&&(!pw||(i.compareDocumentPosition(pw)&Node.DOCUMENT_POSITION_FOLLOWING))).pop()||ins.find(i=>['text','email'].includes(i.type));
if(us)set(us,u);if(pw)set(pw,p)}})({user},{pass});"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_credentials_in_nested_json() {
        let json: Value = serde_json::from_str(
            r#"{"items":[{"id":1,"content":{"login":{"urls":["https://example.org"],"username":"a","password":"x"}}},
                {"id":2,"content":{"login":{"urls":["https://www.github.com/login"],"email":"me@x.org","username":"me","password":"s3cret"}}}]}"#,
        )
        .unwrap();
        assert_eq!(find(&json, "github.com"), Some(Credentials { username: "me".into(), password: "s3cret".into() }));
        assert_eq!(find(&json, "gist.github.com").map(|c| c.password), Some("s3cret".into()));
        assert_eq!(find(&json, "other.com"), None);
    }

    #[test]
    fn script_is_valid_js() {
        let s = fill_script(&Credentials { username: "a\"b".into(), password: "p'\n".into() });
        assert!(s.contains("\"a\\\"b\""));
    }
}
