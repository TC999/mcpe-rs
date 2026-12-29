---
id: PORT-NET-117
title: "ADR-002 阶段 4c：客户端联机接入（mc-client 连接 / StartGame / ChunkData 应用到 Level）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/multiplayer.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/src/main.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-117.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-116]
equivalence: L1
estimate: 1d
---

## 0. 阶段 4c 裁定（用户指示合并为一张卡，2026-12-27）

ADR-002 阶段 4c 原定义为「客户端联机接入（mc-client 连接 / StartGame / ChunkData 应用到 Level）」。
**本卡不拆分，一张卡覆盖全部三件事**：
1. mc-client 客户端联机会话（连接 / 握手 / Login / LoginStatus）；
2. StartGame（创建客户端 Level + LocalPlayer + levelGenerated 发包）；
3. ChunkData（及 UpdateBlock）应用到 Level（256 块状态机 + Ready(REQUESTEDCHUNKS) + 缓冲回放）。

不在本卡：`MultiPlayerLevel::tick` 等客户端世界 tick、`Game`/winit 窗口主循环接线（联机 headless 入口除外）、服务器发现 / JoinGameScreen UI、本地预测与 updatesToReset 机制（见 §4 差异）。

## 1. 目标

在 `mc-client` 新增 `multiplayer` 模块（`MultiplayerSession` + `ClientState` 回调适配器），把已验证的网络构件（`UdpRakPeer`、`RakNetInstance`、`ClientSideNetworkHandler`）按源 `Minecraft` 的客户端路径串成完整接入闭环：

1. `connect(host, port, guid, user_name)` = 源 `Minecraft::joinMultiplayer` → `RakNetInstance::connect`；`tick(now_ms)` = `peer.update` → `RakNetInstance::run_events(Some(&mut ClientState), ...)` → 发送队列 flush（源 `Minecraft::update` 的 `raknetInstance->runEvents(netCallback)`）；`disconnect()` = `RakNetInstance::disconnect`；
2. 连接成功 → `on_connect` 发 Login（`ClientSideNetworkHandler::on_connect` 既有）→ LoginStatus Success → `is_logged_in`；Failed_ClientOld / Failed_ServerOld → `disconnection_message`；连接尝试失败 → `unable_to_connect`；
3. 收到 `StartGamePacket`：新建客户端 `Level`（`MultiPlayerLevel` 语义：`is_client_side=true`、seed、`validateSpawn` → spawn=(8,64,8)）→ `ClientSideNetworkHandler::handle_start_game(Some(&mut level), packet, my_guid, random)` 创建 LocalPlayer（owner=my_guid、entityId、moveTo、abilities、reset_pos(false)、add_player）→ 记录 `local_player_entity_id` / `is_creative` → 源 `_levelGenerated` → `netCallback->levelGenerated`：`handler.level_generated(Some((player.x, player.z)), &mut sink)`（发 `Ready(CLIENTGENERATION)` + `arrangeRequestChunkOrder` + 首个 `RequestChunk`）；
4. `ChunkData` → `handler.handle_chunk_data(packet, level, &mut sink)`（写方块/元数据、`chunks_loaded`、全部 256 块 → `Ready(REQUESTEDCHUNKS)` + 回放缓冲的 UpdateBlock，否则请求下一块）；`UpdateBlock` → `handler.handle_update_block(packet, level)`（已加载直接写入，否则缓冲）；`SetTime` 等已移植客户端包 → 转发 `handler.handle_xxx`（带 `level`/`local_player_entity_id`）；
5. `mcpe-rs` 新增 headless 联机入口：`--connect <host:port> [--name NAME] [--guid N] [--ticks N]`（驱动 `session.tick`，打印 logged_in / chunks / player pos 状态，供与真实 `mcpe-rs-server` 手动验收）；
6. `crates/mc-client/tests/multiplayer_loopback.rs`：真实 UDP loopback 集成测试（测试内最小服务端，基于 `mc-net`，不依赖 `mc-server` dev-dependency）。

