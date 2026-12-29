//! RegionFile 分区文件（PORT-WORLD-038）。
//!
//! 源 world/level/storage/RegionFile.h/.cpp：chunks.dat 的 4096 字节扇区分配、
//! 1024 int offset 表（offset = (sectorNum << 8) | sectorCount）、chunk 读写。

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

/// 源 SECTOR_BYTES（RegionFile.cpp:4）。
pub const SECTOR_BYTES: usize = 4096;
/// 源 SECTOR_INTS（:5）。
pub const SECTOR_INTS: usize = SECTOR_BYTES / 4;
/// 源 SECTOR_COLS（:6）。
pub const SECTOR_COLS: usize = 32;
/// 源 REGION_DAT_NAME（:8）。
pub const REGION_DAT_NAME: &str = "chunks.dat";
/// 源 :137 的扇区上限。
pub const MAX_SECTORS_NEEDED: usize = 256;

/// 源 RegionFile。
pub struct RegionFile {
    file: Option<File>,
    pub filename: String,
    /// 源 offsets[1024]：offset = (sectorNum << 8) | sectorCount。
    pub offsets: [i32; SECTOR_INTS],
    /// 源 sectorFree：true = 空闲。
    sector_free: BTreeMap<usize, bool>,
}

impl RegionFile {
    /// 源构造（:16-28）：文件名 = basePath + "/chunks.dat"。
    pub fn new(base_path: &str) -> Self {
        RegionFile {
            file: None,
            filename: format!("{}/{}", base_path, REGION_DAT_NAME),
            offsets: [0; SECTOR_INTS],
            sector_free: BTreeMap::new(),
        }
    }

    /// 源 open()（:36-86）。
    pub fn open(&mut self) -> bool {
        self.close();
        self.offsets = [0; SECTOR_INTS];
        self.sector_free.clear();

        let path = std::path::Path::new(&self.filename);
        if path.exists() {
            // 源 :43 r+b 读 offset 表
            let mut file = match OpenOptions::new().read(true).write(true).open(path) {
                Ok(f) => f,
                Err(_) => return false,
            };
            let mut buf = [0u8; SECTOR_INTS * 4];
            if file.read_exact(&mut buf).is_err() {
                return false;
            }
            for (i, chunk) in buf.chunks_exact(4).enumerate() {
                self.offsets[i] = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            }
            // 源 :50 sector 0 占用
            self.sector_free.insert(0, false);
            // 源 :53-66 各 offset 的扇区占用
            for offset in self.offsets.iter() {
                if *offset != 0 {
                    let base = (*offset as usize) >> 8;
                    let count = (*offset as usize) & 0xff;
                    for i in 0..count {
                        self.sector_free.insert(base + i, false);
                    }
                }
            }
            self.file = Some(file);
        } else {
            // 源 :69-83 新世界：w+b（读写+截断）——File::create 无读权限（Windows os error 5）
            let mut file = match OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(path)
            {
                Ok(f) => f,
                Err(_) => return false,
            };
            let zeros = [0u8; SECTOR_INTS * 4];
            if file.write_all(&zeros).is_err() {
                return false;
            }
            self.sector_free.insert(0, false);
            self.file = Some(file);
        }
        self.file.is_some()
    }

    /// 源 close()（:88-95）。
    pub fn close(&mut self) {
        self.file = None;
    }

    /// 源 readChunk(x, z)（:97-126）。返回 chunk payload（不含 length 头）。
    pub fn read_chunk(&mut self, x: usize, z: usize) -> Option<Vec<u8>> {
        let offset = self.offsets[x + z * SECTOR_COLS] as usize;
        if offset == 0 {
            return None;
        }
        let sector_num = offset >> 8;
        let file = self.file.as_mut()?;
        let seek_result = file.seek(SeekFrom::Start((sector_num * SECTOR_BYTES) as u64));
        if seek_result.is_err() {
            return None;
        }
        let mut len_buf = [0u8; 4];
        if file.read_exact(&mut len_buf).is_err() {
            return None;
        }
        let mut length = i32::from_le_bytes(len_buf) as usize;
        length -= 4;
        let mut data = vec![0u8; length];
        if file.read_exact(&mut data).is_err() {
            return None;
        }
        Some(data)
    }

    /// 源 writeChunk(x, z, chunkData)（:128-205）。
    pub fn write_chunk(&mut self, x: usize, z: usize, chunk_data: &[u8]) -> bool {
        let size = chunk_data.len() + 4;
        let offset = self.offsets[x + z * SECTOR_COLS] as usize;
        let sector_num = offset >> 8;
        let sector_count = offset & 0xff;
        // 源 :135：size/4096 + 1（即使整除也 +1）
        let sectors_needed = size / SECTOR_BYTES + 1;

        if sectors_needed > MAX_SECTORS_NEEDED {
            return false;
        }

        if sector_num != 0 && sector_count == sectors_needed {
            // 源 :143-146 原位覆盖
            return self.write_at(sector_num, chunk_data);
        }

        // 源 :151-155 释放旧扇区
        for i in 0..sector_count {
            self.sector_free.insert(sector_num + i, true);
        }

        // 源 :157-177 找 runLength >= sectors_needed 的空槽
        let mut slot = 0usize;
        let mut run_length = 0usize;
        let mut extend_file = false;
        while run_length < sectors_needed {
            match self.sector_free.get(&(slot + run_length)) {
                None => {
                    extend_file = true;
                    break;
                }
                Some(true) => {
                    run_length += 1;
                }
                Some(false) => {
                    slot = slot + run_length + 1;
                    run_length = 0;
                }
            }
        }

        if extend_file {
            // 源 :179-187 追加空扇区
            let Some(file) = self.file.as_mut() else {
                return false;
            };
            if file.seek(SeekFrom::End(0)).is_err() {
                return false;
            }
            let zeros = [0u8; SECTOR_BYTES];
            for i in 0..(sectors_needed - run_length) {
                if file.write_all(&zeros).is_err() {
                    return false;
                }
                self.sector_free.insert(slot + i, true);
            }
        }

        self.offsets[x + z * SECTOR_COLS] = ((slot << 8) | sectors_needed) as i32;
        // 源 :189-193 占用
        for i in 0..sectors_needed {
            self.sector_free.insert(slot + i, false);
        }

        // 源 :196 写数据
        if !self.write_at(slot, chunk_data) {
            return false;
        }

        // 源 :198-200 offset 表单条写回
        let Some(file) = self.file.as_mut() else {
            return false;
        };
        if file
            .seek(SeekFrom::Start(((x + z * SECTOR_COLS) * 4) as u64))
            .is_err()
        {
            return false;
        }
        let ob = self.offsets[x + z * SECTOR_COLS].to_le_bytes();
        file.write_all(&ob).is_ok()
    }

    /// 源 write(sector, chunkData)（:207-216）。
    fn write_at(&mut self, sector: usize, chunk_data: &[u8]) -> bool {
        let Some(file) = self.file.as_mut() else {
            return false;
        };
        if file
            .seek(SeekFrom::Start((sector * SECTOR_BYTES) as u64))
            .is_err()
        {
            return false;
        }
        let size = (chunk_data.len() + 4) as i32;
        if file.write_all(&size.to_le_bytes()).is_err() {
            return false;
        }
        file.write_all(chunk_data).is_ok()
    }
}
