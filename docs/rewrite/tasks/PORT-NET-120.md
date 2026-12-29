---
id: PORT-NET-120
title: "ADR-002 阶段 4c 后续-3：服务器发现 / JoinGameScreen UI（ServerDiscovery + JoinGameScreen 模型）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/server_list.rs
  - crates/mc-client/src/join_game.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-120.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-119]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-117 §0「不在本卡」第 3 项）

服务器发现与 `JoinGameScreen`：源 `Minecraft::locateMultiplayer`/`cancelLocateMultiplayer`/`joinMultiplayer`（Minecraft.cpp:1272-1295）、
`RakNetInstance::pingForHosts`/`stopPingForHosts`/`getServerList`/`clearServerList` + `runEvents` 的 pong/列表维护
（RakNetInstance.cpp:112-154、:204-218、:241-261）、`JoinGameScreen` + `AvailableGamesList`（JoinGameScreen.{h,cpp}）。

## 1. 目标

1. 新模块 `mc-client::server_list`：`ServerDiscovery`：
   - `locate(guid, base_port, now_ms) -> Self`：源 `locateMultiplayer`（`isLookingForMultiplayer=true`；`pingForHosts(basePort)`）；
   - `tick(now_ms)`：`peer.update` + `instance.run_events(Some(DiscoveryCallback))`（`ID_UNCONNECTED_PONG` → `available_servers`；
     `run_events` 末尾 1000ms 重 ping / 3000ms 过期维护）；`is_looking == false` 时不动作；
   - `cancel()`：源 `cancelLocateMultiplayer`（`isLookingForMultiplayer=false`；`stopPingForHosts()`）；
   - `servers()` / `visible_servers()`（过滤空名）/ `clear_server_list()`；
   - `join(server, guid, user_name) -> Option<MultiplayerSession>`：源 `joinMultiplayer` 的 `isLookingForMultiplayer` 检查 → `connect(server.address.ToString(false), server.address.GetPort())`；
   - `address_host(SystemAddress) -> String`（源 `SystemAddress::ToString(false)` 的 IPv4 文本）。
2. 新模块 `mc-client::join_game`：`JoinGameScreen` + `JoinGameAction`：
   - `new()`：`bJoin.active=false`、`bBack.active=true`、`selected_item=-1`、空 `copied_server_list`；
   - `tick(server_list)`：过滤空名；size 变化 → 备份选中项、替换列表、`selected=-1`、按 `address` 恢复；size 不变 → 逐地址刷新 `name`；末尾 `join_active = is_index_valid(selected_item)`；
   - `is_index_valid`、`select_item`、`click_join`（返回 `JoinGameAction::Join(selected)` 并置 `join_active=false`/`back_active=false`）、
     `click_back`/`handle_back_event`（返回 `BackToStartMenu`）、`status_text(has_network)`、`is_in_game_screen()==false`；
3. 测试：`join_game` 单元 5 项、`server_list` 单元 3 项、`multiplayer_loopback` 新增真实 UDP `discovery_join_connects_to_selected_server`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | locate | `ServerDiscovery::locate(2002, 19132, 100)` | `is_looking=true`；`instance.is_pinging_for_servers=true`；`ping_port=19132`；`last_ping_time=100`；peer active | L1 |
| 2 | pong 过滤 | `handle_unconnected_pong` 空名 + `"MCCPP;Demo;My Server"` | `servers().len()==2`；`visible_servers()` 仅 1 项；`address_host == "192.168.1.6"` | L1 |
| 3 | cancel | `locate` 后 `cancel()` | `is_looking=false`；`is_pinging_for_servers=false`；peer 不 active；随后 `join` 返回 None | L1 |
| 4 | clear | `clear_server_list()` | `servers()` 为空 | L1 |
| 5 | 列表过滤 | JoinGameScreen `tick([A, ""])` | `copied_server_list` 仅 A；`selected=-1`；`join_active=false` | L1 |
| 6 | size 变化保留选择 | 选中 A（index 0），列表 [A,B] → [C,A,B] | `selected=1`（按 address 恢复 A）；`join_active=true`；A 被移除的列表 → `selected=-1`、`join_active=false` | L1 |
| 7 | size 相同刷新名字 | 选中 B（index 1），[Old A,B] → [New A,B] | `selected=1` 不变；`copied[0].name=="New A"`；`join_active=true` | L1 |
| 8 | Join 点击 | 未选中 → `click_join`；选中 B → `click_join` | 未选中 `None`；选中返回 `Join(B)` 且 `join_active=false`、`back_active=false`；越界 index → `None` | L1 |
| 9 | Back | `click_back` / `handle_back_event(true/false)` | Back → `BackToStartMenu`；`handle_back_event(true)` → `None`；false → `BackToStartMenu` | L1 |
| 10 | 真实 UDP 加入 | `ServerDiscovery` 发现（模拟 pong 地址 127.0.0.1:server_port）→ `join` | `is_looking=false`；新会话 `pump` 至登录成功，服务端收到 LoginPacket("Steve", 9) | L1 |

