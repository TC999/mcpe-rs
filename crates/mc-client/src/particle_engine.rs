//! 粒子引擎（源 client/particle/ParticleEngine.cpp）。
//!
//! 负责：按纹理桶分组的粒子列表、每 tick 推进与回收、破坏/裂纹粒子的生成。
//! 渲染分桶与相机基向量由调用方（粒子渲染层）负责。

use mc_core::random::Random;

use crate::particle::{Particle, ParticleKind, ParticleLevel, MISC_TEXTURE, TERRAIN_TEXTURE};

/// 源 ParticleEngine（ParticleEngine.h:16-52）。
#[derive(Debug, Clone)]
pub struct ParticleEngine {
    /// 4 个纹理桶（源 particles[4]）。
    pub particles: [Vec<Particle>; 4],
    /// 源 ParticleEngine::random（裂纹粒子的位置抖动）。
    pub random: Random,
}

impl Default for ParticleEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::too_many_arguments)]
impl ParticleEngine {
    /// 源构造（ParticleEngine.cpp:8-13）：只加载纹理，列表为空。
    pub fn new() -> Self {
        ParticleEngine {
            particles: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            random: Random::new(0),
        }
    }

    /// 源 ParticleEngine::add（:19-22）：按 getParticleTexture 分桶。
    pub fn add(&mut self, p: Particle) {
        let t = texture_slot(p.kind);
        self.particles[t].push(p);
    }

    /// 源 ParticleEngine::tick（ParticleEngine.cpp:23-37）：逐桶推进并删除 removed；
    /// 源 `LavaParticle::tick` 通过 `level->addParticle("smoke", ...)` 向 MISC 桶追加 smoke（本 tick 不再推进；PORT-NET-145）。
    /// 随机源经参数注入（源 `Entity::sharedRandom` / `Mth::_rand`）。
    pub fn tick_with_randoms<L: ParticleLevel>(
        &mut self,
        level: &L,
        shared: &mut Random,
        mth: &mut Random,
    ) {
        let mut new_smokes: Vec<Particle> = Vec::new();
        for list in self.particles.iter_mut() {
            let size = list.len();
            for p in list.iter_mut().take(size) {
                if p.kind == ParticleKind::Lava {
                    if let Some((x, y, z, xd, yd, zd)) = tick_lava_seeded(p, level, shared) {
                        new_smokes.push(Particle::smoke(x, y, z, xd, yd, zd, 1.0, shared, mth));
                    }
                } else {
                    tick_one(p, level);
                }
            }
            list.retain(|p| !p.removed);
        }
        if !new_smokes.is_empty() {
            self.particles[MISC_TEXTURE].extend(new_smokes);
        }
    }

    /// 兼容入口（无共享随机注入；Lava 的 smoke 生成用固定种子 0 的共享随机，确定性差异登记）。
    pub fn tick<L: ParticleLevel>(&mut self, level: &L) {
        let mut shared = Random::new(0);
        let mut mth = Random::new(0);
        self.tick_with_randoms(level, &mut shared, &mut mth);
    }

    /// 源 ParticleEngine::clear：清空全部桶（setLevel 时调用）。
    pub fn clear(&mut self) {
        for list in self.particles.iter_mut() {
            list.clear();
        }
    }

    /// 源 ParticleEngine::destroy（:100-119）：破坏方块时生成 3×2×3 = 18 个碎屑。
    ///
    /// 源循环 yy 从 1 开始（不是 0），因此实际是 3×2×3 = 18 个粒子。
    #[allow(clippy::too_many_arguments)]
    pub fn destroy<L: ParticleLevel>(
        &mut self,
        level: &L,
        x: i32,
        y: i32,
        z: i32,
        shared: &mut Random,
        mth: &mut Random,
    ) {
        let tid = level.tile_at(x, y, z);
        if tid == 0 {
            return;
        }
        let data = level.data_at(x, y, z);
        let sd = 3;
        for xx in 0..sd {
            for yy in 1..sd {
                for zz in 0..sd {
                    let xp = x as f32 + (xx as f32 + 0.5) / sd as f32;
                    let yp = y as f32 + (yy as f32 + 0.5) / sd as f32;
                    let zp = z as f32 + (zz as f32 + 0.5) / sd as f32;
                    let mut p = Particle::new(
                        xp,
                        yp,
                        zp,
                        2.0 * (xp - x as f32 - 0.5),
                        2.0 * (yp - y as f32 - 0.5),
                        2.0 * (zp - z as f32 - 0.5),
                        shared,
                        mth,
                    );
                    make_terrain(&mut p, level, tid, data, x, y, z);
                    self.add(p);
                }
            }
        }
    }

