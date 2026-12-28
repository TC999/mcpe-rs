//! 服务端世界状态与主循环编排（PORT-WORLD-044 / 章程 S1）。
//!
//! 源对应：
//! - world/level/Level.cpp:184-232（Level::tick：时间推进 / skyDarken / 区块源 tick）、
//!   :1330-1380（Level::tickEntities：逐实体 tick 后移除 removed）、
//!   :515-559（getTile/hasChunkAt 的越界语义）、:643-670（setTile + tileUpdated）；
//! - client/Minecraft.cpp:508-602（tick 顺序：gameMode → input → level.tickEntities → level.tick）；
//! - client/gamemode/SurvivalMode.cpp:19-98（破坏进度累积）。
//!
//! 本模块不含渲染与输入设备，只把「世界 + 玩家 + 实体 + 时间」的 tick 编排固定下来，
//! 供 mc-client 的实机主循环调用（可 headless 对拍）。

use crate::chunk::ChunkData;
use crate::data_layer::{CHUNK_WIDTH, LEVEL_HEIGHT};
use crate::entity::falling_tile::FallingTile;
use crate::entity::mob::player::{Difficulty, Player};
use crate::entity::mob::MobLevel;
use crate::entity::{EntityIdCounter, EntityLevel};
use crate::explosion::{Explosion, ExplosionSource};
use crate::game_mode::{GameMode, GameModeLevel, ItemRef};
use crate::level_listener::LevelListener;
use crate::phys::aabb::AABB;
use crate::phys::{HitResult, Vec3};
use crate::pos::Pos;
use crate::storage::entities_dat::{ChunkEntities, StoredTileEntity};
use crate::tick_next_tick::TickNextTickData;
use crate::tile_entity;
use crate::tile_entity::chest::ChestLevel;
use crate::tile_table;
use crate::travel_support::WorldEntityLevel;
use mc_core::random::Random;
use std::collections::{BTreeMap, BTreeSet};

/// 源 LevelConstants：世界宽度/深度（256x256 方块 = 16x16 区块）。
pub const LEVEL_WIDTH: i32 = 256;
pub const LEVEL_DEPTH: i32 = 256;
/// 源 Level::TICKS_PER_DAY（Level.h:74）= TicksPerSecond * 60 * 16 = 19200。
pub const TICKS_PER_DAY: i64 = 20 * 60 * 16;
/// 源 Level::MIDDLE_OF_NIGHT_TIME（Level.h:75）。
pub const MIDDLE_OF_NIGHT_TIME: i64 = 12000;
/// 源 Level 的默认昼夜推进量（非 nightMode 分支每次 +1，:220-224）。
pub const TIME_STEP: i64 = 1;
/// 源 `Level::MAX_TICK_TILES_PER_TICK`（Level.h:66）= 100。
pub const MAX_TICK_TILES_PER_TICK: usize = 100;
/// 源 `Level::_randValue` 初值（Level.cpp:42）。
pub const RAND_VALUE_INIT: i32 = 42184323;
/// 源 `Level::_addend`（Level.cpp:43）。
pub const ADDEND: i32 = 1013904223;
/// 源 `Level::tickTiles` 的 `pollChunkOffsets`（Level.cpp:260-267）：57 对 `(dx, dz)`（菱形 9×9）。
pub const POLL_CHUNK_OFFSETS: [i32; 114] = [
    -1, -4, 0, -4, 1, -4, -2, -3, -1, -3, 0, -3, 1, -3, 2, -3, -3, -2, -2, -2, -1, -2, 0, -2, 1,
    -2, 2, -2, 3, -2, -4, -1, -3, -1, -2, -1, -1, -1, 0, -1, 1, -1, 2, -1, 3, -1, 4, -1, -4, 0, -3,
    0, -2, 0, -1, 0, 0, 0, 1, 0, 2, 0, 3, 0, 4, 0, -4, 1, -3, 1, -2, 1, -1, 1, 0, 1, 1, 1, 2, 1, 3,
    1, 4, 1, -3, 2, -2, 2, -1, 2, 0, 2, 1, 2, 2, 2, 3, 2, -2, 3, -1, 3, 0, 3, 1, 3, 2, 3, -1, 4, 0,
    4, 1, 4,
];

/// 一个已加载区块（方块 + 元数据 + 实体段）。
pub struct LoadedChunk {
    pub data: ChunkData,
    pub entities: ChunkEntities,
    pub unsaved: bool,
    /// 源 LevelChunk::heightmap（列最高遮挡光方块 + 1 语义，见 recalc_heightmap）。
    pub heightmap: [u8; 256],
    /// 源 `LevelChunk::updateMap[CHUNK_COLUMNS]`（LevelChunk.h:122）：
    /// 每列一个字节，第 `set` 位表示该 y 段（`y >> 4`，每段 16 层）被修改。
    pub update_map: [u8; 256],
}

impl LoadedChunk {
    pub fn new(cx: i32, cz: i32) -> Self {
        LoadedChunk {
            data: ChunkData::new(),
            entities: ChunkEntities::new(cx, cz),
            unsaved: false,
            heightmap: [0u8; 256],
            update_map: [0u8; 256],
        }
    }

    /// 源 `LevelChunk::clearUpdateMap()`（LevelChunk.cpp:329-331）：清零更新标记。
    pub fn clear_update_map(&mut self) {
        self.update_map = [0u8; 256];
    }

    /// 源 `LevelChunk::setTile/setTileAndData` 的标记（LevelChunk.cpp:100/140）：
    /// `updateMap[x | (z << 4)] |= (1 << (y >> 4))`。
    pub fn mark_update(&mut self, lx: i32, y: i32, lz: i32) {
        let col = (lx | (lz << 4)) as usize;
        self.update_map[col] |= 1u8 << (y >> 4);
    }
}

/// 源 `MultiPlayerLevel::ResetInfo`（MultiPlayerLevel.h:24-36，PORT-NET-119）：本地预测方块的回滚项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientTileReset {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub ticks: i32,
    pub tile: i32,
    pub data: i32,
}

/// 源 `MultiPlayerLevel::TICKS_BEFORE_RESET = SharedConstants::TicksPerSecond * 4`（MultiPlayerLevel.h:22）。
pub const CLIENT_RESET_TICKS: i32 = 80;

/// 统一实体 tick 顺序表中的实体种类（源 `Level::entities` 单表插入序；PORT-NET-141）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Player,
    Item,
    Mob,
    PrimedTnt,
    FallingTile,
}

/// 源 Level 的 headless 子集（客户端与服务端共用）。
pub struct Level {
    pub chunks: BTreeMap<(i32, i32), LoadedChunk>,
    pub entities: Vec<Player>,
    /// 掉落物实体（源 Level::entities 中的 ItemEntity）。
    pub item_entities: Vec<crate::entity::item::ItemEntity>,
    /// 生物实体（源 Level::entities 中的 Mob）。
    pub mobs: Vec<crate::entity::mob::Mob>,
    /// 点亮的 TNT 实体（源 Level::entities 中的 PrimedTnt，PORT-NET-091）。
    pub primed_tnts: Vec<crate::entity::primed_tnt::PrimedTnt>,
    /// 下落的沙/砾石实体（源 Level::entities 中的 FallingTile，PORT-NET-093）。
    pub falling_tiles: Vec<FallingTile>,
    /// 源 levelData.getTime()。
    pub time: i64,
    /// 源 `levelData` 的 spawn 字段（LevelData 默认 128/64/128）。
    pub spawn_x: i32,
    pub spawn_y: i32,
    pub spawn_z: i32,
    /// 源 `levelData.getSeed()`（LevelData 默认 0）。
    pub seed: i64,
    /// 源 `levelData.getGeneratorVersion()`（默认 `SharedConstants::GeneratorVersion`）。
    pub generator_version: i32,
    /// 源 `level->adventureSettings`（Level.h:53-62）。
    pub adventure_settings: AdventureSettings,
    /// 源 skyDarken（0..11）。
    pub sky_darken: i32,
    pub is_client_side: bool,
    /// 源 `MultiPlayerLevel` 子类标记（PORT-NET-118）：客户端联机 Level 的 tick/方块写入语义
    /// （`MultiPlayerLevel::tick`、`addToTickNextTick`/`tickPendingTicks`/`tickTiles` 覆写；PORT-NET-119 追加本地预测重置）。
    pub multiplayer_client: bool,
    /// 源 `MultiPlayerLevel::updatesToReset`（MultiPlayerLevel.h:256，PORT-NET-119）：客户端本地预测待回滚列表。
    pub client_update_resets: Vec<ClientTileReset>,
    /// 客户端本地预测方块变更记录（源 LevelListener `tileChanged` 的队列化等价，PORT-NET-131）：
    /// `multiplayer_client` 下 `set_tile`/`set_tile_and_data`/`set_data` 实际变化时 push，窗口消费为脏区块。
    pub client_tile_changes: Vec<(i32, i32, i32)>,
    pub counter: EntityIdCounter,
    /// 源 `Level::difficulty`（Difficulty.h 四态；PORT-NET-136）。
    pub difficulty: Difficulty,
    pub spawn_mobs: bool,
    /// 源 `Level::_spawnEnemies`（Level.h:321；构造 true）。
    pub spawn_enemies: bool,
    /// 源 `Level::_spawnFriendlies`（Level.h:320；构造 true）。
    pub spawn_friendlies: bool,
    /// 源 `Level::tick` 内函数静态 `_mobSpawnTick`（Level.cpp:186）→ Rust Level 字段（差异登记）。
    pub mob_spawn_tick: i32,
    /// 源 `Level::_randValue`（Level.h:323；构造 42184323，Level.cpp:42）：tickTiles 的 LCG 状态。
    pub rand_value: i32,
    /// 本 tick `tickTiles` 中 `Tile::tick` 造成的 `set_tile` 变更坐标（源 `setTile` → `tileChanged` 监听；
    /// PORT-NET-110 由 `ServerLevel::tick` 广播 `UpdateBlock` 后清空）。
    pub tick_tile_changes: Vec<(i32, i32, i32)>,
    /// 源 `Level::tileEvent(x, y, z, b0, b1)`（PORT-NET-115）：TE tick 期间（ChestTileEntity 每 4s 的
    /// `EVENT_SET_OPEN_COUNT`）记录，`ServerLevel::tick` 取出广播 `TileEventPacket` 并清空。
    pub pending_tile_events: Vec<(i32, i32, i32, i32, i32)>,
    /// 源 `FurnaceTile::noDrop` 静态标志（FurnaceTile.cpp:96-99）→ Level 字段：`set_lit` 切换 61/62 期间抑制掉落。
    pub furnace_no_drop: bool,
    /// 非 tickTiles 路径产生的待广播 tile 变更坐标（PORT-NET-116：`tile_liquid::update_liquid` 的
    /// `setTile(obsidian/stoneBrick)` → 源 `tileChanged` 监听即时广播 `UpdateBlock`）；由 `ServerLevel::tick` 广播并清空。
    pub pending_tile_changes: Vec<(i32, i32, i32)>,
    /// 源 Level 的光照更新队列（Level.h:330 _lightUpdates）。
    pub light_updates: Vec<crate::lighting::LightUpdate>,
    /// 源 _maxRecurse（Level.cpp:1790）。
    pub max_recurse: i32,
    /// 源 _updateLights（Level.cpp:1830，客户端生成期关闭）。
    pub lights_enabled: bool,
    /// 源 static maxLoop（Level.cpp:1827）。
    pub max_loop: i32,
    /// 破坏进度（源 GameMode::destroyProgress，SurvivalMode 累积）。
    pub destroy_progress: f32,
    pub destroy_ticks: i32,
    pub destroy_delay: i32,
    pub destroy_pos: Option<(i32, i32, i32)>,
    /// 源 `Level.h:309` 的 `Random random`（方块/实体随机行为，如 `ChestTile::onRemove` 掉落用）。
    /// 差异：源默认构造以 `getTimeMs()` 播种，Rust 以 0 播种（headless 可复现；调用方可 set_seed）。
    pub random: Random,
    /// 源 `Level.h:322 _tickNextTickSet`（`std::set<TickNextTickData>`，PORT-NET-093）。
    pub tick_next_tick_set: BTreeSet<TickNextTickData>,
    /// 源 `Level.h:288 instaTick`（默认 false；SpringFeature 临时置 true）。
    pub insta_tick: bool,
    /// 源 `Level::_listeners`（Level.h:313 `ListenerList`；PORT-NET-139）：按注册顺序多播。
    pub listeners: Vec<Box<dyn LevelListener + Send>>,
    /// 源 `Level::entities` 单表插入序（PORT-NET-141）：`(种类, entityId)` 按加入顺序。
    /// Rust 实体仍分表存储，`tick_entities` 按本顺序逐个 tick（等价源单表插入序）。
    pub entity_order: Vec<(EntityKind, i32)>,
}

impl Default for Level {
    fn default() -> Self {
        Self::new()
    }
}

/// 源 `struct AdventureSettings`（Level.h:53-62）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdventureSettings {
    pub do_tick_time: bool,
    pub no_pvp: bool,
    pub no_pvm: bool,
    pub no_mvp: bool,
    pub immutable_world: bool,
    pub show_name_tags: bool,
}

impl Default for AdventureSettings {
    /// 源 `AdventureSettings::AdventureSettings()`（Level.cpp:2233-2241）：`doTickTime(true)`，其余 false。
    fn default() -> Self {
        AdventureSettings {
            do_tick_time: true,
            no_pvp: false,
            no_pvm: false,
            no_mvp: false,
            immutable_world: false,
            show_name_tags: false,
        }
    }
}

impl Level {
    pub fn new() -> Self {
        Level {
            chunks: BTreeMap::new(),
            entities: Vec::new(),
            item_entities: Vec::new(),
            mobs: Vec::new(),
            primed_tnts: Vec::new(),
            falling_tiles: Vec::new(),
            time: 0,
            spawn_x: 128,
            spawn_y: 64,
            spawn_z: 128,
            seed: 0,
            generator_version: mc_core::consts::GENERATOR_VERSION,
            adventure_settings: AdventureSettings::default(),
            sky_darken: 0,
            is_client_side: false,
            multiplayer_client: false,
            client_update_resets: Vec::new(),
            client_tile_changes: Vec::new(),
            counter: EntityIdCounter::new(),
            difficulty: Difficulty::Normal,
            spawn_mobs: true,
            spawn_enemies: true,
            spawn_friendlies: true,
            mob_spawn_tick: 0,
            rand_value: RAND_VALUE_INIT,
            tick_tile_changes: Vec::new(),
            pending_tile_events: Vec::new(),
            furnace_no_drop: false,
            pending_tile_changes: Vec::new(),
            light_updates: Vec::new(),
            max_recurse: 0,
            lights_enabled: true,
            max_loop: 0,
            destroy_progress: 0.0,
            destroy_ticks: 0,
            destroy_delay: 0,
            destroy_pos: None,
            random: Random::new(0),
            tick_next_tick_set: BTreeSet::new(),
            insta_tick: false,
            listeners: Vec::new(),
            entity_order: Vec::new(),
        }
    }

    // ---- PORT-NET-139：LevelListener 多播（源 Level::_listeners；Level.h:313、Level.cpp:660-691/956-1002/1047-1081/2200-2206） ----

    /// 源 `Level::addListener`（Level.cpp:1110-1112）。
    pub fn add_listener(&mut self, listener: Box<dyn LevelListener + Send>) {
        self.listeners.push(listener);
    }

    /// 源 `Level::removeListener`（Level.cpp:1114-1116）：按注册位置移除（C++ 按指针查找）。
    pub fn remove_listener(&mut self, index: usize) -> Option<Box<dyn LevelListener + Send>> {
        if index < self.listeners.len() {
            Some(self.listeners.remove(index))
        } else {
            None
        }
    }

