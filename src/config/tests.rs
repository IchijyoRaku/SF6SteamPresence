use super::*;

#[test]
fn non_battle_titles_use_no_stale_fighters() {
    let profile = Settings::parse(r#"{"game_name":"","show_p2":true,"debug_overlay":true,"scenes":{"CABINET_WAIT":"机台排队","MAIN_MENU":""}}"#).unwrap();
    assert!(profile.debug_overlay && !profile.debug_details);
    assert_eq!(profile.render(Match::scene(Scene::Menu)), None);
    for (scene, label) in [
        (Scene::Cabinet, "机台排队"),
        (Scene::Ground, "斗技战场"),
        (Scene::Hub, "格斗中心"),
        (Scene::Ranked, "排位赛匹配中"),
        (Scene::Casual, "休闲赛匹配中"),
    ] {
        assert_eq!(
            profile.render(Match::scene(scene)).unwrap(),
            format!("Street Fighter 6 - {label}")
        );
    }
}

#[test]
fn queue_uses_single_template_and_skips_missing_names() {
    let settings = Settings::parse(
        r#"{"show_p2":true,"characters":{"21":"Jamie","1":""},
            "player_separator":" / ","format":{"single":"{mode}{player_sep}[{p1}]"},
            "scenes":{"RANKED_SEARCH":"排队","CASUAL_SEARCH":""}}"#,
    )
    .unwrap();
    let queue = |id| settings.render(Match::queue(Scene::Ranked, id)).unwrap();
    assert_eq!(queue(Some(21)), "排队 / [Jamie]");
    for id in [None, Some(0), Some(1), Some(255)] {
        assert_eq!(queue(id), "街霸6 - 排队");
    }
    assert_eq!(settings.render(Match::queue(Scene::Casual, Some(21))), None);
}

#[test]
fn practice_ignores_p2_overrides_without_changing_online_training() {
    let config = r#"{
        "show_p2":true, "modes":{"TRAINING":"训练场"},
        "override":{"TRAINING":{"show_p2":true},"MISSION":{"show_p2":true}}
    }"#;
    assert_eq!(render(config, 2, 21, 1).unwrap(), "街霸6 - 训练场 | 杰米");
    assert_eq!(render(config, 7, 21, 1).unwrap(), "街霸6 - 连招锻炼 | 杰米");
    assert_eq!(
        render(config, 18, 21, 1).unwrap(),
        "街霸6 - 在线训练 | 杰米 vs 隆"
    );
}

