//! 单机世界存档读写（PORT-NET-138）。
//!
//! 源：`world/level/storage/ExternalFileLevelStorage.cpp`（save/load/loadEntities/saveGame）、
//! `Level::saveLevelData`（Level.cpp:501-503）、`Level::loadPlayer`（:361-376）、
//! `LevelData::setLoadedPlayerTag` / `writePlayerData`（level.dat 的 "Player" compound）。
//!
//! Rust 映射：`mc-world::storage::level_dat`（level.dat / 区块 region / player.dat 字节层）+
//! `mc-world::storage::entities_dat`（mobs 列表）；本模块负责把它们串成 Level/Player 级 round-trip。

use std::collections::BTreeMap;

use mc_core::consts::STORAGE_VERSION;
use mc_core::nbt::Tag;
use mc_core::random::Random;
use mc_world::entity::entity_factory::{load_entity, LoadedEntity};
use mc_world::entity::mob::player::Player;
use mc_world::level::{EntityKind, Level};
use mc_world::level_data::{GameType, LevelData};
use mc_world::storage::entities_dat::{read_entities_dat, write_entities_dat, StoredTileEntity};
use mc_world::storage::level_dat::{
    load_chunk_from_region, read_level_data, save_chunk_to_region, save_level_data,
    write_player_data, FN_PLAYER_DAT,
};
use mc_world::storage::region_file::RegionFile;

/// 读取结果：Level（区块/时间/种子/出生点）+ LevelData（game_type、loaded_player_tag、player_data）。
pub struct LoadedWorld {
    pub level: Level,
    pub level_data: LevelData,
}

/// 源 `Player::save` 的 NBT 构建（`Entity::saveWithoutId` + Mob/Player/LocalPlayer `addAdditonalSaveData`；
/// PORT-NET-138）。
///
/// 差异登记：源 `Entity::save` 的 `id` 字段（玩家）未写入（Rust `Player::mob.entity.entity_type` 为 0，
/// `Entity::save` 会因 id==0 返回 false）；读取走 `apply_player_tag` 不依赖 id。
pub fn player_tag(player: &Player) -> BTreeMap<String, Tag> {
    let mut tag = BTreeMap::new();
    player.mob.entity.save_without_id(&mut tag);
    player.mob.add_additional_save_data(&mut tag);
    player.add_additional_save_data(&mut tag);
    // 源 LocalPlayer::addAdditonalSaveData（LocalPlayer.cpp:317-321）
    tag.insert("Score".to_string(), Tag::Int(player.score));
    // 源 Player::addAdditonalSaveData（Player.cpp:620-626）的睡眠字段（Rust Player::add_additional_save_data 未含）
    tag.insert(
        "Sleeping".to_string(),
        Tag::Byte(player.player_is_sleeping as i8),
    );
    tag.insert("SleepTimer".to_string(), Tag::Short(player.sleep_counter));
    tag.insert("BedPositionX".to_string(), Tag::Int(player.bed_position.0));
    tag.insert("BedPositionY".to_string(), Tag::Int(player.bed_position.1));
    tag.insert("BedPositionZ".to_string(), Tag::Int(player.bed_position.2));
    // 源 Player::abilities（Abilities::addSaveData；Rust Player::load_save_data 读取同一 compound）
    player.abilities.add_save_data(&mut tag);
    tag
}

/// 源 `Level::loadPlayer` 的 `player->load(loadedPlayerTag)`（Entity::load + readAdditionalSaveData；
/// Level.cpp:361-366）：应用玩家 NBT 到已从出生点创建的 Player。
pub fn apply_player_tag(player: &mut Player, tag: &BTreeMap<String, Tag>) {
    let _ = player.mob.entity.load(tag);
    let (x, y, z) = (
        player.mob.entity.x,
        player.mob.entity.y,
        player.mob.entity.z,
    );
    // Entity::load 只写坐标字段不写碰撞箱；set_pos 重建 bb（等价源 Entity::setPos）
    player.mob.entity.set_pos(x, y, z);
    player.read_additional_save_data(tag);
    player.abilities.load_save_data(tag);
    if let Some(Tag::Int(v)) = tag.get("Score") {
        player.score = *v;
    }
    if let Some(Tag::Byte(v)) = tag.get("Sleeping") {
        player.player_is_sleeping = *v != 0;
    }
    if let Some(Tag::Short(v)) = tag.get("SleepTimer") {
        player.sleep_counter = *v;
    }
    if let (Some(Tag::Int(x)), Some(Tag::Int(y)), Some(Tag::Int(z))) = (
        tag.get("BedPositionX"),
        tag.get("BedPositionY"),
        tag.get("BedPositionZ"),
    ) {
        player.bed_position = (*x, *y, *z);
    }
}

