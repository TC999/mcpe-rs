//! 区块脏标记与距离（源 client/renderer/Chunk.cpp）。
//! 对应 PORT-CLIENT-101：脏标记三态、两种平方距离、重建图层分发。

/// 源 Chunk 的脏标记状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChunkDirty {
    dirty: bool,
}

impl ChunkDirty {
    pub fn set_dirty(&mut self) {
        self.dirty = true;
    }
    pub fn set_clean(&mut self) {
        self.dirty = false;
    }
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
}

/// 源 distanceToSqr：(dx² + dy² + dz²)。
pub fn distance_to_sqr(chunk: (f32, f32, f32), player: (f32, f32, f32)) -> f32 {
    let xd = player.0 - chunk.0;
    let yd = player.1 - chunk.1;
    let zd = player.2 - chunk.2;
    xd * xd + yd * yd + zd * zd
}

/// 源 squishedDistanceToSqr：y 差值乘 2 后再平方（压低垂直距离的影响）。
pub fn squished_distance_to_sqr(chunk: (f32, f32, f32), player: (f32, f32, f32)) -> f32 {
    let xd = player.0 - chunk.0;
    let yd = (player.1 - chunk.1) * 2.0;
    let zd = player.2 - chunk.2;
    xd * xd + yd * yd + zd * zd
}

/// 源 rebuild 里的图层分发决策。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerAction {
    /// renderLayer < 当前层：跳过。
    Skip,
    /// renderLayer == 当前层：本层tesselate。
    Tesselate,
    /// renderLayer > 当前层：标记需要下一层。
    NextLayer,
}

pub fn layer_action(tile_render_layer: i32, current_layer: i32) -> LayerAction {
    if tile_render_layer > current_layer {
        LayerAction::NextLayer
    } else if tile_render_layer == current_layer {
        LayerAction::Tesselate
    } else {
        LayerAction::Skip
    }
}
