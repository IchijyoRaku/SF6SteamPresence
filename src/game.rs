//! Read-only scene, queue, battle HUD, controller ownership and roster
//! slots are read. No retained game object, game hook, input or gameplay writes.
mod intro;
mod labels;
pub(crate) mod location;

use crate::{
    config::{Match, Scene},
    sdk::{Api, Frame, Object},
    worker,
};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

pub unsafe extern "C" fn after_update() {
    // Native SDK callback on an RE Engine thread with its own VM context.
    if !worker::sampling_enabled() {
        return;
    }
    let now = Instant::now();
    let Ok(mut last) = LAST.try_lock() else {
        return;
    };
    if last.is_some_and(|prev| now.saturating_duration_since(prev) < Duration::from_millis(500)) {
        return;
    }
    *last = Some(now);
    let state = unsafe { Api::frame() }.and_then(|frame| sample(&frame));
    worker::refresh(state);
}

fn battle(frame: &Frame<'_>) -> Option<(Object, i64)> {
    let gui = frame.singleton(c"app.GuiManager")?;
    let hud = frame.field(gui, c"<Hud>k__BackingField")?;
    let list = frame.array(frame.field(hud, c"mHudManagerList")?)?;
    let manager = (0..list.len.min(128))
        .filter_map(|i| list.get(i))
        .find(|&item| frame.is(item, c"app.BattleHudManager"))?;
    let desc = frame.field(manager, c"<BattleDesc>k__BackingField")?;
    let rule = frame.field(desc, c"Rule")?;
    Some((desc, frame.number(rule, c"GameMode", c"app.EGameMode")?))
}

fn roster(frame: &Frame<'_>, players: Object) -> Option<(Option<i64>, Option<i64>)> {
    let active = frame.array(frame.field(players, c"mcPlayer")?)?;
    let ids = frame.array(frame.field(players, c"mPlayerType")?)?;
    let fighter = |index| {
        active.get(index)?;
        // System.Array.GetValue boxes the selected UInt32, so no array
        // header offsets or direct access to the element buffer are needed.
        let boxed = ids.get(index)?;
        if !frame.is(boxed, c"System.UInt32") {
            return None;
        }
        frame.number(boxed, c"mValue", c"System.UInt32")
    };
    Some((fighter(0), fighter(1)))
}

fn classify(hud: i64, flow: Option<i64>) -> Option<i64> {
    if !(1..=32).contains(&hud) {
        return None;
    }
    // A replay can carry the original match mode. FlowMap and EGameMode
    // have different numbering. Never infer a battle from a flow alone.
    match flow {
        Some(10 | 11) => Some(24),
        Some(47..=52) => None,
        None | Some(0) => Some(hud),
        Some(id) if hud == 2 && id != 3 => None,
        Some(id) if matches!(hud, 3 | 4) && !matches!(id, 2 | 5) => None,
        _ => Some(hud),
    }
}

#[derive(Default, Clone, Copy, Debug)]
struct Context {
    flow: Option<i64>,
    scene: Option<i64>,
    hud: Option<i64>,
    matching: bool,
    phase: i64,
    kind: i64,
    request: i64,
    rank: bool,
    casual: bool,
    seated: bool,
}

impl Context {
    fn read(f: &Frame<'_>) -> (Self, Option<Object>) {
        let mut c = Self::default();
        let mut map = None;
        if let Some(work) = f
            .singleton(c"app.bFlowManager")
            .and_then(|o| f.field(o, c"m_flow_work"))
        {
            map = f.field(work, c"_FlowMap");
            c.flow = map.and_then(|map| f.number(map, c"_ID", c"app.constant.FlowMap.eID"));
            c.scene = f.number(work, c"_SceneId", c"app.constant.scn.Index");
        }
        if let Some(m) = f.singleton(c"app.MatchingManager") {
            c.matching = f.boolean(m, c"<IsMatching>k__BackingField");
            c.phase = f
                .number(m, c"Phase", c"app.MatchingManager.MatchingFlowPhase")
                .unwrap_or_default();
            c.kind = f
                .number(
                    m,
                    c"<MatchingType>k__BackingField",
                    c"app.network.api.Enum.MatchingType",
                )
                .unwrap_or_default();
            c.request = f
                .number(
                    m,
                    c"<RequestType>k__BackingField",
                    c"app.MatchingManager.MatchingRequestType",
                )
                .unwrap_or(-1);
            if let Some(opts) = f
                .field(m, c"FGMatchingSetting")
                .and_then(|o| f.field(o, c"Condition"))
            {
                c.rank = f.boolean(opts, c"IsRankMatch");
                c.casual = f.boolean(opts, c"IsCasualMatch");
            }
        }
        if let Some(h) = f.singleton(c"app.BattleHubManager") {
            c.seated = f.boolean(h, c"<IsSit>k__BackingField")
                || f.field(h, c"<CabinetMyTurnInfo>k__BackingField").is_some();
        }
        (c, map)
    }

