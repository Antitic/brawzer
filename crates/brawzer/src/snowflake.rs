//! Proxy Snowflake : prête une partie de ta connexion à des personnes dont l'accès à Internet est
//! censuré (projet Tor). Brawzer embarque le proxy officiel `snowflake-proxy` (libexec/) et affiche son activité.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Snowflake {
    child: Option<Child>,
    log: Arc<Mutex<Vec<String>>>,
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
        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
            let log = self.log.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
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
