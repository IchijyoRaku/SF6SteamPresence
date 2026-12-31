//! Read room metadata only while inside the room. No user identifiers,
//! room IDs, chat, passwords or individual member records are requested.
use crate::{
    config::{Detail, Match, Rank, Scene},
    sdk::Frame,
};

// The training fighter may differ, and MatchingManager can retain its default.
// The queued selection is available independently of the league cache.
fn selected_fighter(f: &Frame<'_>) -> Option<u8> {
    let temp = f.singleton(c"app.TemporarilyDataManager")?;
    let data = f.field(temp, c"Data")?;
    let id = f.number(data, c"_MatchingFighterId", c"System.UInt32")?;
    u8::try_from(id).ok().filter(|v| *v != 0)
}

fn selected_rank(f: &Frame<'_>) -> Option<Detail> {
    let fighter = selected_fighter(f)?;
    let id = i64::from(fighter);
    let network = f.singleton(c"app.network.NetworkManager")?;
    let api = f.field(network, c"<WebApi>k__BackingField")?;
    let hato = f.field(api, c"<Hato>k__BackingField")?;
    let list = f.field(hato, c"LeagueParamList")?;
    let size = usize::try_from(f.number(list, c"_size", c"System.Int32")?).ok()?;
    let entries = f.array(f.field(list, c"_items")?)?;
    let entry = (0..size.min(entries.len).min(128))
        .filter_map(|i| entries.get(i))
        .find(|&o| f.number(o, c"character_id", c"System.UInt32") == Some(id))?;
    Some(Detail::Rank(Rank {
        fighter,
        league: f.number(entry, c"league_rank", c"System.UInt32")?,
        master: f
            .number(entry, c"master_league", c"System.UInt32")
            .unwrap_or(0),
        rating: f
            .number(entry, c"master_rating", c"System.Int32")
            .unwrap_or(0),
    }))
}

fn room(f: &Frame<'_>) -> Option<Detail> {
    let manager = f.singleton(c"app.CustomRoomManager")?;
    let info = f.field(manager, c"<RoomInfo>k__BackingField")?;
    let players = f
        .field(info, c"PlayerList")
        .and_then(|list| f.number(list, c"_size", c"System.Int32"));
    let public = f.number(info, c"PublicSlotCount", c"System.UInt16");
    let private = f.number(info, c"PrivateSlotCount", c"System.UInt16");
    Some(Detail::Room {
        players,
        capacity: public.zip(private).map(|(a, b)| a + b),
        access: f.number(info, c"PublishingSettings", c"System.UInt16"),
    })
}

fn hub(f: &Frame<'_>) -> Option<Detail> {
    let manager = f.singleton(c"app.BattleHubManager")?;
    let server = f.number(manager, c"<ServerNo>k__BackingField", c"System.UInt32")?;
    let region = f.number(manager, c"<RegionId>k__BackingField", c"System.UInt32");
    (server > 0).then_some(Detail::Hub { region, server })
}

pub(crate) fn scene(f: &Frame<'_>, scene: Scene, in_room: bool, in_hub: bool) -> Match {
    let mut state = Match::scene(scene);
    state.detail = match scene {
        Scene::Ranked | Scene::Casual | Scene::Both | Scene::Search => {
            return Match::queue(scene, selected_fighter(f));
        }
        Scene::Menu | Scene::Ground => selected_rank(f),
        Scene::Room if in_room => room(f),
        Scene::Hub | Scene::Cabinet if in_hub => hub(f),
        _ => None,
    }
    .unwrap_or(Detail::None);
    state
}
