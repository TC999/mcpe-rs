//! LevelData 存档核心（PORT-WORLD-037）。
//!
//! 源 world/level/storage/LevelData.h/.cpp + PlayerData.h：构造默认值、NBT 键集、
//! loadedPlayerTag、spawnMobs 重算、PlayerData loadPlayer clamp。
//! RegionFile/v1_write/BitStream 属后续卡。

use mc_core::nbt::Tag;
use std::collections::BTreeMap;

/// 源 GameType（GameType.h——Default/Survival/Creative）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameType {
    Default,
    Survival,
    Creative,
}

impl GameType {
    /// 源 `GameType` 枚举值（GameType.h / LevelData.cpp:131-138 既有映射）：Default=0 / Survival=1 / Creative=2。
    pub fn as_int(self) -> i32 {
        match self {
            GameType::Default => 0,
            GameType::Survival => 1,
            GameType::Creative => 2,
        }
    }
}

/// 源 GameType::Default 的 int 值（0）。
pub const GAMETYPE_DEFAULT: i32 = 0;
/// 源 Dimension::NORMAL（Dimension.h）。
pub const DIMENSION_NORMAL: i32 = 0;

/// 源 LevelData 存档核心字段。
#[derive(Debug, Clone, PartialEq)]
pub struct LevelData {
    pub seed: i64,
    pub x_spawn: i32,
    pub y_spawn: i32,
    pub z_spawn: i32,
    pub time: i64,
    pub size_on_disk: i64,
    pub last_played: i32,
    pub level_name: String,
    pub dimension: i32,
    pub game_type: GameType,
    pub storage_version: i32,
    pub spawn_mobs: bool,
    pub generator_version: i32,
    pub player_data_version: i32,
    pub player_data: PlayerData,
    /// 源 loadedPlayerTag（Player compound 深拷贝保留）。
    pub loaded_player_tag: Option<BTreeMap<String, Tag>>,
}

/// 源 PlayerData（PlayerData.h:19-64；inventorySlots 已废弃省略）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlayerData {
    pub pos: (f32, f32, f32),
    pub motion: (f32, f32, f32),
    pub x_rot: f32,
    pub y_rot: f32,
    pub fall_distance: f32,
    pub on_fire: i16,
    pub air_supply: i16,
    pub on_ground: bool,
}

/// 源 clampXZ（PlayerData.h:12-14）。
pub fn clamp_xz(v: f32) -> f32 {
    mc_core::mth::clamp(v, 4.0, 252.0)
}

/// 源 clampY（PlayerData.h:15-17）。
pub fn clamp_y(v: f32) -> f32 {
    mc_core::mth::clamp(v, 4.0, 126.0)
}

/// 源 clampRot（PlayerData.h:9-11）。
pub fn clamp_rot(v: f32) -> f32 {
    mc_core::mth::clamp(v, -100000.0, 100000.0)
}

impl LevelData {
    /// 源构造（LevelData.cpp:3-20）。generator_version 注入（源 SharedConstants::GeneratorVersion）。
    pub fn new(generator_version: i32) -> Self {
        let game_type = GameType::Default;
        LevelData {
            seed: 0,
            x_spawn: 128,
            y_spawn: 64,
            z_spawn: 128,
            time: 0,
            size_on_disk: 0,
            last_played: 0,
            level_name: String::new(),
            dimension: DIMENSION_NORMAL,
            game_type,
            storage_version: 0,
            spawn_mobs: game_type == GameType::Survival,
            generator_version,
            player_data_version: -1,
            player_data: PlayerData::default(),
            loaded_player_tag: None,
        }
    }

