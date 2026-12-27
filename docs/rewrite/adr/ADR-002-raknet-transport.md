# ADR-002 · RakNet 传输：自研 RakNet 子集（分阶段移植）vs 复用 rust-raknet

- 状态：**已接受**（2026-12-22；M5 / PORT-NET-011；依赖白名单条目「`rust-raknet`（或自研，见 ADR）」
  由此定向为**自研**）
- 日期：2026-12-22
- 关联：02-architecture §9（网络架构）、§12（依赖白名单）、§14（初始 ADR 清单）、AGENTS.md §4

## 背景

M5 前 10 张卡（PORT-NET-001..010）已完成：

- `BitStream` 子集（L0 golden 对拍）；
- 源 `network/packet/` 50 个头 / 51 个类全部 codec（L0 golden）；
- `MinecraftPackets::createPacket` 表与统一 `Packet` 枚举（L0 golden）；
- `NetEventCallback` 接口 + `findPlayer` / 公共重生；
- `ClientSideNetworkHandler`（区块请求状态机 + `ChunkData`/`UpdateBlock`）与
  `ServerSideNetworkHandler`（广播/监听器子集）的部分移植。

传输层 `RakNetInstance`（源 `network/RakNetInstance.{h,cpp}`，740 行）尚未移植。它构建在
`RakNet::RakPeerInterface` 上（源 `raknet/` 目录 94 个 `.cpp`、约 1.5 MB：`RakPeer`、
`ReliabilityLayer`、`CCRakNetUDT`、`RakNetSocket`、`MessageIdentifiers`、`CheckSum` …）。
协议要求与 MCPE 0.6.1（`NetworkProtocolVersion = 9`，RakNet 4.x 时代协议）**字节级兼容**
（章程「网络协议必须 L0」）。

02-architecture §12 白名单对应条目写的是「`rust-raknet`（或自研，见 ADR）」，故本 ADR 需定夺。

## 备选

| 方案 | 优点 | 缺点 |
|---|---|---|
| A. 复用 `rust-raknet` crate | 现成 UDP/可靠性/握手；社区维护 | 面向现代 Bedrock（RakNet 协议版本/RakNet 4 之后的变化、安全握手）与 0.6.1 的 2012 年协议兼容性未知；引入 `tokio` 异步栈（不在依赖白名单）；黑盒行为无法逐字节对拍源 C++ |
| B. 自研 RakNet 子集（分阶段移植 `cpp/handheld/src/raknet` + golden 对拍） | 源在仓库内可逐函数对拍；无新依赖；符合「行为等价优先」；可只移植 `RakNetInstance` 实际用到的子集 | 工程量大，需多卡；UDP/线程/定时器要自己写 |

## 决定

选择 **B：自研 RakNet 子集**，按阶段推进：

1. **阶段 1（PORT-NET-011，已完成）**：`RakNetInstance` 协议无关层。
   - 以 `RakNetInstance` 实际用到的 `RakPeerInterface` 调用面定义 `trait RakPeer`
     （`receive/send/my_guid/is_active/startup/shutdown/connect/ping/
     set_offline_ping_response/set_maximum_incoming_connections/error_state`）；
   - 移植 `runEvents` 事件分发（`ID_*` 原生事件 → `NetEventCallback`；`≥129` 用户包 →
     `createPacket` → `read` → `handle`；`isStatusPacket || _isServer || _isLoggedIn` 门控）、
     服务器列表（`handleUnconnectedPong` + 1000/3000ms 维护）、`send` 语义、`host/connect/
     disconnect/announceServer/isMyLocalGuid/isProbablyBroken` 的状态机；
   - 用 `FakePeer`（内存实现 `RakPeer`）做单元测试。
2. **阶段 2（PORT-NET-012+）**：RakNet 协议子集移植。优先级顺序：
   - `MessageIdentifiers` / `PacketPriority` 常量（已在阶段 1 录入）→ `CheckSum`（golden）；
   - offline 握手：`ID_OPEN_CONNECTION_REQUEST_1/REPLY_1` / `REQUEST_2/REPLY_2`、
     `ID_UNCONNECTED_PING/PONG`（golden：真实 `RakPeer` 抓包或源函数级对拍）；
   - 连接管理：`ID_CONNECTION_REQUEST/ACCEPTED/NEW_INCOMING_CONNECTION/DISCONNECTION_NOTIFICATION/
     CONNECTION_LOST/CONNECTION_ATTEMPT_FAILED`；
   - 可靠性层（Reliable/ReliableOrdered、ACK/NACK、分片、序号）；
   - `RakPeer` trait 的真实实现。