    /// 源 ParticleEngine::crack（:121-139）：方块面裂纹粒子。
    pub fn crack<L: ParticleLevel>(
        &mut self,
        level: &L,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
        shared: &mut Random,
        mth: &mut Random,
    ) {
        let tid = level.tile_at(x, y, z);
        if tid == 0 {
            return;
        }
        let data = level.data_at(x, y, z);
        let r = 0.10f32;
        // 源用 tile->xx0..zz1（默认 0..1 的满格形状）
        let (xx0, yy0, zz0, xx1, yy1, zz1) = (0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32);
        let mut xp = x as f32 + self.random.next_float() * ((xx1 - xx0) - r * 2.0) + r + xx0;
        let mut yp = y as f32 + self.random.next_float() * ((yy1 - yy0) - r * 2.0) + r + yy0;
        let mut zp = z as f32 + self.random.next_float() * ((zz1 - zz0) - r * 2.0) + r + zz0;
        match face {
            0 => yp = y as f32 + yy0 - r,
            1 => yp = y as f32 + yy1 + r,
            2 => zp = z as f32 + zz0 - r,
            3 => zp = z as f32 + zz1 + r,
            4 => xp = x as f32 + xx0 - r,
            5 => xp = x as f32 + xx1 + r,
            _ => {}
        }
        let mut p = Particle::new(xp, yp, zp, 0.0, 0.0, 0.0, shared, mth);
        make_terrain(&mut p, level, tid, data, x, y, z);
        p.set_power(0.2);
        p.scale(0.6);
        self.add(p);
    }

    /// 源 `ParticleEngine::render`（ParticleEngine.cpp:40-72）的顶点生成。
    ///
    /// 按纹理桶分三个批次（MISC / TERRAIN / ITEM）；ENTITY_PARTICLE_TEXTURE
    /// 走 `renderLit`（不做相机剔除，另见 `render_lit`）。
    pub fn render<L: ParticleLevel>(
        &self,
        cam: &crate::particle_render::ParticleCamera,
        a: f32,
        level: &L,
    ) -> Vec<crate::hud_render::HudBatch> {
        let mut out: Vec<crate::hud_render::HudBatch> = Vec::new();
        for tt in 0..3 {
            let list = &self.particles[tt];
            if list.is_empty() {
                continue;
            }
            let texture = match tt {
                TERRAIN_TEXTURE => "terrain.png",
                crate::particle::ITEM_TEXTURE => "gui/items.png",
                _ => "particles.png",
            };
            let mut t = mc_render::tesselator::Tesselator::new();
            let mut verts = Vec::new();
            for p in list {
                verts.extend(p.render(&mut t, a, cam, level));
            }
            out.push(crate::hud_render::HudBatch { texture, verts });
        }
        out
    }

    /// 某纹理桶的粒子数。
    pub fn count(&self, slot: usize) -> usize {
        self.particles[slot].len()
    }

    /// 源 ParticleEngine::countParticles 的等价实现。
    pub fn count_particles(&self) -> String {
        let misc = self.particles[MISC_TEXTURE].len();
        let terrain = self.particles[TERRAIN_TEXTURE].len();
        format!("M {} T {}", misc, terrain)
    }
}

