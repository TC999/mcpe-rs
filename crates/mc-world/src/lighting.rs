//! 光照传播（源 Level.cpp:1789-1868 updateLights / LightUpdate.cpp / LevelChunk.cpp:154-243, 379-403）。
//!
//! 含：亮度层读写、天空光/方块光 BFS 队列与合并、heightmap 计算。

use crate::data_layer::{CHUNK_WIDTH, LEVEL_HEIGHT};
use crate::level::Level;
use crate::tile_table;

/// 源 LightLayer（world/level/LightLayer.h）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightLayer {
    Sky,
    Block,
}

impl LightLayer {
    /// 源 LightLayer::surrounding（Sky=15 / Block=0）。
    pub fn surrounding(self) -> i32 {
        match self {
            LightLayer::Sky => 15,
            LightLayer::Block => 0,
        }
    }
}

/// 源 Tile::lightBlock[]：`-1` 表示未显式设置（由 `isSolidRender()` 派生 255/0）。
pub fn tile_light_block(id: u8) -> i32 {
    if id == 0 {
        return 0;
    }
    match tile_table::tile(id) {
        Some(t) if t.light_block >= 0 => t.light_block,
        Some(_) if tile_table::is_solid(id) => 255,
        Some(_) => 0,
        None => 0,
    }
}

/// 源 Tile::lightEmission[]。
pub fn tile_light_emission(id: u8) -> i32 {
    tile_table::tile(id).map(|t| t.light_emission).unwrap_or(0)
}

/// 源 Dimension::updateLightRamp（Dimension.cpp:72）。
pub const AMBIENT_LIGHT: f32 = 0.05;

pub fn brightness_ramp(i: usize) -> f32 {
    let v = 1.0 - i as f32 / 16.0;
    ((1.0 - v) / (v * 3.0 + 1.0)) * (1.0 - AMBIENT_LIGHT) + AMBIENT_LIGHT * 3.0
}

/// 源 LightUpdate（LightUpdate.cpp:42-63）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightUpdate {
    pub layer: LightLayer,
    pub x0: i32,
    pub y0: i32,
    pub z0: i32,
    pub x1: i32,
    pub y1: i32,
    pub z1: i32,
}

impl LightUpdate {
    pub fn new(layer: LightLayer, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> Self {
        LightUpdate {
            layer,
            x0,
            y0,
            z0,
            x1,
            y1,
            z1,
        }
    }

    /// 源 expandToContain（LightUpdate.cpp:161-194）。
    pub fn expand_to_contain(
        &mut self,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
    ) -> bool {
        if x0 >= self.x0
            && y0 >= self.y0
            && z0 >= self.z0
            && x1 <= self.x1
            && y1 <= self.y1
            && z1 <= self.z1
        {
            return true;
        }
        let r = 1;
        if x0 >= self.x0 - r
            && y0 >= self.y0 - r
            && z0 >= self.z0 - r
            && x1 <= self.x1 + r
            && y1 <= self.y1 + r
            && z1 <= self.z1 + r
        {
            let xs = self.x1 - self.x0;
            let ys = self.y1 - self.y0;
            let zs = self.z1 - self.z0;
            let nx0 = x0.min(self.x0);
            let ny0 = y0.min(self.y0);
            let nz0 = z0.min(self.z0);
            let nx1 = x1.max(self.x1);
            let ny1 = y1.max(self.y1);
            let nz1 = z1.max(self.z1);
            let os = xs * ys * zs;
            let ns = (nx1 - nx0) * (ny1 - ny0) * (nz1 - nz0);
            if ns - os <= 2 {
                self.x0 = nx0;
                self.y0 = ny0;
                self.z0 = nz0;
                self.x1 = nx1;
                self.y1 = ny1;
                self.z1 = nz1;
                return true;
            }
        }
        false
    }
}

/// 源 ILevel 需要的亮度查询（由 Level 实现）。
pub trait LightLevel {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32;
    fn get_brightness(&self, layer: LightLayer, x: i32, y: i32, z: i32) -> i32;
    fn set_brightness(&mut self, layer: LightLayer, x: i32, y: i32, z: i32, v: i32);
    fn is_sky_lit(&self, x: i32, y: i32, z: i32) -> bool;
    fn has_chunks_at(&self, x: i32, y: i32, z: i32, r: i32) -> bool;
    fn chunk_is_empty(&self, cx: i32, cz: i32) -> bool;
    /// 源 Level::updateLightIfOtherThan（Level.cpp:795-810）。
    fn update_light_if_other_than(
        &mut self,
        layer: LightLayer,
        x: i32,
        y: i32,
        z: i32,
        expected: i32,
    );
}

impl LightLevel for Level {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_tile(self, x, y, z)
    }
    fn get_brightness(&self, layer: LightLayer, x: i32, y: i32, z: i32) -> i32 {
        self.get_light_brightness(layer, x, y, z)
    }
    fn set_brightness(&mut self, layer: LightLayer, x: i32, y: i32, z: i32, v: i32) {
        self.set_light_brightness(layer, x, y, z, v)
    }
    fn is_sky_lit(&self, x: i32, y: i32, z: i32) -> bool {
        self.is_sky_lit_at(x, y, z)
    }
    fn has_chunks_at(&self, x: i32, y: i32, z: i32, r: i32) -> bool {
        self.has_chunks_at(x, y, z, r)
    }
    fn chunk_is_empty(&self, cx: i32, cz: i32) -> bool {
        match self.chunks.get(&(cx, cz)) {
            Some(c) => c.data.blocks.iter().all(|&b| b == 0),
            None => true,
        }
    }
    fn update_light_if_other_than(
        &mut self,
        layer: LightLayer,
        x: i32,
        y: i32,
        z: i32,
        expected: i32,
    ) {
        Level::update_light_if_other_than(self, layer, x, y, z, expected)
    }
}

