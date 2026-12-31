mod rank;
pub use rank::Rank;
use serde_json::{Map, Value};
use std::collections::HashMap;
type Table = Map<String, Value>;
pub const DEFAULTS: &str = include_str!("defaults.json");

/// Always use the catalog name for cleanup, independent of the selected alias.
pub const GAME: &str = "Street Fighter 6";
pub const LIMIT: usize = 63;

// app.EGameMode, in ID order. NONE is a request to restore the catalog title.
const MODES: [&str; 33] = [
    "NONE",
    "ARCADE",
    "TRAINING",
    "VERSUS_2P",
    "VERSUS_CPU",
    "TUTORIAL",
    "CHARACTER_GUIDE",
    "MISSION",
    "DEATHMATCH",
    "STORY",
    "STORY_TRAINING",
    "STORY_MATCH",
    "STORY_TUTORIAL",
    "STORY_SPECTATE",
    "RANKED_MATCH",
    "PLAYER_MATCH",
    "CABINET_MATCH",
    "CUSTOM_ROOM_MATCH",
    "ONLINE_TRAINING",
    "TEAMBATTLE",
    "EXAM_CPU_MATCH",
    "CABINET_CPU_MATCH",
    "LEARNING_AI_MATCH",
    "LEARNING_AI_SPECTATE",
    "REPLAY",
    "SPECTATE",
    "LOCAL_MATCH",
    "STORY_LOCAL_MATCH",
    "JOY_MATCH",
    "JOY_BATTLE",
    "SPAR",
    "AVATAR_RANDOM_MATCH",
    "AVATAR_RANDOM_MATCH_TRAINING",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    scene: Option<Scene>,
    pub detail: Detail,
    mode: usize,
    p1: u8,
    p2: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    None,
    Rank(Rank),
    Room {
        players: Option<i64>,
        capacity: Option<i64>,
        access: Option<i64>,
    },
    Hub {
        region: Option<i64>,
        server: i64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Scene {
    Menu,
    Ground,
    Hub,
    Cabinet,
    Ranked,
    Casual,
    Both,
    Search,
    Room,
    RoomView,
    Gallery,
    Classic,
    Avatar,
    SelectFighter,
    SelectStage,
    SelectSide,
    Title,
}
pub const SCENES: [&str; 17] = [
    "MAIN_MENU",
    "FIGHTING_GROUND",
    "BATTLE_HUB",
    "CABINET_WAIT",
    "RANKED_SEARCH",
    "CASUAL_SEARCH",
    "BOTH_SEARCH",
    "ONLINE_SEARCH",
    "CUSTOM_ROOM",
    "ROOM_VIEW",
    "GALLERY",
    "CLASSIC_GAME",
    "AVATAR_ROOM",
    "FIGHTER_SELECT",
    "STAGE_SELECT",
    "SIDE_SELECT",
    "TITLE",
];

impl Match {
    pub fn scene(scene: Scene) -> Self {
        Self {
            scene: Some(scene),
            detail: Detail::None,
            mode: 0,
            p1: 0,
            p2: 0,
        }
    }

    pub fn queue(scene: Scene, fighter: Option<u8>) -> Self {
        Self {
            p1: fighter.unwrap_or_default(),
            ..Self::scene(scene)
        }
    }

    pub fn scene_key(self) -> Option<&'static str> {
        self.scene.map(|v| SCENES[v as usize])
    }

    pub fn ids(self) -> (usize, u8, u8) {
        (self.mode, self.p1, self.p2)
    }

    pub fn new(mode: i64, p1: i64, p2: i64) -> Option<Self> {
        let mode = usize::try_from(mode)
            .ok()
            .filter(|m| (1..MODES.len()).contains(m))?;
        let fighter = |id| match id {
            1..=22 | 25..=59 => id as u8,
            _ => 0,
        };
        Some(Self {
            scene: None,
            detail: Detail::None,
            mode,
            p1: fighter(p1),
            p2: fighter(p2),
        })
    }
}

#[derive(Clone)]
struct Style {
    show_p2: bool,
    single: String,
    both: String,
    mode_only: String,
}

struct Mode {
    label: String,
    style: Style,
}

pub struct Settings {
    pub enabled: bool,
    pub debug_overlay: bool,
    pub debug_details: bool,
    scenes: Vec<Mode>,
    show_population: bool,
    show_privacy: bool,
    show_server: bool,
    menu_rank: rank::Display,
    ground_rank: rank::Display,
    game: String,
    separator: String,
    player_separator: String,
    modes: Vec<Mode>,
    names: HashMap<u8, String>,
}

fn literal(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|s| s.len() <= LIMIT && !s.contains(char::is_control) && !s.contains(['{', '}']))
}