不改 `mc-net` / `mc-world` 的公共 API（复用 `ClientSideNetworkHandler`、`RakNetInstance`、`UdpRakPeer`、`Level` 既有 API）。

## 2. 行为规格

| # | 用例 | 前置/输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 1 | 连接启动 | 服务端在 127.0.0.1:port 监听；`MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve")` | 返回 `Some`；`instance.is_server == false`；`instance.is_logged_in == false`；`peer.is_active() == true`；handler chunk 表全 false | L1 |
| 2 | 连接失败 | 无监听端口；以 `now_ms += 1000` 反复 `tick` | `connect` 仍返回 `Some`；`ID_CONNECTION_ATTEMPT_FAILED` → `session.client.unable_to_connect == true` | L1 |
| 3 | 连接成功 + Login | 服务端监听；反复 `tick` 直到处理 `ID_CONNECTION_REQUEST_ACCEPTED` | `instance.server_guid == handler.server_guid == server_guid`；服务端收到 `LoginPacket{client_name:"Steve", client_network_version: NETWORK_PROTOCOL_VERSION, client_network_lowest_supported_version: NETWORK_PROTOCOL_VERSION}` | L1 |
| 4 | 登录成功 | 已连接；服务端回 `LoginStatus(Success)` | `instance.is_logged_in == true`；`handler.disconnection_message == None` | L1 |
| 5 | 登录失败 | 服务端回 `Failed_ClientOld` / `Failed_ServerOld` | `handler.disconnection_message == Some("Could not connect: Outdated client!")` / `Some("Could not connect: Outdated server!")`；`is_logged_in == false` | L1 |
| 6 | StartGame 创建客户端 Level | 已登录；服务端发 `StartGame{level_seed=1234, game_type=Creative(2), entity_id=50, x=4,y=66,z=5}` | `session.level()` 为 `Some`；`level.is_client_side == true`；`level.seed == 1234`；`spawn == (8,64,8)`；`level.entities.len() == 1`；player.owner == my_guid(2002)、entity_id == 50、pos == (4,66,5)、x_rot == 0；abilities 按 creative `init_abilities`（mayfly/instabuild 等）；`local_player_entity_id == Some(50)`；`is_creative == true` | L1 |
| 7 | StartGame 后 levelGenerated 发包 | 服务端发 StartGame，随后客户端 `tick` | 服务端依次收到 `Ready{type_: CLIENTGENERATION}`、`RequestChunk`；之后每收到一个 `ChunkData` 再发一个 `RequestChunk` | L1 |
| 8 | 区块请求顺序 | StartGame 玩家位置 (4,66,5)（chunk (0,0)） | 首个 `RequestChunk` == (0,0)；`arrangeRequestChunkOrder` 以 `floor(player.x/16), floor(player.z/16)` 为原点按距离平方排序（同距稳定排序差异沿用） | L1 |
| 9 | ChunkData 应用到 Level | 服务端回 `ChunkData(0,0)`（含某已知方块，如 (3,20,5) tile=1 data=2） | `level.chunks` 含 (0,0)；`get_tile(3,20,5) == 1`；`get_data(3,20,5) == 2`；`is_chunk_loaded(0,0) == true`；发出下一个 `RequestChunk` | L1 |
| 10 | StartGame 前忽略 | `level` 为 None 时收到 ChunkData / UpdateBlock / SetTime | 不创建 Level、不 panic、无发包（复用 handler 的 `Option<&mut Level>` 早退） | L1 |
| 11 | 256 块全部加载 | 服务端对每个 RequestChunk 回对应 ChunkData | 第 256 块后客户端发 `Ready{type_: REQUESTEDCHUNKS}`；`handler.are_all_chunks_loaded() == true`；不再发 RequestChunk | L1 |
| 12 | UpdateBlock 缓冲与回放 | 未加载区块的 `UpdateBlock` 先到（缓冲）；256 块全部加载时回放 | 全部加载后的发包顺序：`Ready(REQUESTEDCHUNKS)` 后应用缓冲；Level 中该方块为该 UpdateBlock 的值 | L1 |
| 13 | UpdateBlock 已加载 | 区块已加载后服务端发 `UpdateBlock` | 直接 `set_tile_and_data` 到 Level（`get_tile` 生效） | L1 |
| 14 | SetTime | StartGame 后服务端发 `SetTime{time=6000}` | `level.time == 6000` | L1 |
| 15 | 断开清理 | 有 Level 且含本地玩家 + 另一玩家；调 `session.client.on_disconnect(0)`（源 `onDisconnect`） | `level.is_client_side == false`；本地玩家保留；其它玩家被移除；`session.client.disconnected == true` | L1 |
| 16 | tick 顺序 / flush | 调用 `session.tick(now_ms)` | `peer.update(now_ms)` → `run_events` → flush 本轮 sink；tick 结束 sink 清空 | L1 |

