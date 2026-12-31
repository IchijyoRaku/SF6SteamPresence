-- 在独立 Lua 环境中模拟编辑操作。无游戏对象和 Steam 依赖。
local now, version, writes, depth = 0, 1, 0, 0
local input, lines, handlers = {}, {}, {}
local function copy(x)
    if type(x) ~= "table" then return x end
    local y = {}
    for k, v in pairs(x) do y[k] = copy(v) end
    return y
end
local defaults = {
    scenes={MAIN_MENU="主菜单",FIGHTING_GROUND="斗技战场",BATTLE_HUB="格斗中心",CABINET_WAIT="机台待战",
        RANKED_SEARCH="排位赛匹配中",CASUAL_SEARCH="休闲赛匹配中",BOTH_SEARCH="排位和休闲",ONLINE_SEARCH="匹配中",
        CUSTOM_ROOM="比赛间",ROOM_VIEW="比赛间观战",GALLERY="画廊",CLASSIC_GAME="经典游戏",AVATAR_ROOM="虚拟形象比赛间",
        FIGHTER_SELECT="选择角色",STAGE_SELECT="选择场地",SIDE_SELECT="选择站位",TITLE="标题画面"},
    menu_rank="off",ground_rank="off",
    show_population=true,show_privacy=true,show_server=true,
    debug_overlay=false,debug_details=false,
    enabled = true, show_p2 = false, game_name = "街霸6",
    separator = " - ", player_separator = " | ",
    modes = { TRAINING = "训练", REPLAY = "回放", MISSION = "连招锻炼" },
    characters = { ["2"] = "卢克", ["26"] = "维嘉" },
    format = { single = "{mode}{player_sep}{p1}", both = "{p1} vs {p2}", mode_only = "{mode}" },
}
local saved = copy(defaults)
local function widget(label, current)
    if input[label] == nil then return false, current end
    local value = input[label]
    input[label] = nil
    return true, value
end
local env = setmetatable({
    os = {clock = function() return now end},
    re = {},
    imgui = {
        tree_node = function() depth = depth + 1 return true end,
        tree_pop = function() depth = depth - 1 end,
        same_line = function() end,
        text = function(text) lines[#lines + 1] = text end,
        checkbox = widget, input_text = widget, combo = widget, button = widget,
    },
    json = {load_string = copy, dump_string = copy},
    sf6_presence_settings = function() return saved end,
    sf6_presence_defaults = function() return defaults end,
    sf6_presence_revision = function() return version end,
    sf6_presence_save = function(cfg)
        if cfg.format.single == "bad" then return "invalid format" end
        writes, version, saved = writes + 1, version + 1, copy(cfg)
        return ""
    end,
    sf6_presence_preview = function(c)
        return c.game_name .. c.separator .. c.modes.TRAINING .. c.player_separator .. c.characters["26"]
    end,
    sf6_presence_status = function() return "OK" end,
}, {__index = _G})
env._G = env
for _, event in ipairs({"on_frame", "on_config_save", "on_script_reset", "on_draw_ui"}) do
    env.re[event] = function(fn) handlers[event] = fn end
end
assert(load(PLUGIN_SOURCE, "@SF6SteamPresence.lua", "t", env))()
local function draw(edits)
    input, lines = edits or {}, {}
    handlers.on_draw_ui()
    assert(not next(input), "有未触发的操作 " .. tostring(next(input)))
    assert(depth == 0, "树节点未闭合")
    return table.concat(lines, "\n")
end
local function tick(dt)
    now = now + dt
    handlers.on_frame()
end

assert(draw():find("街霸6 - 训练 | 维嘉", 1, true))
assert(writes == 0)
draw({["启用插件"] = false})
assert(not saved.enabled and writes == 1)
draw({["启用插件"] = true, ["显示 2P"] = true})
assert(saved.enabled and saved.show_p2)
draw({["游戏名"] = "SF6", ["游戏名分隔符"] = "/", ["角色分隔符"] = " · "})
tick(0.1)
assert(saved.game_name == "街霸6")
assert(draw():find("SF6/训练 · 维嘉", 1, true))
tick(0.4)
assert(saved.game_name == "SF6" and writes == 3)
assert(draw({["选择模式"] = 1}):find("此模式只显示本人角色。", 1, true))
assert(draw({["选择角色"] = 2, ["显示名称##26"] = "Bison", ["选择模式"] = 3, ["模式名称##TRAINING"] = "练习"}):find("此模式只显示本人角色。", 1, true))
handlers.on_config_save()
assert(saved.characters["26"] == "Bison" and saved.modes.TRAINING == "练习")
draw({["选择模式"] = 2, ["角色显示"] = 2, ["仅模式##mode"] = "{game}"})
assert(saved.override.REPLAY.show_p2 == false and saved.override.REPLAY.mode_only == "{game}")
draw({["角色显示"] = 1, ["仅模式##mode"] = "{mode}"})
assert(saved.override == nil)
draw({["选择模式"] = 3, ["重置此模式"] = true, ["重置此角色"] = true})
assert(saved.characters["26"] == "维嘉" and saved.modes.TRAINING == "训练")
draw({["只显示 1P"] = "bad"})
tick(1)
assert(draw():find("invalid format", 1, true))
assert(saved.format.single ~= "bad")
draw({["重新载入"] = true})
draw({["游戏名"] = "本地草稿"})
saved.game_name, version = "外部名称", version + 1
tick(1)
assert(draw():find("外部配置已更新", 1, true))
assert(saved.game_name == "外部名称")
draw({["重新载入"] = true})
assert(draw():find("外部名称", 1, true))
saved.game_name, version = "热更新", version + 1
assert(draw():find("热更新", 1, true))
draw({["恢复默认设置"] = true})
assert(saved.game_name == "热更新")
draw({["确认恢复全部默认值"] = true})
assert(saved.game_name == "街霸6" and not saved.show_p2)
draw({["游戏名"] = "立即保存"})
handlers.on_script_reset()
assert(saved.game_name == "立即保存")
draw({["独立显示 Steam 状态"]=true,["附加场景和匹配编号"]=true,["主菜单##MAIN_MENU"]="菜单"})
assert(saved.debug_overlay and saved.debug_details and saved.scenes.MAIN_MENU=="菜单")
draw({["显示比赛间人数"]=false,["显示比赛间公开设置"]=false,["显示格斗中心服务器"]=false,["比赛间##CUSTOM_ROOM"]="房间"})
assert(not saved.show_population and not saved.show_privacy and not saved.show_server and saved.scenes.CUSTOM_ROOM=="房间")
draw({["主菜单段位"]=2,["斗技战场段位"]=3})
assert(saved.menu_rank=="detailed" and saved.ground_rank=="tier")
draw({["主菜单段位"]=1,["斗技战场段位"]=4})
assert(saved.menu_rank=="off" and saved.ground_rank=="division")
env.sf6_presence_settings = false
assert(draw():find("未加载配套 DLL",1,true))
