//! Routeur local du navigateur : un petit serveur SOCKS5 par où passent toutes les requêtes de Ladybird
//! (`ALL_PROXY=socks5h://…`). Il se connecte soit directement (noms résolus par DNS-over-TLS si dnsforge
//! est choisi), soit par Tor (client Arti intégré, la version de Tor écrite en Rust). On bascule de l'un à
//! l'autre à chaud, sans redémarrer. Quand Tor est actif, rien ne sort jamais en direct.
//!
//! « Nouveau circuit » : les connexions ouvertes sont coupées et les suivantes utilisent un nouveau
//! groupe d'isolation, donc de nouveaux circuits.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
    /// Tor est désactivé : connexions directes.
    Off,
    Starting,
    /// Avancement du démarrage, de 0 à 100.
    Connecting(u8),
    Connected,
    Failed(String),
}

type Client = Arc<TorClient<tor_rtcompat::PreferredRuntime>>;

struct Shared {
    on: AtomicBool,
    client: Mutex<Option<Client>>,
    data_dir: PathBuf,
    /// Serveur DNS-over-TLS (hôte, port) pour les connexions directes.
    dot: Option<(String, u16)>,
    isolation: Mutex<IsolationToken>,
    /// Incrémenté à chaque nouveau circuit ou changement de mode : les connexions ouvertes se ferment.
    generation: tokio::sync::watch::Sender<u32>,
    status: Mutex<Status>,
    circuits: AtomicU32,
    dns_cache: Mutex<HashMap<String, (std::time::Instant, IpAddr)>>,
}

pub struct Tor {
    pub port: u16,
    shared: Arc<Shared>,
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("brawzer-net").build().expect("runtime réseau"))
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
    let mut b = TorClientConfigBuilder::from_directories(dir.join("tor/state"), dir.join("tor/cache"));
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

/// Le routeur de cette session, s'il a démarré (voir [`start_global`]).
pub fn get() -> Option<&'static Tor> {
    INSTANCE.get()
}

/// Démarre le routeur et règle `ALL_PROXY` pour que Ladybird passe par lui. À appeler avant de démarrer
/// le moteur et avant tout autre fil. `tor_on` : démarrer directement en mode Tor.
pub fn start_global(data_dir: &Path, tor_on: bool, bridges: Vec<String>, dot: Option<(String, u16)>) -> Result<(), String> {
    let tor = Tor::start(data_dir, dot)?;
    // SAFETY: appelé au tout début de `main`, avant que le moteur ou l'interface ne créent des fils.
    unsafe {
        std::env::set_var("ALL_PROXY", tor.proxy_url());
        std::env::set_var("all_proxy", tor.proxy_url());
        std::env::set_var("NO_PROXY", "localhost,127.0.0.1,::1");
        for v in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
            std::env::remove_var(v);
        }
    }
    if tor_on {
        tor.set_enabled(true, bridges)?;
    }
    INSTANCE.set(tor).map_err(|_| "routeur déjà démarré".to_owned())
}

