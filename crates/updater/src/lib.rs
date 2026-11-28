//! Mise à jour de Brawzer et du moteur Ladybird.
//!
//! La CI publie sur GitHub une release par version, avec :
//! - `brawzer-<version>-linux-x86_64.tar.gz` : Brawzer et le moteur Ladybird compilés ensemble ;
//! - `release.json` : la version, le commit de Ladybird et la date ;
//! - `SHA256SUMS` : les empreintes des fichiers ;
//! - `SHA256SUMS.minisig` : la signature minisign de `SHA256SUMS`, si la CI a une clé.
//!
//! L'installation se fait dans `~/.local/share/brawzer/versions/<version>/`. Le lien
//! `current` pointe sur la version active et change de façon atomique : une mise à jour
//! interrompue laisse l'ancienne version intacte, et elle reste disponible pour revenir en arrière.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use brawzer_settings::Channel;
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const REPOSITORY: &str = "Antitic/brawzer";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Commit de Ladybird avec lequel ce binaire a été compilé (fourni par la CI).
pub const LADYBIRD_COMMIT: &str = match option_env!("BRAWZER_LADYBIRD_COMMIT") {
    Some(c) => c,
    None => "inconnu",
};
/// Clé publique minisign des releases (fournie par la CI). Sans clé, seules les empreintes SHA-256 sont vérifiées.
pub const MINISIGN_PUBLIC_KEY: Option<&str> = option_env!("BRAWZER_MINISIGN_PUBKEY");

const ARCH: &str = std::env::consts::ARCH;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("impossible de joindre GitHub : {0}")]
    Network(String),
    #[error("réponse inattendue de GitHub : {0}")]
    BadResponse(String),
    #[error("la release {0} n'a pas de paquet pour linux-{ARCH}")]
    NoAsset(String),
    #[error("le fichier téléchargé ne correspond pas à son empreinte SHA-256")]
    ChecksumMismatch,
    #[error("signature de la release invalide : {0}")]
    BadSignature(String),
    #[error("archive refusée : chemin dangereux {0}")]
    UnsafeArchive(String),
    #[error("erreur de fichier ({path}) : {source}")]
    Io { path: PathBuf, source: io::Error },
}

fn io_err(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |source| Error::Io { path: path.to_owned(), source }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: semver::Version,
    pub tag: String,
    pub prerelease: bool,
    pub published_at: String,
    pub package: Asset,
    pub checksums: Option<Asset>,
    pub signature: Option<Asset>,
    pub metadata: Option<Asset>,
}

/// Contenu de `release.json`.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub ladybird_commit: String,
    pub date: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent(concat!("Brawzer/", env!("CARGO_PKG_VERSION")))
        // Certificats du système : fonctionne aussi derrière un proxy d'entreprise.
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into()
}

pub fn package_name(version: &semver::Version) -> String {
    format!("brawzer-{version}-linux-{ARCH}.tar.gz")
}

/// Choisit la release à installer parmi la réponse de l'API GitHub.
fn pick_release(json: &str, channel: Channel) -> Result<Option<Release>, Error> {
    let releases: Vec<GhRelease> = serde_json::from_str(json).map_err(|e| Error::BadResponse(e.to_string()))?;
    let mut best: Option<Release> = None;
    for r in releases {
        if r.draft || (r.prerelease && channel == Channel::Stable) {
            continue;
        }
        let Ok(version) = semver::Version::parse(r.tag_name.trim_start_matches('v')) else { continue };
        let find = |name: &str| {
            r.assets.iter().find(|a| a.name == name).map(|a| Asset { name: a.name.clone(), url: a.browser_download_url.clone(), size: a.size })
        };
        let Some(package) = find(&package_name(&version)) else { continue };
        let release = Release {
            tag: r.tag_name.clone(),
            prerelease: r.prerelease,
            published_at: r.published_at.clone().unwrap_or_default(),
            checksums: find("SHA256SUMS"),
            signature: find("SHA256SUMS.minisig"),
            metadata: find("release.json"),
            package,
            version,
        };
        if best.as_ref().is_none_or(|b| release.version > b.version) {
            best = Some(release);
        }
    }
    Ok(best)
}

