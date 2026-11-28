//! Tor intégré : un client Arti (la version de Tor écrite en Rust) et un petit serveur SOCKS5 local.
//! Quand Tor est activé, Brawzer lance ce serveur avant le moteur et lui indique `ALL_PROXY=socks5h://…` :
//! toutes les requêtes du navigateur, DNS compris, passent par Tor.
//!
//! « Nouveau circuit » : les connexions ouvertes sont coupées et les suivantes utilisent un nouveau
//! groupe d'isolation, donc de nouveaux circuits.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use arti_client::config::pt::TransportConfigBuilder;
use arti_client::config::{BridgeConfigBuilder, CfgPath, TorClientConfigBuilder};
use arti_client::{IsolationToken, StreamPrefs, TorClient};
use futures::StreamExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::compat::FuturesAsyncReadCompatExt;

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Starting,
    /// Avancement du démarrage, de 0 à 100.
    Connecting(u8),
    Connected,
    Failed(String),
}

struct Shared {
    isolation: Mutex<IsolationToken>,
    /// Incrémenté à chaque nouveau circuit : les connexions plus anciennes se ferment.
    generation: tokio::sync::watch::Sender<u32>,
    status: Mutex<Status>,
    progress: AtomicU8,
    circuits: AtomicU32,
}

pub struct Tor {
    pub port: u16,
    shared: Arc<Shared>,
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("brawzer-tor").build().expect("runtime Tor"))
}

/// Dossier des programmes livrés avec Brawzer (`libexec/`).
fn libexec() -> Option<PathBuf> {
    let d = std::env::current_exe().ok()?.parent()?.parent()?.join("libexec");
    d.is_dir().then_some(d)
}

fn pt_path(name: &str) -> CfgPath {
    let bundled = libexec().map(|d| d.join(name)).filter(|p| p.is_file());
    CfgPath::new(bundled.map_or_else(|| name.to_owned(), |p| p.to_string_lossy().into_owned()))
}

/// Lignes de ponts valides (une par ligne, comme sur bridges.torproject.org ; `#` pour commenter).
pub fn bridge_lines(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_owned).collect()
}

fn build_config(dir: &Path, bridges: &[String]) -> Result<arti_client::TorClientConfig, String> {
    let mut b = TorClientConfigBuilder::from_directories(dir.join("state"), dir.join("cache"));
    if !bridges.is_empty() {
        for line in bridges {
            let bridge: BridgeConfigBuilder = line.parse().map_err(|e| format!("pont invalide « {line} » : {e}"))?;
            b.bridges().bridges().push(bridge);
        }
        // Un fournisseur de transport par programme : lyrebird (obfs4, meek, webtunnel) et snowflake.
        let mut lyrebird = TransportConfigBuilder::default();
        lyrebird
            .protocols(["obfs4", "meek_lite", "webtunnel", "scramblesuit", "obfs3"].iter().filter_map(|p| p.parse().ok()).collect())
            .path(pt_path("lyrebird"))
            .run_on_startup(true);
        b.bridges().transports().push(lyrebird);
        let mut snowflake = TransportConfigBuilder::default();
        snowflake.protocols(vec!["snowflake".parse().map_err(|e| format!("{e}"))?]).path(pt_path("snowflake-client")).run_on_startup(true);
        b.bridges().transports().push(snowflake);
    }
    b.build().map_err(|e| e.to_string())
}

static INSTANCE: OnceLock<Tor> = OnceLock::new();

/// Le Tor de cette session, s'il a été démarré (voir [`start_global`]).
pub fn get() -> Option<&'static Tor> {
    INSTANCE.get()
}

/// Démarre Tor pour toute la session et règle `ALL_PROXY` pour que Ladybird passe par lui.
/// À appeler avant de démarrer le moteur et avant tout autre fil.
pub fn start_global(data_dir: &Path, bridges: Vec<String>) -> Result<(), String> {
    let tor = Tor::start(data_dir, bridges)?;
    // SAFETY: appelé au tout début de `main`, avant que le moteur ou l'interface ne créent des fils.
    unsafe {
        std::env::set_var("ALL_PROXY", tor.proxy_url());
        std::env::set_var("all_proxy", tor.proxy_url());
        std::env::set_var("NO_PROXY", "localhost,127.0.0.1,::1");
        std::env::remove_var("HTTPS_PROXY");
        std::env::remove_var("https_proxy");
        std::env::remove_var("HTTP_PROXY");
        std::env::remove_var("http_proxy");
    }
    INSTANCE.set(tor).map_err(|_| "Tor est déjà démarré".to_owned())
}