/// 源 LightUpdate::update（LightUpdate.cpp:65-159）。
pub fn apply_light_update<L: LightLevel>(level: &mut L, update: &LightUpdate) {
    let xd = update.x1 - update.x0 + 1;
    let yd = update.y1 - update.y0 + 1;
    let zd = update.z1 - update.z0 + 1;
    let size = xd * yd * zd;
    if size > 16 * 16 * 128 {
        return;
    }
    let mut y0 = update.y0;
    let mut y1 = update.y1;
    // 源 LightUpdate::update 的 lastxc/lastzc/lastOk 缓存（LightUpdate.cpp:77-99）
    let mut last_chunk: Option<(i32, i32, bool)> = None;
    for x in update.x0..=update.x1 {
        for z in update.z0..=update.z1 {
            let cx = x >> 4;
            let cz = z >> 4;
            let ok = match last_chunk {
                Some((lcx, lcz, ok)) if lcx == cx && lcz == cz => ok,
                _ => {
                    let ok = level.has_chunks_at(x, 0, z, 1) && !level.chunk_is_empty(cx, cz);
                    last_chunk = Some((cx, cz, ok));
                    ok
                }
            };
            if !ok {
                continue;
            }
            if y0 < 0 {
                y0 = 0;
            }
            if y1 >= LEVEL_HEIGHT {
                y1 = LEVEL_HEIGHT - 1;
            }
            for y in y0..=y1 {
                let old = level.get_brightness(update.layer, x, y, z);
                let tile = level.get_tile(x, y, z);
                let mut block = tile_light_block(tile as u8);
                if block == 0 {
                    block = 1;
                }
                let emit = match update.layer {
                    LightLayer::Sky => {
                        if level.is_sky_lit(x, y, z) {
                            15
                        } else {
                            0
                        }
                    }
                    LightLayer::Block => tile_light_emission(tile as u8),
                };
                let target = if block >= 15 && emit == 0 {
                    0
                } else {
                    let d0 = level.get_brightness(update.layer, x - 1, y, z);
                    let d1 = level.get_brightness(update.layer, x + 1, y, z);
                    let d2 = level.get_brightness(update.layer, x, y - 1, z);
                    let d3 = level.get_brightness(update.layer, x, y + 1, z);
                    let d4 = level.get_brightness(update.layer, x, y, z - 1);
                    let d5 = level.get_brightness(update.layer, x, y, z + 1);
                    let mut target = d0.max(d1).max(d2).max(d3).max(d4).max(d5) - block;
                    if target < 0 {
                        target = 0;
                    }
                    if emit > target {
                        target = emit;
                    }
                    target
                };
                if old != target {
                    level.set_brightness(update.layer, x, y, z, target);
                    let t = (target - 1).max(0);
                    // 源只对 -x/-y/-z 恒定更新，+x/+y/+z 仅在区域边界更新
                    level.update_light_if_other_than(update.layer, x - 1, y, z, t);
                    level.update_light_if_other_than(update.layer, x, y - 1, z, t);
                    level.update_light_if_other_than(update.layer, x, y, z - 1, t);
                    if x + 1 >= update.x1 {
                        level.update_light_if_other_than(update.layer, x + 1, y, z, t);
                    }
                    if y + 1 >= update.y1 {
                        level.update_light_if_other_than(update.layer, x, y + 1, z, t);
                    }
                    if z + 1 >= update.z1 {
                        level.update_light_if_other_than(update.layer, x, y, z + 1, t);
                    }
                }
            }
        }
    }
}

/// 源 LevelChunk::recalcHeightmapOnly（LevelChunk.cpp:154-168）。
pub fn recalc_heightmap(blocks: &[u8]) -> [u8; 256] {
    let mut heightmap = [0u8; 256];
    for x in 0..CHUNK_WIDTH {
        for z in 0..CHUNK_WIDTH {
            let mut y = LEVEL_HEIGHT - 1;
            let p = (x << 11) | (z << 7);
            while y > 0 && tile_light_block(blocks[(p + y - 1) as usize]) == 0 {
                y -= 1;
            }
            heightmap[(z << 4 | x) as usize] = y as u8;
        }
    }
    heightmap
}
