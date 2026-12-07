//! 普通树与白桦树（源 `TreeFeature.h` / `BirchFeature.h`）。
//!
//! 两者结构完全相同，差异仅在：
//!
//! | 项 | TreeFeature | BirchFeature |
//! |---|---|---|
//! | 高度 | `nextInt(3)+4` | `nextInt(3)+5` |
//! | 树干 data | `trunk_type`（默认 0） | 2（BIRCH_TRUNK） |
//! | 树叶 data | 无 | 2（BIRCH_LEAF） |
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-010.md`。

use mc_core::random::Random;

use super::BlockWorld;
use crate::tile_table::tile_id::{DIRT, GRASS, LEAVES, TREE_TRUNK};

/// 树的高度上限（源 `Level::DEPTH`）。
const DEPTH: i32 = 128;

/// 源 `TreeTile::NORMAL_TRUNK`（`TreeTile.h:16`）。
pub const NORMAL_TRUNK: i32 = 0;
/// 源 `TreeTile::BIRCH_TRUNK`（`TreeTile.h:18`）。
pub const BIRCH_TRUNK: i32 = 2;
/// 源 `LeafTile::BIRCH_LEAF`（`LeafTile.h:29`）。
pub const BIRCH_LEAF: i32 = 2;

/// 源 `TreeFeature`（`TreeFeature.h:13-72`）。
#[derive(Debug, Clone, Copy)]
pub struct TreeFeature {
    /// 树干 data 值（源构造参数 `trunkType`，默认 `NORMAL_TRUNK`）。
    pub trunk_type: i32,
}

impl Default for TreeFeature {
    fn default() -> Self {
        TreeFeature {
            trunk_type: NORMAL_TRUNK,
        }
    }
}

impl TreeFeature {
    pub fn new(trunk_type: i32) -> Self {
        TreeFeature { trunk_type }
    }

    /// 源 `TreeFeature::place`（`TreeFeature.h:23-69`）。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        place_tree(world, random, x, y, z, 4, self.trunk_type, None)
    }
}

/// 源 `BirchFeature`（`BirchFeature.h:17-73`）。
#[derive(Debug, Clone, Copy, Default)]
pub struct BirchFeature;

impl BirchFeature {
    /// 源 `BirchFeature::place`（`BirchFeature.h:26-72`）。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        place_tree(world, random, x, y, z, 5, BIRCH_TRUNK, Some(BIRCH_LEAF))
    }
}

/// 两种树的共同实现（源中除高度与 data 外逐行相同）。
///
/// `height_base`：`TreeFeature` 为 4，`BirchFeature` 为 5。
/// `leaf_data`：`None` 表示源调的是 4 参数 `placeBlock`（data 恒 0）。
#[allow(clippy::too_many_arguments)]
fn place_tree<W: BlockWorld>(
    world: &mut W,
    random: &mut Random,
    x: i32,
    y: i32,
    z: i32,
    height_base: i32,
    trunk_type: i32,
    leaf_data: Option<i32>,
) -> bool {
    let tree_height = random.next_int_bounded(3) + height_base;

    let mut free = true;
    if y < 1 || y + tree_height + 1 > DEPTH {
        return false;
    }

    // 空间检查：逐层方框
    let mut yy = y;
    while yy <= y + 1 + tree_height {
        let mut r = 1;
        if yy == y {
            r = 0;
        }
        if yy >= y + 1 + tree_height - 2 {
            r = 2;
        }
        let mut xx = x - r;
        while xx <= x + r && free {
            let mut zz = z - r;
            while zz <= z + r && free {
                if (0..DEPTH).contains(&yy) {
                    let tt = world.get_tile(xx, yy, zz);
                    if tt != 0 && tt != LEAVES {
                        free = false;
                    }
                } else {
                    free = false;
                }
                zz += 1;
            }
            xx += 1;
        }
        yy += 1;
    }

    if !free {
        return false;
    }

    let below_tile = world.get_tile(x, y - 1, z);
    if (below_tile != GRASS && below_tile != DIRT) || y >= DEPTH - tree_height - 1 {
        return false;
    }

    // 源：placeBlock(level, x, y-1, z, Tile::dirt->id) —— 4 参数版本，data=0
    world.set_tile_and_data_no_update(x, y - 1, z, DIRT, 0);

    // 树冠
    let mut yy = y - 3 + tree_height;
    while yy <= y + tree_height {
        let yo = yy - (y + tree_height);
        // 源：offs = 1 - yo / 2 —— 整数除法，向零截断
        let offs = 1 - yo / 2;
        let mut xx = x - offs;
        while xx <= x + offs {
            let xo = xx - x;
            let mut zz = z - offs;
            while zz <= z + offs {
                let zo = zz - z;
                // 源：if (abs(xo)==offs && abs(zo)==offs && (nextInt(2)==0 || yo==0)) continue;
                // 短路求值：只有两个 abs 都等于 offs 时才调用 nextInt
                if xo.abs() == offs
                    && zo.abs() == offs
                    && (random.next_int_bounded(2) == 0 || yo == 0)
                {
                    zz += 1;
                    continue;
                }
                if !world.is_solid(world.get_tile(xx, yy, zz)) {
                    let data = leaf_data.unwrap_or(0);
                    world.set_tile_and_data_no_update(xx, yy, zz, LEAVES, data);
                }
                zz += 1;
            }
            xx += 1;
        }
        yy += 1;
    }

    // 树干
    for hh in 0..tree_height {
        let t = world.get_tile(x, y + hh, z);
        if t == 0 || t == LEAVES {
            world.set_tile_and_data_no_update(x, y + hh, z, TREE_TRUNK, trunk_type);
        }
    }

    true
}
