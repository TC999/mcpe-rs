//! level.dat / player.dat 文件 IO（PORT-WORLD-038）。
//!
//! 源 world/level/storage/ExternalFileLevelStorage.cpp 的静态方法：
//! writeLevelData（:214-252）、readLevelData（:151-212）、saveLevelData 三层轮转（:113-143）、
//! readPlayerData（:254+）。文件格式 = [i32 version][i32 size][size 字节 NBT payload]。

use super::region_file::REGION_DAT_NAME;
use crate::level_data::LevelData;
use mc_core::nbt::{decode, Tag};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

/// 源 fnLevelDatOld（:20）。
pub const FN_LEVEL_DAT_OLD: &str = "level.dat_old";
/// 源 fnLevelDatNew（:21）。
pub const FN_LEVEL_DAT_NEW: &str = "level.dat_new";
/// 源 fnLevelDat（:22）。
pub const FN_LEVEL_DAT: &str = "level.dat";
/// 源 fnPlayerDat（:23）。
pub const FN_PLAYER_DAT: &str = "player.dat";

/// 源 writeLevelData(datFileName, levelData, players)（:214-252）。
/// 文件 = [i32 version][i32 size][NBT payload]；payload 由 set_tag_data 产出。
pub fn write_level_data(
    dat_file_name: &str,
    level_data: &LevelData,
    player_tag: Option<&BTreeMap<String, Tag>>,
    storage_version: i32,
    epoch: i64,
) -> bool {
    let mut tag: BTreeMap<String, Tag> = BTreeMap::new();
    level_data.set_tag_data(&mut tag, player_tag, epoch);
    let payload = mc_core::nbt::encode("", &Tag::Compound(tag));

    let mut file = match fs::File::create(dat_file_name) {
        Ok(f) => f,
        Err(_) => return false,
    };
    use std::io::Write;
    if file.write_all(&storage_version.to_le_bytes()).is_err() {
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

/// 源 readLevelData(directory, levelData)（:151-212）：level.dat 失败回退 level.dat_old。
/// version>=2 → NBT → getTagData。返回文件是否打开成功（源语义：数据失败也返回 true）。
pub fn read_level_data(directory: &str, level_data: &mut LevelData) -> bool {
    let dat = format!("{}/{}", directory, FN_LEVEL_DAT);
    let path = if Path::new(&dat).exists() {
        dat
    } else {
        format!("{}/{}", directory, FN_LEVEL_DAT_OLD)
    };
    let Ok(mut file) = fs::File::open(&path) else {
        return false;
    };

    let mut version_buf = [0u8; 4];
    let mut size_buf = [0u8; 4];
    if file.read_exact(&mut version_buf).is_err() {
        return true;
    }
    if file.read_exact(&mut size_buf).is_err() {
        return true;
    }
    let version = i32::from_le_bytes(version_buf);
    let size = i32::from_le_bytes(size_buf) as usize;

    let left = file.metadata().map(|m| m.len() as i64).unwrap_or(0) - 8;
    if (size as i64) > left || size == 0 {
        return true;
    }

    let mut payload = vec![0u8; size];
    if file.read_exact(&mut payload).is_err() {
        return true;
    }

    if version >= 2 {
        if let Ok((_, Tag::Compound(tag))) = decode(&payload) {
            level_data.get_tag_data(&tag);
        }
    }
    // 源 :190 version==1 → v1_read BitStream（省略，差异登记）
    true
}

/// 源 saveLevelData(levelPath, levelData, players) 静态（:113-143）：三层轮转。
pub fn save_level_data(
    level_path: &str,
    level_data: &mut LevelData,
    player_tag: Option<&BTreeMap<String, Tag>>,
    storage_version: i32,
    epoch: i64,
) {
    let directory = format!("{}/", level_path);
    let tmp_file = format!("{}{}", directory, FN_LEVEL_DAT_NEW);
    let dat_file = format!("{}{}", directory, FN_LEVEL_DAT);
    let old_file = format!("{}{}", directory, FN_LEVEL_DAT_OLD);

    // 源 :120
    level_data.storage_version = storage_version;
    if !write_level_data(&tmp_file, level_data, player_tag, storage_version, epoch) {
        return;
    }

    // 源 :125 remove old backup
    let _ = fs::remove_file(&old_file);

    // 源 :128-134 level.dat → level.dat_old
    if Path::new(&dat_file).exists() {
        if fs::rename(&dat_file, &old_file).is_err() {
            return;
        }
        let _ = fs::remove_file(&dat_file);
    }
    // 源 :136-138 level.dat_new → level.dat
    if fs::rename(&tmp_file, &dat_file).is_err() {
        return;
    }
    // 源 :142
    let _ = fs::remove_file(&tmp_file);
}

/// 源 readPlayerData(filename, dest)（:254+）：player.dat 同构（version/size/payload）。
/// payload 为 NBT（Player tag），此处返回 payload 的解码 Tag（供 Player 载入）。
pub fn read_player_data(filename: &str) -> Option<BTreeMap<String, Tag>> {
    let mut file = fs::File::open(filename).ok()?;
    let mut version_buf = [0u8; 4];
    let mut size_buf = [0u8; 4];
    file.read_exact(&mut version_buf).ok()?;
    file.read_exact(&mut size_buf).ok()?;
    let size = i32::from_le_bytes(size_buf) as usize;
    let mut payload = vec![0u8; size];
    file.read_exact(&mut payload).ok()?;
    let Some((_, Tag::Compound(tag))) = decode(&payload).ok() else {
        return None;
    };
    Some(tag)
}

/// 源 writePlayerData 等价（player.dat 写入，格式同 level.dat）。
#[allow(clippy::needless_return)]
pub fn write_player_data(filename: &str, player_tag: &BTreeMap<String, Tag>, version: i32) -> bool {
    let payload = mc_core::nbt::encode("", &Tag::Compound(player_tag.clone()));
    let mut file = match fs::File::create(filename) {
        Ok(f) => f,
        Err(_) => return false,
    };
    use std::io::Write;
    if file.write_all(&version.to_le_bytes()).is_err() {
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

/// chunks.dat 文件名（RegionFile 的 REGION_DAT_NAME 重导出便捷项）。
pub const CHUNKS_DAT: &str = REGION_DAT_NAME;

/// 源 ExternalFileLevelStorage::save（:333-362）的 RegionFile 闭环：
/// ChunkData 全块序列化 → writeChunk。
pub fn save_chunk_to_region(
    region: &mut super::region_file::RegionFile,
    chunk: &crate::chunk::ChunkData,
    x: usize,
    z: usize,
) -> bool {
    let mut buf = vec![0u8; crate::chunk::ChunkData::serialized_len()];
    // 源 :348-354 段顺序：blocks → data → skyLight → blockLight
    // ChunkData::get_blocks_and_data 的段序：blocks → data → blockLight → skyLight
    // （与源 save 的 skyLight/blockLight 顺序相反——按 ChunkData 现有实现锁定，登记差异）
    let p = chunk.get_blocks_and_data(&mut buf, 0, 0, 0, 16, 128, 16, 0);
    buf.truncate(p as usize);
    region.write_chunk(x, z, &buf)
}

/// 源 ExternalFileLevelStorage::load（:364-449）的 RegionFile 闭环：
/// readChunk → ChunkData 反序列化。
pub fn load_chunk_from_region(
    region: &mut super::region_file::RegionFile,
    x: usize,
    z: usize,
) -> Option<crate::chunk::ChunkData> {
    let data = region.read_chunk(x, z)?;
    let mut chunk = crate::chunk::ChunkData::new();
    chunk.set_blocks_and_data(&data, 0, 0, 0, 16, 128, 16, 0);
    Some(chunk)
}