/// 源 Particle::getParticleTexture 的默认分桶：Terrain → 1，其余 → 0。
pub fn texture_slot(kind: ParticleKind) -> usize {
    match kind {
        ParticleKind::Terrain => TERRAIN_TEXTURE,
        ParticleKind::BreakingItem => crate::particle::ITEM_TEXTURE,
        _ => MISC_TEXTURE,
    }
}

/// 源 TerrainParticle 构造 + init（TerrainParticle.h:16-34）。
pub fn make_terrain<L: ParticleLevel>(
    p: &mut Particle,
    level: &L,
    tile: i32,
    data: i32,
    x: i32,
    y: i32,
    z: i32,
) {
    p.kind = ParticleKind::Terrain;
    p.tile = tile;
    p.tile_data = data;
    p.tex = tile_texture(tile, data);
    p.gravity = tile_gravity(tile);
    p.r_col = 0.6;
    p.g_col = 0.6;
    p.b_col = 0.6;
    p.size /= 2.0;
    // init：草方块不乘方块色（源 TerrainParticle.h:28）
    if tile != 2 {
        let col = tile_color(tile, level, x, y, z);
        p.r_col *= ((col >> 16) & 0xff) as f32 / 255.0;
        p.g_col *= ((col >> 8) & 0xff) as f32 / 255.0;
        p.b_col *= (col & 0xff) as f32 / 255.0;
    }
}

/// 源 Tile::getTexture(2, data) 的简化：取 tile 的侧面纹理（图集索引）。
///
/// 与 mc-client::tile_texture 的映射一致（PORT-CLIENT-071/091 已对拍）。
pub fn tile_texture(tile: i32, _data: i32) -> i32 {
    crate::tile_texture::tile_texture(tile as u8)
}

/// 源 Tile::gravity（Tile.cpp 的 init 默认 0；沙子/砂砾覆写为 0.02 量级）。
pub fn tile_gravity(tile: i32) -> f32 {
    match tile {
        12 | 13 => 0.02,
        _ => 0.0,
    }
}

/// 源 Tile::getColor（Tile.cpp:617-620）：默认 0xffffff，草/叶/水按群系取色。
///
/// 这里只复刻默认值与草方块的固定偏移（群系取色属 levelgen 卡）。
pub fn tile_color<L: ParticleLevel>(tile: i32, _level: &L, _x: i32, _y: i32, _z: i32) -> i32 {
    match tile {
        // 草方块与高草的顶面颜色（源 GrassTile::getColor 的群系插值结果）
        2 => 0x91bd59,
        _ => 0xffffff,
    }
}

fn tick_one<L: ParticleLevel>(p: &mut Particle, level: &L) {
    match p.kind {
        ParticleKind::Smoke => tick_smoke(p, level),
        ParticleKind::Flame => tick_flame(p, level),
        ParticleKind::Lava => tick_lava(p, level),
        ParticleKind::Bubble => tick_bubble(p, level),
        ParticleKind::Crit => tick_crit(p, level),
        ParticleKind::RedDust => tick_red_dust(p, level),
        ParticleKind::Explode => tick_explode(p, level),
        _ => p.tick(level),
    }
}

/// 源 SmokeParticle::tick（SmokeParticle.h:43-66）。
fn tick_smoke<L: ParticleLevel>(p: &mut Particle, level: &L) {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    if p.age >= p.lifetime {
        p.removed = true;
    }
    p.age += 1;

    p.tex = 7 - p.age * 8 / p.lifetime;

    p.yd += 0.004;
    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    if p.y == p.yo {
        p.xd *= 1.1;
        p.zd *= 1.1;
    }
    p.xd *= 0.96;
    p.yd *= 0.96;
    p.zd *= 0.96;

    if p.on_ground {
        p.xd *= 0.7;
        p.zd *= 0.7;
    }
}