fn section<'a>(table: &'a Table, key: &str) -> Result<&'a Table, String> {
    table
        .get(key)
        .and_then(Value::as_object)
        .ok_or_else(|| format!("Check [{key}]"))
}

fn template(value: &Value, players: u8) -> Option<String> {
    let s = value.as_str()?.trim();
    if s.is_empty() || s.len() > 256 || s.contains(char::is_control) {
        return None;
    }
    let mut plain = s
        .replace("{game}", "")
        .replace("{sep}", "")
        .replace("{mode}", "");
    if players >= 1 {
        plain = plain.replace("{p1}", "").replace("{player_sep}", "");
    }
    if players >= 2 {
        plain = plain.replace("{p2}", "");
    }
    if plain.contains(['{', '}']) {
        return None;
    }
    Some(s.to_owned())
}

impl Style {
    fn with_overrides(&self, options: &Table, name: &str) -> Result<Self, String> {
        let mut style = self.clone();
        for (key, value) in options {
            let error = || format!("Check override.{name}.{key}");
            match key.as_str() {
                "show_p2" => style.show_p2 = value.as_bool().ok_or_else(error)?,
                "single" => style.single = template(value, 1).ok_or_else(error)?,
                "both" => style.both = template(value, 2).ok_or_else(error)?,
                "mode_only" => style.mode_only = template(value, 0).ok_or_else(error)?,
                _ => return Err(error()),
            }
        }
        Ok(style)
    }
}

/// Fill only omitted keys. The compact on-disk file never needs a copy of the roster.
pub fn document(input: &str) -> Result<Value, String> {
    let patch: Value = serde_json::from_str(input.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("JSON {}:{} — {}", e.line(), e.column(), e))?;
    let mut base: Value = serde_json::from_str(DEFAULTS).map_err(|e| e.to_string())?;
    for (key, value) in patch.as_object().ok_or("Expected JSON object")? {
        match key.as_str() {
            "modes" | "characters" | "format" | "scenes" => {
                let section = value.as_object().ok_or_else(|| format!("Check {key}"))?;
                let target = base[key].as_object_mut().ok_or("Missing defaults")?;
                for (name, item) in section {
                    if matches!(key.as_str(), "format" | "scenes") && !target.contains_key(name) {
                        return Err(format!("Unknown {key}.{name}"));
                    }
                    target.insert(name.clone(), item.clone());
                }
            }
            "override" => {
                if !value.is_null() && !value.as_object().is_some_and(Map::is_empty) {
                    base[key] = value.clone();
                }
            }
            "enabled" | "debug_overlay" | "debug_details" | "game_name" | "separator"
            | "player_separator" | "show_p2" | "show_population" | "show_privacy"
            | "show_server" | "menu_rank" | "ground_rank" => base[key] = value.clone(),
            _ => return Err(format!("Unknown setting {key}")),
        }
    }
    Ok(base)
}

pub fn compact(full: &Value) -> Result<String, String> {
    let base: Value = serde_json::from_str(DEFAULTS).map_err(|e| e.to_string())?;
    let mut output = Table::new();
    for (key, item) in full.as_object().ok_or("Expected JSON object")? {
        if base.get(key) == Some(item) {
            continue;
        }
        if let Some(map) = item.as_object() {
            let mut changes = map.clone();
            changes.retain(|k, v| base[key].get(k) != Some(v));
            if !changes.is_empty() {
                output.insert(key.clone(), Value::Object(changes));
            }
        } else {
            output.insert(key.clone(), item.clone());
        }
    }
    serde_json::to_string_pretty(&output)
        .map(|s| s + "\n")
        .map_err(|e| e.to_string())
}

