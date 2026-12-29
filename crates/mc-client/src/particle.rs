//! 粒子系统（源 client/particle/）。
//!
//! # 范围
//!
//! 源 ParticleEngine + Particle 及其 6 个子类（Terrain/Smoke/Flame/Lava/Bubble/Splash）。
//! 这里只移植**纯逻辑**：位置/速度积分、生命周期、颜色与大小演化、渲染四边形。
//! Entity::move 的碰撞求解复用 mc_world::entity_move（源 Particle 继承 Entity，
//! 因此 noPhysics 分支与实体完全一致）。
//!
//! # 与源的关键差异（登记）
//!
//! - 源用全局静态 Mth::_rand（Mth.cpp:84）与 Entity::sharedRandom 两个时间播种的随机源，
//!   **跨进程不可复现**。本实现把两者显式注入（shared / mth），以便 golden 对拍
//!   （差异登记 D-7，与 PORT-WORLD-039 的 sharedRandom 处理一致）。
//! - 源 Particle::render 用 xOff/yOff/zOff 静态偏移（相机插值位置），本实现作为参数传入，
//!   语义相同。
//! - 源 ParticleEngine::tick 在遍历中 erase + delete；这里用 Vec::retain 等价实现
//!   （顺序与「原地删除」一致：被删元素不影响后续元素的下标）。

use mc_core::random::Random;
use mc_render::tesselator::Tesselator;

use crate::particle_render::{particle_quad, ParticleCamera};

/// 源 ParticleEngine::MISC_TEXTURE（ParticleEngine.h:19）。
pub const MISC_TEXTURE: usize = 0;
/// 源 ParticleEngine::TERRAIN_TEXTURE（:20）。
pub const TERRAIN_TEXTURE: usize = 1;
/// 源 ParticleEngine::ITEM_TEXTURE（:21）。
pub const ITEM_TEXTURE: usize = 2;
/// 源 ParticleEngine::ENTITY_PARTICLE_TEXTURE（:22）。
pub const ENTITY_PARTICLE_TEXTURE: usize = 3;
/// 源 ParticleEngine::TEXTURE_COUNT（:24）。
pub const TEXTURE_COUNT: usize = 4;

/// 粒子子类（源各类的虚函数分派点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleKind {
    /// 源 Particle 本体。
    Base,
    /// 源 TerrainParticle（方块破坏碎屑）。
    Terrain,
    /// 源 SmokeParticle。
    Smoke,
    /// 源 FlameParticle。
    Flame,
    /// 源 LavaParticle。
    Lava,
    /// 源 BubbleParticle。
    Bubble,
    /// 源 SplashParticle（继承 WaterDropParticle）。
    Splash,
    /// 源 CritParticle2。
    Crit,
    /// 源 RedDustParticle（PORT-NET-143：Obsidian/RedStoneOre animateTick 的 reddust 粒子）。
    RedDust,
    /// 源 ExplodeParticle（PORT-NET-146：LevelRenderer "explode" 粒子）。
    Explode,
    /// 源 BreakingItemParticle（PORT-NET-147："iconcrack"/"snowballpoof"，ITEM_TEXTURE 桶）。
    BreakingItem,
}

