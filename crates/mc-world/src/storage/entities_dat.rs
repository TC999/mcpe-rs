//! LevelChunk 的 Entities / TileEntities 段与 entities.dat 存档闭环（PORT-WORLD-043）。
//!
//! 源：
//! - world/level/chunk/LevelChunk.cpp:405-437（addEntity/removeEntity 的 y 分段）、
//!   :469-543（getEntities 的 AABB 扫描 + countEntities）、
//!   :578-627（tileEntities 的 has/add/set/remove）；
//! - world/level/storage/ExternalFileLevelStorage.cpp:455-595（saveEntities/loadEntities，
//!   文件头 "ENT\0" + version + numBytes + NBT Compound{Entities, TileEntities}）；
//! - world/level/tile/entity/TileEntity.cpp:18-110（工厂 + loadStatic）。

use crate::phys::aabb::AABB;
use crate::tile_entity::chest::ChestTileEntity;
use crate::tile_entity::nether_reactor::NetherReactorTileEntity;
use crate::tile_entity::sign::SignTileEntity;
use crate::tile_entity::{tile_entity_type, FurnaceTileEntity, TileEntityBase};
use mc_core::nbt::Tag;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};

/// 源 EntityBlocksArraySize（LevelChunk.h:137）= 128/16。
pub const ENTITY_BLOCKS_ARRAY_SIZE: usize = 8;
/// 源 entities.dat 文件名（ExternalFileLevelStorage.cpp:503）。
pub const ENTITIES_DAT_NAME: &str = "entities.dat";
/// 源文件头（:506）："ENT\0"。
pub const ENTITIES_HEADER: [u8; 4] = *b"ENT\0";
/// 源 version（:505）= 1。
pub const ENTITIES_VERSION: i32 = 1;

/// 源 EntityFactory::loadEntity（EntityFactory.cpp:26-57）的 id 分派结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityIdKind {
    /// id < 64 → MobFactory::CreateMob。
    Mob,
    /// id >= 64 → EntityFactory::CreateEntity（ItemEntity/FallingTile/Tnt/Arrow/Egg/Snowball/Painting）。
    Object,
    /// id < 0 → 源仅报错，返回 NULL。
    Negative,
}

/// 源 loadEntity 的分支判定（EntityFactory.cpp:34-40）。
pub fn classify_entity_id(id: i32) -> EntityIdKind {
    if id < 0 {
        EntityIdKind::Negative
    } else if id < 64 {
        EntityIdKind::Mob
    } else {
        EntityIdKind::Object
    }
}

/// 源 MobFactory::CreateMob 支持的 mob 类型（MobFactory.h:14-48）。
pub fn mob_type_supported(mob_type: i32) -> bool {
    use crate::entity::mob::kinds::mob_types;
    matches!(
        mob_type,
        mob_types::CHICKEN
            | mob_types::COW
            | mob_types::PIG
            | mob_types::SHEEP
            | mob_types::CREEPER
            | mob_types::ZOMBIE
            | mob_types::SKELETON
            | mob_types::SPIDER
            | mob_types::PIG_ZOMBIE
    )
}

/// 源 EntityFactory::CreateEntity 支持的对象实体类型（EntityFactory.cpp:12-24）。
pub fn object_type_supported(object_type: i32) -> bool {
    matches!(object_type, 64 | 65 | 66 | 80 | 81 | 82 | 83)
}

/// 存档中的 TileEntity（源多态 TEMap 值的等价表示）。
#[derive(Debug, Clone)]
pub enum StoredTileEntity {
    Furnace(Box<FurnaceTileEntity>),
    Chest(Box<ChestTileEntity>),
    Sign(Box<SignTileEntity>),
    NetherReactor(Box<NetherReactorTileEntity>),
}

impl StoredTileEntity {
    /// 源 TileEntity::getType（各子类构造传入）。
    pub fn type_id(&self) -> i32 {
        match self {
            StoredTileEntity::Furnace(_) => tile_entity_type::FURNACE,
            StoredTileEntity::Chest(_) => tile_entity_type::CHEST,
            StoredTileEntity::Sign(_) => tile_entity_type::SIGN,
            StoredTileEntity::NetherReactor(_) => tile_entity_type::NETHER_REACTOR,
        }
    }

    /// 源 TileEntity 的绝对坐标（x/y/z）。
    pub fn pos(&self) -> (i32, i32, i32) {
        match self {
            StoredTileEntity::Furnace(t) => (t.base.x, t.base.y, t.base.z),
            StoredTileEntity::Chest(t) => (t.base.x, t.base.y, t.base.z),
            StoredTileEntity::Sign(t) => (t.base.x, t.base.y, t.base.z),
            StoredTileEntity::NetherReactor(t) => (t.base.x, t.base.y, t.base.z),
        }
    }