3. **阶段 3**：接入平台 UDP 套接字与游戏主循环（`runEvents` 周期调用、发送队列、时钟源）。
4. **阶段 4（PORT-NET-103+）**：把已验证的联机闭环装进真实进程，分三小步：
   - **4a（PORT-NET-103，已完成）**：`mc-server` 的 `NetServer` 网络主循环
     （`UdpRakPeer::update` → `RakNetInstance::run_events` → 发送队列 flush）+ `mcpe-rs-server` 入口；
   - **4b（PORT-NET-104+）**：服务端世界加载/生成与 ServerPlayer 生命周期，拆三小步：
     - **4b-1（PORT-NET-104，已完成）**：worldgen 下沉 mc-world 共用 + `NetServer` 启动生成 16×16 世界
       + `Level::setInitialSpawn` + dedicated 默认值（creative / 16 连接）；
     - **4b-2（PORT-NET-105，已完成）**：ServerPlayer 生命周期（`_sentHealth`/useItemDuration、take/hurtArmor/
       completeUsingItem/displayClientMessage/stopSleepInBed；容器方法待容器卡）；
     - **4b-3（PORT-NET-106+）**：服务端世界 tick，拆三小步：
       - **4b-3a（PORT-NET-106，已完成）**：世界时间与睡眠（`ServerLevel::tick`/`updateSleepingPlayerList`/
         `awakenAllPlayers`/`Level::tick` 的每 256 tick `SetTime` 广播/`isSleepingLongEnough`）；
       - **4b-3b（PORT-NET-107，已完成）**：实体 tick 接线（`tick_entities_only` 接入 `NetServer` + 掉落/广播 + `sendEntityData` 脏数据广播 + tick 顺序分段）；
       - **4b-3c（PORT-NET-108+）**：服务端 `Level::tick` 剩余段，拆三小步：
         - **4b-3c-1（PORT-NET-108，已完成）**：MobSpawner 段（`spawn_enemies`/`spawn_friendlies` +
           每 2 tick 调度 + `tick_mob_spawner` 接入 `ServerLevel::tick`）；
         - **4b-3c-2（PORT-NET-109，已完成）**：`tickTiles` 调度骨架（`pollChunkOffsets` 菱形 57 对 × 20 随机采样 +
           `_randValue/_addend` + `Tile::shouldTick` 20 id 表 + `Tile::tick` 分派点 no-op）；
         - **4b-3c-3（PORT-NET-110+）**：`Tile::tick` 各覆写移植，拆批：
           - **4b-3c-3a（PORT-NET-110，已完成）**：红石矿 74→73 / 冰 79→9 / 雪 80→0 / 顶层雪 78→0 /
             蘑菇 39/40 扩散 + `tick_tiles` 变更 `UpdateBlock` 广播（并修正 shouldTick 为 20 id，73 不入表）；
           - **4b-3c-3b（PORT-NET-111+）**：拆批：
             - **4b-3c-3b-1（PORT-NET-111，已完成）**：Grass 2 / Torch 50 / Crop 59 / Farm 60 / Stem 105
               + `growth_speed`（Crop/Stem 共用）；
             - **4b-3c-3b-2（PORT-NET-112，已完成）**：LeafTile 18/254（`UPDATE_LEAF_BIT`/`PERSISTENT_LEAF_BIT` 条件 +
               `checkBuffer` 32³ 6 邻洪泛 + `die`）；
           - **4b-3c-3c（PORT-NET-113+）**：拆批：
             - **4b-3c-3c-1（PORT-NET-113，已完成）**：Cactus 81 / Reed 83 生长、Bush 37/38 `checkAlive`、
               LiquidTileStatic 11（源 tick 首行 `return`）no-op；
             - **4b-3c-3c-2（PORT-NET-114，已完成）**：LiquidTileDynamic 8/10 流动 tick（getDepth/getHighest/getSpread/
               getSlopeDistance/trySpreadTo/setStatic；Material 值相等无法区分 water/lava → tile id 集合等价；
               `shouldTick` 20 id 全部实现）；
         - **4b-3c-4（PORT-NET-115，已完成）**：tileEntities tick（`Level::tick_tile_entities`：Furnace/Chest tick、
           removed 清理与回写）+ `TileEventPacket` 广播 + `furnace_no_drop`；`ChunkSource::tick` 源
           `RandomLevelSource::tick()=false` → no-op；pendingRemoved 分表 retain 已有（`_pendingPlayerRemovals`
           16 tick 延迟为既有差异）；
          - **4b-3c-5（PORT-NET-116，已完成）**：液体邻居/onPlace/updateLiquid（`tile_liquid`：`LiquidTile::onPlace`/
            `neighborChanged` → updateLiquid；`LiquidTileDynamic::onPlace` 调度；`LiquidTileStatic::neighborChanged` →
            `setDynamic`（9→8/11→10）；岩浆遇水 data==0 → obsidian(49)、data<=4 → stoneBrick(4)）；
            `Level::update_neighbors_at`/`on_tile_place` 液体分派；`tickPendingTicks` 通用 `Tile::tick` 分派（heavy →
            tile_heavy，其余 → tick_tile）+ `tick_tile_changes` extend；`pending_tile_changes` → `ServerLevel::tick`
            广播 `UpdateBlock`（修正 PORT-NET-114 测试期望：静态液体被邻居通知 re-dynamicize，源行为）；
   - **4c（PORT-NET-117，已完成；用户指示合并为一张卡，2026-12-27）**：客户端联机接入：
     `mc-client::multiplayer::MultiplayerSession`（`UdpRakPeer` + `RakNetInstance` + `ClientSideNetworkHandler` 驱动、
     connect / tick `run_events` / 发包队列 flush；Login → LoginStatus → `is_logged_in`）+ StartGame（客户端 Level =
     MultiPlayerLevel 语义 + LocalPlayer + `levelGenerated`：Ready CLIENTGENERATION + arrangeRequestChunkOrder + 首个 RequestChunk）+
     ChunkData/UpdateBlock 应用到 Level（256 块状态机 → Ready REQUESTEDCHUNKS + 缓冲回放）+ `mcpe-rs --connect` headless 入口；
   - **4c 后续（PORT-NET-118+）**：客户端 `MultiPlayerLevel` 语义补齐，逐项提交：
     - **4c-follow-1（PORT-NET-118，已完成）**：客户端世界 tick（`level->tickEntities()` + `MultiPlayerLevel::tick`；
       `addToTickNextTick`/`tickPendingTicks`/`tickTiles` 覆写；`MultiplayerSession::tick_level`）；
     - **4c-follow-2（PORT-NET-119，已完成）**：本地预测/`updatesToReset`（`ClientTileReset` + `client_set_data_no_update`/`client_set_tile_no_update`/`client_set_tile_and_data_no_update`/`client_do_set_tile_and_data`/`clear_reset_region`；客户端 tick 80 tick 回滚）；
     - **4c-follow-3（PORT-NET-120，已完成）**：服务器发现/`JoinGameScreen`（`ServerDiscovery`：locate/tick/cancel/visible_servers/join；`JoinGameScreen` 模型：tick 过滤/按地址恢复选择/刷新、Join/Back 动作）；
     - **4c-follow-4（PORT-NET-121，已完成）**：窗口联机主循环入口（`RemoteWindowApp`：winit/wgpu + `MultiplayerSession` 每帧 `runEvents` + 20Hz `tick_level` + 已加载区块渲染；`--connect` 默认窗口、`--connect --headless` 保留 headless）；
     - **4c-follow-5（PORT-NET-122，已完成）**：窗口联机并入 `PlayApp`/`WindowApp`（复用 HUD/粒子/音效/输入/渲染；`Game::tick_network` 每帧 `runEvents` + `tick_remote` 20Hz 世界 tick；`level_dirty` 脏标记；`PlayApp::camera()` 帧插值；删除 `RemoteWindowApp`）；
     - **4c-follow-6（PORT-NET-123，已完成）**：联机本地输入发包（`MultiplayerSession::send_packet`；`MovePlayer`/`PlayerEquipment` 阈值发包；`RemoveBlock` 破坏成功发包；`UseItem` 命中先发）；
     - **4c-follow-7（PORT-NET-124，已完成）**：连接重试参数对齐（`UdpRakPeer::connect` → `RequestedConnectionAttempt::new_connect(target, 12, 500, now)`，源 `RakNetInstance::connect` 的 `Connect(..., 12, 500, 0)`）；
     - **4c-follow-8（PORT-NET-125，已完成）**：联机窗口帧级收口（`PlayApp::update` 帧级 `update_lights`；HUD `remote_gui_messages` 同步/aging 接入 `HudInput.messages`）；
     - **4c-follow-9（PORT-NET-126，已完成）**：CLI 默认 GUID 运行时生成（`default_guid()` 时间/进程/计数器；`--guid N` 显式覆盖；源 `RakPeer::GetMyGUID`）；
     - **4c-follow-10（PORT-NET-127，已完成）**：客户端 Swing/AnimatePacket（`Game::swing_local`：`Mob::swing` + `AnimatePacket(Swing)`；左键命中方块 / `use_item_on` 放置成功触发）；
     - **4c-follow-11（PORT-NET-128，已完成）**：`MultiPlayerLevel::putEntity` 旧实体替换（`Level::put_entity_remove_existing`；客户端 AddEntity(TNT/FallingTile/ItemEntity) 与 AddItemEntity 同 id 替换）；
     - **4c-follow-12（PORT-NET-129，已完成）**：HUD 消息字体宽度自动折行（`wrap_message_lines`；`hud_batches` 按 `width * invGuiScale` 折行消息）；
     - **4c-follow-13（PORT-NET-130，已完成）**：网格按脏区块增量重建（`ClientState.dirty_chunks` 3×3/±1 邻域标记；`PlayApp::update` 仅重建脏区块；`build_chunk_mesh`）；
     - **4c-follow-14（PORT-NET-131，已完成）**：本地预测方块变更按区块脏粒度（`Level.client_tile_changes` 队列；`Game::mark_local_geometry_dirty`/`drain_local_tile_changes`；单机仍 geometry_dirty 全量）；
     - **4c-follow-15（PORT-NET-132，已完成）**：`missTime` 冷却（未命中非创造置 10、冷却期左键拦截、逐 tick 递减）+ StartGame 前占位 HUD 隐藏（`is_remote_synced`）；
     - **4c-follow-16（PORT-NET-133，已完成）**：窗口 GPU 区块缓冲增量上传（`PlayApp.rebuilt_chunks/full_rebuild`；`WindowApp::upload_meshes` 全量/局部替换/移除）；