    /// 当前监听者数量（测试/诊断用）。
    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }

    /// 源 `Level::sendTileUpdated`（Level.cpp:660-664）：遍历监听者 `tileChanged`。
    pub fn send_tile_updated(&mut self, x: i32, y: i32, z: i32) {
        for l in self.listeners.iter_mut() {
            l.tile_changed(x, y, z);
        }
    }

    /// 源 `Level::setTileDirty`（Level.cpp:681-685）。
    pub fn set_tile_dirty(&mut self, x: i32, y: i32, z: i32) {
        for l in self.listeners.iter_mut() {
            l.set_tiles_dirty(x, y, z, x, y, z);
        }
    }

    /// 源 `Level::setTilesDirty`（Level.cpp:687-691）。
    pub fn set_tiles_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        for l in self.listeners.iter_mut() {
            l.set_tiles_dirty(x0, y0, z0, x1, y1, z1);
        }
    }

    /// 源 `Level::lightColumnChanged`（Level.cpp:672-679）：y0>y1 交换后 `setTilesDirty(x,y0,z,x,y1,z)`。
    pub fn light_column_changed(&mut self, x: i32, z: i32, y0: i32, y1: i32) {
        let (a, b) = if y0 > y1 { (y1, y0) } else { (y0, y1) };
        self.set_tiles_dirty(x, a, z, x, b, z);
    }

    /// 源 `Level::playSound(float x, y, z, name, volume, pitch)`（Level.cpp:962-966）。
    pub fn play_sound(&mut self, name: &str, x: f32, y: f32, z: f32, volume: f32, pitch: f32) {
        for l in self.listeners.iter_mut() {
            l.play_sound(name, x, y, z, volume, pitch);
        }
    }

    /// 源 `Level::playSound(Entity*, name, volume, pitch)`（Level.cpp:956-960）：
    /// `(entity->x, entity->y - entity->heightOffset, entity->z)`；实体按 id 在分表中定位。
    pub fn play_sound_entity(&mut self, entity_id: i32, name: &str, volume: f32, pitch: f32) {
        let Some((x, y, z)) = self.entity_sound_pos(entity_id) else {
            return;
        };
        self.play_sound(name, x, y, z, volume, pitch);
    }

    fn entity_sound_pos(&self, entity_id: i32) -> Option<(f32, f32, f32)> {
        let pos = |e: &crate::entity::Entity| (e.x, e.y - e.height_offset, e.z);
        for p in &self.entities {
            if p.mob.entity.entity_id == entity_id {
                return Some(pos(&p.mob.entity));
            }
        }
        for m in &self.mobs {
            if m.entity.entity_id == entity_id {
                return Some(pos(&m.entity));
            }
        }
        for it in &self.item_entities {
            if it.entity.entity_id == entity_id {
                return Some(pos(&it.entity));
            }
        }
        for t in &self.primed_tnts {
            if t.entity.entity_id == entity_id {
                return Some(pos(&t.entity));
            }
        }
        for f in &self.falling_tiles {
            if f.entity.entity_id == entity_id {
                return Some(pos(&f.entity));
            }
        }
        None
    }

    /// 源 `Level::addParticle(const std::string& id, x,y,z, xd,yd,zd, data)`（Level.cpp:994-997）。
    #[allow(clippy::too_many_arguments)]
    pub fn add_particle(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        data: i32,
    ) {
        for l in self.listeners.iter_mut() {
            l.add_particle(name, x, y, z, xa, ya, za, data);
        }
    }

    /// 源 `Level::levelEvent(Player* source, int type, x,y,z, data)`（Level.cpp:968-972）。
    pub fn level_event(
        &mut self,
        source_id: Option<i32>,
        type_: i32,
        x: i32,
        y: i32,
        z: i32,
        data: i32,
    ) {
        for l in self.listeners.iter_mut() {
            l.level_event(source_id, type_, x, y, z, data);
        }
    }

    /// 源 `Level::tileEvent` 的监听者广播（Level.cpp:974-981）；`Tile::triggerEvent` 由具体 TE 路径处理（差异登记）。
    pub fn tile_event(&mut self, x: i32, y: i32, z: i32, b0: i32, b1: i32) {
        for l in self.listeners.iter_mut() {
            l.tile_event(x, y, z, b0, b1);
        }
    }

    /// 源 `Level::tileEntityChanged(x, y, z, te)`（Level.cpp:1074-1081）：hasChunkAt → markUnsaved + 监听者。
    pub fn tile_entity_changed(&mut self, x: i32, y: i32, z: i32) {
        if self.has_chunk_at(x, y, z) {
            if let Some(c) = self.chunks.get_mut(&(x >> 4, z >> 4)) {
                c.unsaved = true;
            }
        }
        for l in self.listeners.iter_mut() {
            l.tile_entity_changed(x, y, z);
        }
    }

    fn order_push(&mut self, kind: EntityKind, id: i32) {
        self.entity_order.push((kind, id));
    }

    fn order_remove(&mut self, kind: EntityKind, id: i32) {
        if let Some(pos) = self
            .entity_order
            .iter()
            .position(|&(k, i)| k == kind && i == id)
        {
            self.entity_order.remove(pos);
        }
    }

    fn notify_entity_added(&mut self, entity_id: i32) {
        for l in self.listeners.iter_mut() {
            l.entity_added(entity_id);
        }
    }

    fn notify_entity_removed(&mut self, entity_id: i32) {
        for l in self.listeners.iter_mut() {
            l.entity_removed(entity_id);
        }
    }

    /// 区块是否存在（源 Level::hasChunk）。
    pub fn has_chunk(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx, cz))
    }

    /// 源 `Level::inRange(int x, int y, int z)`（Level.cpp:2224-2227）：
    /// `x∈[0,256), y∈[0,128), z∈[0,256)`（`LEVEL_WIDTH/DEPTH = 256`、`LEVEL_HEIGHT = 128`）。
    pub fn in_range(&self, x: i32, y: i32, z: i32) -> bool {
        (0..LEVEL_WIDTH).contains(&x)
            && (0..crate::data_layer::LEVEL_HEIGHT).contains(&y)
            && (0..LEVEL_DEPTH).contains(&z)
    }

    /// 源 `Level::getSharedSpawnPos()`（Level.cpp:2035-2037）。
    pub fn shared_spawn_pos(&self) -> (i32, i32, i32) {
        (self.spawn_x, self.spawn_y, self.spawn_z)
    }

    /// 源 `Level::setSpawnPos(Pos)`（Level.cpp:2039-2041）→ `LevelData::setSpawn`（LevelData.cpp:304-309）。
    pub fn set_spawn_pos(&mut self, x: i32, y: i32, z: i32) {
        self.spawn_x = x;
        self.spawn_y = y;
        self.spawn_z = z;
    }

    /// 源 `Level::getTopTile(int x, int z)`（Level.cpp:467-473）：
    /// `int y = 63; while (!isEmptyTile(x, y + 1, z)) y++; return getTile(x, y, z);`。
    pub fn get_top_tile(&self, x: i32, z: i32) -> i32 {
        let mut y = 63;
        while self.get_tile(x, y + 1, z) != 0 {
            y += 1;
        }
        self.get_tile(x, y, z)
    }

    /// 源 `Dimension::isValidSpawn(int x, int z)`（Dimension.cpp:40-50）：
    /// 顶层方块非 invisible_bedrock(95) 且 `Tile::tiles[top]->isSolidRender()`。
    ///
    /// 差异：源对 `Tile::tiles[topTile]` 无空指针检查（top=0 时为 UB）；Rust 以
    /// `collision::is_solid_render(0) == false` 安全处理。
    pub fn is_valid_spawn(&self, x: i32, z: i32) -> bool {
        let top = self.get_top_tile(x, z);
        if top == 95 {
            return false;
        }
        crate::collision::is_solid_render(top as u8)
    }

    /// 源 `Level::setInitialSpawn()`（Level.cpp:429-445）：
    /// 起点 `(CHUNK_CACHE_WIDTH*CHUNK_WIDTH/2, 64, CHUNK_CACHE_WIDTH*CHUNK_DEPTH/2)`；
    /// 不合法时 `x += nextInt(32) - nextInt(32)`、`z += nextInt(32) - nextInt(32)`，
    /// 越界修正（`<4 → +=32`、`>=252 → -=32`），直到 `isValidSpawn`；结果写入 spawn。
    ///
    /// 使用 `self.random`（源 `Level::Level` 成员 `random(1)`，Level.cpp:39）。
    pub fn set_initial_spawn(&mut self) {
        let mut x_spawn = LEVEL_WIDTH / 2;
        let y_spawn = 64;
        let mut z_spawn = LEVEL_DEPTH / 2;
        while !self.is_valid_spawn(x_spawn, z_spawn) {
            x_spawn += self.random.next_int_bounded(32) - self.random.next_int_bounded(32);
            z_spawn += self.random.next_int_bounded(32) - self.random.next_int_bounded(32);

            if x_spawn < 4 {
                x_spawn += 32;
            }
            if x_spawn >= LEVEL_WIDTH - 4 {
                x_spawn -= 32;
            }
            if z_spawn < 4 {
                z_spawn += 32;
            }
            if z_spawn >= LEVEL_DEPTH - 4 {
                z_spawn -= 32;
            }
        }
        self.set_spawn_pos(x_spawn, y_spawn, z_spawn);
    }

    /// 确保区块存在（等价于 ChunkCache 的 load/generate 占位）。
    pub fn ensure_chunk(&mut self, cx: i32, cz: i32) -> &mut LoadedChunk {
        self.chunks
            .entry((cx, cz))
            .or_insert_with(|| LoadedChunk::new(cx, cz))
    }

    /// 源 Level::hasChunkAt（:532-535）。
    pub fn has_chunk_at(&self, x: i32, y: i32, z: i32) -> bool {
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return false;
        }
        self.has_chunk(x >> 4, z >> 4)
    }

    /// 源 Level::getTile（:515-526）：y 越界返回 0。
    pub fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return 0;
        }
        match self.chunks.get(&(x >> 4, z >> 4)) {
            None => 0,
            Some(c) => {
                let lx = x & 15;
                let lz = z & 15;
                c.data.blocks[((lx << 11) | (lz << 7) | y) as usize] as i32
            }
        }
    }

    /// 源 Level::getData。
    pub fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return 0;
        }
        match self.chunks.get(&(x >> 4, z >> 4)) {
            None => 0,
            Some(c) => c.data.data.get_at(x & 15, y, z & 15) as i32,
        }
    }

    /// 源 `Level::getTileEntity(x, y, z)`（Level.cpp:1729-1742）→ `LevelChunk::getTileEntity`
    /// （LevelChunk.cpp:546-565）：先查区块 `tileEntities[(x&15, y, z&15)]`；未命中且该处方块为
    /// EntityTile → `newTileEntity()` 懒创建并经 `level->setTileEntity` 插入（本函数为不可变查询，**不**懒创建；
    /// 需要源懒创建语义的调用方用 `get_tile_entity_mut`）；`pendingTileEntities` 未建模（差异登记）。
    pub fn get_tile_entity(&self, x: i32, y: i32, z: i32) -> Option<&StoredTileEntity> {
        let chunk = self.chunks.get(&(x >> 4, z >> 4))?;
        chunk.entities.tile_entities.get(&(x & 15, y, z & 15))
    }

    /// 源 `Level::getTileEntity`（Level.cpp:1729-1742）与 `LevelChunk::getTileEntity`
    /// （LevelChunk.cpp:546-565）的完整语义（含懒创建）：
    /// - 无区块 → None（源 getChunk NULL → NULL）；
    /// - 命中 map → 返回已有 TE；
    /// - 未命中且该处方块为 EntityTile（`tile_entity::is_entity_tile`；tile==0 或非 EntityTile → None）→
    ///   按类型 `newTileEntity()` 默认构造（Chest/Furnace/Sign/NetherReactor）→ `setLevelAndPos`（记 x/y/z）
    ///   → `clearRemoved` → 插入 map（= 源 `LevelChunk::getTileEntity` 调 `level->setTileEntity` 的等价）；
    /// - `pendingTileEntities` 未建模（差异登记）。
    pub fn get_tile_entity_mut(&mut self, x: i32, y: i32, z: i32) -> Option<&mut StoredTileEntity> {
        let chunk = self.chunks.get_mut(&(x >> 4, z >> 4))?;
        let local = (x & 15, y, z & 15);
        if !chunk.entities.tile_entities.contains_key(&local) {
            if !(0..LEVEL_HEIGHT).contains(&y) {
                return None;
            }
            let tile =
                chunk.data.blocks[((local.0 << 11) | (local.2 << 7) | local.1) as usize] as i32;
            let mut te = tile_entity::new_tile_entity_for_tile(tile)?;
            te.set_pos(x, y, z);
            te.clear_removed();
            chunk.entities.tile_entities.insert(local, te);
        }
        chunk.entities.tile_entities.get_mut(&local)
    }

    /// 源 `Level::setTileEntity(x, y, z, te)`（Level.cpp:1744-1759）→ `LevelChunk::setTileEntity`
    /// （LevelChunk.cpp:598-610）：`!te || te.isRemoved()` → return false；设置坐标（setLevelAndPos）；
    /// 若该处 `t==0 || !isEntityTile[t]` → LOGW return false（不插入，但坐标已设置，同源）；否则
    /// `clearRemoved` + 插入 map，返回 true。
    /// 差异：Rust 无 `tileEntities`/`pendingTileEntities` 全局列表与 `updatingTileEntities` 暂存队列；
    /// 无区块时源仍把 TE 推入全局列表（坐标未设）；Rust 此时直接返回 false（差异登记）。
    pub fn set_tile_entity(&mut self, x: i32, y: i32, z: i32, mut te: StoredTileEntity) -> bool {
        if te.is_removed() {
            return false;
        }
        let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) else {
            return false;
        };
        te.set_pos(x, y, z);
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return false;
        }
        let lx = x & 15;
        let lz = z & 15;
        let tile = chunk.data.blocks[((lx << 11) | (lz << 7) | y) as usize] as i32;
        if tile <= 0 || !tile_entity::is_entity_tile(tile) {
            return false;
        }
        te.clear_removed();
        chunk.entities.tile_entities.insert((lx, y, lz), te);
        true
    }

    /// 源 `Level::removeTileEntity(x, y, z)`（Level.cpp:1761-1776）：取 te；非 updating 分支 → 区块
    /// `removeTileEntity(x&15, y, z&15)` 并从 `pendingTileEntities`/`tileEntities` 列表移除并 delete。
    /// 差异：Rust 无 pending/tileEntities 全局列表与 `updatingTileEntities`（setRemoved）分支 →
    /// 等价为从区块 map 移除并返回被移除项。
    pub fn remove_tile_entity(&mut self, x: i32, y: i32, z: i32) -> Option<StoredTileEntity> {
        let chunk = self.chunks.get_mut(&(x >> 4, z >> 4))?;
        chunk.entities.remove_tile_entity(x & 15, y, z & 15)
    }
    /// 源 Level::setTileNoUpdate（:579）。
    pub fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return false;
        }
        let key = (x >> 4, z >> 4);
        if !self.chunks.contains_key(&key) {
            return false;
        }
        let c = self.chunks.get_mut(&key).unwrap();
        let lx = x & 15;
        let lz = z & 15;
        let slot = ((lx << 11) | (lz << 7) | y) as usize;
        let old = c.data.blocks[slot];
        let new = (tile & 0xff) as u8;
        if old == new {
            return false;
        }
        c.data.blocks[slot] = new;
        c.data.data.set_at(lx, y, lz, 0);
        c.unsaved = true;
        c.mark_update(lx, y, lz);
        true
    }

    /// 源 Level::setTile（:643-650）：setTileNoUpdate + tileUpdated。
    /// 源 LevelChunk::setTile（LevelChunk.cpp:106-142）：blocks 写入后 old != 0 → Tile::tiles[old]->onRemove；
    /// 末尾 tile != 0 && !isClientSide → Tile::tiles[tile]->onPlace。
    ///
    /// PORT-NET-086：onRemove/onPlace 按方块 id 分派（见 on_tile_remove / on_tile_place）：
    /// 54 ChestTile、61/62 FurnaceTile 覆写 recalcLockDir 与容器掉落；63/68/247 仅 EntityTile 基类
    /// （创建/移除 TE）；其它方块基类为空。
    ///
    /// 差异登记：HeavyTile / StoneSlabTile / LiquidTileDynamic 等 onPlace 未移植（见 on_tile_place）。
    pub fn set_tile(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        let old = self.get_tile(x, y, z);
        if self.set_tile_no_update(x, y, z, tile) {
            let new_tile = tile & 0xff;
            // 源 LevelChunk::setTile :116-118：old != 0 → old->onRemove
            if old != 0 {
                self.on_tile_remove(x, y, z, old);
            }
            self.on_block_changed(x, y, z);
            // 源 :135-137：tile != 0 && !isClientSide → new->onPlace
            if new_tile != 0 && !self.is_client_side {
                self.on_tile_place(x, y, z, new_tile);
            }
            // 源 Level::tileUpdated（:667-670）：sendTileUpdated（监听者）+ updateNeighborsAt（PORT-NET-139）
            self.send_tile_updated(x, y, z);
            self.tile_updated_neighbors(x, y, z, new_tile);
            if self.multiplayer_client {
                self.client_tile_changes.push((x, y, z));
            }
            true
        } else {
            false
        }
    }

    /// 方块变化后的光照副作用（源 LevelChunk::setTile + lightGaps 的简化等价）。
    pub fn on_block_changed(&mut self, x: i32, y: i32, z: i32) {
        let cx = x >> 4;
        let cz = z >> 4;
        if !self.has_chunk(cx, cz) {
            return;
        }
        self.recalc_height_column(x, z);
        // 源 lightGap：与四邻列比较高度差并入队天空光更新
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nx = x + dx;
            let nz = z + dz;
            if !self.has_chunk(nx >> 4, nz >> 4) {
                continue;
            }
            let h = self.column_height(x, z);
            let nh = self.column_height(nx, nz);
            let (lo, hi) = if h < nh { (h, nh) } else { (nh, h) };
            if lo != hi {
                self.update_light(
                    crate::lighting::LightLayer::Sky,
                    nx,
                    lo,
                    nz,
                    nx,
                    hi,
                    nz,
                    true,
                );
            }
        }
        self.update_light(crate::lighting::LightLayer::Sky, x, y, z, x, y, z, true);
        self.update_light(crate::lighting::LightLayer::Block, x, y, z, x, y, z, true);
    }

    /// 源 Level::getHeightmap(x, z)（Level.cpp:778-786）。
    pub fn column_height(&self, x: i32, z: i32) -> i32 {
        match self.chunks.get(&(x >> 4, z >> 4)) {
            Some(c) => c.heightmap[((z & 15) as usize) + ((x & 15) as usize) * 16] as i32,
            None => 0,
        }
    }

    /// 源 LevelChunk::recalcHeight 的单列等价（LevelChunk.cpp:207-243）。
    pub fn recalc_height_column(&mut self, x: i32, z: i32) {
        use crate::lighting::tile_light_block;
        let (cx, cz) = (x >> 4, z >> 4);
        let Some(chunk) = self.chunks.get_mut(&(cx, cz)) else {
            return;
        };
        let lx = x & 15;
        let lz = z & 15;
        let p = (lx << 11) | (lz << 7);
        let mut y = LEVEL_HEIGHT - 1;
        while y > 0 && tile_light_block(chunk.data.blocks[(p + y - 1) as usize]) == 0 {
            y -= 1;
        }
        let y_old = chunk.heightmap[(lz << 4 | lx) as usize] as i32;
        chunk.heightmap[(lz << 4 | lx) as usize] = y as u8;
        if y < y_old {
            for yy in y..y_old {
                chunk.data.sky_light.set_at(lx, yy, lz, 15);
            }
        } else if y > y_old {
            for yy in y_old..y {
                chunk.data.sky_light.set_at(lx, yy, lz, 0);
            }
        }
    }

    /// 源 `Level::setData(int x, int y, int z, int data)`（Level.cpp:607-622）：
    /// `if (setDataNoUpdate(x, y, z, data)) tileUpdated(x, y, z, getTile(x, y, z));`
    /// `setDataNoUpdate`（:624-641）只写元数据（LevelChunk::setData :373-377 不标记 unsaved/updateMap）。
    ///
    /// 差异：Rust Level 无 `_listeners`（tileChanged 广播由网络层显式处理）；`updateNeighborsAt`
    /// 未建模（数据变化不改光效，与 set_tile 的 on_block_changed 不同）。返回是否实际变化。
    pub fn set_data(&mut self, x: i32, y: i32, z: i32, data: i32) -> bool {
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return false;
        }
        let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) else {
            return false;
        };
        let lx = x & 15;
        let lz = z & 15;
        if chunk.data.data.get_at(lx, y, lz) as i32 == data {
            return false;
        }
        chunk.data.data.set_at(lx, y, lz, data);
        // 源 `Level::setData`（Level.cpp:607-622）：setDataNoUpdate 成功后 `tileUpdated`（监听者 + 邻居）
        self.send_tile_updated(x, y, z);
        self.tile_updated_neighbors(x, y, z, self.get_tile(x, y, z));
        if self.multiplayer_client {
            self.client_tile_changes.push((x, y, z));
        }
        true
    }

    /// 源 Level::setTileAndData（Level.cpp:652-658）→ LevelChunk::setTileAndData（LevelChunk.cpp:59-102）。
    ///
    /// PORT-NET-085 子集（EntityTile onRemove/onPlace）：
    /// - old != 0：!isClientSide → old->onRemove；isClientSide && old != tile && isEntityTile[old] →
    ///   removeTileEntity（源 :70-76）；
    /// - 新方块：!isClientSide && tile != 0 → tile->onPlace（源 :95-97；EntityTile 子集 → setTileEntity）。
    ///
    /// 差异登记：其它 Tile 子类 onPlace/onRemove 与 lightGaps/heightmap 细节未移植。
    pub fn set_tile_and_data(&mut self, x: i32, y: i32, z: i32, tile: i32, data: i32) -> bool {
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return false;
        }
        let key = (x >> 4, z >> 4);
        let Some(c) = self.chunks.get_mut(&key) else {
            return false;
        };
        let lx = x & 15;
        let lz = z & 15;
        let slot = ((lx << 11) | (lz << 7) | y) as usize;
        let new = (tile & 0xff) as u8;
        if c.data.blocks[slot] == new && c.data.data.get_at(lx, y, lz) as i32 == data {
            return false;
        }
        let old = c.data.blocks[slot] as i32;
        c.data.blocks[slot] = new;
        c.data.data.set_at(lx, y, lz, data);
        c.unsaved = true;
        c.mark_update(lx, y, lz);
        let is_client_side = self.is_client_side;
        // 源 :70-76：old != 0 → 服务端 old->onRemove；客户端仅 old != tile && isEntityTile[old] → removeTileEntity
        if old != 0 {
            if !is_client_side {
                self.on_tile_remove(x, y, z, old);
            } else if old != new as i32 && tile_entity::is_entity_tile(old) {
                self.remove_tile_entity(x, y, z);
            }
        }
        self.on_block_changed(x, y, z);
        // 源 :95-97：!isClientSide && tile != 0 → tile->onPlace
        if !is_client_side && new != 0 {
            self.on_tile_place(x, y, z, new as i32);
        }
        // 源 Level::tileUpdated（:667-670）：sendTileUpdated（监听者）+ updateNeighborsAt（PORT-NET-139）
        self.send_tile_updated(x, y, z);
        self.tile_updated_neighbors(x, y, z, new as i32);
        if self.multiplayer_client {
            self.client_tile_changes.push((x, y, z));
        }
        true
    }

    /// 源 `MultiPlayerLevel::setDataNoUpdate`（MultiPlayerLevel.h:155-163，PORT-NET-119）：
    /// `super::setDataNoUpdate` 成功后把旧 tile/data 压入 `updatesToReset`。
    pub fn client_set_data_no_update(&mut self, x: i32, y: i32, z: i32, data: i32) -> bool {
        let old_tile = self.get_tile(x, y, z);
        let old_data = self.get_data(x, y, z);
        if self.set_data(x, y, z, data) {
            self.client_update_resets.push(ClientTileReset {
                x,
                y,
                z,
                ticks: CLIENT_RESET_TICKS,
                tile: old_tile,
                data: old_data,
            });
            true
        } else {
            false
        }
    }

    /// 源 `MultiPlayerLevel::setTileAndDataNoUpdate`（MultiPlayerLevel.h:165-173，PORT-NET-119）。
    pub fn client_set_tile_and_data_no_update(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        tile: i32,
        data: i32,
    ) -> bool {
        let old_tile = self.get_tile(x, y, z);
        let old_data = self.get_data(x, y, z);
        if self.set_tile_and_data(x, y, z, tile, data) {
            self.client_update_resets.push(ClientTileReset {
                x,
                y,
                z,
                ticks: CLIENT_RESET_TICKS,
                tile: old_tile,
                data: old_data,
            });
            true
        } else {
            false
        }
    }

    /// 源 `MultiPlayerLevel::setTileNoUpdate`（MultiPlayerLevel.h:175-183，PORT-NET-119）。
    pub fn client_set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        let old_tile = self.get_tile(x, y, z);
        let old_data = self.get_data(x, y, z);
        if self.set_tile_no_update(x, y, z, tile) {
            self.client_update_resets.push(ClientTileReset {
                x,
                y,
                z,
                ticks: CLIENT_RESET_TICKS,
                tile: old_tile,
                data: old_data,
            });
            true
        } else {
            false
        }
    }

    /// 源 `MultiPlayerLevel::doSetTileAndData`（MultiPlayerLevel.h:185-194，PORT-NET-119）：
    /// `clearResetRegion(x,y,z,x,y,z)` 后写入（不记录新回滚项）。
    pub fn client_do_set_tile_and_data(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        tile: i32,
        data: i32,
    ) -> bool {
        self.clear_reset_region(x, y, z, x, y, z);
        self.set_tile_and_data(x, y, z, tile, data)
    }

    /// 源 `MultiPlayerLevel::clearResetRegion`（MultiPlayerLevel.h:79-87，PORT-NET-119）：移除盒内回滚项。
    pub fn clear_reset_region(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        self.client_update_resets.retain(|r| {
            !(r.x >= x0 && r.y >= y0 && r.z >= z0 && r.x <= x1 && r.y <= y1 && r.z <= z1)
        });
    }
    /// 源 `Tile` 子类 `onRemove` 分派（PORT-NET-086）：
    /// - 54：`ChestTile::onRemove`（ChestTile.cpp:241-276）→ 服务端掉落箱内全部物品 →
    ///   `super::onRemove`（EntityTile.cpp:12-16 → `Level::removeTileEntity`）；
    /// - 61/62：`FurnaceTile::onRemove`（FurnaceTile.cpp:126-155）→ 服务端掉落 3 槽物品（`!noDrop`）→
    ///   `super::onRemove`（同上）；
    /// - 63/68/247：仅 `EntityTile::onRemove` → `removeTileEntity`；
    /// - 其它：`Tile::onRemove` 基类空（Tile.h:287）→ 无动作。
    ///
    /// 差异登记：`FurnaceTile::noDrop` 静态标志（点燃/熄灭切换方块时抑制掉落）未建模，等价 `noDrop=false`；
    /// `ItemEntity` 构造的随机消耗顺序与源 ctor 不同（既有差异，PORT-NET-079）。
    fn on_tile_remove(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        match tile {
            54 => {
                self.drop_tile_entity_contents(x, y, z, tile);
                self.remove_tile_entity(x, y, z);
            }
            61 | 62 => {
                // 源 `FurnaceTile::onRemove`：`if (!noDrop) drop...`（`noDrop` 由 `setLit` 置位）。
                if !self.furnace_no_drop {
                    self.drop_tile_entity_contents(x, y, z, tile);
                }
                self.remove_tile_entity(x, y, z);
            }
            63 | 68 | 247 => {
                self.remove_tile_entity(x, y, z);
            }
            _ => {}
        }
    }

    /// 源 `ChestTile::onRemove` / `FurnaceTile::onRemove` 的容器物品散落（ChestTile.cpp:241-276、
    /// FurnaceTile.cpp:126-155）：`if (!level->isClientSide)` 时逐槽处理非空物品——
    /// `xo/yo/zo = random.nextFloat() * 0.8 + 0.1`（每槽三次）；随后 `while (count > 0)`：
    /// `c = random.nextInt(21) + 10`（若大于剩余则取剩余）→ 生成 `ItemEntity(x+xo, y+yo, z+zo, id, c, aux)`
    /// → `pow = 0.05`；`xd/yd/zd = random.nextGaussian() * pow`（`yd += 0.2`）→ `addEntity`。
    ///
    /// 注意：源在 `LevelChunk::setTile` 写入新方块**之后**才调用 `onRemove`，但 `LevelChunk::getTileEntity`
    /// 先查 `tileEntities` map（LevelChunk.cpp:546-565），故仍能取到即将移除的 TE——Rust 的
    /// `get_tile_entity_mut` 同序（本函数在 `remove_tile_entity` 之前调用）。
    fn drop_tile_entity_contents(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        if self.is_client_side {
            return;
        }
        let items: Vec<crate::item_instance::ItemInstance> = match tile {
            54 => match self.get_tile_entity_mut(x, y, z) {
                Some(StoredTileEntity::Chest(chest)) => (0..chest.container_size())
                    .filter_map(|i| chest.container.get_item(i))
                    .collect(),
                _ => Vec::new(),
            },
            61 | 62 => match self.get_tile_entity_mut(x, y, z) {
                Some(StoredTileEntity::Furnace(furnace)) => furnace.items.to_vec(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let mut rng = std::mem::replace(&mut self.random, Random::new(0));
        for item in items {
            if item.is_null() || item.count <= 0 {
                continue;
            }
            let xo = rng.next_float() * 0.8 + 0.1;
            let yo = rng.next_float() * 0.8 + 0.1;
            let zo = rng.next_float() * 0.8 + 0.1;
            let mut remaining = item.count;
            while remaining > 0 {
                let mut count = rng.next_int_bounded(21) + 10;
                if count > remaining {
                    count = remaining;
                }
                remaining -= count;
                let idx = self.spawn_item(
                    x as f32 + xo,
                    y as f32 + yo,
                    z as f32 + zo,
                    item.id,
                    count,
                    item.aux_value,
                    &mut rng,
                );
                let pow = 0.05f32;
                let e = &mut self.item_entities[idx];
                e.entity.xd = rng.next_gaussian() * pow;
                e.entity.yd = rng.next_gaussian() * pow + 0.2;
                e.entity.zd = rng.next_gaussian() * pow;
            }
        }
        self.random = rng;
    }

    /// 源 `Tile` 子类 `onPlace` 分派（PORT-NET-086）：
    /// - 54：`ChestTile::onPlace`（ChestTile.cpp:32-36）→ `EntityTile::onPlace`（EntityTile.cpp:6-10）
    ///   + `recalcLockDir`（:79-132）；
    /// - 61/62：`FurnaceTile::onPlace`（FurnaceTile.cpp:27-31）→ `EntityTile::onPlace` + `recalcLockDir`（:157-175）；
    /// - 63/68/247：仅 `EntityTile::onPlace`（SignTile / NetherReactor 未覆写）；
    /// - 其它：`Tile::onPlace` 基类空（Tile.h:286）→ 无动作。
    ///
    /// - 12/13：`HeavyTile::onPlace`（HeavyTile.cpp:18-20，PORT-NET-093）→ `addToTickNextTick(x,y,z,id,2)`；
    /// - 其它：`Tile::onPlace` 基类空（Tile.h:286）→ 无动作。
    ///
    /// 说明：`StoneSlabTile::onPlace`（StoneSlabTile.cpp:86-99）在源中被 `/* ... */` 注释掉 → 不生效，无需移植
    /// （旧差异登记已澄清，PORT-NET-094）。
    /// 差异登记：`LiquidTileDynamic::onPlace`（流体扩散调度）由 PORT-NET-116 接入（tile_liquid::on_place）。
    fn on_tile_place(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        match tile {
            54 => {
                self.on_entity_tile_place(x, y, z, tile);
                self.chest_recalc_lock_dir(x, y, z);
            }
            61 | 62 => {
                self.on_entity_tile_place(x, y, z, tile);
                self.furnace_recalc_lock_dir(x, y, z);
            }
            63 | 68 | 247 => self.on_entity_tile_place(x, y, z, tile),
            12 | 13 => crate::tile_heavy::on_place(self, x, y, z, tile),
            // 源 `LiquidTile::onPlace` / `LiquidTileDynamic::onPlace`（PORT-NET-116）。
            8..=11 => crate::tile_liquid::on_place(self, x, y, z, tile),
            _ => {}
        }
    }

    /// 源 `EntityTile::onPlace`（EntityTile.cpp:6-10）：`super::onPlace`（Tile 基类空）+
    /// `level->setTileEntity(x, y, z, newTileEntity())`。
    fn on_entity_tile_place(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        if let Some(te) = tile_entity::new_tile_entity_for_tile(tile) {
            self.set_tile_entity(x, y, z, te);
        }
    }

    /// 源 `ChestTile::recalcLockDir`（ChestTile.cpp:79-132）：`if (level->isClientSide) return;`；
    /// `lockDir = getData(x,y,z)`（默认分支，双箱逻辑在源已注释）；当前朝向被对应实心邻居阻挡时
    /// （`NORTH&&solid[n]` / `SOUTH&&solid[s]` / `WEST&&solid[w]` / `EAST&&solid[e]`）按 n/s/w/e 四个独立 if
    /// 依次调整；最后 `setData(x, y, z, lockDir)`。`Tile::solid[id]` → `tile_table::is_solid`。
    fn chest_recalc_lock_dir(&mut self, x: i32, y: i32, z: i32) {
        if self.is_client_side {
            return;
        }
        const NORTH: i32 = 2;
        const SOUTH: i32 = 3;
        const WEST: i32 = 4;
        const EAST: i32 = 5;
        let solid = |t: i32| -> bool { (0..=255).contains(&t) && tile_table::is_solid(t as u8) };
        let n = self.get_tile(x, y, z - 1);
        let s = self.get_tile(x, y, z + 1);
        let w = self.get_tile(x - 1, y, z);
        let e = self.get_tile(x + 1, y, z);
        let mut lock_dir = self.get_data(x, y, z);
        if (lock_dir == NORTH && solid(n))
            || (lock_dir == SOUTH && solid(s))
            || (lock_dir == WEST && solid(w))
            || (lock_dir == EAST && solid(e))
        {
            if solid(n) && !solid(s) {
                lock_dir = SOUTH;
            }
            if solid(s) && !solid(n) {
                lock_dir = NORTH;
            }
            if solid(w) && !solid(e) {
                lock_dir = EAST;
            }
            if solid(e) && !solid(w) {
                lock_dir = WEST;
            }
        }
        self.set_data(x, y, z, lock_dir);
    }

    /// 源 `FurnaceTile::recalcLockDir`（FurnaceTile.cpp:157-175）：`if (isClientSide) return;`；
    /// `lockDir = 3(SOUTH)`；`solid[e]&&!solid[w] → 4(WEST)`；`solid[w]&&!solid[e] → 5(EAST)`；
    /// `solid[s]&&!solid[n] → 2(NORTH)`；`solid[n]&&!solid[s] → 3(SOUTH)`；最后 `setData`。
    fn furnace_recalc_lock_dir(&mut self, x: i32, y: i32, z: i32) {
        if self.is_client_side {
            return;
        }
        let solid = |t: i32| -> bool { (0..=255).contains(&t) && tile_table::is_solid(t as u8) };
        let n = self.get_tile(x, y, z - 1);
        let s = self.get_tile(x, y, z + 1);
        let w = self.get_tile(x - 1, y, z);
        let e = self.get_tile(x + 1, y, z);
        let mut lock_dir = 3;
        if solid(e) && !solid(w) {
            lock_dir = 4;
        } else if solid(w) && !solid(e) {
            lock_dir = 5;
        } else if solid(s) && !solid(n) {
            lock_dir = 2;
        } else if solid(n) && !solid(s) {
            lock_dir = 3;
        }
        self.set_data(x, y, z, lock_dir);
    }
    /// 源 Level::isDay（:841-843）：skyDarken < 4。
    pub fn is_day(&self) -> bool {
        self.sky_darken < 4
    }

    /// 源 NormalDayCycleDimension::getTimeOfDay（NormalDayCycleDimension.h:12-20）。
    pub fn get_time_of_day(&self, a: f32) -> f32 {
        let day_step = (self.time % TICKS_PER_DAY) as f32;
        let mut td = (day_step + a) / TICKS_PER_DAY as f32 - 0.25;
        if td < 0.0 {
            td += 1.0;
        }
        if td > 1.0 {
            td -= 1.0;
        }
        let tdo = td;
        let warped = 1.0 - (mc_core::mth::cos(td * mc_core::mth::PI) + 1.0) * 0.5;
        tdo + (warped - tdo) / 3.0
    }

    /// 源 Level::getSkyDarken(a)（Level.cpp:1163-1170）。
    pub fn get_sky_darken(&self, a: f32) -> i32 {
        let td = self.get_time_of_day(a);
        let br = 1.0 - (mc_core::mth::cos(td * mc_core::mth::PI * 2.0) * 2.0 + 0.5);
        // 源 :1167-1168 为两个独立 if（钳 [0, 0.80]），语义与 clamp 一致
        let br = br.clamp(0.0, 0.80);
        (br * 11.0) as i32
    }

    /// 源 `Level::animateTick(int xt, int yt, int zt)`（Level.cpp:1886-1898；PORT-NET-143）。
    ///
    /// 100 次循环：`x = xt + random.nextInt(16) - random.nextInt(16)`（y、z 同；每个坐标两次 nextInt，顺序 x→y→z），
    /// `t = getTile`；`t > 0` → 对应方块 `animateTick`（随机源为独立的 `animateRandom`）。
    ///
    /// 源 `Random animateRandom;` 默认构造以 `getTimeMs()` 播种（不可复现）→ Rust 以当前 Unix 毫秒播种（PORT-NET-148）；
    /// 可确定性版本见 `animate_tick_seeded`（测试/对拍用）。
    pub fn animate_tick(&mut self, xt: i32, yt: i32, zt: i32) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        self.animate_tick_seeded(xt, yt, zt, seed);
    }

    /// `animate_tick` 的固定种子版本（源 `Random(seed)` 等价；PORT-NET-148）。
    pub fn animate_tick_seeded(&mut self, xt: i32, yt: i32, zt: i32, seed: i64) {
        let r = 16;
        let mut animate_random = Random::new(seed);
        for _ in 0..100 {
            let x = xt + self.random.next_int_bounded(r) - self.random.next_int_bounded(r);
            let y = yt + self.random.next_int_bounded(r) - self.random.next_int_bounded(r);
            let z = zt + self.random.next_int_bounded(r) - self.random.next_int_bounded(r);
            let t = self.get_tile(x, y, z);
            if t > 0 {
                self.animate_tile(x, y, z, t, &mut animate_random);
            }
        }
    }

    /// 方块 `animateTick` 分派（已移植覆写：TorchTile/TorchTile.h:129-152、LiquidTile.h:98-115、
    /// FurnaceTile.cpp:53-80、ObsidianTile.h:10-17、RedStoneOreTile.h:67-71；FireTile 直接 return 无行为；
    /// StairTile 转发基类空实现；水只消耗 `nextInt(64)`（源音效注释掉））。
    fn animate_tile(&mut self, x: i32, y: i32, z: i32, tile: i32, random: &mut Random) {
        match tile {
            // TorchTile::animateTick（不消耗 random）
            50 => {
                let dir = self.get_data(x, y, z);
                let fx = x as f32 + 0.5;
                let fy = y as f32 + 0.7;
                let fz = z as f32 + 0.5;
                let h = 0.22f32;
                let r = 0.27f32;
                let (sx, sy, sz) = match dir {
                    1 => (fx - r, fy + h, fz),
                    2 => (fx + r, fy + h, fz),
                    3 => (fx, fy + h, fz - r),
                    4 => (fx, fy + h, fz + r),
                    _ => (fx, fy, fz),
                };
                self.add_particle("smoke", sx, sy, sz, 0.0, 0.0, 0.0, 0);
                self.add_particle("flame", sx, sy, sz, 0.0, 0.0, 0.0, 0);
            }
            // LiquidTile::animateTick（water 8/9 只消耗 nextInt(64)；lava 10/11）
            8 | 9 => {
                // 源：`if (material == water && random->nextInt(64) == 0) { d=getData; /* 音效注释 */ }`
                let _ = random.next_int_bounded(64);
            }
            10 | 11 => {
                if self.get_material_at(x, y + 1, z) == crate::material::materials::AIR
                    && !crate::collision::is_solid_render(self.get_tile(x, y + 1, z) as u8)
                    && random.next_int_bounded(100) == 0
                {
                    let xx = x as f32 + random.next_float();
                    let yy = y as f32 + 1.0;
                    let zz = z as f32 + random.next_float();
                    self.add_particle("lava", xx, yy, zz, 0.0, 0.0, 0.0, 0);
                }
            }
            // FurnaceTile::animateTick（仅 lit=62；random 参数为 animateRandom）
            62 => {
                let dir = self.get_data(x, y, z);
                let fx = x as f32 + 0.5;
                let fy = y as f32 + random.next_float() * 6.0 / 16.0;
                let fz = z as f32 + 0.5;
                let r = 0.52f32;
                let ss = random.next_float() * 0.6 - 0.3;
                let (px, pz) = match dir {
                    4 => (fx - r, fz + ss),
                    5 => (fx + r, fz + ss),
                    2 => (fx + ss, fz - r),
                    3 => (fx + ss, fz + r),
                    _ => return,
                };
                self.add_particle("smoke", px, fy, pz, 0.0, 0.0, 0.0, 0);
                self.add_particle("flame", px, fy, pz, 0.0, 0.0, 0.0, 0);
            }
            // ObsidianTile::animateTick（isGlowing：id 246）
            246 => self.animate_poof_particles(x, y, z),
            // RedStoneOreTile::animateTick（lit：id 74）
            74 => self.animate_poof_particles(x, y, z),
            _ => {}
        }
    }

    /// 源 `ObsidianTile::poofParticles` / `RedStoneOreTile::poofParticles`（ObsidianTile.h:21-38、
    /// RedStoneOreTile.h:73-90）：使用 `level->random`（非 animateRandom）抽 6 次，边界外 → `reddust`。
    fn animate_poof_particles(&mut self, x: i32, y: i32, z: i32) {
        let r = 1.0f32 / 16.0;
        for i in 0..6 {
            let mut xx = x as f32 + self.random.next_float();
            let mut yy = y as f32 + self.random.next_float();
            let mut zz = z as f32 + self.random.next_float();
            if i == 0 && !self.is_solid_blocking_tile(x, y + 1, z) {
                yy = y as f32 + 1.0 + r;
            }
            if i == 1 && !self.is_solid_blocking_tile(x, y - 1, z) {
                yy = y as f32 - r;
            }
            if i == 2 && !self.is_solid_blocking_tile(x, y, z + 1) {
                zz = z as f32 + 1.0 + r;
            }
            if i == 3 && !self.is_solid_blocking_tile(x, y, z - 1) {
                zz = z as f32 - r;
            }
            if i == 4 && !self.is_solid_blocking_tile(x + 1, y, z) {
                xx = x as f32 + 1.0 + r;
            }
            if i == 5 && !self.is_solid_blocking_tile(x - 1, y, z) {
                xx = x as f32 - r;
            }
            if xx < x as f32
                || xx > x as f32 + 1.0
                || yy < 0.0
                || yy > y as f32 + 1.0
                || zz < z as f32
                || zz > z as f32 + 1.0
            {
                self.add_particle("reddust", xx, yy, zz, 0.0, 0.0, 0.0, 0);
            }
        }
    }
    /// 源 Level::updateSkyDarken / updateSkyBrightness（Level.cpp:1872-1879, 2200-2206）。
    pub fn update_sky_darken(&mut self) {
        let old = self.sky_darken;
        self.sky_darken = self.get_sky_darken(1.0);
        // 源 `Level::updateSkyDarken`（Level.cpp:2200-2206）：updateSkyBrightness() 为真 → 监听者 `skyColorChanged`
        if self.sky_darken != old {
            for l in self.listeners.iter_mut() {
                l.sky_color_changed();
            }
        }
    }

    /// 源 `Level::setSpawnSettings(bool spawnEnemies, bool spawnFriendlies)`（Level.h:246）。
    pub fn set_spawn_settings(&mut self, spawn_enemies: bool, spawn_friendlies: bool) {
        self.spawn_enemies = spawn_enemies;
        self.spawn_friendlies = spawn_friendlies;
    }

    /// 源 `Level::tick` 开头的 MobSpawner 段（Level.cpp:185-195）：
    /// `!isClientSide && getSpawnMobs()` → `++_mobSpawnTick >= 2` → 归 0 并
    /// `MobSpawner::tick(this, spawnEnemies && difficulty > PEACEFUL, spawnFriendlies && (time % 400) < 2)`。
    ///
    /// 差异：源 `_mobSpawnTick` 为函数内 `static`（跨 Level 共享）→ Rust Level 字段；
    /// `MobSpawner::tick` 是既有简化移植（`tick_spawner`）。
    pub fn tick_mob_spawner(&mut self) {
        if self.is_client_side || !self.spawn_mobs {
            return;
        }
        self.mob_spawn_tick += 1;
        if self.mob_spawn_tick >= 2 {
            self.mob_spawn_tick = 0;
            let spawn_enemies = self.spawn_enemies && self.difficulty != Difficulty::Peaceful;
            let spawn_friendlies = self.spawn_friendlies && (self.time % 400) < 2;
            let mut random = std::mem::replace(&mut self.random, Random::new(0));
            crate::mob_spawner::tick_spawner(self, spawn_enemies, spawn_friendlies, &mut random);
            self.random = random;
        }
    }

    /// 源 `Level::tickTiles()`（Level.cpp:257-337）：
    /// 每个玩家 `floor(px/16) ± 4` 的 `pollChunkOffsets`（菱形 57 对）界内区块集合，按
    /// `ChunkPos::hashCode` 升序（`0<=x,z<16` → `(x<<16)|z`，等价 `BTreeSet<(x,z)>`），
    /// 每区块 20 次 `_randValue = _randValue*3 + _addend` 随机方块刻。
    ///
    /// 差异：未加载区块源 `getChunk` 会懒加载/生成；Rust `get_tile` 返回 0（采样仍发生）。
    pub fn tick_tiles(&mut self) -> Vec<(i32, i32, i32)> {
        // 源 `MultiPlayerLevel::tickTiles` 覆写为空（MultiPlayerLevel.h:201-202，PORT-NET-118）。
        if self.multiplayer_client {
            return Vec::new();
        }
        let mut chunks: BTreeSet<(i32, i32)> = BTreeSet::new();
        for player in &self.entities {
            let pcx = mc_core::mth::floor(player.mob.entity.x / 16.0);
            let pcz = mc_core::mth::floor(player.mob.entity.z / 16.0);
            for i in (0..POLL_CHUNK_OFFSETS.len()).step_by(2) {
                let xp = pcx + POLL_CHUNK_OFFSETS[i];
                let zp = pcz + POLL_CHUNK_OFFSETS[i + 1];
                if (0..16).contains(&xp) && (0..16).contains(&zp) {
                    chunks.insert((xp, zp));
                }
            }
        }
        let mut changed = Vec::new();
        for (cp_x, cp_z) in chunks {
            let xo = cp_x * 16;
            let zo = cp_z * 16;
            for _ in 0..20 {
                self.rand_value = self.rand_value.wrapping_mul(3).wrapping_add(ADDEND);
                let val = self.rand_value >> 2;
                let x = val & 15;
                let z = (val >> 8) & 15;
                let y = (val >> 16) & 127;
                let id = self.get_tile(xo + x, y, zo + z);
                if crate::tile_tick::should_tick(id) {
                    changed.extend(crate::tile_tick::tick_tile(self, id, xo + x, y, zo + z));
                }
            }
        }
        changed
    }

    /// 源 Level::tick（:184-232）的 headless 子集：时间推进 + skyDarken + 计划刻（tickPendingTicks）
    /// + tickTiles（PORT-NET-109）+ 光照队列。
    ///
    /// 差异：`_nightMode`/SetTimePacket、`sendEntityData` 未建模（sendEntityData 在 `ServerLevel::tick`）。
    pub fn tick(&mut self) {
        // 源 `MultiPlayerLevel::tick`（MultiPlayerLevel.h:51-77，PORT-NET-118）：客户端联机 Level 只推进
        // 世界时间（doTickTime）与 skyDarken；不执行 `Level::tick` 的 tickPendingTicks/tickTiles/光照队列。
        if self.multiplayer_client {
            if self.adventure_settings.do_tick_time {
                self.time += TIME_STEP;
            }
            self.update_sky_darken();
            // 源 `MultiPlayerLevel::tick`（:68-76，PORT-NET-119）：`updatesToReset` 每 tick `--ticks`，到 0 时
            // `super::setTileAndDataNoUpdate(old)` + `sendTileUpdated`（Rust 无 listener）→ 本地预测回滚。
            let mut i = 0;
            while i < self.client_update_resets.len() {
                self.client_update_resets[i].ticks -= 1;
                if self.client_update_resets[i].ticks == 0 {
                    let r = self.client_update_resets.remove(i);
                    self.set_tile_and_data(r.x, r.y, r.z, r.tile, r.data);
                } else {
                    i += 1;
                }
            }
            return;
        }
        self.time += TIME_STEP;
        self.update_sky_darken();
        // 源 :223 `tickPendingTicks(false)`（在光照更新之前）
        self.tick_pending_ticks(false);
        // 源 `Level::tick` :234 `tickTiles()`（在 tickPendingTicks 之后）；变更坐标供 `ServerLevel` 广播。
        // PORT-NET-116：改为 extend（保留 tickPendingTicks 阶段收集的变更；之前 `=` 会覆盖）。
        let changes = self.tick_tiles();
        self.tick_tile_changes.extend(changes);
        // 源 Minecraft.cpp:470 每 tick 调 level->updateLights()（最多 500 条/次）
        while self.update_lights() {}
    }

    /// 源 Level::addEntity（玩家入列 + 区块实体段登记）。
    pub fn add_player(&mut self, player: Player) -> usize {
        let id = player.mob.entity.entity_id;
        let (x, y, z) = (
            player.mob.entity.x,
            player.mob.entity.y,
            player.mob.entity.z,
        );
        let idx = self.entities.len();
        self.entities.push(player);
        let key = ((x as i32) >> 4, (z as i32) >> 4);
        {
            let chunk = self.ensure_chunk(key.0, key.1);
            chunk.entities.add_entity(id, x, y, z);
        }
        self.notify_entity_added(id);
        self.order_push(EntityKind::Player, id);
        idx
    }

    /// 源 Level::tickEntities（:1330-1380）的 headless 子集：逐实体 tick，跳过 removed。
    ///
    /// `mob_level` 供 `PrimedTnt::tick` 的 `level->explode` 副作用注入（源 `Level` 自身即 MobListener；
    /// Rust 无该回环 → 参数注入，同 PORT-NET-088/089）。
    /// 差异：源 `entities` 单表按插入序遍历；Rust 按 players → item_entities → mobs → primed_tnts 分表
    /// （既有分表差异，PORT-NET-091 追加 primed_tnts）。
    pub fn tick_entities(
        &mut self,
        random: &mut Random,
        mob_level: &mut impl MobLevel,
    ) -> Vec<crate::explosion::ExplosionEvent> {
        // 源 `Level::tickEntities`（Level.cpp:1330-1432）：单表 `entities` 按插入序遍历；
        // Rust 实体仍分表存储，按 `entity_order`（`(kind, entityId)` 插入序）逐个 tick（PORT-NET-141）。
        // 遍历中新增实体（如爆炸引燃 TNT / 掉落物）追加到顺序表尾部 → 同轮继续遍历（源 `entities.size()` 动态）。
        // 被移除实体在其轮次（或下一个 tick 轮次）`e->removed && (!isPlayer || reallyRemoveIfPlayer)` 时清出并 `entityRemoved`。
        let mut explosions = Vec::new();
        let mut i = 0usize;
        while i < self.entity_order.len() {
            let (kind, id) = self.entity_order[i];
            let mut remove_key = false;
            match kind {
                EntityKind::Player => {
                    let Some(idx) = self
                        .entities
                        .iter()
                        .position(|p| p.mob.entity.entity_id == id)
                    else {
                        self.entity_order.remove(i);
                        continue;
                    };
                    if !self.entities[idx].mob.entity.removed {
                        // 源 Level::tick(e) → Entity::tick → baseTick：tickCount 由 baseTick 递增
                        self.entities[idx]
                            .mob
                            .entity
                            .base_tick(&mut WorldEntityLevel::default());
                        // 源 `Player::tick`（Player.cpp:441-449）：getEntities(this, bb.grow(1,0,1)) 逐个 touch
                        self.tick_player_item_touch(idx);
                    }
                    let (removed, really) = {
                        let e = &self.entities[idx].mob.entity;
                        (e.removed, e.really_remove_if_player)
                    };
                    if removed && really {
                        let p = self.entities.remove(idx);
                        let e = &p.mob.entity;
                        if let Some(chunk) =
                            self.chunks.get_mut(&((e.x as i32) >> 4, (e.z as i32) >> 4))
                        {
                            let yc = chunk.entities.y_block(e.y);
                            chunk.entities.remove_entity(id, yc);
                        }
                        self.notify_entity_removed(id);
                        remove_key = true;
                    }
                }
                EntityKind::Item => {
                    let Some(idx) = self
                        .item_entities
                        .iter()
                        .position(|it| it.entity.entity_id == id)
                    else {
                        self.entity_order.remove(i);
                        continue;
                    };
                    if self.item_entities[idx].entity.removed {
                        let it = self.item_entities.remove(idx);
                        self.notify_entity_removed(it.entity.entity_id);
                        remove_key = true;
                    } else {
                        let mut it = self.item_entities.remove(idx);
                        it.tick(self, random);
                        if it.entity.removed {
                            self.notify_entity_removed(id);
                            remove_key = true;
                        } else {
                            self.item_entities.insert(idx, it);
                        }
                    }
                }
                EntityKind::Mob => {
                    let Some(idx) = self.mobs.iter().position(|m| m.entity.entity_id == id) else {
                        self.entity_order.remove(i);
                        continue;
                    };
                    if self.mobs[idx].entity.removed {
                        let m = self.mobs.remove(idx);
                        self.notify_entity_removed(m.entity.entity_id);
                        remove_key = true;
                    } else {
                        let mut mob = self.mobs.remove(idx);
                        mob.entity.tick_count += 1;
                        mob.entity.base_tick(&mut WorldEntityLevel::default());
                        if mob.entity.removed {
                            self.notify_entity_removed(id);
                            remove_key = true;
                        } else {
                            self.mobs.insert(idx, mob);
                        }
                    }
                }
                EntityKind::PrimedTnt => {
                    let Some(idx) = self
                        .primed_tnts
                        .iter()
                        .position(|t| t.entity.entity_id == id)
                    else {
                        self.entity_order.remove(i);
                        continue;
                    };
                    if self.primed_tnts[idx].entity.removed {
                        let t = self.primed_tnts.remove(idx);
                        self.notify_entity_removed(t.entity.entity_id);
                        remove_key = true;
                    } else {
                        let mut tnt = self.primed_tnts.remove(idx);
                        let blow = tnt.tick(self, mob_level, random);
                        if let Some(to_blow) = blow {
                            explosions.push(crate::explosion::ExplosionEvent {
                                x: tnt.entity.x,
                                y: tnt.entity.y,
                                z: tnt.entity.z,
                                r: crate::entity::primed_tnt::EXPLOSION_RADIUS,
                                to_blow,
                            });
                        }
                        if tnt.entity.removed {
                            self.notify_entity_removed(id);
                            remove_key = true;
                        } else {
                            self.primed_tnts.insert(idx, tnt);
                        }
                    }
                }
                EntityKind::FallingTile => {
                    let Some(idx) = self
                        .falling_tiles
                        .iter()
                        .position(|f| f.entity.entity_id == id)
                    else {
                        self.entity_order.remove(i);
                        continue;
                    };
                    if self.falling_tiles[idx].entity.removed {
                        let f = self.falling_tiles.remove(idx);
                        self.notify_entity_removed(f.entity.entity_id);
                        remove_key = true;
                    } else {
                        let mut ft = self.falling_tiles.remove(idx);
                        ft.tick(self);
                        if ft.entity.removed {
                            self.notify_entity_removed(id);
                            remove_key = true;
                        } else {
                            self.falling_tiles.insert(idx, ft);
                        }
                    }
                }
            }
            if remove_key {
                // 保持其余实体相对顺序（源 `entities.erase(begin()+ (i--))`）
                if self.entity_order.get(i) == Some(&(kind, id)) {
                    self.entity_order.remove(i);
                } else if let Some(pos) = self.entity_order.iter().position(|&k| k == (kind, id)) {
                    self.entity_order.remove(pos);
                    if pos < i {
                        i -= 1;
                    }
                }
            } else {
                i += 1;
            }
        }
        // 源 `Level::tickEntities` 的 tileEntities 段（Level.cpp:1405-1432；PORT-NET-115）
        self.tick_tile_entities();
        explosions
    }

    /// 源 `Player::tick`（Player.cpp:441-449）：玩家 `bb.grow(1,0,1)` 内的 ItemEntity 逐个
    /// `playerTouch(isClientSide, player->isAlive(), inventory->add)`（PORT-NET-141）。
    fn tick_player_item_touch(&mut self, player_idx: usize) {
        let is_client_side = self.is_client_side;
        if !self.entities[player_idx].mob.is_alive() {
            return;
        }
        for it in self.item_entities.iter_mut() {
            if it.entity.removed {
                continue;
            }
            let player = &mut self.entities[player_idx];
            if crate::entity::item::can_pickup(&player.mob.entity.bb, &it.entity.bb)
                && it.throw_time == 0
                && !is_client_side
            {
                let alive = player.mob.is_alive();
                let inventory = &mut player.inventory;
                it.player_touch(is_client_side, alive, |item| inventory.add(item));
            }
        }
    }

    /// 源 `Level::tickEntities` 的 tileEntities 段（Level.cpp:1405-1432）：
    /// `for te in tileEntities { if (!removed && level != NULL && hasChunkAt(x,y,z)) te->tick();
    ///   if (removed) { 移除列表项 + chunk.removeTileEntity(x&15,y,z&15) } }`。
    ///
    /// Rust：TE 存于各区块 `chunk.entities.tile_entities`（无源全局 `tileEntities`/`pendingTileEntities`
    /// 列表，既有差异）；遍历键（BTreeMap 顺序；源为插入序，差异登记）。
    /// dispatch：Furnace → `FurnaceTileEntity::tick`（13 条 `FurnaceRecipes::init()`）；Chest → `ChestTileEntity::tick`；
    /// Sign 基类 tick 空；NetherReactor tick 未移植（差异登记）。
    /// 取放：先 `remove` 取出 TE（避免 `&mut self` 冲突），tick 后 `!removed` 回写原位；`removed` → 丢弃
    /// （= 源 erase + chunk.removeTileEntity）。
    pub fn tick_tile_entities(&mut self) {
        let recipes = crate::tile_entity::FurnaceRecipes::init();
        type TeKey = ((i32, i32), (i32, i32, i32));
        let keys: Vec<TeKey> = self
            .chunks
            .iter()
            .flat_map(|(ck, c)| c.entities.tile_entities.keys().map(move |lk| (*ck, *lk)))
            .collect();
        for (ck, (lx, y, lz)) in keys {
            let x = ck.0 * 16 + lx;
            let z = ck.1 * 16 + lz;
            let Some(mut te) = self
                .chunks
                .get_mut(&ck)
                .and_then(|c| c.entities.tile_entities.remove(&(lx, y, lz)))
            else {
                continue;
            };
            if !te.is_removed() && self.has_chunk_at(x, y, z) {
                match &mut te {
                    StoredTileEntity::Furnace(f) => f.tick(self, &recipes),
                    StoredTileEntity::Chest(c) => c.tick(self, x, y, z),
                    // Sign：TileEntity::tick 基类空；NetherReactor：tick 未移植（差异登记）。
                    _ => {}
                }
            }
            if !te.is_removed() {
                if let Some(c) = self.chunks.get_mut(&ck) {
                    c.entities.tile_entities.insert((lx, y, lz), te);
                }
            }
        }
    }

    /// 源 `Level::tickEntities` 中 PrimedTnt 的 `Entity::tick`（PrimedTnt.cpp:47-73）。
    /// 实体在 tick 内被引燃/爆炸新增时（`TntTile::wasExploded`/`destroy`）追加到列表尾部，
    /// 由下一 tick 处理（源同表可能本轮继续遍历 → 顺序差异登记）。
    pub fn tick_primed_tnts(
        &mut self,
        random: &mut Random,
        mob_level: &mut impl MobLevel,
    ) -> Vec<crate::explosion::ExplosionEvent> {
        let mut explosions = Vec::new();
        let mut tnts = std::mem::take(&mut self.primed_tnts);
        for tnt in tnts.iter_mut() {
            if tnt.entity.removed {
                continue;
            }
            if let Some(to_blow) = tnt.tick(self, mob_level, random) {
                explosions.push(crate::explosion::ExplosionEvent {
                    x: tnt.entity.x,
                    y: tnt.entity.y,
                    z: tnt.entity.z,
                    r: crate::entity::primed_tnt::EXPLOSION_RADIUS,
                    to_blow,
                });
            }
        }
        tnts.retain(|t| !t.entity.removed);
        // 本 tick 内新加的 PrimedTnt（爆炸引燃）已在 self.primed_tnts 中，保留在尾部
        let added = std::mem::take(&mut self.primed_tnts);
        tnts.extend(added);
        self.primed_tnts = tnts;
        explosions
    }

    /// 源 `Level::addEntity(PrimedTnt)`（Level.cpp:1004-1030）的世界侧子集。
    pub fn add_primed_tnt(&mut self, tnt: crate::entity::primed_tnt::PrimedTnt) {
        let id = tnt.entity.entity_id;
        self.primed_tnts.push(tnt);
        self.notify_entity_added(id);
        self.order_push(EntityKind::PrimedTnt, id);
    }
    /// 源 `Level::addEntity(FallingTile)`（Level.cpp:1004-1030）的世界侧子集。
    pub fn add_falling_tile(&mut self, ft: FallingTile) {
        let id = ft.entity.entity_id;
        self.falling_tiles.push(ft);
        self.notify_entity_added(id);
        self.order_push(EntityKind::FallingTile, id);
    }

    /// 源 `Level::tickEntities` 中 FallingTile 的 `Entity::tick`（FallingTile.cpp:41-90）。
    /// 新增的 FallingTile（HeavyTile::checkSlide）追加到列表尾部，下一 tick 处理（同 PrimedTnt 差异）。
    pub fn tick_falling_tiles(&mut self) {
        let mut tiles = std::mem::take(&mut self.falling_tiles);
        for ft in tiles.iter_mut() {
            if ft.entity.removed {
                continue;
            }
            ft.tick(self);
        }
        tiles.retain(|f| !f.entity.removed);
        let added = std::mem::take(&mut self.falling_tiles);
        tiles.extend(added);
        self.falling_tiles = tiles;
    }

    /// 源 `Level::addToTickNextTick(int x, int y, int z, int tileId, int tickDelay)`（Level.cpp:1307-1330）。
    /// `instaTick` → 若周围 8 格区块在 → 立即 `Tile::tick`；否则在区块在时按 `delay = tickDelay + time` 入集合。
    /// 差异：源 `_tickNextTickSet` 为 `std::set`（`find` 走 `operator<` 含 `c`，实际总插入）；Rust `BTreeSet` 同为 (delay,c) 排序。
    pub fn add_to_tick_next_tick(&mut self, x: i32, y: i32, z: i32, tile_id: i32, tick_delay: i32) {
        // 源 `MultiPlayerLevel::addToTickNextTick` 覆写为空（MultiPlayerLevel.h:93-94，PORT-NET-118）。
        if self.multiplayer_client {
            return;
        }
        let mut td = TickNextTickData::new(x, y, z, tile_id);
        let r = 8;
        if self.insta_tick {
            if self.has_chunks_at(x, y, z, r) {
                let id = self.get_tile(x, y, z);
                if id == td.tile_id && id > 0 {
                    let mut rng = std::mem::replace(&mut self.random, Random::new(0));
                    crate::tile_heavy::tile_tick(self, id, x, y, z, &mut rng);
                    self.random = rng;
                }
            }
            return;
        }
        if self.has_chunks_at(x, y, z, r) {
            if tile_id > 0 {
                td.set_delay(tick_delay as i64 + self.time);
            }
            // 源 `find(td) == end()` 恒真（c 不同）→ 等价总插入；BTreeSet 以 (delay, c) 为键同样接受重复格
            if !self.tick_next_tick_set.contains(&td) {
                self.tick_next_tick_set.insert(td);
            }
        }
    }

    /// 源 `Level::tickPendingTicks(bool force)`（Level.cpp:338-358）。
    /// 每次最多处理 `MAX_TICK_TILES_PER_TICK(100)` 条：取集合首（最小 delay/c），`!force && delay > time` 即 break；
    /// 周围 8 格区块在且当前方块 id == td.tileId 且 >0 → `Tile::tick`（PORT-NET-116 起：heavy 12/13 →
    /// `tile_heavy::tile_tick`；其余 → `tile_tick::tick_tile` 通用分派，变更坐标收集到 `tick_tile_changes`）；
    /// 之后擦除该条；返回集合是否非空。
    pub fn tick_pending_ticks(&mut self, force: bool) -> bool {
        // 源 `MultiPlayerLevel::tickPendingTicks` 恒 false（MultiPlayerLevel.h:96-98，PORT-NET-118）。
        if self.multiplayer_client {
            return false;
        }
        let mut count = self.tick_next_tick_set.len();
        if count > MAX_TICK_TILES_PER_TICK {
            count = MAX_TICK_TILES_PER_TICK;
        }
        for _ in 0..count {
            let Some(td) = self.tick_next_tick_set.iter().next().cloned() else {
                break;
            };
            if !force && td.delay > self.time {
                break;
            }
            let r = 8;
            if self.has_chunks_at_box(td.x - r, td.y - r, td.z - r, td.x + r, td.y + r, td.z + r) {
                let id = self.get_tile(td.x, td.y, td.z);
                if id == td.tile_id && id > 0 {
                    if crate::tile_heavy::is_heavy(id) {
                        let mut rng = std::mem::replace(&mut self.random, Random::new(0));
                        crate::tile_heavy::tile_tick(self, id, td.x, td.y, td.z, &mut rng);
                        self.random = rng;
                    } else {
                        // 源 `Tile::tiles[id]->tick(this, td.x, td.y, td.z, &random)`：非重型方块走通用分派
                        // （PORT-NET-116 修正：原仅 HeavyTile → 动态液体（setDynamic 调度）等永不 tick）。
                        // `tick_tile` 自行取/回写 `level.random`。
                        let changed = crate::tile_tick::tick_tile(self, id, td.x, td.y, td.z);
                        self.tick_tile_changes.extend(changed);
                    }
                }
            }
            self.tick_next_tick_set.remove(&td);
        }
        !self.tick_next_tick_set.is_empty()
    }

    /// 源 `Level::updateNeighborsAt(int x, int y, int z, int tile)`（Level.cpp:706-713）的 headless 子集：
    /// 六邻格 `neighborChanged(x,y,z,type)`（源 `:715-719`：`noNeighborUpdate || isClientSide` → return；按方块分派）。
    /// 差异：`neighborChanged` 已移植 HeavyTile/GravelTile（12/13，PORT-NET-093）与 LiquidTile（8/9/10/11，
    /// PORT-NET-116：`LiquidTile::neighborChanged` → updateLiquid；`LiquidTileStatic` 追加 setDynamic）；
    /// 其余方块（Bush/Cactus/Bed/Chest/Door/FarmTile/Fire/Ladder/Sign/Reed...）未移植 → no-op；
    /// `noNeighborUpdate` 未建模（源 guard：`noNeighborUpdate || isClientSide` → return）。
    pub fn update_neighbors_at(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        if self.is_client_side {
            return;
        }
        for (dx, dy, dz) in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            let t = self.get_tile(nx, ny, nz);
            if crate::tile_heavy::is_heavy(t) {
                crate::tile_heavy::neighbor_changed(self, nx, ny, nz, t, tile);
            } else if crate::tile_liquid::is_liquid_tile(t) {
                crate::tile_liquid::neighbor_changed(self, nx, ny, nz, t);
            }
        }
    }

    /// 源 `Level::isUnobstructed(const AABB&)`（Level.cpp:1556-1563）：与 AABB 相交的实体中
    /// 任一 `!removed && blocksBuilding` → false；否则 true。
    pub fn is_unobstructed(&self, aabb: &AABB) -> bool {
        let blocked =
            |e: &crate::entity::Entity| !e.removed && e.blocks_building && e.bb.intersects(aabb);
        if self.entities.iter().any(|p| blocked(&p.mob.entity)) {
            return false;
        }
        if self.mobs.iter().any(|m| blocked(&m.entity)) {
            return false;
        }
        if self.item_entities.iter().any(|it| blocked(&it.entity)) {
            return false;
        }
        if self.primed_tnts.iter().any(|t| blocked(&t.entity)) {
            return false;
        }
        !self.falling_tiles.iter().any(|f| blocked(&f.entity))
    }

    /// 源 `Level::mayPlace(int tileId, int x, int y, int z, bool ignoreEntities, unsigned char face)`
    /// （Level.cpp:1962-1978）的 headless 子集。
    ///
    /// 差异：
    /// - 源 `tile->getAABB(...)` + `isUnobstructed`：Rust 无逐方块 AABB 表 → 以满格方块 AABB 近似（`!ignoreEntities` 时）；
    /// - `Tile::mayPlace(level,x,y,z,face)`（Tile.cpp:735-742 基类 `t==0 || replaceable`）仅基类路径；子类覆写
    ///   （Crop/Reed/Bush 等）未移植 → 基类结果。
    #[allow(clippy::too_many_arguments)]
    pub fn may_place(
        &self,
        tile_id: i32,
        x: i32,
        y: i32,
        z: i32,
        ignore_entities: bool,
        face: u8,
    ) -> bool {
        if !ignore_entities {
            let aabb = AABB::new(
                x as f32,
                y as f32,
                z as f32,
                x as f32 + 1.0,
                y as f32 + 1.0,
                z as f32 + 1.0,
            );
            if !self.is_unobstructed(&aabb) {
                return false;
            }
        }
        let mut target_tile = self.get_tile(x, y, z);
        // 源 :1970：water/calmWater/lava/calmLava/fire/topSnow 视作 NULL
        if matches!(target_tile, 8 | 9 | 10 | 11 | 51 | 78) {
            target_tile = 0;
        }
        if tile_id > 0 && target_tile == 0 {
            return self.tile_may_place(tile_id, x, y, z, face);
        }
        false
    }

    /// 源 `Tile::mayPlace(level, x, y, z, face)`（Tile.cpp:735-742）：基类 `t == 0 || material->isReplaceable()`。
    /// 差异：子类覆写未移植（基类结果）。
    fn tile_may_place(&self, _tile_id: i32, x: i32, y: i32, z: i32, _face: u8) -> bool {
        let t = self.get_tile(x, y, z);
        t == 0 || crate::tile_table::tile(t as u8).is_some_and(|d| d.material.replaceable)
    }

    /// 源 `Level::setTile` / `setTileAndData` 末尾 `tileUpdated` 的 `updateNeighborsAt`（Level.cpp:661-670）。
    /// （`sendTileUpdated` 的 LevelListener 广播由网络层显式处理，Rust 无监听者。）
    fn tile_updated_neighbors(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        self.update_neighbors_at(x, y, z, tile);
    }

    /// 生物 tick（源 Level::tickEntities 对 Mob 的 Entity::tick + aiStep）。
    pub fn tick_mobs(&mut self, _random: &mut Random) {
        let mut mobs = std::mem::take(&mut self.mobs);
        for mob in mobs.iter_mut() {
            if mob.entity.removed {
                continue;
            }
            mob.entity.tick_count += 1;
            mob.entity.base_tick(&mut WorldEntityLevel::default());
        }
        mobs.retain(|m| !m.entity.removed);
        self.mobs = mobs;
    }

    /// 源 `Level::addEntity(ItemEntity)`（Level.cpp:1004-1030 的世界侧子集；PORT-NET-153）。
    pub fn add_item_entity(&mut self, item: crate::entity::item::ItemEntity) -> usize {
        let id = item.entity.entity_id;
        self.item_entities.push(item);
        self.notify_entity_added(id);
        self.order_push(EntityKind::Item, id);
        self.item_entities.len() - 1
    }

    /// 源 Level::addEntity(Mob)。
    pub fn add_mob(&mut self, mob: crate::entity::mob::Mob) {
        let id = mob.entity.entity_id;
        self.mobs.push(mob);
        self.notify_entity_added(id);
        self.order_push(EntityKind::Mob, id);
    }

    /// 源 `MultiPlayerLevel::putEntity`（MultiPlayerLevel.h:125-137，PORT-NET-128）的「旧实体替换」：
    /// 以 id 查找旧实体并从其所在表（及玩家区块实体段）移除（源 `removeEntity(old)` + `entitiesById.erase(id)`）。
    /// Rust 分表 Vec 添加恒成功 → 源 `reEntries` 路径不会触发（既有差异）；`forced`/`entitiesById` 由分表查找等价。
    pub fn put_entity_remove_existing(&mut self, entity_id: i32) -> bool {
        if let Some(i) = self
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == entity_id)
        {
            let p = self.entities.remove(i);
            let e = &p.mob.entity;
            if let Some(chunk) = self.chunks.get_mut(&((e.x as i32) >> 4, (e.z as i32) >> 4)) {
                let yc = chunk.entities.y_block(e.y);
                chunk.entities.remove_entity(entity_id, yc);
            }
            self.order_remove(EntityKind::Player, entity_id);
            return true;
        }
        if let Some(i) = self
            .mobs
            .iter()
            .position(|m| m.entity.entity_id == entity_id)
        {
            self.mobs.remove(i);
            self.order_remove(EntityKind::Mob, entity_id);
            return true;
        }
        if let Some(i) = self
            .item_entities
            .iter()
            .position(|it| it.entity.entity_id == entity_id)
        {
            self.item_entities.remove(i);
            self.order_remove(EntityKind::Item, entity_id);
            return true;
        }
        if let Some(i) = self
            .primed_tnts
            .iter()
            .position(|t| t.entity.entity_id == entity_id)
        {
            self.primed_tnts.remove(i);
            self.order_remove(EntityKind::PrimedTnt, entity_id);
            return true;
        }
        if let Some(i) = self
            .falling_tiles
            .iter()
            .position(|f| f.entity.entity_id == entity_id)
        {
            self.falling_tiles.remove(i);
            self.order_remove(EntityKind::FallingTile, entity_id);
            return true;
        }
        false
    }
    /// 源 `Level::getEntity(int entityId)`（Level.cpp:1032-1045，`entityIdLookup`）的 headless 等价。
    /// Rust Level 按 players → mobs → item_entities → primed_tnts 分表存储，按此顺序查找 `entity_id`。
    pub fn get_entity_mut(&mut self, entity_id: i32) -> Option<&mut crate::entity::Entity> {
        if let Some(p) = self
            .entities
            .iter_mut()
            .find(|p| p.mob.entity.entity_id == entity_id)
        {
            return Some(&mut p.mob.entity);
        }
        if let Some(m) = self
            .mobs
            .iter_mut()
            .find(|m| m.entity.entity_id == entity_id)
        {
            return Some(&mut m.entity);
        }
        if let Some(t) = self
            .primed_tnts
            .iter_mut()
            .find(|t| t.entity.entity_id == entity_id)
        {
            return Some(&mut t.entity);
        }
        if let Some(f) = self
            .falling_tiles
            .iter_mut()
            .find(|f| f.entity.entity_id == entity_id)
        {
            return Some(&mut f.entity);
        }
        self.item_entities
            .iter_mut()
            .map(|it| &mut it.entity)
            .find(|e| e.entity_id == entity_id)
    }

    /// 源 `Entity::getEntityData()`（Entity.cpp:79-84 基类 NULL；Mob.cpp:1007-1012 返回 `&entityData`）：
    /// 仅 Player/Mob 拥有 `SynchedEntityData`；ItemEntity 等基类实体 → None。
    pub fn get_entity_data_mut(
        &mut self,
        entity_id: i32,
    ) -> Option<&mut crate::entity::synched::SynchedEntityData> {
        if let Some(p) = self
            .entities
            .iter_mut()
            .find(|p| p.mob.entity.entity_id == entity_id)
        {
            return Some(&mut p.mob.entity_data);
        }
        if let Some(m) = self
            .mobs
            .iter_mut()
            .find(|m| m.entity.entity_id == entity_id)
        {
            return Some(&mut m.entity_data);
        }
        None
    }

    /// 源 `Level::removeEntity(Entity* e)`（Level.cpp:1067-1072）：
    /// `e->remove(); if (e->isPlayer() && e->reallyRemoveIfPlayer) Util::remove(players, (Player*)e);`
    ///
    /// Rust：按 `entity_id` 依次在 players / mobs / item_entities 查找并置 `removed = true`；
    /// 玩家且 `really_remove_if_player` → 从 `entities`（players 列表）移除并同步移除区块实体段条目
    /// （源在下一 `tickEntities` 清理 chunk 实体段 Level.cpp:1367-1377；Rust 即时移除，差异同 PORT-NET-058）。
    /// 非玩家实体仅置 removed（列表清理待 tickEntities；源同）。返回是否找到。
    pub fn remove_entity(&mut self, entity_id: i32) -> bool {
        if let Some(i) = self
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == entity_id)
        {
            let e = &mut self.entities[i].mob.entity;
            e.removed = true;
            let really = e.really_remove_if_player;
            let (x, y, z) = (e.x, e.y, e.z);
            if really {
                self.entities.remove(i);
                self.order_remove(EntityKind::Player, entity_id);
                let key = ((x as i32) >> 4, (z as i32) >> 4);
                if let Some(chunk) = self.chunks.get_mut(&key) {
                    let yc = chunk.entities.y_block(y);
                    chunk.entities.remove_entity(entity_id, yc);
                }
            }
            return true;
        }
        if let Some(m) = self
            .mobs
            .iter_mut()
            .find(|m| m.entity.entity_id == entity_id)
        {
            m.entity.removed = true;
            return true;
        }
        if let Some(it) = self
            .item_entities
            .iter_mut()
            .find(|it| it.entity.entity_id == entity_id)
        {
            it.entity.removed = true;
            return true;
        }
        if let Some(t) = self
            .primed_tnts
            .iter_mut()
            .find(|t| t.entity.entity_id == entity_id)
        {
            t.entity.removed = true;
            return true;
        }
        if let Some(f) = self
            .falling_tiles
            .iter_mut()
            .find(|f| f.entity.entity_id == entity_id)
        {
            f.entity.removed = true;
            return true;
        }
        false
    }

    /// 源 Level::countInstanceOfType（:2159-2165）。
    pub fn count_instance_of_type(&self, type_id: i32) -> i32 {
        self.mobs
            .iter()
            .filter(|m| !m.entity.removed && m.entity.entity_type == type_id)
            .count() as i32
    }

    /// 源 Level::getMaterial(x, y, z)（:589-593）。
    pub fn get_material_at(&self, x: i32, y: i32, z: i32) -> crate::material::Material {
        match crate::tile_table::tile(self.get_tile(x, y, z) as u8) {
            Some(t) => t.material,
            None => crate::material::materials::AIR,
        }
    }

    /// 源 Level::isSolidBlockingTile（:1693-1698）：solidBlocking && isCubeShaped。
    pub fn is_solid_blocking_tile(&self, x: i32, y: i32, z: i32) -> bool {
        let id = self.get_tile(x, y, z) as u8;
        match crate::tile_table::tile(id) {
            Some(t) => t.material.is_solid_blocking() && crate::collision::is_cube_shaped(id),
            None => false,
        }
    }

    /// 源 Level::getTopSolidBlock（:1268-1291）。
    pub fn get_top_solid_block(&self, x: i32, z: i32) -> i32 {
        let mut y = LEVEL_HEIGHT - 1;
        while self.get_material_at(x, y, z).blocks_motion() && y > 0 {
            y -= 1;
        }
        while y > 0 {
            let id = self.get_tile(x, y, z) as u8;
            let material = self.get_material_at(x, y, z);
            if id == 0
                || !material.blocks_motion()
                || material == crate::material::materials::LEAVES
            {
                y -= 1;
            } else {
                return y + 1;
            }
        }
        -1
    }

    /// 掉落物 tick 与玩家拾取（源 Level::tickEntities + Player::tick 的 touch）。
    pub fn tick_item_entities(&mut self, random: &mut Random) {
        let mut items = std::mem::take(&mut self.item_entities);
        for it in items.iter_mut() {
            if it.entity.removed {
                continue;
            }
            it.tick(self, random);
        }
        // 源 Player::tick（Player.cpp:441-449）：getEntities(this, bb.grow(1,0,1)) 逐个 touch
        for player in self.entities.iter_mut() {
            if !player.mob.is_alive() {
                continue;
            }
            for it in items.iter_mut() {
                if it.entity.removed {
                    continue;
                }
                if crate::entity::item::can_pickup(&player.mob.entity.bb, &it.entity.bb)
                    && it.throw_time == 0
                    && !self.is_client_side
                {
                    let alive = player.mob.is_alive();
                    let inventory = &mut player.inventory;
                    it.player_touch(self.is_client_side, alive, |item| inventory.add(item));
                }
            }
        }
        items.retain(|it| !it.entity.removed);
        self.item_entities = items;
    }

    /// 源 `Level::explode(Entity* source, float x, float y, float z, float r)`（Level.cpp:1658-1660）
    /// 与 `explode(source, x, y, z, r, fire)`（:1663-1672）的世界侧 headless 等价：
    /// `!isClientSide` → `Explosion`（`source` / `fire`）→ `explode()` → `finalize_explosion()`，
    /// 返回 `toBlow`（`TilePosSet` 顺序 = `hashCode` 升序）供网络层广播 `ExplodePacket`。
    ///
    /// 差异登记：
    /// - 源方法内 `raknetInstance->send(packet)` 属网络层 → mc-net `ServerSideNetworkHandler::explode` 广播；
    /// - 源 `Entity* source` → `Option<ExplosionSource>`（PORT-NET-088）；
    /// - `Mth::random()` 与 `MobLevel` 副作用经参数注入（同 PORT-NET-088）；
    /// - 客户端侧返回 `None`（源 `!isClientSide` 守卫）。
    #[allow(clippy::too_many_arguments)]
    pub fn explode(
        &mut self,
        source: Option<ExplosionSource>,
        x: f32,
        y: f32,
        z: f32,
        r: f32,
        fire: bool,
        mob_level: &mut impl MobLevel,
        random: &mut Random,
    ) -> Option<Vec<Pos>> {
        if self.is_client_side {
            return None;
        }
        let mut explosion = Explosion::new(x, y, z, r);
        explosion.fire = fire;
        explosion.source = source;
        explosion.explode(self, mob_level, random);
        explosion.finalize_explosion(self, random);
        Some(explosion.to_blow.values().copied().collect())
    }

    /// 源 Tile::spawnResource / playerDestroy 的掉落物生成（Block drop）。
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_item(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        item_id: i32,
        count: i32,
        aux: i32,
        random: &mut Random,
    ) -> usize {
        let entity = crate::entity::Entity::new(&self.counter);
        let item = crate::item_instance::ItemInstance::new(item_id, count, aux);
        let spawned = crate::entity::item::ItemEntity::new_at(entity, x, y, z, item, random);
        self.add_item_entity(spawned)
    }

    /// 源 Level::getNearestPlayer(x, y, z, maxDist)（:167-181）。
    pub fn get_nearest_player(&self, x: f32, y: f32, z: f32, max_dist: f32) -> Option<usize> {
        let max_sqr = max_dist * max_dist;
        let mut best = -1.0f32;
        let mut result = None;
        for (i, p) in self.entities.iter().enumerate() {
            if p.mob.entity.removed {
                continue;
            }
            let dx = p.mob.entity.x - x;
            let dy = p.mob.entity.y - y;
            let dz = p.mob.entity.z - z;
            let dist = dx * dx + dy * dy + dz * dz;
            if (max_dist < 0.0 || dist < max_sqr) && (best < 0.0 || dist < best) {
                best = dist;
                result = Some(i);
            }
        }
        result
    }
}

