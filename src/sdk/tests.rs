//! Offline 1.15 function tables. Handles are opaque IDs, never dereferenced.
//! Only the static field storage and the caller's argument/result buffers are real.
use super::*;

const TYPES: &[&str] = &[
    "",
    "app.GuiManager",
    "app.GuiManager.GuiHudManager",
    "app.HudManagerBase[]",
    "app.BattleHudManager",
    "app.battle.BattleDesc",
    "app.battle.BattleRule",
    "app.EGameMode",
    "app.bFlowManager",
    "app.bFlowManager.FlowWork",
    "app.FlowMapBase",
    "app.constant.FlowMap.eID",
    "gBattle",
    "nBattle.sPlayer",
    "nBattle.cPlayer[]",
    "System.UInt32[]",
    "System.UInt32",
    "nBattle.cPlayer",
    "System.Array",
    "app.HudManagerBase",
    "System.UInt16",
    "System.Int32",
    "app.CustomRoomManager",
    "app.network.rpc.CustomRoomSessionRpc.RoomInfo",
    "PlayerList",
    "app.BattleHubManager",
    "app.constant.scn.Index",
    "app.battle.BattleFlowMap", // 27
    "Teams",
    "Teams[]",
    "TeamA",
    "TeamB",
    "MembersA",
    "MembersB",
    "MembersA[]",
    "MembersB[]",
    "app.battle.FighterDesc", // 36
    "app.battle.FighterDesc.eCtrlType",
    "app.TemporarilyDataManager",
    "TempData",
    "app.network.NetworkManager",
    "WebApi",
    "Hato",
    "Leagues",
    "Leagues[]",
    "RankA",
    "RankB",
];

