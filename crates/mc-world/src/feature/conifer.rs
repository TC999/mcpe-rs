//! 针叶树：松树与云杉（源 `PineFeature.h` / `SpruceFeature.h`）。
//!
//! 与 Tree/Birch 的关键区别：树叶是**分层锥形**，不是单层椭球。
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-011.md`。

use mc_core::random::Random;

use super::BlockWorld;
use crate::tile_table::tile_id::{DIRT, GRASS, LEAVES, TREE_TRUNK};

/// 树的高度上限（源 `Level::DEPTH`）。
const DEPTH: i32 = 128;

/// 源 `TreeTile::DARK_TRUNK`（`TreeTile.h:17`）。
pub const DARK_TRUNK: i32 = 1;
/// 源 `LeafTile::EVERGREEN_LEAF`（`LeafTile.h:28`）。
pub const EVERGREEN_LEAF: i32 = 1;

/// 源 `PineFeature`（`PineFeature.h:13-90`）。
#[derive(Debug, Clone, Copy, Default)]
pub struct PineFeature;

impl PineFeature {
    /// 源 `PineFeature::place`（`PineFeature.h:22-89`）。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        // pines can be quite tall
        let tree_height = random.next_int_bounded(5) + 7;
        let trunk_height = tree_height - random.next_int_bounded(2) - 3;
        let top_height = tree_height - trunk_height;
        let top_radius = 1 + random.next_int_bounded(top_height + 1);

        if y < 1 || y + tree_height + 1 > DEPTH {
            return false;
        }

        // 空间检查
        let mut free = true;
        let mut yy = y;
        while yy <= y + 1 + tree_height && free {
            let r = if (yy - y) < trunk_height {
                0
            } else {
                top_radius
            };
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

        // 必须站在地面上
        let below_tile = world.get_tile(x, y - 1, z);
        if (below_tile != GRASS && below_tile != DIRT) || y >= DEPTH - tree_height - 1 {
            return false;
        }

        world.set_tile_and_data_no_update(x, y - 1, z, DIRT, 0);

        // 树叶：yy 从 y+treeHeight **递减**到 y+trunkHeight
        let mut current_radius = 0;
        let mut yy = y + tree_height;
        while yy >= y + trunk_height {
            let mut xx = x - current_radius;
            while xx <= x + current_radius {
                let xo = xx - x;
                let mut zz = z - current_radius;
                while zz <= z + current_radius {
                    let zo = zz - z;
                    if xo.abs() == current_radius
                        && zo.abs() == current_radius
                        && current_radius > 0
                    {
                        zz += 1;
                        continue;
                    }
                    if !world.is_solid(world.get_tile(xx, yy, zz)) {
                        world.set_tile_and_data_no_update(xx, yy, zz, LEAVES, EVERGREEN_LEAF);
                    }
                    zz += 1;
                }
                xx += 1;
            }

            // 源：if (currentRadius >= 1 && yy == (y + trunkHeight + 1)) cur -= 1;
            //     else if (currentRadius < topRadius) cur += 1;
            if current_radius >= 1 && yy == (y + trunk_height + 1) {
                current_radius -= 1;
            } else if current_radius < top_radius {
                current_radius += 1;
            }

            yy -= 1;
        }

        // 树干：hh < treeHeight - 1（少一格）
        for hh in 0..(tree_height - 1) {
            let t = world.get_tile(x, y + hh, z);
            if t == 0 || t == LEAVES {
                world.set_tile_and_data_no_update(x, y + hh, z, TREE_TRUNK, DARK_TRUNK);
            }
        }

        true
    }
}

/// 源 `SpruceFeature`（`SpruceFeature.h:12-99`）。
#[derive(Debug, Clone, Copy, Default)]
pub struct SpruceFeature;

impl SpruceFeature {
    /// 源 `SpruceFeature::place`（`SpruceFeature.h:21-98`）。
    #[allow(clippy::too_many_arguments)]
    pub fn place<W: BlockWorld>(
        &self,
        world: &mut W,
        random: &mut Random,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        let tree_height = random.next_int_bounded(4) + 6;
        let trunk_height = 1 + random.next_int_bounded(2);
        let top_height = tree_height - trunk_height;
        let leaf_radius = 2 + random.next_int_bounded(2);

        if y < 1 || y + tree_height + 1 > DEPTH {
            return false;
        }

        // 空间检查
        let mut free = true;
        let mut yy = y;
        while yy <= y + 1 + tree_height && free {
            let r = if (yy - y) < trunk_height {
                0
            } else {
                leaf_radius
            };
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

        world.set_tile_and_data_no_update(x, y - 1, z, DIRT, 0);

        // 源：currentRadius = nextInt(2) —— 额外消耗一次随机数
        let mut current_radius = random.next_int_bounded(2);
        let mut max_radius = 1;
        let mut min_radius = 0;

        for height_pos in 0..=top_height {
            let yy = y + tree_height - height_pos;

            let mut xx = x - current_radius;
            while xx <= x + current_radius {
                let xo = xx - x;
                let mut zz = z - current_radius;
                while zz <= z + current_radius {
                    let zo = zz - z;
                    if xo.abs() == current_radius
                        && zo.abs() == current_radius
                        && current_radius > 0
                    {
                        zz += 1;
                        continue;
                    }
                    if !world.is_solid(world.get_tile(xx, yy, zz)) {
                        world.set_tile_and_data_no_update(xx, yy, zz, LEAVES, EVERGREEN_LEAF);
                    }
                    zz += 1;
                }
                xx += 1;
            }

            if current_radius >= max_radius {
                current_radius = min_radius;
                min_radius = 1;
                max_radius += 1;
                if max_radius > leaf_radius {
                    max_radius = leaf_radius;
                }
            } else {
                current_radius += 1;
            }
        }

        // 源：topOffset = nextInt(3) —— 在树叶循环**之后**消耗
        let top_offset = random.next_int_bounded(3);
        for hh in 0..(tree_height - top_offset) {
            let t = world.get_tile(x, y + hh, z);
            if t == 0 || t == LEAVES {
                world.set_tile_and_data_no_update(x, y + hh, z, TREE_TRUNK, DARK_TRUNK);
            }
        }

        true
    }
}