#[test]
fn location_details_are_optional_and_use_the_custom_separator() {
    let mut room = Match::scene(Scene::Room);
    room.detail = Detail::Room {
        players: Some(1),
        capacity: Some(16),
        access: Some(1),
    };
    let mut hub = Match::scene(Scene::Hub);
    hub.detail = Detail::Hub {
        region: Some(1),
        server: 13,
    };
    let profile = Settings::parse("{}").unwrap();
    assert_eq!(profile.render(room).unwrap(), "街霸6 - 比赛间 | 公开 1/16");
    assert_eq!(profile.render(hub).unwrap(), "街霸6 - 格斗中心 | 亚洲0013");
    let profile = Settings::parse(
        r#"{"player_separator":" / ","show_privacy":false,"show_server":false,"scenes":{"CUSTOM_ROOM":"房间"}}"#,
    )
    .unwrap();
    assert_eq!(profile.render(room).unwrap(), "街霸6 - 房间 / 1/16");
    assert_eq!(profile.render(hub).unwrap(), "街霸6 - 格斗中心");
    let profile = Settings::parse(r#"{"show_population":false}"#).unwrap();
    assert_eq!(profile.render(room).unwrap(), "街霸6 - 比赛间 | 公开");
    room.detail = Detail::Room {
        players: None,
        capacity: None,
        access: Some(99),
    };
    assert_eq!(profile.render(room).unwrap(), "街霸6 - 比赛间");
}

#[test]
fn selected_character_rank_is_private_until_enabled_and_scoped_to_menus() {
    let mut state = Match::scene(Scene::Menu);
    let rank = Rank {
        fighter: 26,
        league: 36,
        master: 40,
        rating: 1600,
    };
    state.detail = Detail::Rank(rank);
    assert_eq!(
        Settings::parse("{}").unwrap().render(state).unwrap(),
        "街霸6 - 主菜单"
    );
    let profile = Settings::parse(r#"{"menu_rank":"detailed","ground_rank":"tier"}"#).unwrap();
    assert_eq!(
        profile.render(state).unwrap(),
        "街霸6 - 主菜单 | 维嘉 MR1600"
    );
    state = Match::scene(Scene::Ground);
    state.detail = Detail::Rank(rank);
    assert_eq!(
        profile.render(state).unwrap(),
        "街霸6 - 斗技战场 | 维嘉 High Master"
    );
    state.detail = Detail::Rank(Rank {
        fighter: 2,
        league: 23,
        master: 0,
        rating: 0,
    });
    assert_eq!(
        profile.render(state).unwrap(),
        "街霸6 - 斗技战场 | 卢克 Gold"
    );
    let profile = Settings::parse(
        r#"{"ground_rank":"division","characters":{"2":"Luke"},"player_separator":" / "}"#,
    )
    .unwrap();
    assert_eq!(
        profile.render(state).unwrap(),
        "街霸6 - 斗技战场 / Luke Gold3"
    );
    state.scene = Some(Scene::Ranked);
    assert_eq!(profile.render(state).unwrap(), "街霸6 - 排位赛匹配中");
    assert!(Settings::parse(r#"{"menu_rank":"unknown"}"#).is_err());
    assert!(Settings::parse(r#"{"ground_rank":true}"#).is_err());
}

#[test]
fn rank_boundaries_and_master_names() {
    use rank::Display::{Detailed, Division, Tier};
    let mut rank = Rank {
        fighter: 2,
        league: 0,
        master: 0,
        rating: 0,
    };
    for (id, expected) in [
        (1, "Rookie1"),
        (6, "Iron1"),
        (15, "Bronze5"),
        (17, "Silver2"),
        (23, "Gold3"),
        (29, "Platinum4"),
        (35, "Diamond5"),
        (36, "Master"),
        (37, "Legend"),
        (39, "未定级"),
        (40, "High Master"),
        (41, "Grand Master"),
        (42, "Ultimate Master"),
    ] {
        rank.league = id;
        assert_eq!(Detailed.format(rank).as_deref(), Some(expected));
    }
    for id in [0, 38, 255] {
        rank.league = id;
        assert_eq!(Detailed.format(rank), None);
    }
    rank.league = 36;
    for (mr, expected) in [
        (1500, "Master"),
        (1600, "High Master"),
        (1700, "Grand Master"),
        (1800, "Ultimate Master"),
    ] {
        rank.rating = mr;
        assert_eq!(Tier.format(rank).as_deref(), Some(expected));
        assert_eq!(Division.format(rank), Tier.format(rank));
        assert_eq!(Detailed.format(rank).unwrap(), format!("MR{mr}"));
    }
    rank.master = 37;
    assert_eq!(Tier.format(rank).as_deref(), Some("Legend"));
    assert_eq!(Detailed.format(rank).as_deref(), Some("MR1800"));
}

fn render(config: &str, mode: i64, p1: i64, p2: i64) -> Option<String> {
    Settings::parse(config)
        .unwrap()
        .render(Match::new(mode, p1, p2)?)
}

fn assert_title(actual: &str, expected: &str) {
    assert!(actual.len() <= LIMIT);
    if expected.len() <= LIMIT {
        assert_eq!(actual, expected);
    } else {
        let prefix = actual.strip_suffix('…').expect("missing ellipsis");
        assert!(expected.starts_with(prefix));
        let next = expected[prefix.len()..].chars().next().unwrap();
        assert!(actual.len() + next.len_utf8() > LIMIT);
    }
}

#[test]
fn all_modes_and_roster_pairs_with_and_without_p2() {
    let single = Settings::parse(DEFAULTS).unwrap();
    let double = Settings::parse(r#"{"show_p2":true}"#).unwrap();
    assert_eq!(single.names.len(), 32);
    assert_eq!(single.modes.len(), 32);
    for (index, mode) in single.modes.iter().enumerate() {
        let label = &mode.label;
        for (&a, name_a) in &single.names {
            for (&b, name_b) in &single.names {
                let state = Match::new((index + 1) as i64, a.into(), b.into()).unwrap();
                let one = single.render(state).unwrap();
                let both = double.render(state).unwrap();
                assert_title(&one, &format!("街霸6 - {label} | {name_a}"));
                if matches!(index + 1, 2 | 7) {
                    assert_eq!(both, one);
                } else {
                    assert_title(&both, &format!("街霸6 - {label} | {name_a} vs {name_b}"));
                }
            }
        }
    }
}

#[test]
fn default_and_partial_settings_preserve_missing_aliases() {
    for config in [DEFAULTS, "{}"] {
        assert_eq!(render(config, 2, 26, 2).unwrap(), "街霸6 - 训练 | 维嘉");
    }
    let config = r#"{
        "game_name": "",
        "separator": " / ",
        "player_separator": " · ",
        "show_p2": true,
        "modes": {"TRAINING": "练习"},
        "characters": {"26": "Bison"}
    }"#;
    assert_eq!(
        render(config, 2, 26, 2).unwrap(),
        "Street Fighter 6 / 练习 · Bison"
    );
    assert_eq!(
        render(config, 2, 26, 0).unwrap(),
        "Street Fighter 6 / 练习 · Bison"
    );
    assert_eq!(render(config, 2, 0, 2).unwrap(), "Street Fighter 6 / 练习");
    assert_eq!(
        render(config, 24, 1, 0).unwrap(),
        "Street Fighter 6 / 回放 · 隆"
    );
}

#[test]
fn custom_templates_and_per_mode_overrides() {
    let config = r#"{
        "game_name": "SF6",
        "format": {"single": "{game}{sep}{mode} [{p1}]"},
        "override": {
            "REPLAY": {
                "show_p2": true,
                "both": "{game}{sep}{mode}{player_sep}{p1} / {p2}"
            }
        }
    }"#;
    assert_eq!(render(config, 24, 1, 9).unwrap(), "SF6 - 回放 | 隆 / 嘉米");
    assert_eq!(render(config, 24, 1, 0).unwrap(), "SF6 - 回放 [隆]");
    assert_eq!(render(config, 2, 1, 9).unwrap(), "SF6 - 训练 [隆]");
    assert_eq!(render(config, 24, 0, 9).unwrap(), "SF6 - 回放");
}

#[test]
fn compact_saves_only_changes_and_round_trips() {
    assert_eq!(compact(&document("{}").unwrap()).unwrap().trim(), "{}");
    let full = document(r#"{"characters":{"26":"Bison"},"show_p2":true}"#).unwrap();
    let saved = compact(&full).unwrap();
    assert!(!saved.contains("TRAINING"));
    assert!(!saved.contains("卢克"));
    assert_eq!(document(&saved).unwrap(), full);
}

#[test]
fn legacy_templates_and_overrides_migrate_once() {
    let toml = r#"
        game_name = "SF6"
        [format]
        single = "{game}{sep}{mode} {p1}"
        [characters]
        26 = "Bison"
        [override.REPLAY]
        show_p2 = true
        both = "{mode} {p1} / {p2}"
        [override.ARCADE]
        single = "{mode}【{p1}】"
    "#;
    let json = migrate(toml).unwrap();
    assert_eq!(render(&json, 2, 26, 2).unwrap(), "SF6 - 训练 | Bison");
    assert_eq!(render(&json, 24, 26, 2).unwrap(), "回放 | Bison / 卢克");
    assert_eq!(render(&json, 1, 26, 2).unwrap(), "街机【Bison】");
    assert!(migrate("enabled = ???").is_err());
}

#[test]
fn reject_incomplete_or_invalid_reloads() {
    for invalid in [
        "",
        r#"{"enabled":"#,
        r#"{"enabled":"false"}"#,
        r#"{"separator":"\n"}"#,
        r#"{"player_separator":"\u0000"}"#,
        r#"{"format":{"single":"{p2}"}}"#,
        r#"{"format":{"both":"{p3}"}}"#,
        r#"{"format":{"mode_only":"{mode} {p1}"}}"#,
        r#"{"modes":{"BAD_KEY":"训练"}}"#,
        r#"{"override":{"BAD_KEY":{"show_p2":true}}}"#,
        r#"{"override":{"TRAINING":{"show_p2":1}}}"#,
    ] {
        assert!(Settings::parse(invalid).is_err(), "accepted {invalid:?}");
    }
}

#[test]
fn bom_and_utf8_byte_limit() {
    let alias = "街".repeat(18);
    let config = format!("\u{feff}{{\"characters\":{{\"26\":\"{alias}\"}}}}");
    let title = render(&config, 2, 26, 2).unwrap();
    assert_title(&title, &format!("街霸6 - 训练 | {alias}"));
}

#[test]
fn restore_conditions() {
    for mode in [0, -1, 33, 1000] {
        assert_eq!(render("{}", mode, 1, 2), None);
    }
    assert_eq!(render(r#"{"enabled":false}"#, 2, 26, 2), None);
    let hidden = r#"{"modes":{"REPLAY":""}}"#;
    assert_eq!(render(hidden, 24, 1, 2), None);
    assert_eq!(render(hidden, 2, 26, 2).unwrap(), "街霸6 - 训练 | 维嘉");
    assert_eq!(render("{}", 9, 23, 24).unwrap(), "街霸6 - 环球游历");
}
