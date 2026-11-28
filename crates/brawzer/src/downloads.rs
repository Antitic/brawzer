//! Gestionnaire de téléchargements : un fil par fichier, avec reprise si le serveur le permet.
//! La progression est lue par l'interface à chaque rafraîchissement.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Running,
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct Download {
    #[allow(dead_code)]
    pub url: String,
    pub path: PathBuf,
    pub received: u64,
    pub total: Option<u64>,
    pub state: State,
}

#[derive(Clone, Default)]
pub struct Downloads(Arc<Mutex<Vec<Download>>>);

impl Downloads {
    pub fn list(&self) -> Vec<Download> {
        self.0.lock().map(|l| l.clone()).unwrap_or_default()
    }

    pub fn active(&self) -> bool {
        self.list().iter().any(|d| d.state == State::Running)
    }

    pub fn cancel(&self, index: usize) {
        if let Ok(mut l) = self.0.lock()
            && let Some(d) = l.get_mut(index)
            && d.state == State::Running
        {
            d.state = State::Cancelled;
        }
    }

    /// Lance un téléchargement dans `dir`. Reprend un fichier `.part` existant.
    pub fn start(&self, url: &str, dir: &Path) {
        let name = file_name(url);
        let path = unique(dir, &name);
        let index = {
            let mut l = self.0.lock().unwrap();
            l.push(Download { url: url.to_owned(), path: path.clone(), received: 0, total: None, state: State::Running });
            l.len() - 1
        };
        let me = self.clone();
        let url = url.to_owned();
        std::thread::spawn(move || {
            let result = run(&me, index, &url, &path);
            if let Ok(mut l) = me.0.lock()
                && l[index].state == State::Running
            {
                l[index].state = match result {
                    Ok(()) => State::Done,
                    Err(e) => State::Failed(e),
                };
            }
        });
    }
}

fn run(me: &Downloads, index: usize, url: &str, path: &Path) -> Result<(), String> {
    let part = path.with_extension(format!("{}.part", path.extension().and_then(|e| e.to_str()).unwrap_or("")));
    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(None).build().into();
    let mut req = agent.get(url);
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let resp = req.call().map_err(|e| e.to_string())?;
    let resumed = resp.status().as_u16() == 206;
    let len = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    let offset = if resumed { have } else { 0 };
    if let Ok(mut l) = me.0.lock() {
        l[index].received = offset;
        l[index].total = len.map(|n| n + offset);
    }
    let mut file = std::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part).map_err(|e| e.to_string())?;
    let mut body = resp.into_body();
    let mut reader = body.as_reader();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        let mut l = me.0.lock().map_err(|_| "verrou".to_owned())?;
        if l[index].state == State::Cancelled {
            return Ok(());
        }
        l[index].received += n as u64;
    }
    drop(file);
    std::fs::rename(&part, path).map_err(|e| e.to_string())
}

fn file_name(url: &str) -> String {
    let name = url::Url::parse(url)
        .ok()
        .and_then(|u| u.path_segments().and_then(|mut s| s.next_back().map(str::to_owned)))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "telechargement".to_owned());
    name.chars().map(|c| if c == '/' || c == '\\' || c == '\0' { '_' } else { c }).collect()
}

fn unique(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() && !first.with_extension("part").exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_owned(), format!(".{e}")),
        None => (name.to_owned(), String::new()),
    };
    (1..).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|p| !p.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(file_name("https://a.b/c/d.zip?x=1"), "d.zip");
        assert_eq!(file_name("https://a.b/"), "telechargement");
    }

    #[test]
    fn downloads_a_file() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut c, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let _ = c.read(&mut buf);
            c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello").unwrap();
        });
        let d = std::env::temp_dir().join(format!("brz-dl2-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let dl = Downloads::default();
        dl.start(&format!("http://127.0.0.1:{port}/f.txt"), &d);
        for _ in 0..100 {
            if !dl.active() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(dl.list()[0].state, State::Done);
        assert_eq!(std::fs::read_to_string(d.join("f.txt")).unwrap(), "hello");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unique_names() {
        let d = std::env::temp_dir().join(format!("brz-dl-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "x").unwrap();
        assert_eq!(unique(&d, "a.txt"), d.join("a (1).txt"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