/// 源 Particle 的公共状态（Particle.h:36-43）+ Entity 的几何子集。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    /// 当前位置与上一 tick 位置（源 Entity::x/y/z、xo/yo/zo）。
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub xo: f32,
    pub yo: f32,
    pub zo: f32,
    /// 速度（源 Entity::xd/yd/zd）。
    pub xd: f32,
    pub yd: f32,
    pub zd: f32,
    /// 源 Particle::tex。
    pub tex: i32,
    /// 源 Particle::uo/vo（纹理抖动偏移）。
    pub uo: f32,
    pub vo: f32,
    /// 源 Particle::age / lifetime。
    pub age: i32,
    pub lifetime: i32,
    /// 源 Particle::size。
    pub size: f32,
    /// 源 `Entity::bbWidth`/`bbHeight`（源 Particle::setSize 默认 0.2×0.2；PORT-NET-148）。
    pub bb_width: f32,
    pub bb_height: f32,
    /// 源 Particle::gravity。
    pub gravity: f32,
    /// 源 Particle::rCol/gCol/bCol。
    pub r_col: f32,
    pub g_col: f32,
    pub b_col: f32,
    /// 源 Entity::onGround。
    pub on_ground: bool,
    /// 源 Entity::noPhysics。
    pub no_physics: bool,
    /// 源 Entity::removed。
    pub removed: bool,
    /// 子类类型（决定 tick/render 的分派）。
    pub kind: ParticleKind,
    /// SmokeParticle/FlameParticle/LavaParticle/CritParticle2 的 oSize（普通粒子不用）。
    pub o_size: f32,
    /// CritParticle2::visible（其它子类不使用）。
    pub visible: bool,
    /// TerrainParticle 使用的 tile id（其它子类不使用）。
    pub tile: i32,
    /// TerrainParticle 使用的 tile data（其它子类不使用）。
    pub tile_data: i32,
}

impl Particle {
    /// 源 Particle::Particle(level, x, y, z, xa, ya, za)（Particle.cpp:8-37）。
    ///
    /// shared 对应源 Entity::sharedRandom，mth 对应源 Mth::_rand
    /// （Mth::random() → _rand.nextFloat()）。
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle {
            x,
            y,
            z,
            xo: x,
            yo: y,
            zo: z,
            xd: 0.0,
            yd: 0.0,
            zd: 0.0,
            tex: 0,
            uo: 0.0,
            vo: 0.0,
            age: 0,
            lifetime: 0,
            size: 0.0,
            bb_width: 0.2,
            bb_height: 0.2,
            gravity: 0.0,
            r_col: 1.0,
            g_col: 1.0,
            b_col: 1.0,
            on_ground: false,
            no_physics: false,
            removed: false,
            kind: ParticleKind::Base,
            o_size: 0.0,
            visible: true,
            tile: 0,
            tile_data: 0,
        };
        // setSize(0.2f, 0.2f); heightOffset = bbHeight / 2
        p.xd = xa + (mth.next_float() * 2.0 - 1.0) * 0.4;
        p.yd = ya + (mth.next_float() * 2.0 - 1.0) * 0.4;
        p.zd = za + (mth.next_float() * 2.0 - 1.0) * 0.4;
        let speed = (mth.next_float() + mth.next_float() + 1.0) * 0.15;

        let dd = (p.xd * p.xd + p.yd * p.yd + p.zd * p.zd).sqrt();
        let mul = 0.4 * speed / dd;
        p.xd *= mul;
        p.yd = p.yd * mul + 0.1;
        p.zd *= mul;

        p.uo = shared.next_float() * 3.0;
        p.vo = shared.next_float() * 3.0;

        p.size = (shared.next_float() * 0.5 + 0.5) * 2.0;