    /// 源 setTagData(tag, playerTag)（:159-177）。epoch 注入（源 getEpochTimeS()）。
    pub fn set_tag_data(
        &self,
        tag: &mut BTreeMap<String, Tag>,
        player_tag: Option<&BTreeMap<String, Tag>>,
        epoch: i64,
    ) {
        tag.insert("RandomSeed".to_string(), Tag::Long(self.seed));
        tag.insert("GameType".to_string(), Tag::Int(self.game_type_int()));
        tag.insert("SpawnX".to_string(), Tag::Int(self.x_spawn));
        tag.insert("SpawnY".to_string(), Tag::Int(self.y_spawn));
        tag.insert("SpawnZ".to_string(), Tag::Int(self.z_spawn));
        tag.insert("Time".to_string(), Tag::Long(self.time));
        tag.insert("SizeOnDisk".to_string(), Tag::Long(self.size_on_disk));
        tag.insert("LastPlayed".to_string(), Tag::Long(epoch));
        tag.insert(
            "LevelName".to_string(),
            Tag::String(self.level_name.clone()),
        );
        tag.insert("StorageVersion".to_string(), Tag::Int(self.storage_version));
        // 源 :172 Platform 硬编码 2
        tag.insert("Platform".to_string(), Tag::Int(2));
        if let Some(pt) = player_tag {
            tag.insert("Player".to_string(), Tag::Compound(pt.clone()));
        }
    }

    /// 源 setSpawn(xSpawn, ySpawn, zSpawn)（:304-309）。
    pub fn set_spawn(&mut self, x: i32, y: i32, z: i32) {
        self.x_spawn = x;
        self.y_spawn = y;
        self.z_spawn = z;
    }

    /// 源 gameType 的 int 值（GameType.h 枚举序）。
    pub fn game_type_int(&self) -> i32 {
        self.game_type.as_int()
    }

    /// 源 getTagData(tag)（:179-200）。
    pub fn get_tag_data(&mut self, tag: &BTreeMap<String, Tag>) {
        if let Some(Tag::Long(v)) = tag.get("RandomSeed") {
            self.seed = *v;
        }
        if let Some(Tag::Int(v)) = tag.get("GameType") {
            self.game_type = match *v {
                1 => GameType::Survival,
                2 => GameType::Creative,
                _ => GameType::Default,
            };
        }
        if let Some(Tag::Int(v)) = tag.get("SpawnX") {
            self.x_spawn = *v;
        }
        if let Some(Tag::Int(v)) = tag.get("SpawnY") {
            self.y_spawn = *v;
        }
        if let Some(Tag::Int(v)) = tag.get("SpawnZ") {
            self.z_spawn = *v;
        }
        if let Some(Tag::Long(v)) = tag.get("Time") {
            self.time = *v;
        }
        if let Some(Tag::Long(v)) = tag.get("LastPlayed") {
            self.last_played = *v as i32;
        }
        if let Some(Tag::Long(v)) = tag.get("SizeOnDisk") {
            self.size_on_disk = *v as i32 as i64;
        }
        if let Some(Tag::String(v)) = tag.get("LevelName") {
            self.level_name = v.clone();
        }
        if let Some(Tag::Int(v)) = tag.get("StorageVersion") {
            self.storage_version = *v;
        }
        // 源 :193 spawnMobs 重算
        self.spawn_mobs = self.game_type == GameType::Survival;
        // 源 :195-199 Player compound 保留
        if let Some(Tag::Compound(pt)) = tag.get("Player") {
            self.loaded_player_tag = Some(pt.clone());
        }
    }
}

impl PlayerData {
    /// 源 loadPlayer(p)（PlayerData.h:21-52）的数值部分（clamp 后写回自身语义）。
    /// 返回 (x, y, z, xd, yd, zd, xRot, yRot, fallDistance, onFire, airSupply, onGround)。
    /// 注意源不一致：坐标用 clamp 值、AABB 用原始 pos（见任务卡 §3）。
    #[allow(clippy::type_complexity)]
    pub fn load_player_values(
        &self,
    ) -> (f32, f32, f32, f32, f32, f32, f32, f32, f32, i16, i16, bool) {
        let (px, py, pz) = self.pos;
        let x = clamp_xz(px);
        let y = clamp_y(py);
        let z = clamp_xz(pz);

        let (mx, my, mz) = self.motion;
        let mx = if mc_core::mth::abs(mx) > 10.0 {
            0.0
        } else {
            mx
        };
        let my = if mc_core::mth::abs(my) > 10.0 {
            0.0
        } else {
            my
        };
        let mz = if mc_core::mth::abs(mz) > 10.0 {
            0.0
        } else {
            mz
        };

        let xr = clamp_rot(self.x_rot);
        let yr = clamp_rot(self.y_rot);

        (
            x,
            y,
            z,
            mx,
            my,
            mz,
            xr,
            yr,
            self.fall_distance,
            self.on_fire,
            self.air_supply,
            self.on_ground,
        )
    }
}