/// Cherche une version plus récente que celle en cours. `None` : déjà à jour.
pub fn check(channel: Channel) -> Result<Option<Release>, Error> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases?per_page=30");
    let json = agent()
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| Error::Network(e.to_string()))?
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))?;
    let current = semver::Version::parse(CURRENT_VERSION).expect("version du paquet valide");
    Ok(pick_release(&json, channel)?.filter(|r| r.version > current))
}

pub fn fetch_info(release: &Release) -> Result<Option<ReleaseInfo>, Error> {
    let Some(meta) = &release.metadata else { return Ok(None) };
    let text = fetch_text(&meta.url)?;
    serde_json::from_str(&text).map(Some).map_err(|e| Error::BadResponse(e.to_string()))
}

fn fetch_text(url: &str) -> Result<String, Error> {
    agent().get(url).call().map_err(|e| Error::Network(e.to_string()))?.body_mut().read_to_string().map_err(|e| Error::Network(e.to_string()))
}

/// Dossiers d'installation.
#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    /// `~/.local/share/brawzer`.
    pub fn default_root() -> Option<Self> {
        directories::ProjectDirs::from("", "", "brawzer").map(|d| Self { root: d.data_dir().to_owned() })
    }

    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn version_dir(&self, version: &semver::Version) -> PathBuf {
        self.versions().join(version.to_string())
    }

    pub fn current_link(&self) -> PathBuf {
        self.root.join("current")
    }

    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }

    /// Le binaire à lancer après une mise à jour.
    pub fn current_binary(&self) -> PathBuf {
        self.current_link().join("bin/brawzer")
    }
}

/// Progression d'un téléchargement : (octets reçus, taille totale).
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64);

/// Télécharge, vérifie et installe une release. Ne touche pas à la version en cours
/// d'exécution : le changement prend effet au redémarrage.
pub fn install(release: &Release, layout: &Layout, progress: Progress<'_>) -> Result<PathBuf, Error> {
    let downloads = layout.downloads();
    fs::create_dir_all(&downloads).map_err(io_err(&downloads))?;
    let archive = downloads.join(&release.package.name);

    download(&release.package, &archive, progress)?;

    let checksums = release.checksums.as_ref().map(|a| fetch_text(&a.url)).transpose()?;
    if let Some(sums) = &checksums {
        if let (Some(key), Some(sig)) = (MINISIGN_PUBLIC_KEY, &release.signature) {
            verify_signature(key, sums.as_bytes(), &fetch_text(&sig.url)?)?;
        } else if MINISIGN_PUBLIC_KEY.is_some() {
            return Err(Error::BadSignature("la release n'est pas signée".into()));
        }
        let expected = expected_checksum(sums, &release.package.name).ok_or(Error::ChecksumMismatch)?;
        if sha256_file(&archive)? != expected {
            let _ = fs::remove_file(&archive);
            return Err(Error::ChecksumMismatch);
        }
    } else if MINISIGN_PUBLIC_KEY.is_some() {
        return Err(Error::BadSignature("la release n'a pas de fichier SHA256SUMS".into()));
    }

    let target = layout.version_dir(&release.version);
    let staging = target.with_extension("partial");
    let _ = fs::remove_dir_all(&staging);
    extract(&archive, &staging)?;
    let _ = fs::remove_dir_all(&target);
    fs::rename(&staging, &target).map_err(io_err(&target))?;
    activate(layout, &release.version)?;
    let _ = fs::remove_file(&archive);
    prune(layout, &release.version, 2);
    Ok(target)
}