/// 源 `Level::clip`（Level.cpp:849-954）在 `Level` 上的适配（PORT-NET-088）。
///
/// 差异登记：
/// - `tile_may_pick`：仅液体（8..=11）按 `liquid && data == 0`，其余 true（同 Tile.cpp:572-580）；
/// - `tile_aabb_at`：`tile_aabb_dynamic`（`solidOnly` 用，本项目 clip 调用恒 false）；
/// - `tile_clip_at`：楼梯走 `stair_clip`，其余用**局部满格**形状（数据相关形状如半砖/活板门/栅栏
///   在 clip 中按满格近似——与 PORT-WORLD-021 测试 harness 一致，差异登记）。
impl crate::collision::ClipLevel for Level {
    fn tile_may_pick(&self, id: u8, data: i32, liquid: bool) -> bool {
        if (8..=11).contains(&id) {
            return liquid && data == 0;
        }
        true
    }

    fn tile_aabb_at(&self, id: u8, data: i32, x: i32, y: i32, z: i32) -> Option<AABB> {
        crate::collision::tile_aabb_dynamic(id, data, self, x, y, z)
    }

    fn tile_clip_at(
        &self,
        id: u8,
        data: i32,
        x: i32,
        y: i32,
        z: i32,
        a: &Vec3,
        b: &Vec3,
    ) -> HitResult {
        if crate::collision::is_stairs(id) {
            return crate::collision::stair_clip(self, x, y, z, a, b);
        }
        let _ = data;
        let shape = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        crate::collision::tile_clip(&shape, x, y, z, a, b)
    }
}