        p.lifetime = (4.0 / (shared.next_float() * 0.9 + 0.1)) as i32;
        p
    }

    /// 源 `SmokeParticle` 构造（SmokeParticle.h:15-33；PORT-NET-143）。
    #[allow(clippy::too_many_arguments)]
    pub fn smoke(
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        scale: f32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle::new(x, y, z, 0.0, 0.0, 0.0, shared, mth);
        p.kind = ParticleKind::Smoke;
        p.xd *= 0.1;
        p.yd *= 0.1;
        p.zd *= 0.1;
        p.xd += xa;
        p.yd += ya;
        p.zd += za;
        let c = mth.next_float() * 0.5;
        p.r_col = c;
        p.g_col = c;
        p.b_col = c;
        p.size *= 0.75;
        p.size *= scale;
        p.o_size = p.size;
        p.lifetime = (scale * 8.0 / (mth.next_float() * 0.8 + 0.2)) as i32;
        p.no_physics = false;
        p
    }

    /// 源 `FlameParticle` 构造（FlameParticle.h:15-38；PORT-NET-143）。
    #[allow(clippy::too_many_arguments)]
    pub fn flame(
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle::new(x, y, z, xa, ya, za, shared, mth);
        p.kind = ParticleKind::Flame;
        p.xd = p.xd * 0.01 + xa;
        p.yd = p.yd * 0.01 + ya;
        p.zd = p.zd * 0.01 + za;
        p.x += (shared.next_float() - shared.next_float()) * 0.05;
        p.y += (shared.next_float() - shared.next_float()) * 0.05;
        p.z += (shared.next_float() - shared.next_float()) * 0.05;
        p.o_size = p.size;
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        p.lifetime = (8.0 / (mth.next_float() * 0.8 + 0.2)) as i32 + 4;
        p.no_physics = true;
        p.tex = 48;
        p
    }

    /// 源 `LavaParticle` 构造（LavaParticle.h:14-29；PORT-NET-143）。
    pub fn lava(x: f32, y: f32, z: f32, shared: &mut Random, mth: &mut Random) -> Self {
        let mut p = Particle::new(x, y, z, 0.0, 0.0, 0.0, shared, mth);
        p.kind = ParticleKind::Lava;
        p.xd *= 0.8;
        p.yd *= 0.8;
        p.zd *= 0.8;
        p.yd = shared.next_float() * 0.4 + 0.05;
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        p.size *= shared.next_float() * 2.0 + 0.2;
        p.o_size = p.size;
        p.lifetime = (16.0 / (mth.next_float() * 0.8 + 0.2)) as i32;
        p.no_physics = false;
        p.tex = 49;
        p
    }

    /// 源 `BreakingItemParticle` 7 参构造（BreakingItemParticle.h:19-30："iconcrack"；PORT-NET-147）。
    #[allow(clippy::too_many_arguments)]
    pub fn breaking_item(
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        icon: i32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle::breaking_item_init(x, y, z, icon, shared, mth);
        p.xd *= 0.1;
        p.yd *= 0.1;
        p.zd *= 0.1;
        p.xd += xa;
        p.yd += ya;
        p.zd += za;
        p
    }

    /// 源 `BreakingItemParticle` 5 参构造（BreakingItemParticle.h:14-17："snowballpoof"；PORT-NET-147）。
    pub fn breaking_item_static(
        x: f32,
        y: f32,
        z: f32,
        icon: i32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        Particle::breaking_item_init(x, y, z, icon, shared, mth)
    }

    fn breaking_item_init(
        x: f32,
        y: f32,
        z: f32,
        icon: i32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle::new(x, y, z, 0.0, 0.0, 0.0, shared, mth);
        p.kind = ParticleKind::BreakingItem;
        p.tex = icon;
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        // 源 `gravity = Tile::snow->gravity`（Tile 构造默认 gravity=1.0f；SnowTile 未覆写）
        p.gravity = 1.0;
        p.size /= 2.0;
        p
    }
    /// 源 `BubbleParticle` 构造（BubbleParticle.h:15-33；PORT-NET-147）。
    #[allow(clippy::too_many_arguments)]
    pub fn bubble(
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle::new(x, y, z, xa, ya, za, shared, mth);
        p.kind = ParticleKind::Bubble;
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        p.tex = 32;
        // 源 `setSize(0.02f, 0.02f)`（只改 bb 宽高；size 仍为 Particle ctor 值）
        p.bb_width = 0.02;
        p.bb_height = 0.02;
        p.size *= shared.next_float() * 0.6 + 0.2;
        p.xd = xa * 0.2 + (mth.next_float() * 2.0 - 1.0) * 0.02;
        p.yd = ya * 0.2 + (mth.next_float() * 2.0 - 1.0) * 0.02;
        p.zd = za * 0.2 + (mth.next_float() * 2.0 - 1.0) * 0.02;
        p.lifetime = (8.0 / (mth.next_float() * 0.8 + 0.2)) as i32;
        p
    }
    /// 源 `ExplodeParticle` 构造（ExplodeParticle.h:15-29；PORT-NET-146）。
    #[allow(clippy::too_many_arguments)]
    pub fn explode(
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle::new(x, y, z, xa, ya, za, shared, mth);
        p.kind = ParticleKind::Explode;
        p.xd = xa + (mth.next_float() * 2.0 - 1.0) * 0.05;
        p.yd = ya + (mth.next_float() * 2.0 - 1.0) * 0.05;
        p.zd = za + (mth.next_float() * 2.0 - 1.0) * 0.05;
        let c = shared.next_float() * 0.3 + 0.7;
        p.r_col = c;
        p.g_col = c;
        p.b_col = c;
        p.size = shared.next_float() * shared.next_float() * 6.0 + 1.0;
        p.lifetime = (16.0 / (shared.next_float() * 0.8 + 0.2)) as i32 + 2;
        p
    }
    /// 源 `RedDustParticle` 构造（RedDustParticle.h:15-43；PORT-NET-143）。
    #[allow(clippy::too_many_arguments)]
    pub fn red_dust(
        x: f32,
        y: f32,
        z: f32,
        mut r_col: f32,
        g_col: f32,
        b_col: f32,
        scale: f32,
        shared: &mut Random,
        mth: &mut Random,
    ) -> Self {
        let mut p = Particle::new(x, y, z, 0.0, 0.0, 0.0, shared, mth);
        p.kind = ParticleKind::RedDust;
        p.xd *= 0.1;
        p.yd *= 0.1;
        p.zd *= 0.1;
        if r_col == 0.0 {
            r_col = 1.0;
        }
        let brr = mth.next_float() * 0.4 + 0.6;
        p.r_col = (mth.next_float() * 0.2 + 0.8) * r_col * brr;
        p.g_col = (mth.next_float() * 0.2 + 0.8) * g_col * brr;
        p.b_col = (mth.next_float() * 0.2 + 0.8) * b_col * brr;
        p.size *= 0.75;
        p.size *= scale;
        p.o_size = p.size;
        p.lifetime = (8.0 / (mth.next_float() * 0.8 + 0.2)) as i32;
        p.lifetime = (p.lifetime as f32 * scale) as i32;
        p.no_physics = false;
        p
    }
    /// 源 Particle::setPower（Particle.cpp:39-45）。
    pub fn set_power(&mut self, power: f32) -> &mut Self {
        self.xd *= power;
        self.yd = (self.yd - 0.1) * power + 0.1;
        self.zd *= power;
        self
    }

    /// 源 Particle::scale（Particle.cpp:47-52）：`setSize(0.2*scale, 0.2*scale); size *= scale;`。
    pub fn scale(&mut self, scale: f32) -> &mut Self {
        self.bb_width = 0.2 * scale;
        self.bb_height = 0.2 * scale;
        self.size *= scale;
        self
    }

    /// 源 Particle::tick（Particle.cpp:54-72）。
    pub fn tick<L: ParticleLevel>(&mut self, level: &L) {
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;

        if self.age >= self.lifetime {
            self.removed = true;
        }
        self.age += 1;

        self.yd -= 0.04 * self.gravity;
        let (xa, ya, za) = (self.xd, self.yd, self.zd);
        self.move_particle(level, xa, ya, za);
        self.xd *= 0.98;
        self.yd *= 0.98;
        self.zd *= 0.98;

        if self.on_ground {
            self.xd *= 0.7;
            self.zd *= 0.7;
        }
    }

    /// 源 Entity::move（Entity.cpp:137-147）在粒子上的语义：走 entity_move 的几何求解。
    pub fn move_particle<L: ParticleLevel>(&mut self, level: &L, xa: f32, ya: f32, za: f32) {
        let w = self.bb_width / 2.0;
        let h = self.bb_height / 2.0;
        let mut state = mc_world::entity_move::EntityState {
            bb: mc_world::phys::AABB::new(
                self.x - w,
                self.y - h,
                self.z - w,
                self.x + w,
                self.y + h,
                self.z + w,
            ),
            x: self.x,
            y: self.y,
            z: self.z,
            height_offset: 0.0,
            y_slide_offset: 0.0,
            foot_size: 0.0,
            slide: true,
            no_physics: self.no_physics,
            is_stuck_in_web: false,
            on_ground: self.on_ground,
        };
        let r = mc_world::entity_move::entity_move(level, &mut state, xa, ya, za, false);
        self.x = state.x;
        self.y = state.y;
        self.z = state.z;
        self.on_ground = state.on_ground;
        if r.clear_xd {
            self.xd = 0.0;
        }
        if r.clear_yd {
            self.yd = 0.0;
        }
        if r.clear_zd {
            self.zd = 0.0;
        }
    }

    /// 源 Particle::render 的亮度：getBrightness(a)。
    ///
    /// Flame/Lava 覆写为常量 1（FlameParticle.h:41-51、LavaParticle.h:31-33）。
    pub fn brightness<L: ParticleLevel>(&self, level: &L) -> f32 {
        match self.kind {
            ParticleKind::Flame | ParticleKind::Lava => 1.0,
            _ => level.brightness(
                mc_core::mth::floor(self.x),
                mc_core::mth::floor(self.y),
                mc_core::mth::floor(self.z),
            ),
        }
    }

    /// 源 Particle::render（Particle.cpp:74-94）的四边形。
    pub fn render<L: ParticleLevel>(
        &self,
        t: &mut Tesselator,
        a: f32,
        cam: &ParticleCamera,
        level: &L,
    ) -> Vec<mc_render::tesselator::Vertex> {
        if !self.visible {
            return Vec::new();
        }
        let br = self.brightness(level);
        let (u0, v0, u1, v1) = match self.kind {
            ParticleKind::Terrain | ParticleKind::BreakingItem => {
                terrain_uv(self.tex, self.uo, self.vo)
            }
            _ => base_uv(self.tex),
        };
        // 源各粒子子类 render 内的尺寸演化（PORT-NET-144）：
        // Smoke/RedDust：`size = oSize * clamp((age+a)/lifetime*32, 0, 1)`；
        // Flame：`oSize * (1 - s*s*0.5)`；Lava：`oSize * (1 - s*s)`（s=(age+a)/lifetime）。
        let size = match self.kind {
            ParticleKind::Smoke | ParticleKind::RedDust | ParticleKind::Crit => {
                // 源 SmokeParticle.h:36-42 / RedDustParticle.h:45-51 / CritParticle2.h:38-45 同一公式
                let l = (((self.age as f32 + a) / self.lifetime as f32) * 32.0).clamp(0.0, 1.0);
                self.o_size * l
            }
            ParticleKind::Flame => {
                let s = (self.age as f32 + a) / self.lifetime as f32;
                self.o_size * (1.0 - s * s * 0.5)
            }
            ParticleKind::Lava => {
                let s = (self.age as f32 + a) / self.lifetime as f32;
                self.o_size * (1.0 - s * s)
            }
            _ => self.size,
        };
        particle_quad(
            t,
            cam,
            a,
            (self.x, self.y, self.z),
            (self.xo, self.yo, self.zo),
            size,
            (self.r_col * br, self.g_col * br, self.b_col * br),
            (u0, v0, u1, v1),
        )
    }
}

