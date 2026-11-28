//! Moteur factice : pas de rendu, mais une navigation crédible (titre, URL, chargement),
//! pour développer et tester l'interface sans Ladybird.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::{Engine, Event, EventSink, KeyEvent, MouseEvent, ViewId};

struct View {
    history: Vec<String>,
    index: usize,
}

pub struct Stub {
    sink: EventSink,
    next_id: AtomicU64,
    views: Mutex<HashMap<ViewId, View>>,
}

pub fn start(sink: EventSink) -> Arc<dyn Engine> {
    let stub = Arc::new(Stub { sink, next_id: AtomicU64::new(1), views: Mutex::new(HashMap::new()) });
    (stub.sink)(Event::Ready);
    stub
}

fn title_for(url: &str) -> String {
    url.split("://").nth(1).and_then(|rest| rest.split('/').next()).filter(|h| !h.is_empty()).unwrap_or(url).trim_start_matches("www.").to_owned()
}

impl Stub {
    fn show(&self, view: ViewId, url: String) {
        (self.sink)(Event::LoadStart { view });
        (self.sink)(Event::Url { view, url: url.clone() });
        (self.sink)(Event::Title { view, title: title_for(&url) });
        (self.sink)(Event::LoadFinish { view, url });
    }
}

impl Engine for Stub {
    fn create_view(&self, _width: u32, _height: u32, _private: bool) -> ViewId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.views.lock().unwrap().insert(id, View { history: Vec::new(), index: 0 });
        id
    }

    fn close_view(&self, view: ViewId) {
        self.views.lock().unwrap().remove(&view);
    }

    fn load(&self, view: ViewId, url: &str) {
        {
            let mut views = self.views.lock().unwrap();
            let Some(v) = views.get_mut(&view) else { return };
            if !v.history.is_empty() {
                v.history.truncate(v.index + 1);
            }
            v.history.push(url.to_owned());
            v.index = v.history.len() - 1;
        }
        self.show(view, url.to_owned());
    }

    fn traverse_history(&self, view: ViewId, delta: i32) {
        let url = {
            let mut views = self.views.lock().unwrap();
            let Some(v) = views.get_mut(&view) else { return };
            let target = v.index as i64 + delta as i64;
            if target < 0 || target >= v.history.len() as i64 {
                return;
            }
            v.index = target as usize;
            v.history[v.index].clone()
        };
        self.show(view, url);
    }

    fn reload(&self, view: ViewId) {
        let url = self.views.lock().unwrap().get(&view).and_then(|v| v.history.get(v.index).cloned());
        if let Some(url) = url {
            self.show(view, url);
        }
    }

    fn stop(&self, _view: ViewId) {}
    fn resize(&self, _view: ViewId, _width: u32, _height: u32, _scale: f64) {}
    fn set_visible(&self, _view: ViewId, _visible: bool) {}
    fn mouse(&self, _view: ViewId, _event: MouseEvent) {}
    fn key(&self, _view: ViewId, _event: KeyEvent) {}
    fn run_javascript(&self, _view: ViewId, _script: &str) {}
    fn set_force_dark(&self, _view: ViewId, _enabled: bool) {}
    fn set_force_dark_default(&self, _enabled: bool) {}
    fn set_shield_for_site(&self, _host: &str, _enabled: bool) {}

    fn name(&self) -> &'static str {
        "moteur factice (Ladybird non compilé)"
    }

    fn renders_pages(&self) -> bool {
        false
    }

    fn quit(&self) {
        (self.sink)(Event::Exited { code: 0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn navigation_history() {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let engine = start(Box::new(move |e| tx.lock().unwrap().send(e).unwrap()));
        let v = engine.create_view(800, 600, false);
        engine.load(v, "https://www.example.com/a");
        engine.load(v, "https://rust-lang.org/");
        engine.traverse_history(v, -1);
        let urls: Vec<String> = rx.try_iter().filter_map(|e| if let Event::LoadFinish { url, .. } = e { Some(url) } else { None }).collect();
        assert_eq!(urls, ["https://www.example.com/a", "https://rust-lang.org/", "https://www.example.com/a"]);
        assert_eq!(title_for("https://www.example.com/a"), "example.com");
    }
}