/// 源 Level::getCubes 的碰撞查询。
impl crate::collision::CollisionLevel for Level {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        Level::get_tile(self, x, y, z) as u8
    }
    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_data(self, x, y, z)
    }
    fn has_chunk_at(&self, x: i32, y: i32, z: i32) -> bool {
        Level::has_chunk_at(self, x, y, z)
    }
}

/// 源 GameMode 的 Level 适配（破坏/放置方块）。
impl GameModeLevel for Level {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_tile(self, x, y, z)
    }
    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_data(self, x, y, z)
    }
    fn set_tile(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        Level::set_tile(self, x, y, z, tile)
    }
    fn tile_use(&mut self, _tile_id: i32, _x: i32, _y: i32, _z: i32) -> bool {
        false
    }
    fn tile_destroy(&mut self, _tile_id: i32, _x: i32, _y: i32, _z: i32, _data: i32) {}
    fn tile_item_use_on(
        &mut self,
        _tile_id: i32,
        item: &mut ItemRef,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
        _cx: f32,
        _cy: f32,
        _cz: f32,
    ) -> bool {
        if item.id <= 0 || item.count <= 0 {
            return false;
        }
        let (tx, ty, tz) = match face {
            0 => (x, y - 1, z),
            1 => (x, y + 1, z),
            2 => (x, y, z - 1),
            3 => (x, y, z + 1),
            4 => (x - 1, y, z),
            5 => (x + 1, y, z),
            _ => return false,
        };
        if Level::get_tile(self, tx, ty, tz) != 0 {
            return false;
        }
        if !Level::set_tile(self, tx, ty, tz, item.id) {
            return false;
        }
        item.count -= 1;
        true
    }
    fn tile_is_invisible_bedrock(&self, tile_id: i32) -> bool {
        tile_id == 95
    }
    fn tile_material_is_plant(&self, tile_id: i32) -> bool {
        tile_table::tile(tile_id as u8)
            .map(|t| t.material == crate::material::materials::PLANT)
            .unwrap_or(false)
    }
    fn tile_is_leaves(&self, tile_id: i32) -> bool {
        tile_id == 18
    }
}