## 3. 源行为笔记

- `Minecraft::locateMultiplayer`（`client/Minecraft.cpp:1272-1277`）：`pingForHosts(19132)` + `netCallback = new ClientSideNetworkHandler(this, raknetInstance)`；
- `Minecraft::joinMultiplayer`（:1288-1295）：`raknetInstance->connect(server.address.ToString(false), server.address.GetPort())`；
- `Minecraft::update`（:459-461）：每帧先 `raknetInstance->runEvents(netCallback)` 再 tick；
- `Minecraft::setLevel`（:269-312）：`level->raknetInstance = raknetInstance`；`gameMode->initLevel(level)`；`forceInsertPlayer` → `player = forceInsertPlayer; player->resetPos(false)`；`_hasSignaledGeneratingLevelFinished = false`；异步 `generateLevelThread`（或非线程 `generateLevel`）；
- `Minecraft::prepareLevel`（:359-432）：16×16 `getTile(x,64,z)`、光照、`setInitialSpawn`（`level->isNew()` 时）、`saveLevelData/saveAll/saveGame`、`level->prepare()`；
- `Minecraft::_levelGenerated`（:1337-1384）：`player == NULL` 时不创建（forceInsertPlayer 已设）；`gameMode->adjustPlayer`；`gui.onLevelGenerated`；`level->validateSpawn()`；`level->loadPlayer(player, true)`；`if (player && !level->isClientSide) player->resetPos(false)`（客户端不重置）；`netCallback->levelGenerated(level)`；
- `RakNetInstance::connect`（`network/RakNetInstance.cpp:73-99`）：`_isLoggedIn=false`；active → `Shutdown(500)`；`Startup(4, socket(0), 1)`；`_isServer=false`；`isPingingForServers=false`；`Connect(host, port, ..., 12, 500, 0)`；
- `RakNetInstance::disconnect`（:101-110）；`runEvents`（:173-239：`ID_CONNECTION_REQUEST_ACCEPTED` → `serverGuid=guid; onConnect(guid)`；`ID_CONNECTION_ATTEMPT_FAILED` → `onUnableToConnect`；`ID_DISCONNECTION_NOTIFICATION`/`ID_CONNECTION_LOST` → `onDisconnect(guid)`；用户包门控 `userPacketId <= PACKET_READY || _isServer || _isLoggedIn`）；`send(Packet&)`（:265-278 客户端单播 serverGuid）；`setIsLoggedIn`（:738-740）；
- `ClientSideNetworkHandler::onConnect`（`network/ClientSideNetworkHandler.cpp:82-90`）：记录 serverGuid、clearChunksLoaded、发 `LoginPacket(user->name, NetworkProtocolVersion)`；
- `handle(LoginStatusPacket*)`（:116-134）：Success → setIsLoggedIn(true)；Failed_ClientOld / Failed_ServerOld → DisconnectionScreen 文案；
- `handle(StartGamePacket*)`（:137-169）：`MultiPlayerLevel`（`LevelSettings(packet->levelSeed, validateGameType(packet->gameType))`）+ `level->isClientSide = true`；`LocalPlayer(minecraft, level, user, dimension, isCreative)`、`owner = rakPeer->GetMyGUID()`、`entityId = packet->entityId`、`moveTo(packet->x, packet->y, packet->z, yRot, xRot)`；`minecraft->setLevel(level, ..., player)`；`setIsCreativeMode(isCreative)`；
- `MultiPlayerLevel`（`client/multiplayer/MultiPlayerLevel.h`）：构造 :40-47；`tick` :51-77（doTickTime→setTime+1 / updateSkyDarken / reEntries / updatesToReset）；`validateSpawn` :89-91 → `setSpawnPos(Pos(8,64,8))`；`addToTickNextTick` 空 :93-94；`tickPendingTicks` 恒 false :96-98；`createChunkSource` 返回 NULL :204-208；`putEntity` :125-137；本地预测覆盖 :155-194（`setDataNoUpdate`/`setTile*NoUpdate` 记录 updatesToReset；`doSetTileAndData` → `clearResetRegion`）——对应 `Level` 基类同名方法为非虚（Level.h 无 virtual，Level.cpp:569-631），ChunkData 的 `level->setTileNoUpdate` 走基类；
- `handle(ChunkDataPacket*)`（:459-603）：`level->getChunkSource()->create(x,z)`；逐列 updateBits → 每段读 16 方块 + 8 元数据 → `Tile::transformToValidBlockId` → `level->setTileNoUpdate`；元数据 memcpy；`chunksLoaded[x*16+z]=true`；全员加载 → `Ready(READY_REQUESTEDCHUNKS)` + 回放 bufferedBlockUpdates，否则 `requestNextChunk()`；
- `arrangeRequestChunkOrder`（:625-641）：`cx=floor(player->x/16), cz=floor(player->z/16)`（无玩家时 CHUNK_CACHE_WIDTH/2）按距离平方排序；
- `levelGenerated`（:643-651）：记录 level、发 `Ready(READY_CLIENTGENERATION)`、`arrangeRequestChunkOrder`、`requestNextChunk`；
- `onDisconnect`（:97-114）：`level->isClientSide=false`；逆序移除除本地玩家外所有玩家（`reallyRemoveIfPlayer + removeEntity`）；`gui.addMessage("Disconnected from server")`；
- `handle(UpdateBlockPacket*)`（:403-428）：`isChunkLoaded(x>>4, z>>4)` → 直接 setTileAndData，否则缓冲（Rust 既有实现）。

