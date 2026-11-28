//! Le vrai moteur : Ladybird, par le pont C++ de `bridge/`.

use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::Arc;

use crate::{Config, Cursor, Engine, Event, EventSink, Frame, KeyEvent, MouseEvent, ViewId};

#[repr(C)]
struct Callbacks {
    user: *mut c_void,
    ready: extern "C" fn(*mut c_void),
    frame: extern "C" fn(*mut c_void, u64, *const u8, i32, i32, i32),
    title: extern "C" fn(*mut c_void, u64, *const c_char),
    url: extern "C" fn(*mut c_void, u64, *const c_char),
    load_start: extern "C" fn(*mut c_void, u64),
    load_finish: extern "C" fn(*mut c_void, u64, *const c_char),
    new_view: extern "C" fn(*mut c_void, u64, u64),
    blocked: extern "C" fn(*mut c_void, u64, *const c_char, *const c_char),
    cursor: extern "C" fn(*mut c_void, u64, i32),
    crashed: extern "C" fn(*mut c_void, u64),
    favicon: extern "C" fn(*mut c_void, u64, *const u8, i32, i32, i32),
}

unsafe extern "C" {
    fn brz_run(argc: i32, argv: *const *const c_char, callbacks: *const Callbacks) -> i32;
    fn brz_quit();
    fn brz_view_create(width: i32, height: i32, is_private: i32) -> u64;
    fn brz_view_close(view: u64);
    fn brz_view_load(view: u64, url: *const c_char);
    fn brz_view_traverse_history(view: u64, delta: i32);
    fn brz_view_reload(view: u64);
    fn brz_view_stop(view: u64);
    fn brz_view_resize(view: u64, width: i32, height: i32, dpr: f64);
    fn brz_view_set_visible(view: u64, visible: i32);
    fn brz_view_mouse(view: u64, kind: i32, x: i32, y: i32, button: i32, buttons: i32, mods: i32, wx: f64, wy: f64, clicks: i32);
    fn brz_view_key(view: u64, kind: i32, key: u32, code_point: u32, mods: i32, repeat: i32);
    fn brz_view_run_javascript(view: u64, script: *const c_char);
    fn brz_view_set_force_dark(view: u64, enabled: i32);
    fn brz_set_force_dark_default(enabled: i32);
    fn brz_set_content_blocker_for_site(host: *const c_char, enabled: i32);
}

fn sink(user: *mut c_void) -> &'static EventSink {
    // SAFETY: `user` est le `Box<EventSink>` laissé fuir dans `start`, valable jusqu'à la fin du processus.
    unsafe { &*(user as *const EventSink) }
}

fn text(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: le pont passe des chaînes C terminées par zéro, valables pendant l'appel.
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
}

extern "C" fn on_ready(user: *mut c_void) {
    sink(user)(Event::Ready);
}

/// Anti-clignotement : pendant un défilement, le moteur présente parfois une image entièrement vide (la
/// repeinture n'est pas terminée). Si la page affichait du contenu juste avant, on garde l'ancienne image à
/// l'écran jusqu'à l'arrivée d'une image avec du contenu, au plus `HOLD` ; passé ce délai on affiche l'image vide.
struct FrameState {
    last_content: Option<std::time::Instant>,
    /// Numéro de l'image vide retenue.
    held: u64,
    seq: u64,
}

static FRAME_STATES: std::sync::Mutex<Option<std::collections::HashMap<u64, FrameState>>> = std::sync::Mutex::new(None);
const HOLD: std::time::Duration = std::time::Duration::from_millis(400);
/// Une page qui affichait du contenu il y a moins de ce temps est considérée comme « en train de défiler ».
const RECENT: std::time::Duration = std::time::Duration::from_millis(1500);

fn is_uniform(bgra: &[u8], stride: usize, w: usize, h: usize) -> bool {
    let first = &bgra[..4];
    bgra.chunks_exact(stride).take(h).all(|row| row[..w * 4].chunks_exact(4).all(|p| p == first))
}

