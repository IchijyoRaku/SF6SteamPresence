# SF6 Steam Presence

在 Steam 好友列表的游戏名一行显示《Street Fighter 6》的模式、角色、段位和匹配状态，保留原 AppID `1364780`。支持 REFramework 面板和 JSON 配置。

[下载安装包](https://github.com/IchijyoRaku/SF6SteamPresence/releases/latest) · [安装和升级](#安装和升级) · [手动编辑 JSON](#手动编辑-json) · [调试与验证](#调试与验证)

> **兼容性**　v1.4.2 适用于 Windows x64，需要 REFramework 和运行中的 Steam 客户端。Steam 更新后无需重新匹配文件指纹。[查看原因和限制](#兼容性与还原)

## 功能说明

打开 **REFramework → Script Generated UI → SF6 Steam Presence** 即可修改设置并预览。输入文字后约 0.35 秒自动保存，勾选开关立即提交。未识别到场景时，预览会标明「示例」。Steam 客户端刷新可能稍有延迟。

<table>
  <thead>
    <tr>
      <th>功能</th>
      <th nowrap>Steam 好友列表显示示例</th>
      <th>设置和触发条件</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td nowrap>对战</td>
      <td nowrap>街霸6 - 排位赛 | 维嘉</td>
      <td>默认只显示本人操控的角色，分到 2P 也一样。</td>
    </tr>
    <tr>
      <td nowrap>训练与<br>连招锻炼</td>
      <td nowrap>街霸6 - 训练 | 维嘉<br>街霸6 - 连招锻炼 | 杰米</td>
      <td>固定只显示本人，开启「显示 2P」也会隐藏陪练。在线训练仍按设置显示。</td>
    </tr>
    <tr>
      <td nowrap>双方角色</td>
      <td nowrap>街霸6 - 回放 | 维嘉 vs 卢克</td>
      <td>可全局或按模式开启「显示 2P」。回放、观战或站位不明时沿用游戏顺序。</td>
    </tr>
    <tr>
      <td nowrap>战前选角</td>
      <td nowrap>街霸6 - V对手对战 | 杰米</td>
      <td>模式和角色就绪即显示，无需等战斗 HUD 加载。</td>
    </tr>
    <tr>
      <td nowrap>菜单段位<br>详细</td>
      <td nowrap>街霸6 - 主菜单 | 卢克 Gold3<br>街霸6 - 斗技战场 | 维嘉 MR1600</td>
      <td><code>detailed</code> 显示小段，有大师分数时优先显示 MR。</td>
    </tr>
    <tr>
      <td nowrap>菜单段位<br>仅大段</td>
      <td nowrap>街霸6 - 主菜单 | 卢克 Gold<br>街霸6 - 斗技战场 | 维嘉 High Master</td>
      <td><code>tier</code> 只显示完整段位名，隐藏小段和 MR。</td>
    </tr>
    <tr>
      <td nowrap>菜单段位<br>小段，隐藏 MR</td>
      <td nowrap>街霸6 - 主菜单 | 卢克 Gold3<br>街霸6 - 斗技战场 | 维嘉 High Master</td>
      <td><code>division</code> 保留普通小段，大师及以上只显示段位名。</td>
    </tr>
    <tr>
      <td nowrap>模式与场景</td>
      <td nowrap>街霸6 - 环球游历</td>
      <td>支持 32 个模式、17 个场景。无角色时只显示模式。</td>
    </tr>
    <tr>
      <td nowrap>排位与休闲</td>
      <td nowrap>街霸6 - 排位赛匹配中 | 杰米<br>街霸6 - 休闲赛匹配中 | 杰米<br>街霸6 - 排位 / 休闲匹配中 | 杰米</td>
      <td>匹配优先于训练，显示联机选角并沿用别名和单人模板。选角未知时只显示匹配状态，开战后显示对局。</td>
    </tr>
    <tr>
      <td nowrap>比赛间</td>
      <td nowrap>街霸6 - 比赛间 | 公开 1/16<br>街霸6 - 比赛间 | 私人 3/8</td>
      <td><code>show_privacy</code> 控制公开范围，<code>show_population</code> 控制人数。两项默认开启。</td>
    </tr>
    <tr>
      <td nowrap>格斗中心<br>与机台</td>
      <td nowrap>街霸6 - 格斗中心 | 亚洲0013<br>街霸6 - 机台待战 | 亚洲0013</td>
      <td><code>show_server</code> 默认显示地区和服务器编号。机台待战优先于训练。</td>
    </tr>
    <tr>
      <td nowrap>自定义格式</td>
      <td nowrap>Street Fighter 6 - 训练场 | 维嘉</td>
      <td>游戏名留空使用原名。可改模式名、角色别名、分隔符和模板。</td>
    </tr>
    <tr>
      <td nowrap>恢复原名</td>
      <td nowrap>Street Fighter 6</td>
      <td>关闭插件、采样超时、场景无效或当前模式名称留空时尝试还原。</td>
    </tr>
  </tbody>
</table>

**菜单角色与段位**　主菜单（`menu_rank`）和斗技战场（`ground_rank`）可分别选择表中三种格式，默认均为关闭（`off`）。开启后，好友可看到当前选角的段位。支持 Master、High Master、Grand Master、Ultimate Master 和 Legend。未定级角色显示「未定级」，没有对应缓存时只显示菜单名。排队和战斗期间不附加菜单段位。

**场景和待战名称**　比赛间主界面显示当前成员数和总容量，容量包含公开、私人名额。公开范围区分公开、私人、仅好友、俱乐部及好友，与密码设置无关。插件不读取房号、成员名或密码。比赛间设置、登录和过渡界面只显示场景名。没有有效服务器编号时不附加服务器信息。

**模式名称和单独设置**　可按模式修改名称、是否显示对手和模板。「角色别名」可修改 32 名角色的显示名。模式或场景名留空可单独停用对应显示。

**全局显示模板**　支持游戏名 `{game}`、游戏名分隔符 `{sep}`、模式 `{mode}`、角色分隔符 `{player_sep}` 和角色 `{p1}`、`{p2}`。可分别设置单人、双方和仅模式的模板。默认分隔符为 `" - "` 和 `" | "`，保留两侧空格。菜单段位、比赛间和服务器详情属于 `{mode}`，沿用角色分隔符。单行最多 63 个 UTF-8 字节，超出时按完整字符截短并加省略号。

**启用插件**　关闭后停止游戏采样，清除本次联机识别记录并尝试恢复原游戏名。只禁用或删除 Lua 脚本会隐藏界面，DLL 仍独立运行。

## 安装和升级

1. 关闭游戏，确保已安装适用于《街霸 6》的 [REFramework](https://github.com/praydog/REFramework)。升级前建议备份原有的 DLL、Lua 和 JSON。
2. 在 [Releases](https://github.com/IchijyoRaku/SF6SteamPresence/releases/latest) 下载 `SF6SteamPresence-1.4.2.zip`。GitHub 自动生成的 Source code 压缩包不含 DLL。
3. 解压安装包，把其中的 `reframework` 文件夹合并到 `StreetFighter6.exe` 所在目录。升级时同时替换 DLL 和 Lua。
4. 启动游戏，按[功能说明](#功能说明)打开设置面板。

| 文件 | 作用 |
| --- | --- |
| `reframework/plugins/SF6SteamPresence.dll` | 原生状态采样、格式化、配置管理、Steam 更新和还原 |
| `reframework/autorun/SF6SteamPresence.lua` | 游戏内设置面板与预览 |
| `reframework/data/SF6SteamPresence.json` | 生效的配置，UTF-8 编码 |

安装包只附带程序和文档，保留已有的 JSON。若尚无 JSON，DLL 启动时会读取旧版同名 TOML，迁移开关、显示名、模板和各模式覆盖项。没有旧配置时自动创建 `{}`。旧 TOML 将保留备份，有 JSON 时不再读取它。要清空配置，请使用面板的「恢复默认设置」，或把 JSON 改成 `{}`。

## 手动编辑 JSON

只保存与内置值不同的项目。可以在游戏运行时使用文本编辑器，DLL 每秒重新检查一次。下例让回放显示双方，隐藏比赛间的公开设置，在主菜单显示大段、斗技战场显示详细段位。

```json
{
  "game_name": "街霸6",
  "separator": " - ",
  "player_separator": " | ",
  "show_p2": false,
  "menu_rank": "tier",
  "ground_rank": "detailed",
  "show_privacy": false,
  "debug_overlay": true,
  "debug_details": false,
  "scenes": { "CABINET_WAIT": "机台等待中", "RANKED_SEARCH": "排位匹配中" },
  "modes": { "TRAINING": "训练场" },
  "characters": { "26": "维嘉" },
  "override": {
    "REPLAY": { "show_p2": true, "both": "{game}{sep}{mode}{player_sep}{p1} / {p2}" }
  }
}
```

文件语法错误时面板会提示，运行中保留最近一次有效设置。外部修改与未保存编辑冲突时，请确认磁盘内容后点击「重新载入」。首次启动遇到无法读取的配置会暂停展示。源码的 `src/defaults.json` 列出了完整的默认值。

## 调试与验证

在 **Debug / 调试** 中勾选 **独立显示 Steam 状态**。关掉 REFramework 菜单，左上角的只读浮窗仍然显示。取消勾选即可关闭。也可在 JSON 中设置 `"debug_overlay": true`。

- **Steam 回读** 显示本机客户端最近一次返回的标题。尚未读取成功时标为「暂未回读」。
- **当前目标** 只在与回读不一致时出现，便于区别识别失败和同步延迟。
- **附加场景和匹配编号** 会显示 Flow 和 Scene 的编号与枚举名、HUD、本人位置、匹配标志、匹配类型、阶段、入座标志、请求类型、排位和休闲开关。-1 表示编号不可用。对应的配置为 `"debug_details": true`。
- 回到菜单时可在面板核对最近联机记录。独立浮窗不使用示例文字，也不接收鼠标键盘输入。

在战斗 HUD 出现之前，插件尝试从当前流程的对局描述读取模式和双方队伍的角色。V 对手实测在 Scene 31 分步填充模式和角色，随后进入 13、14。初始模式为 0 或双方角色都无效时不猜测角色，也不沿用上一局。站位判断按双方队伍读取，支持本机位于 2P。

排位和休闲共用联机对战流程。插件根据战斗模式 14、15 区分两者，无需预设与 V 对手相同的场景顺序。开启独立浮窗和「附加场景和匹配编号」后，「战前」显示本次从战前描述识别的模式编号，0 表示未使用战前数据。浮窗分别保留最近排位和休闲的最多六组 Flow/Scene，按采样顺序排列，短于采样间隔的场景可能跳过。记录只留在内存，禁用插件后清除。

打开匹配设置时游戏也可能报告正在匹配。插件只在在线搜索和连接阶段（8–19）判断排位与休闲，优先使用生效的两个开关。仅在没有可用开关时参考匹配类型。

### Flow 和 Scene 对照

[完整枚举表](src/game/labels.rs) 来自当前游戏运行时的 `app.constant.FlowMap.eID` 和 `app.constant.scn.Index`。游戏更新后编号可能改变。部分编号仅代表加载或资源管理，不会单独发送给 Steam。

| 界面 | Flow | Scene |
| --- | --- | --- |
| 主菜单 | 49 MODE_SELECT | 5 eModeSelect |
| 斗技战场 | 0 ESPORTS | 4 eESportsMainMenu |
| 比赛间 | 15 CUSROM_ROOM（游戏原拼写）或 16 CUSTOM_ROOM_TEAM | 27 eCustomRoomMain |
| 比赛间观战 | 15 或 16 | 28 eCustomRoomViewingMain |
| 在线格斗中心 | 42 BATTLE_HUB | 102 eBattleHubMain |
| 画廊 | 50 GALLERY | 119 eGalleryTop |

### 如何核对联机显示

Rust 在 [REFramework 原生插件回调](https://github.com/praydog/REFramework/blob/0a07faae46a6fc1c51cd1699a0cf99a3f9c2679f/src/mods/APIProxy.cpp#L247-L258) 中每半秒采样战斗 HUD、流程和角色槽位。只在有有效游戏数据时展示。没有战斗 HUD 时仍可通过场景、入座和匹配信号识别活动。原生采样超过 3 秒未更新时尝试恢复原名。

[当前 REFramework 的 Lua 回调](https://github.com/praydog/REFramework/blob/0a07faae46a6fc1c51cd1699a0cf99a3f9c2679f/src/mods/ScriptRunner.cpp#L1137-L1178) 在部分联机对战中会暂停，面板可能暂时不可见。原生浮窗、状态读取与 Steam 更新不依赖 Lua。排位等联机模式能否持续读取仍待实机确认。游戏和 REFramework 的原有限制保持不变。

1. 训练时展开面板，查看「原生采样」中的模式与角色编号。例如维嘉与卢克为 26 和 2。
2. 联机后返回菜单，若本次运行识别过 14–18 号模式，面板会显示「最近联机采样」。它只在本机内存保存最后一次编号，关闭插件或退出游戏即清除。该记录只说明读到了数据。
3. `Sent` 表示已提交，`Confirmed` 表示本机 Steam 回读一致。好友端可见性仍取决于 Steam 的同步和隐私设置。验证时以实际好友列表为准。

## 兼容性与还原

**为什么状态和游戏名在同一行？**　[Steam 官方的第二行状态](https://partner.steamgames.com/doc/api/ISteamFriends#SetRichPresence)需要游戏发布的本地化模板。2026-12-28 通过 `Community.GetAppRichPresenceLocalization` 查询了街霸 6 的 30 种语言，Steam 均只返回 AppID，[响应中的模板列表](https://github.com/SteamDatabase/Protobufs/blob/master/steam/steammessages_community.steamclient.proto#L59-L77)为空。插件通过 [Steam 客户端内部接口](src/steam.rs)更新当前游戏会话的标题，不会修改商店名称或 AppID。

**Steam 更新后需要更新插件吗？**　从 v1.4.1 起，插件不再校验 `steamclient64.dll` 的文件哈希，也不限定 Steam 客户端版本。只要所需接口仍然兼容，就能继续使用。插件只引用游戏已经加载的 Steam 模块，检查所需接口和函数地址，并在更新标题前核对登录用户、游戏 ID 和现有标题。

如果提示 `Steam interface unavailable or incompatible`，插件会停止本次运行中的标题更新。内部接口的参数或方法顺序可能变化，运行时检查无法排除所有不兼容。若 Steam 升级后出现异常，请先移除插件 DLL，再检查是否有适配版本。

- 开发环境为 Windows x64、REFramework 0a07faae、插件 API 1.15、Lua 5.4.3。
- Steam 会话不可用、当前游戏不符或存在其他插件的标题时，不覆盖其他游戏或插件的显示。恢复标题也需要当前 Steam 会话可用。
- 卸载时先关闭游戏，再移除上述 DLL 和 Lua。可保留 JSON。回退版本时请恢复升级前备份的 DLL、Lua 和 JSON。
- 自动化测试覆盖模拟原生字段和数组、Lua 面板、JSON 热重载与迁移、32 项游戏枚举、角色组合、场景切换和还原逻辑。通过 REFramework 实机核对过休闲赛搜索、公开比赛间和亚洲格斗中心的字段。其他地区、私人房间和新版 DLL 的好友端显示仍待实机确认。

## 源码构建

Windows x64，安装 Rust stable 和 Visual Studio C++ 生成工具。在源码包的 Cargo.toml 所在目录执行以下命令。

```text
cargo test --release --locked
cargo build --release --locked
```

把 `target/release/sf6_steam_presence.dll` 重命名为 `SF6SteamPresence.dll`，使用同版本 Lua。SDK 字段读取按 [REFramework 1.15 的 C 接口](https://github.com/praydog/REFramework/blob/0a07faae46a6fc1c51cd1699a0cf99a3f9c2679f/include/reframework/API.h) 实现。
