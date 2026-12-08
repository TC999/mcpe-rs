//! `Entity::move` 的碰撞求解（源 `Entity.cpp:137-359`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-022.md`。
//!
//! # 范围
//!
//! 本模块只做**几何求解**，不处理副作用（伤害、音效、火焰、流体状态）。
//! 源中这些副作用在 `move` 内部直接执行，这里改为由调用方根据
//! 返回的 `MoveResult` 处理。
//!
//! # 关键行为
//!
//! 1. **逐轴顺序必须是 y → x → z**（`Entity.cpp:203-229` 注释明写
//!    "LAND FIRST, then x and z"）。先 y 让实体先落地再水平移动，
//!    避免贴墙时悬空。
//! 2. **碰撞箱只取一次**（用原始位移 `bb.expand(xa, ya, za)`），
//!    x/z 求解不重新取。只有台阶抬升分支才重取。
//! 3. `ySlideOffset *= 0.4f` 在最末尾，不在台阶分支内。

use crate::collision::{get_cubes, CollisionLevel};
use crate::phys::AABB;

/// 实体的几何状态（源的 `Entity` 字段子集）。
///
/// 字段默认值与源构造器（`Entity.cpp:15-72`）一致。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityState {
    /// 轴对齐包围盒（源 `Entity::bb`）。
    pub bb: AABB,
    /// 位置（源 `Entity::x/y/z`）。
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// 源 `heightOffset`，默认 0。
    pub height_offset: f32,
    /// 源 `ySlideOffset`，默认 0。
    pub y_slide_offset: f32,
    /// 源 `footSize`，默认 0（0 表示不能自动上台阶）。
    pub foot_size: f32,
    /// 源 `slide`，默认 true。
    pub slide: bool,
    /// 源 `noPhysics`，默认 false。
    pub no_physics: bool,
    /// 源 `isStuckInWeb`，默认 false。
    pub is_stuck_in_web: bool,
    /// 源 `onGround`，默认 false。
    pub on_ground: bool,
}

impl Default for EntityState {
    fn default() -> Self {
        EntityState {
            bb: AABB::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            height_offset: 0.0,
            y_slide_offset: 0.0,
            foot_size: 0.0,
            slide: true,
            no_physics: false,
            is_stuck_in_web: false,
            on_ground: false,
        }
    }
}

/// `Entity::move` 的几何结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveResult {
    /// 实际生效的位移（可能与输入不同：被夹取、被蛛网衰减、被归零）。
    pub xa: f32,
    pub ya: f32,
    pub za: f32,
    /// 源 `horizontalCollision`。
    pub horizontal_collision: bool,
    /// 源 `verticalCollision`。
    pub vertical_collision: bool,
    /// 源 `collision`（前两者之或）。
    pub collision: bool,
    /// 源：是否应清零 `xd`（水平 x 方向速度）。
    pub clear_xd: bool,
    /// 源：是否应清零 `yd`。
    pub clear_yd: bool,
    /// 源：是否应清零 `zd`。
    pub clear_zd: bool,
}

/// 潜行时的水平位移收缩步长（源 `Entity.cpp:174` 的 `d = 0.05f`）。
const SNEAK_STEP: f32 = 0.05;

/// 台阶抬升的判定阈值（源 `Entity.cpp:231` 的 `ySlideOffset < 0.05f`）。
const STEP_Y_SLIDE_LIMIT: f32 = 0.05;

/// 台阶抬升后的滑移增量（源 `Entity.cpp:276` 的 `ySlideOffset += 0.5f`）。
const STEP_Y_SLIDE_GAIN: f32 = 0.5;

/// 收尾时的滑移衰减（源 `Entity.cpp:338` 的 `ySlideOffset *= 0.4f`）。
const Y_SLIDE_DECAY: f32 = 0.4;

/// 蛛网对位移的衰减系数（源 `Entity.cpp:157-159`）。
const WEB_XZ_FACTOR: f32 = 0.25;
const WEB_Y_FACTOR: f32 = 0.05;

/// 对一组碰撞箱依次做 `clipYCollide`（源 `Entity.cpp:204-205`）。
fn clip_y_all(cubes: &[AABB], bb: &AABB, mut ya: f32) -> f32 {
    for c in cubes {
        ya = c.clip_y_collide(bb, ya);
    }
    ya
}

