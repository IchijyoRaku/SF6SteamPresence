# SF6 Steam Presence

在 Steam 好友列表的一行中显示《Street Fighter 6》的模式和角色，沿用原 AppID 1364780。可在游戏内修改显示名称和格式，也可直接编辑 JSON。

> **兼容性提醒**　v1.4.0 适用于 Windows x64，依赖 Steam 内部接口。插件仅对指纹匹配的 `steamclient64.dll` 11.36.18.21 启用标题更新。Steam 更新后可能出现 `Unsupported Steam build`。

| 情况 | 显示示例 |
| --- | --- |
| 全新安装 | 街霸6 - 训练 \| 维嘉 |
| 开启显示 2P | 街霸6 - 训练 \| 维嘉 vs 卢克 |
| 游戏名留空并改名为训练场 | Street Fighter 6 - 训练场 \| 维嘉 vs 卢克 |
| 没有可识别的 1P | 街霸6 - 环球游历 |
| 公开比赛间 | 街霸6 - 比赛间 \| 公开 1/16 |
| 私人比赛间 | 街霸6 - 比赛间 \| 私人 3/8 |
| 格斗中心 | 街霸6 - 格斗中心 \| 亚洲0013 |
| 机台待战 | 街霸6 - 机台待战 \| 亚洲0013 |
| 仅开启休闲赛 | 街霸6 - 休闲赛匹配中 |
| 在训练场匹配排位 | 街霸6 - 排位赛匹配中 |
| 关闭插件、采样超时或无有效场景 | Street Fighter 6 |

## 安装和升级