/// Used only on first install when the JSON file does not yet exist.
pub fn migrate(input: &str) -> Result<String, String> {
    let table = input
        .trim_start_matches('\u{feff}')
        .parse::<toml::Table>()
        .map_err(|e| format!("Legacy TOML: {e}"))?;
    let mut legacy = serde_json::to_value(table).map_err(|e| e.to_string())?;
    let add_sep = |section: &mut Value| {
        for key in ["single", "both"] {
            if let Some(s) = section.get(key).and_then(Value::as_str) {
                section[key] = Value::String(s.replace("{mode} {p1}", "{mode}{player_sep}{p1}"));
            }
        }
    };
    if let Some(section) = legacy.get_mut("format") {
        add_sep(section);
    }
    if let Some(overrides) = legacy.get_mut("override").and_then(Value::as_object_mut) {
        for style in overrides.values_mut() {
            add_sep(style);
        }
    }
    let full = document(&legacy.to_string())?;
    Settings::from_document(&full)?;
    compact(&full)
}

impl Settings {
    pub fn parse(input: &str) -> Result<Self, String> {
        Self::from_document(&document(input)?)
    }

    pub fn from_document(value: &Value) -> Result<Self, String> {
        let table = value.as_object().ok_or("Expected JSON object")?;
        let enabled = table
            .get("enabled")
            .and_then(Value::as_bool)
            .ok_or("Check enabled")?;
        let game = table
            .get("game_name")
            .and_then(literal)
            .ok_or("Check game_name")?
            .trim();
        let game = if game.is_empty() { GAME } else { game }.to_owned();
        // Both surrounding spaces are meaningful in " - ".
        let separator = table
            .get("separator")
            .and_then(literal)
            .ok_or("Check separator")?
            .to_owned();
        let player_separator = table
            .get("player_separator")
            .and_then(literal)
            .ok_or("Check player_separator")?
            .to_owned();
        let formats = section(table, "format")?;
        let style = Style {
            show_p2: table
                .get("show_p2")
                .and_then(Value::as_bool)
                .ok_or("Check show_p2")?,
            single: formats
                .get("single")
                .and_then(|v| template(v, 1))
                .ok_or("Check format.single")?,
            both: formats
                .get("both")
                .and_then(|v| template(v, 2))
                .ok_or("Check format.both")?,
            mode_only: formats
                .get("mode_only")
                .and_then(|v| template(v, 0))
                .ok_or("Check format.mode_only")?,
        };

        let labels = section(table, "modes")?;
        let empty = Table::new();
        let overrides = match table.get("override") {
            Some(value) => value.as_object().ok_or("Check [override]")?,
            None => &empty,
        };
        for key in labels.keys().chain(overrides.keys()) {
            if !MODES[1..].contains(&key.as_str()) {
                return Err(format!("Unknown mode key {key}"));
            }
        }
        let mut modes = Vec::new();
        for key in &MODES[1..] {
            let label = labels
                .get(*key)
                .and_then(literal)
                .ok_or_else(|| format!("Check modes.{key}"))?
                .trim()
                .to_owned();
            let mut style = if overrides.contains_key(*key) {
                style.with_overrides(section(overrides, key)?, key)?
            } else {
                style.clone()
            };
            // A practice dummy is not an opponent, even with an old per-mode override.
            if matches!(*key, "TRAINING" | "MISSION") {
                style.show_p2 = false;
            }
            modes.push(Mode { label, style });
        }

        let scene_labels = section(table, "scenes")?;
        let mut scenes = Vec::new();
        for key in SCENES {
            let label = scene_labels
                .get(key)
                .and_then(literal)
                .ok_or_else(|| format!("Check scenes.{key}"))?
                .trim()
                .to_owned();
            scenes.push(Mode {
                label,
                style: style.clone(),
            });
        }
        let mut names = HashMap::new();
        for (id, value) in section(table, "characters")? {
            let number = id
                .parse::<u8>()
                .ok()
                .filter(|v| matches!(*v,1..=22|25..=59))
                .ok_or("Check character ID")?;
            let name = literal(value)
                .map(str::trim)
                .ok_or_else(|| format!("Check characters.{number}"))?;
            if names.insert(number, name.to_string()).is_some() {
                return Err(format!("Duplicate character {number}"));
            }
        }
        Ok(Self {
            enabled,
            scenes,
            show_population: table["show_population"]
                .as_bool()
                .ok_or("Check show_population")?,
            show_privacy: table["show_privacy"]
                .as_bool()
                .ok_or("Check show_privacy")?,
            menu_rank: rank::Display::parse(&table["menu_rank"]).ok_or("Check menu_rank")?,
            ground_rank: rank::Display::parse(&table["ground_rank"]).ok_or("Check ground_rank")?,
            show_server: table["show_server"].as_bool().ok_or("Check show_server")?,
            debug_overlay: table["debug_overlay"]
                .as_bool()
                .ok_or("Check debug_overlay")?,
            debug_details: table["debug_details"]
                .as_bool()
                .ok_or("Check debug_details")?,
            game,
            separator,
            player_separator,
            modes,
            names,
        })
    }