## 4. 映射设计

- **新模块** `crates/mc-client/src/multiplayer.rs`（`lib.rs` 登记 `pub mod multiplayer;`）：
  - `pub struct SessionSink { pub packets: Vec<Packet> }`，`impl PacketSink for SessionSink { fn send(&mut self, p) { self.packets.push(p) } }`；
  - `pub struct ClientState`（实现 `NetEventCallback`）：字段 `handler: ClientSideNetworkHandler`、`level: Option<Level>`、`sink: SessionSink`、`user_name: String`、`my_guid: u64`、`local_player_entity_id: Option<i32>`、`is_creative: bool`、`event_random: Random`、`unable_to_connect: bool`、`disconnected: bool`；
    - `on_connect` / `on_unable_to_connect` / `on_disconnect`：`on_connect` → `handler.on_connect(host_guid, &user_name, &mut sink)`；`on_unable_to_connect` → `unable_to_connect=true`；`on_disconnect` → `disconnected=true` + `handler.on_disconnect(level.as_mut(), local_player_entity_id)`（源 :97-114，level 为空时 no-op）；
    - `handle_start_game`：`let mut level = Level::new(); self.handler.handle_start_game(Some(&mut level), packet, my_guid, &mut event_random);` → `level.set_spawn_pos(8, 64, 8);`（源 MultiPlayerLevel::validateSpawn）→ 记录 `local_player_entity_id = Some(packet.entity_id)`、`is_creative = packet.game_type == GameType::Creative.as_int()` → `let pos = level.entities.last().map(|p| (p.mob.entity.x, p.mob.entity.z));` → `handler.level_generated(pos, &mut sink);`（发 Ready CLIENTGENERATION + arrange + 首个 RequestChunk）→ `self.level = Some(level);`；
    - `handle_chunk_data`：`let Some(level) = self.level.as_mut() else { return; }; self.handler.handle_chunk_data(packet, level, &mut self.sink);`；
    - `handle_update_block`：`let Some(level) = self.level.as_mut() else { return; }; self.handler.handle_update_block(packet, level);`；
    - 其余已移植客户端包：逐方法与 `mc-net` `ClientNetworkCallback` 同语义，直接调用 `self.handler.handle_xxx(self.level.as_mut(), ...)`（`sink` 需要处传 `&mut self.sink`；`local_player_entity_id`/`is_creative`/`event_random` 由 ClientState 字段提供）；未实现包用 trait 默认空实现；`handle_set_time` → `self.handler.handle_set_time(self.level.as_mut(), packet)`（level 存在才生效）；
  - `pub struct MultiplayerSession { pub instance: RakNetInstance, pub peer: UdpRakPeer, pub client: ClientState }`：
    - `pub fn connect(host: &str, port: u16, guid: u64, user_name: &str) -> Option<Self>`：`UdpRakPeer::new(guid)` + `RakNetInstance::new()` → `instance.connect(host, port as i32, &mut peer)`；false → None；成功构造 ClientState（`handler = ClientSideNetworkHandler::new()`、`my_guid = guid`、`user_name`、`event_random = Random::new(0)`、level None）；
    - `pub fn tick(&mut self, now_ms: u64)`：`let MultiplayerSession { instance, peer, client } = self; peer.update(now_ms as u32); instance.run_events(Some(client), peer, now_ms); for packet in client.sink.packets.drain(..) { instance.send(&packet, peer); }`（拆分字段以通过借用检查；顺序：update → run_events → flush）；
    - `pub fn disconnect(&mut self)` → `self.instance.disconnect(&mut self.peer)`；`is_logged_in`、`level()`、`level_mut()`、`server_guid()` 等查询；
