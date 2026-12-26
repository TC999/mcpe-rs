---
id: PORT-NET-103
title: "ADR-002 阶段 4a：dedicated server 网络主循环与入口（NetServer + mcpe-rs-server）"
status: review
owner: ai
owned_paths:
  - crates/mc-server/src/net_server.rs
  - crates/mc-server/src/lib.rs
  - crates/mc-server/src/main.rs
  - crates/mc-server/tests/net_server_loopback.rs
  - crates/mc-net/src/raknet/udp_peer.rs
  - crates/mc-net/src/raknet_instance.rs
  - docs/rewrite/tasks/PORT-NET-103.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-102, PORT-NET-054]
equivalence: L1
estimate: 1d
---

## 0. ADR-002 阶段 4 定义（本卡裁定）

ADR-002 原文只列到阶段 3（接入平台 UDP 套接字与游戏主循环）。阶段 3 结束后，网络层各构件（`UdpRakPeer` + `RakNetInstance` + 双端 handler + 回调适配器）已在 mc-net 内用真实 UDP loopback 验证，但**没有任何可运行的进程入口**：`mc-server` 仍是 M0 骨架（`main` 只校验常量），`RakNetInstance` 在 mc-net 之外零引用。阶段 4 定义为「把已验证的联机闭环装进真实进程」，拆三小步：

| 子阶段 | 范围 | 卡 |
|---|---|---|
| 4a | dedicated server 网络主循环 + `mcpe-rs-server` 入口（本卡） | PORT-NET-103 |
| 4b | 服务端世界加载/生成（LevelSource/区块生成）与 ServerPlayer 生命周期 | 待开卡 |
| 4c | 客户端联机接入（mc-client 连接/StartGame/ChunkData 应用到 Level） | 待开卡 |

## 1. 目标

把 PORT-NET-038..102 已在 mc-net 内验证的「UDP → RakNet → 双端 handler」闭环，包装成 `mc-server` 的可运行网络服务端：单线程周期 `tick`（`UdpRakPeer::update` → `RakNetInstance::run_events` → 发送队列 flush），并提供 `mcpe-rs-server` 二进制入口。

源路径：
- `cpp/handheld/src/main_dedicated.cpp`（dedicated 入口）；
- `cpp/handheld/src/Minecraft.cpp` 主循环中 `raknetInstance->runEvents(...)` 的调用序；
- `cpp/handheld/src/network/RakNetInstance.cpp:265-284`（`send` / `send(guid, packet)`）；
- `cpp/handheld/src/network/ServerSideNetworkHandler.cpp:118-124`（`redistributePacket` 的 `rakPeer->Send(..., fromPlayer, true)` = 广播排除 fromPlayer）；
- `cpp/handheld/src/raknet/RakPeer.cpp` 的 `Send` `RakNetGUID + broadcast` 重载（排除该 guid）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 启动 | `NetServerConfig{guid, port=0, max_connections=4}` | `local_port()` 为系统分配端口；`instance.is_server`；`handler.allow_incoming=true`；服务端 guid 写入 `handler.server_guid`；UDP 已 announce | L1 |
| tick 登录闭环 | 客户端 `connect` + 双方 `tick` | 客户端 `is_logged_in=true`、`server_guid=服务端 guid`；服务端 `handler.pending_players.len()==1`；客户端收到 `StartGame`（坐标按 PORT-NET-061） | L1 |
| Ready 转正 | 客户端发 `Ready(READY_CLIENTGENERATION)` | 客户端收到 `SetTime` 与自身 `AddPlayer`；服务端 `pending_players` 清空、`level.entities` 含该玩家 | L1 |
| 区块请求 | 服务端 `level.ensure_chunk(0,0)` + 置方块；客户端发 `RequestChunk(0,0)` | 客户端收到 `ChunkData` 且字节等于 `ChunkDataPacket::from_chunk` | L1 |
| 广播排除 | 客户端发 `MovePlayer` | 服务端实体位置更新；该客户端**不**收到自己的 `MovePlayer`（`Guid+broadcast` 排除语义） | L1 |
| 断开清理 | 客户端 `disconnect()` | 服务端广播 `Message("<name> disconnected from the game")`，`level.entities` 移除玩家，`player_count()==0` | L1 |
| 双客户端互见 | 两个客户端登录 + Ready | 客户端 B 收到 A 的 `AddPlayer`（`on_ready_client_generation` 的已存在玩家广播） | L1 |
| 端口占用 | `NetServer::start` 绑定已占用端口 | 返回 `None`（`RakPeer::startup` false） | L1 |