// Declaring type, name, field type, little-endian value or object handle.
type Field = (usize, &'static str, usize, usize);
static FIELDS: &[Field] = &[
    (1, "<Hud>k__BackingField", 2, 2),
    (2, "mHudManagerList", 3, 3),
    (4, "<BattleDesc>k__BackingField", 5, 5),
    (5, "Rule", 6, 6),
    (6, "GameMode", 7, 0xff02), // Only the low byte belongs to EGameMode.
    (8, "m_flow_work", 9, 9),
    (9, "_FlowMap", 10, 10),
    (10, "_ID", 11, 3),
    (12, "Player", 13, 13),
    (13, "mcPlayer", 14, 14),
    (13, "mPlayerType", 15, 15),
    (16, "mValue", 16, 26),
    (9, "_SceneId", 26, 14),
    (22, "<RoomInfo>k__BackingField", 23, 23),
    (23, "PublicSlotCount", 20, 0xffff000c),
    (23, "PrivateSlotCount", 20, 4),
    (23, "PublishingSettings", 20, 0xffff0002),
    (23, "PlayerList", 24, 24),
    (24, "_size", 21, 3),
    (25, "<RegionId>k__BackingField", 16, 1),
    (25, "<ServerNo>k__BackingField", 16, 13),
    (10, "m_desc", 5, 5),
    (5, "Teams", 28, 28),
    (28, "_size", 21, 2),
    (28, "_items", 29, 29),
    (30, "Fighters", 32, 32),
    (31, "Fighters", 33, 33),
    (32, "_size", 21, 1),
    (33, "_size", 21, 1),
    (32, "_items", 34, 34),
    (33, "_items", 35, 35),
    (36, "FighterId", 21, 21),
    (36, "CtrlType", 37, 0),
    (38, "Data", 39, 39),
    (39, "_MatchingFighterId", 16, 2),
    (40, "<WebApi>k__BackingField", 41, 41),
    (41, "<Hato>k__BackingField", 42, 42),
    (42, "LeagueParamList", 43, 43),
    (43, "_items", 44, 44),
    (43, "_size", 21, 2),
    (45, "character_id", 16, 26),
    (45, "league_rank", 16, 36),
    (45, "master_rating", 21, 1600),
    (46, "character_id", 16, 2),
    (46, "league_rank", 16, 23),
];

fn field(id: Ptr) -> Option<&'static Field> {
    FIELDS.get((id as usize).checked_sub(1)?)
}
unsafe extern "C" fn database() -> Ptr {
    ptr::without_provenance_mut(100)
}
unsafe extern "C" fn lookup(db: Ptr, name: *const c_char) -> Ptr {
    if db != unsafe { database() } {
        return ptr::null_mut();
    }
    let key = unsafe { CStr::from_ptr(name) }.to_bytes();
    TYPES
        .iter()
        .position(|s| s.as_bytes() == key)
        .unwrap_or_default() as Ptr
}
unsafe extern "C" fn singleton(name: *const c_char) -> Ptr {
    match unsafe { lookup(database(), name) } as usize {
        id @ (1 | 8 | 22 | 25 | 38 | 40) => id as Ptr,
        _ => ptr::null_mut(),
    }
}
unsafe extern "C" fn find_field(ty: Ptr, name: *const c_char) -> Ptr {
    let key = unsafe { CStr::from_ptr(name) }.to_bytes();
    FIELDS
        .iter()
        .position(|f| f.0 == ty as usize && f.1.as_bytes() == key)
        .map_or(ptr::null_mut(), |i| (i + 1) as Ptr)
}
unsafe extern "C" fn field_type(id: Ptr) -> Ptr {
    field(id).map_or(ptr::null_mut(), |f| f.2 as Ptr)
}
unsafe extern "C" fn is_static(id: Ptr) -> bool {
    field(id).is_some_and(|f| f.0 == 12)
}
unsafe extern "C" fn object_type(obj: Ptr) -> Ptr {
    // Two distinct boxed UInt32 objects and two player objects.
    match obj as usize {
        20 => ptr::without_provenance_mut(16),
        21 => ptr::without_provenance_mut(17),
        47 => ptr::without_provenance_mut(36),
        _ => obj,
    }
}
unsafe extern "C" fn storage(id: Ptr, obj: Ptr, unboxed: bool) -> Ptr {
    let Some(f) = field(id) else {
        return ptr::null_mut();
    };
    let owner = if obj.is_null() {
        12
    } else {
        (unsafe { object_type(obj) }) as usize
    };
    if unboxed || f.0 != owner {
        return ptr::null_mut();
    }
    static SECOND: usize = 2;
    static CPU: usize = 22;
    let word = match (obj as usize, f.1) {
        (20, _) | (47, "CtrlType") => &SECOND,
        (47, "FighterId") => &CPU,
        _ => &f.3,
    };
    ptr::from_ref(word).cast_mut().cast()
}
unsafe extern "C" fn valid(obj: Ptr) -> bool {
    matches!(obj as usize, 1..=47)
}
unsafe extern "C" fn value_type(ty: Ptr) -> bool {
    matches!(ty as usize, 7 | 11 | 16 | 20 | 21 | 26 | 37)
}
unsafe extern "C" fn derived(ty: Ptr, base: Ptr) -> bool {
    matches!(
        (base as usize, ty as usize),
        (18, 3 | 14 | 15 | 29 | 34 | 35 | 44) | (27, 10)
    )
}
unsafe extern "C" fn method(ty: Ptr, name: *const c_char) -> Ptr {
    match (ty as usize, unsafe { CStr::from_ptr(name) }.to_bytes()) {
        (18, b"GetLength(System.Int32)") => ptr::without_provenance_mut(1),
        (18, b"GetValue(System.Int32)") => ptr::without_provenance_mut(2),
        _ => ptr::null_mut(),
    }
}
unsafe extern "C" fn invoke(
    m: Ptr,
    obj: Ptr,
    args: *mut Ptr,
    size: u32,
    out: Ptr,
    cap: u32,
) -> i32 {
    if args.is_null() || size != 8 || out.is_null() || cap < 129 {
        return -1;
    }
    let row = match obj as usize {
        3 => [19, 4], // Non-battle HUD first.
        14 => [17, 21],
        15 => [16, 20],
        29 => [30, 31],
        34 => [36, 0],
        35 => [47, 0],
        44 => [45, 46],
        _ => return -1,
    };
    let result = match (m as usize, unsafe { args.read() } as usize) {
        (1, 0) => row.len(),
        (2, i) if i < row.len() => row[i],
        _ => return -1,
    };
    unsafe { out.cast::<usize>().write_unaligned(result) };
    0
}

fn mock_api() -> Api {
    Api {
        functions: Functions {
            tdb: database,
            resources: 0,
            context: database,
            type_of: 0,
            singleton,
        },
        tdb: Tdb {
            unused: [0; 9],
            find_type: lookup,
        },
        types: Types {
            unused: [0; 12],
            derived,
            derived_by_name: 0,
            value_type,
            unused2: [0; 5],
            method,
            field: find_field,
        },
        methods: Methods { invoke },
        fields: Fields {
            names: [0; 2],
            ty: field_type,
            offsets: [0; 3],
            is_static,
            unused: [0; 2],
            data: storage,
        },
        managed: Managed {
            unused: [0; 2],
            ty: object_type,
            valid,
        },
    }
}

#[test]
fn sample_training_from_native_tables() {
    let api = mock_api();
    let frame = Frame {
        api: &api,
        db: NonNull::new(unsafe { database() }).unwrap(),
    };
    assert_eq!(
        crate::game::sample(&frame),
        crate::config::Match::new(2, 26, 2)
    );
}