- **入口** `crates/mc-client/src/main.rs`：新增 `--connect <host:port>`（与 `--name NAME`、`--guid N`、`--ticks N`）；headless 循环：`MultiplayerSession::connect` → 每轮 `session.tick(now_ms)`（`now_ms` 取 `Instant::elapsed`，sleep 5–10ms；`--ticks` 为轮数，缺省无限）→ 结束时打印 `logged_in / chunks / player pos`；
- **测试** `crates/mc-client/tests/multiplayer_loopback.rs`：
  - 测试内 `MinimalServer`：`UdpRakPeer::new(1001)` + `RakNetInstance::new().host("Test", 0, 4, &mut peer)`；测试内 `NetEventCallback`：`handle_login` 记录 Login 并回 `LoginStatus(Success)` + `StartGame`（seed=1234、creative、entity_id=50、位置 (4,66,5)）；`handle_ready` 记录类型，CLIENTGENERATION 后可发 SetTime；`handle_request_chunk` 记录顺序并对已知 chunk 回 `ChunkDataPacket::from_chunk(...)`；`handle_ready(REQUESTEDCHUNKS)` 记录；每轮 pump 模式同 `mc-server/tests/net_server_loopback.rs:190-205`（`peer.update` → `run_events` → flush sink；`now += 10`、`sleep(1ms)`、上限 800）；
  - 用例覆盖 §2 的 #2-#16（ChunkData 由测试内 `Level` / `ChunkData` 构造；#12 按 256 块顺序先发未加载块 UpdateBlock 再推动全部加载）；连接失败用例用 `now_ms += 1000` 快进（UdpRakPeer 固定 6 次×1000ms 重试）