## 3. 源行为笔记

- `Minecraft::locateMultiplayer`（Minecraft.cpp:1272-1277）：`isLookingForMultiplayer=true; raknetInstance->pingForHosts(19132); netCallback = new ClientSideNetworkHandler(...)`；
- `Minecraft::cancelLocateMultiplayer`（:1279-1286）：`isLookingForMultiplayer=false; raknetInstance->stopPingForHosts(); delete netCallback;`；
- `Minecraft::joinMultiplayer`（:1288-1295）：`if (isLookingForMultiplayer && netCallback) { isLookingForMultiplayer=false; return raknetInstance->connect(server.address.ToString(false), server.address.GetPort()); } return false;`；
- `RakNetInstance::pingForHosts`（RakNetInstance.cpp:112-126）：`!IsActive → Startup(4,0)`；`isPingingForServers=true; pingPort=basePort; lastPingTime=GetTimeMS(); for i in 0..4 Ping(255.255.255.255, basePort+i, true)`；
- `RakNetInstance::stopPingForHosts`（:128-135）：`isPingingForServers → Shutdown(0); isPingingForServers=false`；
- `RakNetInstance::getServerList`（:137-140）、`clearServerList`（:142-154）；
- `RakNetInstance::runEvents`：`ID_UNCONNECTED_PONG` → `Read(time/string)` → `handleUnconnectedPong(APP_IDENTIFIER)`（:204-218）；末尾维护（:241-261）：距上次 >1000ms → 过期（>3000ms）移除 + 重新 `pingForHosts`；
- `JoinGameScreen::JoinGameScreen`（JoinGameScreen.cpp:7-14）：`bJoin.active=false`；`bBack` 默认 active；
- `JoinGameScreen::buttonClicked`（:21-43）：Join → `selectedServer = copiedServerList[selectedItem]; joinMultiplayer; bJoin.active=false; bBack.active=false; setScreen(new ProgressScreen())`；Back → `cancelLocateMultiplayer; setScreen(SCREEN_STARTMENU)`；
- `JoinGameScreen::handleBackEvent`（:45-53）：`!isDown` → cancel + StartMenu，返回 true；
- `JoinGameScreen::isIndexValid`（:56-59）；`tick`（:61-104）：过滤 name 非空 → size 变化按 address 恢复选中/清空；size 相同按 address 刷新 name；`bJoin.active = isIndexValid(selectedItem)`；
- `JoinGameScreen::init`（:106-118）：`raknetInstance->clearServerList(); gamesList = new AvailableGamesList(...)`；
- `JoinGameScreen::render`（:135-165）：`hasNetwork = platform()->isNetworkEnabled(true)`；文本 “Scanning for WiFi Games...” / “WiFi is disabled” + spinner；
- `AvailableGamesList`（JoinGameScreen.h:14-43）：`getNumberOfItems = copiedServerList.size()`；`selectItem(item, doubleClick)` 置 `selectedItem`；渲染 name + address 文本。

## 4. 映射设计