## 后果

- 不新增任何 crate 依赖；`rust-raknet` / `tokio` 不进入白名单。
- 阶段 1 时传输层只能通过 `RakPeer` 的内存实现（`FakePeer`）测试；阶段 3 起由 `UdpRakPeer`
  真实实现覆盖，阶段 4a 起由 `mc-server::NetServer` 主循环驱动。
- `runEvents` 的语义（门控、`callback == NULL` 时完全不分发、服务器列表维护）已固化并有单测覆盖。
- 后续阶段 2 的协议对拍需要新增 golden 源（例如把 `ReliabilityLayer` / `CheckSum` 编进
  `cpp/tools/golden/golden_gen.cpp`；`raknet/` 为只读源，不改动）。
- 阶段 1 的 `RakPeer` trait 是协议无关接缝，阶段 2 只需提供真实实现，不改 `RakNetInstance` 上层。

## 验证

- `cargo test -p mc-net --lib`：`raknet_instance` 9 项单测通过（事件分发、登录门控、服务器列表、
  pong 前缀/空名、发包语义、ping 周期/过期清理、host/connect/disconnect、local guid/broken 状态）。
- `cargo test -p mc-net`：7 个既有 golden 测试全绿（本卡无 golden 变更）。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `python tools/golden/verify.py`（files=176）全绿。