    /// 源 `TileEntity` 基座字段访问（PORT-NET-084 运行时 TE API）。
    pub fn base(&self) -> &TileEntityBase {
        match self {
            StoredTileEntity::Furnace(t) => &t.base,
            StoredTileEntity::Chest(t) => &t.base,
            StoredTileEntity::Sign(t) => &t.base,
            StoredTileEntity::NetherReactor(t) => &t.base,
        }
    }

    /// 源 `TileEntity` 基座字段可变访问（PORT-NET-084）。
    pub fn base_mut(&mut self) -> &mut TileEntityBase {
        match self {
            StoredTileEntity::Furnace(t) => &mut t.base,
            StoredTileEntity::Chest(t) => &mut t.base,
            StoredTileEntity::Sign(t) => &mut t.base,
            StoredTileEntity::NetherReactor(t) => &mut t.base,
        }
    }

    /// 源 `TileEntity::isRemoved()`。
    pub fn is_removed(&self) -> bool {
        self.base().removed
    }

    /// 源 `TileEntity::clearRemoved()`（LevelChunk::setTileEntity :608）。
    pub fn clear_removed(&mut self) {
        self.base_mut().removed = false;
    }

    /// 源 `TileEntity::setLevelAndPos` 的坐标部分（LevelChunk::setTileEntity :600）。
    pub fn set_pos(&mut self, x: i32, y: i32, z: i32) {
        let base = self.base_mut();
        base.x = x;
        base.y = y;
        base.z = z;
    }

    /// 源 shouldSave（各子类覆写）。
    pub fn should_save(&self) -> bool {
        match self {
            StoredTileEntity::Furnace(t) => t.should_save(),
            StoredTileEntity::Chest(t) => t.should_save(),
            StoredTileEntity::Sign(t) => t.should_save(),
            StoredTileEntity::NetherReactor(t) => t.should_save(),
        }
    }

    /// 源 TileEntity::save(tag) 多态分发；false = 类型无 id 映射（源 :79-83）。
    pub fn save(&self) -> Option<BTreeMap<String, Tag>> {
        let mut tag: BTreeMap<String, Tag> = BTreeMap::new();
        let ok = match self {
            StoredTileEntity::Furnace(t) => t.save(&mut tag),
            StoredTileEntity::Chest(t) => t.save(&mut tag),
            StoredTileEntity::Sign(t) => t.save(&mut tag),
            StoredTileEntity::NetherReactor(t) => t.save(&mut tag),
        };
        if ok {
            Some(tag)
        } else {
            None
        }
    }

    /// 源 TileEntity::loadStatic（TileEntity.cpp:91-110）：按 "id" 字符串建实例再 load。
    /// 未知 id 或创建失败 → None（源返回 NULL）。
    pub fn load_static(tag: &BTreeMap<String, Tag>) -> Option<StoredTileEntity> {
        let Some(Tag::String(id)) = tag.get("id") else {
            return None;
        };
        Some(match id.as_str() {
            "Furnace" => {
                let mut t = FurnaceTileEntity::new();
                t.load(tag);
                StoredTileEntity::Furnace(Box::new(t))
            }
            "Chest" => {
                let mut t = ChestTileEntity::new();
                t.load(tag);
                StoredTileEntity::Chest(Box::new(t))
            }
            "Sign" => {
                let mut t = SignTileEntity::new();
                t.load(tag);
                StoredTileEntity::Sign(Box::new(t))
            }
            "NetherReactor" => {
                let mut t = NetherReactorTileEntity::new();
                t.load(tag);
                StoredTileEntity::NetherReactor(Box::new(t))
            }
            _ => return None,
        })
    }
}

/// 源 LevelChunk 的 entityBlocks + tileEntities（按单区块持有）。
#[derive(Debug, Clone, Default)]
pub struct ChunkEntities {
    pub chunk_x: i32,
    pub chunk_z: i32,
    /// 源 entityBlocks[8]：存 entityId（源存 Entity*，差异登记：以 id 表达）。
    pub entity_blocks: [Vec<i32>; ENTITY_BLOCKS_ARRAY_SIZE],
    /// 源 tileEntities：键 = (局部 x, y, 局部 z)。
    pub tile_entities: BTreeMap<(i32, i32, i32), StoredTileEntity>,
}

impl ChunkEntities {
    /// 源构造（LevelChunk.cpp:16-24）。
    pub fn new(chunk_x: i32, chunk_z: i32) -> Self {
        ChunkEntities {
            chunk_x,
            chunk_z,
            entity_blocks: Default::default(),
            tile_entities: BTreeMap::new(),
        }
    }