/// 源 Particle::render 的 UV（Particle.cpp:76-79）：0.999f / 16 收缩。
pub fn base_uv(tex: i32) -> (f32, f32, f32, f32) {
    // 源：float u0 = (tex % 16) / 16.0f; float u1 = u0 + 0.999f / 16.0f;
    // 逐条 mul/add 与 C++ 保持一致（03 §7：常数用原字面量）。
    let u0 = (tex % 16) as f32 / 16.0f32;
    let u1 = u0 + 0.999f32 / 16.0f32;
    let v0 = (tex / 16) as f32 / 16.0f32;
    let v1 = v0 + 0.999f32 / 16.0f32;
    (u0, v0, u1, v1)
}

/// 源 TerrainParticle::render 的 UV（TerrainParticle.h:41-44）：
/// 在 tile 内再按 uo/vo / 4 抖动，步长 0.999/16/4。
pub fn terrain_uv(tex: i32, uo: f32, vo: f32) -> (f32, f32, f32, f32) {
    // 源：float u0 = ((tex & 15) + uo / 4.0f) / 16.0f;
    //     float u1 = u0 + 0.999f / 16.0f / 4;
    let u0 = ((tex & 15) as f32 + uo / 4.0f32) / 16.0f32;
    let u1 = u0 + 0.999f32 / 16.0f32 / 4.0f32;
    let v0 = ((tex >> 4) as f32 + vo / 4.0f32) / 16.0f32;
    let v1 = v0 + 0.999f32 / 16.0f32 / 4.0f32;
    (u0, v0, u1, v1)
}