/// 源 `Entity::save`（Entity.cpp:823-845）+ 子类 `addAdditonalSaveData`。
/// `removed` / `id == 0` → `None`（源返回 false，调用方丢弃该标签）。
fn entity_tag(
    entity: &mc_world::entity::Entity,
    extra: impl FnOnce(&mut BTreeMap<String, Tag>),
) -> Option<BTreeMap<String, Tag>> {
    let mut tag = BTreeMap::new();
    if !entity.save(&mut tag) {
        return None;
    }
    extra(&mut tag);
    Some(tag)
}

/// 源 `ExternalFileLevelStorage::saveEntities` 的 `Entities` 段（:461-474）：按 `level->entities`
/// 单表插入序逐实体 `save(tag)`，失败（`removed` / `id == 0`）则跳过。
///
/// 差异登记（PORT-NET-153）：源 `Entities` 亦含玩家（`MobFactory` 不识别玩家 id → 重载时丢弃）；
/// Rust `Player` 的 `entity_type == 0` 使 `Entity::save` 恒 false，此处显式跳过（玩家状态走
/// `level.dat` 的 `Player` compound）。
fn collect_entity_tags(level: &Level) -> Vec<BTreeMap<String, Tag>> {
    let mut out = Vec::new();
    for (kind, id) in &level.entity_order {
        let tag = match kind {
            EntityKind::Player => None,
            EntityKind::Item => level
                .item_entities
                .iter()
                .find(|it| it.entity.entity_id == *id)
                .and_then(|it| entity_tag(&it.entity, |t| it.add_additional_save_data(t))),
            EntityKind::Mob => level
                .mobs
                .iter()
                .find(|m| m.entity.entity_id == *id)
                .and_then(|m| {
                    let mut t = BTreeMap::new();
                    m.save(&mut t).then_some(t)
                }),
            EntityKind::PrimedTnt => level
                .primed_tnts
                .iter()
                .find(|x| x.entity.entity_id == *id)
                .and_then(|x| entity_tag(&x.entity, |t| x.add_additional_save_data(t))),
            EntityKind::FallingTile => level
                .falling_tiles
                .iter()
                .find(|x| x.entity.entity_id == *id)
                .and_then(|x| entity_tag(&x.entity, |t| x.add_additional_save_data(t))),
        };
        if let Some(t) = tag {
            out.push(t);
        }
    }
    out
}

/// 源 `saveEntities` 的 `TileEntities` 段（:476-496）：遍历全局 `level->tileEntities`，
/// `shouldSave()` 后 `save(tag)`。
///
/// 差异登记（PORT-NET-153）：Rust 无全局 TE 表 → 按 `level.chunks`（`BTreeMap` 键序）+ 区块内
/// 局部坐标键序汇总；集合等价、遍历次序不同。
fn collect_tile_entity_tags(level: &Level) -> Vec<BTreeMap<String, Tag>> {
    let mut out = Vec::new();
    for chunk in level.chunks.values() {
        out.extend(chunk.entities.tile_entity_tags());
    }
    out
}

/// 源 `ExternalFileLevelStorage::loadEntities`（:519-595）的回放：`Entities` 逐条
/// `EntityFactory::loadEntity` → `level->addEntity`；`TileEntities` 逐条 `TileEntity::loadStatic`
/// → `getChunkAt(x, z)` 存在时 `chunk->addTileEntity`（同坐标已有 TE 则丢弃）。
///
/// 差异登记：源用全局 `Mth::random()`，这里用 `level.random`（载入后写回）——仅影响 Mob 构造的
/// 初始 `yRot` 等，随后被 `load` 覆盖。
fn replay_entities(dir: &str, level: &mut Level) {
    let Some((entities, tile_entities)) = read_entities_dat(dir) else {
        return;
    };
    let mut random: Random = level.random.clone();
    for tag in &entities {
        match load_entity(tag, &level.counter, &mut random) {
            Some(LoadedEntity::Mob(m)) => level.add_mob(*m),
            Some(LoadedEntity::Item(it)) => {
                level.add_item_entity(it);
            }
            Some(LoadedEntity::PrimedTnt(t)) => level.add_primed_tnt(t),
            Some(LoadedEntity::FallingTile(f)) => level.add_falling_tile(f),
            None => {}
        }
    }
    level.random = random;
    for tag in &tile_entities {
        let Some(te) = StoredTileEntity::load_static(tag) else {
            continue;
        };
        let (x, _, z) = te.pos();
        if let Some(chunk) = level.chunks.get_mut(&(x >> 4, z >> 4)) {
            chunk.entities.add_tile_entity(te);
        }
    }
}