fn download(asset: &Asset, dest: &Path, progress: Progress<'_>) -> Result<(), Error> {
    let mut response = agent().get(&asset.url).call().map_err(|e| Error::Network(e.to_string()))?;
    let mut reader = response.body_mut().as_reader();
    let tmp = dest.with_extension("download");
    let mut file = fs::File::create(&tmp).map_err(io_err(&tmp))?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut received = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| Error::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(io_err(&tmp))?;
        received += n as u64;
        progress(received, asset.size);
    }
    file.sync_all().map_err(io_err(&tmp))?;
    fs::rename(&tmp, dest).map_err(io_err(dest))
}

fn verify_signature(public_key: &str, data: &[u8], signature: &str) -> Result<(), Error> {
    let key = minisign_verify::PublicKey::from_base64(public_key.trim()).map_err(|e| Error::BadSignature(e.to_string()))?;
    let sig = minisign_verify::Signature::decode(signature).map_err(|e| Error::BadSignature(e.to_string()))?;
    key.verify(data, &sig, false).map_err(|e| Error::BadSignature(e.to_string()))
}

/// L'empreinte attendue d'un fichier dans un `SHA256SUMS` (format `sha256sum`).
pub fn expected_checksum(sums: &str, file_name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == file_name).then(|| hash.to_ascii_lowercase())
    })
}

pub fn sha256_file(path: &Path) -> Result<String, Error> {
    let mut file = fs::File::open(path).map_err(io_err(path))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(io_err(path))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Extrait l'archive en refusant tout chemin qui sortirait du dossier cible.
fn extract(archive: &Path, dest: &Path) -> Result<(), Error> {
    let file = fs::File::open(archive).map_err(io_err(archive))?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    fs::create_dir_all(dest).map_err(io_err(dest))?;
    for entry in tar.entries().map_err(io_err(archive))? {
        let mut entry = entry.map_err(io_err(archive))?;
        let path = entry.path().map_err(io_err(archive))?.into_owned();
        if path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(Error::UnsafeArchive(path.display().to_string()));
        }
        if let Some(link) = entry.link_name().map_err(io_err(archive))?
            // Les liens relatifs restent possibles (bibliothèques partagées) : `unpack_in` vérifie
            // déjà qu'aucune écriture ne sort du dossier cible.
            && (link.is_absolute()
                || (entry.header().entry_type().is_hard_link() && link.components().any(|c| matches!(c, Component::ParentDir))))
        {
            return Err(Error::UnsafeArchive(link.display().to_string()));
        }
        entry.unpack_in(dest).map_err(io_err(dest))?;
    }
    Ok(())
}

/// Fait pointer `current` sur cette version, de façon atomique.
pub fn activate(layout: &Layout, version: &semver::Version) -> Result<(), Error> {
    let link = layout.current_link();
    let tmp = layout.root.join("current.new");
    let _ = fs::remove_file(&tmp);
    let target = Path::new("versions").join(version.to_string());
    std::os::unix::fs::symlink(&target, &tmp).map_err(io_err(&tmp))?;
    fs::rename(&tmp, &link).map_err(io_err(&link))
}

/// Versions installées, de la plus récente à la plus ancienne.
pub fn installed_versions(layout: &Layout) -> Vec<semver::Version> {
    let mut versions: Vec<_> = fs::read_dir(layout.versions())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| semver::Version::parse(&e.file_name().to_string_lossy()).ok())
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    versions
}

/// Garde la version active et les `keep` plus récentes, supprime les autres.
fn prune(layout: &Layout, active: &semver::Version, keep: usize) {
    for old in installed_versions(layout).into_iter().filter(|v| v != active).skip(keep.saturating_sub(1)) {
        let _ = fs::remove_dir_all(layout.version_dir(&old));
    }
}

