//! A battle flow owns its BattleDesc before the HUD and gBattle exist.
//! Only read the current flow. Never retain a fighter across callbacks.
use super::{Context, Frame, Match, Object, classify, identify};

pub(super) fn ids(f: &Frame<'_>, fighters: [Option<Object>; 2]) -> [i64; 2] {
    fighters.map(|fighter| {
        fighter
            .and_then(|v| f.number(v, c"FighterId", c"System.Int32"))
            .filter(|id| matches!(id, 1..=22 | 25..=59))
            .unwrap_or(0)
    })
}

fn eligible(c: Context) -> bool {
    // The online flow is shared by ranked and casual. Do not require the
    // cabinet CPU scene sequence for online games.
    if matches!(c.scene, Some(3..=10 | 21..=28 | 52..=54 | 94..=109)) {
        return false;
    }
    matches!(c.scene, Some(12 | 13 | 18 | 20 | 29..=31 | 34))
        || (matches!(c.flow, Some(4 | 6 | 17 | 19)) && c.scene != Some(14))
        || (c.scene == Some(14) && c.hud.unwrap_or(0) == 0)
}

fn valid_mode(c: Context, raw: i64) -> Option<i64> {
    match (c.flow, raw) {
        (Some(6), 14..=18) | (Some(19), 21..=23) | (Some(17), 20) | (Some(4), 18) => Some(raw),
        (Some(4 | 6 | 17 | 19), _) => None,
        _ => classify(raw, c.flow),
    }
}

pub(super) fn sample(
    c: Context,
    f: &Frame<'_>,
    map: Option<Object>,
) -> Option<(Match, Option<usize>)> {
    if !eligible(c) {
        return None;
    }
    let map = map.filter(|&o| f.is(o, c"app.battle.BattleFlowMap"))?;
    let desc = f.field(map, c"m_desc")?;
    let rule = f.field(desc, c"Rule")?;
    let mode = valid_mode(c, f.number(rule, c"GameMode", c"app.EGameMode")?)?;
    // A queued background search still takes precedence over training.
    if mode == 2 && c.queue().is_some() {
        return None;
    }
    let fighters = [f.fighter(desc, 0), f.fighter(desc, 1)];
    let mut players = ids(f, fighters);
    if players == [0, 0] {
        return None;
    }
    let side = identify(f, desc, mode, players, fighters);
    if side == Some(1) {
        players.swap(0, 1);
    } else if side.is_none() && matches!(mode, 14..=18) && players.contains(&0) {
        // An incomplete online pair could consist of the opponent alone.
        return None;
    }
    Some((Match::new(mode, players[0], players[1])?, side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_uses_mode_not_matching_type_or_cpu_scene_numbers() {
        let mut c = Context {
            flow: Some(6),
            kind: 1,
            scene: Some(18),
            ..Default::default()
        };
        for scene in [12, 13, 18, 20, 29, 31, 14, 999] {
            c.scene = Some(scene);
            assert!(eligible(c));
            assert_eq!(valid_mode(c, 14), Some(14));
            assert_eq!(valid_mode(c, 15), Some(15));
            assert_eq!(valid_mode(c, 2), None);
        }
        for scene in [4, 5, 27, 102] {
            c.scene = Some(scene);
            assert!(!eligible(c));
        }
        c.scene = Some(14);
        c.hud = Some(15);
        assert!(!eligible(c));
    }
}
