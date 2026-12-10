//! 合成配方匹配（源 `ShapedRecipe` / `ShapelessRecipe`，均为头文件实现）。
//!
//! 对应 PORT-CLIENT-036：有序配方的 3×3 偏移 × 左右翻转匹配、无序配方的逐格消耗匹配，
//! 以及 `getCraftingSize` 的 2×2 / 3×3 判定。

/// 源 `Recipe::ANY_AUX_VALUE`。
pub const ANY_AUX_VALUE: i32 = -1;
pub const SIZE_2X2: i32 = 0;
pub const SIZE_3X3: i32 = 1;

/// 源 `ItemInstance`（`isNull = (id|count|aux)==0`；`==` 比较 id/aux/count）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemStack {
    pub id: i32,
    pub count: i32,
    pub aux: i32,
}

impl ItemStack {
    pub fn is_null(&self) -> bool {
        (self.id | self.count | self.aux) == 0
    }

    /// 源 `operator==`。
    pub fn equals(&self, other: &ItemStack) -> bool {
        self.id == other.id && self.aux == other.aux && self.count == other.count
    }
}

/// 3×3 合成格（源 `CraftingContainer::getItem(x, y)`）；`None` 表示空指针。
pub type Grid = [Option<ItemStack>; 9];

fn grid_get(grid: &Grid, x: usize, y: usize) -> Option<ItemStack> {
    grid[y * 3 + x]
}

/// 源 `ShapedRecipe`。
#[derive(Debug, Clone)]
pub struct ShapedRecipe {
    pub width: i32,
    pub height: i32,
    /// 源 `recipeItems`（按 `xs + ys*width` 存放，`None` 表示 isNull）。
    pub recipe_items: Vec<Option<ItemStack>>,
    pub result: ItemStack,
}

impl ShapedRecipe {
    /// 源 `matches(craftSlots)`：遍历偏移与左右翻转。
    pub fn matches(&self, grid: &Grid) -> bool {
        for x_offs in 0..=(3 - self.width) {
            for y_offs in 0..=(3 - self.height) {
                if self.matches_at(grid, x_offs, y_offs, true) {
                    return true;
                }
                if self.matches_at(grid, x_offs, y_offs, false) {
                    return true;
                }
            }
        }
        false
    }

    /// 源 `matches(craftSlots, xOffs, yOffs, xFlip)`。
    pub fn matches_at(&self, grid: &Grid, x_offs: i32, y_offs: i32, x_flip: bool) -> bool {
        for x in 0..3i32 {
            for y in 0..3i32 {
                let xs = x - x_offs;
                let ys = y - y_offs;
                let mut expected: Option<ItemStack> = None;
                if xs >= 0 && ys >= 0 && xs < self.width && ys < self.height {
                    let idx = if x_flip {
                        (self.width - xs - 1) + ys * self.width
                    } else {
                        xs + ys * self.width
                    };
                    expected = self.recipe_items[idx as usize];
                }
                let item = grid_get(grid, x as usize, y as usize);
                let expected_null = expected.map(|e| e.is_null()).unwrap_or(true);
                if item.is_none() && expected_null {
                    continue;
                }
                if item.is_none() != expected_null {
                    return false;
                }
                let item = item.expect("非空");
                let expected = expected.expect("非空");
                if expected.id != item.id {
                    return false;
                }
                if expected.aux != ANY_AUX_VALUE && expected.aux != item.aux {
                    return false;
                }
            }
        }
        true
    }

    /// 源 `getCraftingSize`。
    pub fn get_crafting_size(&self) -> i32 {
        if self.width <= 2 && self.height <= 2 {
            SIZE_2X2
        } else {
            SIZE_3X3
        }
    }

    /// 源 `size()`。
    pub fn size(&self) -> i32 {
        self.width * self.height
    }
}

/// 源 `ShapelessRecipe`。
#[derive(Debug, Clone)]
pub struct ShapelessRecipe {
    pub ingredients: Vec<Option<ItemStack>>,
    pub result: ItemStack,
}

impl ShapelessRecipe {
    /// 源 `matches`：逐格匹配并从临时表移除该材料；最后要求临时表空。
    pub fn matches(&self, grid: &Grid) -> bool {
        let mut temp: Vec<Option<ItemStack>> = self.ingredients.clone();
        for y in 0..3 {
            for x in 0..3 {
                let Some(item) = grid_get(grid, x, y) else {
                    continue;
                };
                let mut found = false;
                for ing in self.ingredients.iter().flatten() {
                    if item.id == ing.id && (ing.aux == ANY_AUX_VALUE || item.aux == ing.aux) {
                        found = true;
                        if let Some(pos) =
                            temp.iter().position(|t| t.is_some_and(|v| v.equals(ing)))
                        {
                            temp.remove(pos);
                        }
                        break;
                    }
                }
                if !found {
                    return false;
                }
            }
        }
        temp.is_empty()
    }

    /// 源 `getCraftingSize`。
    pub fn get_crafting_size(&self) -> i32 {
        if self.ingredients.len() > 4 {
            SIZE_3X3
        } else {
            SIZE_2X2
        }
    }

    /// 源 `size()`。
    pub fn size(&self) -> i32 {
        self.ingredients.len() as i32
    }
}