/// 源 `CritParticle2` 构造（CritParticle2.h:15-36；PORT-NET-147）：构造末尾调用一次 `tick()`（故需 level）。
#[allow(clippy::too_many_arguments)]
pub fn make_crit<L: ParticleLevel>(
    x: f32,
    y: f32,
    z: f32,
    xa: f32,
    ya: f32,
    za: f32,
    scale: f32,
    shared: &mut Random,
    mth: &mut Random,
    level: &L,
) -> Particle {
    let mut p = Particle::new(x, y, z, 0.0, 0.0, 0.0, shared, mth);
    p.kind = ParticleKind::Crit;
    p.visible = true;
    p.xd *= 0.1;
    p.yd *= 0.1;
    p.zd *= 0.1;
    p.xd += xa * 0.4;
    p.yd += ya * 0.4;
    p.zd += za * 0.4;
    let c = mth.next_float() * 0.3 + 0.6;
    p.r_col = c;
    p.g_col = c;
    p.b_col = c;
    p.size *= 0.75;
    p.size *= scale;
    p.o_size = p.size;
    p.lifetime = (6.0 / (mth.next_float() * 0.8 + 0.6) * scale) as i32;
    p.no_physics = false;
    p.tex = 16 * 4 + 1;
    tick_crit(&mut p, level);
    p
}
/// 源 RedDustParticle::tick（RedDustParticle.h:53-80；PORT-NET-143）。
fn tick_red_dust<L: ParticleLevel>(p: &mut Particle, level: &L) {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    if p.age >= p.lifetime {
        p.removed = true;
    }
    p.age += 1;

    p.tex = 7 - p.age * 8 / p.lifetime;

    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    if p.y == p.yo {
        p.xd *= 1.1;
        p.zd *= 1.1;
    }
    p.xd *= 0.96;
    p.yd *= 0.96;
    p.zd *= 0.96;

    if p.on_ground {
        p.xd *= 0.7;
        p.zd *= 0.7;
    }
}
/// 源 ExplodeParticle::tick（ExplodeParticle.h:31-48；PORT-NET-146）。
fn tick_explode<L: ParticleLevel>(p: &mut Particle, level: &L) {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    if p.age >= p.lifetime {
        p.removed = true;
    }
    p.age += 1;

    p.tex = 7 - p.age * 8 / p.lifetime;

    p.yd += 0.004;
    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    p.xd *= 0.90;
    p.yd *= 0.90;
    p.zd *= 0.90;

    if p.on_ground {
        p.xd *= 0.7;
        p.zd *= 0.7;
    }
}
/// 源 FlameParticle::tick（FlameParticle.h:53-71）。
fn tick_flame<L: ParticleLevel>(p: &mut Particle, level: &L) {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    if p.age >= p.lifetime {
        p.removed = true;
    }
    p.age += 1;

    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    p.xd *= 0.96;
    p.yd *= 0.96;
    p.zd *= 0.96;

    if p.on_ground {
        p.xd *= 0.7;
        p.zd *= 0.7;
    }
}

/// 源 `LavaParticle::tick`（LavaParticle.h:41-60）带 `sharedRandom` 版本：返回要生成的 smoke 参数
/// `(x,y,z,xd,yd,zd)`（源 `if (sharedRandom.nextFloat() > age/lifetime) level->addParticle(smoke, x,y,z,xd,yd,zd)`，
/// 在 `yd -= 0.03; move(...)` 之前取值；PORT-NET-145）。
fn tick_lava_seeded<L: ParticleLevel>(
    p: &mut Particle,
    level: &L,
    shared: &mut Random,
) -> Option<(f32, f32, f32, f32, f32, f32)> {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    if p.age >= p.lifetime {
        p.removed = true;
    }
    p.age += 1;

    let odds = p.age as f32 / p.lifetime as f32;
    let spawn = if shared.next_float() > odds {
        Some((p.x, p.y, p.z, p.xd, p.yd, p.zd))
    } else {
        None
    };

    p.yd -= 0.03;
    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    p.xd *= 0.999;
    p.yd *= 0.999;
    p.zd *= 0.999;

    if p.on_ground {
        p.xd *= 0.7;
        p.zd *= 0.7;
    }
    spawn
}
/// 源 LavaParticle::tick（LavaParticle.h:41-60）。
fn tick_lava<L: ParticleLevel>(p: &mut Particle, level: &L) {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    if p.age >= p.lifetime {
        p.removed = true;
    }
    p.age += 1;

    p.yd -= 0.03;
    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    p.xd *= 0.999;
    p.yd *= 0.999;
    p.zd *= 0.999;

    if p.on_ground {
        p.xd *= 0.7;
        p.zd *= 0.7;
    }
}