### 阶段 4a 验证（PORT-NET-103）

- `cargo test -p mc-net -p mc-server`：`mc-net --lib` 284/284（含新增 `Guid+broadcast` 广播排除单测）、
  `mc-server` 集成 `net_server_loopback` 7/7（真实 UDP 登录 / Ready / 区块 / 排除自身 / 超时清理 / 双客户端 / 端口占用）；
- `cargo run -q -p mc-server --features server -- --port 0 --ticks 3` 正常启动退出；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）全绿。

### 阶段 4b-1 验证（PORT-NET-104）

- `cargo test -j 2 -p mc-world -p mc-client -p mc-server` 全绿；
- `mc-world` 集成 `golden_worldgen` 4/4（16×16 覆盖 + 与 `generate_chunks` 共享区块逐字节相同、确定性、
  `set_initial_spawn` 合法落点、get_top_tile/is_valid_spawn 规则）；
- `mc-server` 集成 `net_server_loopback` 8/8（新增启动即生成 256 区块、合法 spawn、真实 UDP 请求区块）；
- `cargo run -q -p mc-server --features server -- --port 0 --seed 12345 --ticks 2` 正常启动退出（约 9s，含世界生成）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client -p mc-server --all-targets --all-features -- -D warnings`、
  `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-2 验证（PORT-NET-105）