/// 对一组碰撞箱依次做 `clipXCollide`（源 `Entity.cpp:214-215`）。
fn clip_x_all(cubes: &[AABB], bb: &AABB, mut xa: f32) -> f32 {
    for c in cubes {
        xa = c.clip_x_collide(bb, xa);
    }
    xa
}

/// 对一组碰撞箱依次做 `clipZCollide`（源 `Entity.cpp:223-224`）。
fn clip_z_all(cubes: &[AABB], bb: &AABB, mut za: f32) -> f32 {
    for c in cubes {
        za = c.clip_z_collide(bb, za);
    }
    za
}

/// 源 `Entity::move`（`Entity.cpp:137-359`）的几何部分。
///
/// # 参数
///
/// - `is_sneaking`：源的虚函数 `isSneaking()` 的结果，由调用方提供
///
/// # 副作用剥离
///
/// 源在 `move` 内部调用 `checkFallDamage` / `playStepSound` /
/// `entityInside` / `burn` / `isInWater`。这些不在此处执行，
/// 调用方应根据 `MoveResult` 与新的 `bb` 自行处理。
#[allow(clippy::too_many_arguments)]
pub fn entity_move<L: CollisionLevel>(
    level: &L,
    state: &mut EntityState,
    xa_in: f32,
    ya_in: f32,
    za_in: f32,
    is_sneaking: bool,
) -> MoveResult {
    let mut xa = xa_in;
    let mut ya = ya_in;
    let mut za = za_in;

    // ---- (A) noPhysics 直通（Entity.cpp:141-147）----
    if state.no_physics {
        state.bb.move_by(xa, ya, za);
        state.x = (state.bb.x0 + state.bb.x1) / 2.0;
        state.y = state.bb.y0 + state.height_offset - state.y_slide_offset;
        state.z = (state.bb.z0 + state.bb.z1) / 2.0;
        return MoveResult {
            xa,
            ya,
            za,
            horizontal_collision: false,
            vertical_collision: false,
            collision: false,
            clear_xd: false,
            clear_yd: false,
            clear_zd: false,
        };
    }

    let _xo = state.x;
    let _zo = state.z;

    // ---- (B) 蛛网衰减（Entity.cpp:154-163）----
    let mut clear_web_velocity = false;
    if state.is_stuck_in_web {
        state.is_stuck_in_web = false;
        xa *= WEB_XZ_FACTOR;
        ya *= WEB_Y_FACTOR;
        za *= WEB_XZ_FACTOR;
        clear_web_velocity = true;
    }

    let mut xa_org = xa;
    let ya_org = ya;
    let mut za_org = za;

    let bb_org = state.bb;

    // ---- (C) 潜行：逐步收缩水平位移（Entity.cpp:171-199）----
    let sneaking = state.on_ground && is_sneaking;
    if sneaking {
        let mut scratch = Vec::new();

        // xa 独立循环
        while xa != 0.0 {
            get_cubes(level, &state.bb.clone_move(xa, -1.0, 0.0), &mut scratch);
            if !scratch.is_empty() {
                break;
            }
            if (-SNEAK_STEP..SNEAK_STEP).contains(&xa) {
                xa = 0.0;
            } else if xa > 0.0 {
                xa -= SNEAK_STEP;
            } else {
                xa += SNEAK_STEP;
            }
            xa_org = xa;
        }

        // za 独立循环
        while za != 0.0 {
            get_cubes(level, &state.bb.clone_move(0.0, -1.0, za), &mut scratch);
            if !scratch.is_empty() {
                break;
            }
            if (-SNEAK_STEP..SNEAK_STEP).contains(&za) {
                za = 0.0;
            } else if za > 0.0 {
                za -= SNEAK_STEP;
            } else {
                za += SNEAK_STEP;
            }
            za_org = za;
        }

        // 联合循环
        while xa != 0.0 && za != 0.0 {
            get_cubes(level, &state.bb.clone_move(xa, -1.0, za), &mut scratch);
            if !scratch.is_empty() {
                break;
            }
            if (-SNEAK_STEP..SNEAK_STEP).contains(&xa) {
                xa = 0.0;
            } else if xa > 0.0 {
                xa -= SNEAK_STEP;
            } else {
                xa += SNEAK_STEP;
            }
            if (-SNEAK_STEP..SNEAK_STEP).contains(&za) {
                za = 0.0;
            } else if za > 0.0 {
                za -= SNEAK_STEP;
            } else {
                za += SNEAK_STEP;
            }
            xa_org = xa;
            za_org = za;
        }
    }

    // ---- (D) 取碰撞箱（Entity.cpp:201）：只用原始位移，expand 一次 ----
    let mut cubes = Vec::new();
    get_cubes(level, &state.bb.expand(xa, ya, za), &mut cubes);

    // ---- (E) 先 y（Entity.cpp:203-210）----
    ya = clip_y_all(&cubes, &state.bb, ya);
    state.bb.move_by(0.0, ya, 0.0);

    if !state.slide && ya_org != ya {
        xa = 0.0;
        ya = 0.0;
        za = 0.0;
    }

    let og = state.on_ground || (ya_org != ya && ya_org < 0.0);

    // ---- (F) 再 x（Entity.cpp:214-221）----
    xa = clip_x_all(&cubes, &state.bb, xa);
    state.bb.move_by(xa, 0.0, 0.0);

    if !state.slide && xa_org != xa {
        xa = 0.0;
        ya = 0.0;
        za = 0.0;
    }

    // ---- (G) 再 z（Entity.cpp:223-229）----
    za = clip_z_all(&cubes, &state.bb, za);
    state.bb.move_by(0.0, 0.0, za);

    if !state.slide && za_org != za {
        xa = 0.0;
        ya = 0.0;
        za = 0.0;
    }

    // ---- (H) 台阶抬升（Entity.cpp:231-278）----
    if state.foot_size > 0.0
        && og
        && state.y_slide_offset < STEP_Y_SLIDE_LIMIT
        && (xa_org != xa || za_org != za)
    {
        let xa_n = xa;
        let ya_n = ya;
        let za_n = za;

        xa = xa_org;
        ya = state.foot_size;
        za = za_org;

        let normal = state.bb;
        state.bb = bb_org;
        get_cubes(level, &state.bb.expand(xa, ya, za), &mut cubes);

        // 重复 y → x → z
        ya = clip_y_all(&cubes, &state.bb, ya);
        state.bb.move_by(0.0, ya, 0.0);
        if !state.slide && ya_org != ya {
            xa = 0.0;
            ya = 0.0;
            za = 0.0;
        }

        xa = clip_x_all(&cubes, &state.bb, xa);
        state.bb.move_by(xa, 0.0, 0.0);
        if !state.slide && xa_org != xa {
            xa = 0.0;
            ya = 0.0;
            za = 0.0;
        }

        za = clip_z_all(&cubes, &state.bb, za);
        state.bb.move_by(0.0, 0.0, za);
        if !state.slide && za_org != za {
            xa = 0.0;
            ya = 0.0;
            za = 0.0;
        }

        // 抬升后水平进展更少 ⇒ 回退
        if xa_n * xa_n + za_n * za_n >= xa * xa + za * za {
            xa = xa_n;
            ya = ya_n;
            za = za_n;
            state.bb = normal;
        } else {
            state.y_slide_offset += STEP_Y_SLIDE_GAIN;
        }
    }

    // ---- (I) 收尾（Entity.cpp:282-294）----
    state.x = (state.bb.x0 + state.bb.x1) / 2.0;
    state.y = state.bb.y0 + state.height_offset - state.y_slide_offset;
    state.z = (state.bb.z0 + state.bb.z1) / 2.0;

    let horizontal_collision = xa_org != xa || za_org != za;
    let vertical_collision = ya_org != ya;
    state.on_ground = ya_org != ya && ya_org < 0.0;
    let collision = horizontal_collision || vertical_collision;

    let clear_xd = xa_org != xa;
    let clear_yd = ya_org != ya;
    let clear_zd = za_org != za;

    // 源：ySlideOffset *= 0.4f（Entity.cpp:338，在台阶分支之后）
    state.y_slide_offset *= Y_SLIDE_DECAY;

    MoveResult {
        xa,
        ya,
        za,
        horizontal_collision,
        vertical_collision,
        collision,
        clear_xd: clear_xd || clear_web_velocity,
        clear_yd: clear_yd || clear_web_velocity,
        clear_zd: clear_zd || clear_web_velocity,
    }
}