/// 粒子需要的 Level 查询（避免让整个粒子模块依赖具体 Level）。
///
/// 注意 trait 不带 `?Sized`：`mc_world::entity_move::entity_move` 要求
/// `L: CollisionLevel`（隐式 Sized），因此这里用泛型参数而非 `dyn`。
pub trait ParticleLevel: mc_world::collision::CollisionLevel {
    /// 源 Level::getBrightness。
    fn brightness(&self, x: i32, y: i32, z: i32) -> f32;
    /// 源 Level::getMaterial（Bubble 粒子用）。
    fn material_at(&self, x: i32, y: i32, z: i32) -> mc_world::material::Material;
    /// 源 Level::getTile 的 id（Terrain 粒子取色用）。
    fn tile_at(&self, x: i32, y: i32, z: i32) -> i32;
    /// 源 Level::getData。
    fn data_at(&self, x: i32, y: i32, z: i32) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_uv_matches_source_shrink() {
        let (u0, v0, u1, _v1) = base_uv(0);
        assert_eq!(u0, 0.0);
        assert_eq!(v0, 0.0);
        assert_eq!(u1, 0.999 / 16.0);
        let (u0, v0, u1, _v1) = base_uv(17);
        assert_eq!(u0, 1.0 / 16.0);
        assert_eq!(v0, 1.0 / 16.0);
        assert_eq!(u1, 1.0 / 16.0 + 0.999 / 16.0);
    }