    fn details(&self, state: Match) -> String {
        match state.detail {
            Detail::Rank(rank) => {
                let display = match state.scene {
                    Some(Scene::Menu) => self.menu_rank,
                    Some(Scene::Ground) => self.ground_rank,
                    _ => return String::new(),
                };
                if let Some(name) = self.names.get(&rank.fighter).filter(|s| !s.is_empty())
                    && let Some(label) = display.format(rank)
                {
                    return format!("{name} {label}");
                }
                String::new()
            }
            Detail::Room {
                players,
                capacity,
                access,
            } => {
                let mut parts = Vec::new();
                if self.show_privacy {
                    // app.network.api.Enum.CustomRoomPublishSetting
                    if let Some(label) = match access {
                        Some(1) => Some("公开"),
                        Some(2) => Some("私人"),
                        Some(3) => Some("仅好友"),
                        Some(4) => Some("俱乐部及好友"),
                        _ => None,
                    } {
                        parts.push(label.to_owned());
                    }
                }
                if self.show_population
                    && let Some(n) = players.filter(|&n| n > 0)
                {
                    parts.push(match capacity {
                        Some(max) if max >= n => format!("{n}/{max}"),
                        _ => format!("{n}人"),
                    });
                }
                parts.join(" ")
            }
            Detail::Hub { region, server } if self.show_server && server > 0 => {
                let area = match region {
                    Some(1) => "亚洲".to_owned(),
                    Some(2) => "北美".to_owned(),
                    Some(3) => "南美".to_owned(),
                    Some(4) => "欧洲".to_owned(),
                    Some(n) if n > 0 => format!("区域{n}"),
                    _ => "服务器".to_owned(),
                };
                format!("{area}{server:04}")
            }
            _ => String::new(),
        }
    }

    pub fn render(&self, state: Match) -> Option<String> {
        let mode = match state.scene {
            Some(v) => self.scenes.get(v as usize)?,
            None => self.modes.get(state.mode.checked_sub(1)?)?,
        };
        if !self.enabled || mode.label.is_empty() {
            return None;
        }
        let name = |id| self.names.get(&id).map(String::as_str).unwrap_or_default();
        let (a, b) = (name(state.p1), name(state.p2));
        let style = &mode.style;
        let template = if a.is_empty() {
            &style.mode_only
        } else if style.show_p2 && !b.is_empty() {
            &style.both
        } else {
            &style.single
        };
        let mut label = mode.label.clone();
        let details = self.details(state);
        if !details.is_empty() {
            label.push_str(&self.player_separator);
            label.push_str(&details);
        }
        let mut text = template
            .replace("{game}", &self.game)
            .replace("{sep}", &self.separator)
            .replace("{mode}", &label)
            .replace("{player_sep}", &self.player_separator)
            .replace("{p1}", a)
            .replace("{p2}", b);
        if text.len() > LIMIT {
            text.truncate(text.floor_char_boundary(LIMIT - '…'.len_utf8()));
            text.push('…');
        }
        let text = text.trim();
        (!text.is_empty() && text != GAME).then(|| text.to_owned())
    }
}

#[cfg(test)]
mod tests;