/// 源 SurvivalMode::continueDestroyBlock（SurvivalMode.cpp:19-55）的累积逻辑。
/// 返回 true 表示本 tick 破坏了方块。
#[allow(clippy::too_many_arguments)]
pub fn survival_continue_destroy(
    level: &mut Level,
    game_mode: &GameMode,
    destroy_speed: f32,
    x: i32,
    y: i32,
    z: i32,
    face: i32,
) -> bool {
    if level.destroy_delay > 0 {
        level.destroy_delay -= 1;
        return false;
    }
    if level.destroy_pos == Some((x, y, z)) {
        let t = level.get_tile(x, y, z);
        if t == 0 {
            return false;
        }
        level.destroy_progress += destroy_speed;
        level.destroy_ticks += 1;
        if level.destroy_progress >= 1.0 {
            let changed = game_mode.destroy_block(level, x, y, z, face);
            level.destroy_progress = 0.0;
            level.destroy_ticks = 0;
            level.destroy_delay = 5;
            return changed;
        }
    } else {
        level.destroy_progress = 0.0;
        level.destroy_ticks = 0;
        level.destroy_pos = Some((x, y, z));
    }
    false
}

/// 源 SurvivalMode::stopDestroyBlock（:78-81）。
pub fn survival_stop_destroy(level: &mut Level) {
    level.destroy_progress = 0.0;
    level.destroy_delay = 0;
}