- `cargo test -j 2 -p mc-net -p mc-server` 全绿：`mc-net --lib` 292/292（+8 `server_player`：sent_health 差分/
  useItemDuration/take/hurtArmor/completeUsingItem/displayClientMessage/stopSleepInBed）、
  `mc-server` `net_server_loopback` 9/9（+1 SetHealth 差分与断开清理断言）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3a 验证（PORT-NET-106）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_player` 27/27（+1
  `is_sleeping_long_enough`）、`mc-net --lib` 298/298（+6 `server_level`）、`mc-server`
  `net_server_loopback` 10/10（+1 睡眠→跳夜→唤醒端到端）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3b 验证（PORT-NET-107）

- `cargo test -j 2 -p mc-net -p mc-server` 全绿：`mc-net --lib` 300/300（+2 `tick_entities_only` / `sendEntityData`）、
  `mc-server` `net_server_loopback` 11/11（+1 `server_entity_data_sync_reaches_client`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-1 验证（PORT-NET-108）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_level` 30/30（+1
  `mob_spawner_tick_schedule_and_conditions`）、`mc-server` `net_server_loopback` 12/12（+1
  `server_level_runs_mob_spawner_every_two_ticks`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-2 验证（PORT-NET-109）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_level` 31/31（+1 `tick_tiles_schedules_20_samples_per_chunk_in_bounds`）、
  `mc-world --lib` 83/83（+1 `should_tick` 表）、`mc-server` `net_server_loopback` 13/13（+1 `server_level_runs_tick_tiles`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-3a 验证（PORT-NET-110）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_tile_tick` 6/6、
  `mc-world --lib` 83/83、`mc-net --lib` 301/301（+1 `tick_broadcasts_tile_changes_from_tick_tiles`）；
  （修正 PORT-NET-109 的 `shouldTick` 表为 20 id：仅 lit 74 入表）
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-3b-1 验证（PORT-NET-111）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_tile_tick` 11/11（+5 Grass/Torch/Farm/Crop/Stem）、
  `mc-world --lib` 83/83；`cargo test -j 2 -p mc-client` 全绿；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-3b-2 验证（PORT-NET-112）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_tile_tick` 13/13（+2 LeafTile）、
  `mc-world --lib` 83/83；`cargo test -j 2 -p mc-client` 全绿；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-3c-1 验证（PORT-NET-113）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_tile_tick` 16/16（+3 Cactus/Reed/Bush + 11 no-op）、
  `mc-world --lib` 83/83；`cargo test -j 2 -p mc-client` 全绿；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-3c-2 验证（PORT-NET-114）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_tile_tick` 20/20（+4 LiquidTileDynamic 8/10）、
  `mc-world --lib` 83/83；`cargo test -j 2 -p mc-client` 全绿；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-4 验证（PORT-NET-115）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_level` 32/32（+1 Furnace/Chest/removed TE）、
  `mc-net --lib` 303/303（+2 TileEvent 广播 / tickEntities TE 接线）；`cargo test -j 2 -p mc-client` 全绿；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4b-3c-5 验证（PORT-NET-116）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿：`mc-world` `golden_level` 36/36（+4 液体邻居/updateLiquid/调度）、
  `golden_tile_tick` 20/20（3 个 114 液体用例按源修正）；`mc-net --lib` 304/304（+1 pending 广播）；
  `cargo test -j 2 -p mc-client` 全绿；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 验证（PORT-NET-117）

- `cargo test -j 2 -p mc-client` 全绿：新集成 `multiplayer_loopback` **9/9**（连接启动/失败、Login 报文、LoginStatus Success/Failed 文案、
  StartGame 创建客户端 Level（is_client_side/seed=1234/spawn=(8,64,8)/LocalPlayer owner=2002/entityId=50/pos=(4,66,5)/creative abilities）
  + `Ready(CLIENTGENERATION)` + 首个 `RequestChunk(0,0)`、256 块 `ChunkData` 应用到 Level（(3,20,5)=1 data=2、`chunks.len()==256`、
  `Ready(REQUESTEDCHUNKS)`）、StartGame 前忽略（SetTime/ChunkData/UpdateBlock）、SetTime、UpdateBlock 已加载直接写入 / 未加载缓冲回放、
  `onDisconnect` 清理、主动 `disconnect()`）；既有 `s1_play` 25/25 等全绿；
- 真实 UDP 联调：`mcpe-rs-server --port 18080 --seed 42` + `mcpe-rs --connect 127.0.0.1:18080 --name Steve --guid 2002 --ticks 3000` →
  `multiplayer ok: ticks=3000 logged_in=true seed=Some(42) chunks=256 all_chunks=true player=Some((128.5, 80.759995, 128.5))`；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203, inputs=1）通过。

### 阶段 4c 后续-1 验证（PORT-NET-118）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server -p mc-client` 全绿：`mc-client` `multiplayer_loopback` **10/10**
  （+1 `client_world_tick_advances_time_and_sky_darken_only`：时间 +1 / skyDarken / 玩家 baseTick / `doTickTime=false` 不推进 /
  `addToTickNextTick`/`tickPendingTicks`/`tickTiles` 客户端覆写 no-op）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过（`multiplayer_client` 默认 false，单机/服务端行为不变）。

### 阶段 4c 后续-2 验证（PORT-NET-119）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-server -p mc-client` 全绿：`mc-world` `golden_level` **37/37**
  （+1 `client_multiplayer_level_reset_mechanism_matches_source`：记录旧 tile/data · 79 tick 未回滚 · 第 80 tick 回滚 ·
  `setDataNoUpdate`/`setTileAndDataNoUpdate` 旧值 · `doSetTileAndData` 清同格回滚项 · `clearResetRegion` 盒）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过（`multiplayer_client` 默认 false，单机/服务端行为不变）。

### 阶段 4c 后续-3 验证（PORT-NET-120）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **56/56**（含 `join_game` 5 项、`server_list` 3 项）、
  `multiplayer_loopback` **11/11**（+1 `discovery_join_connects_to_selected_server`：发现→join→真实 UDP 登录）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-4 验证（PORT-NET-121）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **57/57**（+1 `play::remote_mesh_tests::build_remote_meshes_only_includes_loaded_chunks`）、
  `multiplayer_loopback` **11/11**；
