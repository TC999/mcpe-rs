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
use mc_world::entity::mob::player::Player;
use mc_world::level::Level;
use mc_world::level_data::{GameType, LevelData};
use mc_world::storage::entities_dat::write_entities_dat;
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

/// 源 `Level::saveLevelData` + `ExternalFileLevelStorage::save` + `saveGame`（PORT-NET-138）。
///
/// 写入：`chunks.dat`（所有已加载区块；RegionFile 索引 `cx & 31, cz & 31`）、
/// `level.dat`（LevelData + `Player` compound → loadedPlayerTag）、`player.dat`、`entities.dat`（mobs）。
/// 差异登记：mobs 的加载回放（loadEntities → addEntity）未实现；item entities/falling tiles/tile entities 未写。
pub fn save_world(dir: &str, level: &Level, player: &Player, creative: bool) -> bool {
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
    ld.level_name = "World".to_string();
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
    // 源 `saveGame → saveEntities(level, NULL)`：mobs 列表（item/tile entities 未写；差异登记）
    let mut mob_tags = Vec::new();
    for m in &level.mobs {
        let mut t = BTreeMap::new();
        if m.save(&mut t) {
            mob_tags.push(t);
        }
    }
    write_entities_dat(dir, &mob_tags, &[]);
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
    Some(LoadedWorld {
        level,
        level_data: ld,
    })
}
