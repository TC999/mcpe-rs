//! 亮度更新触发（源 world/level/Level.cpp 的 updateLightIfOtherThan 与 getBrightness 边界）。
//! 对应 PORT-CLIENT-115：期望亮度推断、早退条件、越界 surrounding。

/// 光源层：天空或方块。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightLayer {
    Sky,
    Block,
}

impl LightLayer {
    /// 源 LightLayer::Sky(15) / Block(0) 的 surrounding。
    pub fn surrounding(self) -> i32 {
        match self {
            LightLayer::Sky => 15,
            LightLayer::Block => 0,
        }
    }
}

/// 源 updateLightIfOtherThan 的判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightAction {
    /// 早退，不更新。
    Skip,
    /// 亮度与期望值不符，需要更新。
    Update,
    /// 亮度已符合期望，无需更新。
    Unchanged,
}

/// 源 updateLightIfOtherThan。
pub fn update_light_action(
    layer: LightLayer,
    has_ceiling: bool,
    has_chunk: bool,
    current: i32,
    sky_lit: bool,
    tile_light_emission: i32,
    expected_in: i32,
) -> LightAction {
    if has_ceiling && layer == LightLayer::Sky {
        return LightAction::Skip;
    }
    if !has_chunk {
        return LightAction::Skip;
    }

    let mut expected = expected_in;
    if layer == LightLayer::Sky {
        if sky_lit {
            expected = 15;
        }
    } else if tile_light_emission > expected {
        expected = tile_light_emission;
    }

    if current != expected {
        LightAction::Update
    } else {
        LightAction::Unchanged
    }
}

/// 源 getBrightness 的 y 越界返回 surrounding（否则 None 表示走区块查询）。
pub fn layer_brightness_edge(layer: LightLayer, y: i32, depth: i32) -> Option<i32> {
    if y < 0 || y >= depth {
        Some(layer.surrounding())
    } else {
        None
    }
}
