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
use crate::entity::mob::player::Player;
use crate::entity::{EntityIdCounter, EntityLevel};
use crate::game_mode::{GameMode, GameModeLevel, ItemRef};
use crate::phys::aabb::AABB;
use crate::storage::entities_dat::ChunkEntities;
use crate::tile_table;
use crate::travel_support::WorldEntityLevel;
use mc_core::random::Random;
use std::collections::BTreeMap;

/// 源 LevelConstants：世界宽度/深度（256x256 方块 = 16x16 区块）。
pub const LEVEL_WIDTH: i32 = 256;
pub const LEVEL_DEPTH: i32 = 256;
/// 源 Level::TICKS_PER_DAY（Level.h:74）= TicksPerSecond * 60 * 16 = 19200。
pub const TICKS_PER_DAY: i64 = 20 * 60 * 16;
/// 源 Level::MIDDLE_OF_NIGHT_TIME（Level.h:75）。
pub const MIDDLE_OF_NIGHT_TIME: i64 = 12000;
/// 源 Level 的默认昼夜推进量（非 nightMode 分支每次 +1，:220-224）。
pub const TIME_STEP: i64 = 1;

/// 一个已加载区块（方块 + 元数据 + 实体段）。
pub struct LoadedChunk {
    pub data: ChunkData,
    pub entities: ChunkEntities,
    pub unsaved: bool,
}

impl LoadedChunk {
    pub fn new(cx: i32, cz: i32) -> Self {
        LoadedChunk {
            data: ChunkData::new(),
            entities: ChunkEntities::new(cx, cz),
            unsaved: false,
        }
    }
}

/// 源 Level 的 headless 子集（客户端与服务端共用）。
pub struct Level {
    pub chunks: BTreeMap<(i32, i32), LoadedChunk>,
    pub entities: Vec<Player>,
    /// 源 levelData.getTime()。
    pub time: i64,
    /// 源 skyDarken（0..11）。
    pub sky_darken: i32,
    pub is_client_side: bool,
    pub counter: EntityIdCounter,
    pub difficulty_peaceful: bool,
    pub spawn_mobs: bool,
    /// 破坏进度（源 GameMode::destroyProgress，SurvivalMode 累积）。
    pub destroy_progress: f32,
    pub destroy_ticks: i32,
    pub destroy_delay: i32,
    pub destroy_pos: Option<(i32, i32, i32)>,
}

impl Default for Level {
    fn default() -> Self {
        Self::new()
    }
}

impl Level {
    pub fn new() -> Self {
        Level {
            chunks: BTreeMap::new(),
            entities: Vec::new(),
            time: 0,
            sky_darken: 0,
            is_client_side: false,
            counter: EntityIdCounter::new(),
            difficulty_peaceful: false,
            spawn_mobs: true,
            destroy_progress: 0.0,
            destroy_ticks: 0,
            destroy_delay: 0,
            destroy_pos: None,
        }
    }

    /// 区块是否存在（源 Level::hasChunk）。
    pub fn has_chunk(&self, cx: i32, cz: i32) -> bool {
        self.chunks.contains_key(&(cx, cz))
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
        true
    }

    /// 源 Level::setTile（:643-650）：setTileNoUpdate + tileUpdated。
    pub fn set_tile(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        self.set_tile_no_update(x, y, z, tile)
    }

    /// 源 Level::setTileAndData。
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
        c.data.blocks[slot] = new;
        c.data.data.set_at(lx, y, lz, data);
        c.unsaved = true;
        true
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

    /// 源 Level::updateSkyDarken / updateSkyBrightness（Level.cpp:1872-1879, 2200-2206）。
    pub fn update_sky_darken(&mut self) {
        self.sky_darken = self.get_sky_darken(1.0);
    }

    /// 源 Level::tick（:184-232）的 headless 子集：时间推进 + skyDarken。
    pub fn tick(&mut self) {
        self.time += TIME_STEP;
        self.update_sky_darken();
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
        let chunk = self.ensure_chunk(key.0, key.1);
        chunk.entities.add_entity(id, x, y, z);
        idx
    }

    /// 源 Level::tickEntities（:1330-1380）的 headless 子集：逐实体 tick，跳过 removed。
    pub fn tick_entities(&mut self, random: &mut Random) {
        for player in self.entities.iter_mut() {
            if player.mob.entity.removed {
                continue;
            }
            // 源 Level::tick(e) → Entity::tick → baseTick：tickCount 由 baseTick 递增
            player
                .mob
                .entity
                .base_tick(&mut WorldEntityLevel::default());
            let _ = random;
        }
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

/// 源 `Level::getHeightmap`（LevelChunk 的高度图：最高遮挡光方块）。
pub fn heightmap(level: &Level, x: i32, z: i32) -> i32 {
    for y in (0..LEVEL_HEIGHT).rev() {
        let id = level.get_tile(x, y, z);
        if id != 0 {
            let blocks = tile_table::tile(id as u8)
                .map(|t| t.light_block != 0 || t.light_block == -1)
                .unwrap_or(false);
            if blocks {
                return y + 1;
            }
        }
    }
    0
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
    if y < 0 {
        return 0;
    }
    if y >= LEVEL_HEIGHT {
        return (15 - level.sky_darken).max(0);
    }
    if can_see_sky(level, x, y, z) {
        (15 - level.sky_darken).max(0)
    } else {
        0
    }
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