extern "C" fn on_frame(user: *mut c_void, view: u64, bgra: *const u8, width: i32, height: i32, stride: i32) {
    if bgra.is_null() || width <= 0 || height <= 0 || stride < width * 4 {
        return;
    }
    let (w, h, stride) = (width as usize, height as usize, stride as usize);
    // SAFETY: le pont garantit `height` lignes de `stride` octets, valables pendant l'appel.
    let src = unsafe { std::slice::from_raw_parts(bgra, stride * h) };
    let uniform = is_uniform(src, stride, w, h);
    if std::env::var_os("BRZ_DEBUG_FRAMES").is_some() {
        eprintln!("FRAME view={view} {w}x{h} uniform={uniform} first={:?}", &src[..4]);
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in src.chunks_exact(stride) {
        for [b, g, r, _] in row[..w * 4].as_chunks::<4>().0 {
            rgba.extend_from_slice(&[*r, *g, *b, 255]);
        }
    }
    let frame = Frame { width: w as u32, height: h as u32, rgba: Arc::new(rgba) };

    let mut guard = FRAME_STATES.lock().unwrap_or_else(|e| e.into_inner());
    let st = guard.get_or_insert_with(Default::default).entry(view).or_insert(FrameState { last_content: None, held: 0, seq: 0 });
    st.seq += 1;
    if !uniform {
        st.last_content = Some(std::time::Instant::now());
        st.held = 0;
        drop(guard);
        sink(user)(Event::Frame { view, frame });
        return;
    }
    if st.last_content.is_some_and(|t| t.elapsed() < RECENT) {
        // Image vide pendant un défilement : on la retient, et on ne l'affiche que si rien de mieux n'arrive.
        let seq = st.seq;
        st.held = seq;
        drop(guard);
        let user = user as usize;
        std::thread::spawn(move || {
            std::thread::sleep(HOLD);
            let mut guard = FRAME_STATES.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(st) = guard.as_mut().and_then(|m| m.get_mut(&view))
                && st.held == seq
            {
                st.held = 0;
                st.last_content = None;
                drop(guard);
                sink(user as *mut c_void)(Event::Frame { view, frame });
            }
        });
        return;
    }
    drop(guard);
    sink(user)(Event::Frame { view, frame });
}

extern "C" fn on_favicon(user: *mut c_void, view: u64, bgra: *const u8, width: i32, height: i32, stride: i32) {
    if bgra.is_null() || width <= 0 || height <= 0 || stride < width * 4 {
        sink(user)(Event::Favicon { view, frame: None });
        return;
    }
    let (w, h, stride) = (width as usize, height as usize, stride as usize);
    // SAFETY: même garantie que pour `on_frame`.
    let src = unsafe { std::slice::from_raw_parts(bgra, stride * h) };
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in src.chunks_exact(stride) {
        for [b, g, r, a] in row[..w * 4].as_chunks::<4>().0 {
            // Les icônes sont en alpha prémultiplié dans Ladybird : on les rend directes.
            let un = |c: u8| if *a == 0 { 0 } else { ((c as u32 * 255) / *a as u32).min(255) as u8 };
            rgba.extend_from_slice(&[un(*r), un(*g), un(*b), *a]);
        }
    }
    sink(user)(Event::Favicon { view, frame: Some(Frame { width: w as u32, height: h as u32, rgba: Arc::new(rgba) }) });
}

extern "C" fn on_title(user: *mut c_void, view: u64, title: *const c_char) {
    sink(user)(Event::Title { view, title: text(title) });
}

extern "C" fn on_url(user: *mut c_void, view: u64, url: *const c_char) {
    sink(user)(Event::Url { view, url: text(url) });
}

extern "C" fn on_load_start(user: *mut c_void, view: u64) {
    sink(user)(Event::LoadStart { view });
}

extern "C" fn on_load_finish(user: *mut c_void, view: u64, url: *const c_char) {
    sink(user)(Event::LoadFinish { view, url: text(url) });
}

extern "C" fn on_new_view(user: *mut c_void, opener: u64, view: u64) {
    sink(user)(Event::NewView { opener, view });
}

extern "C" fn on_blocked(user: *mut c_void, view: u64, host: *const c_char, kind: *const c_char) {
    sink(user)(Event::Blocked { view, host: text(host), kind: text(kind) });
}

extern "C" fn on_cursor(user: *mut c_void, view: u64, cursor: i32) {
    let cursor = match cursor {
        0 => Cursor::Default,
        1 => Cursor::Pointer,
        2 => Cursor::Text,
        _ => Cursor::Other,
    };
    sink(user)(Event::Cursor { view, cursor });
}

extern "C" fn on_crashed(user: *mut c_void, view: u64) {
    sink(user)(Event::Crashed { view });
}

struct Ladybird;

pub fn start(config: Config, events: EventSink) -> Arc<dyn Engine> {
    let user = Box::into_raw(Box::new(events)) as usize;
    std::thread::Builder::new()
        .name("ladybird".into())
        .spawn(move || {
            let user = user as *mut c_void;
            let args: Vec<CString> =
                std::iter::once("brawzer".to_owned()).chain(config.args).map(|a| CString::new(a).expect("option sans octet nul")).collect();
            let argv: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
            let callbacks = Callbacks {
                user,
                ready: on_ready,
                frame: on_frame,
                title: on_title,
                url: on_url,
                load_start: on_load_start,
                load_finish: on_load_finish,
                new_view: on_new_view,
                blocked: on_blocked,
                cursor: on_cursor,
                crashed: on_crashed,
                favicon: on_favicon,
            };
            // SAFETY: `argv` et `callbacks` vivent pendant tout l'appel, qui bloque jusqu'à l'arrêt du moteur.
            let code = unsafe { brz_run(argv.len() as i32, argv.as_ptr(), &callbacks) };
            sink(user)(Event::Exited { code });
        })
        .expect("création du fil du moteur");
    Arc::new(Ladybird)
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).expect("chaîne sans octet nul")
}