/// 源 `Level::saveLevelData` + `ExternalFileLevelStorage::save` + `saveGame`（PORT-NET-153）。
///
/// 写入：`chunks.dat`（所有已加载区块；RegionFile 索引 `cx & 31, cz & 31`）、
/// `level.dat`（LevelData + `Player` compound → loadedPlayerTag）、`player.dat`、
/// `entities.dat`（`Entities`：mobs / 掉落物 / TNT / 下落方块；`TileEntities`：全部区块 `shouldSave` 的 TE）。
/// `level_name` 为源 `LevelData::levelName`（选世界屏新建世界时来自输入框；PORT-CLIENT-126）。
pub fn save_world(
    dir: &str,
    level: &Level,
    player: &Player,
    creative: bool,
    level_name: &str,
) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    // 区块（源 ExternalFileLevelStorage::save :333-362）
    {
        let mut rf = RegionFile::new(dir);
        if !rf.open() {
            return false;
        }
        for ((cx, cz), chunk) in &level.chunks {
            save_chunk_to_region(
                &mut rf,
                &chunk.data,
                (*cx & 31) as usize,
                (*cz & 31) as usize,
            );
        }
        rf.close();
    }
    let pt = player_tag(player);
    let mut ld = LevelData::new(level.generator_version);
    ld.seed = level.seed;
    ld.time = level.time;
    ld.set_spawn(level.spawn_x, level.spawn_y, level.spawn_z);
    ld.game_type = if creative {
        GameType::Creative
    } else {
        GameType::Survival
    };
    ld.level_name = level_name.to_string();
    ld.storage_version = STORAGE_VERSION;
    ld.spawn_mobs = level.spawn_mobs;
    let e = &player.mob.entity;
    ld.player_data.pos = (e.x, e.y, e.z);
    ld.player_data.motion = (e.xd, e.yd, e.zd);
    ld.player_data.x_rot = e.x_rot;
    ld.player_data.y_rot = e.y_rot;
    ld.player_data.fall_distance = e.fall_distance;
    ld.player_data.on_fire = e.on_fire as i16;
    ld.player_data.air_supply = e.air_supply as i16;
    ld.player_data.on_ground = e.on_ground;
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // 源 `saveLevelData`（level.dat 轮转 + Player compound）
    save_level_data(dir, &mut ld, Some(&pt), STORAGE_VERSION, epoch);
    // 源 `writePlayerData`（player.dat，格式同 level.dat）
    write_player_data(&format!("{}/{}", dir, FN_PLAYER_DAT), &pt, STORAGE_VERSION);
    // 源 `saveGame → saveEntities(level, NULL)`（:455-517）：`Entities` + `TileEntities`
    write_entities_dat(
        dir,
        &collect_entity_tags(level),
        &collect_tile_entity_tags(level),
    );
    true
}

/// 源 `ExternalFileLevelStorage::load`（:364-449）+ `LevelData::readLevelData`（:151-212）（PORT-NET-138）。
///
/// 读取 `level.dat`（种子/时间/出生点/game_type/loaded_player_tag）、`chunks.dat` 全部区块并重算高度图/光照。
pub fn load_world_data(dir: &str) -> Option<LoadedWorld> {
    let mut ld = LevelData::new(mc_core::consts::GENERATOR_VERSION);
    if !read_level_data(dir, &mut ld) {
        return None;
    }
    let mut level = Level::new();
    level.seed = ld.seed;
    level.time = ld.time;
    level.spawn_x = ld.x_spawn;
    level.spawn_y = ld.y_spawn;
    level.spawn_z = ld.z_spawn;
    level.spawn_mobs = ld.spawn_mobs;
    level.generator_version = ld.generator_version;
    // 区块：region 索引 0..32；客户端世界区块坐标可为负（-4..），故 16..32 映射回负坐标
    let mut loaded_keys = Vec::new();
    let mut rf = RegionFile::new(dir);
    if rf.open() {
        for z in 0..32 {
            for x in 0..32 {
                if let Some(data) = load_chunk_from_region(&mut rf, x, z) {
                    let cx = if x >= 16 { x as i32 - 32 } else { x as i32 };
                    let cz = if z >= 16 { z as i32 - 32 } else { z as i32 };
                    level.ensure_chunk(cx, cz).data = data;
                    loaded_keys.push((cx, cz));
                }
            }
        }
        rf.close();
        for (cx, cz) in loaded_keys {
            level.recalc_heightmap_chunk(cx, cz);
        }
    }
    // 源 `Level::loadEntities`（Level.cpp:2194-2197）→ `loadEntities(level, NULL)`（PORT-NET-153）
    replay_entities(dir, &mut level);
    Some(LoadedWorld {
        level,
        level_data: ld,
    })
}