    fn queue(self) -> Option<Scene> {
        // Type, request and saved preferences can all remain populated in an idle lobby.
        let searching =
            (self.matching || matches!(self.phase, 8..=19)) && !matches!(self.phase, 28..=32);
        // Phase 3 (Setting) reports IsMatching=true before a search.
        // In phase 9 (Matchmake) MatchingType can stay Rank for a casual
        // search. The accepted FG conditions describe the actual queues.
        if self.request == 0 && matches!(self.phase, 8..=19) {
            return Some(match (self.rank, self.casual) {
                (true, true) => Scene::Both,
                (true, false) => Scene::Ranked,
                (false, true) => Scene::Casual,
                _ => match self.kind {
                    1 => Scene::Ranked,
                    2 => Scene::Casual,
                    6 => Scene::Both,
                    _ => Scene::Search,
                },
            });
        }
        if (searching && (self.request == 1 || self.kind == 3))
            || (self.seated && (self.hub() || self.flow == Some(3) || self.hud == Some(2)))
        {
            return Some(Scene::Cabinet);
        }
        None
    }

    fn hub(self) -> bool {
        matches!(self.flow, Some(42 | 43)) || self.scene == Some(102)
    }

    fn place(self) -> Option<Scene> {
        match self.scene {
            Some(3) => Some(Scene::Title),
            Some(4) => Some(Scene::Ground),
            Some(5 | 6 | 52..=54) => Some(Scene::Menu),
            Some(8) => Some(Scene::SelectSide),
            Some(9) => Some(Scene::SelectStage),
            Some(10 | 110) => Some(Scene::SelectFighter),
            Some(21..=27) => Some(Scene::Room),
            Some(28) => Some(Scene::RoomView),
            Some(77) => Some(Scene::Avatar),
            Some(94..=109) => Some(Scene::Hub),
            Some(119..=124) => Some(Scene::Gallery),
            Some(125 | 126) => Some(Scene::Classic),
            _ => match self.flow {
                Some(15 | 16) => Some(Scene::Room),
                Some(35) => Some(Scene::Avatar),
                Some(42 | 43) => Some(Scene::Hub),
                Some(44 | 50..=52) => Some(Scene::Gallery),
                Some(47 | 48) => Some(Scene::Classic),
                Some(49) => Some(Scene::Menu),
                Some(0) if self.scene.is_none() => Some(Scene::Ground),
                _ => None,
            },
        }
    }

    fn location(self, f: &Frame<'_>, place: Scene) -> Match {
        location::scene(
            f,
            place,
            self.scene == Some(27),
            self.flow == Some(42) && self.scene == Some(102),
        )
    }

    // These setup and exploration scenes have no battle HUD. Reuse mode
    // labels without inventing fighters or classifying generic flow IDs.
    fn fallback(self, f: &Frame<'_>) -> Option<Match> {
        if let Some(place) = self.place() {
            return Some(self.location(f, place));
        }
        let mode = match self.scene {
            Some(33) => 2,
            Some(34) => 18,
            Some(35 | 36) => 5,
            Some(37 | 38) => 6,
            Some(39 | 40) => 7,
            Some(41..=43) => 24,
            Some(44 | 45) => 25,
            Some(56..=60) => 9,
            Some(111..=117) => 1,
            _ if self.flow == Some(21) => 9,
            _ => return None,
        };
        Match::new(mode, 0, 0)
    }

    fn foreground(self) -> Option<Scene> {
        // The room main/viewing scenes can retain the previous round's HUD.
        if matches!(self.scene, Some(21..=28)) {
            return self.place();
        }
        // Live matches have priority over stale queue flags. Waiting at a
        // cabinet or searching in the background supersedes offline training.
        if matches!(self.hud, Some(14..=18 | 24 | 25)) || matches!(self.flow, Some(10 | 11)) {
            return None;
        }
        if self.hud.is_none() || matches!(self.hud, Some(0 | 2)) {
            if let Some(q) = self.queue() {
                return Some(q);
            }
            return self.place();
        }
        None
    }
}

#[derive(Default, Clone, Copy)]
struct Side {
    control: Option<i64>,
    member: Option<i64>,
}

fn own_slot(
    mode: i64,
    sides: [Side; 2],
    me: Option<i64>,
    own_character: Option<i64>,
    players: [i64; 2],
) -> Option<usize> {
    if matches!(mode, 13 | 23..=25) {
        return None;
    }
    let unique = |a, b| match (a, b) {
        (true, false) => Some(0),
        (false, true) => Some(1),
        _ => None,
    };
    let [left, right] = sides;
    if let Some(id) = me.filter(|id| *id >= 0)
        && let Some(slot) = unique(left.member == Some(id), right.member == Some(id))
    {
        return Some(slot);
    }
    if let Some(slot) = unique(left.control == Some(0), right.control == Some(0)) {
        return Some(slot);
    }
    if let Some(id) = own_character.filter(|id| *id > 0) {
        return unique(players[0] == id, players[1] == id);
    }
    None
}