impl Tor {
    /// Démarre le serveur SOCKS local (Tor désactivé).
    pub fn start(data_dir: &Path, dot: Option<(String, u16)>) -> Result<Tor, String> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let (tx, _) = tokio::sync::watch::channel(0u32);
        let shared = Arc::new(Shared {
            on: AtomicBool::new(false),
            client: Mutex::new(None),
            data_dir: data_dir.to_owned(),
            dot,
            isolation: Mutex::new(IsolationToken::new()),
            generation: tx,
            status: Mutex::new(Status::Off),
            circuits: AtomicU32::new(1),
            dns_cache: Mutex::new(HashMap::new()),
        });
        let sh = shared.clone();
        runtime().spawn(async move {
            let Ok(listener) = TcpListener::from_std(listener) else { return };
            while let Ok((sock, _)) = listener.accept().await {
                let sh = sh.clone();
                tokio::spawn(async move {
                    let _ = serve(sock, sh).await;
                });
            }
        });
        Ok(Tor { port, shared })
    }

    pub fn proxy_url(&self) -> String {
        format!("socks5h://127.0.0.1:{}", self.port)
    }

    pub fn status(&self) -> Status {
        if !self.shared.on.load(Ordering::Relaxed) {
            return Status::Off;
        }
        self.shared.status.lock().map(|s| s.clone()).unwrap_or(Status::Starting)
    }

    /// Active ou désactive Tor à chaud. Les connexions ouvertes sont coupées : les pages se rechargent.
    pub fn set_enabled(&self, on: bool, bridges: Vec<String>) -> Result<(), String> {
        if on {
            if self.shared.client.lock().map_err(|_| "verrou")?.is_none() {
                spawn_client(&self.shared, &bridges)?;
            }
            self.shared.on.store(true, Ordering::Relaxed);
        } else {
            self.shared.on.store(false, Ordering::Relaxed);
            *self.shared.status.lock().map_err(|_| "verrou")? = Status::Off;
        }
        self.shared.generation.send_modify(|g| *g += 1);
        Ok(())
    }

    /// Reconstruit le client Tor avec de nouveaux ponts (si Tor est actif).
    pub fn apply_bridges(&self, bridges: Vec<String>) -> Result<(), String> {
        *self.shared.client.lock().map_err(|_| "verrou")? = None;
        if self.shared.on.load(Ordering::Relaxed) {
            spawn_client(&self.shared, &bridges)?;
            self.shared.generation.send_modify(|g| *g += 1);
        }
        Ok(())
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

/// Crée le client Tor (sans se connecter) et lance sa connexion au réseau en arrière-plan.
fn spawn_client(sh: &Arc<Shared>, bridges: &[String]) -> Result<(), String> {
    let config = build_config(&sh.data_dir, bridges)?;
    let _guard = runtime().enter();
    let client = TorClient::builder().config(config).create_unbootstrapped().map_err(|e| e.to_string())?;
    *sh.client.lock().map_err(|_| "verrou")? = Some(client.clone());
    *sh.status.lock().map_err(|_| "verrou")? = Status::Connecting(0);
    let mut events = client.bootstrap_events();
    let sh2 = sh.clone();
    runtime().spawn(async move {
        while let Some(s) = events.next().await {
            let pct = (s.as_frac() * 100.0) as u8;
            let Ok(mut st) = sh2.status.lock() else { break };
            *st = if s.ready_for_traffic() {
                Status::Connected
            } else if let Some(b) = s.blocked() {
                Status::Failed(b.to_string())
            } else {
                Status::Connecting(pct)
            };
        }
    });
    runtime().spawn(async move {
        let _ = client.bootstrap().await;
    });
    Ok(())
}

/// Une connexion SOCKS5 (sans authentification, commande CONNECT).
async fn serve(mut sock: TcpStream, sh: Arc<Shared>) -> std::io::Result<()> {
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, m.to_owned());
    let fail = |code: u8| [5, code, 0, 1, 0, 0, 0, 0, 0, 0];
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
        sock.write_all(&fail(7)).await?;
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

    let mut generation = sh.generation.subscribe();
    generation.mark_unchanged();
    if sh.on.load(Ordering::Relaxed) {
        // Mode Tor : jamais de repli en direct.
        let client = sh.client.lock().ok().and_then(|c| c.clone());
        let Some(client) = client else {
            sock.write_all(&fail(1)).await?;
            return Ok(());
        };
        let token = *sh.isolation.lock().map_err(|_| bad("verrou"))?;
        let mut prefs = StreamPrefs::new();
        prefs.set_isolation(token);
        let Ok(stream) = client.connect_with_prefs((host.as_str(), port), &prefs).await else {
            sock.write_all(&fail(5)).await?;
            return Ok(());
        };
        sock.write_all(&fail(0)).await?;
        let mut stream = stream.compat();
        tokio::select! {
            _ = tokio::io::copy_bidirectional(&mut sock, &mut stream) => {}
            _ = generation.changed() => {}
        }
    } else {
        let target = async {
            let ip = resolve(&sh, &host).await?;
            tokio::time::timeout(std::time::Duration::from_secs(20), TcpStream::connect((ip, port))).await.map_err(|_| bad("délai dépassé"))?
        };
        let Ok(mut stream) = target.await else {
            sock.write_all(&fail(4)).await?;
            return Ok(());
        };
        sock.write_all(&fail(0)).await?;
        tokio::select! {
            _ = tokio::io::copy_bidirectional(&mut sock, &mut stream) => {}
            _ = generation.changed() => {}
        }
    }
    Ok(())
}

async fn resolve(sh: &Shared, host: &str) -> std::io::Result<IpAddr> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(ip);
    }
    if host.eq_ignore_ascii_case("localhost") {
        return Ok(IpAddr::from([127, 0, 0, 1]));
    }
    let key = host.to_ascii_lowercase();
    if let Some((at, ip)) = sh.dns_cache.lock().ok().and_then(|c| c.get(&key).cloned())
        && at.elapsed() < std::time::Duration::from_secs(300)
    {
        return Ok(ip);
    }
    let ip = match &sh.dot {
        Some((server, port)) => dot_lookup(server, *port, host).await?,
        None => tokio::net::lookup_host((host, 0)).await?.next().ok_or_else(|| std::io::Error::other("nom introuvable"))?.ip(),
    };
    if let Ok(mut c) = sh.dns_cache.lock() {
        c.insert(key, (std::time::Instant::now(), ip));
    }
    Ok(ip)
}