/// Remplace le processus courant par la version installée.
pub fn restart(layout: &Layout) -> io::Error {
    use std::os::unix::process::CommandExt;
    std::process::Command::new(layout.current_binary()).args(std::env::args_os().skip(1)).exec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gh_json() -> String {
        let pkg = |v: &str| format!(r#"{{"name":"brawzer-{v}-linux-{ARCH}.tar.gz","browser_download_url":"https://x/{v}","size":10}}"#);
        format!(
            r#"[
            {{"tag_name":"v0.3.0","draft":true,"prerelease":false,"assets":[{}]}},
            {{"tag_name":"v0.2.1-nightly.5","draft":false,"prerelease":true,"assets":[{}]}},
            {{"tag_name":"v0.2.0","draft":false,"prerelease":false,"published_at":"2026-11-27","assets":[{},{{"name":"SHA256SUMS","browser_download_url":"https://x/sums","size":1}}]}},
            {{"tag_name":"v0.1.5","draft":false,"prerelease":false,"assets":[]}}
        ]"#,
            pkg("0.3.0"),
            pkg("0.2.1-nightly.5"),
            pkg("0.2.0")
        )
    }

    #[test]
    fn picks_by_channel() {
        let stable = pick_release(&gh_json(), Channel::Stable).unwrap().unwrap();
        assert_eq!(stable.version.to_string(), "0.2.0");
        assert!(stable.checksums.is_some());
        let nightly = pick_release(&gh_json(), Channel::Nightly).unwrap().unwrap();
        assert_eq!(nightly.version.to_string(), "0.2.1-nightly.5");
    }

    #[test]
    fn checksum_lookup() {
        let sums = "abc123  brawzer-1.0.0-linux-x86_64.tar.gz\nDEF *release.json\n";
        assert_eq!(expected_checksum(sums, "release.json").as_deref(), Some("def"));
        assert_eq!(expected_checksum(sums, "brawzer-1.0.0-linux-x86_64.tar.gz").as_deref(), Some("abc123"));
        assert_eq!(expected_checksum(sums, "autre"), None);
    }

    fn make_archive(path: &Path, entries: &[(&str, &[u8])]) {
        let file = fs::File::create(path).unwrap();
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(file, flate2::Compression::fast()));
        for (name, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            // set_path refuse « .. » : on écrit le nom brut pour simuler une archive malveillante.
            let bytes = name.as_bytes();
            header.as_old_mut().name[..bytes.len()].copy_from_slice(bytes);
            header.set_cksum();
            builder.append(&header, *data).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn extract_and_activate() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout { root: dir.path().to_owned() };
        let archive = dir.path().join("a.tar.gz");
        make_archive(&archive, &[("bin/brawzer", b"#!/bin/sh\n")]);
        let v = semver::Version::parse("1.2.3").unwrap();
        fs::create_dir_all(layout.versions()).unwrap();
        extract(&archive, &layout.version_dir(&v)).unwrap();
        activate(&layout, &v).unwrap();
        assert_eq!(fs::read(layout.current_binary()).unwrap(), b"#!/bin/sh\n");
        assert_eq!(installed_versions(&layout), vec![v]);
        assert_eq!(sha256_file(&archive).unwrap().len(), 64);
    }

    #[test]
    fn refuses_path_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("evil.tar.gz");
        make_archive(&archive, &[("../evil", b"x")]);
        assert!(matches!(extract(&archive, &dir.path().join("out")), Err(Error::UnsafeArchive(_))));
        assert!(!dir.path().join("evil").exists());
    }

    #[test]
    fn prune_keeps_recent() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout { root: dir.path().to_owned() };
        for v in ["0.1.0", "0.2.0", "0.3.0", "0.4.0"] {
            fs::create_dir_all(layout.versions().join(v)).unwrap();
        }
        let active = semver::Version::parse("0.4.0").unwrap();
        prune(&layout, &active, 2);
        let left: Vec<String> = installed_versions(&layout).iter().map(|v| v.to_string()).collect();
        assert_eq!(left, ["0.4.0", "0.3.0"]);
    }
}