/// 源 BubbleParticle::tick（BubbleParticle.h:34-48）。
fn tick_bubble<L: ParticleLevel>(p: &mut Particle, level: &L) {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    p.yd += 0.002;
    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    p.xd *= 0.85;
    p.yd *= 0.85;
    p.zd *= 0.85;

    let m = level.material_at(
        mc_core::mth::floor(p.x),
        mc_core::mth::floor(p.y),
        mc_core::mth::floor(p.z),
    );
    if m != mc_world::material::materials::WATER {
        p.removed = true;
    }

    p.lifetime -= 1;
    if p.lifetime <= 0 {
        p.removed = true;
    }
}

/// 源 CritParticle2::tick（CritParticle2.h:48-68）。
fn tick_crit<L: ParticleLevel>(p: &mut Particle, level: &L) {
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;

    if p.age >= p.lifetime {
        p.removed = true;
    }
    p.age += 1;

    let (xa, ya, za) = (p.xd, p.yd, p.zd);
    p.move_particle(level, xa, ya, za);
    p.g_col *= 0.96;
    p.b_col *= 0.9;

    p.xd *= 0.70;
    p.yd *= 0.70;
    p.zd *= 0.70;
    p.yd -= 0.02;

    if p.on_ground {
        p.xd *= 0.7;
        p.zd *= 0.7;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destroy_makes_18_particles() {
        struct L;
        impl mc_world::collision::CollisionLevel for L {
            fn get_tile(&self, _x: i32, _y: i32, _z: i32) -> u8 {
                1
            }
            fn has_chunk_at(&self, _x: i32, _y: i32, _z: i32) -> bool {
                true
            }
        }
        impl ParticleLevel for L {
            fn brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
                1.0
            }
            fn material_at(&self, _x: i32, _y: i32, _z: i32) -> mc_world::material::Material {
                mc_world::material::materials::STONE
            }
            fn tile_at(&self, _x: i32, _y: i32, _z: i32) -> i32 {
                1
            }
            fn data_at(&self, _x: i32, _y: i32, _z: i32) -> i32 {
                0
            }
        }
        let mut e = ParticleEngine::new();
        let mut shared = Random::new(1);
        let mut mth = Random::new(2);
        e.destroy(&L, 0, 0, 0, &mut shared, &mut mth);
        assert_eq!(e.count(TERRAIN_TEXTURE), 18);
        assert_eq!(e.count(MISC_TEXTURE), 0);
    }

    #[test]
    fn destroy_skips_air() {
        struct Air;
        impl mc_world::collision::CollisionLevel for Air {
            fn get_tile(&self, _x: i32, _y: i32, _z: i32) -> u8 {
                0
            }
            fn has_chunk_at(&self, _x: i32, _y: i32, _z: i32) -> bool {
                true
            }
        }
        impl ParticleLevel for Air {
            fn brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
                1.0
            }
            fn material_at(&self, _x: i32, _y: i32, _z: i32) -> mc_world::material::Material {
                mc_world::material::materials::AIR
            }
            fn tile_at(&self, _x: i32, _y: i32, _z: i32) -> i32 {
                0
            }
            fn data_at(&self, _x: i32, _y: i32, _z: i32) -> i32 {
                0
            }
        }
        let mut e = ParticleEngine::new();
        let mut shared = Random::new(1);
        let mut mth = Random::new(2);
        e.destroy(&Air, 0, 0, 0, &mut shared, &mut mth);
        assert_eq!(e.count(TERRAIN_TEXTURE), 0);
    }
}