    /// 源 addEntity（:405-423）：按 y/16 分段，yc 钳 [0, 7]。
    pub fn add_entity(&mut self, entity_id: i32, x: f32, y: f32, z: f32) -> usize {
        let yc = self.y_block(y);
        let _ = (x, z); // 源在此仅做越界日志（:409-414）
        self.entity_blocks[yc].push(entity_id);
        yc
    }

    /// 源 addEntity 的 yc 计算（:415-417）。
    pub fn y_block(&self, y: f32) -> usize {
        let mut yc = mc_core::mth::floor(y / 16.0);
        if yc < 0 {
            yc = 0;
        }
        if yc as usize >= ENTITY_BLOCKS_ARRAY_SIZE {
            yc = ENTITY_BLOCKS_ARRAY_SIZE as i32 - 1;
        }
        yc as usize
    }

    /// 源 removeEntity(e, yc)（:430-437）：只移除首个匹配。
    pub fn remove_entity(&mut self, entity_id: i32, yc: usize) -> bool {
        let yc = yc.min(ENTITY_BLOCKS_ARRAY_SIZE - 1);
        if let Some(pos) = self.entity_blocks[yc].iter().position(|&e| e == entity_id) {
            self.entity_blocks[yc].remove(pos);
            return true;
        }
        false
    }

    /// 源 countEntities（:536-543）。
    pub fn count_entities(&self) -> usize {
        self.entity_blocks.iter().map(|b| b.len()).sum()
    }

    /// 源 getEntities(except, bb)（:469-484）：yc 范围 = floor((bb.y0-2)/16)..=floor((bb.y1+2)/16)，
    /// 钳 [0, 7]；命中条件 = 非 except 且 AABB 相交（相交判定由调用方以实体 AABB 完成）。
    pub fn get_entities_in_range(&self, bb_y0: f32, bb_y1: f32) -> Vec<i32> {
        let mut yc0 = mc_core::mth::floor((bb_y0 - 2.0) / 16.0);
        let mut yc1 = mc_core::mth::floor((bb_y1 + 2.0) / 16.0);
        if yc0 < 0 {
            yc0 = 0;
        }
        if yc1 as usize >= ENTITY_BLOCKS_ARRAY_SIZE {
            yc1 = ENTITY_BLOCKS_ARRAY_SIZE as i32 - 1;
        }
        let mut out = Vec::new();
        for yc in yc0..=yc1 {
            out.extend(self.entity_blocks[yc as usize].iter().copied());
        }
        out
    }

    /// 源 getEntities 的 AABB 过滤（:480-483），entities 提供 id → AABB。
    pub fn get_entities(
        &self,
        except_id: Option<i32>,
        bb: &AABB,
        aabb_of: &dyn Fn(i32) -> Option<AABB>,
    ) -> Vec<i32> {
        let mut out = Vec::new();
        for id in self.get_entities_in_range(bb.y0, bb.y1) {
            if Some(id) == except_id {
                continue;
            }
            if let Some(e_bb) = aabb_of(id) {
                if e_bb.intersects(bb) {
                    out.push(id);
                }
            }
        }
        out
    }

    /// 源 hasTileEntityAt(x, y, z)（:578-581）：坐标为**局部**。
    pub fn has_tile_entity_at(&self, local_x: i32, y: i32, local_z: i32) -> bool {
        self.tile_entities.contains_key(&(local_x, y, local_z))
    }

    /// 源 hasTileEntityAt(TileEntity*)（:582-585）：te 坐标为绝对，取 x&15 / z&15。
    pub fn has_tile_entity(&self, te: &StoredTileEntity) -> bool {
        let (x, y, z) = te.pos();
        self.has_tile_entity_at(x & 15, y, z & 15)
    }

    /// 源 addTileEntity（:587-596）：绝对坐标转局部后 setTileEntity。
    /// 返回 false = 该位置已有 TileEntity（源由调用方丢弃并 delete）。
    pub fn add_tile_entity(&mut self, te: StoredTileEntity) -> bool {
        let (x, y, z) = te.pos();
        let local = (x - self.chunk_x * 16, y, z - self.chunk_z * 16);
        if self.tile_entities.contains_key(&local) {
            return false;
        }
        self.tile_entities.insert(local, te);
        true
    }

    /// 源 removeTileEntity(x, y, z)（:612-627）：局部坐标。
    pub fn remove_tile_entity(
        &mut self,
        local_x: i32,
        y: i32,
        local_z: i32,
    ) -> Option<StoredTileEntity> {
        self.tile_entities.remove(&(local_x, y, local_z))
    }