## 3. 源行为笔记

- 源 dedicated server 在 `main_dedicated.cpp` 中构造 `Minecraft`（headless）后进入主循环，每帧调用 `runEvents`；`runEvents` 内 `while (packet = rakPeer->Receive())` 逐包派发（PORT-NET-011）；
- 服务端发送三段：`send_all` = 源 `RakPeer::Send(..., UNASSIGNED_SYSTEM_ADDRESS, true)`（全广播）；`send_to` = 源 `Send(..., guid, false)`；`send_except` = 源 `Send(..., RakNetGUID excludeGuid, true)`（广播除该 guid）；
- 源的广播排除在 `RakPeer::Send` 的 `RakNetGUID` 重载里实现：`broadcast=true` 时遍历 remote 系统，跳过 `guid == excludeGuid` 的连接；`broadcast=false` 时只发该 guid；
- 源 `ServerSideNetworkHandler` 构造时 `_allowIncoming=false`，`allowIncomingConnections(true)` 时置位并 `announceServer`；`serverGuid` 来自 `rakPeer->GetMyGUID()`；
- `handle_login` 的 Success 分支创建 pending player 并单播 `StartGame`（PORT-NET-061）；`handle_ready(CLIENTGENERATION)` 把 pending 转正、`SetTime`、`AddPlayer`、广播（PORT-NET-055/056）。

## 4. 映射设计与差异登记

### 4.1 模块

- `crates/mc-net/src/raknet/udp_peer.rs`：`RakPeer::send` 的 `SendTarget::Guid(g)` + `broadcast=true` 分支补全为「广播给除 g 外的已连接 remote」（源 `RakPeer::Send` `RakNetGUID` 重载语义）；
- `crates/mc-net/src/raknet_instance.rs`：新增 `send_except(&self, guid, packet, peer)`（源 `redistributePacket` 的传输动作），`trait RakPeer::send` 文档补上上述语义；
- `crates/mc-server/src/net_server.rs`：
  - `NetServerConfig { guid, port, max_connections, server_name, is_creative }`（默认端口 19132、连接 4；与源 `host` 默认一致）；
  - `OutgoingPacket::{All,Except,To}` + `QueuedServerSink`（实现 `ServerPacketSink`，只入队）；
  - `NetServer { instance, peer, handler, sink, level, config, login_random, event_random }`；
  - `start(config) -> Option<NetServer>`：`RakNetInstance::host` → `handler.server_guid = peer.my_guid()` → `allow_incoming_connections(true)` → `announce_server(server_name)`；
  - `tick(now_ms)`：`peer.update` → `run_events(ServerNetworkCallback)` → `flush_outgoing`；
  - `flush_outgoing`：`All` → `instance.send`（全广播）、`To` → `instance.send_to`、`Except` → `instance.send_except`；
  - `player_count()`：`peer.peer.remote_systems` 中 active+connected 的连接数；
  - `shutdown()`：源 `disconnect`/`Shutdown` 的最小映射。
- `crates/mc-server/src/main.rs`：`server` feature 下解析 `--port/--name/--ticks` 并跑主循环（5ms 轮询；`--ticks 0` = 无限）；无 feature 时保持 M0 骨架。

### 4.2 差异登记

