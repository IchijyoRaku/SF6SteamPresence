use crate::{
    config::{GAME, Match, Settings},
    overlay, profile,
    steam::{Session, UNSUPPORTED},
};
use std::{
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_secs(3);
static SAMPLE: Mutex<Option<(Instant, Match)>> = Mutex::new(None);
static STATUS: Mutex<String> = Mutex::new(String::new());
// Diagnostic for the user returning from a match while the UI was paused.
// Session-local, never on disk and never used as a source for publication.
static LAST_ONLINE: Mutex<Option<Match>> = Mutex::new(None);
static SAMPLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn sampling_enabled() -> bool {
    SAMPLING.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn refresh(state: Option<Match>) {
    if let Some(m) = state
        && matches!(m.ids().0, 14..=18)
        && let Ok(mut last) = LAST_ONLINE.lock()
    {
        *last = Some(m);
    }
    if let Ok(mut slot) = SAMPLE.lock() {
        *slot = state.map(|s| (Instant::now(), s));
    }
}

fn fresh(sample: Option<(Instant, Match)>, now: Instant) -> Option<Match> {
    sample
        .filter(|(at, _)| now.saturating_duration_since(*at) < TTL)
        .map(|(_, s)| s)
}

static MISSING_OVERLAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn no_overlay() {
    MISSING_OVERLAY.store(true, std::sync::atomic::Ordering::Relaxed);
}
pub fn status() -> String {
    if let Some(error) = profile::error() {
        return error;
    }
    let mut result = STATUS.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(m) = fresh(SAMPLE.lock().ok().and_then(|s| *s), Instant::now()) {
        let (mode, p1, p2) = m.ids();
        if let Some(scene) = m.scene_key() {
            result.push_str(&format!("\n场景  {scene}"));
            if p1 != 0 {
                result.push_str(&format!("   匹配角色 {p1}"));
            }
        } else {
            result.push_str(&format!(
                "\n原生采样  模式 {mode}   本人/1P {p1}   对手/2P {p2}"
            ));
        }
    }
    if let Some(m) = LAST_ONLINE.lock().ok().and_then(|s| *s) {
        let (mode, p1, p2) = m.ids();
        let label = match mode {
            14 => "排位赛",
            15 => "休闲赛",
            16 => "机台对战",
            17 => "自定义房间",
            18 => "在线训练",
            _ => "未知",
        };
        result.push_str(&format!(
            "\n最近联机采样  {label} ({mode})   1P {p1}   2P {p2}"
        ));
    }
    if MISSING_OVERLAY.load(std::sync::atomic::Ordering::Relaxed) {
        result.push_str("\n当前 REFramework 缺少浮窗接口");
    }
    result
}

fn report(message: &str) {
    if let Ok(mut text) = STATUS.lock() {
        text.clear();
        text.push_str(message);
    }
}

pub fn preview(text: &str) -> String {
    let current = fresh(SAMPLE.lock().ok().and_then(|s| *s), Instant::now());
    let state = current.or_else(|| Match::new(2, 26, 2));
    match Settings::parse(text) {
        Err(err) => err,
        Ok(cfg) => {
            let title = state
                .and_then(|s| cfg.render(s))
                .unwrap_or_else(|| GAME.into());
            if current.is_none() {
                format!("示例  {title}")
            } else {
                title
            }
        }
    }
}

pub fn start() {
    if thread::Builder::new()
        .name("SF6 title".into())
        .spawn(run)
        .is_err()
    {
        report("Could not start title worker");
    }
}

#[derive(Default)]
struct Ownership {
    sent: Option<String>,
    previous: Option<String>,
    attempts: u8,
}

#[derive(Debug, PartialEq)]
enum Action<'a> {
    Idle,
    Confirmed,
    Foreign,
    Wait,
    Publish(&'a str),
}

impl Ownership {
    fn decide<'a>(&mut self, current: &str, desired: Option<&'a str>) -> Action<'a> {
        // Never replace another plugin's custom title, including during cleanup.
        let plain = current.is_empty() || current == GAME;
        if !plain
            && Some(current) != self.sent.as_deref()
            && Some(current) != self.previous.as_deref()
        {
            *self = Self::default();
            return Action::Foreign;
        }
        if desired.is_none()
            && (self.sent.is_none()
                || current == GAME
                || (current.is_empty() && self.sent.as_deref() == Some(GAME)))
        {
            *self = Self::default();
            return Action::Idle;
        }
        // The default is often an empty extra-info value. An explicit name is
        // necessary to flush a custom title from the Steam friends list.
        let target = desired.unwrap_or(GAME);
        if current == target {
            self.attempts = 0;
            self.previous = None;
            return Action::Confirmed;
        }
        if self.sent.as_deref() == Some(target) && self.attempts >= 3 && desired.is_some() {
            return Action::Wait;
        }
        Action::Publish(target)
    }

    fn record(&mut self, title: &str) {
        if self.sent.as_deref() != Some(title) {
            self.previous = self.sent.replace(title.to_owned());
            self.attempts = 0;
        }
        self.attempts = self.attempts.saturating_add(1);
    }
}