    /// 源 saveEntities 中的 TileEntities 段（只收 shouldSave 的）。
    pub fn tile_entity_tags(&self) -> Vec<BTreeMap<String, Tag>> {
        let mut out = Vec::new();
        for te in self.tile_entities.values() {
            if !te.should_save() {
                continue;
            }
            if let Some(tag) = te.save() {
                out.push(tag);
            }
        }
        out
    }
}

/// 源 NbtIo 写出前构造的 CompoundTag{Entities, TileEntities}（:494-496）。
pub fn encode_entity_lists(
    entities: &[BTreeMap<String, Tag>],
    tile_entities: &[BTreeMap<String, Tag>],
) -> Vec<u8> {
    let mut base: BTreeMap<String, Tag> = BTreeMap::new();
    base.insert(
        "Entities".to_string(),
        Tag::List {
            element_type: mc_core::nbt::TagType::Compound,
            items: entities.iter().cloned().map(Tag::Compound).collect(),
        },
    );
    base.insert(
        "TileEntities".to_string(),
        Tag::List {
            element_type: mc_core::nbt::TagType::Compound,
            items: tile_entities.iter().cloned().map(Tag::Compound).collect(),
        },
    );
    mc_core::nbt::encode("", &Tag::Compound(base))
}

/// 源 saveEntities 文件写出（:498-511）：header + version + numBytes + payload。
pub fn write_entities_dat(
    directory: &str,
    entities: &[BTreeMap<String, Tag>],
    tile_entities: &[BTreeMap<String, Tag>],
) -> bool {
    let payload = encode_entity_lists(entities, tile_entities);
    let path = format!("{}/{}", directory, ENTITIES_DAT_NAME);
    let Ok(mut file) = fs::File::create(&path) else {
        return false;
    };
    if file.write_all(&ENTITIES_HEADER).is_err() {
        return false;
    }
    if file.write_all(&ENTITIES_VERSION.to_le_bytes()).is_err() {
        return false;
    }
    if file
        .write_all(&(payload.len() as i32).to_le_bytes())
        .is_err()
    {
        return false;
    }
    file.write_all(&payload).is_ok()
}

/// 单条实体/TileEntity 的 NBT Compound（源 CompoundTag*）。
pub type EntityTag = BTreeMap<String, Tag>;
/// entities.dat 的两条 ListTag：(Entities, TileEntities)。
pub type EntitySections = (Vec<EntityTag>, Vec<EntityTag>);

/// 源 loadEntities 的文件读入（:519-595）。返回 (entity tags, tile entity tags)。
/// 与源一致：文件缺失 / numBytes 越界 / NBT 解析失败 → None 或空列表（不 panic）。
pub fn read_entities_dat(directory: &str) -> Option<EntitySections> {
    let path = format!("{}/{}", directory, ENTITIES_DAT_NAME);
    let mut file = fs::File::open(&path).ok()?;

    let mut header = [0u8; 4];
    let mut version_buf = [0u8; 4];
    let mut size_buf = [0u8; 4];
    if file.read_exact(&mut header).is_err() {
        return None;
    }
    if file.read_exact(&mut version_buf).is_err() {
        return None;
    }
    if file.read_exact(&mut size_buf).is_err() {
        return None;
    }
    let _version = i32::from_le_bytes(version_buf);
    let num_bytes = i32::from_le_bytes(size_buf);

    let left = file.metadata().map(|m| m.len() as i64).unwrap_or(0) - 12;
    // 源 :530 if (numBytes <= left && numBytes > 0)
    if num_bytes <= 0 || num_bytes as i64 > left {
        return None;
    }

    let mut payload = vec![0u8; num_bytes as usize];
    if file.read_exact(&mut payload).is_err() {
        return None;
    }
    let (_, Tag::Compound(base)) = mc_core::nbt::decode(&payload).ok()? else {
        return None;
    };

    let list_of = |key: &str| -> Vec<EntityTag> {
        match base.get(key) {
            Some(Tag::List { items, .. }) => items
                .iter()
                .filter_map(|t| match t {
                    // 源 :545-549 非 compound 元素跳过
                    Tag::Compound(c) => Some(c.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    };

    Some((list_of("Entities"), list_of("TileEntities")))
}

/// 实体存档的实体标签（源 saveEntities :462-474：level->entities 逐个 e->save）。
/// removed 或 entityType==0 的实体不写（源 Entity::save 返回 false）。
pub fn encode_entity_tags(mobs: &[&crate::entity::mob::Mob]) -> Vec<BTreeMap<String, Tag>> {
    let mut out = Vec::new();
    for mob in mobs {
        let mut tag: BTreeMap<String, Tag> = BTreeMap::new();
        if mob.save(&mut tag) {
            out.push(tag);
        }
    }
    out
}
