//! Passive, non-interactive debug view on REFramework's own ImGui frame.
//! Use only cimgui functions exported by the host, with the host's context.
use crate::config::GAME;
use std::{
    ffi::{c_char, c_void},
    ptr,
    sync::{Mutex, OnceLock},
};
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;

#[repr(C)]
struct Vec2 {
    x: f32,
    y: f32,
}
type Pos = unsafe extern "C" fn(Vec2, i32, Vec2);
type Alpha = unsafe extern "C" fn(f32);
type Begin = unsafe extern "C" fn(*const c_char, *mut bool, i32) -> bool;
type Text = unsafe extern "C" fn(*const c_char, *const c_char);
type End = unsafe extern "C" fn();
struct Gui {
    pos: Pos,
    alpha: Alpha,
    begin: Begin,
    text: Text,
    end: End,
}
static GUI: OnceLock<Gui> = OnceLock::new();
// The HUD can appear only after a short intro. Keep just the recent
// Flow/Scene pairs for the local debug overlay, without character or rank data.
#[derive(Default)]
struct Trace {
    recent: std::collections::VecDeque<(i64, i64)>,
    active: Option<usize>,
    last: [String; 2],
}

impl Trace {
    fn observe(&mut self, flow: i64, scene: i64, mode: Option<usize>) {
        let key = (flow, scene);
        let changed = self.recent.back() != Some(&key);
        if changed {
            if self.recent.len() == 6 {
                self.recent.pop_front();
            }
            self.recent.push_back(key);
        }
        let online = mode.filter(|id| matches!(id, 14 | 15));
        if let Some(id) = online
            && (changed || self.active != online)
        {
            self.last[id - 14] = self
                .recent
                .iter()
                .map(|(f, s)| format!("{f}/{s}"))
                .collect::<Vec<_>>()
                .join(" → ");
        }
        self.active = online;
    }
}

#[derive(Default)]
struct View {
    visible: bool,
    details: bool,
    debug: String,
    trace: Trace,
    observed: Option<String>,
    text: String,
}
static DATA: OnceLock<Mutex<View>> = OnceLock::new();
fn data() -> &'static Mutex<View> {
    DATA.get_or_init(Default::default)
}

pub fn options(visible: bool, details: bool) {
    if let Ok(mut v) = data().lock() {
        v.visible = visible;
        v.details = details;
    }
}
pub fn detail(text: String, flow: i64, scene: i64, mode: Option<usize>) {
    if let Ok(mut v) = data().lock() {
        v.trace.observe(flow, scene, mode);
        v.debug = text;
    }
}
pub fn readback(value: Option<&str>) {
    if let Ok(mut v) = data().lock() {
        v.observed = value.map(|s| {
            if s.is_empty() {
                GAME.to_owned()
            } else {
                s.to_owned()
            }
        });
    }
}

pub fn update(wanted: Option<&str>, status: &str, enabled: bool) {
    let Ok(mut v) = data().lock() else { return };
    if !enabled {
        v.trace = Trace::default();
    }
    if !v.visible {
        return;
    }
    let actual = v.observed.as_deref().unwrap_or("暂未回读");
    let mut text = format!("Steam 回读    {actual}");
    if v.observed.as_deref() != Some(wanted.unwrap_or(GAME)) {
        text.push_str(&format!("\n当前目标    {}", wanted.unwrap_or(GAME)));
    }
    if !status.starts_with("Confirmed:") && !status.starts_with("Sent:") {
        text.push_str(&format!("\n{status}"));
    }
    if v.details && enabled {
        text.push('\n');
        text.push_str(&v.debug);
        for (label, route) in ["排位", "休闲"].iter().zip(&v.trace.last) {
            if !route.is_empty() {
                text.push_str(&format!("\n最近{label} Flow/Scene   {route}"));
            }
        }
    }
    v.text = text;
}

#[test]
fn traces_remember_ranked_and_casual_separately() {
    let mut trace = Trace::default();
    trace.observe(0, 4, None);
    trace.observe(6, 12, Some(14));
    trace.observe(6, 13, Some(14));
    trace.observe(6, 14, Some(14));
    trace.observe(6, 14, Some(14));
    trace.observe(0, 4, None);
    trace.observe(6, 18, Some(15));
    assert_eq!(trace.last[0], "0/4 → 6/12 → 6/13 → 6/14");
    assert!(trace.last[1].ends_with("0/4 → 6/18"));
}

pub type Register = unsafe extern "C" fn(unsafe extern "C" fn(*mut c_void)) -> bool;

pub unsafe fn register(module: *mut c_void, register: Register) -> bool {
    if module.is_null() {
        return false;
    }
    macro_rules! resolve {
        ($symbol:literal,$ty:ty) => {{
            let Some(addr) = (unsafe { GetProcAddress(module, concat!($symbol, "\0").as_ptr()) })
            else {
                return false;
            };
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(addr) }
        }};
    }
    let gui = Gui {
        pos: resolve!("igSetNextWindowPos", Pos),
        alpha: resolve!("igSetNextWindowBgAlpha", Alpha),
        begin: resolve!("igBegin", Begin),
        text: resolve!("igTextUnformatted", Text),
        end: resolve!("igEnd", End),
    };
    GUI.set(gui).is_ok() && unsafe { register(render) }
}
unsafe extern "C" fn render(_: *mut c_void) {
    let Some(g) = GUI.get() else { return };
    let Ok(v) = data().try_lock() else { return };
    if !v.visible || v.text.is_empty() {
        return;
    }
    // No title, resize, moving, scroll, saved state, focus, navigation or mouse events.
    let flags = (1 << 0)
        | (1 << 1)
        | (1 << 2)
        | (1 << 3)
        | (1 << 4)
        | (1 << 5)
        | (1 << 6)
        | (1 << 8)
        | (1 << 9)
        | (1 << 12)
        | (1 << 13)
        | (1 << 16)
        | (1 << 17);
    unsafe {
        (g.pos)(Vec2 { x: 14.0, y: 14.0 }, 1, Vec2 { x: 0.0, y: 0.0 });
        (g.alpha)(0.85);
        if (g.begin)(c"##SF6SteamPresenceDebug".as_ptr(), ptr::null_mut(), flags) {
            let start = v.text.as_ptr().cast::<c_char>();
            (g.text)(start, start.add(v.text.len()));
        }
        (g.end)();
    }
}