- `crates/mc-client/src/server_list.rs`（新，`lib.rs` 登记）：
  - `ServerDiscovery { instance: RakNetInstance, peer: UdpRakPeer, is_looking: bool }`；`DiscoveryCallback`（空 `NetEventCallback`，仅用于让 `run_events` 处理 pong 与列表维护）；
  - `locate` → `UdpRakPeer::new(guid)` + `RakNetInstance::new()` + `ping_for_hosts(base_port, &mut peer, now_ms)`；
  - `tick`：`peer.update(now_ms as u32)`；拆分字段后 `instance.run_events(Some(&mut DiscoveryCallback), peer, now_ms)`；
  - `cancel`：`is_looking=false` + `instance.stop_ping_for_hosts(&mut peer)`；
  - `join`：`is_looking` 守卫 → `is_looking=false` → `address_host(address)` → `MultiplayerSession::connect(&host, port, guid, user_name)`；
  - `address_host`：`Ipv4Addr::from(address.binary_address.to_le_bytes()).to_string()`（与 `UdpRakPeer::connect` 的 `u32::from_le_bytes(ip.octets())` 互逆）；
- `crates/mc-client/src/join_game.rs`（新，`lib.rs` 登记）：`JoinGameScreen` 字段 `copied_server_list`/`selected_item`/`join_active`/`back_active` + `JoinGameAction` 枚举；
  `tick` 两层循环与源同序（过滤空名、size 判断、按 address 恢复/刷新）；`select_item` 只改 `selected_item`（`join_active` 由 `tick` 更新，同源）；
- 测试：`join_game` 内联 5 项、`server_list` 内联 3 项、`mc-client/tests/multiplayer_loopback.rs` +1（复用测试内 `TestServer` 真实 UDP 加入）；
- 差异登记：
  1. GUI 渲染/字体/滚动列表/触摸与按钮坐标未接：本卡只做 `JoinGameScreen` 状态与交互结果模型（`JoinGameAction`）；`status_text(has_network)` 参数化平台网络状态（源 `platform()->isNetworkEnabled(true)`）；
  2. `JoinGameScreen::init` 的 `clearServerList` 由调用方通过 `ServerDiscovery::clear_server_list()` 执行（模型不持有 raknet 实例）；
  3. 源 `joinMultiplayer` 复用 `locateMultiplayer` 创建的 `raknetInstance`/`netCallback`；Rust `ServerDiscovery::join` 新建 `MultiplayerSession`（新 peer/handler；连接/登录网络行为一致，PORT-NET-117 既有差异：handler 在 join 时创建）；
  4. 源 `render` 的扫描 spinner / `hasNetwork` 平台查询 / WiFi 关闭特例未接入（`status_text` 提供文本）；
  5. `AvailableGamesList` 渲染颜色（`isSpecial` 0xff00b0 / 0xffffa0）与列表滚动未建模（GUI 层既有差异）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `ServerDiscovery::locate/tick/cancel/servers/visible_servers/clear_server_list/join/address_host` 与源 `locateMultiplayer`/`cancelLocateMultiplayer`/`joinMultiplayer`/`pingForHosts`/`stopPingForHosts`/`getServerList` 语义等价；
- [x] `JoinGameScreen` 的 `tick`（过滤/按地址恢复/刷新）、`select_item`、`click_join`、`click_back`、`handle_back_event`、`status_text` 与源一致；
- [x] 真实 UDP：发现 → join → 登录成功；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-3：服务器发现 + JoinGameScreen 模型 |
| 实现 | 新模块 `server_list.rs`（`ServerDiscovery`：locate/tick/cancel/servers/visible_servers/clear_server_list/join/address_host）；新模块 `join_game.rs`（`JoinGameScreen` + `JoinGameAction`）；`lib.rs` 登记 |
| 测试 | `mc-client --lib` **56/56**（含 join_game 5 项 + server_list 3 项）；`multiplayer_loopback` **11/11**（+1 `discovery_join_connects_to_selected_server`）；相关 crate 测试全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | PORT-NET-121：窗口联机主循环入口 |
