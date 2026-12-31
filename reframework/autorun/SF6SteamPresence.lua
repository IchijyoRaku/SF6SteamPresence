-- SF6 Steam Presence · 1.4
-- Lua 只编辑配置。DLL 提供当前设置和预览，校验后原子写入 JSON。
local cfg, defaults, revision, pending, error_text, confirming
local mode_keys, modes, ids, fighters
local mode_idx, fighter_idx = 1, 1
local preview, next_preview = "", 0

local function choices(values, original, numeric)
    local keys, labels = {}, {}
    for key in pairs(values) do keys[#keys + 1] = key end
    if numeric then
        table.sort(keys, function(a, b) return tonumber(a) < tonumber(b) end)
    else
        table.sort(keys)
    end
    for i, key in ipairs(keys) do
        labels[i] = (original[key] or values[key]) .. "  (" .. key .. ")"
    end
    return keys, labels
end

local function load_settings(reset)
    local current = sf6_presence_revision()
    local data = json.load_string(reset and sf6_presence_defaults() or sf6_presence_settings())
    if not data or not data.format or not data.modes or not data.characters then return false end
    if data.override then
        for key, rule in pairs(data.override) do
            if not next(rule) then data.override[key] = nil end
        end
        if not next(data.override) then data.override = nil end
    end
    cfg, revision = data, current
    pending, error_text, confirming, next_preview = nil, nil, false, 0
    mode_keys, modes = choices(cfg.modes, defaults.modes)
    ids, fighters = choices(cfg.characters, defaults.characters, true)
    mode_idx, fighter_idx = math.min(mode_idx, #modes), math.min(fighter_idx, #fighters)
    return true
end

local function changed(immediate)
    pending, next_preview, error_text = (immediate or pending == 0) and 0 or os.clock() + 0.35, 0, nil
end

local function flush()
    if not pending then return end
    pending = nil
    if sf6_presence_revision() ~= revision then
        error_text = "外部配置已更新，请重新载入后编辑。"
        return
    end
    local payload = json.dump_string(cfg)
    local err = payload ~= "" and sf6_presence_save(payload) or "JSON 编码失败"
    if err == "" then revision = sf6_presence_revision() else error_text = err end
end

local function edit(target, key, label, fallback)
    local field = target[key]
    if field == nil then field = fallback end
    local toggle = type(field) == "boolean"
    local widget = toggle and imgui.checkbox or imgui.input_text
    local modified, value = widget(label, field)
    if modified then
        if value == fallback then value = nil end
        target[key] = value
        changed(toggle)
    end
end

local function templates(target, base, solo)
    local suffix = base and "##mode" or ""
    edit(target, "single", "只显示 1P" .. suffix, base and base.single)
    if not solo then edit(target, "both", "显示双方" .. suffix, base and base.both) end
    edit(target, "mode_only", "仅模式" .. suffix, base and base.mode_only)
    imgui.text("{game} 游戏名  {mode} 模式  " .. (solo and "{p1} 角色" or "{p1} / {p2} 角色"))
    imgui.text("{sep} 游戏名分隔符  {player_sep} 角色分隔符")
end

local function mode_editor()
    local _, index = imgui.combo("选择模式", mode_idx, modes)
    mode_idx = index
    local key = mode_keys[index]
    local options = cfg.override or {}
    local rule = options[key] or {}
    edit(cfg.modes, key, "模式名称##" .. key)
    imgui.text("模式名称留空会在该模式下恢复原游戏名。")
    local solo = key == "TRAINING" or key == "MISSION"
    if solo then
        imgui.text("此模式只显示本人角色。")
    else
        local selection = rule.show_p2 == nil and 1 or (rule.show_p2 and 3 or 2)
        local modified, display = imgui.combo("角色显示", selection, {"跟随全局", "仅 1P", "双方"})
        if modified then
            rule.show_p2 = display == 3
            if display == 1 then rule.show_p2 = nil end
            changed(true)
        end
    end
    if imgui.tree_node("单独设置此模式的模板") then
        templates(rule, cfg.format, solo)
        imgui.tree_pop()
    end
    if imgui.button("重置此模式") then
        cfg.modes[key], rule = defaults.modes[key], {}
        changed(true)
    end
    -- REFramework 把空表编码成 null，去掉空的覆盖项。
    options[key] = next(rule) and rule or nil
    cfg.override = next(options) and options or nil
end

local function rank_option(key, label)
    local values = {"off", "detailed", "tier", "division"}
    local index = 1
    for i, value in ipairs(values) do
        if cfg[key] == value then index = i end
    end
    local modified, choice = imgui.combo(label, index, {
        "关闭", "详细（Gold3 / MR1600）", "仅大段（Gold / High Master）", "小段，隐藏 MR（Gold3 / High Master）"
    })
    if modified and values[choice] then
        cfg[key] = values[choice]
        changed(true)
    end
end

local function draw()
    if type(sf6_presence_settings) ~= "function" then
        imgui.text("未加载配套 DLL，请检查 SF6SteamPresence.dll 并重启游戏。")
        return
    end
    defaults = defaults or json.load_string(sf6_presence_defaults())
    if defaults and (not defaults.scenes or not defaults.menu_rank) then
        imgui.text("当前进程仍在运行旧版 DLL，重启游戏后启用新版。")
        return
    end
    if not defaults or not cfg or sf6_presence_revision() ~= revision then
        if pending then flush() end
        if not defaults or (not error_text and not load_settings(false)) then
            imgui.text("无法读取配置，等待 DLL 初始化。")
            return
        end
    end

    if os.clock() >= next_preview then
        preview = sf6_presence_preview(json.dump_string(cfg))
        next_preview = os.clock() + 0.5
    end
    imgui.text("预览  " .. preview)
    imgui.text("状态  " .. sf6_presence_status())
    edit(cfg, "enabled", "启用插件")
    imgui.same_line()
    edit(cfg, "show_p2", "显示 2P")
    edit(cfg, "game_name", "游戏名")
    edit(cfg, "separator", "游戏名分隔符")
    edit(cfg, "player_separator", "角色分隔符")

    imgui.text("对战时优先显示本人。回放和观战保持原顺序。")
    imgui.text("训练和连招锻炼只显示本人。匹配中显示排队选用的角色。")
    if imgui.tree_node("菜单角色与段位") then
        rank_option("menu_rank", "主菜单段位")
        rank_option("ground_rank", "斗技战场段位")
        imgui.text("仅在对应菜单展示当前选角。开启详细显示会向 Steam 好友展示 MR。")
        imgui.text("未定级时显示“未定级”。没有对应数据时只显示菜单名称。")
        imgui.tree_pop()
    end
    if imgui.tree_node("Debug / 调试") then
        edit(cfg, "debug_overlay", "独立显示 Steam 状态")
        edit(cfg, "debug_details", "附加场景和匹配编号")
        imgui.text("浮窗位于左上角，关闭 REFramework 菜单后仍显示。")
        imgui.text("回读来自本机 Steam。当前目标是本次应显示的标题。")
        imgui.tree_pop()
    end
    if imgui.tree_node("场景和待战名称") then
        edit(cfg, "show_population", "显示比赛间人数")
        edit(cfg, "show_privacy", "显示比赛间公开设置")
        edit(cfg, "show_server", "显示格斗中心服务器")
        local names = {"MAIN_MENU", "FIGHTING_GROUND", "BATTLE_HUB", "CABINET_WAIT",
            "RANKED_SEARCH", "CASUAL_SEARCH", "BOTH_SEARCH", "ONLINE_SEARCH",
            "CUSTOM_ROOM", "ROOM_VIEW", "GALLERY", "CLASSIC_GAME", "AVATAR_ROOM",
            "FIGHTER_SELECT", "STAGE_SELECT", "SIDE_SELECT", "TITLE"}
        for _, key in ipairs(names) do
            edit(cfg.scenes, key, defaults.scenes[key] .. "##" .. key)
        end
        imgui.text("留空恢复原游戏名。待战和匹配优先于训练。")
        imgui.tree_pop()
    end
    if imgui.tree_node("模式名称和单独设置") then
        mode_editor()
        imgui.tree_pop()
    end
    if imgui.tree_node("角色别名") then
        local _, index = imgui.combo("选择角色", fighter_idx, fighters)
        fighter_idx = index
        local id = ids[index]
        edit(cfg.characters, id, "显示名称##" .. id)
        if defaults.characters[id] and imgui.button("重置此角色") then
            cfg.characters[id] = defaults.characters[id]
            changed(true)
        end
        imgui.tree_pop()
    end
    if imgui.tree_node("全局显示模板") then
        templates(cfg.format)
        imgui.tree_pop()
    end

    if error_text then
        imgui.text("未保存  " .. error_text)
    else
        imgui.text(pending and "等待保存…" or "自动保存到 SF6SteamPresence.json")
    end
    if confirming then
        if imgui.button("确认恢复全部默认值") and load_settings(true) then changed(true) end
        imgui.same_line()
        if imgui.button("取消") then confirming = false end
    else
        if imgui.button("恢复默认设置") then confirming = true end
        imgui.same_line()
        if imgui.button("重新载入") then load_settings(false) end
    end
    if pending == 0 then flush() end
end

-- 即使输入后立刻收起面板，仍然完成防抖保存。
re.on_frame(function()
    if pending and os.clock() >= pending then flush() end
end)
re.on_config_save(flush)
re.on_script_reset(flush)
re.on_draw_ui(function()
    if not imgui.tree_node("SF6 Steam Presence") then return end
    draw()
    imgui.tree_pop()
end)
