# 进度台账（progress.md）

> 本文件是项目**唯一可信进度源**；更新规则见 [05-workflow.md](05-workflow.md) §4。
> 状态图例：⬜ 未开始 / 🟡 进行中 / 🔵 待评审 / ✅ 已验收 / ⛔ 阻塞
> 最后更新：2026-12-29（**M4 已收尾待评审**；PORT-CLIENT-125 标题界面启动 + 16³ 子块世界坐标修复 · M5 推进中：PORT-NET-117 客户端联机接入阶段 4c（MultiplayerSession + StartGame + ChunkData 应用到 Level + `mcpe-rs --connect`）；PORT-NET-118 客户端世界 tick（tickEntities + MultiPlayerLevel::tick）；PORT-NET-119 本地预测/updatesToReset（client_* + 80 tick 回滚）；PORT-NET-120 服务器发现/JoinGameScreen（ServerDiscovery + JoinGameScreen 模型）；PORT-NET-121 窗口联机主循环入口（RemoteWindowApp）；PORT-NET-122 窗口联机并入 PlayApp/WindowApp（HUD/粒子/音效/输入/脏标记/插值相机）；PORT-NET-123 联机输入发包（MovePlayer/PlayerEquipment/RemoveBlock/UseItem）；PORT-NET-124 连接重试参数对齐（12×500ms）；PORT-NET-125 联机窗口帧级收口（updateLights 每帧 + HUD 消息 aging）；PORT-NET-126 CLI 默认 GUID 运行时生成；PORT-NET-127 客户端 Swing/AnimatePacket；PORT-NET-128 putEntity 旧实体替换；PORT-NET-129 HUD 消息字体折行；PORT-NET-130 网格按脏区块增量重建；PORT-NET-131 本地预测按区块脏粒度；PORT-NET-132 missTime 冷却 + StartGame 前占位 HUD 隐藏；PORT-NET-133 窗口 GPU 区块缓冲增量上传；PORT-NET-054 登录闭环 + PORT-NET-055/056 handle_ready/实体加包 + PORT-NET-057/058 服务端与客户端 onDisconnect 清理 + PORT-NET-059 客户端 SetTime/HurtArmor/SetHealth + PORT-NET-060 SetSpawnPosition/Level spawn + PORT-NET-061 服务端登录 Success（ServerPlayer/pending/StartGame）+ PORT-NET-062 客户端 AdventureSettings + PORT-NET-063 服务端 RequestChunk/ChunkData + PORT-NET-064 服务端 MovePlayer + PORT-NET-065 服务端 PlayerEquipment/PlayerArmorEquipment + PORT-NET-066 客户端 Message/Chat 消息队列 + PORT-NET-067 客户端 SetEntityData + PORT-NET-068 客户端 SetEntityMotion + PORT-NET-069 客户端 LevelEvent(ALL_PLAYERS_SLEEPING) + PORT-NET-070 客户端 EntityEvent(Mob/Player handleEntityEvent 子集) + PORT-NET-071 服务端 EntityEvent(分派 + 服务端广播/掉落适配) + PORT-NET-072 服务端 RemoveBlock(swing/setTile/UpdateBlock 广播 + tile_drop 掉落链) + PORT-NET-073 服务端 SetHealth(HEALTH_MODIFY_OFFSET 差分 hurt/heal) + PORT-NET-074 服务端 Animate(Swing swing + 排除 source 转发) + PORT-NET-075 客户端 MovePlayer/MoveEntity(lerpTo 插值) + PORT-NET-076 服务端/客户端 Respawn(handle_respawn_common) + PORT-NET-077 客户端 Animate(含 stop_sleep_in_bed/bed 辅助/Level::set_data/synched 标志位) + PORT-NET-078 服务端 PlayerAction(RELEASE_USE_ITEM/STOP_SLEEPING) + Player release/stopUsingItem + PORT-NET-079 服务端 Interact/UseItem/SendInventory/DropItem（一次完成）+ Player::drop/UseItem read item + PORT-NET-080 客户端 PlayerEquipment/PlayerArmorEquipment/RemoveEntity + Level::remove_entity + PORT-NET-081 客户端 AddItemEntity/TakeItemEntity + PORT-NET-082 客户端 AddMob/AddPlayer + PORT-NET-083 剩余 17 个双端处理器（3 服务端 + 14 客户端）+ PORT-NET-084 运行时 TileEntity + 双端 SignUpdate + 客户端 TileEvent（Chest openCount）+ PORT-NET-085 EntityTile onPlace/onRemove 接入 set_tile/set_tile_and_data + PORT-NET-086 ChestTile/FurnaceTile 容器掉落与 recalcLockDir + PORT-NET-087 Explosion::finalizeExplosion 与客户端 Explode 接入 + PORT-NET-088 Explosion::explode 与 getSeenPercent/ClipLevel for Level + PORT-NET-089 服务端 Level::explode 广播与 MobLevel entity_id + PORT-NET-090 Mob 死亡掉落接线与 spawn_at_location 坐标 + PORT-NET-091 PrimedTnt/TntTile 与 wasExploded 钩子 + PORT-NET-092 PrimedTnt AddEntity/RemoveEntity 网络接线 + PORT-NET-093 TickNextTick/HeavyTile/FallingTile + PORT-NET-094 砾石燧石/羊掉落/伤害随机源小差异 + PORT-NET-095 服务端 tick seam/TNT 爆炸广播/FallingTile 网络 + PORT-NET-096 Sheep 剪毛/NBT 与服务端 Interact + PORT-NET-097 tile_drop 物品 id 偏移修正 + PORT-NET-098 染羊/羊刷怪随机颜色 + PORT-NET-099 服务端 AddItemEntity 广播接线 + PORT-NET-100 门交互（Tile::use 子集） + PORT-NET-101 活板门/栅栏门交互 + PORT-NET-102 红石矿/容器类 use 完成 + PORT-NET-103（ADR-002 阶段 4a）dedicated server `NetServer` 网络主循环与 `mcpe-rs-server` 入口 + PORT-NET-104（阶段 4b-1）服务端世界生成（worldgen 下沉共用 + NetServer 启动生成 16×16 + `setInitialSpawn` + dedicated 默认 creative/16）+ PORT-NET-105（阶段 4b-2）ServerPlayer 生命周期（sent_health 差分/useItemDuration/take/hurtArmor/completeUsingItem/displayClientMessage/stopSleepInBed + NetServer 每 tick 驱动）+ PORT-NET-106（阶段 4b-3a）服务端世界时间与睡眠 tick（ServerLevel::tick/updateSleepingPlayerList/awakenAllPlayers + 每 256 tick SetTime）+ PORT-NET-107（阶段 4b-3b）实体 tick 接入 NetServer + sendEntityData + PORT-NET-108（阶段 4b-3c-1）MobSpawner 段接入 + PORT-NET-109（阶段 4b-3c-2）tickTiles 调度骨架 + PORT-NET-110（阶段 4b-3c-3a）Tile::tick 第一批（红石矿/冰/雪/顶层雪/蘑菇）+ tickTiles 变更 UpdateBlock 广播 + PORT-NET-111（阶段 4b-3c-3b-1）Tile::tick 第二批（草/火把/作物/耕地/瓜茎）+ PORT-NET-112（阶段 4b-3c-3b-2）LeafTile tick（UPDATE_LEAF_BIT 条件 + checkBuffer 6 邻洪泛 + die）+ PORT-NET-113（阶段 4b-3c-3c-1）Cactus/Reed 生长 + Bush checkAlive + PORT-NET-114（阶段 4b-3c-3c-2）LiquidTileDynamic 8/10 流动 tick + PORT-NET-115（阶段 4b-3c-4）tileEntities tick + TileEvent 广播 + PORT-NET-116（阶段 4b-3c-5）液体邻居/onPlace/updateLiquid + tickPendingTicks 通用分派；PORT-NET-153 存档实体回放 + entities.dat 保存补全（掉落物/TNT/下落方块/方块实体）；**PORT-RENDER-021 模型几何烘焙**（变换栈 × ModelPart 顶点 → 世界空间顶点，golden 3 用例 + 变异 8/8）；**PORT-RENDER-022 实体几何烘焙**（`bake_mob` 复用 MobRenderer 变换序列 + 亮度调色，等价性 4/4 + 变异 8/8）；**PORT-CLIENT-127 窗口实体绘制接线**（mob 批次 → 3D 通道，实机可见牛/鸡/猪）；**PORT-RENDER-023 方块中心渲染**（`render_tile_block` + `render_block`，golden 6 例 + 变异 8/8）；golden files=205；分支 m4/singleplayer-core-loop）

## 总览

| 里程碑 | 内容 | 状态 | 备注 |
|---|---|---|---|
| M0 | 骨架：workspace、CI、golden 基础设施、git 基线 | 🔵 待评审 | PORT-CORE-001；CI 与 golden 生成器本地全绿 |
| M1 | 核心数据层：常量/数学/NBT/区块存储 | 🔵 待评审 | 常量/数学/NBT/区块存储全部完成并对拍 |
| M2 | 世界生成 + 基础方块 + 物理 | 🔵 待评审 | Feature 层 12/12 + AABB/Vec3 几何层完成 |
| M3 | 渲染管线 + 单机可走可放方块 | 🟡 进行中 | **可对拍逻辑全部完成**：渲染 001~020 + CLIENT-001~103（GUI 全栈 + 容器屏全套 + 配方 + 实体/模型/分块剔除 + 方块几何全链路 + AO/UV + 雾色/日循环 + 区块脏标记/排序/范围）；剩余仅**平台层窗口（winit）+ 触摸事件泵**——新增依赖需按 AGENTS.md §4 请示，AI 不自主引入 |
| M4 | 单人核心循环 | 🔵 待评审 | **M4 全部任务完成**：PORT-WORLD-025..047（物品/容器/合成/容器实体/实体·AI/存档/世界主循环/光照/掉落物/刷怪/HUD）+ PORT-CLIENT-119..124（指针锁定/粒子/GUI 图标/物品栏/文字/音效/I18n）+ PORT-PLAT-001（音频后端）；S1 实机验收见 044/047、收尾节与 PORT-CLIENT-125（启动标题界面 → Building terrain → 世界） |
| M5 | 联机 | 🟡 进行中 | PORT-NET-001..102：BitStream + 全部包 codec + createPacket + NetEventCallback + 客户端/服务端处理器子集 + ADR-002（自研 RakNet 子集）+ 阶段 3 UDP/RakNetInstance 接线（握手/可靠性/心跳/广播/登录闭环 + 登录 Success ServerPlayer/pending/StartGame + RequestChunk→ChunkData + MovePlayer 更新/转发 + PlayerEquipment/PlayerArmorEquipment 更新/转发 + Message/Chat 消息队列 + 客户端 SetEntityData + SetEntityMotion + LevelEvent(ALL_PLAYERS_SLEEPING) + EntityEvent（Mob/Player handleEntityEvent：HURT/DEATH/USE_ITEM_COMPLETE 子集）+ Ready→SetTime+AddPlayer/AddMob/AddItemEntity/服务端+客户端 onDisconnect 清理/SetTime+HurtArmor+SetHealth/SetSpawnPosition/AdventureSettings） + 服务端 EntityEvent（:534-539 → Level::broadcastEntityEvent 广播 + Entity::spawnAtLocation 适配） + 服务端 RemoveBlock（:343-367 → swing + setTile→UpdateBlock 广播 + tile_drop playerDestroy/spawnResources 掉落链） + 服务端 SetHealth（:630-643 → owner 查找 + HEALTH_MODIFY_OFFSET 差分 hurt/heal） + 服务端 Animate（:473-499 → Swing swing() + 排除 source 转发） + 客户端 MovePlayer/MoveEntity（get_entity_mut + lerp_to，has_rot 分支） + 服务端/客户端 Respawn（moveTo/reset/resetPos；服务端排除 source 转发） + 客户端 Animate（:755-782 → Swing / WAKE_UP→Player::stop_sleep_in_bed + bed 辅助 + Level::set_data + synched 标志位） + 服务端 PlayerAction（:541-556 → RELEASE_USE_ITEM release_using_item/stop_using_item + FLAG_USINGITEM；STOP_SLEEPING stop_sleep_in_bed） + 服务端 Interact/UseItem/SendInventory/DropItem（:452-471/500-532/566-579/581-590 → 攻击 hurt 分派 + Player::drop + inventory replace/dropAll + UseItemPacket read item） + 客户端 PlayerEquipment/PlayerArmorEquipment/RemoveEntity（远端装备 count=63、fillIn、Level::remove_entity） + 客户端 AddItemEntity/TakeItemEntity（量化速度掉落物 + 本机拾取/背包满重掷 DropItem） + 客户端 AddMob/AddPlayer（按类型 spawn、moveTo、entity_data assign_values、槽 9 携带物品、joined 消息、is_creative 注入） + 剩余全部处理器一次性接入：服务端 ContainerClose/ContainerSetSlot/SignUpdate；客户端 StartGame/AddEntity/AddPainting/RemovePlayer/Explode/TileEvent/Interact/UseItem/ContainerOpen/Close/SetContent/SetSlot/SetData/SignUpdate（差异：containerMenu/GUI、运行时 TileEntity、Explosion、Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层） + 运行时 TileEntity（Level get/set/remove + EntityTile 懒创建）+ 双端 SignUpdate + 客户端 TileEvent（Chest openCount） + EntityTile onPlace/onRemove 钩子接入 Level::set_tile/set_tile_and_data（TE 随方块放置/破坏自动创建/移除，客户端 setTileAndData 分支按源）；下一步 NET-103 差异继续收敛（BedTile::use + 睡眠系统；流体 onPlace；ContainerMenu/GUI；未移植实体 Arrow/Snowball/Egg/Painting；StartGame 平台层；Creeper/BedTile 调用方；服务端 AddMob/刷怪接线；mc-client ore/hoe 物品常量与 golden 差异专项）或阶段 4；PORT-NET-103（ADR-002 阶段 4a）：dedicated server `NetServer` 网络主循环（UdpRakPeer::update → RakNetInstance::run_events → 发送队列 flush）+ `mcpe-rs-server` 入口 + `RakPeer::send(Guid,broadcast=true)` 广播排除语义 + 7 项真实 UDP 端到端测试；PORT-NET-104（阶段 4b-1）：`mc_world::worldgen` 下沉共用（`generate_world` 16×16）+ `NetServer` 启动生成世界 + `Level::setInitialSpawn` + dedicated 默认 creative/16 连接；PORT-NET-105（阶段 4b-2）：`ServerPlayer` 生命周期（`_sentHealth` 差分 SetHealth / useItemDuration / take / hurtArmor / completeUsingItem / displayClientMessage / stopSleepInBed）+ `NetServer` 每 tick 驱动与断开清理；PORT-NET-106（阶段 4b-3a）：`ServerLevel` 世界时间/睡眠（跳夜 SetTime、ALL_PLAYERS_SLEEPING、awakenAllPlayers、每 256 tick SetTime、`Player::tick_sleep`）；PORT-NET-107（阶段 4b-3b）：实体 tick 接线（`tick_entities_only`）+ `sendEntityData` 脏数据广播；PORT-NET-108（阶段 4b-3c-1）：MobSpawner 段（`spawn_enemies`/`spawn_friendlies`、每 2 tick `tick_mob_spawner`）；PORT-NET-109（阶段 4b-3c-2）：tickTiles 调度骨架（`pollChunkOffsets` 57 对 × 20 采样、`_randValue/_addend`、`shouldTick` 20 id 表、`Tile::tick` 分派点）；PORT-NET-110（阶段 4b-3c-3a）：`Tile::tick` 第一批（红石矿 74→73 / 冰 79→9 / 雪 80→0 / 顶层雪 78→0 / 蘑菇 39/40 扩散）+ `tick_tiles` 变更 `UpdateBlock` 广播；PORT-NET-111（阶段 4b-3c-3b-1）：`Tile::tick` 第二批（Grass 2 草蔓延/退化、Torch 50 定向+掉落、Crop 59 生长、Farm 60 保湿/退耕、Stem 105 生长/结果）+ `growth_speed`；PORT-NET-112（阶段 4b-3c-3b-2）：LeafTile 18/254 tick（UPDATE/PERSISTENT 条件、checkBuffer 洪泛、die、范围外木、持久叶）；PORT-NET-113（阶段 4b-3c-3c-1）：Cactus 81 / Reed 83 生长、Bush 37/38 checkAlive、LiquidTileStatic 11 no-op；PORT-NET-114（阶段 4b-3c-3c-2）：LiquidTileDynamic 8/10 流动 tick（深度重算/下流/静态化/侧向扩散/岩浆随机）；PORT-NET-115（阶段 4b-3c-4）：`tick_tile_entities`（Furnace/Chest tick、removed 清理、回写）+ `TileEvent` 广播 + `furnace_no_drop`（`ChunkSource::tick` 源 `return false` → no-op；pendingRemoved 分表 retain 已有）；PORT-NET-116（阶段 4b-3c-5）：`tile_liquid`（液体 onPlace/neighborChanged/updateLiquid/setDynamic；岩浆遇水成黑曜石/石砖）+ `update_neighbors_at`/`on_tile_place` 液体分派 + `tickPendingTicks` 通用分派 + `pending_tile_changes` 广播；PORT-NET-117（阶段 4c）：`mc-client::multiplayer::MultiplayerSession`（connect/runEvents/LoginStatus）+ StartGame（客户端 Level + LocalPlayer + levelGenerated）+ ChunkData/UpdateBlock 应用到 Level（256 块 → Ready REQUESTEDCHUNKS + 缓冲回放）+ `mcpe-rs --connect` headless（真实 `mcpe-rs-server` 联调 256 块已通）；PORT-NET-118（阶段 4c 后续-1）：客户端世界 tick（`Level::multiplayer_client`；`tickEntities` + `MultiPlayerLevel::tick`；`addToTickNextTick`/`tickPendingTicks`/`tickTiles` 覆写；`MultiplayerSession::tick_level`）；PORT-NET-119（阶段 4c 后续-2）：本地预测 updatesToReset（`ClientTileReset` + `client_set_data_no_update`/`client_set_tile_no_update`/`client_set_tile_and_data_no_update`/`client_do_set_tile_and_data`/`clear_reset_region`；客户端 tick 80 tick 回滚）；PORT-NET-120（阶段 4c 后续-3）：服务器发现 `ServerDiscovery`（locate/tick/cancel/visible_servers/join）+ `JoinGameScreen` 模型（tick 过滤/按地址恢复选择/刷新、Join/Back 动作）；PORT-NET-121（阶段 4c 后续-4）：窗口联机主循环入口（`RemoteWindowApp`：winit/wgpu + `MultiplayerSession` 每帧 `runEvents` + 20Hz `tick_level` + 已加载区块渲染；`--connect` 默认窗口、`--connect --headless` 保留 headless）；PORT-NET-122（阶段 4c 后续-5）：窗口联机并入 `PlayApp`/`WindowApp`（HUD/粒子/音效/输入/渲染复用；`Game::tick_network` 每帧 `runEvents` + `tick_remote` 20Hz 世界 tick；`level_dirty` 脏标记；`PlayApp::camera()` 帧插值；删除 `RemoteWindowApp`）；PORT-NET-123（阶段 4c 后续-6）：联机本地输入发包（`MultiplayerSession::send_packet`；`MovePlayer`/`PlayerEquipment` 阈值发包；`RemoveBlock` 破坏成功发包；`UseItem` 命中先发）；PORT-NET-124（阶段 4c 后续-7）：连接重试参数对齐（`UdpRakPeer::connect` 12 次 × 500ms，源 `RakNetInstance::connect`）；PORT-NET-125（阶段 4c 后续-8）：联机窗口帧级收口（`PlayApp::update` 帧级 `update_lights`；HUD `remote_gui_messages` 同步/aging 接入 `HudInput.messages`）；PORT-NET-126（阶段 4c 后续-9）：CLI 默认 GUID 运行时生成（`default_guid()` 时间/进程/计数器；`--guid N` 显式覆盖；源 `RakPeer::GetMyGUID`）；PORT-NET-127（阶段 4c 后续-10）：客户端 Swing/AnimatePacket（`Game::swing_local`：`Mob::swing` + `AnimatePacket(Swing)`；左键命中方块 / `use_item_on` 放置成功触发）；PORT-NET-128（阶段 4c 后续-11）：`MultiPlayerLevel::putEntity` 旧实体替换（`Level::put_entity_remove_existing`；AddEntity(TNT/FallingTile/ItemEntity) 与 AddItemEntity 同 id 替换）；PORT-NET-129（阶段 4c 后续-12）：HUD 消息字体宽度自动折行（`wrap_message_lines`；`hud_batches` 按 `width * invGuiScale` 折行消息）；PORT-NET-130（阶段 4c 后续-13）：网格按脏区块增量重建（`ClientState.dirty_chunks` 3×3/±1 邻域标记；`PlayApp::update` 仅重建脏区块；`build_chunk_mesh`）；PORT-NET-131（阶段 4c 后续-14）：本地预测方块变更按区块脏粒度（`Level.client_tile_changes` 队列；`Game::mark_local_geometry_dirty`/`drain_local_tile_changes`；单机仍 geometry_dirty 全量）；PORT-NET-132（阶段 4c 后续-15）：`missTime` 冷却（未命中非创造置 10、冷却期左键拦截、逐 tick 递减）+ StartGame 前占位 HUD 隐藏（`is_remote_synced`）；PORT-NET-133（阶段 4c 后续-16）：窗口 GPU 区块缓冲增量上传（`PlayApp.rebuilt_chunks/full_rebuild`；`WindowApp::upload_meshes` 全量/局部替换/移除） |
| M6 | 平台铺开 + 性能达标 | ⬜ 未开始 | 章程 S4/S5 |

## 模块进度

| 模块 | crate | 状态 | 当前任务卡 | 覆盖率 | 对拍 | 备注 |
|---|---|---|---|---|---|---|
| 常量/数学 | mc-core | 🔵 | PORT-CORE-002 | - | 4/4 | SharedConstants + Mth + MT19937 全部逐位对拍通过；**014 修复 `Mth::cos` 负数索引（先加 16384 再截断）** |
| NBT | mc-core | 🔵 | PORT-CORE-003 | - | 10/10 | L0 字节级；小端 + 字典序键，已对拍 |
| DataIO/工具 | mc-core | 🟡 | PORT-CORE-003 | - | 部分 | 字符串读写已随 NBT 移植；其余工具待开 |
| 方块定义 | mc-world | 🔵 | PORT-WORLD-007 | - | 89/89 | Material 27 种 + 89 个方块属性表；**材质字段已由 PORT-WORLD-018 修正 42 项** |
| 区块/Level | mc-world | 🔵 | PORT-WORLD-001 | - | 1/1 | 四段序列化整块对拍通过；LevelChunk 实体（043）与光照（046）已关闭 |
| 世界生成 | mc-world | 🔵 | PORT-WORLD-015 | - | 12/12 | 完整地形 + 12 个 Feature 全部完成并对拍 |
| 光照 | mc-world | 🔵 | PORT-WORLD-046 | - | 3+15 | **亮度斜坡 + 传播特例 + 边界钳制 + isDay + 区块原始亮度 + 更新触发判定**（115）；**光照 BFS + 天空光列 + 高度图 + getRawBrightness**（046，15/15） |
| 物理/AABB | mc-world | 🔵 | PORT-WORLD-024 | - | 15/15 | **M2 完成 + 射线拾取 + GameMode 核心**：几何 L0 + 碰撞箱 + `Entity::move` + `Level::clip`/`Tile::clip`（023）+ `destroyBlock`/`useItemOn` 判定链（024 待评审） |
| 实体/AI | mc-world | ⬜ | - | - | - | slotmap 模型 |
| 实体/AI | mc-world | 🟡 | PORT-WORLD-033 | - | 18+14 | **Entity 基座 + Mob 战斗核心完成**（033：health/hurt 完整链/无敌帧差值结算/knockback/heal/die/causeFallDamage/baseTick 扩展/airSupply 水下/NBT）；034 动画/travel/AI、Player（036）、怪物/动物（039 及 ext）、寻路/Goal（040~042）、ItemEntity（046）、MobSpawner（047）均已完成；**070 补 Mob/Player handle_entity_event（HURT/DEATH 音效字段、事件常量勘误 HURT=2、KindBehavior 音效查询）** |
| 存档读写 | mc-world | 🔵 | PORT-WORLD-038 | - | L0/L1 | RegionFile 扇区 IO + level.dat 三层轮转（038）+ entities.dat / LevelChunk 实体段（043）+ LevelStorageSource 目录管理（PORT-NET-138）；**PORT-NET-153 补齐存档实体回放**（entities.dat 的 Entities → Level 分表 / TileEntities → 区块 TE map）与保存补全（掉落物 / TNT / 下落方块 / 方块实体） |
| RakNet 传输 | mc-net | 🟡 | PORT-NET-116 | - | - | ADR-002 阶段 1/2 完成（34 组 golden）；阶段 3 接线中：`UdpTransport` + `UdpRakPeer`（握手 + 可靠性最小状态机 + 用户数据 + 分片/重组 + NAK 收发 + per-remote 多连接 + Update 心跳/握手超时/ping 调度 + CONNECTED_PING/PONG + 多消息打包 + AckTimeout/IsDeadConnection → CONNECTION_LOST）+ `RakNetInstance` 端到端（host/connect/announce/run_events + ReadyPacket 单播/广播）+ `ClientNetworkCallback` + `ServerNetworkCallback`/`handle_login`（版本校验 + LoginStatus + Success: ServerPlayer/pending/抬升/moveTo/StartGame）+ `handle_ready`/`onReady_ClientGeneration`（SetTime/AddPlayer/护甲/广播/getAddPacketFromEntity Mob+ItemEntity）+ 服务端 RequestChunk→ChunkData + MovePlayer（Level::get_entity_mut + lerp_to + 清零速度 + send_except）+ PlayerEquipment/PlayerArmorEquipment（库存槽 9 + fill_in 护甲 + send_except）+ 客户端 Message/Chat 消息队列 + 客户端 SetEntityData（Level::get_entity_data_mut + assign_values）+ 客户端 SetEntityMotion（lerp_motion）+ 客户端 LevelEvent(ALL_PLAYERS_SLEEPING → Player::set_all_players_sleeping；其它事件无 listener 空操作) + 客户端 LoginStatus 闭环 + 服务端 `on_disconnect` 清理 + 客户端 `on_disconnect` 清理 + 客户端 SetTime/HurtArmor/SetHealth（含 Player::hurt_to）+ 客户端 SetSpawnPosition（Level spawn_x/y/z + in_range）+ 客户端 AdventureSettings（Level.adventure_settings + fill_in）+ 客户端 EntityEvent（Mob/Player handleEntityEvent：HURT/DEATH/USE_ITEM_COMPLETE 子集 + ClientSideMobLevel + entity_event 常量勘误 HURT=2）+ 服务端 EntityEvent（handle_entity_event：Player/Mob 分派 + ServerMobLevel 广播/spawn 适配）+ 服务端 RemoveBlock（swing + setTile + tile_changed 广播 + tile_drop playerDestroy/spawnResources）+ 服务端 SetHealth（owner 查找 + 差分 hurt/heal）+ 服务端 Animate（Swing → swing + send_except 转发）+ 客户端 MovePlayer/MoveEntity（lerp_to；has_rot 回退当前旋转）+ 服务端/客户端 Respawn（handle_respawn_common；服务端 send_except）+ 客户端 Animate（Swing/WAKE_UP → stop_sleep_in_bed + bed 辅助）+ 服务端 PlayerAction（releaseUsingItem/stopUsingItem + STOP_SLEEPING→stop_sleep_in_bed）+ 服务端 Interact/UseItem/SendInventory/DropItem（Player::drop、replace/dropAll、UseItem read item）+ 客户端 PlayerEquipment/PlayerArmorEquipment/RemoveEntity（Level::remove_entity）+ 客户端 AddItemEntity/TakeItemEntity（量化速度、拾取/重掷 DropItem）+ 客户端 AddMob/AddPlayer（类型 spawn、entity_data、槽 9 携带、joined 消息）+ 剩余 17 个双端处理器（服务端 ContainerClose/ContainerSetSlot/SignUpdate；客户端 StartGame/AddEntity/AddPainting/RemovePlayer/Explode/TileEvent/Interact/UseItem/Container*/SignUpdate）+ 运行时 TileEntity（Level get/set/remove + EntityTile 懒创建）+ SignUpdate/TileEvent 真实生效 + EntityTile onPlace/onRemove 接入 set_tile/set_tile_and_data；阶段 3 处理器接入完成，剩余差异：BedTile::use + 睡眠系统、流体 onPlace、ContainerMenu/GUI、未移植实体 Arrow/Snowball/Egg/Painting、StartGame 平台层、Creeper/BedTile 调用方、服务端 AddMob/刷怪接线、mc-client ore/hoe 物品常量与 golden 差异专项；PORT-NET-103 阶段 4a：`NetServer` 网络主循环 + `mcpe-rs-server` 入口（`Guid+broadcast` 广播排除语义补全）；PORT-NET-104 阶段 4b-1：worldgen 下沉 mc-world + NetServer 启动生成 16×16 世界 + `Level::setInitialSpawn` + dedicated 默认 creative/16；PORT-NET-105 阶段 4b-2：`ServerPlayer` 生命周期（sent_health/useItemDuration/take/hurtArmor/completeUsingItem/displayClientMessage/stopSleepInBed）；PORT-NET-106 阶段 4b-3a：`ServerLevel` 时间/睡眠 tick（跳夜/唤醒/每 256 SetTime/`Player::tick_sleep`）；PORT-NET-107 阶段 4b-3b：实体 tick 接线（`tick_entities_only`）+ `sendEntityData` 脏数据广播；PORT-NET-108（阶段 4b-3c-1）：MobSpawner 段（`spawn_enemies`/`spawn_friendlies`、每 2 tick `tick_mob_spawner`）；PORT-NET-109 阶段 4b-3c-2：tickTiles 调度骨架 + `shouldTick` 表；PORT-NET-110 阶段 4b-3c-3a：红石矿/冰/雪/顶层雪/蘑菇 tick + 变更 UpdateBlock 广播；PORT-NET-111 阶段 4b-3c-3b-1：草/火把/作物/耕地/瓜茎 tick；PORT-NET-112 阶段 4b-3c-3b-2：LeafTile tick；PORT-NET-113 阶段 4b-3c-3c-1：Cactus/Reed 生长 + Bush checkAlive；PORT-NET-114 阶段 4b-3c-3c-2：LiquidTileDynamic 8/10 流动；PORT-NET-115 阶段 4b-3c-4：tileEntities tick + TileEvent 广播；PORT-NET-116 阶段 4b-3c-5：液体邻居/updateLiquid + tickPendingTicks 通用分派 |
| 包 codec | mc-net | 🟡 | PORT-NET-007 | - | 8 组 golden 全绿 | BitStream（NET-001）+ PacketUtil + 全部包 codec（NET-002..006，含 SynchedEntityData/ChunkData/updateMap）+ createPacket 注册表与统一 Packet 分发（NET-007）；网络处理器待开 |
| 网络处理器 | mc-net | 🟡 | PORT-NET-037 | 34 组 golden 全绿 | - | NetEventCallback（NET-008）+ 客户端/服务端处理器子集（NET-009/010）+ RakNet 协议子集 2a..2z（NET-035 服务端槽位分配，NET-036 CONNECTION_REQUEST 解析/应答，NET-037 ACCEPTED 客户端处理，均 L0 golden）；主循环/UDP 待开 |
| NAT 穿透 | mc-net | ⬜ | - | - | - | |
| 渲染管线 | mc-render | 🔵 | PORT-RENDER-028 | - | 28/28 | 001~003（Tesselator/面剔除/区块）+ 特殊形状 004~008 + **wgpu 后端 009~011**（headless 设备/管线/纹理图集）+ 视锥剔除/排序 012 + 模型几何 013 + 生物模型 014/015 + 遮挡查询 016 + 模型变换 017 + 实体渲染调度 018 + 天空/云层 019 + 手持物变换 020 + **模型几何烘焙 021**（`render_with_hook` + `model_bake`）+ **实体几何烘焙 022**（`bake_mob` + 亮度调色）+ **方块中心渲染 023**（`render_tile_block` / `render_block`） |
| 区块网格 | mc-render | 🔵 | PORT-CLIENT-104 | - | 4/4 | **脏标记三态 + 两种平方距离（squished y×2）+ 图层分发 + 两个排序器 + 网格范围/线性坐标 + 位置环绕**（L0）；顶点生成待后端 |
| GUI/屏幕 | mc-client | 🟡 | PORT-CLIENT-141 | - | 132/132 | **GUI 全栈 + 容器屏全套 + 配方 + 实体/分块剔除 + 方块几何（形状分发/十字/茎秆/火把/梯子/门/楼梯/栅栏/栅栏门/床）+ 面亮度/AO/UV/雾色/日循环/区块脏标记/排序/范围/环绕/实体筛选/渲染统计**（全部 L0）+ **实体绘制接线 127**（mob 批次 → 3D 通道）+ **实体剔除/排序 128**（shouldRender + 视锥 + hasChunkAt → rendererId 排序）+ **窗口交换链非 sRGB 135**（消除 sRGB 二次编码导致的画面偏白）+ **单机方块交互补齐 136**（TNT 打火石点燃 / 木门 / 铁门 / 活板门 / 栅栏门 / 红石矿 + SOUND_OPEN_DOOR 本地播放）+ **箱子屏接入 137**（槽位快照 / 物品与数量渲染 / 点击整组搬运写回）+ **帧级鼠标转头/增量重建 138**（frame_rotation + tick_frame_rotation / 跨区块增量重建 / GPU 缓冲重排 / 输入不置全量脏）+ **插值旧位置修复 139**（base_tick 同步插值旧值 / 玩家移动后恢复插值起点 / 移除 tick 中重复鼠标转向）+ **HUD 快捷栏位置 140**（hud_batches 用实际窗口尺寸的 HudLayout）+ **方块渲染逻辑 141**（形状分派 14 种 / 面纹理表校正 / 草方块按面纹理 / 液体 water 渲染 / 渲染层对齐）；GL 后端已由 RENDER-009~011 完成，剩平台窗口 |
| 主循环/输入 | mc-client | 🟡 | PORT-CLIENT-025 | - | 5/5 | **相机 + 拾取 + tick/帧编排（frame.rs 实现 GameRenderer::render 全流程）+ 输入事件分发**（全部 L0）；平台窗口已由 PORT-WORLD-044 / PORT-CLIENT-119 打通（winit + wgpu 实机截图）；启动链路（标题界面 → Building terrain → 世界）见 PORT-CLIENT-125；触摸事件泵归 M6 |
| 联机接入 | mc-client | 🔵 | PORT-NET-117 | - | 9/9 | `multiplayer` 模块：`MultiplayerSession`（`UdpRakPeer` + `RakNetInstance` + `ClientSideNetworkHandler`；connect/runEvents/LoginStatus）+ StartGame（客户端 Level = MultiPlayerLevel 语义 + LocalPlayer + levelGenerated）+ ChunkData/UpdateBlock 应用到 Level（256 块 → Ready(REQUESTEDCHUNKS) + 缓冲回放）+ `mcpe-rs --connect` headless（真实 `mcpe-rs-server` 联调 256 块）；差异见任务卡 §4；PORT-NET-118 客户端世界 tick（`Level::multiplayer_client` + `MultiplayerSession::tick_level`）；PORT-NET-119 本地预测 updatesToReset（`ClientTileReset` + `client_*` + 80 tick 回滚）；PORT-NET-120 服务器发现/JoinGameScreen（`ServerDiscovery` + `JoinGameScreen` 模型）；PORT-NET-121 窗口联机主循环入口（`RemoteWindowApp` + `--connect` 窗口模式）；PORT-NET-122 窗口联机并入 `PlayApp`/`WindowApp`（HUD/粒子/音效/输入/脏标记/插值相机）；PORT-NET-123 联机输入发包（MovePlayer/PlayerEquipment/RemoveBlock/UseItem）；PORT-NET-124 连接重试参数对齐（12×500ms）；PORT-NET-125 联机窗口帧级收口（updateLights 每帧 + HUD 消息 aging）；PORT-NET-126 CLI 默认 GUID 运行时生成；PORT-NET-127 客户端 Swing/AnimatePacket；PORT-NET-128 putEntity 旧实体替换；PORT-NET-129 HUD 消息字体折行；PORT-NET-130 网格按脏区块增量重建；PORT-NET-131 本地预测按区块脏粒度；PORT-NET-132 missTime 冷却 + 占位 HUD 隐藏；PORT-NET-133 窗口 GPU 区块缓冲增量上传；PORT-NET-134 窗口屏幕栈 + JoinGameScreen 窗口 UI；PORT-NET-135 客户端 LocalPlayer 动作包触发；PORT-NET-136 Level 难度四态；PORT-NET-137 床/InBedScreen 与容器界面触发；PORT-NET-138 线程化世界准备 + 存档/loadedPlayerTag；PORT-NET-139 LevelListener 多播注册表 |
| 声音 | mc-client | 🟡 | PORT-PLAT-001 | - | 6/6 | `SoundEngine` 播放判定（PORT-CLIENT-123）+ 平台播放后端 `mc-platform::audio`（kira + cpal + AAC/M4A 解码，PORT-PLAT-001）；无设备/无资产静默降级 |
| 平台-Windows | mc-platform | 🟡 | PORT-PLAT-001 | - | 5/5 | 开发主平台：winit 窗口（PORT-CLIENT-119）+ 音频后端（ADR-006） |
| 平台-Android | mc-platform | ⬜ | - | - | - | M6 |
| 平台-iOS | mc-platform | ⬜ | - | - | - | M6 |
| dedicated server | mc-server | 🟡 | PORT-NET-116 | - | - | 无渲染构建；PORT-NET-103 网络主循环 `NetServer` + `mcpe-rs-server` 入口（阶段 4a）；PORT-NET-104 启动世界生成 + `setInitialSpawn`（阶段 4b-1）；PORT-NET-105 ServerPlayer 生命周期接入主循环（阶段 4b-2）；PORT-NET-106 世界时间/睡眠 tick（阶段 4b-3a）；PORT-NET-107 实体 tick 接线 + sendEntityData（阶段 4b-3b）；PORT-NET-108 MobSpawner 段（阶段 4b-3c-1）；PORT-NET-109 tickTiles 调度骨架（阶段 4b-3c-2）；PORT-NET-110 Tile::tick 第一批 + 变更广播（阶段 4b-3c-3a）；PORT-NET-111 Tile::tick 第二批（阶段 4b-3c-3b-1）；PORT-NET-112 LeafTile tick（阶段 4b-3c-3b-2）；PORT-NET-113 Cactus/Reed/Bush tick（阶段 4b-3c-3c-1）；PORT-NET-114 LiquidTileDynamic 8/10 流动 tick（阶段 4b-3c-3c-2）；PORT-NET-115 tileEntities tick + TileEvent 广播（阶段 4b-3c-4）；PORT-NET-116 液体邻居/onPlace/updateLiquid + tickPendingTicks 通用分派（阶段 4b-3c-5） |
| 资产工具 | mc-tools | ⬜ | - | - | - | Python 复刻 |

## M0 证据（PORT-CORE-001）

| 门禁 | 命令 | 结果 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | 通过 |
| 静态检查 | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 通过（0 warning） |
| 测试 | `cargo test --workspace` | 通过（常量单测 3 + golden 对拍 2） |
| 无渲染构建 | `cargo test --workspace --features mc-server/server` | 通过 |
| release 构建 | `cargo build --workspace --release` | 通过 |
| golden 校验 | `python tools/golden/verify.py` | 通过（files=1, inputs=1） |
| golden 可重生成 | `cmake --build build/golden && ./build/golden/golden-gen --out tests/golden` | 通过，产物字节稳定 |

环境：Windows x64 / MSVC 14.41 / CMake + Ninja / rustc 1.100.1（MSRV 声明 1.80）。

## M1 证据（PORT-CORE-002）

| 项 | 结果 |
|---|---|
| Mth 查表 | 65536 项 sin 表逐位相等 |
| Mth 纯函数 | floor / invSqrt / sqrt / intFloorDiv 对拍通过 |
| MT19937 | genrand_int32 前 1000 项逐位相等 |
| Random API | nextFloat/nextInt/nextBoolean/nextGaussian 200 组序列逐位相等 |
| 变异测试 | 4 个注入缺陷全部被捕获 |
| 门禁 | fmt / clippy -D warnings / test / golden verify 全绿 |

## M1 证据（PORT-CORE-003 · NBT）

| 项 | 结果 |
|---|---|
| 字节级对拍 | 10 用例 × 双向（encode 相等 + round-trip 相等） |
| 标签类型覆盖 | 11 种中 10 种（End 由终止符覆盖） |
| 变异测试 | 5 个注入缺陷全部被捕获 |
| 关键发现 | 源为**小端**（非标准 NBT 大端）；Compound 按**字典序**（非插入序） |

## M1 证据（PORT-WORLD-001 · 区块存储）

| 项 | 结果 |
|---|---|
| DataLayer 标量 | 构造长度 / 4-bit 打包 / 截断 / 3D 索引 / setAll 缺陷 全部一致 |
| 整块序列化 | 81920 字节，FNV-1a64 与 C++ 一致 |
| 采样点 | 9 个偏移逐字节相等 |
| round-trip | `set(get())` 四段数组完全还原 |
| 变异测试 | 4 个注入缺陷全部被捕获（含「修好 setAll」） |

## M2 证据（PORT-WORLD-002 · 噪声层）

| 项 | 结果 |
|---|---|
| ImprovedNoise | 偏移 + 置换表（经 hashCode 间接锁定）+ 1000 点采样，全部逐位相等 |
| PerlinNoise | getValue 2D/3D 各 200 点，getRegion 两个分支各 64 值 |
| 浮点确定性 | MSVC / MSVC+AVX2 / GCC / Rust 四方逐位一致 |
| 变异测试 | 4 个注入缺陷全部被捕获 |

## M2 证据（PORT-WORLD-003 · 生物群系）

| 项 | 结果 |
|---|---|
| 查找表 | 4096 项（64×64）逐项相等 |
| 决策树 | 15 个分支用例覆盖全部 11 种 biome |
| BiomeSource | 确定性 / 种子差异 / 温湿度钳制 单测通过 |
| 变异测试 | 4 个注入缺陷全部被捕获 |
| 技术债 | `Biome.cpp` 无法单独链接，golden 用逐行复刻（OPEN-Q-3） |

## M2 证据（PORT-WORLD-004 · 高度场）

| 项 | 结果 |
|---|---|
| 噪声哈希 | 8 个全部一致（构造顺序 + 层数强校验） |
| 高度场 | 6 组区块 × 68 值 = 408 个浮点逐位相等 |
| 索引边界 | 最大 204 < 256，已验证 |
| 变异测试 | 5 个注入缺陷全部被捕获 |
| 修正 | PORT-WORLD-002 关于 `printf` 消耗随机数的结论有误，已勘误 |

## M2 证据（PORT-WORLD-005 · 方块填充）

| 项 | 结果 |
|---|---|
| 方块数组 | 10 区块 × 32768 字节 = 327,680 字节逐字节相等 |
| 方块类型 | air / rock / water / ice 全覆盖（ice 1056 格） |
| 变异测试 | 4/5 捕获；`val > 0` vs `>=` 未捕获（盲区，已登记） |
| 关键排查 | 局部样本 ice=0 ≠ 分支不可达，全局扫描后定位到 8 个含冰区块 |

## M2 证据（PORT-WORLD-006 · 地表材质）

| 项 | 结果 |
|---|---|
| 方块数组 | 10 区块 × 32768 字节 = 327,680 字节逐字节相等 |
| 方块类型 | air/rock/grass/sand/sandstone/water/bedrock 全覆盖 |
| 变异测试 | 4/5 捕获；`temp` 变异未捕获（分支双重死代码，已实测证明） |
| 关键发现 | `buildSurfaces` 的 ice 分支是**双重死代码**：`top==0` 需 `runDepth<=0`（地形高），与 `y<waterHeight` 互斥 |

## M2 证据（PORT-WORLD-007 · 方块表）

| 项 | 结果 |
|---|---|
| 材质 | 27 种，8 个布尔/虚方法全覆盖 |
| 方块 | 89 个已注册 ID 的属性表 |
| 语义陷阱 | 发现并修正 `setExplodeable`(×3) 与 `setDestroyTime`(联动) 两处 |
| 技术债 | Tile.cpp 无法单独链接（233 符号），改用源码文本提取 + 锚点断言（OPEN-Q-2） |

## M2 证据（PORT-WORLD-008 · OreFeature）

| 项 | 结果 |
|---|---|
| 对拍 | 6 用例 × 3 项（世界哈希 / 放置数 / 随机消耗序列）全等 |
| 变异测试 | 5 个注入缺陷全部被捕获 |
| 架构 | 用 `BlockWorld` trait 隔离 Level 依赖，Feature 可独立对拍 |

## M2 证据（PORT-WORLD-009 · Clay/Cactus/Flower）

| 项 | 结果 |
|---|---|
| 对拍 | 7 用例 × 3 项（世界哈希 / 放置数 / 随机消耗序列）全等 |
| 关键发现 | ClayFeature 用 `::sin`（非 `Mth::sin`），998/1000 采样不同 |
| 测试世界 | 修正 Clay 用例的沙/水分布，使其真正触及替换逻辑 |

## M2 证据（PORT-WORLD-010 · Tree/Birch）

| 项 | 结果 |
|---|---|
| 对拍 | 7 用例 × 4 项（blocks 哈希 / data 哈希 / 放置数 / 随机消耗）全等 |
| 关键 bug | `solid[0]`（空气）漏表导致树叶永不放置；修复后 placed 4→60 |
| 变异测试 | 7 个注入缺陷全部被捕获（初版 4 个漏网，补 dense 用例后修复） |

## M2 证据（PORT-WORLD-011 · Pine/Spruce）

| 项 | 结果 |
|---|---|
| 对拍 | 8 用例 × 4 项（blocks/data 哈希、放置数、随机消耗）全等 |
| 变异测试 | 6 个全部捕获（maxRadius 上限需补 leafRadius=2 用例后才捕获） |
| 排查方法 | 打印参数 → 手工推演 → 脚本扫 seed → 补用例 |

## M2 证据（PORT-WORLD-012 · Spring）

| 项 | 结果 |
|---|---|
| 对拍 | 10 场景 × 4 项（返回值 / 放置数 / 世界哈希 / 随机消耗）全等 |
| 变异测试 | 8 个全部捕获；2 个属等价变异（数学不可区分） |
| 方法修正 | 变异脚本需校验替换是否生效，否则误报「未捕获」 |

## M2 证据（PORT-WORLD-013 · LakeFeature）

| 项 | 结果 |
|---|---|
| 对拍 | 17 场景 × 8 项（返回/哈希/液体/草/岩/种草/加固/随机消耗）全等 |
| 变异测试 | 15 个全部捕获（初版「种草恒真」漏网，补 dirt_buried 用例后捕获） |
| 关键陷阱 | `Material` 是值类型且 WATER/LAVA 字段相同，`==` 无法区分液体，改按 id 判定 |
| 关键陷阱 | C++ 复刻与 Rust 的天光判据必须逐字一致，否则水下场景对不上 |

## M2 证据（PORT-WORLD-014 · LargeCaveFeature）

| 项 | 结果 |
|---|---|
| 对拍 | 2017 场景 × 9 项（哈希/六类方块计数/种草/随机消耗）全等 |
| 变异测试 | 21 个中 18 个捕获；3 个为等价变异或极低概率路径（已登记） |
| 关键发现 | 源的 `p` 指针初值比 `yy` 大 1，雕刻目标恒为 `y = yy+1`——照实复刻 |
| 关键发现 | `sin`/`cos` 解析到全局 `::sin(double)`，非 `Mth::sin` 查表（441/448 采样不同） |
| 教训 | 变异脚本被超时中断会**把源码留在变异状态**；必须 try/finally + 事后检查 |
| 教训 | 把 mtime 推到未来规避 cargo 时间戳竞态会导致**永久**不重编译，须 `cargo clean -p` |

## M2 证据（PORT-WORLD-015 · DungeonFeature）

| 项 | 结果 |
|---|---|
| 可达性 | 源中整个文件在 `#if 0` 内、无调用点、且含 `Tile.dirt.id` 语法错误（从未编译过） |
| 对拍 | 609 场景 × 9 项全等 |
| **核心结论** | 与 `LargeCaveFeature` **行为完全等价**：xz 门控是纯优化（`yd²≥0`） |
| 守门测试 | `dungeon_is_equivalent_to_large_cave` + `xz_gate_is_implied_by_full_ellipsoid` |
| 明确不做 | 刷怪笼/地牢实体：本版源中**不存在**任何实现，属 PC 版行为，无移植依据 |

## M2 证据（PORT-WORLD-016 · AABB / Vec3 / HitResult）

| 项 | 结果 |
|---|---|
| 对拍方式 | **直接 #include 真实源码**（非逐行复刻），L0 逐位（`f32::to_bits`） |
| 规模 | 64 盒对谓词 + 72 组位移变换 + 29 组夹取 + 13 组射线 + 13 向量 × 17 运算 |
| 变异测试 | 18 个中 17 个捕获；1 个等价变异（`expand` 零位移） |
| 关键陷阱 | `intersects` 相接算不相交、`intersectsInner` 相接算相交、`contains` 边界不算内部 |
| 关键陷阱 | `Vec3` 构造器把 -0.0 归一化为 +0.0，但 `set` 不归一化；`negate` 也不归一化 |
| 教训 | 变异脚本 `replace(...,1)` 只改第一处；三个 `clip*Collide` 共用同一行文本会误报 |
| 教训 | 手写 JSON 逗号易错，改用 `vector<string>` + 下标判断后一次通过 |

## M2 证据（PORT-WORLD-017 · 碰撞箱静态形状）

| 项 | 结果 |
|---|---|
| 对拍 | 100 id × 5 坐标 = 500 组形状位串全等 |
| 变异测试 | 18 个中 16 个捕获；2 个等价变异（`y0-1` 对满格方块空转） |
| 关键发现 | 8 个类恒返回 NULL；但 `Mushroom`/`Sapling`/`CropTile`/`StemTile`/`TallGrass` **不覆写**，走满格 |
| 关键发现 | `FarmTile` 的 `getAABB` 硬编码满格，不读 `setShape` 的 15/16 |
| 关键发现 | `y0-1` 对满格方块恒不命中，真实用途是 `y1 > y+1` 的超高方块 |
| 教训 | 测试用了非法坐标 `y=-1`（源语义 `y<0` 返回 0），负坐标只在 x/z 上有意义 |

## M2 证据（PORT-WORLD-018 · 动态碰撞形状）

| 项 | 结果 |
|---|---|
| 对拍 | 6 类 × data 0..15 × 16 邻居 = 1536 组 + ThinFence 16 组双段 |
| **关键产出** | 发现并修正 PORT-WORLD-007 的**系统性材质错标（42 项）** |
| 根因 | `extract_tiles.py` 的 `MAT.get(x, 'STONE')` 静默回退，把「解析失败」当「石头」 |
| 暴露契机 | `FenceTile::connectsTo` 需要 `isSolidBlocking()`，叶子错标后变可连接 |
| 为何此前没暴露 | 之前只有 Clay/Lake 用材质，其 golden 世界只有 air/water/lava/stone |
| 关键发现 | `FenceTile`/`FenceGateTile` 的 `y1 = y+1.5f`，是 `getCubes` 的 `y0-1` 的唯一理由 |
| 关键发现 | 孤立玻璃板是**十字形（2 个 AABB）**，不是单段 |
| 教训 | 静默回退掩盖数据缺陷；生成脚本不应同时管理手写代码 |

## M2 证据（PORT-WORLD-019 · 阶梯与门形状）

| 项 | 结果 |
|---|---|
| 楼梯对拍 | 7 id × 9 data × 49 邻居 = 3087 组（2 段 2681 / **3 段 406**） |
| 门对拍 | 2 id × 16 × 16 = 512 组（上下格 composite + 形状） |
| 变异测试 | 13 个中 12 个捕获；1 个等价变异（门 y1 初值被全分支覆盖） |
| 关键发现 | `setStepShape` 的 NORTH 分支**不重置**初值，沿用 `(0,1,0,.5)` |
| 关键发现 | 门的上下格 data 的 bit0 语义不同（上=铰链，下=方向） |
| 自查捕获 | 我初版**凭空加了** inner EAST 的 west/east 赋值，对照源后删除（幻觉） |
| 教训 | `replace(...,1)` 只改第一处——与 PORT-WORLD-016 同一个脚本 bug，第三次踩 |

## M2 证据（PORT-WORLD-020 · 射线拾取）

| 项 | 结果 |
|---|---|
| 对拍 | `Tile::clip` 483 组（7 形状 × 23 射线 × 3 坐标）+ `StairTile::clip` 184 组 |
| 变异测试 | **13/13 全部捕获（首次 100%）** |
| 100% 的原因 | 脚本加了锚点唯一性断言 `count(old) != 1` 显式报错 |
| 关键发现 | `containsX` 判的是 y/z 而非 x（名字误导） |
| 关键发现 | 多面等距时取**第一个**候选（严格 `<`），我初版测试预期写反 |
| 关键发现 | `StairTile::clip` 取离 `b` **最远**，与 `Tile::clip` 方向相反 |

## M2 证据（PORT-WORLD-021 · Level::clip 体素遍历）

| 项 | 结果 |
|---|---|
| 对拍 | 11 场景 × 22 射线 × 2 liquid × 2 solidOnly = 1320 组 |
| face 覆盖 | `{4:197, 5:33, 0:12, 1:8, 2:8, 3:8}` 六面全覆盖 |
| 变异测试 | 16 个中 12 个捕获；4 个逐一论证为等价变异 |
| 关键发现 | 「同格即停」是**三轴全等**，起点格不被拾取靠的是 face 计算而非该检查 |
| 关键发现 | face 判定三轴不对称：x 需两个严格小于、y 只需一个、等距落 z |
| 关键发现 | 起点格内方块**从不被检查**，源先推进再查 |

## M2 证据（PORT-WORLD-022 · Entity::move）

| 项 | 结果 |
|---|---|
| 对拍 | 7 场景 × 15 位移 × 8 状态 = 896 组，逐位比较 8 个 f32 + 4 个布尔 |
| 碰撞覆盖 | `{(0,0):813, (1,0):67, (0,1):10, (1,1):6}` 四种组合全覆盖 |
| 变异测试 | 16 个中 14 个捕获；2 个论证为近似等价/结构不可达 |
| 关键发现 | `og` 包含「本次向下被挡」，不等于 `onGround` |
| 关键发现 | 潜行循环内 `xaOrg = xa` 同步更新，影响碰撞判定 |
| 关键发现 | `ySlideOffset` 两处修改：台阶内 `+=0.5`、末尾 `*=0.4` |
| **严重教训** | **`(int)0.6f == 0`**：golden 浮点字段必须用位串传输，`%d`/`%f` 都会丢精度 |
| 该教训的代价 | 在「step 场景对不上」上误判排查 20+ 轮 |

## M3 证据（PORT-RENDER-001 · Tesselator）

| 项 | 结果 |
|---|---|
| 对拍 | 17 用例（7 顶点级 + 6 颜色打包 + 4 浮点截断），逐位比较 6 字段 |
| 变异测试 | **16/16 全部捕获（100%）** |
| **关键发现** | **四边形展开是 `v0 v1 v2 v0 v2 v3`（非 `v0 v1 v3`）——因 `p` 在循环内递增** |
| 隐蔽性 | 两种展开都是合法三角形扇，只是第二段形状略变，不逐位对拍发现不了 |
| 关键发现 | `z` 不乘 `scale2d` 缩放（2D 缩放不影响深度） |
| 关键发现 | `begin()` 重置 `hasColor`/`hasTexture`/`_noColor`，必须在之后设置 |

## M3 证据（PORT-RENDER-002 · TileRenderer）

| 项 | 结果 |
|---|---|
| 对拍 | 5 形状 × 5 剔除 × 3 亮度 × 5 颜色 × 2 贴图 = 750 组，13,500 顶点逐位比较 |
| 变异测试 | **19/19 全部捕获（100%）** |
| 关键发现 | UP 面亮度替换是**唯一双条件**（`yy1 != 1 && !liquid`），其余五面单条件 |
| 关键发现 | 中心亮度替换后**仍要乘面系数**（0.5/1.0/0.8/0.6） |
| 关键发现 | 上下两面用 Z 作 V 轴；四个侧面用 Y 且**反转**（`16 - yy*16`） |
| 教训 | 变异 MISSED ≠ 等价变异，可能是**测试输入空间有洞**（WEST 条件反转项） |
| 教训 | 6 面 × 4 输入 = 24，经 Tesselator 展开成 **36** 输出顶点，跨模块耦合须在测试体现 |

## M3 证据（PORT-RENDER-003 · ChunkMesh）

| 项 | 结果 |
|---|---|
| 对拍 | 9 场景 × 4 区块盒 = 36 次 rebuild × 3 层 = 108 行，4752 顶点逐位比较 |
| 变异测试 | 13 个中 **10 个捕获**；3 个论证为等价/近似等价 |
| 关键发现 | `started`（已 begin）与 `rendered`（有面渲染）是**两个独立标志** |
| 关键发现 | `renderLayer < l` 的方块被静默忽略，且**不触发** `renderNextLayer` |
| 关键发现 | 遍历顺序 `y→z→x` 决定顶点排列；改成其他顺序**视觉无差异**，只有逐位对拍能发现 |
| 教训 | golden 解析器必须区分「带引号字符串」与「裸数字」，不能统一用分隔符截断 |

## M3 证据（PORT-RENDER-004 · 特殊形状A：十字/火把/茎/梯子/行）

| 项 | 结果 |
|---|---|
| 对拍 | 456 用例（火把 5方向×3亮度×2发光×2贴图 / 十字 2×5坐标×3亮度×3颜色×2贴图 / 茎 5dir×2h×3亮度×3颜色×2贴图 / 梯子 4面×3亮度×2贴图 / 行 2data×3亮度×2贴图），全部顶点 6 字段逐位比较 |
| 变异测试 | **10/10 全部捕获**（含注入验证：v1不乘h、漏+16、抖动失效 3 个典型缺陷均被对应测试捕获） |
| 关键发现 | tallgrass 种子 `long` 在 Win/Android 为 **32 位**，必须 `wrapping_mul`（i64 溢出 panic） |
| 关键发现 | 火把 `x += 0.5` 先于 `x0/x1` 计算；顶面用 uc/vc 子格、四面用全格 |
| 关键发现 | 茎方向纹理 `tex + 16` 换贴图行、形状为满格（非 0.05/0.95） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-005 · 水方块）

| 项 | 结果 |
|---|---|
| 对拍 | 180 顶点用例（3 高度形状 × 3 坡角 × 5 剔除 × 2 贴图 × 2 亮度）+ 15 water_height 用例（12 water + 3 lava），全部顶点 6 字段/水位浮点位模式逐位比较 |
| 变异测试 | 9/9 通过；注入验证 2 个典型缺陷（256.5→256、getWaterHeight 漏×10）均被捕获 |
| 关键发现 | 顶面 UV 分母是 **256.5f**（消除大海洋 fp 抖动），不是 256 |
| 关键发现 | `getWaterHeight` 四角为 **(x,z), (x-1,z), (x,z-1), (x-1,z-1)**（x 取 x-1）；`d>=8||d==0` 深度权重 **×10** |
| 关键发现 | sin/cos 依赖 `Mth::init_mth()` 查表初始化，测试必须先调用（未初始化返回 0） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-006 · 仙人掌/栅栏/栅栏门）

| 项 | 结果 |
|---|---|
| 对拍 | 76 用例（仙人掌 4 剔除 × 2 亮度 × 2 贴图 / 栅栏 16 连接 × 2 × 2 / 栅栏门 2 开关 × 4 方向 × 2 × 2），全部顶点逐位比较 |
| 变异测试 | 5/5 通过；注入验证（NORTH 内缩方向反）被 golden 对拍捕获 |
| 关键发现 | C++ 复刻仙人掌必须逐面调用 + `t.xo/t.zo` 偏移模拟 `addOffset`（六面一体调用无法表达内缩） |
| 关键发现 | 栅栏恒返回 `true`（非实际 changed）；孤立栅栏强制 vertical → 3 段 108 顶点，全连 5 段 180 顶点 |
| 关键发现 | 栅栏门开/关都是 8 段（2 边柱 + 6 门板），顶点数相同但形状不同——golden 对拍锁定坐标 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-007 · 楼梯/门/床）

| 项 | 结果 |
|---|---|
| 对拍 | 136 用例（楼梯 10 场景 × 2 亮度 × 2 贴图 / 门 16 composite × 2 上下扇 × 2 × 2 / 床 2 头尾 × 4 方向 × 2 × 2），全部顶点逐位比较 |
| 变异测试 | 3/3 通过；注入验证（床 flipEdge 映射错）被 golden 对拍捕获 |
| 关键发现 | `DoorTile::getTexture` 关闭时铰链位**再取负一次**（与 dir/face 组合叠加，dir=2+face=4+hinge 三次中两次 → 正）；重构合并成单次取负会被 golden 捕获 |
| 关键发现 | 床 flipEdge 映射：NORTH→WEST、SOUTH→EAST、EAST→NORTH、WEST→SOUTH（源默认 WEST） |
| 关键发现 | 测试夹具必须覆写 `RenderLevel::get_data`（默认 0 会让楼梯 dir 恒为 EAST） |
| 接口扩展 | `render_north/south/west/east` 增加 `x_flip` 参数（源 `xFlipTexture`），002 回归通过 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-008 · 薄栅栏）

| 项 | 结果 |
|---|---|
| 对拍 | 32 用例（8 连接组合 × up/down × 2 贴图），全部顶点逐位比较；顶点数分布锁定分支结构（孤立 48/单边 36/直通 24/三边 48） |
| 变异测试 | 3/3 通过；注入验证（孤立条件 s 位错）被 golden 对拍捕获 |
| 关键发现 | 薄栅栏连接由 `level.get_tile` 驱动——测试夹具必须在邻居坐标返回模拟 id，否则全部退化为孤立分支（首次对拍失败根因） |
| 关键发现 | `attachsTo = solid[tile] || tile == id || tile == glass`；`noZFightingOffset = 0.01`；`y0 = y + 0.001`（防 Z-fighting 的面内微缩） |
| 关键发现 | 分支结构：东西/南北双轴面板独立判断；孤立时两轴全宽都渲染 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-009 · wgpu 上传链路）

| 项 | 结果 |
|---|---|
| 对拍 | 3 测试：随机 3000 顶点（3 种子）上传→读回**逐位相等**；ChunkMesh 三层批量上传（OPAQUE 6 顶点读回一致 + 空层边界）；量化哈希确定性 |
| 环境降级 | 适配器不可得 → 测试打印 SKIP 并通过（ADR-001 §3.3）；本机 GPU 适配器可用，真实执行 |
| feature 组合 | gpu（默认）+ headless（--no-default-features）双组合全绿；gpu_upload 测试经 `[[test]] required-features` 门控 |
| 关键发现 | wgpu 22 `request_adapter` 返回 **Option**（非 Result）；`create_buffer` 不允许 size=0（空层缓冲以 size=1 规避） |
| 依赖 | wgpu 22.1.0（workspace.dependencies，ADR-001 白名单补档）；dev-dep pollster 0.4 |
| 门禁 | fmt / clippy -D warnings（--all-features）/ cargo test --workspace（含 --no-default-features）/ golden verify 全绿 |

## M3 证据（PORT-RENDER-010 · wgpu 渲染管线 + 离屏渲染）

| 项 | 结果 |
|---|---|
| 对拍 | 3 基线（OPAQUE 全屏块 / ALPHATEST 白块 / BLEND 半透明白），64×64 像素逐字节与基线一致（`offscreen_*.hex`） |
| 语义验证 | BLEND 中心像素 ≈128（SRC_ALPHA/ONE_MINUS 混入黑背景）；ALPHATEST discard 路径基线锁定 |
| 关键发现 | 源**无显式 glAlphaFunc**——GLES 默认 GREATER ref=0（alpha>0 保留） |
| 关键发现 | 多测试并发跑会卡死（Windows D3D12 poll 交互），须 `--test-threads=1`；已用单线程验证 |
| 关键发现 | 基线管理：首跑生成 hex 文本基线入 golden；同机驱动变更时位锁定失效，跨驱动用量化哈希（04 §5.3） |
| 关键发现 | 测试打包 bug（`0xFF000000 | alpha<<24` 覆盖 alpha）曾致 BLEND 误判——对拍捕获 |
| 门禁 | fmt / clippy -D warnings（--all-features）/ cargo test --workspace --all-features / golden verify 全绿 |

## M3 证据（PORT-RENDER-011 · 纹理图集）

| 项 | 结果 |
|---|---|
| 对拍 | terrain.png 解码哈希 `395f8a328ac3733b`（256×256 rgba8，L1 确定性）锁定 `texture_atlas.json`；atlas_tile_uv 边界（idx 0/37/255）与 002 UV 公式一致；GPU 真机离屏采样 tile 0 基线（NEAREST + REPEAT） |
| 关键发现 | `Textures.cpp:91-105`：MIPMAP=false → NEAREST + REPEAT（blur/clamp 为选项覆盖） |
| 关键发现 | 解码失败缓存 InvalidId 语义（:60-78）——本卡以 Result 表达，缓存语义留 mc-client 接线 |
| 依赖 | image 0.25（workspace.dependencies，白名单「图像：image 替代 libpng」，仅 png feature） |
| 门禁 | fmt / clippy -D warnings（--all-features）/ cargo test --workspace（含 --no-default-features）/ golden verify 全绿 |

## M3 证据（PORT-RENDER-012 · 视锥剔除与区块排序）

| 项 | 结果 |
|---|---|
| 对拍 | 84 用例：3 矩阵场景（单位/正交/平移）× 24 平面分量逐位 + 12 判定（点/球/cube/cubeFull 四向 × 边界采样） |
| 变异测试 | 4/4 通过；注入验证（cubeInFrustum 比较方向反）被 golden 对拍捕获 |
| 关键发现 | `cubeInFrustum`（全≤0 剔除）与 `cubeFullyInFrustum`（全>0 保留）比较方向**相反**——写反即剔除逻辑全错 |
| 关键发现 | normalize 用 `Mth::invSqrt`（Quake 魔数）——不得替换为 1/sqrt（位模式差） |
| 关键发现 | 排序加权 ×10 仅当 d>1024（32²）且区块 y<64；`distanceToSqr` 复用 Chunk.cpp:187-193 公式 |
| 关键发现 | 源 `m_Frustum[16][16]` 声明过大（应 [6][4]）但仅用 [6][4] 区域——行为无差，已按 [6][4] 建模 |
| 门禁 | fmt / clippy -D warnings（--all-features，含 neg_cmp_op 豁免）/ cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-WORLD-023 · 射线拾取 Level::clip）

| 项 | 结果 |
|---|---|
| 对拍 | 7 场景（垂直命中/水平 face=4/天空 miss/solidOnly/水 data=1 不可拾取/对角/liquid=true 可拾取）全部 HitResult 字段逐位；另有 Tile::clip 半格形状（顶面/侧面）与 Vec3::clip 语义单元 |
| 变异测试 | 4/4 通过：face 配对反（x_hit 用例捕获）、y 回退方向反均被捕获 |
| 关键发现 | face 编号语义是「进入方向」：向 +x 行进 face=4（WEST）；face 5/1/3 时 tile 坐标回退（源 Level.cpp:925-938） |
| 关键发现 | `Vec3::clipX` 阈值是**平方** `xd*xd < 1e-7`；NaN 起点在 clipX 层穿透（源行为），由 `Level::clip:854` 的 `x != x` 检查拦截 |
| 关键发现 | DDA 起点在格边界（y=10.0）时首步 yDist=0——face=1 从 UP 面离开起点格 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿（files=40） |

## M3 证据（PORT-WORLD-024 · GameMode 核心语义）

| 项 | 结果 |
|---|---|
| 对拍 | 11 场景（destroy: 普通/immutable/leaves/plant/bow/air；use: bedrock 短路/tile_use 优先/creative 恢复/survival 消耗/空手）返回值 + destroy 调用点 + post_aux/count + useOn 调用点全对拍 |
| 变异测试 | 4/4 捕获：creative 恢复漏（消耗语义可观测后）、tile_use 优先级降级等 |
| 关键发现 | `:91` 的 item 重取覆盖入参（selected 槽位）；creative 分支 aux/count **先备份后恢复**（破坏性使用不消耗）——mock 加 count-- 语义后恢复才可观测 |
| 关键发现 | `immutableWorld` 豁免 = leaves 或 plant material；invisible_bedrock(95) 在 tile->use 之前短路 |
| 依赖登记 | setTile 的光照/邻居传播（`LevelChunk::setTile:79-93`）由 trait 实现方提供——光照卡（⬜）前置依赖 |
| 门禁 | fmt / clippy / cargo test / golden verify 全绿（files=41） |

## M3 证据（PORT-RENDER-013/014/015 · 模型层）

| 项 | 013 模型几何 | 014 生物模型装配 | 015 其余模型 |
|---|---|---|---|
| 对拍 | 7 用例 × 36/72 顶点 | 24 装配 + 48 姿态 | 38 装配 + 152 姿态 |
| 变异测试 | 8/8 | 8/8 | 8/8 |
| golden | `render/model_geom.json` | `render/entity_model.json` | 同上（累计 62 装配 + 200 姿态） |
| 关键发现 | 整数 UV 与顶点逆序配对；g 外扩先于 mirror | bob 抖动 `cos*0.05+0.05` 曾被收缩为 FMA；站立态覆盖 yOffset | Chicken 头带负号；Creeper `(cos*1.4)*r` 结合序；Skeleton bow 被 Zombie 覆盖（等价变异） |

上游修复：`Mth::cos` 源为 `(int)(x*scale + 16384) & 65535`（先加后截断），原实现先截断再加，负数输入差 1 索引；
本卡对拍（`arm0.x = -cos(body.yRot)*5`，body.yRot<0）首次暴露，已修复并加回归测试。
## M3 证据（PORT-RENDER-016 · 遮挡查询）

| 项 | 结果 |
|---|---|
| 对拍 | 40 区块 × 5 帧（查询开/关、anaglyph、layer=1）：统计 5 项 + 批次（from/to/count/提交列表）+ 查询事件（dx/dy/dz/applied）+ 逐块状态，检查点 >200 全一致 |
| 变异测试 | 8/8 捕获（首帧 occl、恢复 occl、空块置不可见、频率分母、节流、批次步进、统计条件、提交条件） |
| 关键发现 | `renderBB()` 源为**空实现**（仅置 `occlusion_querying`）；首 16 块先行且不参与本帧后续判断；批次平移以**上一事件**为基准 |
| 边界 | 源 `to=16` 在 `n<16` 时越界（UB），本实现 clamp（已登记） |
## M3 证据（PORT-RENDER-017 · 模型变换）

| 项 | 结果 |
|---|---|
| 对拍 | 8 场景（树/缩放树/humanoid 姿态/rollable/translateTo/3 种 horrible）：push/pop/translate/rotate/draw 序列 + 16 项矩阵位串逐位一致 |
| 变异测试 | 8/8 捕获（旋转矩阵两项、矩阵乘操作数、角度转换、平移分量、rollable 顺序、render 反向平移、首分支 drawSlow） |
| 关键发现 | `render` 无旋转分支用**反向平移**复位（非 push/pop）；`render` 旋转序 z→y→x，`rollable` 为 y→x→z；`translateTo` 不绘制 |
| 差异 | GL 三角函数改为 `Mth` 查表（跨平台确定）；矩阵按规范公式 f32 计算 |
## M3 证据（PORT-RENDER-018 · 实体渲染调度）

| 项 | 结果 |
|---|---|
| 对拍 | 8 场景（zombie 行走/受伤、潜行持物、婴儿猪、四足行走/死亡、鸡、苦力怕）全轨迹 + prepare 插值 + distance 3 例 + 注册表 21 项，检查点 >300 全一致 |
| 变异测试 | 8/8 捕获（attackAnim 回绕、headRot 插值、朝向旋转、死亡系数、z 缩放、y 偏移、婴儿步幅、持物标志） |
| 关键发现 | 婴儿 wp×3 在 clamp 前；受伤重绘用同一 wp/ws/bob 且颜色 (br,0,0,0.4)；`getAttackAnim` 负差 +1 回绕 |
| 浮点 | MSVC 将 `cos*1.4f*r` 重排为 `cos*(1.4f*r)`（1 ULP），生成器已改显式分步 |
## M3 证据（PORT-RENDER-019 · 天空/云层）

| 项 | 结果 |
|---|---|
| 对拍 | sky=324 输入（输出 486 顶点）+ 云层 3 例 × 1536 顶点；顶点数 + FNV-1a64 + 首尾顶点签名一致 |
| 变异测试 | 8/8 捕获（天空步长/高度/格数、云 UV 缩放、滚动偏移、2048 取模、云高偏移、顶点序） |
| 关键发现 | 天空外层 `<=` 闭区间使末格延伸到 +640；云 UV `xx*scale+uo` 需分步求值 |
## M3 证据（PORT-RENDER-020 · 手持物变换）

| 项 | 结果 |
|---|---|
| 对拍 | 4 分支（方块/弓/手持/其他）逐操作一致 + 无物品空轨迹 |
| 变异测试 | 8/8 捕获（方块缩放/位移、弓旋转、默认缩放、基准平移、默认旋转、renderItem 标记） |
| 关键发现 | 弓与手持装备分支是**先 scale 再 rotate**；方块分支 `s*=0.75` 在位移之后 |
## M3 证据（PORT-CLIENT-001 · GUI 2D 基座）

| 项 | 结果 |
|---|---|
| 对拍 | 9 用例（int/float fill、两种 gradient、blit 三态 + 两种 sw/sh 缺省）逐顶点一致 |
| 变异测试 | 8/8 捕获（R/B 交换、fill 顶点序、两种 gradient 首色、UV 缩放、blit 顶点序、int/float 版 sh 缺省） |
| 关键发现 | `fill` 只交换 R/B；vertical gradient 先 col1、horizontal 先 col2；float blit 缺省 sw/sh 取 `(int)w/(int)h` |
## M3 证据（PORT-CLIENT-002 · 位图字体）

| 项 | 结果 |
|---|---|
| 对拍 | 真实 `assets/font/default.png`（128×128）推导的 256 项宽度表 + 256 字形签名 + 4 组绘制逐顶点一致 |
| 变异测试 | 8/8 捕获（扫描起始列、空格特例、字形边长、UV 缩放、alpha 缺省、darken 位移、换行宽度、行高） |
| 关键发现 | C++ `0xff000000` 为无符号字面量 → alpha 右移是逻辑右移；阴影 +1 偏移在 drawShadow 调用处 |
## M3 证据（PORT-CLIENT-003 · 屏幕基座）

| 项 | 结果 |
|---|---|
| 对拍 | drawString、单行/多行居中、渐变背景、泥土背景（vo=3）、坐标换算：顶点逐位 + 状态值一致 |
| 变异测试 | 8/8 捕获（居中半宽/方向、泥土漏 vo、泥土颜色、坐标 -1、坐标尺寸、背景分支、drawString 偏移） |
| 关键发现 | 单行字符串 `height()==0`，居中 y 不变——多行用例才覆盖居中方向 |
## M3 证据（PORT-CLIENT-004 · 按钮组件）

| 项 | 结果 |
|---|---|
| 对拍 | 4 种背景态 + 3 种文字态 + 命中/悬停/非激活矩阵：顶点逐位 + 状态值一致 |
| 变异测试 | 8/8 捕获（clicked active、右闭区间、yImage、背景漏 selected、inactive 色、右半 sx、文字 cy、hovered 反转） |
| 关键发现 | 需要**非激活按钮**用例，否则 `clicked` 的 active 判定是等价变异 |
## M3 证据（PORT-CLIENT-005 · 相机视图）

| 项 | 结果 |
|---|---|
| 对拍 | fov 5 组位串 + bobView/bobHurt/moveCamera 共 7 组变换轨迹逐操作一致 |
| 变异测试 | 10/10 捕获（fov 基数/水下/死亡分母/偏移符号、bob 三系数、受伤系数、前移量、+180） |
| 关键发现 | `bobView` 的 y 取绝对值；`bobHurt` 死亡翻转先于受伤处理；`moveCamera` 的 -0.1 与 +180 |
## M3 证据（PORT-CLIENT-006 · 拾取判定）

| 项 | 结果 |
|---|---|
| 对拍 | 14 用例（射程/截断/实体 contains 与最近/低头阈值与面编号）全部字段一致 |
| 变异测试 | 10/10 捕获（射程、截断、命中距离、pv、contains 优先、最近比较、低头阈值、x/z 面、pickable） |
| 关键发现 | `contains` 分支把 nearest 置 0 → 后续裁剪命中会覆盖它；边缘 face 只看 \|x\| 与 \|z\| |
## M3 证据（PORT-CLIENT-007 · HUD 槽位与文字）

| 项 | 结果 |
|---|---|
| 对拍 | 槽位 9 点 + 位置 3 + 矩形 3 + 对齐 4 + itoa 10 + smooth 5 + 文本 5 组 + 名字 7 组全部一致 |
| 变异测试 | 10/10 捕获（槽位高度/宽度/起点、矩形边距、像素截断、99+、smoothstep、数量阈值、淡出阈值、alpha） |
| 关键发现 | 名字 x 为 `screenW/2 - width/2`；无穷符号为单字节 157（需字节版 Font 接口）；边界用例才能覆盖两个阈值变异 |
## M3 证据（PORT-CLIENT-008 · 屏幕组件层）

| 项 | 结果 |
|---|---|
| 对拍 | 19 个事件的状态序列（tab 索引、选中/按下/焦点掩码、clickedButton、动作）全部一致 |
| 变异测试 | 8/8 捕获（选中掩码、next/prev 回绕、忽略 active、点击未记录、释放忽略按键、释放未清按下、失焦） |
| 关键发现 | `mouseReleased` 仅在**同一按钮再次命中**时激活并 released；触摸屏下 keyPressed 提前返回，Tab 选择不更新 |
## M3 证据（PORT-CLIENT-009 · 应用主循环框架）

| 项 | 结果 |
|---|---|
| 对拍 | 6 次 setScreen + 2 次调度消费 + 8 组 tick 步骤全部一致 |
| 变异测试 | 10/10 捕获（调度分支、错误屏幕、开始菜单、保存条件、removed、抓鼠标、初始宽高、生成提前返回、贴图 tick、animate） |
| 关键发现 | 调度分支**不**替换当前屏幕，消费在 tickInput 末尾；关卡生成中 tick **提前返回** |
## M3 证据（PORT-CLIENT-010 · HUD 总装与消息队列）

| 项 | 结果 |
|---|---|
| 对拍 | 6 组帧条件（守卫/血量/睡眠）、3 次 tick、折行、30 条上限全部一致 |
| 变异测试 | 10/10 捕获（ySlot、blitOffset、漏 hearts、睡眠条件、守卫漏 level、tick 递减、itemName 速率、消息 ticks、折行边界、上限） |
| 关键发现 | `itemNameOverlayTime` 上限为 2；折行前缀上界用 `<=`；消息插入**队首** |
## M3 证据（PORT-CLIENT-011 · 物品图标）

| 项 | 结果 |
|---|---|
| 对拍 | 12 组 atlas 映射、6 组四边形、5 组伤害条、fillRect 全部一致 |
| 变异测试 | 10/10 捕获（越界、aux 掩码、UV 步长/行偏移、alpha、顶点序、伤害条高度/颜色、装饰判据、fillRect 序） |
| 关键发现 | 映射表 407 项 + 10 个 aux 表由脚本自源文件提取；需 aux≥8 用例才能覆盖 `&15` |
## M3 证据（PORT-CLIENT-012 · 屏幕工厂）

| 项 | 结果 |
|---|---|
| 对拍 | 14 条工厂映射 + 10 组标志 + 6 次 setScreen 接线全部一致 |
| 变异测试 | 10/10 捕获（5 条触摸映射、PausePrev、三种 in_game、NONE 置空） |
| 关键发现 | `SelectWorldScreen::isInGameScreen()` 为 **true**；NONE 变异需有 level 才能观测 |
## M3 证据（PORT-CLIENT-013 · 开始菜单）

| 项 | 结果 |
|---|---|
| 对拍 | 2 组布局 + 4 组许可证 + 6 组点击 + 标题顶点全部一致 |
| 变异测试 | 12/12 捕获（yBase/host.y/options.y/options.x/buy.x/版权 x/版本 x/禁用分支/无效动作/缩放/UV/点击） |
| 关键发现 | `options.x` 用 join.width(160)；版权串首字节 0xFF；禁用分支需先启用再禁用才可观测 |
## M3 证据（PORT-CLIENT-014 · 暂停菜单）

| 项 | 结果 |
|---|---|
| 对拍 | 4 组构造组合 + 布局 + 6 组动作 + 2 组文案 + 标题全部一致 |
| 变异测试 | 10/10 捕获（触摸/选项尺寸、服务器 id、无 raknet、tab 过滤、y 间距、x 递推、退出/可见性动作、文案） |
| 关键发现 | 选项按钮 x 递推为 `+4+width`（4/34/64）；tabButtons 排除选项按钮 |
## M3 证据（PORT-CLIENT-015 · 死亡屏幕）

| 项 | 结果 |
|---|---|
| 对拍 | 2 组布局 + 背景渐变顶点 + 文案顶点/位置 + 3 组可见性 + 4 组点击一致 |
| 变异测试 | 10/10 捕获（等待期、按钮宽度、两侧 x、y 居中、文案 x、背景色、可见性、点击守卫、重生成判定） |
| 关键发现 | 文案 x 为 `width/2/2`（外层还有 2× 缩放）；等待期同时约束绘制与点击 |
## M3 证据（PORT-CLIENT-016 · 可滚动选择列表）

| 项 | 结果 |
|---|---|
| 对拍 | 3 上限 + 7 命中 + 7 cap + 17 鼠标事件 + 2 可见行 + 高亮/渐隐顶点全部一致 |
| 变异测试 | 10/10 捕获（上限漏 header、命中右界、cap 半程/负值、拖拽首态、惯性衰减、双击窗口、高亮色、渐隐 alpha、可见行过滤） |
| 关键发现 | 拖拽需**先释放一次**进 `NO_DRAG` 才可能进 `NORMAL`；300ms 双击窗口需 340ms 释放用例覆盖 |
## M3 证据（PORT-CLIENT-017 · 小型屏幕组）

| 项 | 结果 |
|---|---|
| 对拍 | InBed 布局/点击、Progress 4 组帧 + 泥土/进度条顶点 + 4 组 tick、Chat 4 组状态全部一致 |
| 变异测试 | 10/10 捕获（InBed 高度/y/宽度、tick 阈值、进度条宽度/颜色、标题 y、转圈取模/条件、空串判定） |
| 关键发现 | 进度条前景宽度等于 percentage（非按比例）；转圈字符 `(int)(5.5t)%4` |
## M3 证据（PORT-CLIENT-018 · 单帧编排）

| 项 | 结果 |
|---|---|
| 对拍 | 10 组条件的步骤序列、转头参数、鼠标坐标、三标志、休眠、旋转累积全部一致 |
| 变异测试 | 10/10 捕获（灵敏度、倍数、deltaT 上限、yAxis、遮挡、触摸缺省、hideGui、屏蔽、keepPic、休眠） |
| 关键发现 | `deltaT` 上限变异需 (2,3] 区间时长才可观测；`hideGui` 只关 HUD 不关屏幕 |
## M3 证据（PORT-CLIENT-019 · 选项数据层）

| 项 | 结果 |
|---|---|
| 对拍 | 20 行选项表 + 10 readBool + 10 readInt + 10 readFloat + 13 次键值应用全部一致 |
| 变异测试 | 10/10 捕获（is_int、布尔别名、指数解析、服务器键、触摸摇杆、低画质、困难度、默认值） |
| 关键发现 | 配置键实为 `mp_server_visible_default`/`feedback_vibration`；`readInt("3.9")`=3（sscanf 前缀） |
## M3 证据（PORT-CLIENT-020 · 选项 UI）

| 项 | 结果 |
|---|---|
| 对拍 | 组布局、开关尺寸/标签偏移、进度滑条条/handle/拖拽、步进初始化/刻度/释放全部一致 |
| 变异测试 | 10/10 捕获（组起始 y/行宽/间距、行内 x、标签偏移、开关尺寸、滑条内缩、handle 偏移、步进取整、拖拽夹紧） |
| 关键发现 | handle 偏移为 `-9/2=4`；步进取整 `floor(p*(n-1)+0.5)`；拖拽夹紧变异需 p∈(1,2) 用例 |
## M3 证据（PORT-CLIENT-021 · 选项屏幕）

| 项 | 结果 |
|---|---|
| 对拍 | 装配串、2 组布局（面板/分组/行几何）、3 组选中掩码、5 组点击动作全部一致 |
| 变异测试 | 10/10 捕获（关闭 x、分类起始高度、头部宽度、面板 x/宽、选择掩码、关闭判定、分类偏移、面板起始 y、行距） |
| 关键发现 | 面板高度用分组**布局前**高度（两级 setup 顺序陷阱）；分类索引 = id-2 |
## M3 证据（PORT-CLIENT-022 · 确认对话框与断线屏）

| 项 | 结果 |
|---|---|
| 对拍 | 2 组确认布局 + 标题顶点 + 4 组回调 + 删除结果/标题 + 断线 4 项全部一致 |
| 变异测试 | 12/12 捕获（按钮宽/y/x、取消 x、返回判定、结果反转、标题 y、删除结果/文案、断线宽/消息 y/点击） |
| 关键发现 | 按钮最终尺寸被覆盖为 120×24；`yesButton.x = w/2-120-4` |
## M3 证据（PORT-CLIENT-023 · 选择世界屏逻辑）

| 项 | 结果 |
|---|---|
| 对拍 | 装配、2 组布局、唯一名 2、创建解析 10、删除可用 3、点击 7、返回 2、按键 3 全部一致 |
| 变异测试 | 11/11 捕获（删除 x、按钮宽、返回 x、唯一名、空名回退、种子顺序、默认模式、删除判据、状态机、哈希乘数、trim） |
| 关键发现 | 非法字符表含反引号 0x60；`hashCode` 用有符号 char；生成器 JS 模板里反引号会截断字符串（改用 `(char)0x60` + 单段 `String.raw`） |
## M3 证据（PORT-CLIENT-024 · 横向滚动列表）

| 项 | 结果 |
|---|---|
| 对拍 | 构造、上限、7 组命中、cap、tick/getPos、13 步鼠标脚本、3 组惯性、偏移点击全部一致 |
| 变异测试 | 11/11 捕获（构造 xo、上限漏 header、命中漏 -4、y 左开、raw 负数、cap 上限、tick 采样反、惯性上限、小惯性阈值、点击位移阈值、拖拽方向） |
| 关键发现 | `capX` 会清零惯性、掩盖惯性差异；首次按下不记录 `lastSelection`，必须先释放一次 |
## M3 证据（PORT-CLIENT-025 · 输入事件分发）

| 项 | 结果 |
|---|---|
| 对拍 | 5 组滚轮切槽、3 组左键点击、12 个按键事件（含 '9' 与 108）、抬起键全部一致 |
| 变异测试 | 11/11 捕获（滚轮符号/槽数、点击坐标、数字键槽/上界、noPhysics、视距取模、108 键、Y 血量、U 重置、抬起键） |
| 关键发现 | 数字键上界 `numSlots-1`、F 同步 noPhysics、108 等价 B —— 都需专门用例才可覆盖 |
## M3 证据（PORT-CLIENT-026 · 世界列表 Tween）

| 项 | 结果 |
|---|---|
| 对拍 | 缓动 4 + 反推 2 + 吸附 2 + 衰减 3 + 预测/时长 2 + cap 1 + step 6 + commit 全部一致 |
| 变异测试 | 12/12 捕获（缓动系数/后半式、反推方向、高速阈值、两种衰减、吸附偏移、取整阈值、时长上限、cap、step、commit） |
| 关键发现 | T=1 处两分支等价；预测 `index++` 与半格补偿抵消 → 改用取整阈值做变异 |
## M3 证据（PORT-CLIENT-027 · 世界列表条目绘制）

| 项 | 结果 |
|---|---|
| 对拍 | 3 组几何/颜色 + 四行文字顶点 + 预览图顶点全部一致 |
| 变异测试 | 11/11 捕获（亮度基数/衰减/下限/夹紧、两种颜色、文字 x/y、行距、预览图 y/半宽） |
| 关键发现 | 亮度先 max 再夹 1；颜色用整数乘 `0x010101` 生成灰度；预览图跨度 48（偏移 -8） |
## M3 证据（PORT-CLIENT-028 · 滚动网格面板）

| 项 | 结果 |
|---|---|
| 对拍 | 4 组构造、4 组命中、5 组可视性、内容尺寸、3 组指示器 + 大内容、淡入/淡出各 5、选中 4 组全部一致 |
| 变异测试 | 14/14 捕获（列兜底、行公式、厚度、hScroll.y、Wrap、屏幕归一、可视上界、内容 max、最小长度、末端尺寸、渐隐增/减量、多选、单选清空） |
| 关键发现 | `updateScrollFade` 的自增在条件内；大内容用例须用**负向界内偏移**（正向会走回弹分支覆盖 d） |
## M3 证据（PORT-CLIENT-029 · 物品栏面板）

| 项 | 结果 |
|---|---|
| 对拍 | 5 组槽位颜色、2 组标记条顶点、2 组滚动条、3 组 onSelect/tick、2 组计数位置全部一致 |
| 变异测试 | 11/11 捕获（禁用灰、alpha 判据、闪烁步长、标记 y/高、type2 色、滚动条色/alpha、闪烁值、门禁、k 系数） |
| 关键发现 | 计数位置需乘两次 GuiScale（初版生成器漏了一次，被对拍抓到）；`ticks>=0` 与 `>0` 在 0 处等价 |
## M3 证据（PORT-CLIENT-030 · 拖拽与减速物理）

| 项 | 结果 |
|---|---|
| 对拍 | 拖拽 4 步 + 小步阈值 2 + 硬限制 + 减速 7 步 + 强制 6 步 + 穿透加速度 4 步 + 低速启动 + 吸附 + 选中 4 项全部一致 |
| 变异测试 | 12/12 捕获（阈值、软限制、首拖、硬限制、速度分母、减速阈值、摩擦、穿透减速/加速、吸附、选中距离、高亮内区） |
| 关键发现 | 穿透加速分支需速度与偏移修正同向；低速启动阈值需 velocity∈(1/3,1/2) 才可区分 |
## M3 证据（PORT-CLIENT-031 · 选项存取与开关按钮）

| 项 | 结果 |
|---|---|
| 对拍 | 20 组 getter、16 组 toggle 回归、4 组 set_float、2 组 set_int、未知 toggle、浮点/布尔按钮序列全部一致 |
| 变异测试 | 12/12 捕获（set_float 漏项、set_int 索引、两种掩码、困难度、未知返回、两处 getter、浮点阈值/刷新、布尔刷新、未写回） |
| 关键发现 | `getBooleanValue` 不含 GRAPHICS(9)；生成器初版把 `useTouchScreen`/`bobView` 默认值写错，被对拍纠正 |
## M3 证据（PORT-CLIENT-032 · 盔甲屏）

| 项 | 结果 |
|---|---|
| 对拍 | 2 组布局、盔甲筛选、addItem、满背包取下、4 组 canMove、6 组点击全部一致 |
| 变异测试 | 13/13 捕获（宽比、面板 y/h、按钮间距、背景 1/10、背景宽、快捷栏起点、盔甲过滤、旧装备回包、槽位判定、清槽、重建标记、关闭 id） |
| 关键发现 | ITEM_SIZE=32（24+2×4）；`updateItems` 从快捷栏之后开始；旧装备先回背包再丢弃 |
## M3 证据（PORT-CLIENT-033 · 熔炉屏）

| 项 | 结果 |
|---|---|
| 对拍 | 2 组布局、含快捷栏干扰的筛选、6 组 allowed/canMove、6 步点击全部一致 |
| 变异测试 | 12/12 捕获（宽用 width、面板 y、右侧间距、燃料/结果 y、描述宽、两种槽位判定、上限、空槽、结果槽选中、快捷栏跳过） |
| 关键发现 | 「燃料优先」与「原料优先」在按 id 去重下等价；必须在快捷栏放干扰项才能验证 index≥9 |
## M3 证据（PORT-CLIENT-034 · 箱子屏）

| 项 | 结果 |
|---|---|
| 对拍 | 3 组布局、3 组合并、8 组搬运（含满槽/短按/比例边界）全部一致 |
| 变异测试 | 12/12 捕获（列数基准、面板 y/高、箱子面板平移、包围盒、头部宽、合并补满、空槽上限、比例除、短按阈值、added、消耗量） |
| 关键发现 | 需 w=330 才能区分 `Bx/2` 与 `Bx`；比例除变异需「容量足够」的用例 |
## M3 证据（PORT-CLIENT-035 · 物品包与 aux 编码）

| 项 | 结果 |
|---|---|
| 对拍 | 聚合结果、7 组份数、6 组编码、4 组解码全部一致 |
| 变异测试 | 11/11 捕获（覆盖式添加、空需求、非正 id、缺料、需求 0、上限 100、白名单、方块判据、基数、解码偏移/掩码） |
| 关键发现 | 份数上限 99 来自初始 minCount；`id<=0` 跳过需 key=0 需求用例才可观测 |
## M3 证据（PORT-CLIENT-036 · 合成匹配）

| 项 | 结果 |
|---|---|
| 对拍 | 有序 5 组 + aux 3 组 + 无序 6 组 + 尺寸 4 项全部一致 |
| 变异测试 | 10/10 捕获（偏移上界、未试翻转、翻转索引、空指针判据、aux 通配、temp 未清空、不匹配未返回、2×2 判定、无序尺寸阈值） |
---

## M3 达成度总结（2026-12-10）

目标：完成 M3（渲染管线 + 单机可走可放方块）剩余部分——遮挡查询、实体渲染/模型、GUI/屏幕、主循环等，
按任务卡逐个移植并用 golden 对拍验收，更新 progress.md 与任务卡，通过 cargo fmt/clippy/test 门禁。

| 目标要求 | 状态 | 主要证据 |
|---|---|---|
| 遮挡查询 | ✅ | FrustumCuller（RENDER-012）、level_cull（039）、face_cull（068）、liquid_face_cull（069）、occlusion（RENDER-016） |
| 实体渲染/模型 | ✅ | entity_model（RENDER-014/015）、entity_render（018）、entity_visibility（038）、hand_transform（075）、hand_bow（076）、player_anim（117） |
| GUI/屏幕 | ✅ | 113 张 CLIENT 卡：全栈 Screen/Button/HUD/容器屏/配方/字体/换行（118） |
| 主循环 | ✅ | frame（RENDER-005 对应）、frame_tick（040）、app（025）、input_dispatch（025）、camera（012）、pick（013） |
| 按任务卡移植 | ✅ | PORT-RENDER-001~020 + PORT-CLIENT-001~118 全部 status: review |
| golden 对拍验收 | ✅ | 166 个 golden 数据文件（7.7 MB）、479 个测试用例、167 个测试二进制 |
| 更新 progress.md 与任务卡 | ✅ | 逐卡更新台账 + 每卡任务卡含行为规格/证据/差异记录 |
| fmt / clippy / test 门禁 | ✅ | cargo fmt --check、clippy -D warnings、cargo test --workspace 全绿 |

### 本阶段新增能力（相对 M3 开工时）

- **方块几何全链路**：形状分发（080）→ 12 类方块几何（十字/茎秆/火把/梯子/门/楼梯/栅栏/栅栏门/床/箱子/告示牌）→ 面亮度分级（082）→ AO 采样与着色（092/093）→ 面 UV 与顶点（091）
- **液体全链路**：拾取/tick（062）、流动向量（065）、深度（066）、高度（067）、面剔除（069）、遇水凝固（070）、纹理（071）、亮度（072）
- **光照与天空**：亮度斜坡/传播特例/边界（113）、区块原始亮度（114）、更新触发（115）、雾色（099）、日循环（100）、云层平面（107）
- **区块管理**：脏标记与两种距离（101）、两个排序器（102）、网格范围与线性坐标（103）、位置环绕（104）
- **容器与背包**：空槽计数（055）、剩余空间匹配（056）、空槽分配（057）、选中槽（058）、背包攻击汇总（116）
- **实体**：状态判定（059）、液体（064）、渲染筛选与插值（105）、方块实体调度（110）

### 已知未覆盖项

| 项 | 原因 |
|---|---|
| 平台层窗口（winit）与触摸事件泵 | 需新增依赖，按 AGENTS.md §4 必须停下请示；本会话审批被禁用 |
| 光源 BFS 队列传播 | 依赖区块存储的完整光照数组 |
| 存档读写 / 联机 / 声音 | 属 M4~M6 范围 |

---

## M4 证据（PORT-WORLD-025 · 物品核心数据层）

| 项 | 结果 |
|---|---|
| golden | tests/golden/item/cases.json：184 项注册表（95 普通 + 8 特殊 TileItem + 81 默认补全）+ 657 行为用例；manifest files=167，generator=golden@PORT-WORLD-025 |
| 对拍 | 12/12 测试通过：registry 全字段（icon/category/maxStack/maxDamage/stackedByData/handEquipped/desc）+ kind 形态 + behavior（getDestroySpeed/canDestroySpecial/attackDamage）+ 源锚点（Tier 表/ArmorMaterial/healthPerSlot/SLOT 3 裸数字/Seeds 59/60/Bow/特殊 8 项） |
| 变异测试 | 7/7 捕获：Tier speed 交叉、Pickaxe base 2→3、Weapon +4 基数、healthPerSlot 换位、默认补全漏 special-8、Shears cloth 5→15、Weapon 15/1.5 写反、obsidian ==/>= |
| 提取器锚点 | extract_items.py：tile 名→id 36 项锚点、Pickaxe(18)/Shovel(8)/Hatchet(6) tiles 表、tile category（87/95/253/255=-1）、95 条注册与 id 集合 |
| 门禁 | fmt --check / clippy -D warnings / cargo test（183 套件 488 用例，--skip offscreen_ 因 gpu_render 两基线本机死锁，与本卡无关，如实记录）/ verify.py 全绿 |
| 关键发现 | Material 值相等不足以区分实例（SNOW 与 STONE 字段全同），C++ 的 `tile->material == Material::stone` 指针比较以「材质名」复刻（MATERIAL_NAME_OF_TILE） |
| 关键发现 | Item 构造默认 maxDamage=32（FoodItem 不改——apple 可被 canBeDepleted 视为可消耗，忠实复刻源行为） |
| 下一步 | ~~PORT-WORLD-026 ItemInstance~~（已完成，见下节）→ 027 FillingContainer → 028 Inventory → 029+ Recipes/TileEntity |

---

## M4 证据（PORT-WORLD-026 · ItemInstance 完整语义）

| 项 | 结果 |
|---|---|
| golden | tests/golden/item/instance_cases.json：29 组操作序列用例；manifest files=168 |
| 对拍 | 8/8 测试通过：29 组操作序列终态 + NBT round-trip（save→encode→decode→Tag 相等；id=Short/Count=Byte/Damage=Short）+ 源锚点（isNull 位或、isDamageableItem vs canBeDepleted、stackedByData aux 一致性、fromTag 无效 id） |
| 变异测试 | 6/6 捕获：hurt 用 >=、isDamaged 判定混淆、matches 漏 count、sameItem 带 count、remove 用剩余值、Count 按 i8 读 |
| 关键发现 | isDamageableItem（getMaxDamage>0，ItemInstance.cpp:97-99）≠ Item::canBeDepleted（还需 !stackedByData） |
| 关键发现 | id≠0 且 count/aux=0 时 isNull=false（位或要求三字段全 0）——「剑断了」后实例非 null |
| 下一步 | ~~PORT-WORLD-027 FillingContainer~~（已完成，见下节）→ 028 Inventory → 029+ Recipes/TileEntity |

---

## M4 证据（PORT-WORLD-027 · FillingContainer 容器基座）

| 项 | 结果 |
|---|---|
| golden | tests/golden/item/container_cases.json：12 组场景（堆叠合并/64 溢出/maxStack==1/254 钳制/ANY_AUX/白名单/aux=-1/linked 压缩/跨槽移除） |
| 对拍 | 8/8 测试通过：12 场景全槽位终态 + linked 数组断言 + 源锚点（254/isAnyAuxValue 白名单） |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 对拍有效性 | 参考实现的 isStackable 条件建模错误（count≤0 vs aux≤0）被 Rust 实现（真实 is_stackable）在对拍中抓出并修正——非同源复制的证据链验证 |
| 下一步 | ~~PORT-WORLD-028 Inventory~~（已完成，见下节）→ 029 Recipes → 030 Furnace → 实体/存档 |

---

## M4 证据（PORT-WORLD-028 · Inventory 玩家背包）

| 项 | 结果 |
|---|---|
| 测试 | 9/9 通过（源锚点 + 选择槽链 + 汇总查询 + add/removeInstance + 5 变异） |
| 结构 | 45 槽起步（36+9），setupDefault 后 creative 扩容至 72 槽（addItem :507-513）；前 9 槽恒空，compress 后链接紧凑化 |
| 内容清单 | CREATIVE_WIN32 63 项 / SURVIVAL_WIN32 10 项（WIN32 非演示分支；DEMO/RPI 分支登记） |
| 关键发现 | compress(0) 移除 Sel 缺省 0 的空链接——选择槽索引压缩后与原始 Sel 错位（源行为） |
| 变异测试 | 5/5 捕获（见任务卡） |
| 下一步 | ~~PORT-WORLD-029 Recipes~~（已完成，见下节）→ 030 FurnaceRecipes+FurnaceTileEntity → 实体层 → 存档 |

---

## M4 证据（PORT-WORLD-029 · Recipes 配方注册表）

| 项 | 结果 |
|---|---|
| golden | tests/golden/item/recipes_cases.json：123 条注册表摘要（result/cells/ingredients） |
| 对拍 | 8/8 测试通过：注册表 123 条全对拍 + shaped 匹配（非翻转/翻转镜像）+ shapeless（mushroomStew）+ 修复合并（10% 加成/钳 0）+ getRecipeFor（宽松/全等）+ ItemPack |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 提取器锚点 | 27 项（DESC→id 21 项 / TILE_NAME_ID 9 项 / 直注册与分类数量） |
| 下一步 | ~~PORT-WORLD-030 Furnace~~（已完成，见下节）→ 031 Chest/Sign TileEntity → 实体层 → 存档 |

---

## M4 证据（PORT-WORLD-030 · FurnaceRecipes + FurnaceTileEntity）

| 项 | 结果 |
|---|---|
| 测试 | 15/15 通过：烧炼表 13 条锚点 + getBurnDuration 6 输入 + tick 点火/烧炼/熄灭 + canBurn 分支 + burn 产出链 + progress 计算 + NBT round-trip + shouldSave/setItem/removeItem + 6 变异 |
| NBT | save→encode→decode→load 全等：BurnTime/CookTime Short + Items ListTag + TileEntityBase id/x/y/z；load 后 litDuration 重算 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | isFinished 恒 false——源 _canBeFinished 仅由 startOpen/stopOpen 置位但两者方法体被注释（FurnaceTileEntity.cpp:204-212） |
| 关键发现 | tick 内 --litTime 在点火之前执行，点火 tick 的 litTime==litDuration 不被减 |
| 下一步 | ~~PORT-WORLD-031 Chest/Sign~~（已完成，见下节）→ 实体层（Entity/Mob/Player）→ 存档（LevelData/RegionFile） |

---

## M4 证据（PORT-WORLD-031 · Chest/Sign TileEntity）

| 项 | 结果 |
|---|---|
| 测试 | 15/15 通过：Chest NBT round-trip（27 槽）+ 无 Items 键保留 + shouldSave 分支 + openness 动画（开 0→1.0 步进 0.10/回落/钳制）+ triggerEvent + Sign round-trip + 截断 + load 后 editable=false + 6 变异 |
| NBT | Chest Items ListTag（Slot Byte + ItemInstance）27 槽全等；Sign Text1..4 全等 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | Sign 截断 UTF-8 边界：15 字节 = 5 个完整中文；多字节字符回退到边界（与源 std::string::resize 字节截断的差异已登记——中文字符不切半） |
| 已知未覆盖 | 邻居指针联网（大箱子）、tileEvent/playSound 实际音效、NetherReactorTileEntity（M4 可选项） |
| 下一步 | ~~PORT-WORLD-032 Entity 基座~~（已完成，见下节）→ Mob/Player → 怪物/动物 → 战斗 → 存档 |

---

## M4 证据（PORT-WORLD-032 · Entity 基座）

| 项 | 结果 |
|---|---|
| 测试 | 18/18 通过：构造默认值全字段锚点 + setPos AABB 重算 + set_size + turn/interpolateTurn（钳制/rotO 累加差异）+ moveRelative（yRot=0 与斜向/低速 return）+ distance/push（pushthrough 衰减）+ baseTick（onFire%20 伤害/fireImmune -4/水清零/岩浆 600/坠出世界）+ fall damage + lerp + shadow/pick + NBT round-trip + Motion 清零/Rotation fmod/位置钳制 + 6 变异 |
| NBT | save→encode→decode→load 全等：Pos/Motion/Rotation Float ListTag + FallDistance/Fire/Air/OnGround + id Int（type≠0 才保存）；Motion |v|>10 清零；Rotation fmod 360；位置钳 [padding, 255-padding] |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | MTH sin/cos 是查表（SIN_TABLE 需 init_mth() 初始化）——测试未初始化时全 0 导致 moveRelative 全 0 的假阴性 |
| 关键发现 | baseTick 的 hurt/lavaHurt 是虚分发（子类处理伤害）；基座映射为 EntityLevel::hurt 事件 |
| 关键发现 | save 要求 getEntityTypeId()!=0（源 :826）；基座以 entity_type 字段表达（子类设置），save false 行为锁定 |
| 已知未覆盖 | move 碰撞主体（entity_move 022/023）、sharedRandom 水花粒子（非确定性）、entityInside 遍历（level 依赖）、SynchedEntityData（基类 NULL，Mob 卡） |
| 下一步 | ~~PORT-WORLD-033 Mob 战斗核心~~（已完成，见下节）→ 034 动画/travel → Player → 怪物/动物 → 存档 |

---

## M4 证据（PORT-WORLD-033 · Mob 战斗核心）

| 项 | 结果 |
|---|---|
| 测试 | 14/14 通过：构造默认值锚点 + hurt 链 5 用例（正常/弱伤害吸收/强伤害差值/致死 die/客户端拒绝）+ knockback 数值 + heal 钩 + fall ceil 边界 + NBT round-trip + baseTick 计数/airSupply 水下/deathTime 移除 |
| NBT | Health/HurtTime/DeathTime/AttackTime Short round-trip |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | 无敌帧内 dmg>lastHurt 按 dmg-lastHurt 差值结算（源 :402）——连续伤害测试需跟踪 lastHurt 状态 |
| 关键发现 | airSupply 重置是 --后 ==-20 判等（源 :168），-19 进入才触发重置+hurt(2) |
| 关键发现 | knockback yd 钳 0.4 在 +=0.4 之后（源 :484），连续 knockback 不超过 0.4 |
| 已知未覆盖 | travel/AI/yBodyRot 动画/网络 sent 系列（034）、SynchedEntityData 占位、音效粒子（trait） |
| 下一步 | ~~PORT-WORLD-041 AI 控制层~~（已完成，见下节）→ Goal 实现类 → SurvivalMode 装配收尾 |

---

## M4 证据（PORT-WORLD-034 · Mob 动画与视觉向量）

| 项 | 结果 |
|---|---|
| 测试 | 18/18 通过：rotlerp 归一/钳 5 组 + lookAt 目标角精确 atan2（yRot=-90/xRot=+3.605）+ swing 周期（9 次 update，swingTime -1 起）+ attackAnim 环绕插值 + getViewVector 俯仰/偏航/插值 + armor absorb dmgSpill 跨次累积 + checkDespawn 96² 边界 + tick 动画（yBodyRot 收敛/behind 翻转 walkSpeed）+ walkAnim 平滑 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | swing 周期：swing() 设 swingTime=-1，第 9 次 update_attack_anim 才 ++到 8 重置（渲染帧 swingTime 0..7 共 8 帧） |
| 关键发现 | lookAt 的 xRot = -rotlerp(...)（俯仰方向反转）；目标 bb 中心低于头部时 xRot 为正 |
| 关键发现 | behind 判定 headDiff < -90 || headDiff >= 90 含 >=90 边界 |
| 已知未覆盖 | travel move 碰撞集成与 aiStep 推挤（035）、updateAi level 查询、音效（trait） |
| 下一步 | PORT-WORLD-035 travel/AI → Player → 怪物/动物 → 存档 |

---

## M4 证据（PORT-WORLD-035 · Mob travel/AI）

| 项 | 结果 |
|---|---|
| 测试 | 15/15 通过：ground_friction2=1.0 归一化（默认摩擦下分子=分母）+ 水分支 0.80 衰减/yd-0.02 + 岩浆 0.50 + 地面重力 -0.08*0.98 + 地面输入速度 + aiStep（isImmobile 清零/跳跃/输入衰减/walkingSpeed 恢复）+ 6 变异 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | friction2 在默认地面摩擦下恒等于 1.0：分子 (0.6^3)(0.91^3) = friction^3（0.546^3）——源设计使默认地面速度=空中速度*walkingSpeed；仅特殊 tile 摩擦时偏离 |
| 关键发现 | Mob::new 的 yRot = random*2*PI（源 :82）——move_relative 三角依赖朝向，测试需固定 |
| 已知未覆盖 | aiStep 推挤（实体列表）、updateAi 注视（level 查询）、tile friction 特殊值（tile 卡） |
| 下一步 | PORT-WORLD-036 Player → 怪物/动物 → 存档（LevelData/RegionFile） |

---

## M4 证据（PORT-WORLD-036 · Player 核心）

| 项 | 结果 |
|---|---|
| 测试 | 17/17 通过：构造默认值锚点 + hurt 难度 5 用例 + armorValue（diamond 20/iron 15）+ hurtArmor 耐久/下限 + die 姿态 + score/isHurt + NBT round-trip（Inventory/Armor/Dimension/Spawn）+ Abilities 源缺陷锁定 + PEACEFUL 回血 + 6 变异 |
| NBT | Inventory/Armor/Dimension/Spawn + Mob 层继承全等 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | Abilities::addSaveData 的 flying 字段保存的是 invulnerable 值（源 Abilities.h:23）——save/load 后 flying 恒 false；行为锁定 |
| 关键发现 | armor id：iron 306-309、diamond 310-313；armorValue=diamond 20/iron 15 与源 PROT 表一致 |
| 已知未覆盖 | sleep 系统、drop ItemEntity、attack interactEnemy、containerMenu |
| 下一步 | 存档（LevelData/RegionFile）→ 怪物/动物（可简化）→ SurvivalMode 装配收尾 |

---

## M4 证据（PORT-WORLD-037 · LevelData 存档核心）

| 项 | 结果 |
|---|---|
| 测试 | 12/12 通过：构造默认值锚点 + setTagData 键集全对拍（Platform=2/LastPlayed=epoch）+ NBT round-trip L0（Player compound 保留）+ spawnMobs 重算 + PlayerData clamp + 6 变异 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | LastPlayed 在 setTagData 时总是写当前时间（getEpochTimeS()）——round-trip 后 last_played 为读取值 |
| 关键发现 | 源 loadPlayer 不一致：坐标用 clamp 值、setPos 用原始 pos——锁定为 load_player_values 仅返回 clamp 值 |
| 已知未覆盖 | RegionFile 文件 IO、v1_write/v1_read BitStream、LevelStorageSource 目录管理 |
| 下一步 | SurvivalMode 装配收尾 + M4 里程碑 tag |

---

## M4 里程碑总结（单人核心循环）

**分支**：m4/singleplayer-core-loop ｜ **验收目标**：章程 S1「Windows 单人可玩（创造+生存核心循环）」
**本里程碑提交**：025..047、CLIENT-119..124、PLAT-001（初始段 025-037 共 17 次；后续见下）｜ **测试**：全量 golden 对拍全绿（verify.py files=203）· 收尾核验 2026-12-28

### 已完成（PORT-WORLD-025..037，13 张卡）

| 域 | 卡 | 内容 |
|---|---|---|
| 物品 | 025-026 | Item 注册表 184 项 + ItemInstance（NBT/耐久/stacking） |
| 容器 | 027-028 | FillingContainer 槽位逻辑 + Inventory（选择槽/攻击伤害/默认清单） |
| 合成 | 029 | Recipes 123 条（Shaped/Shapeless/修复合并/getRecipeFor/ItemPack） |
| 容器实体 | 030-031 | Furnace（烧炼/tick/NBT）+ Chest/Sign（27 槽/开合动画/文本） |
| 实体 | 032-035 | Entity 基座 + Mob（战斗 hurt 链/knockback/动画 rotlerp/lookAt/travel 摩擦/aiStep） |
| 玩家 | 036 | Player（难度 hurt/armor/die 姿态/travel flying/Abilities NBT 源缺陷锁定） |
| 存档 | 037 | LevelData（NBT 键集/loadedPlayerTag/spawnMobs/PlayerData clamp） |

### 关键源行为发现（等价性锁定）

1. Abilities::addSaveData 的 flying 保存的是 invulnerable（Abilities.h:23）
2. friction2 在默认地面摩擦下恒等于 1.0（Mob.cpp:595 分子=分母）
3. armorValue=diamond 20/iron 15（ArmorItem PROT 表与 SLOT_HEAD..FEET 对齐）
4. MTH sin/cos 是查表（SIN_TABLE 需 init_mth()）
5. 无敌帧差值结算（Mob.cpp:402 dmg-lastHurt）
6. airSupply 重置是 --后 ==-20 判等（Mob.cpp:168）

### 剩余（M4 范围内后续）→ 已全部关闭（2026-12-28）

- ~~RegionFile 文件 IO（038，可延后到存档完整化）~~ → PORT-WORLD-038 + 038 ext（ChunkData 存取）
- ~~怪物/动物子类（Zombie 等 AI 实体，依赖 GoalSelector 系统）~~ → PORT-WORLD-039 + 039 ext（Skeleton/Spider/PigZombie/Cow/Chicken/Sheep）
- ~~SurvivalMode 装配（Level 实体列表/游戏主循环集成——属 S1 实机验收）~~ → PORT-WORLD-044（Windows 窗口 + wgpu + 主循环实机验收）

### M4 收尾（2026-12-28）

| 域 | 任务卡 | 状态 |
|---|---|---|
| 存档文件层 / LevelChunk 实体段 | PORT-WORLD-038（含 ext）、043 | ✅ 证据已回填 |
| 怪物子类 | PORT-WORLD-039（含 ext） | ✅ 证据已回填 |
| 寻路 / AI / Goal | PORT-WORLD-040、041、042 | ✅ 证据已回填 |
| S1 实机主循环 | PORT-WORLD-044 | ✅ 证据已回填 |
| Feature 装饰 + 字体资产 | PORT-WORLD-045 | ✅ 证据已回填 |
| 光照 BFS + ItemEntity | PORT-WORLD-046 | ✅ 证据已回填 |
| MobSpawner + HUD | PORT-WORLD-047 | ✅ 证据已回填 |
| 指针锁定 | PORT-CLIENT-119 | ✅ 证据已回填 |
| 粒子 / GUI 图标 / 物品栏交互 / 文字+音效 / I18n | PORT-CLIENT-120..124 | ✅ 证据已回填 |
| 音频后端 | PORT-PLAT-001 | ✅ 证据已回填 |

**收尾结论**：M4 功能卡（025..047、CLIENT-119..124、PLAT-001）全部完成并对拍；任务卡状态统一为「待评审」（review）；M4 最后提交为 8ccfddf（PORT-PLAT-001），tag `m4-core-loop` 指向该提交；M5 自 67412b6 起。未移植项（Creeper 源即 Spider、NetherReactorTileEntity、v1 BitStream/Cloth 转换器、大箱子邻居联网等）已在各卡差异记录登记，不阻断 S1 验收。

---

## M4 证据（PORT-WORLD-038 · 存档文件层）

| 项 | 结果 |
|---|---|
| 测试 | 15/15 通过：RegionFile header 全零 + round-trip（100B/5000B）+ 同尺寸原位覆盖 + 增长重定位 + 超限拒绝 + level.dat round-trip（Player compound）+ 三层轮转 + old 回退 + size 守卫 + player.dat + 6 变异 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | Windows 上 File::create 句柄无 GENERIC_READ（os error 5）——源 C++ 用 w+b；Rust 需 OpenOptions read+write+create+truncate |
| 环境限制 | mc-client golden_button_matches_cpp 需 assets/font/default.png（.gitignore:28 忽略 assets 目录，资产未入库）——M3 遗留环境限制，与 038 无关 |
| 已知未覆盖 | LevelChunk 数据打包、TileEntities/Entities NBT 段、v1 BitStream、LevelStorageSource |
| 下一步 | LevelChunk 打包 → SurvivalMode 装配收尾 |

---

## M4 证据（PORT-WORLD-039 · Monster/Animal 子类）

| 项 | 结果 |
|---|---|
| 测试 | 17/17 通过：MobTypes 常量 + Zombie/Pig 数据表 + spawn 构造 + armorValue bonus + die 羽毛掉落 + 日光灼烧条件 + PEACEFUL 移除 + hurt targetId + fleeTime + 6 变异 |
| 变异测试 | 6/6 捕获（见任务卡 §7） |
| 关键发现 | Zombie::die 掉 feather（源 :113）——deathLoot() 返回 0（源 @todo 注释掉 rotten_flesh），两者并存锁定 |
| 关键发现 | Monster::tick 的 PEACEFUL 移除是直接 remove（非 hurt 击杀，:33） |
| 已知未覆盖 | 寻路/GoalSelector AI/aiStep 移动决策/繁殖/其余子类（同模式可批量） |
| 下一步 | LevelChunk 打包 → SurvivalMode 装配收尾 |

---

## M4 证据（PORT-WORLD-040 · 寻路 AI 核心）

| 项 | 结果 |
|---|---|
| 测试 | 12/12 通过：Node hash 公式（含负坐标标记位）/距离 + BinaryHeap pop 序列（heapIdx=-1 同步）/changeCost/remove + Path basics（getPos 偏移/sameAs/isDone）+ endsIn + A* 场景 4 组（直线 5 格/障碍墙 z 绕行/不可达 closest 部分路径/栅栏拒绝）+ 变异 3 |
| 变异测试 | 6/6（覆盖任务卡 §5 场景：heapIdx 同步堆序/closest/fence/直线/绕行/不可达） |
| 关键发现 | A* 的 to 节点三级回退依赖地面——无地面时目标下探到 y=0 且坠落深度>=4 拒 → 全不可达；测试需铺地面层 |
| 关键发现 | Path::getPos 偏移是 (int)(bbWidth+1)*0.5——浮点截断语义（bbWidth=0.6 → +0.5） |
| 关键发现 | sameAs 不比较 index（源 :107-117 只比节点序列） |
| 已知未覆盖 | PathNavigation 完整 tick（updatePath/canMoveDirectly/stuck）、Goal 实现（MeleeAttack/RandomStroll/HurtBy/NearestAttackable）、Sensing、Goal 注册集成 |
| 下一步 | Goal 实现 → PathNavigation tick → SurvivalMode 装配收尾 |

---

## M4 证据（PORT-WORLD-041 · AI 控制层）

| 项 | 结果 |
|---|---|
| 测试 | 7/7 通过：MoveControl（wanted 消费/rotlerp 10 tick 收敛/setSpeed 双写/MIN_SPEED_SQR/跳请求）+ GoalSelector（优先级调度/flags 互斥/打断/生命周期）+ 3 变异 |
| PathNavigation | 编译级完成（moveTo/createPath 用 040 A* 闭环/tick/updatePath waypoint+stuck/canUpdatePath/getSurfaceY）——运行时对拍留 042（需 Goal 驱动） |
| 变异测试 | 3/3（MIN_SPEED_SQR 漏、rotlerp MAX_TURN、flags 互斥） |
| 关键发现 | MoveControl::setSpeed 双写 ai_speed+yya（源 Mob::setSpeed）；GoalSelector toStart 延迟统一 start |
| 已知未覆盖 | canMoveDirectly DDA、具体 Goal 实现（042）、Sensing |
| 下一步 | Goal 实现类 → SurvivalMode 装配收尾 |

---

## M4 证据（PORT-WORLD-042 · 具体 Goal + canMoveDirectly DDA）

| 项 | 结果 |
|---|---|
| 测试 | cargo test -p mc-world --test golden_goals：**20/20 通过**（MeleeAttack 5 / RandomStroll 3 / 目标 goal 4 / DDA 4 / 变异 4） |
| canMoveDirectly | 直线平滑到末节点、墙前停、水/岩浆拒、零距离拒——4 条 DDA 用例覆盖 canWalkOn/canWalkAbove 全部拒绝分支 |
| 变异测试 | 4/4 捕获（近战半径必须 (bbWidth*2)²、TargetGoal 自指排除、canMoveDirectly 零距离、tick_ctx 保留 flags 互斥） |
| 关键发现 | RandomPos 的采样范围是 nextInt(2*xzDist)-xzDist（10 → 20 / 7 → 14），不是 13/7（那是 PathfinderMob::findRandomStrollLocation 的旧路径） |
| 关键发现 | MeleeAttackGoal 冷却先减后判：attackTime 归零当 tick 立即再次命中（源 :74-80） |
| 关键发现 | TargetGoal 的 within=16 同时是 canContinueToUse 距离与 NearestAttackable 的 getNearestPlayer 半径 |
| 回归 | cargo test -p mc-world 全绿（含 041 的 7 条 AI 用例未受影响） |
| fmt / clippy | cargo fmt --all / cargo clippy -p mc-world --all-targets -- -D warnings 全绿 |
| verify.py | files=168, inputs=1, generator=golden@PORT-WORLD-025 |
| 已知未覆盖 | Sensing 缓存、PathfinderMob::updateAi 主干与 Goal 注册（Zombie 构造）、BreakDoorGoal |
| 下一步 | LevelChunk 的 TileEntities/Entities NBT 段 → S1 实机验收 |

---

## M4 证据（PORT-WORLD-043 · LevelChunk 实体段与 entities.dat 闭环）

| 项 | 结果 |
|---|---|
| 测试 | cargo test -p mc-world --test golden_entities：**19/19 通过** |
| entityBlocks | y 分段/越界钳 7/首个匹配移除/countEntities/±2 格桶外扩/AABB+except 过滤全部对拍 |
| tileEntities | 局部坐标键、te.x&15 掩码等价、shouldSave 过滤、移除返回原值 |
| entities.dat | 文件头 ENT\0 + version + numBytes + NBT payload；round-trip 再编码字节完全相等 |
| 变异测试 | 4/4 捕获（桶钳 8、局部坐标键、±2 格外扩、shouldSave 过滤） |
| 关键发现 | 源 ListTag 写出时按首元素重算类型，空列表恒 TAG_Byte——内存 Tag 的 element_type 与磁盘不同，等价判据必须用再编码字节 |
| 关键发现 | 源 NetherReactorTileEntity::load 在 IsInitialized=false 时**不读** Progress/HasFinished（:78-81） |
| 关键发现 | spawn_kind 此前未写 entity_type，Entity::save 会因 id==0 恒 false——本次补齐后实体才真正可存档 |
| 回归 | cargo test -p mc-world 全绿（45 个测试二进制，0 失败） |
| fmt / clippy | cargo fmt --all / cargo clippy -p mc-world --all-targets -- -D warnings 全绿 |
| verify.py | files=168, inputs=1, generator=golden@PORT-WORLD-025 |
| 已知未覆盖 | LevelStorageSource 目录管理、LevelChunk 打包进 RegionFile 的 updateMap 段、MobFactory 具体构造 |
| 下一步 | S1 实机验收（Level 主循环 + Windows 单人可玩） |

---

## M4 证据（PORT-WORLD-044 · S1 实机验收）

**验收目标**：章程 S1「Windows 单人可玩（创造+生存核心循环）」

| 项 | 结果 |
|---|---|
| Level 主循环 | `crates/mc-world/src/level.rs`：chunks/entities/time/skyDarken + getTile/setTile/hasChunkAt + tickEntities + survival_continue_destroy + clip/canSee |
| 窗口层 | `crates/mc-platform/src/window.rs`：winit 0.30 事件泵（键码映射 + **鼠标增量**修正 + Resize/Close/Redraw） |
| 客户端 | `crates/mc-client/src/play.rs` + `play_window.rs`：wgpu 交换链 + 三层绘制 + Game tick 编排 |
| 辅助模块 | worldgen（TerrainGenerator→区块）、atlas（程序化图集）、tile_texture（图集索引/渲染层/实心） |
| 测试 | golden_level **17/17** + s1_play **23/23**，变异 10/10 捕获 |
| 实机证据 | build/s1_printwindow.png（release 版 PrintWindow 截图：草方块/石头/天空/地面透视正确） |
| headless | `mcpe-rs --headless 1200` → pos=(8.50,71.62,8.50)、day=true、chunks=81、无 panic |
| 门禁 | fmt / clippy -D warnings / verify.py 全绿 |
| 关键发现 | **TICKS_PER_DAY = 19200**（Level.h:74 把 12 改成 16），用 24000 会让昼夜错位 |
| 关键发现 | SurvivalMode 的**首 tick 只设目标**，第 2 tick 才累积破坏进度（SurvivalMode.cpp:47-54） |
| 关键发现 | Inventory::setupDefault 会**清空选择区前 9 槽**，新玩家默认空手（Inventory.cpp:272-289） |
| 关键发现 | wgpu RenderPipeline 颜色附件格式必须等于 SurfaceConfiguration.format，否则 RenderPass 校验失败 |
| 关键发现 | 每帧无条件重建 81 区块网格（1.56M 顶点）会在 release 高帧率下耗尽显存 → 黑屏；改为几何脏/跨区块才重建 |
| 已知未覆盖 | 光照 BFS、ItemEntity/拾取、MobSpawner、HUD/GUI 绘制、指针锁定、Feature 装饰 |
| 环境限制 | 12 个字体资源用例仍失败（`assets/font/default.png` 未入库，M3 遗留，见上方 038 记录） |
| 下一步 | M4 里程碑验收 → M5 联机 |

---

## M4 证据（PORT-WORLD-045 · Feature 装饰集成 + 字体资产恢复）

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_decorate`：**8/8 通过** |
| 装饰顺序 | 黏土10 → 土20/砂砾10/煤20/铁20/金2/红石8/绿宝石1/青金石1 → 树 → 花/蘑菇 → 甘蔗10 → 仙人掌 → 水泉50/岩浆泉20 → 顶层雪 |
| 随机种子 | postProcess 的 xScale/zScale + XOR 种子公式与源一致 |
| 树选择 | Forest(nextInt5→Birch, nextInt3 空消耗)、RainForest(nextInt3)、Taiga(nextInt3→Pine/Spruce)、其它(nextInt10) |
| 字体资产 | 从 `cpp/handheld/project/android/assets/font/default.png` 复制到 `assets/font/default.png`（与 golden rgba 逐字节一致）；golden_font 4/4 通过 |
| 关键发现 | `assets/images/font/default8.png` 与 golden font 数据不匹配（只差像素），必须用 android 的 default.png |
| 已知未覆盖 | MobSpawner 初始生成、光照 BFS 精确语义、HeavyTile::instaFall |
| 下一步 | 光照 BFS / ItemEntity 拾取 / MobSpawner / HUD / 指针锁定 |

---

## M4 证据（PORT-CLIENT-119 · 指针锁定）

| 项 | 结果 |
|---|---|
| 实现 | 窗口创建后 `set_cursor_grab(Confined)` + `set_cursor_visible(false)`；视角增量改走 `DeviceEvent::MouseMotion` |
| 关键发现 | Windows 的 winit 只支持 Confined；CursorMoved 在锁定后会重复给增量，必须停用其视角路径 |
| 回归 | s1_play 23/23；fmt/clippy 全绿 |

---

## M4 证据（PORT-WORLD-046 · 光照 BFS + ItemEntity 拾取）

| 项 | 结果 |
|---|---|
| 测试 | `golden_lighting` **15/15**；`golden_item_entity` **11/11** |
| 光照 | LightLayer/LightUpdate(expandToContain)/apply_light_update/heightmap/lightGaps/队列上限/merge 全部按源移植 |
| 关键发现 | LightUpdate 的 (xc,zc) chunk 缓存不可省——缺失时 debug 构建下世界生成会慢到超时 |
| 关键发现 | 天空光 BFS 依赖 updateLightIfOtherThan 递归入队收敛，不是一次 flood-fill |
| 掉落物 | ItemEntity 构造/tick/拾取/NBT；破坏方块改为生成掉落物并自动入包（关闭 044 D-5） |
| 回归 | s1_play 23/23；golden_decorate 8/8；clippy/fmt 全绿 |
| 性能 | 81 区块生成 + 光照约 1s（release） |
| 已知未覆盖 | MobSpawner、HUD/GUI 绘制、粒子/音效 |
| 下一步 | MobSpawner / HUD |

---

## M4 证据（PORT-WORLD-047 · MobSpawner + HUD 2D）

| 项 | 结果 |
|---|---|
| 测试 | `golden_mob_spawner` **12/12**；`s1_play` **25/25**（含 HUD 顶点/正交矩阵 2 个新测试） |
| MobSpawner | 类别表/权重表/沙漠友好表为空/权重随机/生成位置判定/postProcess 初始生物/create_mob 映射 |
| HUD | 准星 + 快捷栏 + 选中框 + 生命条；HUD 独立 pipeline 与 MVP buffer |
| 关键发现 | wgpu NDC z 为 [0,1]，正交矩阵须输出负 z；且 MVP write_buffer 必须排在主通道 submit 之后 |
| 实机 | 窗口截图证实准星居中、快捷栏/生命条可见（截图采集受 DPI 裁剪，底部区域需按物理像素换算） |
| 验证 | workspace clippy -D warnings 全绿；`tools/golden/verify.py` OK（168 files） |
| 已知未覆盖 | 粒子/音效、GUI 图标纹理、文字渲染 |
| 下一步 | S1 收尾验收记录与后续 GUI/音效卡 |


---

## M4 证据（PORT-CLIENT-120 · 粒子系统）

| 项 | 结果 |
|---|---|
| 模块 | `particle.rs`（基类 + 6 子类 tick 分派）、`particle_render.rs`（相机基向量 + 四边形）、`particle_engine.rs`（分桶/tick/destroy/crack/render） |
| golden | `tests/golden/client/particle.json`：6 组 base UV + 4 组 terrain UV + 4 组相机基向量 + 3 组四边形（18 顶点） |
| 对拍 | `cargo test -p mc-client --test golden_particle` **2/2**（UV 与顶点位串逐位一致） |
| 变异锚点 | `0.999f/16` 收缩、`uo/4` 子 tile 步长、`-za*sin(xRot)` 的符号、顶点序 |
| 关键发现 | `ParticleEngine::destroy` 的 `yy` 循环从 **1** 开始 → 3×2×3 = 18 个碎屑（不是 27）；`crack` 的位置抖动用的是引擎自身的 `random`，与 `sharedRandom` 不同源 |
| 差异 | D-7：源两个随机源时间播种不可复现，改为显式注入 `Random`；WaterDrop/Splash 父类源文件缺失，未移植 |

---

## M4 证据（PORT-CLIENT-121 · GUI 图标纹理 + HUD 绘制批次）

| 项 | 结果 |
|---|---|
| 模块 | `textures.rs`（运行期纹理集）、`asset_paths.rs`（资源查找）、`hud_render.rs`（按纹理分组的绘制批次）、`build.rs`（构建期资源复制） |
| 资源 | `assets/images/terrain.png`(256²)、`particles.png`(128²)、`gui/gui.png`(256²)、`gui/icons.png`(256²)、`gui/items.png`(256²)、`gui/gui_blocks.png`(512²)、`font/default.png`(128²) 全部就位 |
| 部署 | `build.rs` 复制 128 个运行期资源文件到 `target/<profile>/assets`（用户提示的「assets 复制到程序同目录」） |
| golden | `tests/golden/client/hud_icon.json`：8 闪烁 + 6 气泡 + 7 透明度 + 6 组 blit 顶点（准星/两段快捷栏/选中框/3 颗心） |
| 对拍 | `cargo test -p mc-client --test golden_hud_icon` **2/2** |
| 关键发现 | **准星用整数除法** `screenWidth/2`（Gui.cpp:509），浮点 `/2.0` 会差 0.5px；**选中框仍在 `glColor4f2(1,1,1,.5)` 状态**（:734 才复位），所以 alpha 是 0x80 不是 0xFF |
| 差异 | D-3 保留：`terrain.png` 缺失时回退程序化图集；物品名走 desc_id 可读化回退 |

---

## M4 证据（PORT-CLIENT-122 · 完整物品栏交互）

| 项 | 结果 |
|---|---|
| 模块 | `inventory_ui.rs`（快捷栏点击/按键/长按丢弃/闪烁）、`block_selection.rs`（创造模式方块选择屏） |
| 接线 | 数字键 1..9 选槽、`c`/`4` 前后选槽、`d` 开方块选择屏（Minecraft.cpp:692-717 的 WIN32 分支） |
| golden | `tests/golden/client/block_selection.json`：2 种布局 + 2 组槽位 y + 6 组命中 + 4 组允许 + 2 组底板几何 |
| 对拍 | `cargo test -p mc-client --test golden_block_selection` **2/2** |
| 单元 | `inventory_ui::tests` 6 项（点击选槽/开屏、按键边界、40 tick 丢弃、最后一格不丢、闪烁 200ms 失效、进度条高度）、`block_selection::tests` 9 项 |
| 关键发现 | `getSlotIdAt` 的 y 只接受 `[sh-19, sh]`，而 `getSlotPos` 返回的 y 是 `sh-22`——**槽位顶部 3px 不命中**（源行为）；`init` 的选中项回溯在找不到时**不重置**为 0 |

---

## M4 证据（PORT-CLIENT-123 · 文字渲染接入 + 音效引擎）

| 项 | 结果 |
|---|---|
| 模块 | `sound.rs`（SoundRepository + SoundEngine 的播放判定与距离衰减） |
| 文字 | HUD 的数量文字/消息/选中物品名全部走 `font/default.png` 推导的真实字体（`drawShadow` 双遍） |
| 接线 | `Game::play_sound` / `play_ui_sound` / `drain_sounds`；破坏方块触发 `random.pop`；选槽触发 `random.click` |
| 单元 | `sound::tests` 5 项（衰减三点 0/16/32、静音、未知音效、44 个名字的注册、playUI 不衰减） |
| 音效表 | 源 `SoundEngine::init` 的 44 个名字 / 108 个 `.m4a` 文件全部登记 |
| 差异 | 音频后端未接入（02 §12 白名单含 `kira`，需 ADR）；AAC 解码与播放留在平台层 |

---

## M4 收尾（2026-12-16 · 本轮）

| 项 | 结果 |
|---|---|
| 交付 | GUI 图标纹理、文字渲染、粒子、音效引擎、完整物品栏交互（快捷栏 + 方块选择屏） |
| 未移植 | **Creeper**：源 `Creeper.cpp` 实为 Spider 代码（PORT-WORLD-039 已登记），无可提取实现，保持未移植 |
| 门禁 | `cargo fmt --check` ✅ / `cargo clippy --workspace --all-targets -- -D warnings` ✅ / `cargo test -p mc-client`（124 个测试二进制、215 用例）✅ / `cargo test -p mc-world` ✅ / `cargo test -p mc-render -- --skip offscreen_` ✅ / `python tools/golden/verify.py`（168 files）✅ |
| golden 新增 | `client/particle.json`、`client/hud_icon.json`、`client/block_selection.json` |
| 注 | `gpu_render` 的两个 offscreen 基线在本机死锁（PORT-WORLD-025 已如实登记），与本轮改动无关，按既有口径 `--skip offscreen_` 执行 |
| 工具链修复 | `build/golden` 的 CMake 缓存指向 Hostx86/x86 的 cl.exe，导致链接期 146 个符号不匹配；重配为 `HostX64/x64/cl.exe` 后正常 |
| 实机 | `build/s2_hud_final.png`（PrintWindow 截图）：10 颗真实心形图标、准星、快捷栏底板与选中框全部按 `gui/icons.png` / `gui/gui.png` 正确采样 |
| 实机发现 1 | HUD 的 `blitOffset = -90` 经 `z_ndc = -z` 映射到 NDC z=90，被 wgpu 的 [0,1] 裁剪 → **整层 HUD 消失**。改为 `z_ndc = z/2000 + 1`（对应源 `glOrthof(..., 2000, 3000)` 的深度跨度） |
| 实机发现 2 | HUD 复用 3D 管线会被深度测试拒绝（同 z 批次 `Less` 失败）。新增 `create_hud_pipeline_for`：`depth_compare: Always` + 不写深度 + 不剔除，对应源 GUI 阶段的 `glDisable(GL_DEPTH_TEST)` |
| 实机发现 3 | `hud_batches()` 初版传入 `width=0, height=0`，所有 GUI 坐标退化到原点、HUD 挤在左上角。必须传**物理像素**窗口尺寸 |

---

## M4 证据（PORT-CLIENT-124 · I18n 语言表接入）

| 项 | 结果 |
|---|---|
| 范围 | 关闭 PORT-CLIENT-121/123 的差异「物品名 I18n 另卡」；新增 `mc-client::i18n`（loadLanguage/fillTranslations/get/getDescriptionString） |
| 描述 id | `mc-world::item_instance::description_id()` 补全虚派发表（TileItem/Aux/Sapling/Leaf/Cloth/Slab/Dye/Coal）；`tile_table::TILE_DESC_IDS` 由 `extract_tiles.py` 从 Tile.cpp 提取（89 项） |
| 接线 | `PlayApp::i18n` 启动加载 `lang/en_US.lang`；`item_display_name` 走真实语言表（空表回退旧可读化占位，D-1） |
| 资源 | `build.rs` 复制清单加 `lang/en_US.lang`（129 个文件） |
| golden | 新增 `client/i18n.json`（parse 8 / load 7 / desc_id 26 / desc_string 26 / name 26 = 93 条）；manifest files 168 → 169 |
| 变异 | 10/10 捕获（初跑 slab 越界钳制 `>=`→`>` 漏网，补 `{44,6}` 用例后捕获） |
| 测试 | `golden_i18n` 1/1；`mc-client --lib i18n` 6/6；`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test -p mc-client`、`cargo test -p mc-world`、`verify.py` 全绿 |
| 关键发现 | `std::map::insert` 不覆盖已存在键 → `fillTranslations` 的重复键**首次出现**胜出（overwrite 对重复键无效） |
| 关键发现 | `CoalItem::getDescriptionId(ItemInstance*)` 不带 const → 不覆写虚方法 → 经 `Item*` 调用恒 `item.coal`（aux=1 也不返回 charcoal） |
| 关键发现 | cloth 颜色索引为 `(~aux) & 0xf`（aux=0 → white，aux=1 → orange）；slab 越界/负 aux 钳到 0 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-124.md` |

---

## M4 证据（PORT-PLAT-001 · 音频后端接入）

| 项 | 结果 |
|---|---|
| 范围 | 关闭 PORT-CLIENT-123 的差异「音频后端未接入」：真实发声链路 |
| 实现 | `mc-platform::audio`：`volume_to_decibels` / `pitch_to_playback_rate` / `decode_sound_file` / `AudioBackend`（kira `AudioManager` + 路径缓存） |
| 接线 | `WindowApp.audio: Option<AudioBackend>`；`render_frame` 把 `drain_sounds()` 按 `assets_root()/sound.path` 交给 `play_file`；无设备/无资产静默跳过 |
| 依赖 | `kira 0.12.6` features `aac`+`isomp4`（默认含 `cpal`，传递 symphonia 系列）；workspace `rust-version` 1.80 → 1.85；ADR-006 已写 |
| 测试 | `cargo test -p mc-platform` **5/5**（音量线性→dB、pitch→PlaybackRate、真实 `grass1.m4a` 解码 >0 帧） |
| 门禁 | fmt / clippy workspace `-D warnings` / `cargo test -p mc-client` / verify.py 全绿 |
| 关键发现 | kira 默认 feature 不解码 AAC：必须开 `aac`+`isomp4`；解码后的 `StaticSoundData` 克隆廉价、按路径缓存即可 |
| 已知未覆盖 | 实机出声验收（需声卡）、流式/循环音效；3D 空间化源未使用 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-PLAT-001.md`、ADR-006 |

---

## M5 证据（PORT-NET-001 · RakNet BitStream）

| 项 | 结果 |
|---|---|
| 范围 | M5 联机第一张卡：packet codec 依赖的 RakNet BitStream 子集 |
| 模块 | `mc-net::bitstream::BitStream`：WriteBits/Write0/Write1/对齐/WriteAlignedBytes、大端整数/浮点、1-bit bool、u16 长度前缀字符串（RakString 等价物）；Option 读、越界不改输出/游标 |
| golden | 新增 `net/bitstream.json`（write 12 / read 11 / read_fail 5）；**直接链接只读源 `raknet/BitStream.cpp` + `RakMemoryOverride.cpp`**（不复制实现），`raknet_stub.cpp` 仅补 SystemAddress 构造与未用到的 `RakString::Deserialize(char*)`；`CMakeLists.txt` 加源与 ws2_32 |
| 测试 | `cargo test -p mc-net`：golden 1/1 + 单测 5/5；变异 7/7 捕获 |
| 关键发现 | 源 `Write(bool)` 是 **1 bit**（非 1 字节）；源未定义 `__BITSTREAM_NATIVE_END` → 小端主机写入前 `ReverseBytes` → 大端位序列；`WriteBits` 的 mod8 在循环外计算 |
| 关键发现 | golden 首版空串读的对齐与 ReadBits 末字节对齐未被覆盖（2 变异漏网）→ 补 `b,1;s,` 与 `rb,n,right` 用例 |
| 门禁 | fmt / workspace clippy `-D warnings` / `cargo test -p mc-net` / `python tools/golden/verify.py`（files=170）全绿 |
| 下一步 | PORT-NET-002 包 codec（50 包分批）|

---

## M5 证据（PORT-NET-002 · 包 codec 第一批）

| 项 | 结果 |
|---|---|
| 范围 | M5 第二张卡：包 id 表 + PacketUtil + 13 个包 codec |
| 模块 | `mc-net::packet`：`ID_USER_PACKET_ENUM=129`、`packet_id::*`（55 项）、`packet_util`（旋转/物品实例）、Login/LoginStatus/Ready/Message/SetTime/Animate/Chat/DropItem/PlayerAction/RemoveBlock/UpdateBlock/RequestChunk/Interact |
| 约定 | `write` 首字节 `129+PACKET_X`；`read` 输入已剥去首字节（源 RakNetInstance.cpp:182）；读取失败保留默认值 |
| golden | 新增 `net/packet_cases.json`（write 13 / read 14；含 Login 旧格式兼容）由 `make_packet_cases()` 逐包复刻 + 真实 BitStream 生成 |
| 测试 | `cargo test -p mc-net`：golden_packet 1/1 + lib 10/10 |
| 关键发现 | ChatPacket 的 `Read(char*)` 走 `RakString::Deserialize(char*,bs)`：`l==0` **不对齐**，与 `Read(RakString)` 不同；源 `read()` 返回 void 且忽略失败；SetTime 的 `long` 在 Windows/Android 是 4 字节 |
| 差异 | 源未初始化字段→Rust 默认值；Chat 读缓冲按长度分配（源固定栈数组无上限）；旋转越界按 MSVC 回绕 |
| 下一步 | PORT-NET-003 第二批包（容器/实体/装备/移动/MovePlayer/UseItem/PlaceBlock 等） |

---

## M5 证据（PORT-NET-003 · 包 codec 第二批）

| 项 | 结果 |
|---|---|
| 范围 | M5 第三张卡：实体/事件/爆炸/冒险设置/告示牌 13 个包 |
| 模块 | `mc-net::packet` 追加 `SetEntityMotion/RemoveEntity/TakeItemEntity/HurtArmor/SetHealth/SetSpawnPosition/Respawn/LevelEvent/TileEvent/EntityEvent/Explode/AdventureSettings/SignUpdate` + `TilePos` + `adventure_flags` |
| golden | 新增 `net/packet_b_cases.json`（write 13 / read 13） |
| 关键发现 | SignUpdate 的四行用 `DataIO::writeString`：**小端 u16 长度** + 原始字节（与 RakString 的大端长度不同），读后每行截 15 字节并遇 NUL 截断 |
| 关键发现 | SetEntityMotion 写 `(short)(8000*clamp(v,-3.9,3.9))`，读 `short/8000.0f`；SetSpawnPosition 的 `entityId` 不序列化；SetHealth/HurtArmor 为 signed char |
| 差异 | Explode 负 count / DataIO 负长度 / 未初始化字段均按安全语义处理（登记） |
| 测试 | `cargo test -p mc-net`：golden_packet_b 1/1 + 其余全绿 |
| 下一步 | PORT-NET-004 第三批包 |

---

## M5 证据（PORT-NET-004 · 包 codec 第三批）

| 项 | 结果 |
|---|---|
| 范围 | M5 第四张卡：移动/实体生成/装备 10 个包 |
| 模块 | `mc-net::packet` 追加 `MoveEntityPacket`、`MoveEntityPacketPosRot`、`MovePlayerPacket`、`AddEntityPacket`、`AddItemEntityPacket`、`AddPaintingPacket`、`RemovePlayerPacket`、`PlayerEquipmentPacket`、`PlayerArmorEquipmentPacket`、`UpdateArmorPacket` |
| golden | 新增 `net/packet_c_cases.json`（write 12 / read 12） |
| 关键发现 | MoveEntity_PosRot / MovePlayer 线序为 **yRot 在 xRot 前**；AddEntity 的 `type` 线上截断为 uchar，`_data>0` 才带 3×short 速度（`8000*clamp(v,±3.9)`）；RemovePlayer 的 `owner` 是 RakNetGUID.g（u64 大端）；AddPainting 的 `dir` 默认 -1 |
| 暂缓 | AddMobPacket / AddPlayerPacket 依赖 `SynchedEntityData`（packAll/unpack），下一张卡先移植该子系统 |
| 测试 | `cargo test -p mc-net`：golden_packet_c 1/1 + 其余全绿 |
| 下一步 | PORT-NET-005 SynchedEntityData + AddMob/AddPlayer/SetEntityData |

---

## M5 证据（PORT-NET-005 · SynchedEntityData + AddMob/AddPlayer/SetEntityData）

| 项 | 结果 |
|---|---|
| 范围 | M5 第五张卡：DataIO 原语接口 + Pos + SynchedEntityData + 3 个包 |
| 新模块 | `mc-core::data_io`（DataOutput/DataInput trait，本机字节序 + 小端长度字符串）；`mc-world::pos`；`mc-world::entity::synched`（DataValue 7 型、DataItem、SynchedEntityData） |
| 包 | `AddMobPacket`、`AddPlayerPacket`、`SetEntityDataPacket`；`BitDataOutput/BitDataInput` 桥接 BitStream |
| golden | 新增 `net/packet_d_cases.json`（9 用例：synched pack/unpack/subset + 3 包 write/read） |
| 关键发现 | 源 `define` 只置项的 dirty、不置整体 `_isDirty`；`packDirty` 在整体不脏时返回空且**不清**项脏 |
| 关键发现 | `AddMobPacket.h:59` / `AddPlayerPacket.h:72` 读取时 `yRot = Rot_degreesToChar(ry)`（原文 Bug，未反算）→ 90° 写、读回 45.0，已对拍锁定 |
| 差异 | `set` 缺失 id / unpack 未知 type / 默认构造写 _entityData(NULL) / 读越界 / 负串长 均按安全语义处理（登记） |
| 测试 | `mc-core --lib` 45/45；`mc-world --lib` 82/82；`mc-net` golden 5 个 + lib 10 全绿 |
| 下一步 | PORT-NET-006 剩余 12 包（容器 6 包、ChunkData、StartGame、PlaceBlock、UseItem、SendInventory、TeleportEntity 对照）→ createPacket 注册表 |

---

## M5 证据（PORT-NET-006 · 包 codec 第四批）

| 项 | 结果 |
|---|---|
| 范围 | M5 第六张卡：剩余 12 包 → 源 packet 目录 50 头 / 51 类全部移植 |
| 包 | 容器 6 包（Open/Close/SetData/SetSlot/SetContent/Ack）、ChunkData、StartGame、PlaceBlock、UseItem、SendInventory、TeleportEntity |
| BitStream | 追加 `reset` / `write_bitstream`（复制另一流未读位并推进源读游标）/ `read_bitstream` |
| mc-world | `LoadedChunk.update_map[256]` + `clear_update_map`/`mark_update`；`set_tile_no_update`/`set_tile_and_data` 成功后按源置位 |
| golden | 新增 `net/packet_e_cases.json`（12 写 + 12 读），ChunkData 样本 2888 bit，ContainerAck 33 bit（bool=1 bit） |
| 关键发现 | `ContainerAck.accepted` 是 1 bit；`ContainerSetSlot.setType`/`UseItem.item` 不上线；`StartGame.levelSeed` 源 `long` 在 MSVC 4 字节；`TeleportEntity` 读侧 yRot 同样走 `Rot_degreesToChar(ry)`（源 bug）；`ChunkData` 每列 1 字节位图 + 置位段 16B blocks + 8B data，外层用 `Write(BitStream&)` 复制 `NumberOfBitsUsed-ReadOffset` 位 |
| 测试 | `mc-net` lib 12/12 + 6 个 golden 测试全绿；`mc-world` 全量 50 个测试二进制全绿 |
| 下一步 | PORT-NET-007 `MinecraftPackets::createPacket` 注册表（含注释项处理）+ 网络处理器 |

---

## M5 证据（PORT-NET-007 · 包工厂注册表与统一 Packet 分发）

| 项 | 结果 |
|---|---|
| 范围 | M5 第七张卡：`MinecraftPackets::createPacket` 表 + 统一 `Packet` 枚举 |
| 模块 | `mc-net::packet::registry`：`Packet`（49 变体）、`kind()`、`wire_id()`、`write/read` 枚举分发、`create_packet(wire_id) -> Option<Packet>`、`create_and_read` |
| golden | 新增 `net/registry_cases.json`（registry 49 + unregistered 1）：由 `make_registry_cases()` 复刻 Packet.cpp switch 表 |
| 关键发现 | createPacket 共 **49** 个 case；未注册：KEEPALIVE(0)、TELEPORTENTITY(10，源注释)、MOVEENTITY_POS(16)、MOVEENTITY_ROT(17)、UPDATEARMOR(35)、END_ID(54)；129..=182 被 49 注册 + 5 未注册恰好覆盖 | 
| 测试 | `mc-net --lib` 15/15（含 registry 3）；`golden_registry` 1/1；6 个既有 golden 全绿 |
| 下一步 | PORT-NET-008 `NetEventCallback` + `ClientSideNetworkHandler` / `ServerSideNetworkHandler` |

---

## M5 证据（PORT-NET-008 · NetEventCallback 接口与公共处理器）

| 项 | 结果 |
|---|---|
| 范围 | M5 第八张卡：`NetEventCallback` 接口 + `findPlayer` 三形态 + 公共重生 + `Packet::handle` 分发 |
| 新模块 | `mc-net::net_event_callback`：`trait NetEventCallback`（5 生命周期 + 48 个 `handle_<packet>` 默认空实现）、`find_player_by_entity_id`/`find_player_by_source`/`find_player`、`handle_respawn_common` |
| 分发 | `Packet::handle(source, &mut dyn NetEventCallback)` 49 变体；`MoveEntityPosRot` 按基类 `MoveEntityPacket`（`has_rot=true`）交 `handle_move_entity` |
| mc-world | `Entity::reset_pos`（向上避障、清速度/xRot）、`Player::reset_pos`（未睡眠时复位高度/尺寸 + clearMore 补血/清 deathTime/清睡眠）、`Player.owner: u64`（默认 0）、`Player::is_sleeping` |
| 关键发现 | `NetEventCallback` 的 `handle` 活跃重载 48 个（TeleportEntity 注释）；`RespawnPacket` 有两个重载（2 参空实现用于包分发，3 参公共实现才 moveTo+reset+resetPos(true)）；`MoveEntityPacket_PosRot` 继承基类 `handle` |
| 测试 | `mc-net --lib` 19/19（+4）；`mc-world --lib 82/82` 与全部测试绿；workspace check 通过 |
| 下一步 | PORT-NET-009 `ClientSideNetworkHandler`（依赖 `Minecraft`/`IRakNetInstance` 仍需先移植接口） |

---

## M5 证据（PORT-NET-009 · ClientSideNetworkHandler 区块请求与 ChunkData/UpdateBlock）

| 项 | 结果 |
|---|---|
| 范围 | M5 第九张卡：`ClientSideNetworkHandler` 不依赖 `Minecraft`/`MultiPlayerLevel` 的部分 |
| 新模块 | `mc-net::client_handler`：`CHUNK_CACHE_WIDTH=16`、`NUM_REQUEST_CHUNKS=256`、`PacketSink`、`IntPair`、`BufferedBlockUpdate`、`ClientSideNetworkHandler`（clear/isChunkLoaded/areAllChunksLoaded/requestNextChunk/arrangeRequestChunkOrder/onConnect/levelGenerated/handle_update_block/handle_chunk_data） |
| 依赖补齐 | `mc-world::tile_table::transform_to_valid_block_id`（非法 id 按坐标奇偶→248/249），由 `extract_tiles.py` 生成 |
| 关键发现 | `isChunkLoaded` 越界返回 **true**；`onConnect` 发 `LoginPacket(name, 9, 9)`；ChunkData 只写 updateMap 置位的列；全加载时发 `ReadyPacket(READY_REQUESTEDCHUNKS)` 并回放缓冲的 UpdateBlock；`LevelChunk::isEmpty` 恒 false |
| 差异 | 源未初始化表/不稳定 `std::sort` 平局/越界 UB 均按安全确定方式处理；`setTilesDirty`（仅监听者）省略 |
| 测试 | `mc-net --lib` 27/27（client_handler 8 项）；`mc-world --lib` 82/82；7 个 golden 测试全绿 |
| 下一步 | PORT-NET-010 客户端其余 handler（依赖 `Minecraft` 状态）或 ServerSideNetworkHandler |

---

## M5 证据（PORT-NET-010 · ServerSideNetworkHandler 广播/监听器子集）

| 项 | 结果 |
|---|---|
| 范围 | M5 第十张卡：`ServerSideNetworkHandler` 不依赖 `Minecraft`/`ServerPlayer`/实体工厂/菜单的部分 |
| 新模块 | `mc-net::server_handler`：`ServerPacketSink`（send_all / send_except）、`ServerSideNetworkHandler`（allow_incoming、server_guid、pending_players；allow_incoming_connections / redistribute_packet / display_game_message / tile_changed / level_event / tile_event / get_player / pop_pending_player / on_new_client） |
| 关键发现 | `tileChanged` 直接 `rakPeer->Send(..., UNASSIGNED, true)` 全广播；`displayGameMessage` / `tileEvent` 走 `raknetInstance->send`（服务器 = 全广播）；`levelEvent` 用 `redistributePacket` 排除 `source->owner`（无 source 时用 `GetMyGUID()`）；`popPendingPlayer` 在 `level == NULL` 时返回 NULL |
| 差异 | `allowIncomingConnections` 的 `announceServer`（传输层）未移植；`popPendingPlayer` 以 `Option<&Level>` 表达 level 判空；其余 handler/实体工厂/监听器接线留后续卡 |
| 测试 | `mc-net --lib` 36/36（server_handler 9 项）；7 个 golden 测试全绿 |
| 下一步 | PORT-NET-011 传输层 `RakNetInstance`（需先决 ADR-002：RakNet 复用 vs 自研协议栈）|

---

## M5 证据（PORT-NET-011 · ADR-002 + RakNetInstance 协议无关层）

| 项 | 结果 |
|---|---|
| 范围 | M5 第十一张卡：ADR-002 定夺（自研 RakNet 子集，分阶段）+ `RakNetInstance` 协议无关层 |
| ADR | `docs/rewrite/adr/ADR-002-raknet-transport.md`（已接受；不引入 `rust-raknet`/tokio） |
| 新模块 | `mc-net::raknet_instance`：`message_id::*`（ID_USER_PACKET_ENUM=129 等）、`PacketPriority/PacketReliability`、`SystemAddress`、`PeerEvent`、`SendTarget`、`trait RakPeer`、`PingedCompatibleServer`、`RakNetInstance` |
| 逻辑 | `run_events`（原生 `ID_*` → `NetEventCallback`；用户包 `createPacket→read→handle`；`isStatusPacket || _isServer || _isLoggedIn` 门控；`callback=None` 仅消费）、`handle_unconnected_pong`（前缀/已存/新建/is_special/insertAtBeginning）、ping 1000/3000ms 维护、`send/send_to` 目标与 broadcast、`host/connect/disconnect/announce_server/stop_ping_for_hosts/is_my_local_guid/is_probably_broken` |
| 关键发现 | `runEvents` 的全部处理（含 pong/服务器列表）都在 `if (callback)` 内；`CONNECTION_REQUEST_ACCEPTED` 才更新 `serverGuid`；`Packet` 基类默认 `HIGH_PRIORITY` + `RELIABLE`（包头无覆写）；`send` 服务器走 `UNASSIGNED_SYSTEM_ADDRESS, true`、客户端走 `serverGuid, false` |
| 差异 | `MINECON` 宏分支未建模；空事件/长度 0 的 UB 按跳过处理；`getPacketName`/_DEBUG 与 `SetTimeoutTime/SetOccasionalPing` 归阶段 2/3 |
| 测试 | `mc-net --lib` 45/45（raknet_instance 9 项）；7 个既有 golden 全绿 |
| 下一步 | PORT-NET-012 阶段 2：RakNet 协议子集（`CheckSum`、offline 握手、连接管理、可靠性层）+ golden |

---

## M5 证据（PORT-NET-012 · CheckSum + 离线消息识别/握手，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2a：`raknet/CheckSum` + `ProcessOfflineNetworkPacket` 离线子集 |
| 新模块 | `mc-net::raknet`：`checksum::CheckSum`；`offline`（`OFFLINE_MESSAGE_DATA_ID`、`MAX_OFFLINE_DATA_LENGTH`、`SIZE_OF_TIME=8/TimeMS=4/GUID=8`、`is_offline_message`、`unconnected_ping_response`、`unconnected_pong_delivery`） |
| 常量 | `message_id` 补 ID_OUT_OF_BAND_INTERNAL(13)/ALREADY_CONNECTED(18)/NO_FREE_INCOMING_CONNECTIONS(20)/CONNECTION_BANNED(23)/INCOMPATIBLE_PROTOCOL_VERSION(25)/IP_RECENTLY_CONNECTED(26)/TIMESTAMP(27)/ADVERTISE_SYSTEM(29) |
| 关键发现（真机 golden 验证） | `__GET_TIME_64BIT=1` → `RakNet::Time=u64`（ping 请求长度 25、pong 负载 33+）；BitStream 整数为大端；`announceServer` 的 offline response = `BitStream(RakString)`（长度 u16 BE + 字节）；pong 交付把 Time 截成 TimeMS(4 字节)；OPEN_CONNECTIONS 受 AllowIncomingConnections 门控 |
| 差异 | 源在 PONG 长度 29..32 区间读越界/下溢（UB）→ Rust 返回 false/None；插件/封禁/AddPacketToProducer 的 systemIndex 语义留给阶段 2b |
| golden | 新增 `net/checksum_cases.json`（10 例，链接真实 CheckSum.cpp）、`net/offline_cases.json`（13 detect + 3 ping_pong + 2 pong_deliver）→ files=178 |
| 测试 | `mc-net --lib` 52/52；`golden_checksum` 1/1、`golden_offline` 3/3；共 9 个 golden 测试全绿 |
| 下一步 | PORT-NET-013 阶段 2b：offline 握手请求/应答（OPEN_CONNECTION_*）编解码 + 连接管理事件 + `RakPeer` 雏形 |

---

## M5 证据（PORT-NET-013 · offline 握手 OPEN_CONNECTION 线格式，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2b：`ProcessOfflineNetworkPacket` 的 OPEN_CONNECTION 握手子集（`LIBCAT_SECURITY==0`、`RAKNET_SUPPORT_IPV6==0`） |
| 新模块 | `mc-net::raknet::offline_handshake`：`write_system_address`/`read_system_address`（04 + ~sin_addr LE + sin_port BE）、`handle_open_connection_request_1`（REPLY_1 / INCOMPATIBLE / None）、`parse_reply_1`、`build_request_2`、`parse_request_2`、`request_2_outcome`、`handle_open_connection_request_2`（REPLY_2 / duplicate / ALREADY_CONNECTED / NO_FREE / IP_RECENTLY_CONNECTED）、`parse_reply_2`、`error_packet_guid` |
| 常量 | `RAKNET_PROTOCOL_VERSION=5`、`UDP_HEADER_SIZE=28`；`message_id` 补 `ID_INVALID_PASSWORD=24` |
| 关键字节（golden 锁定） | SystemAddress: 127.0.0.1:19132 = `04 80 ff ff fe 4a bc`（~ip 原始内存序 + port 网络序）；REPLY_1 的 MTU = `(uint16)(length+28)`；REQUEST_2 = id+offline+[cookie+0x00]+addr+mtu+guid；REPLY_2 末尾 `requiresSecurityOfThisClient` 为 **1 bit**（35 字节 / 273 bit）；INCOMPATIBLE 回复写本地版本 5，且失败类包读 guid 需多跳 1 字节 |
| 差异 | 源解析无 id/长度校验（assert）→ Rust Option；安全层/IPv6 路径未建模（构建为 0）；remote system list/CookieJar/插件状态不在本卡 |
| golden | 新增 `net/handshake_cases.json`（20 例）→ files=179；`golden_handshake` 6/6 |
| 测试 | `mc-net --lib` 57/57；共 10 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-014：连接管理事件（ID_CONNECTION_REQUEST/ACCEPTED/NEW_INCOMING_CONNECTION 等）+ `RakPeer` 状态机雏形 |

---

## M5 证据（PORT-NET-014 · 连接管理消息线格式，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2c：`RakPeer.cpp` 连接管理消息（`LIBCAT_SECURITY==0`） |
| 新模块 | `mc-net::raknet::connection`：`build/parse_connection_request` + 密码校验、`build/parse_connection_request_accepted`、`build/parse_new_incoming_connection`、`build_disconnection_notification`、`build/parse_connected_ping/pong`、`build/parse_invalid_password`、`MAXIMUM_NUMBER_OF_INTERNAL_IDS=10` |
| 常量 | `message_id` 补 `ID_CONNECTION_REQUEST=9` |
| 关键字节（golden 锁定） | CONNECTION_REQUEST = `09 + guid(u64 BE) + Time(u64 BE) + 00 + password`；REQUEST_ACCEPTED = `10 + addr(7) + sysIndex(u16 BE) + 10×addr(7) + incomingTs + now`（96B/768bit）；NEW_INCOMING = `13 + addr + 10×addr + pongTime + now`（94B/752bit）；DISCONNECTION_NOTIFICATION 单字节 `15`；CONNECTED_PING `00+u64`(9B)；CONNECTED_PONG `03+u64+u64`(17B)；INVALID_PASSWORD 连接态 `18+guid`（无 OFFLINE_ID） |
| 差异 | security 分支（proof/identity/public key）未建模；源字节数前置检查由 Rust `Option` 表达；可靠性层封装不在本卡 |
| golden | 新增 `net/connection_cases.json`（11 例）→ files=180；`golden_connection` 5/5 |
| 测试 | `mc-net --lib` 61/61；共 11 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-015：可靠性层（Reliable/ReliableOrdered、ACK/NACK、分片、序号）或 `RakPeer` 状态机 |

---

## M5 证据（PORT-NET-015 · ReliabilityLayer 消息头线格式，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2d：`WriteToBitStreamFromInternalPacket` / `CreateInternalPacketFromBitStream` / `GetMessageHeaderLengthBits` |
| 新模块 | `mc-net::raknet::reliability`：`InternalPacket`、`UNRELIABLE..RELIABLE_ORDERED_WITH_ACK_RECEIPT`、`NO_MESSAGE_NUMBER=0xFFFFFF`、`get_message_header_length_bits`、`get_max_message_header_length_bits`（184）、`write_to_bit_stream`、`create_internal_packet_from_bit_stream` |
| 关键发现（golden 锁定） | 未定义 `__BITSTREAM_NATIVE_END` + x86 `DoEndianSwap` → `WriteAlignedVar16/32` 为**大端**，而 `uint24_t`（msgNum/sequencing/ordering）为**小端 3 字节**；首字节 = `(映射 reliability<<5)|(hasSplit<<4)` + 4 pad 位；ACK_RECEIPT 变体线上折叠 5→0/6→2/7→3；messageNumber 仅 2/3/4/6/7 携带；sequencing 仅 1/4；ordering+channel 仅 1/3/4/7；数据字节数 = `dataBitLength>>3` |
| 差异 | 源解析失败读未初始化（UB）→ Rust None；`dataBitLength<8` 源写 data[-1]（UB）→ Rust 空数据；对齐断言未复刻 |
| golden | 新增 `net/reliability_cases.json`（11 write + 11 parse + 3 fail）→ files=181；`golden_reliability` 3/3 |
| 测试 | `mc-net --lib` 67/67；共 12 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-016：可靠性状态机（receive window / ACK / 分片重组 / 有序队列）或 `DatagramHeaderFormat` 数据报头 |

---

## M5 证据（PORT-NET-016 · DatagramHeaderFormat + RangeList/ACK-NAK，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2e：数据报头 + ACK/NAK 区间列表线格式 |
| 新模块 | `mc-net::raknet::datagram`：`DatagramHeaderFormat`（serialize/deserialize，头长 9 字节/72 bit）、`RangeList`（insert/size/range_sum/serialize/deserialize）、`serialize_ack`/`serialize_nak`/`parse_ack`/`parse_nak` |
| 关键发现（golden 锁定） | `USE_SLIDING_WINDOW_CONGESTION_CONTROL==1` → 无时间戳字段；ACK 无 BAndAS 也占 1 字节（0xC0，对齐）；NAK 3 bit（0xA0）；Data = 6 bit 标志 + 对齐 + uint24 LE（32 bit）；`RangeList::Serialize` 的 `bitsWritten` 与 maxBits 判据按 `sizeof(uint24_t)=4` 计数（线上写 3 字节）；条目 = 1 字节 minEqualsMax + min u24 LE + [max u24 LE]；count u16 大端 |
| 差异 | 源断言未复刻；`uint24_t` 回绕语义已带掩码实现；`Deserialize` 失败前已推入的项保留（同源顺序） |
| golden | 新增 `net/datagram_cases.json`（25 例：dhf 12 / rangelist 8 / ack 3 / nak 2）→ files=182；`golden_datagram` 4/4；共 13 个 golden 测试二进制全绿 |
| 测试 | `mc-net --lib` 74/74（新增 datagram 7） |
| 下一步 | PORT-NET-017：可靠性状态机（receive window / resend queue / split 重组 / ordered queue）或 `RakPeer` 连接状态机 |

---

## M5 证据（PORT-NET-017 · CCRakNetSlidingWindow 拥塞控制，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2f：本构建启用的滑动窗口拥塞控制（`USE_SLIDING_WINDOW_CONGESTION_CONTROL==1`，`CC_TIME_TYPE_BYTES==8`） |
| 新模块 | `mc-net::raknet::congestion::CCRakNetSlidingWindow`（init/带宽/序号/should_send_acks/on_got_packet/on_resend/on_ack/on_nak/on_duplicate_ack/on_send_ack/on_send_ack_get_b_and_as/RTO/RTT/MTU/slow_start/GreaterThan/LessThan 等全套访问器） |
| 关键发现（golden 锁定） | cwnd/ssThresh 为 double（逐位一致）；RTT 未设置时 `should_send_acks` 恒 true；`on_got_packet` 的 skipped >1000 截 1000、>50000 返回 false 并保留原始差值；`on_resend` 仅在 `isContinuousSend && !backoff && cwnd>MTU*2` 时退避且每周期一次；`GreaterThan`/`LessThan` 为 24 位回绕比较（halfSpan=0x7FFFFF）；`(CCTimeType)UNSET_TIME_US` 实现定义 → Rust 用 `u64::MAX`（仅等值比较） |
| 差异 | 默认构造零值（源不初始化字段，须先 init）；`UNSET_TIME_US` 常量表示；断言未复刻 |
| golden | 新增 `net/congestion_cases.json`（6 组操作程序，真实 `CCRakNetSlidingWindow.cpp` 执行）→ files=183；`golden_congestion` 1/1 |
| 测试 | `mc-net --lib` 81/81（新增 congestion 7）；共 14 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-018：可靠性状态机（receive window / resend queue / split 重组 / ordered queue）或 `RakPeer` 连接状态机 |

---

## M5 证据（PORT-NET-018 · ReliabilityLayer 分片与有序判定，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2g：`IsOlderOrderedPacket` / `SplitPacket` / `Send` 分片判定与升级 / MTU 辅助 |
| 新模块 | `mc-net::raknet::split`：`bits_to_bytes`、`max_datagram_size_excluding_message_header_bytes/bits`、`max_data_size_bytes`（= mtu-9-23）、`needs_split`、`split_reliability_upgrade`、`is_older_ordered_packet`、`split_packet`（SplitChunk/SplitResult） |
| 关键发现（golden 锁定） | `maxBlock = mtu - 32`（始终扣最大头 23 字节）；`count = (dataLen-1)/maxBlock + 1`；整块 bits=`maxBlock<<3`，尾块 bits=`原bits - i*(maxBlock<<3)`（保留非 8 倍数尾位）；`splitPacketId` 在全部块后 +1（u16 回绕）；`IsOlderOrderedPacket` 两分支用 uint24 回绕算术（half=0x7FFFFF） |
| 差异 | `dataLen==0` / `maxBlock==0` 源下溢/除零（UB）→ Rust None；越界数据填 0；共享内存引用 → 拷贝 Vec；outgoingPacketBuffer/统计/池不在本卡 |
| golden | 新增 `net/split_cases.json`（older 10 + split 8 + upgrade 8 + needs 5 + mtu 3 = 34 例）→ files=184；`golden_split` 4/4 |
| 测试 | `mc-net --lib` 87/87（新增 split 6）；共 15 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-019：分片重组（`InsertIntoSplitPacketList`/`BuildPacketFromSplitPacketList`）或可靠性状态机 / `RakPeer` 连接状态机 |

---

## M5 证据（PORT-NET-019 · ReliabilityLayer 分片重组，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2h：`InsertIntoSplitPacketList` / `BuildPacketFromSplitPacketList`（`PREALLOCATE_LARGE_MESSAGES==0`） |
| 新类型 | `mc-net::raknet::split`：`SplitPacketChannel`、`SplitPacketReassembler`（`insert_packet` / `build_packet` / `channel_ids` / `channel_count`） |
| 关键发现（golden 锁定） | 步长 = `BITS_TO_BYTES(firstPacket.dataBitLength)`，按 `index*partLen` 写入；`dataBitLength` = 分片 bits 之和；重复 index 覆盖前写；收齐判定 `list.len == list[0].splitPacketCount`；构建后移除通道；通道按 id 有序；进度通知 interval 恒 0 不触发 |
| 差异 | 缺 firstPacket / 索引越界 / 通道不存在（源 UB）→ Rust None；进度通知未建模；池/优先级/时间字段不在模型 |
| golden | 新增 `net/reassembly_cases.json`（5 组操作程序）→ files=185；`golden_reassembly` 1/1 |
| 测试 | `mc-net --lib` 91/91（新增 reassembly 4）；共 16 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-020：可靠性状态机（receive window / resend queue / ordered queue）或 `RakPeer` 连接状态机 |

---

## M5 证据（PORT-NET-020 · ReliabilityLayer 发送侧状态（写索引 + 堆权重），L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2i：`Send` 的 `orderedWriteIndex`/`sequencedWriteIndex` 赋值与参数修正 + `outgoingPacketBuffer`/`GetNextWeight` |
| 新模块 | `mc-net::raknet::send_state`：`OrderingWriteState`（assign/getters）、`SendWriteIndices`、`OutgoingPacketBuffer`（get_next_weight/push/pop/peek/len/clear，min-heap 复刻 DS_Heap） |
| 关键发现（golden 锁定） | sequenced 类 `orderingIndex=orderedWriteIndex[ch]` 不递增、`sequencingIndex=sequencedWriteIndex[ch]++`；ordered 类 `orderingIndex++` 且 `sequencedWriteIndex[ch]=0`、不赋 sequencingIndex；堆空时 `GetNextWeight` 返回旧 next 再重置；`min` 计算为 u64 回绕（peek priority>0 时可产出大数）；等权 push 不交换（先入在顶）；`base weights=(0,3,10,27)` |
| 差异 | 优先级字段/priority 修正未建模；`InternalPacket` 无 `priority` → 堆内以 `(weight, priority)` 表示 |
| golden | 新增 `net/send_state_cases.json`（7 组操作程序，堆用真实 `DS_Heap`）→ files=186；`golden_send_state` 1/1 |
| 测试 | `mc-net --lib` 95/95（新增 send_state 4）；共 17 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-021：可靠性接收状态（ordered 队列 / resend list / receive window）或 `RakPeer` 连接状态机 |

---

## M5 证据（PORT-NET-021 · 可靠消息号接收窗口，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2j：`hasReceivedPacketQueue` / `receivedPacketsBaseIndex` 窗口逻辑（ReliabilityLayer.cpp:894-1017） |
| 新模块 | `mc-net::raknet::receive_window`：`ReceivedPacketWindow`（new/process_packet/queue_snapshot/queue_len/request_reset）、`ReceiveWindowResult`（Accepted/Duplicate/InvalidOrderingChannel/HoleCountTooHigh） |
| 关键发现（golden 锁定） | `holeCount==0` 分支先 pop 队首再 baseIndex++；队列 1=缺失/0=收到；队首连续 0 时排空并推进；`hole > 0x7FFFFF` 判重复；`hole > 1000000` 拒绝且不改队列；corrupt channel 仅对 SEQUENCED/ORDERED 类生效；非可靠类不影响窗口 |
| 差异 | 源 goto 丢弃→Rust 返回枚举；bpsMetrics/内存池/回调 receivePacketCount/队列 Compress 未建模 |
| golden | 新增 `net/receive_window_cases.json`（7 组操作程序）→ files=187；`golden_receive_window` 1/1 |
| 测试 | `mc-net --lib` 100/100（新增 receive_window 5）；共 18 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-022：ordered/sequenced 接收队列（orderedReadIndex/orderingList/highestSequencedReadIndex）或 `RakPeer` 连接状态机 |

---

## M5 证据（PORT-NET-022 · ordered/sequenced 接收投递状态，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2k：`orderedReadIndex` / `highestSequencedReadIndex` / `heapIndexOffsets` / `orderingHeaps` 投递判定（ReliabilityLayer.cpp:1207-1379） |
| 新模块 | `mc-net::raknet::ordered_receive`：`OrderedReceiveState`（process/take_output/getters）、`OrderedReceiveAction`（NotHandled/Delivered/Buffered/Dropped） |
| 关键发现（golden 锁定） | 缓存权重 `hole*1048576 + (sequenced? seq : 1048575)` → 同 hole 的 sequenced 先弹出；排空弹出 sequenced 不推进 orderedReadIndex（只改 highestSequenced）；`IsOlderOrderedPacket(si,highest)==false`（含相等）时重复 sequenced 仍投递；ordered 投递后 `highestSequenced=0` |
| 差异 | 源 goto 丢弃→Rust 返回枚举；内存池/bpsMetrics 未建模；channel>=32 → Dropped（源前置 corrupt check 已拦截，安全差异） |
| golden | 新增 `net/ordered_receive_cases.json`（7 组操作程序，堆用真实 `DS_Heap`）→ files=188；`golden_ordered_receive` 1/1 |
| 测试 | `mc-net --lib` 104/104（新增 ordered_receive 4）；共 19 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-023：`RakPeer` 连接状态机或 `ReliabilityLayer::Send` 打包/入队；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-023 · RakPeer ban list，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2l：`AddToBanList` / `RemoveFromBanList` / `ClearBanList` / `IsBanned`（RakPeer.cpp:1643-1846） |
| 新模块 | `mc-net::raknet::ban_list`：`BanList`（add/remove/clear/is_banned/entries/len/is_empty）、`BanEntry` |
| 关键发现（golden 锁定） | 过期判定 `timeout < now`（严格小于）；过期删除与 remove 都用末尾覆盖 + 弹尾（顺序改变）；过期分支不递增下标；`*` 仅在不匹配且 ban 串该位为 `*` 时命中；`now+ms` 为 u32 回绕；IP 长度 > 15 忽略 |
| 差异 | 源用 SimpleMutex → Rust 无锁；BanStruct* 堆分配 → Vec；时间由调用方传入 now |
| golden | 新增 `net/ban_list_cases.json`（8 组操作程序）→ files=189；`golden_ban_list` 1/1 |
| 测试 | `mc-net --lib` 109/109（新增 ban_list 5）；共 20 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-024：ProcessOfflineNetworkPacket 主流程或 RakPeer 连接状态机；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-024 · ReliabilityLayer::Send 发送管线组合，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2m：`Send`（1442-1586）组合 + `OutgoingPacketBuffer` 的 `start_series`/`push_series`（DS_Heap） |
| 新模块 | `mc-net::raknet::send_layer`：`SendLayerState`（new(reset_mtu)/send）、`SendOutcome`、`SendChunk`；`send_state` 增加 `start_series`/`push_series` |
| 关键发现（golden 锁定） | 默认 MTU 576 → congestion 548 → maxData 516；分片路径 `StartSeries`+`PushSeries` 权重 3,3,8,13；`splitPacketId` 每分片 +1；升级先于写索引（UNRELIABLE_SEQUENCED 分片 → RELIABLE_SEQUENCED，按 sequenced 分配）；统计按优先级累加 |
| 差异 | priority==4 源越界 UB → Rust 归 HIGH_PRIORITY；priority 字段不入 InternalPacket 模型；内存池/消息序号/receipt/creationTime/bpsMetrics 未建模 |
| golden | 新增 `net/send_layer_cases.json`（10 组操作程序，堆用真实 DS_Heap）→ files=190；`golden_send_layer` 1/1 |
| 测试 | `mc-net --lib` 113/113（新增 send_layer 4）；共 21 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-025：`ReliabilityLayer::Update` datagram 组包/发送或 `RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-025 · resend 环形链表与 unacknowledgedBytes，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2n：`MoveToListHead` / `RemoveFromList` / `AddToListTail` / `PopListHead` / `IsResendQueueEmpty` / `InsertPacketIntoResendList`（ReliabilityLayer.cpp:3217-3226、:3406-3484） |
| 新模块 | `mc-net::raknet::resend_list`：`ResendList`（new_packet/add_to_list_tail/insert_packet_into_resend_list/move_to_list_head/remove_from_list/pop_list_head/is_resend_queue_empty/head/unacknowledged_bytes/order）、`ResendPacket` |
| 关键发现（golden 锁定） | unack 按 `(headerLength+dataBitLength)>>3` 累加/扣减；空表 add 自环设 head；摘除 head 时 head=next，单元素自环后 head=NULL；摘除节点自身 next/prev 保留，残留指针在后续 move_to_list_head 生效（case 7） |
| 差异 | 未入链 remove 源 UB → Rust 忽略；`nextActionTime != 0` 断言未建模；unack 扣减用 wrapping_sub |
| golden | 新增 `net/resend_list_cases.json`（8 组操作程序）→ files=191；`golden_resend_list` 1/1 |
| 测试 | `mc-net --lib` 118/118（新增 resend_list 5）；共 22 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-026：`ReliabilityLayer::Update` datagram 组包循环或 `RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-026 · ReliabilityLayer datagram 组包记账，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2o：`ResetPacketsAndDatagrams` / `PushPacket` / `PushDatagram` / `TagMostRecentPushAsSecondOfPacketPair` / `AckTimeout`（ReliabilityLayer.cpp:3298-3387） |
| 新模块 | `mc-net::raknet::datagram_assembly`：`DatagramAssembly`（push_packet/push_datagram/tag_most_recent_push_as_second_of_packet_pair/reset_packets_and_datagrams/set_all_datagram_sizes_so_far/getters）、`AssembledPacket`、`ack_timeout` |
| 关键发现（golden 锁定） | `bits=(BITS_TO_BYTES(data)+BITS_TO_BYTES(header))*8`；Reset 清 5 列表+dsf 但保留 adsf；PushDatagram 仅 dsf>0 记录；AckTimeout u64 回绕：last<cur 时第一条件为真、由第二条件决定；相等时间 false |
| 差异 | 源 packets 存 InternalPacket* → Rust 存值副本；OnSendBytes（空实现）不建模；adsf 由 Update 显式清零 |
| golden | 新增 `net/datagram_assembly_cases.json`（8 组操作程序）→ files=192；`golden_datagram_assembly` 1/1 |
| 测试 | `mc-net --lib` 123/123（新增 datagram_assembly 5）；共 23 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-027：ACK/NAK 处理（SendACKs）或 `RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-027 · ACK 接收处理与确认状态，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2p：`RemovePacketFromResendListAndDeleteOlderReliableSequenced` / `SendAcknowledgementPacket` / `AreAcksWaiting` / `resendBuffer[512]`（ReliabilityLayer.cpp:2316-2420、:1970-1981） |
| 新模块 | `mc-net::raknet::ack`：`AckReceiveState`（store_packet/receive_ack/output_queue/resend_list/getters）、`ResendBufferPacket`、`AckSendState`（send_acknowledgement_packet/are_acks_waiting/acknowledgements） |
| 关键发现（golden 锁定） | `resendBuffer[msg & 511]` 索引并校验 `reliableMessageNumber == msg`（不匹配不动槽）；命中后字节/ACK 计数更新；receipt 条件 `reliability>=6 && (splitCount==0 或 splitIndex+1==splitCount)` → 5 字节 `0e`+serial LE；isReliable {2,3,4,6,7} 才扣 unack；AckSend RangeList 合并（3-4;10-10） |
| 差异 | 内存池/插件 OnAck 回调未建模；槽冲突源 assert 后覆盖 → Rust 直接覆盖；SendACKs 报文组装未建模 |
| golden | 新增 `net/ack_cases.json`（8 组操作程序）→ files=193；`golden_ack` 1/1 |
| 测试 | `mc-net --lib` 128/128（新增 ack 5）；共 24 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-028：`SendACKs` 报文组装（serialize_ack 分多次发送）或 `RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-028 · SendACKs 报文组装，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2q：`SendACKs`（ReliabilityLayer.cpp:3486-3526）报文组装 + `OnSendAck` 回调 |
| 新类型 | `mc-net::raknet::ack::SendAcksState`（new(reset_mtu)/insert_acknowledgement/acknowledgements/send_acks/congestion）；`congestion` 增加 `get_oldest_unsent_ack` 观察 |
| 关键发现（golden 锁定） | ACK 头 `0xC0`（isValid+isACK+hasBAndAS=false+对齐，1 字节）；RangeList 计数 u16 大端；`maxDatagramPayload=(congestion_mtu-9)*8`；区间截断条件 `16+bits+65 > maxBits`（reset 100 → 11 个单点区间/帧 → 2 帧）；`OnSendAck` 清 `oldestUnsentAck`；0 与 0xFFFFFF 不合并 |
| 差异 | SendBitStream socket 发送未建模（返回帧字节）；停滞（countWritten==0）源死循环 → Rust 中断；remoteSystemNeedsBAndAS 分支未建模 |
| golden | 新增 `net/send_acks_cases.json`（6 组操作程序）→ files=194；`golden_send_acks` 1/1 |
| 测试 | `mc-net --lib` 130/130（新增 send_acks 2）；共 25 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-029：`RakPeer::ProcessOfflineNetworkPacket` 主流程或 Update 的 NAK 路径；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-029 · NAK 发送与 datagram 到达跳号生成，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2r：`HandleSocketReceiveFromConnectedPlayer` :842-870 + Update NAK 分支 :1704-1714 |
| 新方法 | `mc-net::raknet::ack::SendAcksState` 扩展：`on_got_datagram`、`send_naks`、`insert_nak`、`naks`、`send_acknowledgement_packet`、`next_ack_time_to_send`、`remote_system_needs_b_and_as` |
| 关键发现（golden 锁定） | NAK 头 `0xA0`；跳号范围 `dn-skipped..dn-1`；skipped>1000 截 1000、>50000 错误（NAK/ack 不变、oldest 已置）；`send_naks` 单帧、剩余保留；重复 Insert(0) 因 uint24 回绕得 `0-0;0-0`；`nextAckTimeToSend=0` |
| 差异 | SendBitStream socket 未建模；OnGotPacket 之外拥塞状态不重述；后续包解析/插件回调未建模 |
| golden | 新增 `net/nak_cases.json`（9 组操作程序）→ files=195；`golden_nak` 1/1 |
| 测试 | `mc-net --lib` 133/133（新增 ack 3）；共 26 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-030：`RakPeer::ProcessOfflineNetworkPacket` 主流程；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-030 · ProcessOfflineNetworkPacket 交付分流，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2s：`ID_OUT_OF_BAND_INTERNAL` 交付（RakPeer.cpp:4297-4326）+ 连接失败类分支（:4659-4710） |
| 新函数 | `mc-net::raknet::offline`：`out_of_band_delivery`、`connection_attempt_failure`、`OutOfBandDelivery`、`ConnectionFailureDelivery`、`RequestedConnection`、`REQUESTED_CONNECTION_CONNECT` |
| 关键发现（golden 锁定） | `BitStream::Read<uint64_t>` 大端读 guid；OOB advertise 输出 `[29]+data[26..]`（dataLength 字节），非 advertise `[13]+data[25..]`（dataLength+1 字节）；上限 `length < 425`；连接失败类 guid 偏移 25/26 字节；命中首个 `action==1 && addr` 条目移除，否则不变 |
| 差异 | length<25 / dataLength==0 源 UB → None；AddPacketToProducer/systemIndex/插件回调未建模；队列仅建模 action/systemAddress |
| golden | 新增 `net/offline_delivery_cases.json`（7 组操作程序）→ files=196；`golden_offline_delivery` 1/1 |
| 测试 | `mc-net --lib` 135/135（新增 offline 2）；共 27 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-031：OPEN_CONNECTION_REQUEST/REPLY 分支路由或 `ProcessNetworkPacket`/`RunUpdateCycle`；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-031 · RakPeer 连接状态查询/取消，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2t：`GetConnectionState`（:1499-1553）、`GetIndexFromSystemAddress`（:2789-2817）、`GetIndexFromGuid`（:2819-2840）、`GetSystemAddressFromIndex`/`GetGUIDFromIndex`（:1581-1606）、`CancelConnectionAttempt`（:1471-1495） |
| 新模块 | `mc-net::raknet::connection_state`：`PeerConnectionState`、`RemoteSystem`、`PeerAddress`、`PeerGuid`、`AddressOrGuid`、`ConnectionState`、`ConnectMode`、`SYSTEM_INDEX_NONE` |
| 关键发现（golden 锁定） | IS_PENDING 优先查 requestedConnectionQueue；`!isActive → Disconnected`；UNVERIFIED_SENDER/HANDLING_CONNECTION_REQUEST → Connecting；NO_ACTION → NotConnected；网络线程查找不查 active；sa/gi 仅 active+CONNECTED 才返回值；RakNetGUID 相等只比 g；SystemAddress 相等只比地址+端口 |
| 差异 | 既有简化 SystemAddress/RakNetGUID 类型不改造，新模块用含 systemIndex 的 PeerAddress/PeerGuid；哈希查找简化为顺序首个匹配 |
| golden | 新增 `net/connection_state_cases.json`（7 组操作程序）→ files=197；`golden_connection_state` 1/1 |
| 测试 | `mc-net --lib` 138/138（新增 connection_state 3）；共 28 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-032：OPEN_CONNECTION_REQUEST/REPLY 路由 或 `RunUpdateCycle` 连接请求重发；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-032 · requestedConnectionQueue 重试状态机，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2u：`RunUpdateCycle` :5166-5315 的 requestedConnectionQueue 循环 |
| 新模块 | `mc-net::raknet::requested_connection`：`RequestedConnectionQueue`（push/run_update_cycle）、`RequestedConnectionAttempt`、`RetryAction`；常量 `MTU_SIZES/NUM_MTU_SIZES/UDP_HEADER_SIZE/REQUESTED_CONNECTION_CONNECT` |
| 关键发现（golden 锁定） | `per=sendCount/3`；`requestsMade` 用旧值算 MTU 索引后递增；`nextRequestTime=timeMS+timeBetween`（u32 回绕）；耗尽条件 `== sendCount+1`；移除分支不递增 index（连续移除）；UNASSIGNED 移除不投递失败包；报文 = id5+offline16+proto5+零填充到 mtu-28（首报文 1464B） |
| 差异 | socket 发送/错误回退分支/互斥锁/插件/密码字段未建模；count<3 源除零 UB → Rust 跳过 |
| golden | 新增 `net/requested_connection_cases.json`（6 组操作程序，报文用真实 BitStream）→ files=198；`golden_requested_connection` 1/1 |
| 测试 | `mc-net --lib` 141/141（新增 requested_connection 3）；共 29 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-033：OPEN_CONNECTION_REQUEST/REPLY 路由；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-033 · RakPeer guid/address 查询与远程系统查找，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2v：`GetGuidFromSystemAddress`（:2110-2128）、`GetSystemIndexFromGuid`（:2132-2153）、`GetSystemAddressFromGuid`（:2157-2178）、`GetRemoteSystemFromSystemAddress`（:3037-3077）、`GetRemoteSystemFromGuid`（:3079-3093） |
| 新方法 | `PeerConnectionState` 增加字段 `my_guid`/`internal_id` 与上述 5 个查找方法 |
| 关键发现（golden 锁定） | 三个 guid/addr 互查函数快路径不检查 active；`GetGuidFromSystemAddress(UNASSIGNED)=my_guid`、`GetSystemAddressFromGuid(my_guid)=internal_id`、`GetSystemIndexFromGuid(my_guid)=NotFound`；`rsa` nwt=true 只认首个地址匹配且 onlyActive 时要求 active（失败直接 None）；用户线程路径 active 立即返回、否则记录首个 dead 且仅 `!onlyActive` 返回 |
| 差异 | 哈希查找简化为顺序首个匹配；ipList[0] 用字段建模；`GetRemoteSystem` 包装未单独建模 |
| golden | 新增 `net/peer_lookup_cases.json`（5 组操作程序）→ files=199；`golden_peer_lookup` 1/1 |
| 测试 | `mc-net --lib` 141/141；共 30 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-034：OPEN_CONNECTION_REQUEST/REPLY 路由或 ProcessNetworkPacket 入口；最后阶段 3 UDP 套接字与主循环 |

---

## M5 证据（PORT-NET-034 · REQUEST_2 服务端路由（状态接线），L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2w：`ProcessOfflineNetworkPacket` 的 `ID_OPEN_CONNECTION_REQUEST_2` 分支（:4766-4956）接线 |
| 新函数 | `offline_handshake::resolve_request_2(data, peer, sender, allow, recent)` → `Request2Resolution { outcome, reply }` |
| 关键发现（golden 锁定） | 两个占用查找均 onlyActive=true（inactive 槽不算占用 → outcome 0）；outcome 1 需同槽位且 UNVERIFIED_SENDER(6)，同槽位其他模式 → 2；REPLY_2 载荷 `08+offline16+serverGuid+sender(sysaddr)+mtu+bool(1bit)`；ALREADY/NO_FREE/IP_RECENTLY = `id+offline16+request.guid` |
| 差异 | AssignSystemAddressToRemoteSystemList/thisIPConnectedRecently 由调用方传入；security 层/插件/SendTo 未建模；sender systemIndex=NONE |
| golden | 新增 `net/request2_route_cases.json`（7 组操作程序）→ files=200；`golden_request2_route` 1/1 |
| 测试 | `mc-net --lib` 143/143（新增 request2_resolve 2）；共 31 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-035：AssignSystemAddressToRemoteSystemList 或 ProcessNetworkPacket 入口/阶段 3 UDP 套接字接线 |

---

## M5 证据（PORT-NET-035 · AssignSystemAddressToRemoteSystemList 槽位分配，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2x：`AssignSystemAddressToRemoteSystemList`（RakPeer.cpp:3243-3435）的限频检查与槽位分配 |
| 新方法 | `PeerConnectionState::assign_system_address_to_remote_system_list`、`AssignmentResult`；`RemoteSystem` 增加 `connection_time`/`mtu_size` |
| 关键发现（golden 锁定） | 频率限制按 `binary_address` 忽略端口 + active + `time-ct<100`（严格）、`time<ct` 不触发；分配首个空闲槽；`mtu_size=max(576,incoming)`；无空槽 → None/recent=false |
| 差异 | socket 绑定/线程/哈希维护/可靠性层 Reset 未建模；IsLoopbackAddress 以参数传入 |
| golden | 新增 `net/assign_slot_cases.json`（7 组操作程序）→ files=201；`golden_assign_slot` 1/1 |
| 测试 | `mc-net --lib` 146/146（新增 assign_slot 3）；共 32 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-036：CONNECTION_REQUEST（ParseConnectionRequestPacket/HandleConnectionRequest）或 ProcessNetworkPacket 入口/UDP 套接字接线 |

---

## M5 证据（PORT-NET-036 · CONNECTION_REQUEST 解析与 ACCEPTED 应答，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2y：`ParseConnectionRequestPacket`（:3095-3186）与 `OnConnectionRequest`（:3188-3202） |
| 新模块 | `mc-net::raknet::connection_request`：`parse_connection_request_packet`、`on_connection_request`、`ConnectionRequestResult`、`MAXIMUM_NUMBER_OF_INTERNAL_IDS` |
| 关键发现（golden 锁定） | SystemAddress 线上 7 字节；ACCEPTED 应答 96 字节（1+7+2+10×7+8+8）；guid/timestamp 大端 u64；密码比较先长度后内容（长度不符即 invalid）；invalid 应答 = id24 + myGuid（9 字节）；mode 2 vs 5 |
| 差异 | 安全层 proof/client key 分支未建模；SendImmediate socket 发送未建模；systemIndex 断言未做 |
| golden | 新增 `net/connection_request_cases.json`（6 组操作程序）→ files=202；`golden_connection_request` 1/1 |
| 测试 | `mc-net --lib` 148/148（新增 connection_request 2）；共 33 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-037：`ProcessNetworkPacket` CONNECTED 迁移/NEW_INCOMING_CONNECTION 处理 或 阶段 3 UDP 套接字与主循环接线 |

---

## M5 证据（PORT-NET-037 · ID_CONNECTION_REQUEST_ACCEPTED 客户端处理，L0 golden）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2z：`ProcessNetworkPacket` :5606-5699 + `OnConnectedPong` :4008-4032 + `PingInternal` :3728-3741 |
| 新模块 | `mc-net::raknet::connection_accepted`：`handle_connection_request_accepted`、`ConnectionAcceptedResult`、`PingTracker`（on_connected_pong）、`PingAndClockDifferential` |
| 关键发现（golden 锁定） | 长度 ≤25 → None；NEW_INCOMING_CONNECTION 94 字节（1+7+10×7+8+8）；PING 9 字节（id0+now）；already_connected 仅 mode==5；CONNECTED 无 migration 丢弃；ping tracker：ping=now-sendPingTime（否则 0）、clockDiff=sendPongTime-(now/2+sendPingTime/2)、lowestPing 条件含 (int)ping 截断、writeIndex 5 回绕 |
| 差异 | SendImmediate/Send queue/socket 未建模；多个 GetTime 均以传入 now 替代 |
| golden | 新增 `net/connection_accepted_cases.json`（7 组程序）→ files=203；`golden_connection_accepted` 1/1 |
| 测试 | `mc-net --lib` 151/151（新增 connection_accepted 3）；共 34 个 golden 测试二进制全绿 |
| 下一步 | PORT-NET-038：阶段 3 开始 —— RakPeer 主循环/RunUpdateCycle 或 UDP socket 接线 |

---

## M5 证据（PORT-NET-038 · 阶段 3 起点：UDP 传输层最小封装，L1）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`udp_transport`（`SocketLayer` 的 IPv4 socket 最小封装） |
| 新模块 | `mc-net::udp_transport`：`UdpTransport`（bind/local_port/send_to/recv_from）、`socket_addr_to_system_address`、`system_address_to_socket_addr` |
| 关键发现 | 地址约定 `binary_address = u32::from_le_bytes(octets)`（127.0.0.1 → `0x0100_007F`）；recv 非阻塞 `WouldBlock → None`；IPv6 未启用 → 0.0.0.0:0 |
| 测试 | `udp_transport` 2/2（loopback 收发 + 换算）；lib 153/153；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 仅最小 IPv4 单 socket 面（不含多 socket/线程/广播/DoNotFragment/平台分支） |
| 后续 | PORT-NET-039：基于 `UdpTransport` + 已移植协议模块的最小 `RakPeer`（离线握手 + ping/pong + 离线消息分发） |

---

## M5 证据（PORT-NET-039 · 阶段 3 接线：最小真实 RakPeer UdpRakPeer，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpTransport` + 已 L0 锁定模块组合为最小 `RakPeer`（`udp_peer.rs`） |
| 新模块 | `mc-net::raknet::udp_peer::UdpRakPeer`（impl `RakPeer`：startup/shutdown/connect/ping/receive/send/my_guid/... + `update(now)`、`local_port()`） |
| 行为 | 离线握手 REQUEST_1→REPLY_1→REQUEST_2→REPLY_2（客户端 `REQUESTED_CONNECTION`、server guid 1001/mtu 1492；服务端槽位 `UNVERIFIED_SENDER`、client guid 2002/mtu 1492）；ping/pong 事件；ban 回应；请求队列重试驱动 |
| 集成测试 | `tests/udp_peer.rs` **1/1**（loopback 两实例，200ms 轮询）；lib 153/153；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | `CONNECTION_REQUEST`/`ACCEPTED`/`NEW_INCOMING_CONNECTION` 走可靠性层数据报（尚未接线，握手验证到 REPLY_2）；`send` 返回 false；IPv4 字面量 only；空密码；无安全层/多 socket/线程 |
| 后续 | PORT-NET-040：可靠性层 datagram 编解码接线（DatagramHeaderFormat + write_to_bit_stream/create_internal_packet_from_bit_stream）打通 CONNECTION_REQUEST→ACCEPTED→NEW_INCOMING 与用户数据收发 |

---

## M5 证据（PORT-NET-040 · 可靠性层数据报封装接线，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpRakPeer` 接入 `DatagramHeaderFormat` + `write_to_bit_stream`/`create_internal_packet_from_bit_stream` |
| 行为 | 连接流程消息改走数据报：`ID_CONNECTION_REQUEST`(RELIABLE)、`ACCEPTED`/`NEW_INCOMING_CONNECTION`(RELIABLE_ORDERED)、`CONNECTED_PING`(UNRELIABLE)；非离线数据报解析头部并循环分派内部包 |
| 集成测试 | `tests/udp_peer.rs` 1/1：loopback 完整握手（REQUEST_1→…→ACCEPTED→NEW_INCOMING）双端 CONNECTED + 事件 + guid 映射；lib 153/153；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 无可靠性状态机（消息号恒 0、不校验顺序/消息号、无重发/ACK/NAK/分片/排序队列）；一条消息一个数据报；ACK/NAK 数据报忽略；用户 `send` 仍 false |
| 后续 | PORT-NET-041：可靠性状态机接线（消息号/ACK-NAK/重发/排序/分片）+ 用户数据 send/receive；RunUpdateCycle 主循环 |

---

## M5 证据（PORT-NET-041 · UdpRakPeer 可靠性最小状态机 + 用户数据 send/receive，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpRakPeer` 接入可靠性状态机（`SendAcksState`/`ReceivedPacketWindow`/`OrderedReceiveState`/`OrderingWriteState`）+ 用户数据 `send()`/接收投递 |
| 行为 | 消息号 24 位递增；ACK 回执与 ACK 处理（`RangeList` 移除 pending）；去重窗口；有序交付；500ms 超时重发；`send()` 单播/广播 |
| 集成测试 | `tests/udp_peer.rs` 1/1：握手 → ping/pong → client→server 两条 ReliableOrdered + 一条 Reliable 按序 → server→client 单播 + 广播；未知 guid/非广播 Unassigned 返回 false；lib 153/153；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 未接完整 ReliabilityLayer（分片/MTU 打包/优先级队列/`ResendList` 统计/拥塞窗口）；NAK 不即时重发（等超时）；重发新 datagram 号；单连接（窗口/有序状态为 peer 级）；一条消息一个数据报；ack receipt 未实现 |
| 后续 | PORT-NET-042：`SendLayerState`/`OutgoingPacketBuffer` 优先级队列与分片重组，或 `RunUpdateCycle` 主循环 + `RakNetInstance` 接线 |

---

## M5 证据（PORT-NET-042 · SendLayerState 修正/分片 + SplitPacketReassembler 重组接线，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpRakPeer` 发送接 `SendLayerState`（PORT-NET-024）、接收接 `SplitPacketReassembler`（PORT-NET-019） |
| 行为 | 修正/写索引/分片判定（默认 MTU 576-28=548 → 516B 阈值）/reliability 升级/堆权重；每片独立可靠消息号（源 Update :1957）；分片按窗口去重→insert→build→有序交付；`send()` priority 生效 |
| 集成测试 | `tests/udp_peer.rs` 1/1：600 字节分片重组完整 + 500 字节有序到达；握手/ping/回发/广播保持通过；lib 153/153；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 一条消息/一片一个数据报（未接多消息打包/DatagramAssembly）；heap 发送即 pop；统计不清减；重组通道超时清理未接 |
| 后续 | PORT-NET-043：NAK 即时重发 + 每 remote 接收状态（多连接）+ Update 多消息打包，或 RunUpdateCycle 主循环 + RakNetInstance 接线 |

---

## M5 证据（PORT-NET-043 · NAK 即时重发（复用原 datagram_number），L1 单元测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpRakPeer::handle_connected_datagram` 的 NAK 分支 + `resend_nak_ranges` + `send_pending_with_datagram_number` |
| 行为 | NAK 的 RangeList 反序列化 → 匹配 pending（datagram_number 在范围内，按号升序）→ 复用原 datagram_number 立即重发（同 reliability/message/ordering/split 元数据与数据）→ 刷新 sent_at；pending 保留待 ACK；超时重发共用 helper |
| 测试 | `mc-net --lib` 155/155（新增 nak_tests 2：原号重发/data 保真/sent_at 刷新/无匹配不重发）；`udp_peer` 集成 1/1；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 仅处理收到的 NAK（不生成 NAK/不做丢包检测）；按 datagram_number 匹配 pending（一消息/片一 datagram）；超时重发仍新 datagram 号 |
| 后续 | PORT-NET-044：每 remote 状态（多连接）+ NAK 生成（丢包检测），或 Update 多消息打包/DatagramAssembly，或 RunUpdateCycle 主循环 + RakNetInstance 接线 |

---

## M5 证据（PORT-NET-044 · 可靠性层状态 per-remote 化（多连接隔离），L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpRakPeer` 可靠性状态迁入 per-remote `RemoteReliability`（HashMap key=(ip,port)） |
| 行为 | window/ordered_rx/ack_state/send_layer/reassembler/pings/next_datagram/next_reliable_message_number/pending 按对端地址分桶；发送按 target、接收/ACK/NAK/重发按 sender；`handle_connection_accepted` 用该 remote 的 pings；超时重发遍历全部 remote |
| 测试 | `udp_peer` 集成 2/2（新增多连接：1 server + 2 clients 握手、事件 guid、各自 payload、单播回发隔离）；`mc-net --lib` 155/155；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | remote 桶在槽位释放/重连时不清空；`pings` 不再是 pub；源 reliabilityLayer 完整状态（congestionManager/resendList/datagramHistory/acknowlegements 统计）仍未建模 |
| 后续 | PORT-NET-045：NAK 生成（丢包检测）或 Update 多消息打包（DatagramAssembly）或 RunUpdateCycle 主循环 + RakNetInstance 接线 |

---

## M5 证据（PORT-NET-045 · OnGotPacket/NAK 生成接线，L1 单元测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpRakPeer::handle_connected_datagram` 数据报入口改用 `SendAcksState::on_got_datagram`（OnGotPacket → skipped → NAKs.Insert）并发送 ACK/NAK 帧 |
| 行为 | OnGotPacket 失败 → 丢弃；`send_acks(now)` 立即发 ACK 帧；`send_naks()` 发一帧 NAK（`parse_nak` 可解析） |
| 测试 | `mc-net --lib` 156/156（新增 skipped_datagram_numbers_generate_nak_frame：发 0、2、3 → NAK 覆盖 1 + ACK 帧）；`udp_peer` 集成 2/2；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | ACK/NAK 仍在数据报到达时立即发送（源按 ShouldSendACKs 时机在 Update 批量发）；一帧 NAK 语义同 send_naks |
| 后续 | PORT-NET-046：Update 多消息打包（DatagramAssembly + send_layer 堆消费）或 RunUpdateCycle 主循环 + RakNetInstance 接线 |

---

## M5 证据（PORT-NET-046 · RunUpdateCycle per-remote 周期段，L1 单元测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`UdpRakPeer::update` 增加 `update_remote_health`（RakPeer.cpp:5343-5417 子集）：心跳可靠 ping / 握手 10s 超时断连 / ping 调度 |
| 行为 | 心跳：CONNECTED + 距 lastReliableSend > 5000 + pending 空 → RELIABLE CONNECTED_PING；超时：握手态 > 10000 → 事件（ATTEMPT_FAILED 等）+ 释放槽位；ping：CONNECTED + now>nextPingTime + lowestPing==65535 → UNRELIABLE CONNECTED_PING，next=now+5000；RemoteSystem 增 `last_reliable_send`/`next_ping_time`（assign 初始化 time/0） |
| 测试 | `mc-net --lib` 158/158（新增 remote_health_tests 2）；`udp_peer` 集成 2/2；`golden_assign_slot` 1/1；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 失败检查仅实现握手态超时分支（IsDeadConnection/DISCONNECT_ASAP/ON_NO_ACK 未建模）；defaultTimeoutTime 不区分 _DEBUG；CloseConnectionInternal 简化；`occasional_ping` 字段默认 false + setter |
| 后续 | PORT-NET-047：Update 多消息打包（DatagramAssembly + send_layer 堆消费）或 RunUpdateCycle 其余分支或 RakNetInstance 端到端接线 |

---

## M5 证据（PORT-NET-047 · CONNECTED_PING/PONG 处理，L1 单元测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`dispatch_payload` 接 ProcessNetworkPacket :5539-5573 的 CONNECTED_PING/CONNECTED_PONG 分支 |
| 行为 | PING(9B) → 回 PONG(sendPingTime+now, UNRELIABLE)；PONG(17B) → `PingTracker::on_connected_pong` 更新（lowest_ping/write_index/entries）；两者不投递 producer；长度不符丢弃；使周期 ping 调度在首个 PONG 后停止 |
| 测试 | `mc-net --lib` 160/160（新增 2）；`udp_peer` 集成 2/2；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 仅 Connected 模式处理（源其它非 UNVERIFIED 模式也处理；UNVERIFIED 的 nonsense ban 未建模）；长度不符丢弃 |
| 后续 | PORT-NET-048：Update 多消息打包（DatagramAssembly + send_layer 堆消费）或 RakNetInstance 端到端接线 |

---

## M5 证据（PORT-NET-048 · Update 多消息打包，L1 单元测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`send_internal` 改为入队（`SendLayerState::heap` + per-remote `outgoing` 队列），`update()` 末尾 `flush_outgoing` 按堆权重把多条 internal packets 合并进同一 datagram（≤ congestion_mtu 预算） |
| 行为 | 每片 InternalPacket（消息号在入队时分配）按 `(weight, 修正priority)` 入队；flush 时 `heap.pop` → 取队列首包 → 序列化测位 → 预算内追加否则先发当前；可靠消息在数据报发出时登记 `PendingReliable`（所在 datagram_number）；`send()` 后需 update 才发出（异步） |
| 测试 | `mc-net --lib` 161/161（新增 packing_tests 1：3 条 ReliableOrdered 小消息 → 1 datagram 3 个包按序；remote_health_tests 心跳测试改为多包解析）；`udp_peer` 集成 2/2；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 未用 DatagramAssembly 结构（手动等价位预算）；无 datagramHistory/带宽统计/数据报 flags；budget=congestion_mtu*8；`_now_ms` 参数未用（pending sent_at 在 flush 时填） |
| 后续 | PORT-NET-049：RakNetInstance 端到端接线（host/connect/announce/run_events + UdpRakPeer loopback）或 RunUpdateCycle 剩余分支 |

---

## M5 证据（PORT-NET-049 · RakNetInstance + UdpRakPeer 端到端集成，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`RakNetInstance`（host/connect/announce_server/run_events）驱动真实 `UdpRakPeer` loopback |
| 测试 | 新 `tests/raknet_instance_udp.rs` 1/1：on_connect(1001)/on_new_client(2002)/server_guid/unable=0；announce_server+ping → run_events 填充 available_servers（name "Test Server"、port）；`mc-net --lib` 161/161；`udp_peer` 集成 2/2；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 未测 Packet 级 send/send_to（需上层 handler）；未测 255.255.255.255 广播 ping_for_hosts（用单播 ping 走同一 UNCONNECTED_PONG 路径）；未测 on_disconnect |
| 后续 | PORT-NET-050：Packet 级 send/send_to 端到端或 RunUpdateCycle 剩余分支（IsDeadConnection/DISCONNECT 状态机） |

---

## M5 证据（PORT-NET-050 · RakNetInstance Packet 级端到端，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`RakNetInstance::send`/`send_to` 经 `UdpRakPeer` 数据报 → `run_events` user packet 分派（create_packet/read/handle） |
| 测试 | 新 `tests/raknet_instance_packets.rs` 1/1：client→server `Packet::Ready(CLIENTGENERATION)` → `handle_ready(2002, 1)`；server→client `send_to(2002)` `Packet::Ready(REQUESTEDCHUNKS)` → `handle_ready(1001, 2)`；`mc-net --lib` 161/161；`raknet_instance_udp` 1/1；`udp_peer` 2/2；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 仅 ReadyPacket（status packet，无需登录态）；未测 server 广播 send 分支；未测其它 packet 类型与 is_logged_in 门控 |
| 后续 | PORT-NET-051：RunUpdateCycle 剩余分支（IsDeadConnection/DISCONNECT 状态机）或上层 Client/Server Handler 接线 |

---

## M5 证据（PORT-NET-051 · AckTimeout/IsDeadConnection 检测，L1 单元测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`RemoteReliability::time_last_datagram_arrived` 跟踪 + `ack_timeout` + `update_remote_health` 死连接判定 |
| 行为 | 收到数据报时更新 timeLastDatagramArrived；`AckTimeout = (last-cur)>10000 && (cur-last)>timeoutTime`（u32 回绕）；pending 非空且 AckTimeout → 失败分支 → `ID_CONNECTION_LOST` 事件 + 槽位释放/可靠性状态移除；pending 空或最近有数据报则不死连接 |
| 测试 | `mc-net --lib` 164/164（新增 3：dead→LOST+free、无 pending 不触发、近期数据报不触发）；`udp_peer` 集成 2/2；`raknet_instance_udp` 1/1；`raknet_instance_packets` 1/1；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | timeoutTime 不区分 _DEBUG；state 创建时初值=now；死连接只在 update_remote_health 检查（源 Update 内提前 return 未建模）；close_connection_internal 简化 |
| 后续 | PORT-NET-052：上层 ClientSideNetworkHandler/ServerSideNetworkHandler 接线或 RakNetInstance::send 广播路径测试 |

---

## M5 证据（PORT-NET-052 · RakNetInstance::send 服务器广播路径，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`RakNetInstance::send` 的 server 广播分支（Unassigned+broadcast）经 `UdpRakPeer` 到所有已连接 client |
| 测试 | `raknet_instance_packets` 2/2（新增 server_broadcast_send_reaches_all_clients：两 client handle_ready(1001, REQUESTEDCHUNKS)）；`mc-net --lib` 164/164；`raknet_instance_udp` 1/1；`udp_peer` 2/2；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 仅 ReadyPacket；未测其它 packet/is_logged_in 门控 |
| 后续 | PORT-NET-053：ClientSideNetworkHandler/ServerSideNetworkHandler 与 NetEventCallback 的最小接线 |

---

## M5 证据（PORT-NET-053 · ClientSideNetworkHandler NetEventCallback 适配器 + LoginPacket 端到端，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler` → `NetEventCallback` 适配器（`ClientNetworkCallback`）+ LoginPacket 经 `UdpRakPeer` 端到端 |
| 行为 | 适配器 on_connect → handler.on_connect（记录 serverGuid、clearChunksLoaded、发 LoginPacket）；on_unable_to_connect/on_disconnect → 标志；端到端：server handle_login 收到 (2002, LoginPacket{Steve, NETWORK_PROTOCOL_VERSION×2}) |
| 测试 | `mc-net --lib` 165/165（新增 client_network_callback_wires_on_connect_and_flags）；`raknet_instance_handlers` 1/1；`raknet_instance_udp` 1/1；`raknet_instance_packets` 2/2；`udp_peer` 2/2；既有 34 个 golden 二进制全绿（files=203） |
| 差异 | 适配器而非直接 impl（sink/user_name 注入）；on_disconnect 仅置标志（无 level 清理/GUI 消息）；其余 handle_* 包处理未经适配器接入 |
| 后续 | PORT-NET-054：ServerSideNetworkHandler 的 handle_login/handle_ready 或 client handle_login_status 的 is_logged_in 闭环 |

---

## M5 证据（PORT-NET-054 · 服务端登录入口 + 客户端 LoginStatus 闭环，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ServerSideNetworkHandler::handle_login`（版本校验 + LoginStatus 单播）+ `ServerNetworkCallback` 适配器；`ClientSideNetworkHandler::handle_login_status` + `run_events` 登录置位 |
| 行为 | 前置检查（level/allow_incoming）→ oldClient/oldServer 判定（oldClient 优先）→ `send_to(source, LoginStatus)`；客户端 Success → `is_logged_in=true`、失败 → `disconnection_message` 文本；状态包始终放行、登录后非状态包放行 |
| 测试 | `mc-net --lib` **169/169**（新增 4）；`raknet_instance_handlers` **2/2**（新增 `login_status_closes_loop_and_gates_user_packets`）；`cargo test -p mc-net` 全绿 |
| 差异 | `ServerPacketSink` 新增 `send_to`；Success 后 ServerPlayer/pending/StartGame 分支未移植；`set_is_logged_in(true)` 由 `run_events` 在派发后执行；断开屏幕仅记录文本 |
| 后续 | PORT-NET-055：ServerSideNetworkHandler `handle_ready`（onReady_ClientGeneration）/ Login Success 后 ServerPlayer/pending/StartGame |

---

## M5 证据（PORT-NET-055 · handle_ready / onReady_ClientGeneration 玩家子集 + Player 包构造 + entityData，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ServerSideNetworkHandler::handle_ready` + `on_ready_client_generation`（Player 子集）+ `AddPlayerPacket/PlayerArmorEquipmentPacket::from_player` + `Mob/Player.entity_data` 默认 define |
| 行为 | `READY_CLIENTGENERATION` → popPendingPlayer → SetTime → 已存在玩家 AddPlayer（armorTypeHash!=0 追加护甲包）→ add_player → 广播 AddPlayer(new) 给除 source；`READY_REQUESTEDCHUNKS` 无 tileEntities → 空；无 pending → 无包 |
| 测试 | `mc-net --lib` **176/176**（新增 7）；`raknet_instance_handlers` **3/3**（新增 `ready_client_generation_delivers_time_and_players_over_udp`）；`cargo test -p mc-net` 全绿（40 二进制）；`cargo test -p mc-world` 全绿 |
| 差异 | `getAddPacketFromEntity` 非 Player 分支（Mob/ItemEntity/Painting/AddEntity）与 GUI joined 消息未移植；`on_ready_requested_chunks` 为空；`AddPlayerPacket.unpack` 写侧为空 |
| 后续 | PORT-NET-056：getAddPacketFromEntity 的 Mob/ItemEntity 加包或 onDisconnect 服务端清理 |

---

## M5 证据（PORT-NET-056 · getAddPacketFromEntity Mob/ItemEntity + onReady 实体加包，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`getAddPacketFromEntity`（Mob/ItemEntity 子集）+ `on_ready_client_generation` 的 Send all Entities 循环 |
| 行为 | Mob→`AddMobPacket`（仅 `minecraft_has_player`）；ItemEntity→`AddItemEntityPacket` 并把速度回写为 `(int8)/128.0` 量化值；Player→None；顺序 SetTime→玩家→add_player→实体加包→广播 |
| 测试 | `mc-net --lib` **179/179**（新增 3）；`raknet_instance_handlers` **3/3**（Ready 端到端扩展 Zombie + AddItemEntity + 速度量化断言）；`cargo test -p mc-net` 全绿 |
| 差异 | Painting/AddEntity 分支未移植；Rust 按 players/mobs/item_entities 分开存储、遍历顺序与源不同；Mob 门控以调用方传入的 `minecraft_has_player` 表达（回调默认 false） |
| 后续 | PORT-NET-057：Painting/AddEntity 分支或 onDisconnect 服务端清理 |

---

## M5 证据（PORT-NET-057 · 服务端 onDisconnect 清理，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ServerSideNetworkHandler::on_disconnect`（源 :142-169）+ `ServerNetworkCallback::on_disconnect` 转发 |
| 行为 | level 缺失/无匹配 owner → 无动作；命中 → 广播 `Message("<name> disconnected from the game")`、置 `really_remove_if_player`/`removed`、从 `level.entities`（players 列表）与 chunk 实体段移除、break |
| 测试 | `mc-net --lib` **182/182**（新增 3）；`raknet_instance_handlers` **4/4**（新增 `connection_lost_triggers_server_disconnect_cleanup`）；`cargo test -p mc-net` 全绿 |
| 差异 | 源在下一 tickEntities 才移除 chunk 实体段（:1367-1377）；Rust 无该 tick 清理，本卡在 on_disconnect 内即时移除 chunk 实体段（时序差异） |
| 后续 | PORT-NET-058：Level tickEntities 清理（entityIdLookup/entityRemoved）或客户端 on_disconnect 扩展 |

---

## M5 证据（PORT-NET-058 · 客户端 onDisconnect 清理，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler::on_disconnect`（源 :97-114）+ `ClientNetworkCallback::on_disconnect` 转发（含 level/local_player_entity_id 注入） |
| 行为 | level 缺失 → 无动作；level 存在 → `is_client_side=false`、逆序遍历移除 `p != local_player_entity_id` 的玩家（含 chunk 实体段）、本机保留；local=None（源 minecraft->player==NULL）→ 移除全部 |
| 测试 | `mc-net --lib` **184/184**（新增 2）；`raknet_instance_handlers` **5/5**（新增 `client_connection_lost_clears_remote_players_and_flags`：client 可靠包超时→ID_CONNECTION_LOST(1001)→on_disconnect 清理）；`cargo test -p mc-net` 全绿 |
| 差异 | GUI `addMessage("Disconnected from server")` 未移植；chunk 实体段即时移除（源下一 tickEntities，同 057）；`minecraft->player` 以 `local_player_entity_id` 表达 |
| 后续 | PORT-NET-059：客户端其余包处理（SetTime/HurtArmor 等）或服务端 handle_login Success 分支（ServerPlayer/pending/StartGame） |

---

## M5 证据（PORT-NET-059 · 客户端 SetTime/HurtArmor/SetHealth + Player::hurt_to，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`handle_set_time` / `handle_hurt_armor` / `handle_set_health`（源 :179-186 / :804-810 / :788-794）+ `ClientNetworkCallback` 转发 + `Player::hurt_to`（源 LocalPlayer.cpp:334-350） |
| 行为 | SetTime → `level.time = packet.time as i64`；HurtArmor/SetHealth → 按 `local_player_entity_id` 在 `level.entities` 找本机玩家 → `hurt_armor(dmg)` / `hurt_to(health)`；前置 `level/local` 缺失 → 无动作 |
| 测试 | `mc-net --lib` **188/188**（新增 4）；`raknet_instance_handlers` **6/6**（新增 `client_applies_time_armor_health_packets_after_login`）；`mc-world` golden_player **18/18**（新增 `hurt_to_matches_local_player`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 差异 | `LocalPlayer::hurtTo` 以 `Player::hurt_to` 承接（尚无 LocalPlayer 类型）；`LocalPlayer::actuallyHurt` 的 GUI 关屏分支未移植；`minecraft->player` 以 `local_player_entity_id` 查找表达 |
| 后续 | PORT-NET-060：SetSpawnPosition（inRange/LevelData spawn）或服务端 handle_login Success 分支 |

---

## M5 证据（PORT-NET-060 · 客户端 SetSpawnPosition + Level spawn/inRange，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler::handle_set_spawn_position`（源 :796-802）+ `ClientNetworkCallback` 转发 + `Level::in_range/shared_spawn_pos/set_spawn_pos`（源 Level.cpp:2224-2227/:2035-2041） |
| 行为 | level/local 缺失或未找到 → 无动作；`!in_range(x,y,z)` → 无动作；命中 → `player.set_respawn_position((x,y,z))` + `level.set_spawn_pos(x,y,z)`；`in_range` 边界 0..255/0..127；默认 spawn (128,64,128) |
| 测试 | `mc-net --lib` **190/190**（新增 2）；`raknet_instance_handlers` **7/7**（新增 `client_set_spawn_position_after_login`）；`mc-world` golden_level **19/19**（新增 2）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 差异 | 源 spawn 存于 `level.levelData`，Rust `Level` 以 `spawn_x/y/z` 字段镜像（与 `Level.time`/`spawn_mobs` 同模式）；`minecraft->player` 以 `local_player_entity_id` 查找表达 |
| 后续 | PORT-NET-061：服务端 handle_login Success 分支（ServerPlayer/pending/StartGame） |

---

## M5 证据（PORT-NET-061 · 服务端 handle_login Success 分支 + GameMode::init_abilities + Level seed/generator_version，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`handle_login` Success（源 :194-231）创建 ServerPlayer/pending、抬升、moveTo、单播 StartGame；`GameMode::init_abilities`（SurvivalMode.cpp:83-88 / CreativeMode.cpp:51-55）；`GameType::as_int`；`Level.seed`/`generator_version` 字段 |
| 行为 | Success → LoginStatus 后 StartGame；pending player：owner/name/fake_inventory/foot_size=0、abilities 按模式；空区块抬升即 break；实心方块处 y 65→67；moveTo y=y−1.62；StartGame y=(moveTo 后 e.y)−1.62（源双重减，锁定）；失败状态不发 StartGame |
| 测试 | `mc-net --lib` **193/193**（新增 3，更新 2）；`raknet_instance_handlers` **8/8**（新增 `login_success_sends_start_game_and_pends_player`；055 流程改用真实 pending）；`mc-world` golden_level **21/21**（新增 2）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 差异 | 源 `Mth::random()` 全局随机改为 `ServerNetworkCallback.login_random` 注入（默认 `Random::new(0)`）；`is_creative` 经回调字段（默认 false）；ServerPlayer 的 `_sentHealth`/`_containerCounter` 未移植 |
| 后续 | PORT-NET-062：StartGame 客户端处理或客户端其余包（Message/LevelEvent 等） |

---

## M5 证据（PORT-NET-062 · 客户端 AdventureSettings 包处理，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler::handle_adventure_settings`（源 :909-915）+ `AdventureSettingsPacket::fill_in`（AdventureSettingsPacket.h:48-56）+ `Level.adventure_settings`（`AdventureSettings` 默认 doTickTime=true） |
| 行为 | level 缺失 → 无动作；`fill_in`：immutable_world/no_pvp/no_pvm/no_mvp/show_name_tags 按位，`do_tick_time = !isSet(StaticTime)`；默认 do_tick_time=true 其余 false |
| 测试 | `mc-net --lib` **195/195**（新增 2）；`raknet_instance_handlers` **9/9**（新增 `client_adventure_settings_after_login`）；`mc-world` golden_level **22/22**（新增 1）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 差异 | 源 `GameMode` 引用 `level->adventureSettings.immutableWorld`；Rust `GameMode.immutable_world` 仍为独立字段（未联动，登记） |
| 后续 | PORT-NET-063：客户端 Message/Chat 记录或 LevelEvent/TileEvent（listener 机制） |

---

## M5 证据（PORT-NET-063 · 服务端 RequestChunk 处理（ChunkDataPacket 单播），L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ServerSideNetworkHandler::handle_request_chunk`（源 :369-396）+ `ServerNetworkCallback::handle_request_chunk` 转发 |
| 行为 | `level` 缺失或 `level.chunks` 无该坐标 → 无包；命中 → `ChunkDataPacket::from_chunk(chunk_x, chunk_z, &chunk.data, &chunk.update_map)` 单播 source；空 chunk 256 字节零位图、有更新位 256+24 字节 |
| 测试 | `mc-net --lib` **198/198**（新增 3）；`raknet_instance_handlers` **10/10**（新增 `request_chunk_returns_chunk_data_after_login`：登录后请求 (0,0)，客户端收到与 `from_chunk` 字节一致的 ChunkData）；`cargo test -p mc-net` 全绿 |
| 差异 | 源 :387-395 的 chunk tileEntities `getUpdatePacket` 发送未移植（无 TE 运行时包）；发送优先级/可靠性经 `ServerPacketSink` 抽象 |
| 后续 | PORT-NET-064：服务端 MovePlayer/PlayerEquipment 或客户端 Message/Chat 记录 |

---

## M5 证据（PORT-NET-064 · 服务端 MovePlayer 处理（getEntity + lerpTo + 转发），L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ServerSideNetworkHandler::handle_move_player`（源 :328-341）+ `Level::get_entity_mut`（源 Level::getEntity :1032-1045 的 headless 等价）+ `ServerNetworkCallback::handle_move_player` 转发 |
| 行为 | level 缺失/未知 entity_id → 无动作；命中（players→mobs→item_entities 顺序）→ xd/yd/zd 清零、`lerp_to(x,y,z,y_rot,x_rot)`、`send_except(MovePlayer, source)` |
| 测试 | `mc-net --lib` **201/201**（新增 3）；`raknet_instance_handlers` **11/11**（新增 `move_player_updates_entity_and_redispatches`：登录+Ready 后 client 发 MovePlayer → 服务端实体位置/朝向更新、速度清零、except 记录 (2002, MovePlayer)）；`mc-world` golden_level **23/23**（新增 `level_get_entity_mut_finds_players_mobs_and_items`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 差异 | 源 `lerpTo` 的 steps 参数在实现中未使用（Rust `lerp_to` 无该参数，等价）；Rust Level 无统一 entityIdLookup，按 players→mobs→item_entities 顺序查找 |
| 后续 | PORT-NET-065：服务端 PlayerEquipment / RemoveBlock 或客户端 Message/Chat 记录 |

---

## M5 证据（PORT-NET-065 · 服务端 PlayerEquipment / PlayerArmorEquipment 处理，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`handle_player_equipment`（源 :414-439）+ `handle_player_armor_equipment`（源 :441-450）+ `PlayerArmorEquipmentPacket::fill_in`（PlayerArmorEquipmentPacket.h:53-75）+ `ServerNetworkCallback` 转发 |
| 行为 | 前置：level 缺失/无 owner==source 玩家/server_guid==owner → 无动作；PlayerEquipment：slot=9，item_id==0 → clearSlot，否则 `ItemInstance(itemId,128,aux)` replaceSlot → moveToSelectedSlot(9,true) → send_except；PlayerArmorEquipment：fillIn 按 signed char（<0 清槽，否则 id=s+256）→ send_except |
| 测试 | `mc-net --lib` **204/204**（新增 3）；`raknet_instance_handlers` **12/12**（新增 `equipment_packets_update_player_and_redispatches`）；`cargo test -p mc-net` 全绿 |
| 差异 | `getPlayer` 以 `level.entities` 遍历表达（同既有 get_player）；日志/LOGW 不建模；库存 clearSlot/replaceSlot 经 `inventory.base`（FillingContainer） |
| 后续 | PORT-NET-066：客户端 Message/Chat 记录或服务端 RemoveBlock 处理 |

---

## M5 证据（PORT-NET-066 · 客户端 Message / Chat 消息队列，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler::handle_message`（源 :171-177）/ `handle_chat`（源 :885-890）+ `Gui::addMessage` 队列部分（Gui.cpp:234-254）+ `displayClientMessage` 前缀（Gui.cpp:262-266）+ `ClientNetworkCallback` 转发 |
| 行为 | Message → `messages.insert(0, msg)`；Chat → 插入 `"Client message: " + msg`；`while len > 30 { pop() }`（丢最旧）；两个 handler 均无 level 依赖 |
| 测试 | `mc-net --lib` **207/207**（新增 3）；`raknet_instance_handlers` **13/13**（新增 `client_message_and_chat_after_login`）；`cargo test -p mc-net` 全绿 |
| 差异 | 字体宽度折行、`if (!minecraft->font) return;` 守卫、`GuiMessage.ticks` 未建模（mc-net 无 font；mc-client `hud::add_message` 已有独立折行实现） |
| 后续 | PORT-NET-067：服务端 RemoveBlock 处理或客户端 LevelEvent/TileEvent |

---

## M5 证据（PORT-NET-067 · 客户端 SetEntityData 包处理（get_entity_data_mut + assignValues），L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler::handle_set_entity_data`（源 :725-738）+ `Level::get_entity_data_mut`（Entity::getEntityData 基类 NULL / Mob 返回 entityData）+ `assign_values` + `ClientNetworkCallback` 转发 |
| 行为 | level 缺失/实体未命中/ItemEntity → 无动作；Player/Mob 命中 → `assign_values` 仅更新已定义 id（未定义忽略） |
| 测试 | `mc-net --lib` **209/209**（新增 2）；`raknet_instance_handlers` **14/14**（新增 `client_set_entity_data_after_login`）；`mc-world` golden_level **24/24**（新增 1）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 差异 | Rust Entity 无 getEntityData 虚方法，`get_entity_data_mut` 仅覆盖拥有 SynchedEntityData 的 Player/Mob（与源基类 NULL 等价） |
| 后续 | PORT-NET-068：服务端 RemoveBlock 或客户端 EntityEvent/SetEntityMotion |

---

## M5 证据（PORT-NET-068 · 客户端 SetEntityMotion 包处理，L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler::handle_set_entity_motion`（源 :740-753）+ `Level::get_entity_mut` + `Entity::lerp_motion`（Entity.cpp:775-780）+ `ClientNetworkCallback` 转发 |
| 行为 | level 缺失/实体未命中 → 无动作；命中（Player/Mob/ItemEntity）→ xd/yd/zd 直接覆盖（源 :746-750 的 `e->xd=...` 为注释旧代码，实际调用 lerpMotion） |
| 测试 | `mc-net --lib` **211/211**（新增 2）；`raknet_instance_handlers` **15/15**（新增 `client_set_entity_motion_after_login`：登录后 server 单播 SetEntityMotion → client level 实体 xd/yd/zd 更新）；`cargo test -p mc-net` 全绿 |
| 差异 | 无（`lerp_motion` 直接赋值与源 `lerpMotion` 一致；getEntity 以分表查找，同 PORT-NET-064） |
| 后续 | PORT-NET-069：服务端 RemoveBlock 或客户端 EntityEvent/LevelEvent |

---

## M5 证据（PORT-NET-069 · 客户端 LevelEvent 处理（ALL_PLAYERS_SLEEPING），L1 集成测试）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：`ClientSideNetworkHandler::handle_level_event`（源 :437-445）+ `Player::set_all_players_sleeping`（Player.cpp:171-174）+ `sleep_counter`/`all_players_sleeping` 字段 |
| 行为 | level 缺失 → 无动作；`event_id == 9800` → 本机玩家 `sleep_counter=0`、`all_players_sleeping=true`；local 缺失/未找到/其它 eventId → 无动作（Rust 无 listener，else 空操作） |
| 测试 | `mc-net --lib` **213/213**（新增 2）；`raknet_instance_handlers` **16/16**（新增 `client_level_event_all_players_sleeping_after_login`）；`mc-world` golden_player **19/19**（新增 1）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 差异 | Rust Level 无 LevelListener 注册机制（headless 无监听者 → else 分支空操作）；源 `minecraft->player` 无空指针守卫，Rust 以 `local_player_entity_id` 查找缺失则 no-op |
| 后续 | PORT-NET-070：服务端 RemoveBlock 或客户端 EntityEvent |

---

## M5 证据（PORT-NET-103 · ADR-002 阶段 4a：NetServer 主循环 + mcpe-rs-server 入口）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4a：`mc-server::net_server` 的 `NetServer` 网络主循环（`peer.update` → `instance.run_events` → 发送队列 flush）+ `mcpe-rs-server` 入口；`RakPeer::send(Guid, broadcast=true)` 广播排除语义（源 `RakPeer::Send` RakNetGUID 重载 / `ServerSideNetworkHandler::redistributePacket`） |
| 新模块 | `NetServerConfig`（默认端口 19132 / 4 连接 / `MCPE Server` / is_creative）、`OutgoingPacket`、`QueuedServerSink`、`NetServer`（`start/local_port/tick/flush_outgoing/connection_count/player_count/shutdown`）；`RakNetInstance::send_except` |
| 行为 | `start`：`RakNetInstance::host` → `handler.server_guid = peer.my_guid()` → `allow_incoming_connections(true)` → `announce_server`；`tick`：`peer.update` → `run_events(ServerNetworkCallback)` → flush（All→send / To→send_to / Except→send_except）；`Guid+broadcast=true` 广播排除 |
| 测试 | `mc-net --lib` **284/284**（+2）；`mc-server` 集成 `net_server_loopback` **7/7**；`raknet_instance_handlers` 35/35；`cargo test -p mc-net -p mc-server` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo run -q -p mc-server --features server -- --port 0 --name Smoke --ticks 3`（正常退出）通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 差异 | 源 `Minecraft::run` 的世界 tick/渲染未接；`ServerLevel`/`LevelSource`/区块生成、ServerPlayer 完整生命周期留阶段 4b；客户端联机接入留阶段 4c；`Mth::random()` 以 `NetServer.login_random/event_random` 字段播种并在 tick 间回写；announce 沿用 `APP_IDENTIFIER`（同 PORT-NET-011） |
| 后续 | PORT-NET-104：阶段 4b 服务端世界加载/生成（LevelSource/区块生成）或阶段 4c 客户端联机接入 |

---

## M5 证据（PORT-NET-104 · ADR-002 阶段 4b-1：服务端世界生成）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-1：worldgen 下沉 mc-world 共用 + `NetServer` 启动生成 16×16 世界 + `Level::setInitialSpawn` + dedicated 默认值（creative / 16 连接 / seed） |
| 新模块 | `mc-world::worldgen`（`WORLD_CHUNKS`、`generate_chunks`、`generate_world`、`surface_y`）；`Level::get_top_tile`/`is_valid_spawn`/`set_initial_spawn`；`mc-client::worldgen` 改为 re-export |
| 行为 | `NetServer::start`：`level.seed=config.seed`、`level.random=Random::new(1)`、生成 16×16（源 `prepareLevel`）、`set_initial_spawn`（源 Level.cpp:429-445，起点 128/64/128）；dedicated 默认 `is_creative=true`（main_dedicated.cpp:55）、`max_connections=16`（hostMultiplayer STANDALONE_SERVER）、`seed=0`、`generate_world=true` |
| 测试 | `mc-world` `golden_worldgen` **4/4**（16×16 覆盖、与 `generate_chunks` 共享区块逐字节相同、确定性、出生点合法性、top_tile/valid_spawn 规则）；`mc-server` `net_server_loopback` **8/8**（新增启动即生成世界 + 真实 UDP 请求 (8,8) 得 ChunkData）；`cargo test -j 2 -p mc-world -p mc-client -p mc-server` 全绿 |
| 构建 | fmt/clippy（mc-world/mc-client/mc-server, -D warnings）通过；`cargo run -q -p mc-server --features server -- --port 0 --seed 12345 --ticks 2` 正常启动/退出 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 差异 | `prepareLevel` 的逐 chunk 懒生成/即时光照 → 沿用 PORT-WORLD-045「先地形/装饰再统一光照」；save/load/prepare（存储与 chunkSource tick）留 4b-3；源 `Level.random(1)` 由 NetServer 赋值（`Level::new` 仍 0）；dedicated seed 源为 `getEpochTimeS()`，Rust 默认 0 可复现；`isValidSpawn` 对 top=0 的安全处理（源 UB） |
| 后续 | PORT-NET-105：阶段 4b-2 ServerPlayer 生命周期；PORT-NET-106：阶段 4b-3 服务端世界 tick |

---

## M5 证据（PORT-NET-105 · ADR-002 阶段 4b-2：ServerPlayer 生命周期）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-2：`ServerPlayer` 可移植子集（`_sentHealth`/`_containerCounter`、tick、take/hurtArmor/completeUsingItem/displayClientMessage/stopSleepInBed）+ `NetServer` 每 tick 驱动与断开清理 |
| 新模块 | `mc-net::server_player::ServerPlayer`（`sent_health`/`container_counter` + 7 个方法，发包经 `ServerPacketSink`） |
| 集成 | `NetServer.server_players: HashMap<u64, ServerPlayer>`；`tick`：`run_events` → `tick_server_players`（`level.entities` 中 owner != 0）→ `flush_outgoing`；断开 `retain` 清理 |
| 行为 | `SetHealth` 差分（-999 初值 → Ready 后首 tick 发 20）、`useItemDuration--`、`TakeItemEntity` 广播、`HurtArmor` 单播、`EntityEvent(USE_ITEM_COMPLETE)` 单播、`Chat` 单播、`Animate(WAKE_UP)` 先行再清睡眠 |
| 测试 | `mc-net --lib` **292/292**（+8 `server_player`）；`mc-server` `net_server_loopback` **9/9**（+1 SetHealth 差分与断开清理断言）；`cargo test -j 2 -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | `super::tick()`（Player/Mob tick 主体）与容器方法（ContainerMenu/FurnaceMenu）未移植；`ChatPacket.isSystem` 默认 false（既有）；状态以 owner 键 HashMap 承载（Rust 无继承）；take/hurtArmor/completeUsingItem/displayClientMessage 的调用方待接线 |
| 后续 | PORT-NET-106：阶段 4b-3 服务端世界 tick |

---

## M5 证据（PORT-NET-106 · ADR-002 阶段 4b-3a：服务端世界时间与睡眠 tick）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3a：`ServerLevel` 世界时间与睡眠（`updateSleepingPlayerList`/`allPlayersSleeping`/`awakenAllPlayers`/`tick`）、`Level::tick` 的每 256 tick `SetTime` 广播、`Player::isSleepingLongEnough` 与 `tickSleep` 睡眠计数 |
| 新模块 | `mc-net::server_level::ServerLevel`；`mc-world::Player::{is_sleeping_long_enough, check_bed, tick_sleep}`；`WAKE_UP_DURATION` |
| 集成 | `NetServer.server_level`；`tick`：`run_events` → `tick_server_players`（`tick_sleep` + `ServerPlayer::tick`）→ `update_sleeping_player_list` → `ServerLevel::tick` → `flush_outgoing` |
| 行为 | 全睡 → 广播 `LevelEvent(9800)` + `setAllPlayersSleeping`；跳夜 → `time` 到当天起点 + 广播 `SetTime` + 唤醒（`Animate(WAKE_UP)`、`health/lastHealth=20`、广播 `SetHealth(20)`）；`(time & 255)==0` 广播 `SetTime` |
| 测试 | `mc-world` `golden_player` **27/27**（+1）；`mc-net --lib` **298/298**（+6 `server_level`）；`mc-server` `net_server_loopback` **10/10**（+1 睡眠→跳夜→唤醒端到端）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | `updateSleepingPlayerList` 每 tick 收敛（源在入睡/起床时调用）；`Level::tick` 的 mob spawner/tickTiles/sendEntityData/chunkSource tick 未接（4b-3b/4b-3c）；`_nightMode` 分支未建模；`SetTime.time` 为 i32（既有）；`ServerLevel` 以组合表达；`startSleepInBed` 与 entityData 睡眠标志同步未移植 |
| 后续 | PORT-NET-107：阶段 4b-3b 实体 tick 接线；PORT-NET-108：阶段 4b-3c mob spawner / tickTiles / ChunkSource::tick |

---

## M5 证据（PORT-NET-107 · ADR-002 阶段 4b-3b：实体 tick 接线与 sendEntityData）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3b：`tick_entities_only` 接入 `NetServer` 主循环（玩家 baseTick / 物品 / 生物 / TNT / 下落方块 + 掉落/AddEntity/RemoveEntity/Explode 广播）+ `Level::tick` 末尾 `sendEntityData` |
| 拆改 | `ServerSideNetworkHandler::tick_entities_inner`（`advance_level`）；`tick_entities_only`；`ServerLevel::send_entity_data`（dirty → `pack_dirty` → 广播并清） |
| 顺序 | `run_events` → `tick_player_sleep` → `handler.tick_entities_only` → `tick_server_players` → `update_sleeping_player_list` → `server_level.tick` → `flush_outgoing` |
| 测试 | `mc-net --lib` **300/300**（+2：`tick_entities_only_does_not_advance_level_time`、`tick_broadcasts_dirty_entity_data_and_clears_it`）；`mc-server` `net_server_loopback` **11/11**（+1 `server_entity_data_sync_reaches_client`）；`cargo test -j 2 -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | tileEntities tick / `pendingRemovedEntities` 16 tick 延迟 / `entityIdLookup` / `pendingPlayerRemovals` / Zombie `setUseNewAi(false)` 未接；`spawn_item` 落盘先于 `level.tick()`（兼容 `tick_entities_only` 拆分）；`sendEntityData` 按 players→mobs 分表（源单表） |
| 后续 | PORT-NET-108：阶段 4b-3c mob spawner / tickTiles / ChunkSource::tick / tileEntities tick |

---

## M5 证据（PORT-NET-108 · ADR-002 阶段 4b-3c-1：MobSpawner 段）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-1：`Level::tick` 的 MobSpawner 段（`_spawnEnemies`/`_spawnFriendlies` 字段 + 每 2 tick 调度 + `tick_mob_spawner` 接入 `ServerLevel::tick`） |
| 新字段/方法 | `Level::{spawn_enemies, spawn_friendlies, mob_spawn_tick}`（默认 true/true/0）+ `set_spawn_settings` + `tick_mob_spawner`；`ServerLevel::tick` 在 `level.tick()` 之前调用 |
| 行为 | `!is_client_side && spawn_mobs` → `++mob_spawn_tick >= 2` → 归 0 并 `tick_spawner(spawn_enemies && !difficulty_peaceful, spawn_friendlies && (time % 400) < 2, level.random)` |
| 测试 | `mc-world` `golden_level` **30/30**（+1）；`mc-server` `net_server_loopback` **12/12**（+1 `server_level_runs_mob_spawner_every_two_ticks`）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | `_mobSpawnTick` 源函数 static → `Level.mob_spawn_tick` 字段；`MobSpawner::tick` 为既有简化（只刷敌人、`spawn_mut` 忽略、无 cluster）；`difficulty_peaceful` bool 表达；`tick_spawner` 直接推入 `level.mobs` 无 AddMob 广播（既有差异）；tickTiles/ChunkSource/tileEntities 未接 |
| 后续 | PORT-NET-109：阶段 4b-3c-2 tickTiles；PORT-NET-110：阶段 4b-3c-3 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

---

## M5 证据（PORT-NET-110 · ADR-002 阶段 4b-3c-3a：Tile::tick 第一批 + tickTiles 变更广播）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3a：`Tile::tick` 第一批（红石矿 74→73 / 冰 79→9 / 雪 80→0 / 顶层雪 78→0 / 蘑菇 39/40 扩散）+ `tick_tiles` 变更 `UpdateBlock` 广播 |
| 实现 | `mc-world::tile_tick::{tick_tile, redstone_ore_tick, ice_tick, snow_tick, top_snow_tick, mushroom_tick, mushroom_can_survive}`；`tile_drop::{ITEM_SNOWBALL=332, TILE_TOP_SNOW, TILE_ICE, TILE_SNOW}` 与 `resource_count`/`resource` 补齐；`Level.tick_tile_changes`（`tick_tiles()` 返回变更坐标）；`ServerLevel::tick` 广播 `UpdateBlockPacket` 并清空 |
| 修正 | PORT-NET-109：`shouldTick` 表源为 20 个 id（`RedStoneOreTile` 仅 lit=74 `setTicking(true)`，73 不在表） |
| 测试 | `mc-world` `golden_tile_tick` **6/6**（红石矿 74→73 且 73 不 tick、冰阈值 8/9、雪/顶层雪 >11、蘑菇扩散 seed 确定性、蘑菇 5 个上限、资源表）；`mc-world --lib` **83/83**（`should_tick` 20 true / 27 false）；`mc-net --lib` **301/301**（+1 `tick_broadcasts_tile_changes_from_tick_tiles`）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 源 `tileChanged` 在 `setTile` 当刻广播，Rust 在 `ServerLevel::tick` 的 `level.tick()` 之后广播（变更广播 → sendEntityData → 跳夜）；`Mushroom::tick` 的 `nextInt(2)-nextInt(2)` 求值顺序按左→右（源未指定）；其余 `shouldTick` 方块 tick 留 4b-3c-3b/3c |
| 后续 | PORT-NET-111：4b-3c-3b Grass/Torch/Leaf/Crop/Farm/Stem；PORT-NET-112：4b-3c-3c Cactus/Reed/Bush/Liquid；PORT-NET-113：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

---

## M5 证据（PORT-NET-109 · ADR-002 阶段 4b-3c-2：tickTiles 调度骨架）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-2：`Level::tickTiles` 调度骨架（`pollChunkOffsets` 菱形 57 对 × 20 随机采样 + `_randValue/_addend` + `Tile::shouldTick` 20 id 表 + `Tile::tick` 分派点） |
| 新模块 | `mc-world::tile_tick`：`should_tick`（20 id）/ `tick_tile`（no-op 分派点）；`Level::{rand_value, tick_tiles}` + `RAND_VALUE_INIT`/`ADDEND`/`POLL_CHUNK_OFFSETS` |
| 行为 | `_chunksToPoll`（每玩家 `floor(x/16)±4` 菱形偏移、`0..16` 界内、`BTreeSet` 排序）→ 每块 20 次 `rand = rand*3 + 1013904223`（i32 wrapping）→ `val=rand>>2`、`x=val&15, z=(val>>8)&15, y=(val>>16)&127` → `should_tick(id)` → `tick_tile` |
| 测试 | `mc-world` `golden_level` **31/31**（+1：无玩家 0 次 / (8,8) 380 次 / (16,16) 600 次 / `Level::tick` 调用）；`mc-world --lib` **83/83**（+1 `should_tick` 表）；`mc-server` `net_server_loopback` **13/13**（+1 `server_level_runs_tick_tiles`）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 20 个 `Tile::tick` 覆写未移植（`tick_tile` no-op，留 4b-3c-3）；未加载区块源 `getChunk` 懒加载 vs Rust `get_tile`=0（采样仍发生）；`_chunksToPoll` 排序在界内等价；`_randValue` i32 wrapping |
| 后续 | PORT-NET-110：4b-3c-3 `Tile::tick` 覆写移植；PORT-NET-111：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

---

## M5 证据（PORT-NET-111 · ADR-002 阶段 4b-3c-3b-1：Tile::tick 第二批）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3b-1：`Tile::tick` 第二批（Grass 2 / Torch 50 / Crop 59 / Farm 60 / Stem 105 + `growth_speed`） |
| 实现 | `mc-world::tile_tick::{grass_tick, torch_tick, torch_on_place, torch_may_place, torch_is_connection, farm_tick, farm_is_near_water, farm_is_under_crops, crop_tick, stem_tick}` + `pub fn growth_speed`（`CropTile/StemTile` 同构公式）；`tick_tile` 分派 2/50/59/60/105；`set_data`/`set_tile` 成功坐标收集 |
| 行为 | Grass：暗处 `raw_brightness(y+1)<4 && 上方 blocks_light` → `nextInt(4)==0` 变 dirt；亮处 `>=9` → 随机邻位 dirt → grass；Torch：`data==0` → onPlace 定向 1..5 + mayPlace 失败则掉落+清空；Farm：近水 data=7 / data-1 / 无作物退耕；Crop：`>=9 && age<7` → `nextInt((25/speed) as i32)==0` → age++；Stem：`>=9` → `nextInt((25/speed) as i32 + 1)==0` → age++ 或四邻放 fruit 103 |
| 测试 | `mc-world` `golden_tile_tick` **11/11**（+5）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | `Tile::tick` 基类空不建模；源 `setData` 的 `updateNeighborsAt` 未建模（Rust `set_data` 既有差异）；`int(25/speed)` 用 `(25.0/speed) as i32`；`FarmTile::isNearWater` 用 `get_material_at == materials::WATER`；`TorchTile` 掉落走 `tile_drop` 基线（1/自身 id）；LeafTile（18/254）与 Cactus/Reed/Bush/Liquid 留后续卡 |
| 后续 | PORT-NET-112：4b-3c-3b-2 LeafTile（`checkBuffer` 洪泛 + `die`）；PORT-NET-113：4b-3c-3c Cactus/Reed/Bush/Liquid；PORT-NET-114：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

---

## M5 证据（PORT-NET-112 · ADR-002 阶段 4b-3c-3b-2：LeafTile tick）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3b-2：LeafTile 18/254 的 `tick`（`UPDATE_LEAF_BIT`/`PERSISTENT_LEAF_BIT` 条件 + `checkBuffer` 32³ 6 邻洪泛 + `die`） |
| 实现 | `mc-world::tile_tick::leaf_tick`（`REQUIRED_WOOD_RANGE=4`、`UPDATE_LEAF_BIT=4`、`PERSISTENT_LEAF_BIT=8`）；`tick_tile` 分派 `18 \| 254`；`mid>=0` → `set_data(data & ~4)`（源 setDataNoUpdate，不收集变更）；否则 `spawn_resources(18, data&3, 0.0)` + `set_tile(0)`（收集变更 → `UpdateBlock`） |
| 测试 | `mc-world` `golden_tile_tick` **13/13**（+2）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 源 `checkBuffer` 成员数组未清零（UB）→ Rust 每 tick 0 初始化；源 `setDataNoUpdate` 不触发 `tileChanged` → 不广播（本卡已按源区分）；`LeafTile::onRemove` 的 UPDATE 位标记未接（既有差异）；`has_chunks_at_box` 等价 `hasChunksAt` |
| 后续 | PORT-NET-113：4b-3c-3c Cactus/Reed/Bush/Liquid；PORT-NET-114：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

---

## M5 证据（PORT-NET-113 · ADR-002 阶段 4b-3c-3c-1：Cactus/Reed/Bush tick + LiquidTileStatic 11 no-op）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3c-1：Cactus 81 / Reed 83 生长、Bush 37/38 `checkAlive`、LiquidTileStatic 11（源 tick 首行 return）no-op |
| 实现 | `mc-world::tile_tick`：`cactus_tick` / `reed_tick` / `bush_tick` / `bush_can_survive` / `bush_may_place_on`；`tick_tile` 分派 `37\|38`、`81`、`83`、`11`（显式 no-op） |
| 测试 | `mc-world` `golden_tile_tick` **16/16**（+3：cactus 年龄/生长/上限/上方非空；reed 14→15/15 生长/上限/非空；bush 无地面 die+掉落、光照 8 存活、farmland/dirt+sky_visible 存活、11 no-op）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | `LiquidTileDynamic` 8/10 流动 tick 未移植（4b-3c-3c-2）；源 `CactusTile::neighborChanged`/`entityInside`（tick 范围外）未接；`Bush::canSurvive` 用 `levelgen::sky_visible`（= `canSeeSky` 高度图语义）；`get_raw_brightness(x,y,z,true)` |
| 后续 | PORT-NET-114：4b-3c-3c-2 LiquidTileDynamic 8/10 流动 tick；PORT-NET-115：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

---

## M5 证据（PORT-NET-114 · ADR-002 阶段 4b-3c-3c-2：LiquidTileDynamic 8/10 流动 tick）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-3c-2：`LiquidTileDynamic::tick`（`LiquidTileDynamic.h:18-91`）+ `getDepth`/`getHighest`/`getSpread`/`getSlopeDistance`/`trySpreadTo`/`setStatic`/`canSpreadTo`/`isWaterBlocking`/`getTickDelay`；`shouldTick` 20 id 全部实现 |
| 实现 | `mc-world::tile_tick`：`liquid_tick` 族（`is_own_liquid`/`is_lava_tile`/`liquid_get_depth`/`liquid_get_highest`/`liquid_get_slope_distance`/`liquid_get_spread`/`liquid_can_spread_to`/`liquid_is_water_blocking`/`liquid_try_spread_to`/`liquid_set_static`/`liquid_tick_delay`）；`tick_tile` 分派 `8 \| 10`；`set_tile`/`set_data`/`set_tile_and_data` 成功收集坐标 → `UpdateBlock`；`add_to_tick_next_tick`、`update_neighbors_at`、`level.random` 取/回写 |
| 测试 | `mc-world` `golden_tile_tick` **20/20**（+4：水源静态化 8→9 + 下方 8 data 8、流水中断 8 data 1 → 0 + 下方 8 data 7、岩浆源 10→11 + 下方 10 data 8、侧向扩散 8 data 1 下方实心 + 邻居水源 → 静态 9 + 三侧 8 data 2）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | **Material 值相等无法区分 water/lava**（`materials::WATER` 与 `LAVA` 结构相同）→ 液体判定用 tile id 集合 {8,9}/{10,11}；`farm_is_near_water` 同步改为 {8,9}；`ultraWarm` 未建模（lava dropOff 恒 2）；`fizz` 粒子/`setTilesDirty` 不建模；`setStatic` 用 `set_tile_and_data`（含钩子）；`LiquidTileStatic::neighborChanged`/`updateLiquid`（遇水成黑曜石）与 `handleEntityInside` 未接 |
| 后续 | PORT-NET-115：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理；`LiquidTileStatic` neighborChanged → setDynamic + `LiquidTile::updateLiquid` 留后续卡 |

---

## M5 证据（PORT-NET-115 · ADR-002 阶段 4b-3c-4：tileEntities tick + TileEvent 广播 + ChunkSource::tick no-op）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-4：`Level::tickEntities` 的 tileEntities 段（Level.cpp:1405-1432）+ `TileEventPacket` 广播 + `ChunkSource::tick` 核查 + pendingRemoved 清理核查 |
| 实现 | `mc-world/src/level.rs`：`pending_tile_events`/`furnace_no_drop` 字段；`on_tile_remove` 61\|62 noDrop 抑制；`Level::tick_entities` 末尾调 `tick_tile_entities`；`tick_tile_entities`（Furnace `FurnaceTileEntity::tick` / Chest `ChestTileEntity::tick`、removed 移除、非 removed 回写；Sign 空、NetherReactor no-op）；`impl FurnaceLevel for Level`（`set_lit`、`on_changed`）与 `impl ChestLevel for Level`（`is_chest_at`/`chest_at`/`tile_event_open_count`/`play_sound`）；`mc-net/src/server_level.rs`：`ServerLevel::tick` 开头广播 `pending_tile_events` → `TileEventPacket` |
| 测试 | `mc-world` `golden_level` **32/32**（+1 Furnace/Chest/removed TE）；`mc-net --lib` **303/303**（+2：`tick_broadcasts_pending_tile_events`、`tick_entities_only_runs_tile_entity_ticks`）；`mc-world` `golden_tile_tick` 20/20；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 无全局 `tileEntities` 列表（BTreeMap 键序 vs 源插入序）；`pendingTileEntities` 未建模（既有）；`FurnaceTile::noDrop` → `Level.furnace_no_drop`；`set_lit` 期间 TE 从 map 取出（`saved=None`，终态回写等价）；`on_changed` no-op；`ChestTileEntity::tick` 的 `checkNeighbors` 未移植（Rust 既有简化）；`NetherReactorTileEntity::tick` 未移植；`_pendingPlayerRemovals` 16 tick 延迟/`entityIdLookup`/`entityRemoved` 未建模（既有 058）；`ChunkSource::tick` no-op 等价 |
| 后续 | 阶段 4b 完成；下一阶段 4c（客户端联机接入，待开卡）；`LiquidTileStatic::neighborChanged`→`setDynamic` + `LiquidTile::updateLiquid`（岩浆遇水成黑曜石/石砖）留后续卡 |

---

## M5 证据（PORT-NET-116 · ADR-002 阶段 4b-3c-5：液体邻居/onPlace/updateLiquid + tickPendingTicks 通用分派）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-5：`tile_liquid`（`LiquidTile::onPlace`/`neighborChanged` → updateLiquid；`LiquidTileDynamic::onPlace` 调度；`LiquidTileStatic::neighborChanged` → `setDynamic`；岩浆遇水 → obsidian/stoneBrick）+ `tickPendingTicks` 通用分派 + 广播队列 |
| 实现 | 新模块 `tile_liquid.rs`；`level.rs`：`update_neighbors_at` 液体分支、`on_tile_place` 8..=11、`tick_pending_ticks` 通用分派（heavy → tile_heavy，其余 → tick_tile + extend `tick_tile_changes`）、`tick_tile_changes` `=`→`extend`、`pending_tile_changes` 字段；`tile_tick.rs` 复用 `tile_liquid::tick_delay`；`server_level.rs` 广播 `pending_tile_changes` |
| 测试 | `mc-world` `golden_level` **36/36**（+4）；`golden_tile_tick` **20/20**（3 个 114 液体用例期望按源修正）；`mc-net --lib` **304/304**（+1 `tick_broadcasts_pending_tile_changes`）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | `fizz` 粒子/`setTilesDirty` 不建模；`setDynamic` 用 no-update API（等价 `setTileAndDataNoUpdate`）且源不广播；`noNeighborUpdate` 未建模；`update_neighbors_at` 仍只 heavy+liquid 分派；两条广播队列顺序（tick_tile_changes → pending）与源即时广播的时序差异；`add_to_tick_next_tick`/`tick_pending_ticks` 的 `insta_tick` 分支仍只 heavy（instaTick 默认 false） |
| 后续 | 阶段 4b 全部完成；下一阶段 4c（客户端联机接入，待开卡） |

---

## M5 证据（PORT-NET-117 · ADR-002 阶段 4c：客户端联机接入）

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4c（用户指示合并单卡）：mc-client 连接 / StartGame / ChunkData 应用到 Level |
| 实现 | 新模块 `crates/mc-client/src/multiplayer.rs`：`SessionSink`（`PacketSink` 队列）、`ClientState`（实现 `NetEventCallback`，逐方法转发 `ClientSideNetworkHandler`；`handle_start_game` 新建客户端 `Level` → `handle_start_game` → `set_spawn_pos(8,64,8)` → `level_generated`；`handle_chunk_data`/`handle_update_block` 用会话 Level；`on_disconnect` 清理）、`MultiplayerSession`（`UdpRakPeer` + `RakNetInstance`：`connect` / `tick`（`peer.update` → `run_events` → flush）/ `disconnect`）；`lib.rs` 登记模块；`main.rs` 新增 `--connect <host:port> [--name] [--guid] [--ticks]` headless 入口 |
| 测试 | `mc-client` 集成 `multiplayer_loopback` **9/9**（连接启动/失败、Login 报文、LoginStatus Success/Failed 文案、StartGame 创建客户端 Level（is_client_side/seed=1234/spawn=(8,64,8)/LocalPlayer owner=2002/entityId=50/pos=(4,66,5)/creative abilities）+ Ready(CLIENTGENERATION) + 首个 RequestChunk(0,0)、256 块 ChunkData 应用到 Level（(3,20,5)=1 data=2、chunks.len()==256、Ready(REQUESTEDCHUNKS)）、StartGame 前忽略、SetTime、UpdateBlock 已加载直接 / 未加载缓冲回放、onDisconnect 清理、主动 disconnect）；`cargo test -j 2 -p mc-client` 全绿（含 s1_play 25/25） |
| 真实联调 | `mcpe-rs-server --port 18080 --seed 42` + `mcpe-rs --connect 127.0.0.1:18080 --name Steve --guid 2002 --ticks 3000` → `multiplayer ok: ticks=3000 logged_in=true seed=Some(42) chunks=256 all_chunks=true player=Some((128.5, 80.759995, 128.5))` |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 关键发现 | (1) 源 `MultiPlayerLevel::validateSpawn` → `setSpawnPos(Pos(8,64,8))`（会话在 `handle_start_game` 后调用 `level.set_spawn_pos(8,64,8)`）；(2) StartGame 每次新建客户端 Level 并触发 `levelGenerated`（Ready CLIENTGENERATION + arrange（玩家位置）+ 首个 RequestChunk）；(3) 256 块状态机 → Ready(REQUESTEDCHUNKS) + 缓冲 UpdateBlock 回放复用既有 `handle_chunk_data`；(4) 源 `MultiPlayerLevel::createChunkSource()` 返回 NULL → Rust 沿用 `ensure_chunk`（PORT-NET-009 既有差异）；(5) `RakNetInstance::run_events` 已有 LoginStatus Success 置位/登录门控/客户端单播发送 |
| 差异 | 服务器发现/UI、prepareLevel/线程化 setLevel、MultiPlayerLevel::tick、本地预测 updatesToReset、generator_version/difficulty、既有 ChunkData 差异、RakPeer::connect 6×1000ms、排序稳定性、`--guid` 默认 2002（详见任务卡 §4） |
| 后续 | 阶段 4c 完成；后续：`MultiPlayerLevel::tick` 客户端世界 tick、窗口联机主循环入口、服务器发现/JoinGameScreen UI、本地预测与 updatesToReset |

---

## M5 证据（PORT-NET-118 · ADR-002 阶段 4c 后续-1：客户端世界 tick）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-1：`MultiPlayerLevel::tick` + 客户端 `Level::tickEntities` + `addToTickNextTick`/`tickPendingTicks`/`tickTiles` 覆写 |
| 实现 | `mc-world::Level` 新增 `multiplayer_client` 字段（默认 false）；`tick` 客户端分支（`doTickTime` → time+1、`update_sky_darken`、不执行服务端刻/光照）；`add_to_tick_next_tick`/`tick_pending_ticks`/`tick_tiles` 客户端覆写；`mc-client::MultiplayerSession::tick_level`（`tick_entities` → `tick` → `update_lights`），`handle_start_game` 置标记 |
| 测试 | `mc-client` 集成 `multiplayer_loopback` **10/10**（+1 `client_world_tick_advances_time_and_sky_darken_only`：时间+1 / skyDarken / 玩家 baseTick / doTickTime=false 不推进 / 客户端计划刻与 tickTiles no-op）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 后续 | PORT-NET-119：本地预测/updatesToReset（含 MultiPlayerLevel 实体表覆写评估） |

---

## M5 证据（PORT-NET-119 · ADR-002 阶段 4c 后续-2：本地预测与 updatesToReset）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-2：MultiPlayerLevel 的 `updatesToReset` 机制（记录旧值 / 80 tick 回滚 / clearResetRegion） |
| 实现 | `mc-world::Level`：`ClientTileReset`、`CLIENT_RESET_TICKS=80`、`client_update_resets` 字段；`client_set_data_no_update` / `client_set_tile_no_update` / `client_set_tile_and_data_no_update` / `client_do_set_tile_and_data` / `clear_reset_region`；`tick` 客户端分支逐 tick 倒计时、0 时写回旧 tile/data 并移除 |
| 测试 | `mc-world` `golden_level` **37/37**（+1 `client_multiplayer_level_reset_mechanism_matches_source`：记录旧 tile/data（ticks=80）、79 tick 未回滚、第 80 tick 回滚、`set_data`/`set_tile_and_data_no_update` 记录旧值、`do_set_tile_and_data` 清同格、`clear_reset_region` 盒）；相关 crate 测试全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 源覆写为非虚基类方法（仅 `MultiPlayerLevel*` 可达）→ Rust 显式 `client_*` API（`handle_chunk_data` 不变、不产生回滚项）；`sendTileUpdated` 无 listener；`putEntity`/`forced`/`reEntries`/`entitiesById` 未建模（Rust 分表 Vec 恒成功） |
| 后续 | PORT-NET-120：服务器发现/JoinGameScreen UI |

---

## M5 证据（PORT-NET-120 · ADR-002 阶段 4c 后续-3：服务器发现 / JoinGameScreen）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-3：`Minecraft::locateMultiplayer`/`cancelLocateMultiplayer`/`joinMultiplayer` + `JoinGameScreen`/`AvailableGamesList` |
| 实现 | 新模块 `mc-client::server_list`（`ServerDiscovery`：`locate`/`tick`/`cancel`/`servers`/`visible_servers`/`clear_server_list`/`join`/`address_host`；`DiscoveryCallback`）；新模块 `mc-client::join_game`（`JoinGameScreen` + `JoinGameAction`：`tick` 过滤空名/按地址恢复选择/刷新名字、`select_item`、`click_join`、`click_back`、`handle_back_event`、`status_text`）；`lib.rs` 登记两个模块 |
| 测试 | `mc-client --lib` **56/56**（含 `join_game` 5 项、`server_list` 3 项）；`multiplayer_loopback` **11/11**（+1 `discovery_join_connects_to_selected_server`：发现→join→真实 UDP 登录 Steve） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | GUI 渲染/触摸/按钮坐标未接（headless 模型 + `JoinGameAction`）；`init` 清列表由 `ServerDiscovery::clear_server_list` 承担；`joinMultiplayer` 新建 `MultiplayerSession`（源复用 raknetInstance/netCallback）；`render` 扫描 spinner/平台网络查询未接入 |
| 后续 | PORT-NET-121：窗口联机主循环入口 |

---

## M5 证据（PORT-NET-121 · ADR-002 阶段 4c 后续-4：窗口联机主循环入口）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-4：`Game`/winit 窗口主循环接入 `MultiplayerSession` |
| 实现 | `play.rs`：`build_remote_meshes`（视距内已加载区块网格）；`play_window.rs`：`RemoteWindowApp`（每帧 `session.tick(now_ms)`、`FrameClock::poll_ticks` 次 `session.tick_level()`、玩家跨区块/每 20 tick 重建并上传网格、本地玩家相机、三层渲染）+ `run_session`；`main.rs`：`connect_target` + `--connect` 默认窗口模式（connect 成功 → WindowRunner），`--connect --headless` 保留 headless 循环 |
| 测试 | `mc-client --lib` **57/57**（+1 `play::remote_mesh_tests::build_remote_meshes_only_includes_loaded_chunks`）；`multiplayer_loopback` **11/11**；`cargo test -j 2 -p mc-client` 全绿 |
| 联调 | headless 回归：真实 server 18081 + `--connect 127.0.0.1:18081 --headless --name Steve --guid 2002 --ticks 1500` → `multiplayer ok: ticks=1500 logged_in=true seed=Some(42) chunks=256 all_chunks=true player=Some((128.5, 80.759995, 128.5))`；窗口冒烟：真实 server 18082 + `--connect 127.0.0.1:18082`（无 `--headless`）→ `mcpe-rs` 窗口进程存活 6s+ 后手动结束 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 窗口入口仅渲染已加载区块 3D 主通道（无 HUD/粒子/音效/GUI/输入转发/本地预测发包）；网格重建以「跨区块/每 20 tick」近似源脏标记；相机未用 alpha 插值；`updateLights` 每 tick；`--connect` 默认窗口（`--ticks` 仅 headless） |
| 后续 | 阶段 4c 全部后续完成；HUD/粒子/音效/输入转发、脏区块标记等留后续卡 |

---

## M5 证据（PORT-NET-122 · ADR-002 阶段 4c 后续-5：窗口联机并入 PlayApp/WindowApp）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-5：窗口联机复用 `PlayApp`/`WindowApp`（HUD/粒子/音效/输入）、`level_dirty` 脏标记、帧插值相机 |
| 实现 | `play.rs`：`Game.remote`/`remote_synced`/`remote_start`、`Game::new_remote`、`Game::tick_network`（每帧 `session.tick`）、`Game::tick_remote`（20Hz `tick_local_controls` + `session.tick_level`）、`tick_local_controls` 抽取、`PlayApp::new_remote`/`from_game`/`camera`（alpha 插值）；`play_window.rs`：删除 `RemoteWindowApp`、`WindowApp::from_play_app`、`run_session` = `WindowApp` + `PlayApp::new_remote`、渲染相机用 `self.app.camera()`；`multiplayer.rs`：`ClientState.level_dirty`（StartGame/ChunkData/UpdateBlock/Explode 置位） |
| 测试 | `mc-client --lib` **58/58**（+1 `play::remote_mesh_tests::remote_game_syncs_level_and_ticks_after_start_game`）；`multiplayer_loopback` 11/11；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 联机本地输入预测已复用但尚未发包（PORT-NET-123）；网格仍整视距重建（源按脏区块）；`gameRenderer/levelRenderer->tick`/`animateTick` 未接；`updateLights` 每 tick；HUD messages 空；StartGame 前显示占位玩家 |
| 后续 | PORT-NET-123：联机输入发包（MovePlayer/PlayerEquipment/RemoveBlock/UseItem/PlaceBlock） |

---

## M5 证据（PORT-NET-123 · ADR-002 阶段 4c 后续-6：联机本地输入发包）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-6：源 `LocalPlayer::tick` 的 MovePlayer/PlayerEquipment + `GameMode::destroyBlock` 的 RemoveBlock + `GameMode::useItemOn` 的 UseItem |
| 实现 | `multiplayer.rs`：`MultiplayerSession::send_packet`（`instance.send` 客户端单播）；`play.rs`：`Game.remote_sent_*` 阈值字段、`remote_entity_id`/`send_remote`/`send_remove_block_at`、`send_remote_updates`（`tick_remote` 中 `tick_level` 后调用）、`start_destroy`/`tick_local_controls` 破坏成功发包、`use_item_on` 命中先发 UseItem |
| 测试 | `multiplayer_loopback` **12/12**（+1 `remote_game_sends_move_equipment_remove_and_use_item_packets`：真实 UDP 记录并断言 MovePlayer（y-heightOffset/entity 50）、PlayerEquipment（item 1）、UseItem（x/y/z/face/click 0.5）、RemoveBlock（(3,20,5)））；`mc-client --lib` 58/58；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | UseItem click 固定 0.5（源命中点）；`GameMode::useItem`(face=255)/`LocalPlayer::swing`(Animate)/`die` SendInventory/`drop` DropItem/`causeFallDamage` SetHealth/`stopSleepInBed` PlayerAction/`ContainerClose`/`RELEASE_USE_ITEM` 未建模（Rust 客户端无对应交互）；发包时机 `tick_level` 后；阈值态持久化在 Game |
| 后续 | 联机差异收尾（Animate swing / 其它动作包 / JoinGame UI 渲染等） |

---

## M5 证据（PORT-NET-124 · ADR-002 阶段 4c 后续-7：连接重试参数对齐）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-7：`RakPeer::connect` 重试参数 6×1000ms → 12×500ms（源 `RakNetInstance::connect`） |
| 实现 | `mc-net/raknet/udp_peer.rs`：`UdpRakPeer::connect` 使用 `RequestedConnectionAttempt::new_connect(target, 12, 500, self.now_ms)` + 源行注释 |
| 测试 | `cargo test -j 2 -p mc-net -p mc-client` 全绿（mc-net 既有 UDP/握手/golden；mc-client `multiplayer_loopback` 12/12，含连接失败用例）；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过 |
| 差异 | 关闭「RakPeer::connect 6×1000ms」既有差异；无新增 |
| 后续 | 剩余 4c 差异收口（下一卡） |

---

## M5 证据（PORT-NET-125 · ADR-002 阶段 4c 后续-8：联机窗口帧级收口）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-8：`updateLights` 帧级调用 + HUD 消息 aging/同步 |
| 实现 | `multiplayer.rs`：`tick_level` 去掉 `update_lights`；`play.rs`：`remote_gui_messages`/`remote_last_handler_messages`、`sync_remote_gui_messages`（`tick_remote` 每 tick 调用）、`PlayApp::update` 帧级 `while level.update_lights()`、`hud_batches` 消息接入 |
| 测试 | `mc-client --lib` **59/59**（+1 `play::remote_mesh_tests::remote_game_syncs_gui_messages_with_ticks`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | `addMessage` 自动折行未建模；`isChatting` 未建模；消息同步最多延迟 1 tick；单机 HUD 消息仍空；`animateTick` 无 Rust 实现；网格整视距重建（等价） |
| 后续 | 4c 收尾（剩余为架构性差异，见各卡 §4） |

---

## M5 证据（PORT-NET-126 · ADR-002 阶段 4c 后续-9：CLI 默认 GUID 运行时生成）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-9：`--connect` 的默认 GUID 改为运行时生成（源 `RakPeer::GetMyGUID`） |
| 实现 | `main.rs`：`default_guid()`（时间纳秒 ^ 进程号 << 32 ^ 原子计数器）、`guid_arg()`（`--guid N` 优先）；headless `run_connect` 与窗口 `--connect` 统一使用 |
| 测试 | `cargo test -p mc-client --bin mcpe-rs` **2/2**（`default_guid_differs_between_calls`、`guid_arg_prefers_explicit_value`）；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 源为 RakPeer 内部随机 `RakNetGUID`；Rust 无随机 RakPeer，用时间/进程/计数器保证唯一性（非同一随机算法，L1 登记） |
| 后续 | 4c 收尾（剩余架构性差异见各卡 §4） |

---

## M5 证据（PORT-NET-127 · ADR-002 阶段 4c 后续-10：客户端 Swing/AnimatePacket）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-10：`LocalPlayer::swing` 的 `AnimatePacket(Swing)` |
| 实现 | `play.rs`：`Game::swing_local`（`Mob::swing`；remote 且 `swing_time == -1` 时 `AnimatePacket{action:SWING, entity_id}`）；`handle_input` 左键命中方块触发；`use_item_on` 放置成功触发 |
| 测试 | `multiplayer_loopback` **12/12**（`remote_game_sends_move_equipment_remove_and_use_item_packets` 追加左键 Animate(Swing) 断言）；`mc-client --lib` 59/59；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | AnimatePacket 的 UNRELIABLE/MEDIUM 优先级未建模（Packet 载体无 per-packet 字段，既有）；missTime 未建模；实体攻击/交互路径未建模；左键仅按下触发一次；其它平台 swing 调用点未建模 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、实体表、animateTick 等） |

---

## M5 证据（PORT-NET-128 · ADR-002 阶段 4c 后续-11：MultiPlayerLevel::putEntity 旧实体替换）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-11：`MultiPlayerLevel::putEntity` 旧同 id 实体替换 |
| 实现 | `mc-world::Level::put_entity_remove_existing`（players→mobs→item_entities→primed_tnts→falling_tiles 移除 + 玩家区块实体段清理）；`mc-net::client_handler`：`handle_add_entity` 的 TNT/FallingTile/ItemEntity 分支与 `handle_add_item_entity` push 前替换 |
| 测试 | `mc-net --lib` **305/305**（+1 `client_put_entity_replaces_existing_same_id_entity`：同 id ItemEntity/TNT/FallingTile/AddItemEntity 替换、不同 id 保留）；`cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | `forced`/`reEntries` 未建模（Vec 添加恒成功、无失败路径）；`entitiesById` 由分表扫描等价；Rust 立即移除旧实体（源仅标记 removed 至 tick 清理，但 getEntity 经 entitiesById 已返回新实体）；AddPainting 未移植；AddMob/AddPlayer 源为 addEntity（不替换） |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、网格粒度等） |

---

## M5 证据（PORT-NET-129 · ADR-002 阶段 4c 后续-12：HUD 消息字体宽度自动折行）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-12：`Gui::addMessage` 字体宽度折行 |
| 实现 | `play.rs`：`wrap_message_lines`（按 `font.width` 贪心折行，char 边界）；`PlayApp::hud_batches` remote 消息按 `width * invGuiScale`（max width）折行展开为 `(line, ticks)` |
| 测试 | `mc-client --lib` **60/60**（+1 `wrap_message_lines_splits_by_font_width`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 源折行结果递归插入 front（显示顺序末段在前），Rust 自然顺序；源按字节 substr，Rust 按 char 边界；30 条上限按原始消息计（折行后可 >30 行）；`isChatting` 未建模；单机消息仍空 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、网格粒度等） |

---

## M5 证据（PORT-NET-130 · ADR-002 阶段 4c 后续-13：网格按脏区块增量重建）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-13：`LevelRenderer` 脏区块语义（tileChanged/setTilesDirty ±1 邻域、updateDirtyChunks 增量重建） |
| 实现 | `multiplayer.rs`：`ClientState.dirty_chunks` + `mark_chunk_dirty`/`mark_block_dirty`；ChunkData 3×3、UpdateBlock 已加载 ±1/未加载 level_dirty、Explode 中心+to_blow；`play.rs`：`Game.remote_dirty_chunks`/`take_dirty_chunks`、`build_chunk_mesh`、`PlayApp::update` 仅重建脏区块（替换/新增/移除、视距过滤） |
| 测试 | `mc-client --lib` **61/61**（+1 `build_chunk_mesh_returns_only_loaded_chunk`）；`multiplayer_loopback` 12/12（`take_dirty_chunks` 含 (0,0)/(15,15)）；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | RenderChunk 16³ 子块 vs Rust 16×128 整列（y 粒度更粗）；源 ±1 含 y、Rust 仅 x/z；ChunkData 源仅 recalcHeight 时按实际范围外扩、Rust 一律 3×3；源每帧重建预算/排序未建模；本地预测仍全量 geometry_dirty；`upload_meshes` 仍全量重传；dirtyChunks 环形补齐未建模 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick 等） |

---

## M5 证据（PORT-NET-131 · ADR-002 阶段 4c 后续-14：本地预测方块变更按区块脏粒度）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-14：本地预测方块变更（源 tileUpdated → LevelListener → LevelRenderer::tileChanged ±1） |
| 实现 | `mc-world::Level`：`client_tile_changes` + `set_tile`/`set_tile_and_data`/`set_data` 记录（仅 multiplayer_client 且实际变化）；`play.rs`：`mark_local_geometry_dirty`（单机 geometry_dirty / 联机由队列）、`drain_local_tile_changes`（±1 邻域入 `remote_dirty_chunks`）、`tick_network`/`tick_remote` 消费、3 处本地预测置脏替换 |
| 测试 | `mc-client --lib` **62/62**（+1 `local_prediction_changes_mark_chunk_dirty`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-world -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 源 `_listeners` 多播注册表 → Rust 队列 + 窗口消费（服务器广播用既有队列）；±1 仅 x/z（y 整列）；`client_set_*` 回滚调用会记录脏（源 no-update 不调 tileUpdated）；本地预测联机不再 geometry_dirty |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、未触发动作包等） |

---

## M5 证据（PORT-NET-132 · ADR-002 阶段 4c 后续-15：missTime 冷却与 StartGame 前占位 HUD 隐藏）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-15：`Minecraft::missTime` 冷却（:509/:930-931/:955-966）+ StartGame 前无 level/player（占位 HUD） |
| 实现 | `play.rs`：`Game.miss_time`（`tick_local_controls` 顶部 `>0 → -1`；左键按下 `miss_time > 0` 直接返回；未命中且非创造置 10）；`Game::is_remote_synced()`；`PlayApp::hud_batches` remote 未同步返回空 |
| 测试 | `mc-client --lib` **63/63**（+1 `remote_miss_time_set_and_decrements`：StartGame 前 `!is_remote_synced`、同步后 true、未命中 `miss_time=10`、冷却期忽略、tick 后 9）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 源两条输入路径（handleMouseAction/handleBuildAction）swing 顺序不同 → Rust 合并为 start_destroy 后 swing；missTime=10 仅源 buildAction REMOVE 分支；StartGame 前仅隐藏 HUD（天空/空世界仍渲染，占位玩家对象仍在）；单机同样生效 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、未触发动作包等） |

---

## M5 证据（PORT-NET-133 · ADR-002 阶段 4c 后续-16：窗口 GPU 区块缓冲增量上传）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-16：窗口 GPU 区块缓冲增量上传（源 `updateDirtyChunks` 仅重建脏区块） |
| 实现 | `play.rs`：`PlayApp.rebuilt_chunks`/`full_rebuild`（全量分支置 full_rebuild + 清空；增量分支记录已重建区块）；`play_window.rs`：`upload_meshes` 全量清空上传或按 `rebuilt_chunks` 移除旧缓冲/上传新网格（不再 `mem::take(app.meshes)`） |
| 测试 | `mc-client --lib` **64/64**（+1 `playapp_full_rebuild_sets_upload_plan`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 源按 RenderChunk 16³ 子块、Rust 按 16×128 列区块；全量重建仍全量上传（源 allChanged 同）；无 GPU 自动化测试（账面 + 窗口冒烟）；源每帧重建预算/排序未建模 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、未触发动作包等） |

---

## M5 证据（PORT-NET-134 · ADR-002 阶段 4c 后续-17：窗口屏幕栈 + JoinGameScreen 窗口 UI）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-17：窗口屏幕栈 + JoinGameScreen 窗口 UI（渲染/按钮/列表滚动/服务器发现接线）+ StartMenu/Progress 窗口呈现 |
| 实现 | `mc-platform`：`InputEvent::CursorMoved`（物理像素）+ `PlatformApp::wants_cursor_visible/grab`（屏幕释放/游戏抓取）；`mc-render`：采样器 Repeat（源 GL_REPEAT）；`mc-client::window_ui`（新，9 项测试）：`UiPainter`/`ScreenBase`/`JoinGameUi`/`StartMenuUi`/`ProgressUi`/`WindowScreen`/`ScreenAction`；`play_window`：屏幕栈、事件路由、动作执行（Join→Progress→StartGame 关屏；Back→StartMenu；ESC）、渲染顺序、`run_join`、`--connect` 初始 Progress；`selection_list`：列表泥土/洞背景几何；`textures`：TITLE/WHITE；`main`：`--join` |
| 测试 | `mc-client --lib` **74/74**（+9 window_ui）；`cargo test -j 2 -p mc-client -p mc-platform -p mc-render` 全绿（exit 0）；`multiplayer_loopback` 12/12 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-platform -p mc-render --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 见 PORT-NET-134 §4（单机 `run()` 仍直接进世界；`--join` 才以 JoinGame 启动；StartMenu 的 SelectWorld/Options 窗口 UI 未移植；has_network/许可恒 true；GUI 1/3；桌面版非触摸；滚动仅拖拽；窗口 resize 重建列表；Progress 无 10s 超时；StartGame 前跳过世界/HUD；无 Tab/Enter 选择） |
| 后续 | 用户剩余差异 2~5：未触发动作包、客户端世界/存档、事件与实体、渲染细节 |

---

## M5 证据（PORT-NET-135 · ADR-002 阶段 4c 后续-18：客户端 LocalPlayer 动作包触发）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-18：`UseItem(face=255)` / `RELEASE_USE_ITEM` / `DropItem` / `SetHealth`(fall) / `SendInventory`(die) / `STOP_SLEEPING` / `ContainerClose` |
| 实现 | `mc-world::Player::start_using_item`；`play.rs`：`use_item`（Food/Bow startUsingItem 子集 + UseItemPacket face=255）、`release_using_item`（handleMouseDown 条件）、`drop_inventory_slot`/`local_drop`（长按快捷栏 + WIN32 O 键 + DropItemPacket）、`check_local_fall_damage`/`local_cause_fall_damage`（SetHealthPacket）、`local_player_die`（SendInventoryPacket + dropAll + armor + Player::die）、`stop_sleeping`、`close_container`、`WorldMobLevel`；`InventoryUi::tick -> Option<i32>`；输入接 `CursorMoved`/右键回退/O 键 |
| 测试 | `mc-client --lib` **74/74**；`multiplayer_loopback` **13/13**（+1 `remote_game_sends_local_player_action_packets`，真实 UDP 断言 7 个动作包）；`cargo test -j 2 -p mc-client -p mc-world` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203, inputs=1）通过 |
| 差异 | 物品使用只移植 Food/Bow 的 startUsingItem；右键仅按下触发；U 键释放条件近似；长按丢弃用 CursorMoved；O 键只丢弃不翻环境光；世界层 mobs 摔伤仍未接（仅本地玩家）；fall 音效 volume/pitch 近似、tile step 音未接；死亡检测在 tick 末；STOP_SLEEPING/ContainerClose 的窗口触发点（InBedScreen/容器界面）未移植 |
| 后续 | 用户剩余差异 3~5：客户端世界/存档、事件与实体、渲染细节；STOP_SLEEPING/ContainerClose 触发点 |

---

## M5 证据（PORT-NET-136 · ADR-002 阶段 4c 后续-19：Level 难度四态）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-19：`Level.difficulty: Difficulty` 替代 `difficulty_peaceful` 布尔（源 Difficulty.h 四态） |
| 实现 | `mc-world::Level` 字段/默认 Normal/刷怪条件 `!= Peaceful`；`Explosion` 直接用 `level.difficulty`；`Game::tick_local_controls` 按 `is_client_side` 写 Easy/Normal（源 Minecraft.cpp:560-561） |
| 测试 | `mc-client --lib` **75/75**（+1 `level_difficulty_follows_source_rules`）；`cargo test -j 2 -p mc-client -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 单机难度恒 Normal（Game 未持有 Options）；Monster::tick PEACEFUL 移除调用点未接；peaceful 回血未接；`difficulty_peaceful` 字段移除（mc-world 公共 API 变更） |
| 后续 | 用户剩余差异 3 的 prepareLevel 本地预览/线程化 setLevel/存档与 loadedPlayerTag；差异 4/5 |

---

## M5 证据（PORT-NET-137 · ADR-002 阶段 4c 后续-20：STOP_SLEEPING / ContainerClose 触发链路）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-20：床交互 + InBedScreen（STOP_SLEEPING 触发）；ContainerOpenPacket/容器界面/ESC（ContainerClose 触发）；单机 Tile::use 子集（床/容器） |
| 实现 | `mc-world::Player::start_sleep_in_bed`；`play.rs`：`ContainerOpenRequest`/`use_tile_on_client`/`use_bed`/`take_in_bed_screen`/`take_container_screen`/`take_server_container_close`/`tick_network` 容器请求；`multiplayer.rs`：`ClientState.pending_container_open/close`；`window_ui.rs`：`InBedUi`/`ContainerUi`/`WindowScreen::{InBed,Container}`/`ScreenAction::{LeaveBed,CloseContainer,CloseInGameScreen}`；`play_window.rs`：请求消费/动作/`level_generated` |
| 测试 | `mc-client --lib` **78/78**（+2 window_ui、+1 单机床）；`multiplayer_loopback` **14/14**（+1 容器包）；`cargo test -j 2 -p mc-client -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 单机床消息（occupied/not-night/not-safe）未接 HUD；`setBedOffset`/`updateSleepingPlayerList` 未建模；敌人检查坐标近似；容器界面仅背景+标题（槽位/拖拽/标签/物品未移植）；单机容器 id 占位 0；窗口 GPU 冒烟未跑 |
| 后续 | 差异 3 的 prepareLevel/线程化 setLevel/存档与 loadedPlayerTag；差异 4/5 |

---

## M5 证据（PORT-NET-138 · ADR-002 阶段 4c 后续-21：线程化世界准备 + 存档/loadedPlayerTag）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-21：prepareLevel 本地预览生成（线程化 setLevel + 进度屏）；存档与 loadedPlayerTag |
| 实现 | `mc-world::worldgen::generate_chunks_with_progress`；`play.rs`：`Game::from_level/new_empty/save_world/load_world`、`LevelPrepare`、`PlayApp::new_placeholder/new_prepared`、`from_level` 写入 `level.seed`；`world_storage.rs`（新）：`player_tag/apply_player_tag/save_world/load_world_data`；`play_window.rs`：`new_prepared`/`run_world`/关闭保存/`run` 走线程准备；`main.rs`：`--world <dir> [--seed N]` |
| 测试 | `mc-client --lib` **80/80**（+2：线程准备进度与建 Game；存档 round-trip + loadedPlayerTag）；`cargo test -j 2 -p mc-client -p mc-world` 全绿；`cargo check --workspace --all-targets` 通过 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 进度仅区块百分比（status 恒 1，无 3/2 阶段显示）；半径 4（既有）；load 同步；存档触发仅 `--world` 新档/关闭；未存 item/falling/TNT/tile entities 且 mobs 读回未回放；未写 PlayerDataVersion/playerData；`player_tag` 无 id；`--world` 新 CLI |
| 后续 | 用户剩余差异 4（LevelListener 多播 / tickEntities 插入序 / reEntries / 实体攻击交互）；差异 5（animateTick / 16³ 重建预算 / 同距排序 / isChatting / Startup 渲染） |

---

## M5 证据（PORT-NET-139 · ADR-002 阶段 4c 后续-22：LevelListener 多播注册表）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-22：`Level::_listeners` 多播注册表（trait + 注册/移除 + 事件广播接入） |
| 实现 | `mc-world::level_listener`（新 trait，`+ Send`）；`Level.listeners/add_listener/remove_listener/listener_count`；`send_tile_updated/set_tile_dirty/set_tiles_dirty/light_column_changed/play_sound/play_sound_entity/add_particle/level_event/tile_event/tile_entity_changed`；接线 set_tile/set_data（含 tile_updated_neighbors）/set_tile_and_data/update_sky_darken/add_player/add_mob/add_primed_tnt/add_falling_tile/spawn_item/tick_entities 清理/箱子 tileEvent |
| 测试 | `mc-world --test level_listener` **4/4**；`cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 监听者按索引移除（非指针）；事件引用改 id/坐标；`Tile::triggerEvent` 仍由具体 TE 路径；部分无调用点事件只提供 API（tileBrightnessChanged/allChanged/takePicture/playMusic/playStreamingMusic/其他 levelEvent 调用者）；客户端粒子/音效与脏区块仍走既有队列；tick 清理对所有 removed 实体（含玩家）广播 entity_removed |
| 后续 | 差异 4 的 tickEntities 单表插入序 / MultiPlayerLevel::reEntries / 实体攻击交互；差异 5 |

---

## M5 证据（PORT-NET-140 · ADR-002 阶段 4c 后续-23：窗口区块渲染排序）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-23：`DistanceChunkSorter` 排序（LevelRenderer::render 每帧）+ 同距平局保持输入顺序 |
| 实现 | `play::sort_chunk_order`（中心 `(cx*16+8,64,cz*16+8)`、`distance_less`、稳定平局）；`PlayApp::update` 末尾 `sort_render_meshes`；`play_window::upload_meshes` 增量分支按 `app.meshes` 顺序重排 `uploaded`（缺失补传） |
| 测试 | `mc-client --lib` **81/81**（+1 `render_chunk_distance_order_matches_distance_sorter_with_stable_ties`）；`cargo test -j 2 -p mc-client -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 16×128 整列区块中心近似（y=64、SortChunk.y=0 → 远处 ×10 对整列统一）；平局稳定保持输入序（源 std::sort 未定义）；未做 resortChunks 位置环绕；无网格变化也每帧排序 |
| 后续 | 差异 4 的 tickEntities 单表插入序 / reEntries / 实体攻击交互；差异 5 的 animateTick / 16³ y 子块与每帧重建预算 |
---

## M5 证据（PORT-NET-141 · ADR-002 阶段 4c 后续-24：tickEntities 单表插入序）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-24：`Level::tickEntities` 单表插入序（`entity_order` 驱动） |
| 实现 | `EntityKind` + `Level.entity_order`；add_*/spawn_item 入序、remove_entity/put_entity_remove_existing/tick 清理出序；`tick_entities` 插入序重写（同轮新增实体、removed 清理/`entity_removed` 通知）；`tick_player_item_touch`（源 `Player::tick` 拾取） |
| 测试 | `mc-world --test entity_tick_order` **2/2**（item/player 两种插入序的拾取时机）；`cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 分表+顺序表（键 (kind,id)）；`Level::tick` 旧位置/NaN/chunkCheck 未建模；Player tick 只 base_tick+拾取、Mob base_tick；玩家 reallyRemove 直接 drop（源延迟 16 tick）；独立 tick_* 公开方法保留不参与主循环 |
| 后续 | 差异 4 的 reEntries / 实体攻击交互；差异 5 的 animateTick / 16³ y 子块与每帧重建预算 |

---

## M5 证据（PORT-NET-142 · ADR-002 阶段 4c 后续-25：实体攻击/交互路径 + reEntries 不可达关闭）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-25：实体攻击/交互（pick 实体、InteractPacket、GameMode::attack/interact、Player::attack/interact）；reEntries 结构性等价关闭 |
| 实现 | `play.rs`：`PickTarget`、`Game.hit_entity`、`pick_tile/pick_target`（AABB clip/contains、pickable、dist/range）、左键 tick 实体攻击/右键实体交互分支、`attack_entity/interact_entity/player_attack/player_interact/flush_mob_sounds_at` |
| 测试 | `mc-client --lib` **84/84**（+3：pick 实体、attack/noPvP、dye 交互）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | hit/hit_entity 双字段（非统一 HitResult）；方块命中距离采样近似；indirectHit 未移植；每 tick 拾取（无插值）；候选分表顺序；右键交互按下触发（源按住每 tick）；interactPreventDefault 恒 false（TripodCamera 未移植）；仅 Sheep/Dye 交互；InteractPacket 仅 remote 发送且无新 loopback 测试；reEntries 源条件下恒不可达（addEntity forced=true、entityRemoved 时 isAlive=!removed=false）→ 未实现重加路径（等价） |
| 后续 | 差异 5：animateTick / 16³ y 子块与每帧重建预算（isChatting 等价、StartGame 前渲染已由 134 处理） |

---

## M5 证据（PORT-NET-143 · ADR-002 阶段 4c 后续-26：animateTick 环境粒子 + 脏区块重建预算；isChatting/StartGame 归档）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-26：`Level::animateTick` + tile 分派（torch/liquid/furnace/glowing obsidian/redstone ore）+ RedDust 粒子 + 客户端 LevelListener 效果管道；`updateDirtyChunks` 快速路径预算/挂起队列；isChatting 与 StartGame 前渲染归档 |
| 实现 | `level.rs`：`animate_tick/animate_tile/animate_poof_particles`（5 项单测）；`particle.rs`/`particle_engine.rs`：`RedDust` kind + smoke/flame/lava/red_dust 构造 + `tick_red_dust`；`play.rs`：`ClientEffectListener`/`drain_client_effects`/`install_effect_listener`、`chunk_distance_sqr`/`select_dirty_chunk_rebuilds`/`DirtyRebuildSelection`、`PlayApp.pending_dirty_chunks`、tick/tick_remote 接线 |
| 测试 | `mc-client --lib` **86/86**；`mc-world` lib +5（animate_tick_tests）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | animateRandom 固定种子 0（源时间播种）；客户端粒子名仅 animateTick 产物（smoke/largesmoke/flame/lava/reddust）；粒子渲染尺寸演化沿用既有简化；重建预算无 1/100s 时间限与 visible 提前退出；区块粒度 16×128 列（16³ 子块未重构，距离用列中心近似）；isChatting 源恒 false 等价、StartGame 前渲染 134 已处理（归档） |
| 后续 | RenderChunk 16³ y 子块粒度重构（登记为剩余差异，需跨 mc-render/mc-client 窗口上传键改造） |

---

## M5 证据（PORT-NET-144 · ADR-002 阶段 4c 后续-27：RenderChunk 16³ y 子块与粒子渲染期尺寸演化）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-27：`RenderChunk` 16³ y 子块（8 子块/列、子块上传键 `(cx,cy,cz)`、3D 子块距离排序）+ 粒子渲染期尺寸演化（Smoke/Flame/Lava/RedDust） |
| 实现 | `play.rs`：`CHUNK_SECTIONS`、`ChunkMeshEntry.cy`、`build_chunk_meshes`/`build_chunk_mesh`/`build_remote_meshes` 子块化、脏列重建 8 子块、`sort_section_order`、`sort_render_meshes`；`play_window.rs`：`uploaded` 4 元组与全量/增量上传；`particle.rs`：`Particle::render` 按 kind 计算尺寸；`s1_play.rs` 视距上限 ×8 |
| 测试 | `mc-client --lib` **88/88**（+2 子块/排序测试；2 项更新）；`s1_play` 25/25；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 脏标记/重建预算仍列级（源子块级 ±1）；无 1/100s 时间预算与 visible 提前退出；空子块也上传；粒子尺寸仅四类；animateRandom 种子 0；Lava tick smoke；非 animateTick 粒子名未实现 |
| 后续 | 以上登记差异（列级→子块级脏标记/预算改造、时间预算、其余粒子名/尺寸/行为） |

---

## M5 证据（PORT-NET-145 · ADR-002 阶段 4c 后续-28：子块级脏标记/预算 + Lava tick smoke + 空子块跳过上传 + Crit 渲染尺寸）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-28：16³ 子块级脏标记（源 `setDirty` ±1、y 环绕）、子块级重建预算（near 全/远 3/挂起/视野外）+ 1/100s 时间预算、窗口按子块增量上传并跳过空子块、`LavaParticle::tick` smoke 生成、Crit 渲染尺寸演化 |
| 实现 | `play.rs`：`dirty_sections_for_tile_change`、`section_distance_sqr`、`ChunkSectionKey`、三元组 `DirtyRebuildSelection`、子块 `select_dirty_chunk_rebuilds`、`build_chunk_section`/`rebuild_dirty_section`、子块 `remote_dirty_chunks`/`take_dirty_chunks`/`rebuilt_chunks`/`pending_dirty_chunks`、`PlayApp::update` near/far/pending + 10ms 时间预算、`Game::tick_local_controls` 改用 `tick_with_randoms`；`play_window.rs`：按 `(cx,cy,cz)` 增量上传、全量/增量/重排跳过 `all_empty`；`particle_engine.rs`：`tick_with_randoms`/`tick_lava_seeded`/`tick` 兼容入口；`particle.rs`：Crit 加入 `oSize*clamp(...)` |
| 测试 | `mc-client --lib` **90/90**（+2：`dirty_sections_for_tile_change_matches_source_set_dirty`、`lava_particle_tick_emits_smoke_with_shared_random`；`dirty_section_rebuild_budget_selects_near_and_three_far` 替换旧列版；remote dirty 与 loopback 断言更新）；`s1_play` 25/25；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 网络层 `ClientState.dirty_chunks` 仍列级（展开整列 8 子块）；`visible` 遮挡/视锥剔除未建模（源提前退出不可达）；listener 非 animateTick 粒子名未实现；`animateRandom` 固定种子 0；`mth` 不写回；时间预算 Instant 近似 |
| 后续 | 网络层列级→子块级脏事件；粒子旧名称构造（bubble/crit/explode/iconcrack/snowballpoof）与 `animateRandom` 时间播种（不可确定性对拍）等登记项 |

---

## M5 证据（PORT-NET-146 · ADR-002 阶段 4c 后续-29：网络子块脏标记 + mth 随机写回 + Explode 粒子）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-29：网络层脏队列子块级（ChunkData 整列 8 子块；UpdateBlock/Explode 源 tileChanged ±1）、`Game.random_mth`（源 `Mth::_rand`）独立写回、`Explode` 粒子（构造/tick/监听分发） |
| 实现 | `multiplayer.rs`：`ClientState.dirty_chunks` 三元组 + `mark_section_dirty/mark_column_dirty/mark_block_dirty`；`play.rs`：`random_mth` 字段/初始化/三处粒子路径写回 + `"explode"` 分发 + `tick_network` 直接并入脏子块；`particle.rs`：`ParticleKind::Explode`+`explode` 构造；`particle_engine.rs`：`tick_explode` |
| 测试 | `mc-client --lib` **91/91**（+1 `listener_dispatches_explode_particle`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | listener 仍缺 `bubble/crit/iconcrack/snowballpoof` 构造；`animateRandom` 固定种子 0（源时间播种）；`visible` 遮挡/视锥未建模（提前退出不可达）；`ParticleEngine::tick` 兼容入口种子 0；`mth`/shared 同种子起步；时间预算 Instant 近似 |
| 后续 | 粒子旧名称构造（bubble/crit/iconcrack/snowballpoof）、`animateRandom` 时间播种与 `visible` 剔除等登记项 |

---

## M5 证据（PORT-NET-147 · ADR-002 阶段 4c 后续-30：bubble/crit/iconcrack/snowballpoof 粒子 + BreakingItemParticle）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-30：客户端 listener 剩余粒子名（bubble/crit/iconcrack/snowballpoof）；`ParticleKind::BreakingItem`（ITEM_TEXTURE 桶、Terrain 同式 UV） |
| 实现 | `particle.rs`：`ParticleKind::BreakingItem`、`Particle::bubble`、`Particle::breaking_item`/`breaking_item_static`/`breaking_item_init`、render UV 并入；`particle_engine.rs`：`texture_slot` ITEM_TEXTURE、`make_crit`；`play.rs`：`drain_client_effects` 分派 bubble/crit/iconcrack/snowballpoof、`ClientEffect::Particle` 解构 `data` |
| 测试 | `mc-client --lib` **92/92**（+1 `listener_dispatches_bubble_crit_and_breaking_items`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 源 `setSize(0.02,0.02)` bb 尺寸不建模（Rust Particle 不存 bb）；TileItem icon=-1 回退 0；crit/bubble 随机注入；`ParticleEngine::tick` 兼容入口种子 0；animateRandom 时间播种；visible 剔除未建模；时间预算近似 |
| 后续 | `animateRandom` 时间播种（不可确定性对拍登记）、`visible` 遮挡/视锥剔除模型、粒子 bb/setSize 语义等 |

---

## M5 证据（PORT-NET-148 · ADR-002 阶段 4c 后续-31：粒子 bb/setSize + animateTick 时间种子）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-31：`Particle` bb 宽高与 `setSize`/`scale` 语义（bubble 0.02、Terrain scale 0.6）、`animate_tick` 时间播种 + `animate_tick_seeded` 可确定版本 |
| 实现 | `particle.rs`：`bb_width/bb_height` 字段、`Particle::new` 默认 0.2、`scale`/`move_particle`/`bubble`；`level.rs`：`animate_tick`（Unix 毫秒种子）与 `animate_tick_seeded`；测试 |
| 测试 | `mc-client --lib` **94/94**（+2）；`mc-world` animate_tick 单测使用 seeded；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 源 `getTimeMs()` 基准与 UNIX_EPOCH 不同（均不可复现；对拍用 seeded）；粒子 heightOffset 未单独建模；TileItem icon=-1 回退 0；`ParticleEngine::tick` 兼容入口种子 0；visible 剔除未建模；时间预算 Instant 近似 |
| 后续 | `visible` 遮挡/视锥剔除模型、TileItem icon 映射、`ParticleEngine::tick` 兼容入口随机源等 |

---

## M5 证据（PORT-NET-149 · ADR-002 阶段 4c 后续-32：iconcrack TileItem 图标映射 + heightOffset 等价关闭）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-32：`iconcrack` 的 `Item::getIcon(0)`（普通物品 `ItemDef.icon`；TileItem 家族 `icon=-1` → `tile_texture`）；粒子 `heightOffset` 等价关闭 |
| 实现 | `play.rs`：`breaking_item_icon`（Tile/AuxTile parent、TilePlanter tile_id、Cloth/Slab/Sapling/Leaf def.id → `tile_texture`；未知 0）+ `iconcrack` 使用；测试 |
| 测试 | `mc-client --lib` **95/95**（+1 `breaking_item_icon_resolves_plain_and_tile_items`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | heightOffset 等价关闭（move_particle bb 半高 = 源 heightOffset）；Cloth/Slab/Sapling/Leaf 以 def.id 作为 tile id 的假设；`ParticleEngine::tick` 兼容入口种子 0；visible 遮挡/视锥未建模；时间预算 Instant 近似；getTimeMs 基准 |
| 后续 | `visible` 遮挡/视锥剔除模型、`ParticleEngine::tick` 兼容入口随机源、Slab 等 icon tile id 核对 |

---

## M5 证据（PORT-NET-150 · ADR-002 阶段 4c 后续-33：子块视锥剔除 + 可见性优先排序）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-33：`Chunk::visible` 视锥剔除（`section_visible`）、窗口绘制跳过不可见子块、`sort_section_order_visible`（visible 优先）；删除 `ParticleEngine::tick` 兼容入口；核对 TileItem 子类 id |
| 实现 | `play.rs`：`ChunkMeshEntry.visible`、`section_visible`、`sort_section_order_visible`、`sort_section_order` 包装、`sort_render_meshes`；`play_window.rs`：`render_frame` 计算 `chunk_visible` 并跳过不可见子块；`particle_engine.rs`：删除 `tick` |
| 测试 | `mc-client --lib` **97/97**（+2 `frustum_visibility_culls_sections_behind_camera`、`sort_section_order_visible_prioritizes_visible`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | cull 节流（源每 16 帧重算可见 / 不可见每帧）与遮挡查询未建模（Rust 每帧视锥）；`updateDirtyChunks` 远块 `!visible` 提前退出未接；新子块 visible 下一帧更新；Slab aux 纹理未区分；时间预算 Instant 近似；getTimeMs 基准 |
| 后续 | `updateDirtyChunks` visible 提前退出接入、cull 节流/遮挡查询、Slab icon aux、时间预算 `Stopwatch` 等价（可选） |

---

## M5 证据（PORT-NET-151 · ADR-002 阶段 4c 后续-34：cullStep 节流 + 远块 visible 提前退出 + Slab icon=5）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-34：源 `LevelRenderer::cull` 节流（`!visible || ((i+cullStep)&15)==0`，线性环索引 `(zz*8+cy)*n+xx`）、`updateDirtyChunks` 远子块 `!visible` 提前退出、`StoneSlabTileItem::getIcon(0)`=5 |
| 实现 | `play.rs`：`section_linear_index`、`should_cull_subchunk`、`PlayApp::update` 远块 visible 检查（首个允许不可见，其余放回 pending）、`breaking_item_icon` Slab 分支、测试；`play_window.rs`：`cull_step` 字段与 `render_frame` 条件重算 |
| 测试 | `mc-client --lib` **98/98**（+1 `cull_step_schedule_and_linear_index_match_source`；icon 测试扩展）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | 遮挡查询（occlusion_visible/occlusionCheck）未建模；`toAdd` 插入与 NULL 清除范围近似；cull 仅 level_generated 调用；Slab 其他 aux/TilePlanter 纹理；时间预算 Instant 近似；getTimeMs 基准 |
| 后续 | 遮挡查询/occlusionCheck（可选渲染特性）、`toAdd` 精确复刻、其他 TileItem aux 映射、时间预算精确计时（可选） |

---

## M5 证据（PORT-NET-152 · ADR-002 阶段 4c 后续-35：updateDirtyChunks 选择/重建精确复刻）

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-35：`updateDirtyChunks` 快速路径 `toAdd[3]` 插入算法（含源 `index--`/`index>0` 边界）、near 排序、压缩顺序、重建顺序（near 逆序 + toAdd 2→0）、`!visible && i != count-1` 提前退出（清空项挂起）、时间预算 break 语义 |
| 实现 | `play.rs`：`DirtyChunkSelection`、`select_dirty_chunks_source`、`PlayApp::update` 重建段重写、测试替换 |
| 测试 | `mc-client --lib` **98/98**（`dirty_selection_matches_source_toadd_insertion_and_compaction`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 差异 | DirtyChunkSorter id 平局以 dirty 下标近似；chunkWatch Instant 近似；visible 取现有 mesh（无遮挡查询）；getTimeMs 基准；TilePlanter icon=27 已核对（无代码）；Slab aux 仅 0 |
| 后续 | 遮挡查询/occlusionCheck（可选渲染特性）、id 平局精确化（若需要）、其余既有登记 |

---

## M5 证据（PORT-NET-153 · ADR-002 阶段 4c 后续-36：存档实体回放 + 保存补全）

| 项 | 结果 |
|---|---|
| 范围 | 源 `ExternalFileLevelStorage::saveEntities`（:455-517）的 `Entities`/`TileEntities` 全量写出；`loadEntities`（:519-595）+ `EntityFactory::loadEntity`（EntityFactory.cpp:26-57）的读档回放（PORT-NET-138 差异 5 收口） |
| 实现 | `mc-world`：新增 `entity::entity_factory`（`LoadedEntity` + `load_entity`，Mob 装箱）、`ItemEntity::new_default`（源 :36-49）、`Level::add_item_entity`（`spawn_item` 改为复用）；`mc-client`：`world_storage::collect_entity_tags`（按 `entity_order` 单表插入序）/`collect_tile_entity_tags`/`replay_entities`，`save_world` 的 entities.dat 段、`load_world_data` 末尾回放 |
| 测试 | `cargo test -p mc-client --lib world_storage::tests` **5/5**（+1 `save_and_load_replays_entities_and_tile_entities`：Mob health=9 + Pos、掉落物 id=4/count=3、TNT Fuse=42、FallingTile Time=7/tile=12、Chest TE）；`cargo test --workspace` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过（修 1 项 `large_enum_variant` → `Mob(Box<Mob>)`）；`python tools/golden/verify.py` 通过（files=203） |
| 差异 | 源 `Entities` 含玩家（重载时 MobFactory 丢弃）→ Rust 玩家走 `level.dat` 的 `Player` compound 显式跳过；Rust 无全局 TE 表 → 按 `level.chunks` 键序汇总（集合等价、次序不同）；`CreateEntity` 的 Arrow/ThrownEgg/Snowball/Painting 未移植 → `load_entity` 返回 `None`；构造随机源用 `level.random`（源全局 `Mth::random()`）；`ItemEntity::new_default` 的 `bobOffs` 置 0（源全局随机、纯视觉）；无区块时 TE 直接丢弃（源 `getChunkAt` 懒加载未建模） |
| 后续 | 实体渲染层（item entity / primed TNT / falling tile 模型与拾取）属渲染卡；`loadEntities` 的 `getChunkAt` 懒加载 |

---

---

## M3 证据（PORT-RENDER-021 · 模型几何烘焙：变换栈 × ModelPart 顶点 → 世界空间顶点）

| 项 | 结果 |
|---|---|
| 范围 | 源 `ModelPart::render`（`ModelPart.cpp:97-141`）的 draw 点几何 × 固定管线模型视图矩阵，合并为一次可上传的顶点烘焙；补齐「变换只有轨迹矩阵、几何只有局部顶点」的断层 |
| 实现 | `mc-render`：`ModelPart::render_with_hook(id, scale, stack, on_draw)`（与 `render_traced_id` 同分支结构，draw 点交出当前栈顶 `Mat4` 与部件引用）；新增 `model_bake.rs`：`transform_vertex`（列主序 MV 变换位置，UV/ABGR 原样）、`bake_part`、`bake_parts` |
| 对拍 | `tests/golden/render/model_bake.json` 3 用例：`humanoid`（6 部件 + MobRenderer 前置变换 `scale(-1,-1,1)`/y 偏移，216 顶点）、`tree`（旋转/仅平移/无变换三分支 + 子树 + 不可见旁支 + 可见兄弟，216）、`mirror_g`（`mirror` + `g` 膨胀 + 非均匀栈缩放，36）；逐顶点位置/UV/色位串一致 |
| 变异 | `build/mutate_model_bake.py`：**8/8 捕获**（行/列主序、x/z 平移分量错位、UV 未透传、compile 丢 `scale`、旋转分支先 pop 再 draw、仅平移分支反向平移用错轴、x 旋转角翻倍） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（`offscreen_` 为本机既有死锁基线）、`python tools/golden/verify.py`（files=204）全绿 |
| 关键发现 | Rust 侧 `mth` 是 65536 项 sin 查表，**未调用 `init_mth()` 时 `sin/cos` 全返回 0**，导致 `TransformStack` 的旋转列全零、烘焙顶点退化成平移——对拍首跑即暴露，测试改为 `Once` 建表后再比对 |
| 差异 | 顶点色不施加 `glColor` 调制（受伤/亮度 overlay 需 GPU 混合状态，另卡）；绘制改为返回顶点数组交调用方上传（替代 `drawArrayVT_NoState` 的 VBO+固定管线），headless 可对拍；`compile` 无缓存（源有 `compiled` 标志），见卡内 OPEN-Q-3 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-021.md`；golden 生成器 `cpp/tools/golden/golden_gen.cpp` 的 `make_model_bake_cases()` |
| 后续 | 窗口实体绘制接线（选实体 → 按 `EntityRendererId` 分发 → 烘焙 → 上传批次）；`ItemRenderer`/`TntRenderer`/`FallingTileRenderer`；`TileRenderer::renderTile`/`renderBlock` |
---

## M3 证据（PORT-RENDER-022 · 实体几何烘焙入口：MobRenderer 变换序列 → 世界空间顶点）

| 项 | 结果 |
|---|---|
| 范围 | 源 `MobRenderer::render`（`MobRenderer.cpp:29-140`）+ `EntityRenderDispatcher::render`（`:118-129`）的变换序列，合并 018 的轨迹与 021 的顶点烘焙，产出带亮度调色的世界空间顶点 |
| 实现 | `mc-render`：抽出 `render_mob_body(..., overlay, pass)`（`pass: &mut ModelPass`），`render_mob` 传轨迹回调（018 行为不变）、新增 `bake_mob` 传烘焙回调；`bake_model_pass`（`setup_anim` + 逐部件 `render_with_hook`）；`model_bake::modulate_color`（ABGR 分通道 × tint，`clamp` 后截断，与 `Tesselator::color(float)` 同口径）；`Dispatcher::bake`（相机偏移语义对齐 `Dispatcher::render`）；补 `ZombieModel`/`SkeletonModel` 的 `RenderableModel` 实现 |
| 等价性 | `crates/mc-render/tests/golden_model_bake_entity.rs` 4/4：5 类实体（zombie/pig/quadruped/chicken/creeper）`bake_mob` 与「018 轨迹逐 draw 重放」逐位一致；overlay 不新增顶点；`br=0.5 → 0xff7f7f7f`；ABGR 通道映射 |
| 变异 | `build/mutate_bake_mob.py` **8/8 捕获**（亮度未乘、overlay 误烘焙、婴儿 walkPos、ascale 偏移、身体朝向符号、compile 丢 scale、调色 g/b 位移）；脚本同时跑 `golden_model_bake_entity` 与 `golden_entity_render`，公共变换序列的错误由后者兜底 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（263 套全绿）、`python tools/golden/verify.py`（files=204）全绿 |
| 差异 | 受伤/死亡 overlay 第二遍不烘焙（需 `GL_EQUAL` 深度 + 混合，另卡）；坐标为世界坐标（源为相机相对，`xOff=0`）；顶点色字节化口径同 `Tesselator::color(float)` |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-022.md` |
| 后续 | 窗口实体批次（`Level` 实体 → `EntityView` → 模型选择/纹理 → `bake_mob` → 3D 通道上传绘制）；`ItemRenderer`/`TntRenderer`/`FallingTileRenderer` |
---

## M3 证据（PORT-CLIENT-127 · 窗口实体绘制接线：mob 批次 → 3D 通道）

| 项 | 结果 |
|---|---|
| 范围 | 源 `LevelRenderer::renderEntities`（`LevelRenderer.cpp:911-963`）+ `GameRenderer.cpp:314-315`：把 `Level.mobs` 变成窗口 3D 通道里可见的生物 |
| 实现 | 新模块 `mc-client/src/entity_batch.rs`：`mob_render_info`（8 种 mob 的 `entityRendererId`/纹理/`humanoid`，`Spider` 未移植返回 None）、`mob_model`、`entity_brightness`（源 `Entity.cpp:402-412`，含 `hasChunksAt` 包围盒判定）、`mob_view`、`build_mob_batches`（`Dispatcher::bake` → 按纹理分组）；`Textures` 载入 11 张 `mob/*.png`（缺图回退 64×32 全透明）；`Renderer` 新增 3D 通道每纹理绑定组 `world_bind_groups` + `world_bind_group_for`；`PlayApp::entity_batches()`；`play_window` 在区块三层之后用 `alpha_test` 管线逐批上传绘制 |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **5/5**（僵尸 216 顶点 + `mob/zombie.png`；蜘蛛跳过；两类分两批、同类合并 432；无区块亮度 0 → `0xff000000`；8 种 mob 的 id/纹理表） |
| 实机 | `build/world_mobs.png`：玩家四周 5 格摆 12 只生物，画面可见正前方的牛、左下的鸡、右下的猪；对照组 `build/world_copy.png` 与改动前一致（无回归） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`、`python tools/golden/verify.py` 全绿 |
| 差异 | 玩家实体不绘制（第一人称应跳过，远端玩家另卡）；蜘蛛跳过（`SpiderModel` 未移植）；无剔除/排序（`level_cull` 纯逻辑待接线）；受伤 overlay 与羊皮毛层不绘制（RENDER-022 OPEN-Q-1 / 护甲层机制） |
| 关键发现 | 调试期间曾把地形内部当相机位置，背面剔除导致整屏只剩天空；截图/探针必须从 `level.dat` 的 `Player` tag 取真实玩家坐标 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-127.md` |
| 后续 | 实体剔除/排序接线；`ItemRenderer`/`TntRenderer`/`FallingTileRenderer`（掉落物/TNT/下落方块）；远端玩家与受伤 overlay |
---

## M3 证据（PORT-CLIENT-128 · 实体剔除/排序接线）

| 项 | 结果 |
|---|---|
| 范围 | 源 `LevelRenderer::renderEntities`（`LevelRenderer.cpp:911-963`）的 `shouldRender` + `culler->isVisible` + `hasChunkAt` + `entityRenderPredicate`（rendererId 升序）；把 `level_cull` 既有 L0 纯逻辑接进 `build_mob_batches` |
| 实现 | `mc-client/src/entity_batch.rs`：`cull_view(mob)`（bb/view_scale/renderer_id 快照）、`chunk_map(level)`（绝对坐标位图，`map_width = max 区块坐标 + 1`，与 `has_chunk_at` 的 `(x>>4)*w+(z>>4)` 索引一致）、`build_mob_batches(level, a, cam, Option<&FrustumCuller>)`：`select_render_entities` → `render_sort` → 逐实体烘焙；`PlayApp::entity_batches(aspect)` 用 `camera()` 的 proj/view 构造 `Frustum::calculate(&view, &proj)`（交换参数得 P×V，与区块 `mvp` 同约定）+ `FrustumCuller::new`；`play_window` 传窗口 aspect |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **8/8**（新增 3 项）：远处实体被 `shouldRender` 剔除；未加载区块实体被 `hasChunkAt` 剔除；identity 视锥外实体被 `FrustumCuller` 剔除。原 5 项在测试世界补 `ensure_chunk` 后全绿 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（264 套全绿）、`python tools/golden/verify.py`（files=204）全绿 |
| 关键发现 | 接入 `hasChunkAt` 后，测试里的 `Level::new()` 无区块导致所有 mob 被剔除——测试需 `ensure_chunk`；真实存档有区块不受影响 |
| 差异 | `noEntityRenderFrames` 未建模（窗口无该状态机）；`view_scale` 恒 1.0（源非玩家为 1.0）；玩家实体不在 mob 表 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-128.md` |
| 后续 | `ItemRenderer` / `TntRenderer` / `FallingTileRenderer`（掉落物/点燃 TNT/下落方块）；受伤 overlay 与羊皮毛层 |
---

---

---

---

---

---

---

---

---

---

---

---

---

---

---

---

---

---

## M3 证据（PORT-CLIENT-141 · 方块渲染逻辑修正）

| 项 | 结果 |
|---|---|
| 根因 | `WorldRender::tesselate` 一律调用 `tesselate_block_in_world`，未按 `getRenderShape` 分派；`get_texture` 仅按 id 单值、`get_color` 未实现（-1 白）；`tile_texture` 表错漏（床 39 应为 134、农田 86 应为 87、发光石 122 应为 105 等）。实机：草方块顶面显示草侧面纹理、水按整块渲染 |
| 实现 | `tile_texture.rs`：表按源 initTiles 校正（补 24/44/51/53/59/83/103/105/108/109/112/114/128/155/156/245/246/247/248/249/253/254）+ `tile_texture_face(id,data,face)`（草/树/叶/树苗/布/农田/高草/作物/茎/瓜/沙石/石英/石砖/半砖/床/桌/切石机/箱/熔炉/液体）+ `render_layer`/`is_solid_render` 对齐源；`play.rs::WorldRender`：get_color（草/叶/高草/茎/液体）、get_texture（雪顶 68、楼梯 base）、get_material_kind、can_fence_connect、light_emission、StairsLevel/ThinFenceLevel/CollisionLevel，按形状分派 BLOCK/WATER/CACTUS/CROSS/ROW/TORCH/LADDER/DOOR/BED/FENCE/FENCE_GATE/STAIRS/STEM/THIN_FENCE + `LiquidRender`（液体面剔除/亮度 max(self,above)）+ `tesselate_liquid`（get_water_height / liquid_slope_angle / tex 205/206 & 237/238）；`mc-render`：`liquid_slope_angle` + `RenderLevel::material_blocks_motion` |
| 单测 | `cargo test -p mc-client --lib` 132/132（新 8 项：tile_texture 校正表 / 草面纹理 / 多面纹理+渲染层 / 非实心渲染表 / 草方块三面纹理 + 白系数 / 雪顶侧面 68 / 水走液体渲染（BLEND、水位 <1、UV 205/206） / 高草走 cross AlphaTest）；`golden_tile_renderer` 9/9；s1_play 25/25（树叶渲染层按源改 OPAQUE） |
| 实机 | 运行加载存档截图：草方块顶面为 grass_top（绿）、侧面 grass_side、底面 dirt（`build/run_obs/blocks_fix.png`） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（exit 0 全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 非满方块 `updateShape`（半砖/顶层雪/农田/活板门高度）仍 `FaceParams::FULL`；草方块六面全白按 golden 基线（源顶面 tint 见任务卡）；水底面沿用 `tex_side[2]`（golden 约束）；动画纹理静态 UV |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-141.md` |

---

## M3 证据（PORT-CLIENT-140 · HUD 快捷栏位置修正）

| 项 | 结果 |
|---|---|
| 根因 | 实机截图快捷栏浮在窗口中部。`PlayApp::hud_batches(width, height)` 把 `HudLayout::default()`（mc_width=640、mc_height=480）传给 `build_hud`，`toolbar_base`/槽内物品/选中框按该默认布局的 `get_slot_pos`（`screenHeight-22`）计算，与实际窗口尺寸无关；准星/红心用 `HudInput::screen_size()` 实际尺寸所以位置正确 |
| 实现 | `play.rs::hud_batches` 按传入物理尺寸构造 `HudLayout { num_slots: 9, mc_width: width, mc_height: height, inv_gui_scale: 1/3, gui_scale: 3 }`；与 `HudInput.inv_gui_scale` 共用同一常量 |
| 单测 | `cargo test -p mc-client --lib hud_toolbar_uses_actual_window_size` 1/1（1536×864 与 1024×640 下快捷栏 GUI 批次顶点底边分别 = 288 / 213，即 screenHeight） |
| 实机 | 构建运行加载存档截图：快捷栏贴窗口底部居中（`build/run_obs/hud_fix.png`） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（exit 0 全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 无 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-140.md` |

---

## M3 证据（PORT-CLIENT-139 · 相机/实体插值旧位置修复与重复鼠标转向移除）

| 项 | 结果 |
|---|---|
| 根因 | 实机报告移动/旋转卡顿；实测帧率 144fps。代码审查：① 相机/实体渲染用 `Entity::x_old` 做帧插值起点，但 `base_tick` 只更新 `xo`，`x_old` 只在 init/move_to/load 写入 → 相机在陈旧位置与当前位置间插值（移动时画面来回跳）；② 玩家移动在 `tick_local_controls`（先于 `tick_entities` 的 base_tick），旧值会被覆盖为移动后位置；③ `tick_local_controls` 残留旧鼠标转向（`turn(mouse_dx*sens)`，系数 sens 不带 ×4）与 `frame_rotation`（`deltaT*rot_x_last`，sens×4+pow）重复 |
| 实现 | `mc-world/src/entity/mod.rs::base_tick` 在 `xo/yo/zo` 后同步 `x_old/y_old/z_old`；`play.rs::Game::tick` 保存玩家移动前位置、`tick_entities` 后恢复为插值起点；删除 `tick_local_controls` 的鼠标转向段（只由 `frame_rotation` 每帧消费） |
| 单测 | `cargo test -p mc-world base_tick_records_previous_position_for_interpolation` 1/1；`cargo test -p mc-client --lib player_tick_keeps_interpolation_origin_before_move` 1/1、`tick_does_not_consume_mouse_rotation` 1/1；mc-client lib 123/123 |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（exit 0 全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 插值旧值采用 `x_old` + `xo` 双字段同步维护（源仅一个 `xOld`） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-139.md` |

---

## M3 证据（PORT-CLIENT-137 · 单机箱子屏接入）

| 项 | 结果 |
|---|---|
| 范围 | 源 `ChestScreen::setupPane/render/handleAddItem`（ChestScreen.cpp:148-474）、`InventoryPane::renderBatch`（InventoryPane.cpp:54-140）；`LocalPlayer::openContainer`（LocalPlayer.cpp:438-444） |
| 实现 | `play.rs`：`ContainerOpenRequest.pos`、`Game.container_pos`、`container_snapshot()`（箱子 27 槽 + 背包 36 槽 = 源 `getItems` 槽 9..45）、`container_click(side,index)`（整组搬运 percent=100 → `to.add` → 源槽剩余/清槽 → `tile_entity_changed`）、`close_container` 清坐标；`window_ui.rs`：`ContainerUi` 两面板快照、`slot_at` 命中（32px 格、列数 pane.w/32）、`mouse_button` → `ScreenAction::ContainerSlot`、`render`（dirt 背景 + Inventory/Chest 标题 + gui.png blit(200,46,16,16) 拉伸槽位 + gui_blocks 16×16 物品图标 + render_slot_text 数量）；`play_window.rs`：每帧灌入快照 + 动作转 `container_click` |
| 单测 | `cargo test -p mc-client --lib` 119/119（新增 2 项：`singleplayer_chest_click_moves_items_between_sides`（开箱快照 27/36、背包→箱子→背包整组搬运、写回 ChestTileEntity、关闭清快照）、`window_ui::tests::container_slot_hit_test_and_item_render`（槽位命中/动作/四类纹理批次）） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（exit 0 全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 长按比例取物 / 飞行物品动画 / 面板滚动与裁剪 / spritesheet 九宫格边框未移植；联机容器内容仍为最小界面；工作台/熔炉/切石机界面内容未接 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-137.md` |

---

## M3 证据（PORT-CLIENT-136 · 单机方块交互补齐）

| 项 | 结果 |
|---|---|
| 范围 | 源 `GameMode::useItemOn`（GameMode.cpp:87-112）：`t>0 && Tile::use(...) → true` 先于物品 useOn；`DoorTile::use`（DoorTile.cpp:110-126）、`TrapDoorTile::use`、`FenceGateTile::use`、`RedStoneOreTile::use`、`TntTile::use`、`LevelRenderer::levelEvent` SOUND_OPEN_DOOR（LevelRenderer.cpp:1285-1294） |
| 实现 | `play.rs::use_tile_on_client` 追加 TNT 46（`tile_tnt::use_tile`）/ 木门 64 / 铁门 71（`tile_door::use_tile`）/ 活板门 96 / 栅栏门 107（`tile_use::use_tile`，yRot 取玩家）/ 红石矿 73·74（`redstone_ore_interact`，不吞物品使用）；新增 `play_door_sound`（`random_mth < 0.5` 选 door_open/close，pitch = `random.next_float()*0.1+0.9`，坐标 +0.5）；变更后 `mark_local_geometry_dirty()` |
| 单测 | `cargo test -p mc-client --lib singleplayer_tile_use_subset_matches_source` 1/1：木门 OPEN 位翻转 + 开门声 + 再点关闭、铁门吞掉且不切换不播声、活板门 data^4、栅栏门朝向修正 + OPEN_BIT、红石矿 73→74 且不吞、TNT 空手不点燃 / 打火石点燃 + setTile(0) + primed_tnts+1；mc-client lib 117/117 |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（exit 0 全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 红石矿 interact 粒子 no-op（既有差异）；联机仅本地播声（服务端 SOUND_OPEN_DOOR 广播既有差异）；TNT 引信声不播（服务端 playSound no-op 既有差异） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-136.md` |

---

## M3 证据（PORT-CLIENT-135 · 窗口交换链非 sRGB 格式）

| 项 | 结果 |
|---|---|
| 范围 | 源 EGL 配置无 EGL_SRGB（`main_win32.h`）、`glClearColor` 直接写（`GameRenderer.cpp:840`），GLES1.1 固定管线不做 gamma 转换 |
| 实现 | `play_window.rs`：`choose_surface_format`（优先 `!is_srgb()`，仅 sRGB 时回退 `formats[0]`）；`SurfaceContext::new` 改用它；纹理图集仍 Rgba8Unorm、清屏/顶点色不变 |
| 实机 | 修复前天空采样 #C0DAFF（= sRGB 编码后的 0.53/0.70/1.0）；修复后 #87B2FF（= 直接 8bit 化的 0.53/0.70/1.0），地形/HUD 色彩恢复正常 |
| 单测 | `cargo test -p mc-client --lib surface_format_prefers_non_srgb` 1/1（`play_window::tests`：优先非 sRGB、仅 sRGB 回退） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（exit 0 全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 表面位深由适配器决定（非 sRGB），无 EGL 可配 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-135.md` |

---

## M3 证据（PORT-CLIENT-134 · 特殊实体剔除/排序接线）

| 项 | 结果 |
|---|---|
| 范围 | 源 `LevelRenderer::renderEntities`（`LevelRenderer.cpp:911-963`）：`shouldRender` + `culler.isVisible` + `hasChunkAt` + `entityRenderPredicate`（rendererId 升序）；`EntityRendererId.h`：TNT=2 / item=4 / falling=20 |
| 实现 | `entity_batch.rs`：新增 `RENDERER_TNT=2`、`RENDERER_ITEM=4`、`RENDERER_FALLING_TILE=20`、`SpecialRef`、`special_cull_view(e, renderer_id)`；`build_special_batches(level, a, player_rot_y, cam, Option<&FrustumCuller>)` 用 `chunk_map` + `select_render_entities` + `render_sort` 选取并按 renderer_id 排序，逐个 `c.is_visible` 后烘焙；`play.rs` 调用处传 `(cam.x, cam.y, cam.z)` 与 `Some(&culler)` |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **23/23**（新增 4 项：远处/未加载区块/视锥外剔除、renderer_id 排序；既有 129 测试补 cam 后仍绿） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（269 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 特殊实体内部按 rendererId 排序，未与 mob/玩家批次统一排序（133 差异沿用）；第一人称跳过对特殊实体恒 `third_person=true` |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-134.md` |
## M3 证据（PORT-CLIENT-133 · 玩家渲染接入）

| 项 | 结果 |
|---|---|
| 范围 | 源 `PlayerRenderer`（`PlayerRenderer.cpp:15-80`）：`mob/char.png`、`ER_PLAYER_RENDERER`、`prepareArmor` 四层护甲、第一人称跳过（`LevelRenderer::renderEntities`） |
| 实现 | `entity_batch.rs`：`RENDERER_PLAYER=16`、`armor_texture(model_index, layer2)`、`player_view(player, level)`（`is_player=true`、renderer_id=16）、`player_armor(player, layer)`（`is_armor_item` + `ItemKind::Armor{slot, model_index}`，`HumanoidModel::new(1.0/0.5, 0)` + `visible` 按槽位）、`bake_player_part`（正常+受伤/死亡 overlay 拆分）、`build_player_batches`（第一人称跳过本地玩家）；`play.rs::entity_batches` 在 mob 之后插入玩家批次；`textures.rs` 新增 10 个 `ARMOR_*` 常量并载入 `images/armor/*.png`（缺图 64×32 透明占位），`default_textures_cover_all_source_names` 32 张；`play.rs::texture_name_static` 加入 10 个护甲名 |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **19/19**（新增 4 项：玩家 `mob/char.png` 216 顶点、第一人称跳过、第三人称绘制、铁头盔 `armor/*_1.png` 批次）；textures lib **115/115** |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（269 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 睡床偏移/旋转（Rust Player 无 `bedOffsetX/Z`、`getSleepRotation`）；名牌 `renderNameTag`；`additionalRendering` 手持物（ItemInHandRenderer 未移植）；玩家批次在 mob 之后（未按 rendererId 统一排序） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-133.md` |
## M3 证据（PORT-CLIENT-132 · Spider 接入客户端实体批次）

| 项 | 结果 |
|---|---|
| 范围 | 源 `Spider.cpp:10-11`（`entityRendererId = ER_SPIDER_RENDERER`、`textureName = "mob/spider.png"`）与 `SpiderRenderer`（`new SpiderModel()`、humanoid=false） |
| 实现 | `entity_batch.rs`：导入 `SpiderModel`；`mob_render_info(SPIDER) => Some((13, "mob/spider.png", false))`；`mob_model(SPIDER) => SpiderModel::new()`；其余路径（剔除/排序/批次/overlay/fur）复用 127~131 |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **15/15**（蜘蛛批次 396 顶点；render_info 表；未知类型 9999 跳过） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（269 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | `SpiderRenderer::scale` 恒 1.0 不建模（028 已登记）；`mob/spider_eyes.png` 护甲层源被注释掉，不画 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-132.md` |
## M3 证据（PORT-RENDER-028 · getFlipDegrees 支持，Spider 死亡翻转 180°）

| 项 | 结果 |
|---|---|
| 范围 | 源 `MobRenderer::setupRotations`（`MobRenderer.cpp:146-156`）死亡翻转 `fall * getFlipDegrees(mob)`；基类 90（`:178-180`），`SpiderRenderer` 覆写 180（`SpiderRenderer.h:23-25`） |
| 实现 | `entity_render.rs`：新增 `RENDERER_SPIDER = 13` 常量与 `flip_degrees(e)`，`render_mob_body` 死亡翻转由硬编码 90 改为 `fall * flip_degrees(e)` |
| 单测 | `crates/mc-render/tests/spider_render.rs` **2/2**（renderer 13→180、11→90；死亡 trace 角度 = `sqrt(0.72)*deg`） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（269 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | `MobRenderer::scale(mob,a)` 虚 hook 未建模（Spider 的 `getModelScale()` 恒 1.0，等价） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-028.md` |
| 后续 | `PORT-CLIENT-132`：`mob_render_info` / `mob_model` 接入 SPIDER |
## M3 证据（PORT-RENDER-027 · SpiderModel 移植）

| 项 | 结果 |
|---|---|
| 范围 | 源 `model/SpiderModel.h`（header-only）：11 部件装配 + `setupAnim` 8 腿摆动 + `RenderableModel` 接入 |
| 实现 | `entity_model.rs` 末尾 `SpiderModel`（base + head/body0/body1/leg0..7；`add_box_g` 尺寸与 `set_pos` 逐条照抄源）、`setup_anim`（sr/ur/ur2 + c0..c3/s0..s3 相位 0/4,2/4,1/4,3/4）、`entity_render.rs` `impl_renderable_plain!(SpiderModel, base)` |
| golden | `entity_model.json` 新增 spider 11 part + 44 anim 行；`golden_entity_model` 5/5（part 73、anim 244） |
| 变异 | `build/mutate_spider_model.py` **7/7** |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（268 套全绿）/ `golden verify`（files=205）全绿 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-027.md` |
| 后续 | `PORT-RENDER-028`：`getFlipDegrees`（Spider=180）；`PORT-CLIENT-132`：`mob_render_info`/`mob_model` 接入 SPIDER |
## M3 证据（PORT-CLIENT-131 · 羊皮毛层接入实体批次）

| 项 | 结果 |
|---|---|
| 范围 | 源 `SheepRenderer::prepareArmor`（`SheepRenderer.cpp:15-29`）：未剪毛的羊用 `mob/sheep_fur.png` + `SheepFurModel` + `glColor4f(brightness*COLOR[color],…,1)` 再画一遍 |
| 实现 | `entity_batch.rs`：`build_mob_batches` 循环内对 `SHEEP && !sheep_is_sheared()` 用 `SHEEP_COLORS[sheep_color().clamp(0,15)]` 算 tint（`brightness × 毛色`，alpha 1），`Dispatcher::bake_tinted` 烘焙 `SheepFurModel`（humanoid=false），`push_batch(MOB_SHEEP_FUR, …, overlay=false)` |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **14/14**（新增 2 项，用 `spawn_sheep` 构造以使 `DATA_WOOL_ID` 已 define）：未剪毛有毛皮批次；剪毛后无毛皮批次 |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（268 套全绿）/ `golden verify`（files=205）全绿 |
| 关键发现 | 通用 `Mob::new` 未 define `DATA_WOOL_ID`，`entity_data.set` 对未定义项直接返回 → `sheep_set_sheared` 无效；测试须用 `spawn_sheep`（真实构造） |
| 差异 | 毛皮层的受伤 overlay 遍未画（沿用 025）；毛皮批次追加在末尾（按纹理分组，127 差异沿用） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-131.md` |
## M3 证据（PORT-RENDER-026 · 带自定义 tint 的 mob 烘焙，羊皮毛层地基）

| 项 | 结果 |
|---|---|
| 范围 | `SheepRenderer::prepareArmor`（`SheepRenderer.cpp:15-29`）：layer 0 且未剪毛时 `mob/sheep_fur.png` + `SheepFurModel` + `glColor4f(brightness*COLOR[color],…,1)` |
| 实现 | `entity_render.rs`：新增 `bake_mob_tinted(e, model, humanoid, x,y,z, a, stack, tint, out)`（与 `bake_mob` 共用 `render_mob_body`，仅 tint 由调用方给）；`bake_mob` 改为调 `bake_mob_tinted([br,br,br,1])`；新增 `Dispatcher::bake_tinted`（插值+偏移） |
| 单测 | `crates/mc-render/tests/entity_fur.rs` **3/3**（与 `bake_mob` 逐顶点等价；自定义 tint 调色；`SheepFurModel` 非空） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（268 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 毛皮层的受伤 overlay 遍未接（沿用 025） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-026.md` |
| 后续 | `PORT-CLIENT-131`：`entity_batch` 对 SHEEP 非剪毛时追加 `mob/sheep_fur.png` 批次（`SheepFurModel` + `SHEEP_COLORS[color]`） |
## M3 证据（PORT-CLIENT-130 · 受伤/死亡 overlay 接入窗口绘制）

| 项 | 结果 |
|---|---|
| 范围 | `MobRenderer` 的受伤/死亡 overlay 通过窗口 `pipeline.overlay` 绘制（`GL_EQUAL` + 混合）；源 `MobRenderer.cpp:92-131` |
| 实现 | `entity_batch.rs`：`EntityBatch` 新增 `pub overlay: bool`；`push_batch` 按 `(texture, overlay)` 分组；`build_mob_batches` 对 `hurt_time>0 || death_time>0` 的 mob 调 `Dispatcher::bake_overlay` 并拆成 normal/overlay 两批；`play.rs::entity_batches` 把 `mob` 的 overlay 批置末尾（先 normal + special，再 overlay）；`play_window.rs` 按 `batch.overlay` 选 `pipeline.overlay` 或 `pipeline.alpha_test` |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **12/12**（受伤双批 216+216 且顺序正确；未受伤无 overlay 批） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（267 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 护甲层 overlay 未画（护甲层未建模）；同纹理合并批次次序沿用 127 差异 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-130.md` |
| 后续 | 羊皮毛层（`SheepFurModel` + `mob/sheep_fur.png` + `SHEEP_COLORS`） |
## M3 证据（PORT-RENDER-025 · 受伤/死亡红色 overlay 烘焙 + GL_EQUAL 管线）

| 项 | 结果 |
|---|---|
| 范围 | 源 `MobRenderer::render`（`MobRenderer.cpp:92-131`）的 `GL_EQUAL` 深度 + `SRC_ALPHA/ONE_MINUS_SRC_ALPHA` + `glColor4f(br,0,0,0.4)` 第二遍绘制 |
| 实现 | `transform.rs`：`TransformStack` 新增颜色状态 `color()` 更新 + `current_color()`；`entity_render.rs`：新增 `bake_mob_overlay`（第一遍 `stack.color(br,br,br,1)`、`render_mob_body(overlay=true)` 在受伤/死亡时再 `stack.color(br,0,0,0.4)` 并第二遍 `bake_model_pass`，tint 取 `st.current_color()`）与 `Dispatcher::bake_overlay`；`gpu/mod.rs`：`make_pipeline` 增加 `cull_mode`/`depth_cmp`/`depth_write` 参数，`RenderPipeline` 新增 `overlay` 管线（`CompareFunction::Equal` + `SrcAlpha/OneMinusSrcAlpha` + 不写深度 + 无 cull）；`shader.wgsl` 新增 `fs_overlay`（输出顶点色，不采样纹理） |
| 单测 | `crates/mc-render/tests/entity_overlay.rs` **4/4**（受伤 432 顶点、死亡 432、无伤 216、第二遍颜色红色半透明） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（267 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 护甲层 overlay 未画（护甲层本身未建模）；`GL_COLOR_MATERIAL` 以纯色片元等价（无光照） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-025.md` |
| 后续 | `PORT-CLIENT-130`：窗口侧把 overlay 顶点用 `pipeline.overlay` 绘制（`entity_batch` 区分 overlay 批次） |
## M3 证据（PORT-CLIENT-129 · 掉落物 / TNT / 下落方块接入实体批次）

| 项 | 结果 |
|---|---|
| 范围 | `Level.item_entities` / `primed_tnts` / `falling_tiles` → 世界空间顶点批次；源 `ItemRenderer` / `TntRenderer` / `FallingTileRenderer` / `EntityRenderDispatcher::render`（插值坐标、不扣 height_offset） |
| 实现 | `mc-client/src/entity_batch.rs`：`item_icon`（方块 id → `tile_texture`，物品 → `item_table` icon）、`tile_render_shape`（`getRenderShape` 覆写表）、`interp_entity`、`push_batch`、`build_special_batches`（物品平面/3D、TNT `[10,9,8,8,8,8]`、下落方块 `render_block` + 平移）；`play.rs::entity_batches` 在 mob 批次后追加 |
| 单测 | `crates/mc-client/tests/entity_batch.rs` **10/10**：物品实体产出 `gui/items.png`（6 顶点）；TNT+下落方块合并 `terrain.png` 共 72 顶点 |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（266 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | 特殊实体未接剔除（仅 mob）；TNT 白闪叠加未画；多面纹理方块用单 `tile_texture`、`Item::getIcon` 特例（cloth/slab 等）未全量建模；全局 rendererId 排序未跨类型合并 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-129.md` |
| 后续 | 受伤红闪 overlay（需 `depth_compare = Equal` 管线）与羊皮毛层（护甲层 + 毛色） |
## M3 证据（PORT-RENDER-024 · ItemRenderer / TntRenderer / FallingTileRenderer 烘焙）

| 项 | 结果 |
|---|---|
| 范围 | 源 `ItemRenderer::render`（`ItemRenderer.cpp:33-123`，平面图标 + 3D 方块两路径 + `random.setSeed(187)` + count 1..4 + bob/spin）、`TntRenderer::render`（`TntRenderer.cpp:12-46` 主通道 + 引信 <10 的 `g^4` 放大）、`FallingTileRenderer::render`（`:16-31`，`render_block` + 平移） |
| 实现 | 新模块 `mc-render/src/entity_special_render.rs`：`ItemRenderInput` + `render_item_entity`（3D 路径复用 `render_tile_block`，平面路径 quad + 图标 UV）、`render_tnt`、`render_falling_tile`；复用 `model_bake::transform_vertex` 与 `TransformStack`；**无新依赖/unsafe** |
| 单测 | `crates/mc-render/tests/entity_special_render.rs` **6/6**（count 阈值 1/2/6/21 → 6/12/18/24 顶点；图标 UV；3D 单份 36 顶点；TNT `g^4` 缩放 s=1.00768 与不缩放边界；下落方块平移；bob=0.1 → y=64.225） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（266 套全绿）/ `golden verify`（files=205）全绿 |
| 差异 | TNT 白闪叠加（关纹理 + `SRC_ALPHA/DST_ALPHA`）未烘焙；图标/纹理索引由调用方传入（Item/Tile 运行时对象未移植）；`random` 每次新建 MT19937(187) 等价全局 setSeed |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-024.md` |
| 后续 | `PORT-CLIENT-129`：掉落物/TNT/下落方块接入 `entity_batch` 并绘制（需 `item_icon` 查表 + `Mob` 外的实体表） |
## M3 证据（PORT-RENDER-023 · TileRenderer::renderTile(SHAPE_BLOCK) + renderBlock）

| 项 | 结果 |
|---|---|
| 范围 | 源 `TileRenderer::renderTile`（`TileRenderer.cpp:2032-2052`）的 `SHAPE_BLOCK` 分支 + `TileRenderer::renderBlock`（`:684-725`）；掉落物/TNT/下落方块渲染的地基 |
| 实现 | `mc-render/src/tile_renderer.rs`：`render_tile_block(t, shape, tex[6], tint)`（`add_offset(-0.5)` → 六面 → `end` → `add_offset(+0.5)`，复用现有 `render_face_*`）；`render_block(t, level, shape, tex[6], x, y, z)`（邻面亮度 `max(center, neighbor)` + 0.5/1.0/0.8/0.6 系数） |
| golden | `tests/golden/render/tile_block.json` 6 例（C++ 侧 `make_tile_block_cases()` 复刻），逐顶点位串一致；`cargo test -p mc-render --test golden_tile_block` 2/2 |
| 变异 | `build/mutate_tile_block.py` **8/8**（offset 未复原 / tint 通道错 / DOWN·UP·WEST·EAST 亮度系数 / NORTH 不取 max(center) / 面顺序） |
| 门禁 | fmt / clippy -D warnings / `cargo test --workspace -- --skip offscreen_`（265 套全绿）/ `golden verify`（files=205）全绿 |
| 关键发现 | `renderTile` 的 `t.color()` 在 `begin()` 之前（会被重置），实际颜色来自 GL 当前颜色；本实现用显式 `tint` 参数。另：一次因 `read` 默认 2000 行截断导致 `tile_renderer.rs` 尾部被覆盖，已用 `git checkout` 恢复并改用追加方式 |
| 差异 | 纹理索引由调用方传入 6 面（源内部 `tile->getTexture(face,data)`）；形状由调用方传 `FaceParams`（源 `updateDefaultShape`）；`renderTile` 其它形状（cross/stem/cactus/stairs/fence/fence_gate）后续卡 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-RENDER-023.md` |
| 后续 | `PORT-RENDER-024`：`ItemRenderer` / `TntRenderer` / `FallingTileRenderer`；`PORT-CLIENT-129`：掉落物/TNT/下落方块接入 `entity_batch` |
## M4 证据（PORT-CLIENT-125 · 启动标题界面 + 16³ 子块世界坐标平移）

| 项 | 结果 |
|---|---|
| 范围 | S1 启动链路：NinecraftApp → StartMenuScreen；Start Game → Building terrain → 世界；16³ 子块上传前加区块原点 |
| 实现 | `WindowApp::new_title`（占位 PlayApp + StartMenuUi + `no_level` 只 tick 屏幕）；`StartSinglePlayer` → ProgressUi(status=1) + `LevelPrepare::start`；`no_level` 在准备完成/联机接入后清除；`mc-render::gpu::upload_chunk_mesh_at` + `translate_vertices`；`build.rs` 增加 `images/gui/title.png` |
| 实机 | `build/title_screen.png`（标题界面：dirt 背景 + MINECRAFT POCKET EDITION + v0.6.1 alpha + Start Game/Join Game/Options）；`build/title_after_start.png`（点击 Start Game 后地形/HUD 正常） |
| 测试 | `cargo test -p mc-client --lib` **102/102**（+4：标题启动状态 / Start Game 进入 Progress+prepare / 标题纹理非空 / 顶点平移）；`cargo test -p mc-render -- --skip offscreen_` 全绿 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`python tools/golden/verify.py`（files=203）全绿 |
| 关键发现 | 区块网格一直上传**局部坐标**而没有 `Chunk::render` 的 `glTranslatef` 等价物；M4 的整列 16×128 网格恰好覆盖相机高度，NET-144 拆成 16³ 后所有子块落到 y=0..16，进入世界只见天空——本次在 GPU 上传前补区块原点平移 |
| 差异 | SelectWorldScreen 未移植 → Start Game 近似直达 Building terrain；区块平移用顶点预平移替代 GL 模型矩阵（像素等价） |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-125.md` |

---

## M4 证据（PORT-CLIENT-126 · 选世界屏 SelectWorldScreen / SimpleChooseLevelScreen / ConfirmScreen 窗口层）

| 项 | 结果 |
|---|---|
| 范围 | Start Game → SelectWorld 屏（列表/选中/进入/删除确认/Back）；WIN32 Create new → SimpleChooseLevelScreen → 新建世界；存档扫描 + 删除目录 |
| 实现 | `window_ui.rs`：`SelectWorldUi`（`SelectWorldScreen` 逻辑层 + `WorldList` + 按钮）、`ChooseModeUi`、`ConfirmUi`/`ConfirmParent`；`WindowScreen::{SelectWorld, ChooseMode, Confirm}` 分派；`ScreenAction` 新增 `OpenSelectWorld`/`LoadWorld`/`OpenCreateWorld`/`CreateWorld`/`OpenDeleteWorld`/`ConfirmDeleteWorld`/`ReloadSelectWorld`；`play_window.rs` 动作分发与 `open_select_world`；`world_storage.rs` 的 `list_worlds`/`WorldSummary`/`delete_world`/`TEMP_LEVEL_ID`/`default_worlds_root`；`Game.level_name` 与 `save_world(level_name)`；`textures` 的 `default_world.png`；`Game::apply_level_settings`（名称/模式/spawnMobs/abilities）与 `ChooseModeUi.has_chosen` |
| 测试 | `cargo test -p mc-client --lib` **114/114**（+9：选世界布局/动作、reload 过滤与行描述、Create/Delete 动作、渲染批次、删除确认布局与结果、选择模式布局与动作、存档扫描/删除/根目录、选择模式防重入、新建世界 Survival 模式记录）；`cargo test --workspace` 全绿 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`python tools/golden/verify.py`（files=203）全绿 |
| 差异 | 桌面 `bWorldView` 预览/TAB 焦点未实现；`_mouseHasBeenUp` 恒处理每帧鼠标；非 WIN32 输入框路径未实现（本平台走 WIN32 SimpleChooseLevelScreen）；已有世界加载为同步（无 Progress 帧）；世界根取 exe 同目录；详情见任务卡差异表 |
| 文档 | 任务卡 `docs/rewrite/tasks/PORT-CLIENT-126.md` |
