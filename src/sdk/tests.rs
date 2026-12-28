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
        id @ (1 | 8 | 22 | 25) => id as Ptr,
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
    let word = if obj as usize == 20 { &SECOND } else { &f.3 };
    ptr::from_ref(word).cast_mut().cast()
}
unsafe extern "C" fn valid(obj: Ptr) -> bool {
    matches!(obj as usize, 1..=25)
}
unsafe extern "C" fn value_type(ty: Ptr) -> bool {
    matches!(ty as usize, 7 | 11 | 16 | 20 | 21 | 26)
}
unsafe extern "C" fn derived(ty: Ptr, base: Ptr) -> bool {
    base as usize == 18 && matches!(ty as usize, 3 | 14 | 15)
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