/// 源 `ExternalFileLevelStorageSource` 的世界根：`<external>/games/com.mojang/minecraftWorlds`
/// （`ExternalFileLevelStorageSource.cpp:24-38`）。窗口默认用可执行文件同目录。
pub fn default_worlds_root() -> String {
    crate::asset_paths::exe_dir()
        .join("games")
        .join("com.mojang")
        .join("minecraftWorlds")
        .to_string_lossy()
        .to_string()
}

/// 选世界屏列出的一条存档摘要（源 `LevelSummary`，`LevelStorageSource.h:13-24`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldSummary {
    /// 存档目录（源 `ExternalFileLevelStorage` 的 levelPath）。
    pub dir: String,
    pub id: String,
    pub name: String,
    pub last_played: i32,
    /// 源 `GameType` 的 int 值（0=Default / 1=Survival / 2=Creative）。
    pub game_type: i32,
}

/// 源 `LevelStorageSource::TempLevelId`（`LevelStorageSource.cpp:3`）。
/// 选世界屏 `loadLevelSource` 用它过滤（`SelectWorldScreen.cpp:455-458`）。
pub const TEMP_LEVEL_ID: &str = "_LastJoinedServer";

/// 源 `ExternalFileLevelStorageSource::getLevelList`（:67-105）+ `addLevelSummaryIfExists`（:46-65）：
/// 遍历 `root` 下每个目录读 `level.dat`，读不到的目录跳过；按 `lastPlayed` 降序（源 `operator<`）。
pub fn list_worlds(root: &str) -> Vec<WorldSummary> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for e in entries.flatten() {
        let path = e.path();
        if !path.is_dir() {
            continue;
        }
        let Some(id) = path.file_name().map(|s| s.to_string_lossy().to_string()) else {
            continue;
        };
        let dir = path.to_string_lossy().to_string();
        let mut ld = LevelData::new(mc_core::consts::GENERATOR_VERSION);
        if !read_level_data(&dir, &mut ld) {
            continue;
        }
        out.push(WorldSummary {
            dir,
            id,
            name: ld.level_name.clone(),
            last_played: ld.last_played,
            game_type: ld.game_type.as_int(),
        });
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.last_played));
    out
}