- 差异登记：
  1. 服务器发现（`pingForHosts`/`stopPingForHosts`/`JoinGameScreen` UI）未接：以 `connect(host, port, ...)` 直接表达 `joinMultiplayer` 的 `raknetInstance->connect`；`ClientSideNetworkHandler` 在会话构造时创建（对应源 `locateMultiplayer`）；
  2. 源 `setLevel` 的 `isGeneratingLevel` / `generateLevelThread` / `_hasSignaledGeneratingLevelFinished` / 屏幕状态机 与 `prepareLevel`（16×16 `getTile` 预览生成、光照、`setInitialSpawn`、`saveLevelData/saveAll/saveGame`、`level->prepare()`）：本卡以同步顺序 `StartGame → handle_start_game → validateSpawn(8,64,8) → level_generated` 映射 `setLevel → _levelGenerated → netCallback->levelGenerated`，不做本地预览生成/存档；源客户端 `MultiPlayerLevel::createChunkSource()` 返回 NULL（MultiPlayerLevel.h:204-208），ChunkData 的 `getChunkSource()->create` 由 Rust `handle_chunk_data` 的 `ensure_chunk` 承载（PORT-NET-009 既有差异）；
  3. `MultiPlayerLevel::tick`（:51-77）与客户端 `Level::tickEntities` 未接：本卡只做网络接入与包应用，不推进客户端 world tick；headless 入口只驱动 `session.tick`；`Game` 单机主循环/窗口联机入口留后续卡；
  4. `MultiPlayerLevel` 的本地预测/重置覆盖（`updatesToReset`、`setDataNoUpdate`/`setTile*NoUpdate`、`doSetTileAndData`/`clearResetRegion`、`putEntity`/`forced`/`reEntries`/`entitiesById`）未建模：Rust `Level` 通用实现（本卡不触发本地预测修改）；`validateSpawn` 用 `Level::set_spawn_pos(8,64,8)` 直接表达；
  5. 源 `LevelSettings(seed, validateGameType(gameType))` 由既有 `handle_start_game` 设置 `level.seed`/`is_client_side`/玩家 abilities；`generator_version` 不覆盖（源用 `SharedConstants::StorageVersion`，PORT-NET-083 既有差异）；`loadPlayer(true)` 的 `setLoadedPlayerTo(player)` + `addEntity` 由 `handle_start_game` 的 `add_player` 承担，loadedPlayerTag 未建模（headless 无存档）；
  6. 源 `Minecraft::init` 的 `if (level->isClientSide) level->difficulty = Difficulty::EASY`（Minecraft.cpp:561）未建模（Rust 无 difficulty 字段）；`onDisconnect` 的 `gui.addMessage` UI 未移植（既有差异）；
  7. `ClientSideNetworkHandler::handle(ChunkData)` 的 `chunk->isEmpty()`/`setTilesDirty`/chunksLoaded 越界/读失败填充 0 等既有差异沿用 PORT-NET-009；
  8. Rust `RakPeer::connect` 固定 6 次 × 1000ms（源 `RakNetInstance::connect` 传 12 次 × 500ms；mc-net 既有实现差异，本卡不改）；
  9. `arrangeRequestChunkOrder` 的稳定排序 vs 源 `std::sort` 不稳定排序（同距离平局顺序）沿用 PORT-NET-009 既有差异；
  10. `--connect` 的 `--guid` 默认为 2002（源 `RakPeer` 运行时生成 GUID；headless 可复现需要，可 CLI 覆盖）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `MultiplayerSession::connect / tick / disconnect` 与源 `joinMultiplayer` / `Minecraft::update` 的 `runEvents` / `RakNetInstance::disconnect` 等价（§2 #1-#5、#16 有测试）；