1. 源主循环由 `Minecraft::run`（渲染/世界 tick/网络）驱动 20Hz；本卡只接网络段，世界 tick、实体 ai、方块 tick 未接线（阶段 4b）；
2. 源 `ServerLevel`/`ServerPlayer`/`LevelSource` 未移植：`NetServer` 用 headless `Level`（空 chunks），区块生成留 4b；测试显式 `ensure_chunk`；
3. 源 `Mth::random()` 全局随机：`NetServer` 以字段 `Random::new(0)` 播种（与既有 `ServerNetworkCallback` 测试一致，可复现）；每次 tick 结束时把回调内的随机状态回写到 `NetServer`（同一实例内连续推进）；
4. 源 `Minecraft` 的断开/退出流程（GUI 消息、`Shutdown` 顺序）未建模：`shutdown` 仅停 UDP 并清状态；
5. 源 announceServer 在 `MINECON` 宏下换 appId；本实现沿用既有 `APP_IDENTIFIER`（PORT-NET-011 已登记）；
6. 源 `ServerSideNetworkHandler` 的 ping/服务器列表维护由 `RakNetInstance::run_events` 承担（既有）；本卡不改；
7. 二进制入口参数（端口/名称/tick 数）为 headless 调试用，源 dedicated 读取配置/命令行；参数名不对拍（仅本工程 CLI 便利），不构成协议差异。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `RakPeer::send(Guid, broadcast=true)` 广播排除语义 + 单测；
- [x] `NetServer` 启动/登录/Ready/区块/广播排除/断开/双客户端 7 项端到端测试（真实 UDP）；
- [x] `cargo run -p mc-server --features server -- --port 0 --ticks 3` 可启动并正常退出（入口冒烟）；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets -- -D warnings`、`cargo test -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4.2。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4a：dedicated server 网络主循环与入口 |
| 新模块 | `mc-server::net_server`（`NetServerConfig` / `OutgoingPacket` / `QueuedServerSink` / `NetServer::start/local_port/tick/connection_count/player_count/shutdown`）；`RakNetInstance::send_except`；`mcpe-rs-server` 入口（`--port/--name/--ticks/--creative`） |
| 广播排除 | `UdpRakPeer::send(Guid(g), broadcast=true)` → 遍历 `remote_systems`，仅 `is_active && Connected && guid != g` 的 remote 收包（源 `RakPeer::Send` 的 `RakNetGUID` 重载） |
| 测试 | `cargo test -p mc-net -p mc-server` 全绿：`mc-net --lib` **284/284**（新增 `guid_with_broadcast_excludes_the_guid`、`guid_without_broadcast_sends_only_to_that_guid`）；`mc-server` 集成 `net_server_loopback` **7/7**（登录/StartGame+pending、Ready 转正、区块请求、MovePlayer 排除自身、连接超时清理、双客户端互见、端口占用）；`raknet_instance_handlers` 35/35；全部 golden 测试通过 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；`cargo run -q -p mc-server --features server -- --port 0 --name Smoke --ticks 3` 正常启动/退出 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `onReady_ClientGeneration` 的 `AddPlayer(newPlayer)` 是 `Send(..., source, true)`（排除自己），新玩家不收到自己的 AddPlayer（entityId 由 StartGame 给出），测试按此断言；(2) `UdpRakPeer::send` 此前对 `Guid + broadcast` 忽略 broadcast（只单播），真实服务端的 `redistributePacket`/`send_except` 需要广播排除 → 本卡补全语义并加单测；(3) 回调期间无法同时 `&mut peer` 发送，改为「入队 → tick 末 flush」，同 tick 内发出（与源回调内直接 Send 等价）；(4) 世界 tick/区块生成与客户端联机入口仍缺（阶段 4b/4c） |
| 后续 | PORT-NET-104：阶段 4b 服务端世界加载/生成（LevelSource/区块生成）或阶段 4c 客户端联机接入（mc-client 连接/StartGame/ChunkData 应用到 Level） |