1. 关闭游戏，确保已安装适用于《街霸 6》的 [REFramework](https://github.com/praydog/REFramework)。升级前建议备份原有的 DLL、Lua 和 JSON。
2. 在 [Releases](https://github.com/IchijyoRaku/SF6SteamPresence/releases/latest) 下载 `SF6SteamPresence-1.4.0.zip`。GitHub 自动生成的 Source code 压缩包不含 DLL。
3. 解压安装包，把其中的 `reframework` 文件夹合并到 `StreetFighter6.exe` 所在目录。升级时同时替换 DLL 和 Lua。
4. 启动游戏，打开下方的设置面板。

| 文件 | 作用 |
| --- | --- |
| `reframework/plugins/SF6SteamPresence.dll` | 原生状态采样、格式化、配置管理、Steam 更新和还原 |
| `reframework/autorun/SF6SteamPresence.lua` | 游戏内设置面板与预览 |
| `reframework/data/SF6SteamPresence.json` | 生效的配置，UTF-8 编码 |

安装包只附带程序和文档，保留已有的 JSON。若尚无 JSON，DLL 启动时会读取旧版同名 TOML，迁移开关、显示名、模板和各模式覆盖项。没有旧配置时自动创建 `{}`。旧 TOML 将保留备份，有 JSON 时不再读取它。要清空配置，请使用面板的「恢复默认设置」，或把 JSON 改成 `{}`。

## 使用面板

打开 REFramework，在 **Script Generated UI → SF6 Steam Presence** 中编辑。输入文字后约 0.35 秒自动保存，勾选开关立即提交。预览使用当前原生采样，未识别到场景时使用明确标为「示例」的训练场景。Steam 客户端刷新可能稍有延迟。

- **启用插件** 持久保存开关。关闭后停止游戏采样，清除本次联机识别记录并尝试恢复原游戏名。只禁用或删除 Lua 脚本会隐藏界面，DLL 仍独立运行。
- **游戏名** 留空时使用原名 Street Fighter 6。全新安装默认为「街霸6」。
- **游戏名分隔符** 默认为 `" - "`，**角色分隔符** 默认为 `" | "`，两侧空格都会保留。
- **显示 2P** 控制是否显示对手。对战时按本人会话成员编号、控制类型、选用角色交叉判断。即使分到 2P，模板中的 `{p1}` 也优先显示本人，`{p2}` 显示对手。回放、观战及无法判断唯一操控者的情况保持游戏原顺序。
- **模式名称和单独设置** 可以从 32 项中选择模式，修改名称、P2 规则和模板。将某个模式名称留空可单独停用。**角色别名** 可修改 32 名角色的显示名。
- **全局显示模板** 支持游戏名 `{game}`、游戏名分隔符 `{sep}`、模式 `{mode}`、角色分隔符 `{player_sep}` 和角色 `{p1}`、`{p2}`。按单人、双方、仅模式选择模板。单行最多 63 个 UTF-8 字节，超过时按完整字符截短并加省略号。

## 菜单角色与段位

在 **菜单角色与段位** 里分别设置「主菜单段位」和「斗技战场段位」。两个开关默认都关闭。开启后，好友可看到对应菜单里显示的角色和段位。读取当前对战设置中的选角，按角色编号查询本地段位缓存，沿用自定义角色别名和分隔符。

| 显示方式 | JSON 值 | 普通段位示例 | 大师段位示例 |
| --- | --- | --- | --- |
| 关闭 | `off` | 主菜单 | 主菜单 |
| 详细 | `detailed` | 主菜单 \| 卢克 Gold3 | 主菜单 \| 维嘉 MR1600 |
| 仅大段 | `tier` | 主菜单 \| 卢克 Gold | 主菜单 \| 维嘉 High Master |
| 小段，隐藏 MR | `division` | 主菜单 \| 卢克 Gold3 | 主菜单 \| 维嘉 High Master |

详细模式有有效大师分数时优先显示 `MR` 和数字，没有分数时使用段位名。大段模式显示 Master、High Master、Grand Master、Ultimate Master 或 Legend。优先采用游戏明确给出的等级。未定级角色显示「未定级」。找不到所选角色的记录时仅显示菜单名。排队或进入战斗后不再追加菜单段位。

## 战前角色与对局模式

在战斗 HUD 出现之前，插件尝试从当前流程的对局描述读取模式和双方队伍的角色。V 对手实测在 Scene 31 分步填充模式和角色，随后进入 13、14。初始模式为 0 或双方角色都无效时不猜测角色，也不沿用上一局。站位判断按双方队伍读取，支持本机位于 2P。

排位和休闲共用联机对战流程。插件根据战斗模式 14、15 区分两者，无需预设与 V 对手相同的场景顺序。开启独立浮窗和「附加场景和匹配编号」后，「战前」显示本次从战前描述识别的模式编号，0 表示未使用战前数据。浮窗分别保留最近排位和休闲的最多六组 Flow/Scene，按采样顺序排列，短于采样间隔的场景可能跳过。记录只留在内存，禁用插件后清除。

## 场景、匹配和独立浮窗

打开「场景和待战名称」可以编辑 17 个场景名称，包括比赛间、观战、格斗中心、机台待战、选人、选场地、画廊和经典游戏。某项名称留空即可在该状态恢复原游戏名。如下三项默认开启，可以单独关闭。详情沿用角色分隔符，作为模板中 `{mode}` 的一部分。

| 面板选项 | JSON 键 | 显示规则 |
| --- | --- | --- |
| 显示比赛间人数 | `show_population` | 比赛间主界面的人数取自当前成员列表，容量为公开和私人名额之和 |
| 显示比赛间公开设置 | `show_privacy` | 读取公开范围，区分公开、私人、仅好友、俱乐部及好友。不会读取房号、成员名或密码 |
| 显示格斗中心服务器 | `show_server` | 进入在线大厅后显示地区及四位服务器编号，机台待战时保留。没有有效编号时只显示场景名 |

比赛间设置、登录和过渡界面仅显示场景名。进入对战后按对局显示角色。公开设置与私人名额是两个独立字段，公开设置不代表是否有密码。

已开始的联机对战显示对局本身。机台待战或匹配中途进入训练场，优先显示待战或搜索状态，不带训练对手。取消匹配后重新显示当前场景。打开匹配设置时游戏也可能报告正在匹配。插件只在在线搜索和连接阶段（8–19）判断排位与休闲，优先使用生效的两个开关。仅在没有可用开关时参考匹配类型。

在 **Debug / 调试** 中勾选 **独立显示 Steam 状态**。关掉 REFramework 菜单，左上角的只读浮窗仍然显示。取消勾选即可关闭。也可在 JSON 中设置 `"debug_overlay": true`。

- **Steam 回读** 显示本机客户端最近一次返回的标题。尚未读取成功时标为「暂未回读」。
- **当前目标** 只在与回读不一致时出现，便于区别识别失败和同步延迟。
- **附加场景和匹配编号** 会显示 Flow 和 Scene 的编号与枚举名、HUD、本人位置、匹配标志、匹配类型、阶段、入座标志、请求类型、排位和休闲开关。-1 表示编号不可用。对应的配置为 `"debug_details": true`。
- 回到菜单时可在面板核对最近联机记录。独立浮窗不使用示例文字，也不接收鼠标键盘输入。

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

## 如何核对联机显示

Rust 在 [REFramework 原生插件回调](https://github.com/praydog/REFramework/blob/0a07faae46a6fc1c51cd1699a0cf99a3f9c2679f/src/mods/APIProxy.cpp#L247-L258) 中每半秒采样战斗 HUD、流程和角色槽位。只在有有效游戏数据时展示。没有战斗 HUD 时仍可通过场景、入座和匹配信号识别活动。原生采样超过 3 秒未更新时尝试恢复原名。

[当前 REFramework 的 Lua 回调](https://github.com/praydog/REFramework/blob/0a07faae46a6fc1c51cd1699a0cf99a3f9c2679f/src/mods/ScriptRunner.cpp#L1137-L1178) 在部分联机对战中会暂停，面板可能暂时不可见。原生浮窗、状态读取与 Steam 更新不依赖 Lua。排位等联机模式能否持续读取仍待实机确认。游戏和 REFramework 的原有限制保持不变。

1. 训练时展开面板，查看「原生采样」中的模式与角色编号。例如维嘉与卢克为 26 和 2。
2. 联机后返回菜单，若本次运行识别过 14–18 号模式，面板会显示「最近联机采样」。它只在本机内存保存最后一次编号，关闭插件或退出游戏即清除。该记录只说明读到了数据。
3. `Sent` 表示已提交，`Confirmed` 表示本机 Steam 回读一致。好友端可见性仍取决于 Steam 的同步和隐私设置。验证时以实际好友列表为准。

## 兼容性与还原

- 开发环境为 Windows x64、REFramework 0a07faae、插件 API 1.15、Lua 5.4.3。依赖 Steam 内部接口，当前只启用已核对指纹的 steamclient64.dll 11.36.18.21。更新后若出现 `Unsupported Steam build`，标题更新会停用。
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
