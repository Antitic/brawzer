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

/// Un identifiant du coffre intégré, avec les adresses où il sert.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub urls: Vec<String>,
    pub username: String,
    pub password: String,
}

fn vault_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    let data = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    Some(data.join("brawzer/vault.json"))
}

fn load_vault() -> Vec<Entry> {
    vault_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_vault(entries: &[Entry]) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let p = vault_path().ok_or("dossier personnel introuvable")?;
    std::fs::create_dir_all(p.parent().ok_or("chemin invalide")?).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(entries).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // Lisible par toi seul.
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, p).map_err(|e| e.to_string())
}

/// Tous les identifiants enregistrés pour ce site.
pub fn lookup_all(host: &str) -> Result<Vec<Credentials>, String> {
    let mut out: Vec<Credentials> = Vec::new();
    for e in load_vault().into_iter().filter(|e| e.urls.iter().any(|u| host_matches(u, host))) {
        let c = Credentials { username: e.username, password: e.password };
        if !out.contains(&c) {
            out.push(c);
        }
    }
    Ok(out)
}

pub fn lookup(host: &str) -> Result<Credentials, String> {
    lookup_all(host)?.into_iter().next().ok_or_else(|| format!("aucun identifiant pour {host}"))
}

/// Ajoute un identifiant au coffre.
pub fn save(host: &str, c: &Credentials) -> Result<(), String> {
    let mut all = load_vault();
    all.push(Entry { urls: vec![format!("https://{host}")], username: c.username.clone(), password: c.password.clone() });
    save_vault(&all)
}

/// Importe un export de Proton Pass (JSON ou CSV) ou de la plupart des gestionnaires (CSV avec url, username, password).
pub fn import(path: &str) -> Result<usize, String> {
    let text = std::fs::read_to_string(path.trim()).map_err(|e| format!("{path} : {e}"))?;
    let new: Vec<Entry> = if text.trim_start().starts_with(['{', '[']) {
        let json: Value = serde_json::from_str(&text).map_err(|e| format!("JSON illisible : {e}"))?;
        let mut out = Vec::new();
        extract(&json, &mut out);
        out
    } else {
        parse_csv(&text)
    };
    if new.is_empty() {
        return Err("aucun identifiant trouvé dans ce fichier".into());
    }
    let mut all = load_vault();
    let mut added = 0;
    for e in new {
        if !all.contains(&e) {
            all.push(e);
            added += 1;
        }
    }
    save_vault(&all)?;
    Ok(added)
}

fn extract(v: &Value, out: &mut Vec<Entry>) {
    match v {
        Value::Object(map) => {
            let mut urls = vec![];
            let (mut user, mut pass) = (None, None);
            collect(v, &mut urls, &mut user, &mut pass);
            if let Some(p) = pass {
                out.push(Entry { urls, username: user.unwrap_or_default(), password: p });
                return;
            }
            map.values().for_each(|c| extract(c, out));
        }
        Value::Array(a) => a.iter().for_each(|c| extract(c, out)),
        _ => {}
    }
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut field, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => row.push(std::mem::take(&mut field)),
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            ('\r', false) => {}
            (c, _) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn parse_csv(text: &str) -> Vec<Entry> {
    let rows = csv_rows(text);
    let Some(head) = rows.first() else { return Vec::new() };
    let col = |names: &[&str]| head.iter().position(|h| names.iter().any(|n| h.trim().eq_ignore_ascii_case(n)));
    let (url, user, email, pass) = (col(&["url", "login_uri", "website"]), col(&["username", "login_username"]), col(&["email"]), col(&["password", "login_password"]));
    let Some(pass) = pass else { return Vec::new() };
    rows[1..]
        .iter()
        .filter_map(|r| {
            let get = |i: Option<usize>| i.and_then(|i| r.get(i)).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
            let password = get(Some(pass))?;
            let username = get(user).or_else(|| get(email)).unwrap_or_default();
            Some(Entry { urls: get(url).into_iter().collect(), username, password })
        })
        .collect()
}

fn host_matches(value: &str, host: &str) -> bool {
    let h = url::Url::parse(value).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_else(|| value.to_owned());
    let h = h.trim_start_matches("www.");
    let host = host.trim_start_matches("www.");
    !h.is_empty() && (h == host || host.ends_with(&format!(".{h}")))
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
                        } else if k == "password" || k == "itempassword" {
                            *pass = Some(s.clone());
                        } else if (k.contains("username") || k.contains("email")) && (user.is_none() || k.contains("username")) {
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
    fn imports_proton_json_and_csv() {
        let json: Value = serde_json::from_str(
            r#"{"vaults":{"v":{"items":[{"data":{"type":"login","content":{"itemUsername":"me","itemEmail":"me@x.org","password":"s3cret","urls":["https://www.github.com/login"]}}}]}}}"#,
        )
        .unwrap();
        let mut out = Vec::new();
        extract(&json, &mut out);
        assert_eq!(out, vec![Entry { urls: vec!["https://www.github.com/login".into()], username: "me".into(), password: "s3cret".into() }]);
        let csv = "type,name,url,email,username,password,note\nlogin,GH,https://github.com,a@b.c,,\"p,w\"\"d\",\n";
        let e = parse_csv(csv);
        assert_eq!(e[0].username, "a@b.c");
        assert_eq!(e[0].password, "p,w\"d");
        assert!(host_matches(&e[0].urls[0], "gist.github.com"));
    }

    #[test]
    fn script_is_valid_js() {
        let s = fill_script(&Credentials { username: "a\"b".into(), password: "p'\n".into() });
        assert!(s.contains("\"a\\\"b\""));
    }
}
