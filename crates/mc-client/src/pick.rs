//! 拾取判定（源 `GameRenderer::pick`，`GameRenderer.cpp:648-736` 的纯逻辑部分）。
//!
//! 对应 PORT-CLIENT-006：射程/距离选择、实体最近命中、向下看的边缘面重映射。
//! `Level::clip` 与 `getEntities` 作为输入（Level 未移植）。

use mc_world::phys::vec3::Vec3;
use mc_world::phys::AABB;

/// 参与拾取的实体视图。
#[derive(Debug, Clone)]
pub struct PickEntity {
    pub id: usize,
    pub bb: AABB,
    pub pick_radius: f32,
    pub pickable: bool,
}

/// 源 `pick` 的输入。
#[derive(Debug, Clone)]
pub struct PickInput {
    pub creative: bool,
    pub pick_range: f32,
    pub is_hit: bool,
    pub hit_pos: Vec3,
    pub pick_direction: Vec3,
    pub from: Vec3,
    pub player_bb: AABB,
    pub entities: Vec<PickEntity>,
    pub is_picking: bool,
    /// `clamp(from, from+(0,-2,0))` 的命中位置（`None` = 无命中）。
    pub down_hit: Option<Vec3>,
}

/// 源 `pick` 的输出（最终选中目标）。
#[derive(Debug, Clone)]
pub struct PickResult {
    pub range: f32,
    pub dist: f32,
    pub pv: Vec3,
    pub to: Vec3,
    pub entity: Option<usize>,
    pub indirect: bool,
    pub face: i32,
    pub has_hit: bool,
}

/// 源 `pick(float a)`（`GameRenderer.cpp:648-736`）。
pub fn resolve_pick(input: &PickInput) -> PickResult {
    let dist0 = if input.is_hit {
        input.hit_pos.distance_to(&input.from)
    } else {
        input.pick_range
    };
    let (range, dist) = if input.creative {
        (12.0f32, dist0)
    } else {
        let mut d = dist0;
        if d > 3.0 {
            d = 3.0;
        }
        (d, d)
    };

    let pv = Vec3::new(
        input.pick_direction.x * range,
        input.pick_direction.y * range,
        input.pick_direction.z * range,
    );
    let to = input.from.add(pv.x, pv.y, pv.z);

    let mut nearest = 0.0f32;
    let mut hovered: Option<usize> = None;

    let g = 1.0f32;
    let _aabb = input.player_bb.expand(pv.x, pv.y, pv.z).grow(g, g, g);

    for e in &input.entities {
        if !e.pickable {
            continue;
        }
        let rr = e.pick_radius;
        let bb = e.bb.grow(rr, rr, rr);
        let p = bb.clip(&input.from, &to);

        if bb.contains(&input.from) {
            if nearest >= 0.0 {
                hovered = Some(e.id);
                nearest = 0.0;
            }
        } else if p.is_hit() {
            let dd = input.from.distance_to(&p.pos);
            if dd < nearest || nearest == 0.0 {
                hovered = Some(e.id);
                nearest = dd;
            }
        }
    }

    let mut result = PickResult {
        range,
        dist,
        pv,
        to,
        entity: None,
        indirect: false,
        face: -1,
        has_hit: hovered.is_some(),
    };

    if let Some(id) = hovered {
        if nearest < dist {
            result.entity = Some(id);
            result.has_hit = true;
        }
        return result;
    }

    // 无实体命中且无方块命中：低头时尝试命中脚下的方块边缘（PE 简化）
    if input.is_picking
        && !input.is_hit
        && input.pick_direction.y < -0.7
        && input.down_hit.is_some()
    {
        {
            result.indirect = true;
            if input.pick_direction.x.abs() > input.pick_direction.z.abs() {
                result.face = if input.pick_direction.x < 0.0 { 4 } else { 5 };
            } else {
                result.face = if input.pick_direction.z < 0.0 { 2 } else { 3 };
            }
            result.has_hit = true;
        }
    }

    result
}