    #[test]
    fn terrain_uv_uses_quarter_tile_step() {
        let (u0, v0, u1, v1) = terrain_uv(3, 0.0, 0.0);
        assert_eq!(u0, 3.0 / 16.0);
        assert_eq!(v0, 0.0);
        assert_eq!(u1, 3.0 / 16.0 + 0.999 / 16.0 / 4.0);
        assert_eq!(v1, 0.999 / 16.0 / 4.0);
        let (u0, _v0, _u1, _v1) = terrain_uv(3, 2.0, 0.0);
        assert_eq!(u0, (3.0 + 0.5) / 16.0);
    }

    #[test]
    fn texture_slot_constants_match_source() {
        assert_eq!(MISC_TEXTURE, 0);
        assert_eq!(TERRAIN_TEXTURE, 1);
        assert_eq!(ITEM_TEXTURE, 2);
        assert_eq!(ENTITY_PARTICLE_TEXTURE, 3);
        assert_eq!(TEXTURE_COUNT, 4);
    }

    #[test]
    fn particle_scale_updates_bb_and_size() {
        let mut shared = Random::new(1);
        let mut mth = Random::new(2);
        let mut p = Particle::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, &mut shared, &mut mth);
        let size = p.size;
        p.scale(0.6);
        assert!((p.bb_width - 0.12).abs() < 1e-6);
        assert!((p.bb_height - 0.12).abs() < 1e-6);
        assert!((p.size - size * 0.6).abs() < 1e-6);
    }

    #[test]
    fn bubble_sets_small_bb_and_breaking_item_gravity() {
        let mut shared = Random::new(1);
        let mut mth = Random::new(2);
        let b = Particle::bubble(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, &mut shared, &mut mth);
        assert_eq!((b.bb_width, b.bb_height), (0.02, 0.02));
        assert_eq!(b.kind, ParticleKind::Bubble);
        let it = Particle::breaking_item(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 14, &mut shared, &mut mth);
        assert_eq!(it.kind, ParticleKind::BreakingItem);
        assert_eq!(it.tex, 14);
        assert_eq!(it.gravity, 1.0);
        assert_eq!((it.bb_width, it.bb_height), (0.2, 0.2));
    }
}
