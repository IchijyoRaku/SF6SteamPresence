//! Read room metadata only while inside the room. No user identifiers,
//! room IDs, chat, passwords or individual member records are requested.
use crate::{
    config::{Detail, Match, Scene},
    sdk::Frame,
};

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
        Scene::Room if in_room => room(f),
        Scene::Hub | Scene::Cabinet if in_hub => hub(f),
        _ => None,
    }
    .unwrap_or(Detail::None);
    state
}
