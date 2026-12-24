---
id: PORT-NET-062
title: "阶段 3 接线：客户端 AdventureSettings 包处理（Level.adventure_settings + fillIn）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/packet.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-008, PORT-NET-009, PORT-WORLD-044]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::handle(AdventureSettingsPacket*)`（ClientSideNetworkHandler.cpp:909-915）：

- `if (!level) return;`
- `packet->fillIn(level->adventureSettings);`（AdventureSettingsPacket.h:48-56）
- 所需 `struct AdventureSettings`（Level.h:53-62；默认 `doTickTime=true`，其余 false，Level.cpp:2233-2241）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_adventure_settings(None, packet)` | 无副作用 | L1 |
| 默认 | `Level::new()` | `do_tick_time=true`；no_pvp/no_pvm/no_mvp/immutable_world/show_name_tags=false | L1 |
| `fill_in(flags=0)` | flags=0 | immutableWorld=false, noPvP/noPvM/noMvP=false, doTickTime=!isSet(StaticTime)=true, showNameTags=false | L1 |
| flags=WorldImmutable(1) | - | immutable_world=true，其余 false，do_tick_time=true | L1 |
| flags=StaticTime(16) | - | do_tick_time=false，其余 false | L1 |
| flags=ShowNameTags(32) | - | show_name_tags=true，其余 false，do_tick_time=true | L1 |
| 逐位 | 2/4/8 | no_pvp/no_pvm/no_mvp 对应 true，其余 false | L1 |
| flags=63 | 全部标志 | 五项 bool=true；do_tick_time=false | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_adventure_settings` | 调 handler（level 注入） | L1 |
| 端到端 | 登录后 server 单播 AdventureSettings(flags) | client `level.adventure_settings` 按位填充 | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(const RakNetGUID&, AdventureSettingsPacket*)`（ClientSideNetworkHandler.cpp:909-915）：
  `if (!level) return; packet->fillIn(level->adventureSettings);`
- `struct AdventureSettings`（Level.h:53-62）：`bool doTickTime; bool noPvP; bool noPvM; bool noMvP; bool immutableWorld; bool showNameTags;`
- `AdventureSettings::AdventureSettings()`（Level.cpp:2233-2241）：`doTickTime(true), noPvP(false), noPvM(false), noMvP(false), immutableWorld(false), showNameTags(false)`。
- `AdventureSettingsPacket::fillIn`（AdventureSettingsPacket.h:48-56）：
  `immutableWorld = isSet(WorldImmutable); noPvP = isSet(NoPvP); noPvM = isSet(NoPvM); noMvP = isSet(NoMvP);
  doTickTime = !isSet(StaticTime); showNameTags = isSet(ShowNameTags);`
- `Flags`（:10-17）：WorldImmutable=1、NoPvP=2、NoPvM=4、NoMvP=8、StaticTime=16、ShowNameTags=32（Rust `adventure_flags` 已有）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - `pub struct AdventureSettings { pub do_tick_time: bool, pub no_pvp: bool, pub no_pvm: bool, pub no_mvp: bool, pub immutable_world: bool, pub show_name_tags: bool }`；
    `impl Default`：`do_tick_time=true`、其余 false；
  - `Level` 增 `pub adventure_settings: AdventureSettings`，`Level::new` 初始化 `AdventureSettings::default()`。
- `crates/mc-net/src/packet.rs`：`AdventureSettingsPacket::fill_in(&self, adventure_settings: &mut AdventureSettings)`（按位映射，含 StaticTime 取反）。
- `crates/mc-net/src/client_handler.rs`：
  - `ClientSideNetworkHandler::handle_adventure_settings(&mut self, level: Option<&mut Level>, packet: &AdventureSettingsPacket)`：
    `Some(level)` 则 `packet.fill_in(&mut level.adventure_settings)`；
  - `ClientNetworkCallback` 实现 `handle_adventure_settings` 转发。
- 差异（登记）：源 `GameMode` 的 `level->adventureSettings.immutableWorld` 引用在 Rust 仍以 `GameMode.immutable_world` 独立字段传入（未从 level 联动，后续卡）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `AdventureSettings` 默认值与源一致
- [x] `fill_in` 覆盖 0 / 单标志 / 全 63 / StaticTime 取反
- [x] `handle_adventure_settings` level 缺失 / 命中 / 适配器转发
- [x] 端到端：登录后 server 单播 AdventureSettings → client level 更新
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 AdventureSettings 包处理 |
| 测试 | `mc-net --lib` **195/195**（新增 2：`handle_adventure_settings_fills_level_settings_by_flags`、`client_network_callback_forwards_adventure_settings`）；`raknet_instance_handlers` **9/9**（新增 `client_adventure_settings_after_login`）；`mc-world` golden_level **22/22**（新增 `level_adventure_settings_defaults`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `fillIn` 中 `doTickTime = !isSet(StaticTime)`（取反）；默认 `AdventureSettings` 的 `doTickTime=true` 其余 false；客户端 handler level 缺失直接 return |
| 后续 | PORT-NET-063：客户端 Message/Chat 记录或 LevelEvent/TileEvent（listener 机制） |
