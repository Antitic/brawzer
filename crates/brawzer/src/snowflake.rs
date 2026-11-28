//! Proxy Snowflake : prête une partie de ta connexion à des personnes dont l'accès à Internet est
//! censuré (projet Tor). Brawzer embarque le proxy officiel `snowflake-proxy` (libexec/) et affiche son activité.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// Chiffres cumulés depuis le lancement du proxy, lus dans ses bilans horaires.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub connections: u64,
    pub down_bytes: u64,
    pub up_bytes: u64,
    pub nat: Option<String>,
    pub reports: u32,
}

#[derive(Default)]
pub struct Snowflake {
    child: Option<Child>,
    log: Arc<Mutex<Vec<String>>>,
    stats: Arc<Mutex<Stats>>,
    started: Option<std::time::Instant>,
}

fn bytes(value: f64, unit: &str) -> u64 {
    let k = match unit.to_ascii_uppercase().as_str() {
        "KB" | "KIB" => 1e3,
        "MB" | "MIB" => 1e6,
        "GB" | "GIB" => 1e9,
        "TB" | "TIB" => 1e12,
        _ => 1.0,
    };
    (value * k) as u64
}

/// « ↓ 1.5 MB » → octets.
fn after_arrow(line: &str, arrow: char) -> Option<u64> {
    let rest = line.split(arrow).nth(1)?.trim_start();
    let mut parts = rest.split_whitespace();
    let value: f64 = parts.next()?.trim_end_matches(',').parse().ok()?;
    Some(bytes(value, parts.next().unwrap_or("B").trim_end_matches([',', '.'])))
}

/// Met à jour les chiffres avec une ligne du journal du proxy.
pub fn parse_line(line: &str, stats: &mut Stats) {
    if let Some(i) = line.find("there were ") {
        let n = line[i + 11..].split_whitespace().next().and_then(|v| v.parse::<u64>().ok());
        if let Some(n) = n {
            stats.connections += n;
            stats.down_bytes += after_arrow(line, '↓').unwrap_or(0);
            stats.up_bytes += after_arrow(line, '↑').unwrap_or(0);
            stats.reports += 1;
        }
    }
    if let Some(i) = line.find("NAT type: ") {
        stats.nat = line[i + 10..].split_whitespace().next().map(str::to_owned);
    }
}

/// Le proxy livré avec Brawzer (`libexec/snowflake-proxy`), sinon un `snowflake-proxy` du système.
pub fn program() -> Option<std::path::PathBuf> {
    let bundled = std::env::current_exe().ok().and_then(|e| e.parent()?.parent().map(|p| p.join("libexec/snowflake-proxy")));
    if let Some(b) = bundled.filter(|b| b.is_file()) {
        return Some(b);
    }
    system_program()
}

fn system_program() -> Option<std::path::PathBuf> {
    let mut dirs: Vec<_> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(home).join(".local/share/brawzer"));
    }
    dirs.iter().flat_map(|d| [d.join("snowflake-proxy"), d.join("proxy")]).find(|p| p.is_file() && p.file_name().is_some_and(|n| n == "snowflake-proxy" || p.parent().is_some_and(|d| d.ends_with("brawzer"))))
}

impl Snowflake {
    pub fn running(&mut self) -> bool {
        match self.child.as_mut().map(Child::try_wait) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                false
            }
            None => false,
        }
    }

    pub fn start(&mut self) -> Result<(), String> {
        if self.running() {
            return Ok(());
        }
        let program = program().ok_or("le proxy Snowflake est introuvable")?;
        let mut child = Command::new(program).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        self.log.lock().map(|mut l| l.clear()).ok();
        self.stats.lock().map(|mut s| *s = Stats::default()).ok();
        self.started = Some(std::time::Instant::now());
        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
            let log = self.log.clone();
            let stats = self.stats.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    if let Ok(mut s) = stats.lock() {
                        parse_line(&line, &mut s);
                    }
                    if let Ok(mut l) = log.lock() {
                        l.push(line);
                        let n = l.len();
                        if n > 200 {
                            l.drain(..n - 200);
                        }
                    }
                }
            });
        }
        self.child = Some(child);
        Ok(())
    }

    pub fn stats(&self) -> Stats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn uptime(&self) -> Option<std::time::Duration> {
        self.started.map(|t| t.elapsed())
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    /// La dernière ligne de bilan du proxy (« In the last 1h0m0s, there were N connections… »).
    pub fn summary(&self) -> Option<String> {
        self.log.lock().ok()?.iter().rev().find(|l| l.contains("connections")).map(|l| l.splitn(3, ' ').last().unwrap_or(l).trim().to_owned())
    }

    pub fn last_line(&self) -> Option<String> {
        self.log.lock().ok()?.last().cloned()
    }
}

impl Drop for Snowflake {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hourly_report() {
        let mut s = Stats::default();
        parse_line("2026/11/28 10:00:00 In the last 1h0m0s, there were 5 completed successful connections. Traffic Relayed ↓ 1.5 MB, ↑ 300 KB.", &mut s);
        parse_line("2026/11/28 11:00:00 In the last 1h0m0s, there were 2 completed successful connections. Traffic Relayed ↓ 500 KB, ↑ 20 KB.", &mut s);
        parse_line("NAT type: restricted", &mut s);
        assert_eq!((s.connections, s.down_bytes, s.up_bytes, s.reports), (7, 2_000_000, 320_000, 2));
        assert_eq!(s.nat.as_deref(), Some("restricted"));
    }
}