impl Tor {
    /// Démarre Tor et son serveur SOCKS local. Rend la main tout de suite : la connexion au réseau
    /// se fait en arrière-plan, et les premières requêtes attendent qu'elle soit prête.
    pub fn start(data_dir: &Path, bridges: Vec<String>) -> Result<Tor, String> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let (tx, _) = tokio::sync::watch::channel(0u32);
        let shared = Arc::new(Shared {
            isolation: Mutex::new(IsolationToken::new()),
            generation: tx,
            status: Mutex::new(Status::Starting),
            progress: AtomicU8::new(0),
            circuits: AtomicU32::new(1),
        });
        let config = build_config(data_dir, &bridges)?;
        let sh = shared.clone();
        runtime().spawn(async move {
            let client = match TorClient::builder().config(config).create_unbootstrapped() {
                Ok(c) => c,
                Err(e) => {
                    *sh.status.lock().unwrap() = Status::Failed(e.to_string());
                    return;
                }
            };
            *sh.status.lock().unwrap() = Status::Connecting(0);
            // Suivi de l'avancement.
            let watcher = client.clone();
            let sh2 = sh.clone();
            tokio::spawn(async move {
                let mut events = watcher.bootstrap_events();
                while let Some(s) = events.next().await {
                    let pct = (s.as_frac() * 100.0) as u8;
                    sh2.progress.store(pct, Ordering::Relaxed);
                    let mut st = sh2.status.lock().unwrap();
                    if matches!(*st, Status::Failed(_)) {
                        break;
                    }
                    if s.ready_for_traffic() {
                        *st = Status::Connected;
                    } else if let Some(b) = s.blocked() {
                        *st = Status::Failed(b.to_string());
                    } else {
                        *st = Status::Connecting(pct);
                    }
                }
            });
            let boot = client.clone();
            tokio::spawn(async move {
                let _ = boot.bootstrap().await;
            });
            let Ok(listener) = TcpListener::from_std(listener) else { return };
            while let Ok((sock, _)) = listener.accept().await {
                let (client, sh) = (client.clone(), sh.clone());
                tokio::spawn(async move {
                    let _ = serve(sock, client, sh).await;
                });
            }
        });
        Ok(Tor { port, shared })
    }

    pub fn proxy_url(&self) -> String {
        format!("socks5h://127.0.0.1:{}", self.port)
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().map(|s| s.clone()).unwrap_or(Status::Starting)
    }

    /// Nouveau circuit : coupe les connexions ouvertes et change de groupe d'isolation.
    pub fn new_circuit(&self) {
        if let Ok(mut t) = self.shared.isolation.lock() {
            *t = IsolationToken::new();
        }
        self.shared.circuits.fetch_add(1, Ordering::Relaxed);
        self.shared.generation.send_modify(|g| *g += 1);
    }

    pub fn circuits(&self) -> u32 {
        self.shared.circuits.load(Ordering::Relaxed)
    }
}

/// Une connexion SOCKS5 (sans authentification, commande CONNECT).
async fn serve(mut sock: TcpStream, client: Arc<TorClient<tor_rtcompat::PreferredRuntime>>, sh: Arc<Shared>) -> std::io::Result<()> {
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, m.to_owned());
    let mut head = [0u8; 2];
    sock.read_exact(&mut head).await?;
    if head[0] != 5 {
        return Err(bad("pas du SOCKS5"));
    }
    let mut methods = vec![0u8; head[1] as usize];
    sock.read_exact(&mut methods).await?;
    sock.write_all(&[5, 0]).await?;
    let mut req = [0u8; 4];
    sock.read_exact(&mut req).await?;
    if req[1] != 1 {
        sock.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Err(bad("commande non prise en charge"));
    }
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            sock.read_exact(&mut a).await?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        3 => {
            let mut n = [0u8; 1];
            sock.read_exact(&mut n).await?;
            let mut name = vec![0u8; n[0] as usize];
            sock.read_exact(&mut name).await?;
            String::from_utf8(name).map_err(|_| bad("nom invalide"))?
        }
        4 => {
            let mut a = [0u8; 16];
            sock.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => return Err(bad("adresse inconnue")),
    };
    let mut port = [0u8; 2];
    sock.read_exact(&mut port).await?;
    let port = u16::from_be_bytes(port);

    let token = *sh.isolation.lock().map_err(|_| bad("verrou"))?;
    let mut prefs = StreamPrefs::new();
    prefs.set_isolation(token);
    let mut generation = sh.generation.subscribe();
    generation.mark_unchanged();
    let stream = match client.connect_with_prefs((host.as_str(), port), &prefs).await {
        Ok(s) => s,
        Err(_) => {
            sock.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            return Ok(());
        }
    };
    sock.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    let mut stream = stream.compat();
    tokio::select! {
        _ = tokio::io::copy_bidirectional(&mut sock, &mut stream) => {}
        _ = generation.changed() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socks_listener_answers_greeting() {
        use std::io::{Read, Write};
        let dir = std::env::temp_dir().join(format!("brz-tor-{}", std::process::id()));
        let tor = Tor::start(&dir, vec![]).expect("démarrage");
        let mut c = std::net::TcpStream::connect(("127.0.0.1", tor.port)).unwrap();
        c.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        c.write_all(&[5, 1, 0]).unwrap();
        let mut reply = [0u8; 2];
        c.read_exact(&mut reply).unwrap();
        assert_eq!(reply, [5, 0]);
        tor.new_circuit();
        assert_eq!(tor.circuits(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_bridge_is_reported() {
        let dir = std::env::temp_dir().join("brz-tor-bad");
        assert!(build_config(&dir, &["pas un pont".to_owned()]).is_err());
    }

    #[test]
    fn bridge_lines_skip_comments_and_blanks() {
        let t = "# mes ponts\n\n  Bridge obfs4 192.0.2.1:443 AAAA cert=x iat-mode=0  \n";
        assert_eq!(bridge_lines(t), vec!["Bridge obfs4 192.0.2.1:443 AAAA cert=x iat-mode=0".to_owned()]);
    }
}