/// 源 Mob::canSee：线段无阻挡。
pub fn can_see(level: &Level, from: (f32, f32, f32), to: (f32, f32, f32)) -> bool {
    !clip_hit(level, from, to)
}

/// 源 `Level::getSeenPercent(center, bb)`（Level.cpp:1674-1691）：
/// 在实体 AABB 内按 `1 / ((max - min) * 2 + 1)` 步长采样，逐点 `clip(点, center)`，
/// 返回未被方块遮挡的采样比例（爆炸伤害的视线衰减）。
///
/// 差异登记：`Level::clip` 的三参重载（liquid=false / solidOnly=false）由
/// `collision::level_clip` 等价表达；数据相关的非楼梯形状按满格近似（同 PORT-WORLD-021 测试 harness）。
pub fn get_seen_percent(level: &Level, center: (f32, f32, f32), bb: &AABB) -> f32 {
    let xs = 1.0f32 / ((bb.x1 - bb.x0) * 2.0 + 1.0);
    let ys = 1.0f32 / ((bb.y1 - bb.y0) * 2.0 + 1.0);
    let zs = 1.0f32 / ((bb.z1 - bb.z0) * 2.0 + 1.0);
    let center_v = Vec3::new(center.0, center.1, center.2);
    let mut hits = 0i32;
    let mut count = 0i32;
    let mut xx = 0.0f32;
    while xx <= 1.0 {
        let mut yy = 0.0f32;
        while yy <= 1.0 {
            let mut zz = 0.0f32;
            while zz <= 1.0 {
                let from = Vec3::new(
                    bb.x0 + (bb.x1 - bb.x0) * xx,
                    bb.y0 + (bb.y1 - bb.y0) * yy,
                    bb.z0 + (bb.z1 - bb.z0) * zz,
                );
                if !crate::collision::level_clip(level, &from, &center_v, false, false).is_hit() {
                    hits += 1;
                }
                count += 1;
                zz += zs;
            }
            yy += ys;
        }
        xx += xs;
    }
    hits as f32 / count as f32
}