// SAFETY (pour tout le bloc) : les fonctions du pont sont sûres depuis n'importe quel fil et
// copient les chaînes reçues avant de rendre la main.
impl Engine for Ladybird {
    fn create_view(&self, width: u32, height: u32, private: bool) -> ViewId {
        unsafe { brz_view_create(width as i32, height as i32, private as i32) }
    }
    fn close_view(&self, view: ViewId) {
        unsafe { brz_view_close(view) }
    }
    fn load(&self, view: ViewId, url: &str) {
        let url = c(url);
        unsafe { brz_view_load(view, url.as_ptr()) }
    }
    fn traverse_history(&self, view: ViewId, delta: i32) {
        unsafe { brz_view_traverse_history(view, delta) }
    }
    fn reload(&self, view: ViewId) {
        unsafe { brz_view_reload(view) }
    }
    fn stop(&self, view: ViewId) {
        unsafe { brz_view_stop(view) }
    }
    fn resize(&self, view: ViewId, width: u32, height: u32, scale: f64) {
        unsafe { brz_view_resize(view, width as i32, height as i32, scale) }
    }
    fn set_visible(&self, view: ViewId, visible: bool) {
        unsafe { brz_view_set_visible(view, visible as i32) }
    }
    fn mouse(&self, view: ViewId, e: MouseEvent) {
        unsafe { brz_view_mouse(view, e.kind as i32, e.x, e.y, e.button as i32, e.buttons, e.modifiers.bits(), e.wheel_x, e.wheel_y, e.click_count) }
    }
    fn key(&self, view: ViewId, e: KeyEvent) {
        unsafe { brz_view_key(view, if e.pressed { 0 } else { 1 }, e.code, e.code_point, e.modifiers.bits(), e.repeat as i32) }
    }
    fn run_javascript(&self, view: ViewId, script: &str) {
        let script = c(script);
        unsafe { brz_view_run_javascript(view, script.as_ptr()) }
    }
    fn set_force_dark(&self, view: ViewId, enabled: bool) {
        unsafe { brz_view_set_force_dark(view, enabled as i32) }
    }
    fn set_force_dark_default(&self, enabled: bool) {
        unsafe { brz_set_force_dark_default(enabled as i32) }
    }
    fn set_shield_for_site(&self, host: &str, enabled: bool) {
        let host = c(host);
        unsafe { brz_set_content_blocker_for_site(host.as_ptr(), enabled as i32) }
    }
    fn name(&self) -> &'static str {
        "Ladybird"
    }
    fn renders_pages(&self) -> bool {
        true
    }
    fn quit(&self) {
        unsafe { brz_quit() }
    }
}