fn identify(
    f: &Frame<'_>,
    desc: Object,
    mode: i64,
    players: [i64; 2],
    fighters: [Option<Object>; 2],
) -> Option<usize> {
    if matches!(mode, 13 | 23..=25) {
        return None;
    }
    let mut sides = [Side::default(); 2];
    for (index, side) in sides.iter_mut().enumerate() {
        if let Some(fighter) = fighters[index] {
            side.control = f.number(fighter, c"CtrlType", c"app.battle.FighterDesc.eCtrlType");
            side.member = f.number(fighter, c"SessionMemberIndex", c"System.Int32");
        }
    }
    let mut me = None;
    let mut own = None;
    if f.boolean(desc, c"IsNetwork") || matches!(mode, 14..=18) {
        me = f.number(desc, c"SelfSessionMemberindex", c"System.Int32");
        let member = f
            .singleton(c"app.network.NetworkManager")
            .and_then(|o| f.field(o, c"<Session>k__BackingField"))
            .and_then(|o| f.field(o, c"<FGBattle>k__BackingField"))
            .and_then(|o| f.field(o, c"<SelfBattleMemberInfo>k__BackingField"));
        if let Some(member) = member {
            me = f
                .number(member, c"MemberIndex", c"System.Int32")
                .filter(|id| *id >= 0)
                .or(me);
            if let Some(setting) = f.field(member, c"BattleSetting") {
                own = f.number(setting, c"FighterId", c"System.Int32");
            }
        }
    }
    own_slot(mode, sides, me, own, players)
}

fn resolve(c: Context, f: &Frame<'_>, desc: Option<Object>) -> (Option<Match>, Option<usize>) {
    if let Some(place) = c.foreground() {
        return (Some(c.location(f, place)), None);
    }
    let Some((mode, desc)) = c.hud.and_then(|m| classify(m, c.flow)).zip(desc) else {
        return (c.fallback(f), None);
    };
    let (a, b) = f
        .static_field(c"gBattle", c"Player")
        .and_then(|p| roster(f, p))
        .unwrap_or_default();
    let fighters = [f.fighter(desc, 0), f.fighter(desc, 1)];
    let ids = intro::ids(f, fighters);
    let mut players = [a.unwrap_or_default(), b.unwrap_or_default()];
    for (i, player) in players.iter_mut().enumerate() {
        if *player <= 0 {
            *player = ids[i];
        }
    }
    if matches!(mode, 2 | 3 | 4 | 24) && players.contains(&0) {
        return (c.fallback(f), None);
    }
    let side = identify(f, desc, mode, players, fighters);
    if side == Some(1) {
        players.swap(0, 1);
    }
    (Match::new(mode, players[0], players[1]), side)
}