#[test]
fn queues_read_the_selected_fighter_without_a_league_cache() {
    use crate::config::{Scene, Settings};
    unsafe extern "C" fn queue_data(id: Ptr, obj: Ptr, unboxed: bool) -> Ptr {
        static JAMIE: usize = 21;
        match field(id).map(|f| f.1) {
            Some("_MatchingFighterId") => ptr::from_ref(&JAMIE).cast_mut().cast(),
            Some("LeagueParamList") => ptr::null_mut(),
            _ => unsafe { storage(id, obj, unboxed) },
        }
    }
    let mut api = mock_api();
    api.fields.data = queue_data;
    let frame = Frame {
        api: &api,
        db: NonNull::new(unsafe { database() }).unwrap(),
    };
    let settings = Settings::parse(r#"{"show_p2":true,"menu_rank":"detailed"}"#).unwrap();
    for (scene, expected) in [
        (Scene::Ranked, "街霸6 - 排位赛匹配中 | 杰米"),
        (Scene::Casual, "街霸6 - 休闲赛匹配中 | 杰米"),
        (Scene::Both, "街霸6 - 排位 / 休闲匹配中 | 杰米"),
        (Scene::Search, "街霸6 - 匹配中 | 杰米"),
        (Scene::Cabinet, "街霸6 - 机台待战 | 亚洲0013"),
        (Scene::Menu, "街霸6 - 主菜单"),
    ] {
        let state = crate::game::location::scene(&frame, scene, false, true);
        assert_eq!(settings.render(state).unwrap(), expected);
    }
}

#[test]
fn menu_looks_up_the_selected_fighter_not_the_first_rank() {
    let api = mock_api();
    let frame = Frame {
        api: &api,
        db: NonNull::new(unsafe { database() }).unwrap(),
    };
    let state = crate::game::location::scene(&frame, crate::config::Scene::Ground, false, false);
    let settings = crate::config::Settings::parse(r#"{"ground_rank":"detailed"}"#).unwrap();
    assert_eq!(
        settings.render(state).unwrap(),
        "街霸6 - 斗技战场 | 卢克 Gold3"
    );
}

#[test]
fn intro_uses_map_teams_before_hud_and_reorders_online_sides() {
    // The post-update SDK reads these mock numbers on the calling thread.
    thread_local! {
        static SNAPSHOT: std::cell::Cell<[usize; 5]> = const { std::cell::Cell::new([0; 5]) };
    }
    unsafe extern "C" fn intro_data(id: Ptr, obj: Ptr, unboxed: bool) -> Ptr {
        let index = match (field(id).map(|f| f.1), obj as usize) {
            (Some("_ID"), _) => 0,
            (Some("_SceneId"), _) => 1,
            (Some("GameMode"), _) => 2,
            (Some("CtrlType"), 36) => 3,
            (Some("CtrlType"), 47) => 4,
            (Some("<Hud>k__BackingField"), _) => return ptr::null_mut(),
            _ => return unsafe { storage(id, obj, unboxed) },
        };
        SNAPSHOT.with(|s| s.as_ptr().cast::<usize>().wrapping_add(index).cast())
    }
    let mut api = mock_api();
    api.fields.data = intro_data;
    let frame = Frame {
        api: &api,
        db: NonNull::new(unsafe { database() }).unwrap(),
    };
    for (snapshot, expected) in [
        ([19, 31, 22, 0, 2], (22, 21, 22)),
        ([19, 13, 22, 0, 2], (22, 21, 22)),
        ([19, 14, 22, 0, 2], (22, 21, 22)),
        ([6, 12, 14, 1, 0], (14, 22, 21)),
        ([6, 13, 15, 0, 1], (15, 21, 22)),
    ] {
        SNAPSHOT.set(snapshot);
        assert_eq!(crate::game::sample(&frame).unwrap().ids(), expected);
    }
    SNAPSHOT.set([19, 31, 0, 0, 2]);
    assert!(crate::game::sample(&frame).is_none());
}

#[test]
fn room_slots_and_hub_server_from_native_tables() {
    use crate::{config::Scene, game::location::scene};
    let api = mock_api();
    let frame = Frame {
        api: &api,
        db: NonNull::new(unsafe { database() }).unwrap(),
    };
    let profile = crate::config::Settings::parse("{}").unwrap();
    for (place, room, hub, title) in [
        (Scene::Room, true, false, "比赛间 | 私人 3/16"),
        (Scene::Room, false, false, "比赛间"),
        (Scene::Hub, false, true, "格斗中心 | 亚洲0013"),
        (Scene::Cabinet, false, true, "机台待战 | 亚洲0013"),
        (Scene::Hub, false, false, "格斗中心"),
    ] {
        let result = profile.render(scene(&frame, place, room, hub)).unwrap();
        assert_eq!(result, format!("街霸6 - {title}"));
    }
}