#[derive(Default)]
struct Controller {
    session: Option<Session>,
    titles: Ownership,
}

impl Controller {
    fn synchronize(&mut self, desired: Option<&str>, idle: &str) -> Result<Duration, &'static str> {
        if desired.is_none() && self.titles.sent.is_none() {
            self.session = None;
            overlay::readback(None);
            report(idle);
            return Ok(Duration::from_secs(5));
        }
        if self.session.is_none() {
            self.session = Some(Session::open()?);
        }
        let service = self.session.as_ref().ok_or("Steam unavailable")?;
        let current = service.original_or_current()?;
        overlay::readback(Some(&current));
        let delay = match self.titles.decide(&current, desired) {
            Action::Idle => {
                self.session = None;
                report(idle);
                5
            }
            Action::Confirmed => {
                report(&format!("Confirmed: {current}"));
                5
            }
            Action::Foreign => {
                report("Another custom Steam title is active");
                10
            }
            Action::Wait => {
                report("Steam did not confirm this title");
                15
            }
            Action::Publish(title) => {
                service.set_if_unchanged(&current, title)?;
                self.titles.record(title);
                report(&format!("Sent: {title}"));
                if self.titles.attempts > 2 { 10 } else { 1 }
            }
        };
        Ok(Duration::from_secs(delay))
    }
}

fn run() {
    let mut controller = Controller::default();
    let mut next_check = Instant::now();
    let mut next_config = next_check;
    let mut unsupported = false;
    let mut last = None;
    let mut last_idle = String::new();
    loop {
        let now = Instant::now();
        let state = fresh(SAMPLE.lock().ok().and_then(|s| *s), now);
        let reload = now >= next_config;
        if reload {
            next_config = now + Duration::from_secs(1);
        }
        let (wanted, idle, enabled) = profile::target(state, reload);
        SAMPLING.store(enabled, std::sync::atomic::Ordering::Relaxed);
        if !enabled {
            refresh(None);
            if let Ok(mut last) = LAST_ONLINE.lock() {
                *last = None;
            }
        }
        let update_overlay = |title: Option<&str>| {
            let status = profile::error()
                .unwrap_or_else(|| STATUS.lock().map(|s| s.clone()).unwrap_or_default());
            overlay::update(title, &status, enabled);
        };
        if unsupported {
            update_overlay(wanted.as_deref());
            thread::sleep(Duration::from_millis(500));
            continue;
        }
        if now >= next_check || last != wanted || last_idle != idle {
            let delay = match controller.synchronize(wanted.as_deref(), idle) {
                Ok(delay) => delay,
                Err(reason) => {
                    overlay::readback(None);
                    report(reason);
                    unsupported = reason == UNSUPPORTED;
                    controller.session = None;
                    Duration::from_secs(4)
                }
            };
            last = wanted;
            last_idle = idle.to_string();
            next_check = now + delay;
        }
        update_overlay(last.as_deref());
        thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expiry_is_independent_of_lua() {
        let now = Instant::now();
        let sample = Match::new(2, 1, 2).map(|m| (now, m));
        assert!(fresh(sample, now + Duration::from_secs(2)).is_some());
        assert!(fresh(sample, now + TTL).is_none());
    }
    #[test]
    fn restore_and_reenter() {
        let mut t = Ownership::default();
        assert_eq!(t.decide("", None), Action::Idle);
        assert_eq!(t.decide("", Some("A")), Action::Publish("A"));
        t.record("A");
        assert_eq!(t.decide("A", Some("A")), Action::Confirmed);
        assert_eq!(t.decide("A", Some("B")), Action::Publish("B"));
        t.record("B");
        assert_eq!(t.decide("A", None), Action::Publish(GAME));
        t.record(GAME);
        assert_eq!(t.decide(GAME, None), Action::Idle);
        assert_eq!(t.decide(GAME, Some("A")), Action::Publish("A"));
    }
    #[test]
    fn leave_foreign_titles_alone() {
        let mut t = Ownership::default();
        assert_eq!(t.decide("another plugin", Some("A")), Action::Foreign);
        t.record("A");
        assert_eq!(t.decide("another plugin", None), Action::Foreign);
        assert!(t.sent.is_none());
    }
    #[test]
    fn clear_even_if_cache_is_empty_and_bound_retries() {
        let mut t = Ownership::default();
        for _ in 0..3 {
            assert_eq!(t.decide("", Some("A")), Action::Publish("A"));
            t.record("A");
        }
        assert_eq!(t.decide("", Some("A")), Action::Wait);
        assert_eq!(t.decide("", None), Action::Publish(GAME));
        t.record(GAME);
        assert_eq!(t.decide("", None), Action::Idle);
    }
}