/// 源 `LevelStorageSource::deleteLevel`（`ExternalFileLevelStorage.cpp`）的目录删除。
pub fn delete_world(dir: &str) -> bool {
    std::fs::remove_dir_all(dir).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_root(tag: &str) -> std::path::PathBuf {
        let p =
            std::env::temp_dir().join(format!("mcpe-list-worlds-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// 写一个最小 level.dat（`save_level_data` 的三层轮转），供扫描测试用。
    fn write_level(dir: &str, name: &str, last_played: i64, game: GameType) {
        std::fs::create_dir_all(dir).unwrap();
        let mut ld = LevelData::new(mc_core::consts::GENERATOR_VERSION);
        ld.level_name = name.to_string();
        ld.game_type = game;
        save_level_data(dir, &mut ld, None, STORAGE_VERSION, last_played);
    }

    #[test]
    fn list_worlds_reads_summaries_and_sorts_desc() {
        let root = tmp_root("list");
        let root_s = root.to_string_lossy().to_string();
        write_level(&format!("{root_s}/a"), "Alpha", 100, GameType::Survival);
        write_level(&format!("{root_s}/b"), "Beta", 300, GameType::Creative);
        // 没有 level.dat 的目录应被跳过（源 readLevelData 失败 → 不加入列表）。
        std::fs::create_dir_all(root.join("empty")).unwrap();
        let list = list_worlds(&root_s);
        assert_eq!(list.len(), 2);
        // 源 `operator<` 按 lastPlayed 降序。
        assert_eq!(list[0].id, "b");
        assert_eq!(list[0].name, "Beta");
        assert_eq!(list[0].last_played, 300);
        assert_eq!(list[0].game_type, 2);
        assert_eq!(list[1].id, "a");
        assert_eq!(list[1].game_type, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn list_worlds_missing_root_is_empty() {
        let root = std::env::temp_dir().join("mcpe-no-such-worlds-root");
        let _ = std::fs::remove_dir_all(&root);
        assert!(list_worlds(&root.to_string_lossy()).is_empty());
    }

    #[test]
    fn delete_world_removes_directory() {
        let root = tmp_root("delete");
        let dir = root.join("w1");
        write_level(&dir.to_string_lossy(), "W1", 1, GameType::Survival);
        assert!(delete_world(&dir.to_string_lossy()));
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn default_worlds_root_matches_source_layout() {
        let p = default_worlds_root();
        assert!(
            p.ends_with("games/com.mojang/minecraftWorlds")
                || p.ends_with(r"games\com.mojang\minecraftWorlds")
        );
    }

    /// PORT-NET-153：`entities.dat` 的 Entities（mobs/掉落物/TNT/下落方块）与 TileEntities
    /// 经 `replay_entities` 回放到 Level。
    #[test]
    fn save_and_load_replays_entities_and_tile_entities() {
        use mc_world::entity::falling_tile::FallingTile;
        use mc_world::entity::mob::kinds;
        use mc_world::entity::primed_tnt::PrimedTnt;
        use mc_world::item_instance::ItemInstance;
        use mc_world::tile_entity::chest::ChestTileEntity;

        let root = tmp_root("replay");
        let dir = root.join("w").to_string_lossy().to_string();
        let counter = mc_world::entity::EntityIdCounter::new();
        let mut random = Random::new(7);
        let mut level = Level::new();
        level.add_player(Player::new(&counter, &mut random, false, (8, 64, 8)));
        level.ensure_chunk(0, 0);
        // Mob（源 EntityTypes::Zombie = 32）
        let mut zombie = kinds::spawn_zombie(&counter, &mut random);
        zombie.health = 9;
        zombie.entity.set_pos(11.5, 70.0, 11.5);
        level.add_mob(zombie);
        // 掉落物
        level.spawn_item(12.5, 70.0, 12.5, 4, 3, 0, &mut random);
        // 点亮的 TNT
        let mut tnt = PrimedTnt::new_at(&counter, 13.5, 70.0, 13.5, &mut random);
        tnt.life = 42;
        level.add_primed_tnt(tnt);
        // 下落方块（tile=12 sand）
        let mut ft = FallingTile::new_at(&counter, 14.5, 70.0, 14.5, 12, 0);
        ft.time = 7;
        level.add_falling_tile(ft);
        // 方块实体（箱子，内含物品才 shouldSave）
        assert!(level.set_tile_and_data(4, 70, 4, 54, 0));
        let mut chest = ChestTileEntity::new();
        chest.container.add_item(ItemInstance::new(4, 1, 0));
        assert!(level.set_tile_entity(4, 70, 4, StoredTileEntity::Chest(Box::new(chest))));

        assert!(save_world(
            &dir,
            &level,
            &level.entities[0],
            false,
            "Replay"
        ));
        let loaded = load_world_data(&dir).expect("load_world_data");
        let level = loaded.level;
        assert_eq!(level.mobs.len(), 1, "Mob 回放");
        assert_eq!(level.mobs[0].health, 9, "Health 经 readAdditionalSaveData");
        assert_eq!(level.mobs[0].entity.entity_type, 32, "entity id = Zombie");
        assert!((level.mobs[0].entity.x - 11.5).abs() < 1e-3, "Pos.x");
        assert_eq!(level.item_entities.len(), 1, "掉落物回放");
        assert_eq!(level.item_entities[0].item.id, 4);
        assert_eq!(level.item_entities[0].item.count, 3);
        assert_eq!(level.primed_tnts.len(), 1, "TNT 回放");
        assert_eq!(level.primed_tnts[0].life, 42, "Fuse");
        assert_eq!(level.falling_tiles.len(), 1, "下落方块回放");
        assert_eq!(level.falling_tiles[0].time, 7, "Time");
        assert_eq!(level.falling_tiles[0].tile, 12);
        assert!(
            matches!(
                level.get_tile_entity(4, 70, 4),
                Some(StoredTileEntity::Chest(_))
            ),
            "方块实体回放"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