fn tls() -> &'static tokio_rustls::TlsConnector {
    static TLS: OnceLock<tokio_rustls::TlsConnector> = OnceLock::new();
    TLS.get_or_init(|| {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("versions TLS")
            .with_root_certificates(roots)
            .with_no_client_auth();
        tokio_rustls::TlsConnector::from(Arc::new(config))
    })
}

/// Résolution DNS-over-TLS (RFC 7858) : une requête A, puis AAAA si besoin.
async fn dot_lookup(server: &str, port: u16, name: &str) -> std::io::Result<IpAddr> {
    let tcp = tokio::time::timeout(std::time::Duration::from_secs(10), TcpStream::connect((server, port)))
        .await
        .map_err(|_| std::io::Error::other("serveur DNS injoignable"))??;
    let sni = rustls::pki_types::ServerName::try_from(server.to_owned()).map_err(|e| std::io::Error::other(e.to_string()))?;
    let mut conn = tls().connect(sni, tcp).await?;
    for qtype in [1u16, 28] {
        let q = dns_query(name, qtype)?;
        conn.write_all(&(q.len() as u16).to_be_bytes()).await?;
        conn.write_all(&q).await?;
        let mut len = [0u8; 2];
        conn.read_exact(&mut len).await?;
        let mut reply = vec![0u8; u16::from_be_bytes(len) as usize];
        conn.read_exact(&mut reply).await?;
        if let Some(ip) = dns_answer(&reply, qtype) {
            return Ok(ip);
        }
    }
    Err(std::io::Error::other(format!("{name} : aucune adresse")))
}

fn dns_query(name: &str, qtype: u16) -> std::io::Result<Vec<u8>> {
    let mut q = vec![0x42, 0x52, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(std::io::Error::other("nom de domaine invalide"));
        }
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&qtype.to_be_bytes());
    q.extend_from_slice(&1u16.to_be_bytes());
    Ok(q)
}

/// Première adresse du type demandé dans une réponse DNS.
fn dns_answer(m: &[u8], qtype: u16) -> Option<IpAddr> {
    if m.len() < 12 || m[3] & 0x0f != 0 {
        return None;
    }
    let (qd, an) = (u16::from_be_bytes([m[4], m[5]]), u16::from_be_bytes([m[6], m[7]]));
    let skip_name = |mut i: usize| -> Option<usize> {
        loop {
            let b = *m.get(i)?;
            if b & 0xc0 == 0xc0 {
                return Some(i + 2);
            }
            if b == 0 {
                return Some(i + 1);
            }
            i += 1 + b as usize;
        }
    };
    let mut i = 12;
    for _ in 0..qd {
        i = skip_name(i)? + 4;
    }
    for _ in 0..an {
        i = skip_name(i)?;
        let t = u16::from_be_bytes([*m.get(i)?, *m.get(i + 1)?]);
        let len = u16::from_be_bytes([*m.get(i + 8)?, *m.get(i + 9)?]) as usize;
        let data = m.get(i + 10..i + 10 + len)?;
        if t == qtype {
            match (t, data.len()) {
                (1, 4) => return Some(IpAddr::from([data[0], data[1], data[2], data[3]])),
                (28, 16) => return Some(IpAddr::from(<[u8; 16]>::try_from(data).ok()?)),
                _ => {}
            }
        }
        i += 10 + len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socks_listener_answers_greeting() {
        use std::io::{Read, Write};
        let dir = std::env::temp_dir().join(format!("brz-tor-{}", std::process::id()));
        let tor = Tor::start(&dir, None).expect("démarrage");
        let mut c = std::net::TcpStream::connect(("127.0.0.1", tor.port)).unwrap();
        c.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        c.write_all(&[5, 1, 0]).unwrap();
        let mut reply = [0u8; 2];
        c.read_exact(&mut reply).unwrap();
        assert_eq!(reply, [5, 0]);
        tor.new_circuit();
        assert_eq!(tor.circuits(), 2);
        assert_eq!(tor.status(), Status::Off);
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

    #[test]
    fn dns_packets() {
        let q = dns_query("example.org", 1).unwrap();
        assert_eq!(&q[12..], b"\x07example\x03org\x00\x00\x01\x00\x01");
        // Réponse : question + un CNAME ignoré + un A.
        let mut r = vec![0x42, 0x52, 0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0];
        r.extend_from_slice(&q[12..]);
        r.extend_from_slice(&[0xc0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 2, 0xc0, 12]);
        r.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
        assert_eq!(dns_answer(&r, 1), Some(IpAddr::from([93, 184, 216, 34])));
        assert_eq!(dns_answer(&r, 28), None);
    }
}