pub(super) fn sample(frame: &Frame<'_>) -> Option<Match> {
    let (mut c, map) = Context::read(frame);
    let battle = battle(frame);
    c.hud = battle.map(|(_, m)| m);
    let early = intro::sample(c, frame, map);
    let (result, side) = match early {
        Some((state, side)) => (Some(state), side),
        None => resolve(c, frame, battle.map(|(o, _)| o)),
    };
    crate::overlay::detail(
        format!(
            "Flow {} {}   Scene {} {}\nHUD {}   本人 {}   匹配 {}   类型 {}   阶段 {}   入座 {}\n请求 {}   排位 {}   休闲 {}   战前 {}",
            c.flow.unwrap_or(-1),
            labels::name(labels::FLOW, c.flow),
            c.scene.unwrap_or(-1),
            labels::name(labels::SCENE, c.scene),
            c.hud.unwrap_or(-1),
            match side {
                Some(1) => "2P",
                Some(0) => "1P",
                _ => "—",
            },
            c.matching as u8,
            c.kind,
            c.phase,
            c.seated as u8,
            c.request,
            c.rank as u8,
            c.casual as u8,
            early.map_or(0, |(m, _)| m.ids().0)
        ),
        c.flow.unwrap_or(-1),
        c.scene.unwrap_or(-1),
        result.map(|m| m.ids().0),
    );
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queues_override_training_but_not_live_matches() {
        let mut c = Context {
            flow: Some(3),
            hud: Some(2),
            matching: true,
            phase: 9,
            kind: 2,
            ..Default::default()
        };
        assert_eq!(c.foreground(), Some(Scene::Casual));
        c.kind = 1;
        assert_eq!(c.foreground(), Some(Scene::Ranked));
        c.kind = 6;
        assert_eq!(c.foreground(), Some(Scene::Both));
        c.request = 1;
        assert_eq!(c.foreground(), Some(Scene::Cabinet));
        c.hud = Some(16);
        assert_eq!(c.foreground(), None);
        c.hud = Some(2);
        c.matching = false;
        c.phase = 0;
        assert_eq!(c.foreground(), None);
    }
    #[test]
    fn accepted_queue_conditions_override_stale_type() {
        let mut c = Context {
            flow: Some(0),
            scene: Some(4),
            matching: true,
            phase: 3,
            kind: 1,
            rank: true,
            casual: true,
            ..Default::default()
        };
        assert_eq!(c.foreground(), Some(Scene::Ground));
        c.phase = 9;
        c.rank = false;
        assert_eq!(c.foreground(), Some(Scene::Casual));
        c.flow = Some(3);
        c.scene = Some(14);
        c.hud = Some(2);
        assert_eq!(c.foreground(), Some(Scene::Casual));
        c.rank = true;
        assert_eq!(c.foreground(), Some(Scene::Both));
        c.kind = 2;
        c.casual = false;
        assert_eq!(c.foreground(), Some(Scene::Ranked));
        c.phase = 31;
        assert_eq!(c.foreground(), None);
        c.phase = 9;
        c.request = 3;
        assert_eq!(c.foreground(), None);
    }

    #[test]
    fn room_and_hub_scenes_use_the_live_enum() {
        assert_eq!(labels::name(labels::FLOW, Some(42)), "BATTLE_HUB");
        assert_eq!(labels::name(labels::SCENE, Some(27)), "eCustomRoomMain");
        assert_eq!(labels::name(labels::SCENE, Some(999)), "—");
        let mut c = Context {
            flow: Some(15),
            scene: Some(27),
            hud: Some(17),
            ..Default::default()
        };
        assert_eq!(c.foreground(), Some(Scene::Room));
        c.scene = Some(14);
        assert_eq!(c.foreground(), None);
        c.scene = Some(28);
        assert_eq!(c.foreground(), Some(Scene::RoomView));
        c.hud = None;
        c.scene = None;
        c.flow = Some(16);
        assert_eq!(c.foreground(), Some(Scene::Room));
        c.flow = Some(50);
        assert_eq!(c.foreground(), Some(Scene::Gallery));
        c.flow = Some(48);
        assert_eq!(c.foreground(), Some(Scene::Classic));
        c.flow = Some(49);
        assert_eq!(c.foreground(), Some(Scene::Menu));
    }

    #[test]
    fn idle_hub_and_menus() {
        let mut c = Context {
            flow: Some(42),
            scene: Some(102),
            kind: 1,
            request: 1,
            rank: true,
            casual: true,
            ..Default::default()
        };
        assert_eq!(c.foreground(), Some(Scene::Hub));
        c.seated = true;
        assert_eq!(c.foreground(), Some(Scene::Cabinet));
        c.seated = false;
        c.scene = Some(5);
        c.flow = Some(49);
        assert_eq!(c.foreground(), Some(Scene::Menu));
        c.scene = Some(4);
        c.flow = Some(0);
        assert_eq!(c.foreground(), Some(Scene::Ground));
    }
    #[test]
    fn player_side_is_not_screen_position() {
        let pair = [
            Side {
                control: Some(1),
                member: Some(9),
            },
            Side {
                control: Some(0),
                member: Some(3),
            },
        ];
        assert_eq!(own_slot(14, pair, Some(3), None, [2, 26]), Some(1));
        assert_eq!(own_slot(15, pair, Some(9), None, [2, 26]), Some(0));
        assert_eq!(own_slot(4, pair, None, None, [2, 26]), Some(1));
        assert_eq!(own_slot(24, pair, Some(3), None, [2, 26]), None);
        assert_eq!(
            own_slot(14, [Side::default(); 2], None, Some(26), [2, 26]),
            Some(1)
        );
    }
    #[test]
    fn covers_the_complete_enum_and_clears_non_battles() {
        for mode in 1..=32 {
            assert_eq!(classify(mode, Some(0)), Some(mode));
            assert_eq!(classify(mode, Some(48)), None);
        }
        for mode in 14..=18 {
            assert_eq!(classify(mode, Some(6)), Some(mode));
        }
        for mode in [0, -1, 33, 255] {
            assert_eq!(classify(mode, Some(10)), None);
        }
        assert_eq!(classify(2, Some(3)), Some(2));
        assert_eq!(classify(3, Some(2)), Some(3));
        assert_eq!(classify(4, Some(5)), Some(4));
        assert_eq!(classify(2, Some(2)), None);
        assert_eq!(classify(14, Some(11)), Some(24));
        assert_eq!(classify(16, Some(10)), Some(24));
    }
}