- headless 回归：真实 server 18081 + `--connect 127.0.0.1:18081 --headless --name Steve --guid 2002 --ticks 1500` →
  `multiplayer ok: ticks=1500 logged_in=true seed=Some(42) chunks=256 all_chunks=true player=Some((128.5, 80.759995, 128.5))`；
- 窗口冒烟：真实 server 18082 + `--connect 127.0.0.1:18082`（无 `--headless`）→ `mcpe-rs` 窗口进程存活 6s+ 后手动结束；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-5 验证（PORT-NET-122）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **58/58**（+1 `play::remote_mesh_tests::remote_game_syncs_level_and_ticks_after_start_game`）、
  `multiplayer_loopback` **11/11**；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-6 验证（PORT-NET-123）

- `cargo test -j 2 -p mc-client` 全绿：`multiplayer_loopback` **12/12**（+1 `remote_game_sends_move_equipment_remove_and_use_item_packets`：
  真实 UDP 记录并断言 MovePlayer / PlayerEquipment / RemoveBlock / UseItem 字段）；`mc-client --lib` **58/58**；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-7 验证（PORT-NET-124）

- `cargo test -j 2 -p mc-net -p mc-client` 全绿（mc-net 既有 UDP/握手/golden + mc-client `multiplayer_loopback` 12/12）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-8 验证（PORT-NET-125）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **59/59**（+1 `play::remote_mesh_tests::remote_game_syncs_gui_messages_with_ticks`）、
  `multiplayer_loopback` 12/12；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-9 验证（PORT-NET-126）

- `cargo test -p mc-client --bin mcpe-rs` **2/2**（`default_guid_differs_between_calls`、`guid_arg_prefers_explicit_value`）；
  `cargo test -j 2 -p mc-client` 全绿；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-10 验证（PORT-NET-127）

- `cargo test -j 2 -p mc-client` 全绿：`multiplayer_loopback` **12/12**（`remote_game_sends_move_equipment_remove_and_use_item_packets`
  追加左键 Animate(Swing) 断言）；`mc-client --lib` 59/59；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-11 验证（PORT-NET-128）

- `cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿：`mc-net --lib` **305/305**（+1 `client_put_entity_replaces_existing_same_id_entity`）；
  `mc-client` `multiplayer_loopback` 12/12、`mc-client --lib` 59/59；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-12 验证（PORT-NET-129）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **60/60**（+1 `wrap_message_lines_splits_by_font_width`）、
  `multiplayer_loopback` 12/12；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-13 验证（PORT-NET-130）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **61/61**（+1 `build_chunk_mesh_returns_only_loaded_chunk`）、
  `multiplayer_loopback` 12/12（`remote_game` 断言 `take_dirty_chunks` 含 (0,0)/(15,15)）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-14 验证（PORT-NET-131）

- `cargo test -j 2 -p mc-world -p mc-client` 全绿：`mc-client --lib` **62/62**（+1 `local_prediction_changes_mark_chunk_dirty`）、
  `multiplayer_loopback` 12/12；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-15 验证（PORT-NET-132）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **63/63**（+1 `remote_miss_time_set_and_decrements`）、
  `multiplayer_loopback` 12/12；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-16 验证（PORT-NET-133）

- `cargo test -j 2 -p mc-client` 全绿：`mc-client --lib` **64/64**（+1 `playapp_full_rebuild_sets_upload_plan`）、
  `multiplayer_loopback` 12/12；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-17 验证（PORT-NET-134）

窗口屏幕栈（StartMenu/JoinGame/Progress）与桌面版 JoinGameScreen 窗口 UI（渲染/按钮/列表滚动/服务器发现接线）；`--join` 入口。

- `cargo test -j 2 -p mc-client -p mc-platform -p mc-render` 全绿：`mc-client --lib` **74/74**（+9 `window_ui` 测试）、`multiplayer_loopback` 12/12；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-platform -p mc-render --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-18 验证（PORT-NET-135）

客户端 `LocalPlayer` 动作包触发：`UseItem(face=255)`、`PlayerAction(RELEASE_USE_ITEM/STOP_SLEEPING)`、`DropItem`、`SetHealth`(fall)、`SendInventory`(die)、`ContainerClose`。

- `cargo test -j 2 -p mc-client -p mc-world` 全绿：`mc-client --lib` **74/74**、`multiplayer_loopback` **13/13**（+1 `remote_game_sends_local_player_action_packets`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-19 验证（PORT-NET-136）

`Level.difficulty: Difficulty` 四态替代 `difficulty_peaceful` 布尔；客户端 tick 按 `is_client_side` 写 Normal/Easy。

- `cargo test -j 2 -p mc-client -p mc-world` 全绿：`mc-client --lib` **75/75**（+1 `level_difficulty_follows_source_rules`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-20 验证（PORT-NET-137）

STOP_SLEEPING / ContainerClose 的窗口触发链路：床交互 + `InBedScreen`、`ContainerOpenPacket`/容器界面/ESC。

- `cargo test -j 2 -p mc-client -p mc-world` 全绿：`mc-client --lib` **78/78**、`multiplayer_loopback` **14/14**（+1 `remote_game_surfaces_container_open_and_close`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-21 验证（PORT-NET-138）

线程化世界准备（`prepareLevel` 等价 + 进度屏）与存档/`loadedPlayerTag`（`--world` 入口）。

- `cargo test -j 2 -p mc-client -p mc-world` 全绿：`mc-client --lib` **80/80**（+2 `threaded_level_prepare_reports_progress_and_builds_game`、`save_and_load_world_applies_loaded_player_tag`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-22 验证（PORT-NET-139）

`LevelListener` 多播注册表（trait + `Level::listeners` + 事件广播接入）。

- `cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿：`mc-world --test level_listener` **4/4**；`mc-client --lib` 80/80；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-23 验证（PORT-NET-140）

