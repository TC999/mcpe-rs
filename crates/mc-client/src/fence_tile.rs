//! 栅栏连接与包围盒（源 world/level/tile/FenceTile.h）。
//! 对应 PORT-CLIENT-087：connectsTo 判定、getAABB/updateShape 包围盒调整。

/// 相邻方块信息（源 connectsTo 的输入）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NeighborTile {
    pub tile_id: i32,
    /// 材质是否阻挡（源 material->isSolidBlocking()）。
    pub solid_blocking: bool,
    /// 是否立方体形状（源 isCubeShaped()）。
    pub cube_shaped: bool,
    /// 材质是否为 vegetable（源 material == Material::vegetable）。
    pub vegetable: bool,
}

impl NeighborTile {
    pub fn air() -> Self {
        NeighborTile {
            tile_id: 0,
            solid_blocking: false,
            cube_shaped: false,
            vegetable: false,
        }
    }
}

/// 源 connectsTo。
pub fn connects_to(fence_id: i32, fence_gate_id: i32, n: &NeighborTile) -> bool {
    if n.tile_id == fence_id || n.tile_id == fence_gate_id {
        return true;
    }
    if n.solid_blocking && n.cube_shaped {
        return !n.vegetable;
    }
    false
}

/// 4 向连接结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FenceLinks {
    pub north: bool,
    pub south: bool,
    pub west: bool,
    pub east: bool,
}

/// 源 updateShape 的 setShape 参数（west, 0, north, east, 1.0, south）。
pub fn fence_shape(links: &FenceLinks) -> (f32, f32, f32, f32, f32, f32) {
    let mut west = 6.0 / 16.0;
    let mut east = 10.0 / 16.0;
    let mut north = 6.0 / 16.0;
    let mut south = 10.0 / 16.0;
    if links.north {
        north = 0.0;
    }
    if links.south {
        south = 1.0;
    }
    if links.west {
        west = 0.0;
    }
    if links.east {
        east = 1.0;
    }
    (west, 0.0, north, east, 1.0, south)
}

/// 源 getAABB：与 updateShape 相同但高度为 1.5。
pub fn fence_aabb(links: &FenceLinks) -> (f32, f32, f32, f32, f32, f32) {
    let (west, _b, north, east, _t, south) = fence_shape(links);
    (west, 0.0, north, east, 1.5, south)
}