/// 源 Level::clip 的方块遮挡子集（线段是否穿过非空气方块）。
pub fn clip_hit(level: &Level, from: (f32, f32, f32), to: (f32, f32, f32)) -> bool {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let dz = to.2 - from.2;
    let steps = (dx.abs().max(dy.abs()).max(dz.abs()) * 8.0).ceil() as i32;
    if steps <= 0 {
        return false;
    }
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let x = mc_core::mth::floor(from.0 + dx * t);
        let y = mc_core::mth::floor(from.1 + dy * t);
        let z = mc_core::mth::floor(from.2 + dz * t);
        if level.get_tile(x, y, z) != 0 {
            return true;
        }
    }
    false
}

/// 供实体层使用的 Level 环境钩子。
pub struct LevelEntityLevel<'a> {
    pub level: &'a Level,
}

impl EntityLevel for LevelEntityLevel<'_> {
    fn check_in_water(&self, bb: &AABB) -> bool {
        crate::travel_support::check_in_water_impl(self.level, bb)
    }
    fn check_in_lava(&self, bb: &AABB) -> bool {
        crate::travel_support::check_in_lava_impl(self.level, bb)
    }
    fn hurt(&mut self, _damage: i32) {}
}

/// 世界坐标 → 区块局部（源 x & 15）。
pub fn local_x(x: i32) -> i32 {
    x & 15
}

/// 区块内方块下标（源 x << 11 | z << 7 | y）。
pub fn block_index(x: i32, y: i32, z: i32) -> usize {
    ((x << 11) | (z << 7) | y) as usize
}

/// 世界边界检查。
pub fn in_world_bounds(x: f32, z: f32) -> bool {
    x >= 0.0 && z >= 0.0 && x < LEVEL_WIDTH as f32 && z < LEVEL_DEPTH as f32
}

/// 区块数量（世界大小 / 16^2）。
pub fn world_chunk_count() -> usize {
    ((LEVEL_WIDTH / CHUNK_WIDTH) * (LEVEL_DEPTH / CHUNK_WIDTH)) as usize
}

impl Level {
    /// 源 LevelChunk::recalcHeightmap（LevelChunk.cpp:171-204）：高度图 + 自顶向下填天空光。
    pub fn recalc_heightmap_chunk(&mut self, cx: i32, cz: i32) {
        use crate::lighting::tile_light_block;
        let Some(chunk) = self.chunks.get_mut(&(cx, cz)) else {
            return;
        };
        let mut min = LEVEL_HEIGHT - 1;
        for x in 0..crate::data_layer::CHUNK_WIDTH {
            for z in 0..crate::data_layer::CHUNK_WIDTH {
                let p = (x << 11) | (z << 7);
                let mut y = LEVEL_HEIGHT - 1;
                while y > 0 && tile_light_block(chunk.data.blocks[(p + y - 1) as usize]) == 0 {
                    y -= 1;
                }
                chunk.heightmap[(z << 4 | x) as usize] = y as u8;
                if y < min {
                    min = y;
                }
                // 源 :182-193：从顶向下按 lightBlock 衰减填 skyLight
                let mut br = 15;
                let mut yy = LEVEL_HEIGHT - 1;
                loop {
                    br -= tile_light_block(chunk.data.blocks[(p + yy) as usize]);
                    if br > 0 {
                        chunk.data.sky_light.set_at(x, yy, z, br);
                    }
                    yy -= 1;
                    if yy <= 0 || br <= 0 {
                        break;
                    }
                }
            }
        }
        let _ = min;
    }

    /// 生成/修改区块后重建该区块的光照（heightmap + 天空光/方块光 BFS）。
    pub fn rebuild_chunk_light(&mut self, cx: i32, cz: i32) {
        self.recalc_heightmap_chunk(cx, cz);
        self.update_light(
            crate::lighting::LightLayer::Sky,
            cx * 16,
            0,
            cz * 16,
            cx * 16 + 15,
            LEVEL_HEIGHT - 1,
            cz * 16 + 15,
            false,
        );
        self.update_light(
            crate::lighting::LightLayer::Block,
            cx * 16,
            0,
            cz * 16,
            cx * 16 + 15,
            LEVEL_HEIGHT - 1,
            cz * 16 + 15,
            false,
        );
        while self.update_lights() {}
    }

    /// 源 Level::getBrightness(layer, x, y, z)（Level.cpp:812-821）。
    pub fn get_light_brightness(
        &self,
        layer: crate::lighting::LightLayer,
        x: i32,
        y: i32,
        z: i32,
    ) -> i32 {
        use crate::lighting::LightLayer;
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return match layer {
                LightLayer::Sky => 15,
                LightLayer::Block => 0,
            };
        }
        let Some(c) = self.chunks.get(&(x >> 4, z >> 4)) else {
            return 0;
        };
        let lx = x & 15;
        let lz = z & 15;
        match layer {
            LightLayer::Sky => c.data.sky_light.get_at(lx, y, lz) as i32,
            LightLayer::Block => c.data.block_light.get_at(lx, y, lz) as i32,
        }
    }

    /// 源 Level::setBrightness（Level.cpp:823-835）。
    pub fn set_light_brightness(
        &mut self,
        layer: crate::lighting::LightLayer,
        x: i32,
        y: i32,
        z: i32,
        v: i32,
    ) {
        use crate::lighting::LightLayer;
        if !(0..LEVEL_HEIGHT).contains(&y) {
            return;
        }
        let Some(c) = self.chunks.get_mut(&(x >> 4, z >> 4)) else {
            return;
        };
        let lx = x & 15;
        let lz = z & 15;
        match layer {
            LightLayer::Sky => c.data.sky_light.set_at(lx, y, lz, v),
            LightLayer::Block => c.data.block_light.set_at(lx, y, lz, v),
        }
    }

    /// 源 Level::isSkyLit（Level.cpp:763-776）。
    pub fn is_sky_lit_at(&self, x: i32, y: i32, z: i32) -> bool {
        if y < 0 {
            return false;
        }
        if y >= LEVEL_HEIGHT {
            return true;
        }
        let Some(c) = self.chunks.get(&(x >> 4, z >> 4)) else {
            return false;
        };
        y >= c.heightmap[(z & 15) as usize + ((x & 15) as usize) * 16] as i32
    }

    /// 源 Level::hasChunksAt(x, y, z, r)（Level.cpp:538-541）。
    pub fn has_chunks_at(&self, x: i32, y: i32, z: i32, r: i32) -> bool {
        self.has_chunks_at_box(x - r, y - r, z - r, x + r, y + r, z + r)
    }

    /// 源 Level::hasChunksAt(x0..z1)（Level.cpp:542-555）。
    pub fn has_chunks_at_box(&self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> bool {
        if y1 < 0 || y0 >= LEVEL_HEIGHT {
            return false;
        }
        let (x0, z0, x1, z1) = (x0 >> 4, z0 >> 4, x1 >> 4, z1 >> 4);
        for x in x0..=x1 {
            for z in z0..=z1 {
                if !self.has_chunk(x, z) {
                    return false;
                }
            }
        }
        true
    }

    /// 源 Level::getRawBrightness(x, y, z, propagate)（Level.cpp:729-761）。
    pub fn get_raw_brightness(&self, x: i32, y: i32, z: i32, propagate: bool) -> i32 {
        if propagate {
            let id = self.get_tile(x, y, z);
            if id == 44 || id == 60 {
                let br = self.get_raw_brightness(x, y + 1, z, false);
                let br1 = self.get_raw_brightness(x + 1, y, z, false);
                let br2 = self.get_raw_brightness(x - 1, y, z, false);
                let br3 = self.get_raw_brightness(x, y, z + 1, false);
                let br4 = self.get_raw_brightness(x, y, z - 1, false);
                return br.max(br1).max(br2).max(br3).max(br4);
            }
        }
        if y < 0 {
            return 0;
        }
        if y >= LEVEL_HEIGHT {
            return (15 - self.sky_darken).max(0);
        }
        let Some(c) = self.chunks.get(&(x >> 4, z >> 4)) else {
            return 0;
        };
        let lx = x & 15;
        let lz = z & 15;
        let mut light = c.data.sky_light.get_at(lx, y, lz) as i32;
        light -= self.sky_darken;
        let block = c.data.block_light.get_at(lx, y, lz) as i32;
        if block > light {
            light = block;
        }
        light
    }

    /// 源 Level::getBrightness(x, y, z)（Level.cpp:837-839）：亮度斜坡。
    pub fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        let raw = self.get_raw_brightness(x, y, z, true).clamp(0, 15) as usize;
        crate::lighting::brightness_ramp(raw)
    }

    /// 源 Level::updateLightIfOtherThan（Level.cpp:795-810）。
    pub fn update_light_if_other_than(
        &mut self,
        layer: crate::lighting::LightLayer,
        x: i32,
        y: i32,
        z: i32,
        expected: i32,
    ) {
        if !self.has_chunk_at(x, y, z) {
            return;
        }
        let mut expected = expected;
        match layer {
            crate::lighting::LightLayer::Sky => {
                if self.is_sky_lit_at(x, y, z) {
                    expected = 15;
                }
            }
            crate::lighting::LightLayer::Block => {
                let emit = crate::lighting::tile_light_emission(self.get_tile(x, y, z) as u8);
                if emit > expected {
                    expected = emit;
                }
            }
        }
        if self.get_light_brightness(layer, x, y, z) != expected {
            self.update_light(layer, x, y, z, x, y, z, true);
        }
    }

    /// 源 Level::updateLight(layer, x0..z1, join)（Level.cpp:1829-1868）。
    #[allow(clippy::too_many_arguments)]
    pub fn update_light(
        &mut self,
        layer: crate::lighting::LightLayer,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        join: bool,
    ) {
        if !self.lights_enabled {
            return;
        }
        self.max_loop += 1;
        if self.max_loop == 50 {
            self.max_loop -= 1;
            return;
        }
        let xm = (x1 + x0) / 2;
        let zm = (z1 + z0) / 2;
        if !self.has_chunk_at(xm, LEVEL_HEIGHT / 2, zm) {
            self.max_loop -= 1;
            return;
        }
        if self
            .chunks
            .get(&(xm >> 4, zm >> 4))
            .map(|c| c.data.blocks.iter().all(|&b| b == 0))
            .unwrap_or(true)
        {
            self.max_loop -= 1;
            return;
        }
        let count = self.light_updates.len();
        if join {
            let mut to_check = 5;
            if to_check > count {
                to_check = count;
            }
            for i in 0..to_check {
                let idx = count - i - 1;
                if self.light_updates[idx].layer == layer
                    && self.light_updates[idx].expand_to_contain(x0, y0, z0, x1, y1, z1)
                {
                    self.max_loop -= 1;
                    return;
                }
            }
        }
        self.light_updates.push(crate::lighting::LightUpdate::new(
            layer, x0, y0, z0, x1, y1, z1,
        ));
        let max = 1_000_000;
        if self.light_updates.len() > max {
            self.light_updates.clear();
        }
        self.max_loop -= 1;
    }

    /// 源 Level::updateLights（Level.cpp:1789-1817）：每次最多处理 500 个。
    pub fn update_lights(&mut self) -> bool {
        if self.max_recurse >= 50 {
            return false;
        }
        self.max_recurse += 1;
        let mut max = 500;
        while let Some(l) = self.light_updates.pop() {
            max -= 1;
            if max <= 0 {
                self.max_recurse -= 1;
                return true;
            }
            crate::lighting::apply_light_update(self, &l);
        }
        self.max_recurse -= 1;
        false
    }
}