窗口区块渲染按 `DistanceChunkSorter` 距离排序（每帧重排 meshes、窗口按序上传/绘制），同距平局保持输入顺序。

- `cargo test -j 2 -p mc-client -p mc-world` 全绿：`mc-client --lib` **81/81**（+1 `render_chunk_distance_order_matches_distance_sorter_with_stable_ties`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-24 验证（PORT-NET-141）

`Level::tickEntities` 按 `entity_order`（插入序）逐实体 tick；tick 内新增实体同轮访问、removed 实体按源时机清理并 `entityRemoved`。

- `cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿：`mc-world --test entity_tick_order` **2/2**；`mc-client --lib` 81/81；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-25 验证（PORT-NET-142）

实体攻击/交互路径（pick 实体 → InteractPacket → GameMode::attack/interact → Player::attack/interact）；`MultiPlayerLevel::reEntries` 按源 0.6.1 条件结构性不可达（addEntity 恒成功、entityRemoved 时 isAlive=false）→ 无可观测差异。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **84/84**（+3 实体拾取/攻击+noPvP/染羊交互）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

### 阶段 4c 后续-26 验证（PORT-NET-143）

animateTick 环境粒子（torch/water 随机消耗/lava/furnace/glowing obsidian/redstone ore + RedDust 粒子 + 客户端 LevelListener 效果管道）；脏区块重建预算快速路径（近全量、远每帧 3 个、挂起）；isChatting 与 StartGame 前渲染归档。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **86/86**（+2）；`mc-world` lib +5 animate_tick 单测；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：RenderChunk 16³ y 子块粒度重构（当前 16×128 列 + 列中心距离近似）/ 重建时间预算 1/100s / 粒子渲染期尺寸演化（既有简化）。

### 阶段 4c 后续-27 验证（PORT-NET-144）

RenderChunk 拆分为 16³ y 子块（每列 8 子块；窗口上传键 `(cx,cy,cz)`；子块 3D 距离排序）与粒子渲染期尺寸演化（Smoke/Flame/Lava/RedDust）。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **88/88**（+2）；`s1_play` 25/25；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：脏标记/重建预算仍列级（源子块级 ±1）；源 1/100s 重建时间预算与 visible 提前退出未建模；粒子尺寸/名称/行为其余登记项（见 PORT-NET-143/144 卡）。

### 阶段 4c 后续-28 验证（PORT-NET-145）

16³ 子块级脏标记（源 `setDirty` ±1、y 环绕）与子块级重建预算（near 全/远 3/挂起/视野外 + 1/100s 时间预算）；窗口按 `(cx,cy,cz)` 增量上传并跳过空子块；`LavaParticle::tick` smoke 生成；Crit 渲染尺寸演化。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **90/90**（+2；预算测试改子块版）；`s1_play` 25/25；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：网络层 `ClientState.dirty_chunks` 仍列级（展开整列 8 子块）；`visible` 遮挡/视锥剔除未建模（源提前退出不可达）；客户端 listener 非 animateTick 粒子名（bubble/crit/explode/iconcrack/snowballpoof）构造未实现；`animateRandom` 固定种子 0（源时间播种）；粒子 `mth` 随机不写回；时间预算为 Instant 近似（见 PORT-NET-145 卡）。

### 阶段 4c 后续-29 验证（PORT-NET-146）

网络层脏队列子块级（`ChunkData` 3×3 邻域整列 8 子块；`UpdateBlock`/`Explode` 源 `tileChanged` ±1 子块）；`Game.random_mth`（源 `Mth::_rand`）独立写回；`Explode` 粒子构造/tick/监听分发。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **91/91**（+1 `listener_dispatches_explode_particle`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：listener 仍缺 `bubble`/`crit`/`iconcrack`/`snowballpoof` 构造；`animateRandom` 固定种子 0（源时间播种）；`visible` 遮挡/视锥未建模；`ParticleEngine::tick` 兼容入口种子 0；时间预算为 Instant 近似（见 PORT-NET-146 卡）。

### 阶段 4c 后续-30 验证（PORT-NET-147）

客户端 listener 补齐 `bubble`/`crit`/`iconcrack`/`snowballpoof` 粒子；新增 `ParticleKind::BreakingItem`（ITEM_TEXTURE 桶、Terrain 同式 UV）与 `Particle::bubble`、`breaking_item` 构造、`make_crit`。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **92/92**（+1 `listener_dispatches_bubble_crit_and_breaking_items`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：`bubble` 的 `setSize(0.02,0.02)` bb 尺寸简化；TileItem icon=-1 回退 0；`ParticleEngine::tick` 兼容入口种子 0；`animateRandom` 固定种子 0（源时间播种）；`visible` 遮挡/视锥未建模；时间预算为 Instant 近似（见 PORT-NET-147 卡）。

### 阶段 4c 后续-31 验证（PORT-NET-148）

粒子 bb 宽高与 `setSize`/`scale` 语义（Bubble 0.02、Terrain `scale(0.6)` 同步 bb）；`Level::animate_tick` 改为 Unix 毫秒时间种子，新增 `animate_tick_seeded` 供确定性对拍。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **94/94**（+2 `particle_scale_updates_bb_and_size`、`bubble_sets_small_bb_and_breaking_item_gravity`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：源 `getTimeMs()` 基准与 UNIX_EPOCH 不同（均不可复现；对拍用 seeded）；粒子 heightOffset 未单独建模；TileItem icon=-1 回退 0；`ParticleEngine::tick` 兼容入口种子 0；`visible` 遮挡/视锥未建模；时间预算为 Instant 近似（见 PORT-NET-148 卡）。

### 阶段 4c 后续-32 验证（PORT-NET-149）

`iconcrack` 的 TileItem 图标映射（源 `TileItem` 构造 `setIcon(Tile::tiles[id]->getTexture(2))` → `tile_texture`）；粒子 `heightOffset` 等价关闭（move_particle bb 半高 = 源 `heightOffset=bbHeight/2`）。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **95/95**（+1 `breaking_item_icon_resolves_plain_and_tile_items`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：`ParticleEngine::tick` 兼容入口种子 0；`visible` 遮挡/视锥剔除未建模；时间预算为 Instant 近似；`getTimeMs()` 基准不可确定对拍；Cloth/Slab/Sapling/Leaf 以 def.id 作为 tile id 的映射假设（见 PORT-NET-149 卡）。

### 阶段 4c 后续-33 验证（PORT-NET-150）

子块视锥剔除（`Chunk::visible`：`section_visible` 从 MVP 提取 6 裁剪平面 p-vertex 测试；窗口 render_frame 计算并跳过不可见子块）；`sort_section_order_visible`（visible 优先）；删除 `ParticleEngine::tick` 兼容入口（固定种子 0）；核对 TileItem 子类 def.id==tile id。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **97/97**（+2）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：cull 节流（源每 16 帧重算可见/不可见每帧）与遮挡查询未建模（Rust 每帧视锥）；`updateDirtyChunks` 远块 `!visible` 提前退出未接；新子块 visible 下一帧更新；Slab aux 纹理未区分；时间预算 Instant 近似；`getTimeMs()` 基准（见 PORT-NET-150 卡）。

### 阶段 4c 后续-34 验证（PORT-NET-151）

cullStep 节流（`section_linear_index` 环索引 + `!visible || ((i+cull_step)&15)==0`）、`updateDirtyChunks` 远子块 `!visible` 提前退出、`breaking_item_icon` Slab=5（`StoneSlabTile::getTexture(2,0)`）。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **98/98**（+1 `cull_step_schedule_and_linear_index_match_source`；icon 测试扩展）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：遮挡查询（occlusion_visible/occlusionCheck）未建模；`updateDirtyChunks` 的 `toAdd` 插入/清除算法近似；cull 仅 `level_generated` 调用；Slab 其他 aux/TilePlanter 纹理；时间预算 Instant 近似；`getTimeMs()` 基准（见 PORT-NET-151 卡）。

### 阶段 4c 后续-35 验证（PORT-NET-152）

`updateDirtyChunks` 快速路径的选择/重建精确复刻：`toAdd[3]` 插入（源 `index--`/`index>0` 边界）、near 按 DirtyChunkSorter 排序逆序重建、压缩顺序、`!visible && i != count-1` 提前退出（清空项挂起）、时间预算 break 语义。

- `cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿：`mc-client --lib` **98/98**（`dirty_selection_matches_source_toadd_insertion_and_compaction`）；
- `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；
- `python tools/golden/verify.py`（files=203）通过。

剩余差异：DirtyChunkSorter 的 id 平局以 dirty 下标近似；`chunkWatch` 用 Instant 近似（源 getTimeMs 毫秒）；`visible` 取现有 mesh（遮挡查询/occlusionCheck 未建模）；`getTimeMs()` 基准（见 PORT-NET-152 卡）。