- [x] StartGame：客户端 Level（is_client_side/seed/spawn=(8,64,8)）+ LocalPlayer（owner=my_guid/entityId/moveTo/abilities）+ `Ready(CLIENTGENERATION)` + 首个 `RequestChunk`（按玩家位置排序）；
- [x] ChunkData 应用到 Level：方块/元数据写入、`chunks_loaded` 推进、256 块后 `Ready(REQUESTEDCHUNKS)`、UpdateBlock 直接/缓冲回放、SetTime 生效、StartGame 前忽略；
- [x] `onDisconnect` 清理（is_client_side=false、移除其它玩家、本地保留）；
- [x] headless `--connect` 入口能与真实 `mcpe-rs-server`（`cargo run -p mc-server --features server -- --port 0 ...`）联调（手动验收记录：logged_in、level seed、256 块、玩家位置）；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -p mc-client` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4 差异登记。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4c（合并单卡）：客户端联机接入（连接 / StartGame / ChunkData 应用到 Level） |
| 实现 | 新模块 `crates/mc-client/src/multiplayer.rs`：`SessionSink`（`PacketSink` 发包队列）、`ClientState`（实现 `NetEventCallback`，逐方法转发 `ClientSideNetworkHandler`；`handle_start_game` 新建客户端 `Level` → `handle_start_game` → `set_spawn_pos(8,64,8)` → `level_generated`（Ready CLIENTGENERATION + arrange + 首个 RequestChunk）；`handle_chunk_data`/`handle_update_block` 使用会话 Level；`on_disconnect` 走既有 `on_disconnect` 清理）、`MultiplayerSession`（`UdpRakPeer` + `RakNetInstance`：`connect` / `tick`（`peer.update` → `run_events` → flush）/ `disconnect` / `is_logged_in` / `level` 等）；`lib.rs` 登记 `pub mod multiplayer`；`main.rs` 新增 `--connect <host:port> [--name NAME] [--guid N] [--ticks N]` headless 入口 |
| 测试 | `mc-client` 集成 `multiplayer_loopback` **9/9**：连接启动 + Login 报文（Steve / NETWORK_PROTOCOL_VERSION）、LoginStatus Success 置位、Failed_ClientOld/Failed_ServerOld 文案、连接失败 `unable_to_connect`、StartGame 创建客户端 Level（is_client_side / seed=1234 / spawn=(8,64,8) / LocalPlayer owner=2002 / entityId=50 / pos=(4,66,5) / creative abilities）+ Ready(CLIENTGENERATION) + 首个 RequestChunk(0,0)、256 块 ChunkData 应用到 Level（(3,20,5)=1 data=2、chunks.len()==256、Ready(REQUESTEDCHUNKS)）、StartGame 前忽略（SetTime/ChunkData/UpdateBlock）、SetTime 生效、UpdateBlock 已加载直接写入 / 未加载缓冲回放、onDisconnect 清理、主动 disconnect；`cargo test -j 2 -p mc-client` 全绿（含 `s1_play` 25/25 等） |
| 真实联调 | 真实 UDP：`mcpe-rs-server --port 18080 --seed 42` + `mcpe-rs --connect 127.0.0.1:18080 --name Steve --guid 2002 --ticks 3000` → `multiplayer ok: ticks=3000 logged_in=true seed=Some(42) chunks=256 all_chunks=true player=Some((128.5, 80.759995, 128.5))` |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 关键发现 | (1) 源 `MultiPlayerLevel::validateSpawn` 覆盖为 `setSpawnPos(Pos(8,64,8))`，会话在 `handle_start_game` 之后 `level.set_spawn_pos(8,64,8)`；(2) 源 `handle(StartGamePacket*)` 每次新建客户端 `MultiPlayerLevel` 并触发 `levelGenerated`（Ready CLIENTGENERATION + `arrangeRequestChunkOrder` 以玩家位置排序 + 首个 RequestChunk）；(3) 256 块 `chunks_loaded` 状态机（第 256 块 → `Ready(REQUESTEDCHUNKS)` → 回放缓冲 UpdateBlock）复用既有 `ClientSideNetworkHandler::handle_chunk_data`；(4) 源 `MultiPlayerLevel::createChunkSource()` 返回 NULL → Rust 沿用 `handle_chunk_data` 的 `ensure_chunk`（PORT-NET-009 既有差异）；(5) `RakNetInstance::run_events` 已有 LoginStatus Success 置位 `is_logged_in`、未登录用户包门控、客户端单播 `send` 语义，本卡只接会话与包应用 |
| 差异 | 见 §4 差异登记（服务器发现/UI、prepareLevel/线程化 setLevel、MultiPlayerLevel::tick、本地预测 updatesToReset、generator_version/difficulty、既有 ChunkData 差异、RakPeer::connect 6×1000ms、排序稳定性、`--guid` 默认 2002） |
| 后续 | 阶段 4c 完成；后续：`MultiPlayerLevel::tick` 客户端世界 tick、窗口联机主循环入口、服务器发现/JoinGameScreen UI、本地预测与 updatesToReset |