impl Level {
    /// 源 LevelChunk::lightGaps / lightGap（LevelChunk.cpp:319-327, 356-366）：
    /// 比较本列与四邻列高度，排队高度差区间的天空光更新。
    pub fn queue_light_gaps(&mut self, cx: i32, cz: i32) {
        use crate::lighting::LightLayer;
        let xo = cx * 16;
        let zo = cz * 16;
        for x in 0..16 {
            for z in 0..16 {
                let wx = xo + x;
                let wz = zo + z;
                let height = self.column_height(wx, wz);
                for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = wx + dx;
                    let nz = wz + dz;
                    let nh = self.column_height(nx, nz);
                    if nh > height {
                        self.update_light(LightLayer::Sky, nx, height, nz, nx, nh, nz, true);
                    } else if nh < height {
                        self.update_light(LightLayer::Sky, nx, nh, nz, nx, height, nz, true);
                    }
                }
            }
        }
    }

    /// 区块是否含发光方块（决定是否需要方块光 BFS 种子）。
    pub fn chunk_has_light_source(&self, cx: i32, cz: i32) -> bool {
        match self.chunks.get(&(cx, cz)) {
            Some(c) => c
                .data
                .blocks
                .iter()
                .any(|&b| crate::lighting::tile_light_emission(b) > 0),
            None => false,
        }
    }
}

/// 源 `Level::getHeightmap`（LevelChunk 的高度图：最高遮挡光方块）。
pub fn heightmap(level: &Level, x: i32, z: i32) -> i32 {
    match level.chunks.get(&(x >> 4, z >> 4)) {
        Some(c) => c.heightmap[((z & 15) as usize) + ((x & 15) as usize) * 16] as i32,
        None => 0,
    }
}

/// 源 `Level::canSeeSky`：y >= 高度图。
pub fn can_see_sky(level: &Level, x: i32, y: i32, z: i32) -> bool {
    if y < 0 {
        return false;
    }
    if y >= LEVEL_HEIGHT {
        return true;
    }
    y >= heightmap(level, x, z)
}

/// 源 `Level::getRawBrightness` 的 headless 近似：天空光按高度图、无方块光传播
/// （光照 BFS 属后续卡，差异登记 D-8）。
pub fn raw_brightness(level: &Level, x: i32, y: i32, z: i32) -> i32 {
    level.get_raw_brightness(x, y, z, true)
}

/// 源 `Level::isGeneratingTerrain`（装饰阶段使用；Feature 的 HeavyTile::instaFall 未移植）。
pub fn tile_material(level: &Level, x: i32, y: i32, z: i32) -> crate::material::Material {
    match tile_table::tile(level.get_tile(x, y, z) as u8) {
        Some(t) => t.material,
        None => crate::material::materials::AIR,
    }
}

/// Feature 装饰所需的 `BlockWorld` 适配。
impl crate::feature::BlockWorld for Level {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        Level::get_tile(self, x, y, z) as u8
    }

    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool {
        Level::set_tile(self, x, y, z, tile as i32)
    }

    fn set_tile_and_data_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8, data: i32) -> bool {
        Level::set_tile_and_data(self, x, y, z, tile as i32, data)
    }

    fn get_material(&self, x: i32, y: i32, z: i32) -> crate::material::Material {
        tile_material(self, x, y, z)
    }

    fn get_raw_brightness(&self, x: i32, y: i32, z: i32) -> i32 {
        raw_brightness(self, x, y, z)
    }

    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        can_see_sky(self, x, y, z)
    }
}

// ===== TileEntity tick 所需的 Level 交互钩子（PORT-NET-115 · 4b-3c-4） =====

impl crate::tile_entity::FurnaceLevel for Level {
    fn is_client_side(&self) -> bool {
        self.is_client_side
    }

    /// 源 `FurnaceTile::setLit(bool lit, Level*, x, y, z)`（FurnaceTile.cpp:91-109）：
    /// `noDrop = true; setTile(lit ? 62 : 61); noDrop = false; setData(data); te->clearRemoved + setTileEntity(te)`。
    ///
    /// 差异：源 `noDrop` 为静态（跨 Level）；Rust 以 `Level.furnace_no_drop` 字段承载。源在 `setTile` 前
    /// `te = getTileEntity(x,y,z)` 并于末尾恢复；`tick_tile_entities` 期间 TE 已从 map 取出（防 `&mut self` 冲突）
    /// → 此处 `saved` 为 None（`setTile` 的 onPlace 会先建默认 TE），tick 结束时由 `tick_tile_entities`
    /// 回写更新后的原 TE（终态等价源恢复 `te`）。
    fn set_lit(&mut self, lit: bool, x: i32, y: i32, z: i32) {
        let data = self.get_data(x, y, z);
        let saved = self.get_tile_entity(x, y, z).cloned();
        self.furnace_no_drop = true;
        self.set_tile(x, y, z, if lit { 62 } else { 61 });
        self.furnace_no_drop = false;
        self.set_data(x, y, z, data);
        if let Some(mut te) = saved {
            te.clear_removed();
            self.set_tile_entity(x, y, z, te);
        }
    }

    /// 源 `TileEntity::setChanged()`（TileEntity.cpp:124-130）：`data = level->getData; level->tileEntityChanged(...)`。
    /// `tileEntityChanged` 只通知 LevelListener（ServerSideNetworkHandler 未覆写）→ 无服务端可观测效果。
    fn on_changed(&mut self) {}
}

impl ChestLevel for Level {
    /// 源 `ChestLevel::isChestAt`：`level->getTile(x,y,z) == Tile::chest->id(54)`。
    fn is_chest_at(&self, x: i32, y: i32, z: i32) -> bool {
        self.get_tile(x, y, z) == 54
    }

    /// 源 `level->getTileEntity(x,y,z)` 邻位箱子指针（大箱子 n/e/w/s 合并）：Rust 返回该处是否为 Chest TE。
    fn chest_at(&self, x: i32, y: i32, z: i32) -> Option<()> {
        self.get_tile_entity(x, y, z)
            .filter(|te| matches!(te, StoredTileEntity::Chest(_)))
            .map(|_| ())
    }

    /// 源 `level->tileEvent(x, y, z, ChestTile::EVENT_SET_OPEN_COUNT(=1), openCount)`
    /// （ChestTileEntity.cpp:173-176）→ ServerSideNetworkHandler::tileEvent → TileEventPacket 广播；
    /// Rust 记录到 `pending_tile_events`，由 `ServerLevel::tick` 广播并清空。
    fn tile_event_open_count(&mut self, x: i32, y: i32, z: i32, count: i32) {
        self.pending_tile_events.push((x, y, z, 1, count));
        // 源 `Level::tileEvent` 末尾监听者循环（Level.cpp:978-980；PORT-NET-139）
        self.tile_event(x, y, z, 1, count);
    }

    /// 服务端 LevelListener::playSound 默认空（ServerSideNetworkHandler 未覆写）→ no-op。
    fn play_sound(&mut self, _name: &str) {}
}

#[cfg(test)]
mod animate_tick_tests {
    use super::*;
    use crate::level_listener::LevelListener;
    use std::sync::{Arc, Mutex};

    type ParticleLog = Arc<Mutex<Vec<(String, f32, f32, f32)>>>;

    struct Rec(ParticleLog);

    impl LevelListener for Rec {
        #[allow(clippy::too_many_arguments)]
        fn add_particle(
            &mut self,
            name: &str,
            x: f32,
            y: f32,
            z: f32,
            _xa: f32,
            _ya: f32,
            _za: f32,
            _data: i32,
        ) {
            self.0.lock().unwrap().push((name.to_string(), x, y, z));
        }
    }

    fn with_rec() -> (Level, ParticleLog) {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let log = Arc::new(Mutex::new(Vec::new()));
        level.add_listener(Box::new(Rec(log.clone())));
        (level, log)
    }

    fn take(log: &ParticleLog) -> Vec<(String, f32, f32, f32)> {
        std::mem::take(&mut *log.lock().unwrap())
    }

    #[test]
    fn torch_animate_tick_emits_smoke_and_flame_by_direction() {
        let (mut level, log) = with_rec();
        assert!(level.set_tile_and_data(4, 64, 4, 50, 1));
        let _ = take(&log);
        let mut r = Random::new(0);
        level.animate_tile(4, 64, 4, 50, &mut r);
        let exp = (4.5f32 - 0.27, 64.7f32 + 0.22, 4.5f32);
        assert_eq!(
            take(&log),
            vec![
                ("smoke".to_string(), exp.0, exp.1, exp.2),
                ("flame".to_string(), exp.0, exp.1, exp.2),
            ]
        );
        // data=5（默认分支）：x,y,z 中心
        assert!(level.set_data(4, 64, 4, 5));
        let _ = take(&log);
        level.animate_tile(4, 64, 4, 50, &mut r);
        assert_eq!(
            take(&log),
            vec![
                ("smoke".to_string(), 4.5, 64.7, 4.5),
                ("flame".to_string(), 4.5, 64.7, 4.5),
            ]
        );
    }

    #[test]
    fn furnace_animate_tick_uses_animate_random_and_skips_unlit() {
        let (mut level, log) = with_rec();
        assert!(level.set_data(4, 64, 4, 4));
        let _ = take(&log);
        // 未点亮（61）/普通熔炉方向不匹配：无粒子且不消耗 random
        let mut r0 = Random::new(7);
        let mut r0c = Random::new(7);
        level.animate_tile(4, 64, 4, 61, &mut r0);
        assert!(take(&log).is_empty());
        assert_eq!(r0.next_int(), r0c.next_int());
        // 点亮（62）：fy = y + nextFloat()*6/16；ss = nextFloat()*0.6-0.3（dir=4 → x-r, z+ss）
        let mut r = Random::new(7);
        let mut expect = Random::new(7);
        let fy = 64.0f32 + expect.next_float() * 6.0 / 16.0;
        let ss = expect.next_float() * 0.6 - 0.3;
        level.animate_tile(4, 64, 4, 62, &mut r);
        assert_eq!(
            take(&log),
            vec![
                ("smoke".to_string(), 4.5 - 0.52, fy, 4.5 + ss),
                ("flame".to_string(), 4.5 - 0.52, fy, 4.5 + ss),
            ]
        );
    }

    #[test]
    fn lava_animate_tick_requires_air_above_and_1_in_100_roll() {
        let (mut level, log) = with_rec();
        let mut triggered = false;
        for seed in 0..300 {
            let mut r = Random::new(seed);
            let mut probe = Random::new(seed);
            level.animate_tile(4, 64, 4, 10, &mut r);
            let got = take(&log);
            if probe.next_int_bounded(100) == 0 {
                triggered = true;
                assert_eq!(got.len(), 1);
                assert_eq!(got[0].0, "lava");
                assert_eq!((got[0].2), 65.0, "y + yy1(默认 1.0)");
            } else {
                assert!(got.is_empty());
            }
        }
        assert!(triggered, "1/100 概率在 300 个种子内应命中");
        // 上方为实体方块（石头）→ 无粒子（不消耗 nextInt(100)）
        assert!(level.set_tile(4, 65, 4, 1));
        let _ = take(&log);
        let mut r = Random::new(0);
        level.animate_tile(4, 64, 4, 10, &mut r);
        assert!(take(&log).is_empty());
    }

    #[test]
    fn glowing_obsidian_and_lit_redstone_ore_poof_reddust_using_level_random() {
        let (mut level, log) = with_rec();
        level.random = Random::new(5);
        // 246 glowing obsidian：y=64 时 i=0,2,3,4,5 越界 → 5 个 reddust（i=1 为 yy=y-r 不满足 yy<0）
        level.animate_tile(4, 64, 4, 246, &mut Random::new(0));
        let got = take(&log);
        assert_eq!(got.len(), 5, "源边界条件（yy<0 而非 yy<y）");
        assert!(got.iter().all(|p| p.0 == "reddust"));
        // 74 lit redstone ore 同理；49/73 非发光 → 无粒子
        level.animate_tile(4, 64, 4, 74, &mut Random::new(0));
        assert_eq!(take(&log).len(), 5);
        level.animate_tile(4, 64, 4, 49, &mut Random::new(0));
        level.animate_tile(4, 64, 4, 73, &mut Random::new(0));
        assert!(take(&log).is_empty());
    }

    #[test]
    fn animate_tick_scans_100_random_positions_and_dispatches_tiles() {
        let (mut level, log) = with_rec();
        // 填满区块 0..16 × y48..80 火把（覆盖采样范围 [-7,23] 在区块内的部分），确保命中
        for x in 0..16 {
            for z in 0..16 {
                for y in 48..81 {
                    level.set_tile_no_update(x, y, z, 50);
                }
            }
        }
        let _ = take(&log);
        level.random = Random::new(123);
        level.animate_tick_seeded(8, 64, 8, 123);
        let got = take(&log);
        assert!(!got.is_empty());
        assert_eq!(got.len() % 2, 0, "每命中一个火把输出 smoke+flame");
        assert!(got.iter().any(|p| p.0 == "smoke"));
        assert!(got.iter().any(|p| p.0 == "flame"));
    }
}
