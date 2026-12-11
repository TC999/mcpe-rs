//! 合成系统（PORT-WORLD-029）。
//!
//! 源 world/item/crafting/：Recipe/ShapedRecipe/ShapelessRecipe 匹配、Recipes 注册表
//! （Tool→Weapon→Ore→Food→Structure→Armor→ClothDye→直注册，共 122 条）、ItemPack、
//! getRecipeFor、getItemFor 修复合并。配方表数据由 recipes_table（同源生成）提供。
//!
//! 匹配逻辑与 mc-client 的 crafting_match.rs（PORT-CLIENT-036）为独立实现。

use crate::item_instance::ItemInstance;

/// 源 Recipe::SIZE_2X2 / SIZE_3X3（Recipe.cpp:97-98）。
pub const SIZE_2X2: i32 = 0;
pub const SIZE_3X3: i32 = 1;
/// 源 Recipe::ANY_AUX_VALUE（Recipe.h:38）。
pub const ANY_AUX_VALUE: i32 = -1;

/// 源 DyePowderItem 颜色常量（DyePowderItem.h:21-36）。
pub mod dye {
    pub const BLACK: i32 = 0;
    pub const RED: i32 = 1;
    pub const GREEN: i32 = 2;
    pub const BROWN: i32 = 3;
    pub const BLUE: i32 = 4;
    pub const PURPLE: i32 = 5;
    pub const CYAN: i32 = 6;
    pub const SILVER: i32 = 7;
    pub const GRAY: i32 = 8;
    pub const PINK: i32 = 9;
    pub const LIME: i32 = 10;
    pub const YELLOW: i32 = 11;
    pub const LIGHT_BLUE: i32 = 12;
    pub const MAGENTA: i32 = 13;
    pub const ORANGE: i32 = 14;
    pub const WHITE: i32 = 15;
}

/// 合成格（3×3 行优先；源 CraftingContainer::getItem(x, y)）。
pub type Grid = [Option<ItemInstance>; 9];

/// 配方成分/结果三元组（id, count, aux）。
pub type Stack = (i32, i32, i32);

/// 配方（源 ShapedRecipe/ShapelessRecipe）。
#[derive(Debug, Clone, PartialEq)]
pub enum Recipe {
    /// 源 ShapedRecipe：recipeItems 行优先 width*height，None = isNull。
    Shaped {
        width: i32,
        height: i32,
        recipe_items: Vec<Option<Stack>>,
        result: Stack,
    },
    /// 源 ShapelessRecipe。
    Shapeless {
        ingredients: Vec<Stack>,
        result: Stack,
    },
}

impl Recipe {
    /// 源 getResultItem()。
    pub fn result(&self) -> Stack {
        match self {
            Recipe::Shaped { result, .. } | Recipe::Shapeless { result, .. } => *result,
        }
    }

    /// 源 matches(craftSlots) 分派。
    pub fn matches(&self, grid: &Grid) -> bool {
        match self {
            Recipe::Shaped {
                width,
                height,
                recipe_items,
                ..
            } => shaped_matches(grid, *width, *height, recipe_items),
            Recipe::Shapeless { ingredients, .. } => shapeless_matches(grid, ingredients),
        }
    }

    /// 源 assemble(craftSlots)。
    pub fn assemble(&self) -> Stack {
        let (id, count, aux) = self.result();
        (id, count, aux)
    }

    /// 源 getCraftingSize()。
    pub fn crafting_size(&self) -> i32 {
        match self {
            Recipe::Shaped { width, height, .. } => {
                if *width <= 2 && *height <= 2 {
                    SIZE_2X2
                } else {
                    SIZE_3X3
                }
            }
            Recipe::Shapeless { ingredients, .. } => {
                if ingredients.len() > 4 {
                    SIZE_3X3
                } else {
                    SIZE_2X2
                }
            }
        }
    }

    /// 源 getMaxCraftCount(fromItems)。
    pub fn max_craft_count(&self, from: &ItemPack) -> i32 {
        from.max_multiplies_of(&self.item_pack())
    }

    /// 源 myItems（构造时对非空成分 add(getIdForItemInstance)）。
    fn item_pack(&self) -> ItemPack {
        let mut pack = ItemPack::default();
        let stacks: Vec<Stack> = match self {
            Recipe::Shaped { recipe_items, .. } => recipe_items.iter().flatten().copied().collect(),
            Recipe::Shapeless { ingredients, .. } => ingredients.clone(),
        };
        for (id, _count, _aux) in stacks {
            pack.add(id, 1);
        }
        pack
    }
}

/// 源 ShapedRecipe::matches（ShapedRecipe.h:43-51）。
fn shaped_matches(grid: &Grid, width: i32, height: i32, recipe_items: &[Option<Stack>]) -> bool {
    for x_offs in 0..=(3 - width) {
        for y_offs in 0..=(3 - height) {
            if shaped_matches_at(grid, width, height, recipe_items, x_offs, y_offs, true) {
                return true;
            }
            if shaped_matches_at(grid, width, height, recipe_items, x_offs, y_offs, false) {
                return true;
            }
        }
    }
    false
}

/// 源 ShapedRecipe::matches(xOffs, yOffs, xFlip)（ShapedRecipe.h:67-89）。
fn shaped_matches_at(
    grid: &Grid,
    width: i32,
    height: i32,
    recipe_items: &[Option<Stack>],
    x_offs: i32,
    y_offs: i32,
    x_flip: bool,
) -> bool {
    for x in 0..3i32 {
        for y in 0..3i32 {
            let xs = x - x_offs;
            let ys = y - y_offs;
            let expected: Option<Stack> = if xs >= 0 && ys >= 0 && xs < width && ys < height {
                let idx = if x_flip {
                    (width - xs - 1 + ys * width) as usize
                } else {
                    (xs + ys * width) as usize
                };
                recipe_items[idx]
            } else {
                None
            };
            let item = grid[(x + y * 3) as usize];
            match (item, expected) {
                (None, None) => continue,
                (None, Some(_)) | (Some(_), None) => return false,
                (Some(item), Some(exp)) => {
                    if item.id != exp.0 {
                        return false;
                    }
                    if exp.2 != ANY_AUX_VALUE && exp.2 != item.aux_value {
                        return false;
                    }
                }
            }
        }
    }
    true
}

/// 源 ShapelessRecipe::matches（ShapelessRecipe.h:33-63）。
fn shapeless_matches(grid: &Grid, ingredients: &[Stack]) -> bool {
    let mut temp_list: Vec<Stack> = ingredients.to_vec();
    for y in 0..3i32 {
        for x in 0..3i32 {
            let item = grid[(x + y * 3) as usize];
            if let Some(item) = item {
                let mut found = false;
                for ingredient in ingredients {
                    if item.id == ingredient.0
                        && (ingredient.2 == ANY_AUX_VALUE || item.aux_value == ingredient.2)
                    {
                        found = true;
                        // 源：erase 首个与 ingredient operator== 全等（id/aux/count）的元素
                        if let Some(pos) = temp_list.iter().position(|s| *s == *ingredient) {
                            temp_list.remove(pos);
                        }
                        break;
                    }
                }
                if !found {
                    return false;
                }
            }
        }
    }
    temp_list.is_empty()
}

/// 源 ItemPack（Recipe.cpp:5-54）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ItemPack {
    items: Vec<(i32, i32)>,
}

impl ItemPack {
    /// 源 add(id, count)（:5-13）。
    pub fn add(&mut self, id: i32, count: i32) {
        for pair in self.items.iter_mut() {
            if pair.0 == id {
                pair.1 += count;
                return;
            }
        }
        self.items.push((id, count));
    }

    /// 源 getCount(id)。
    pub fn get_count(&self, id: i32) -> i32 {
        self.items
            .iter()
            .find(|p| p.0 == id)
            .map(|p| p.1)
            .unwrap_or(0)
    }

    /// 源 getMaxMultipliesOf(v)（:25-54）。
    pub fn max_multiplies_of(&self, v: &ItemPack) -> i32 {
        if v.items.is_empty() {
            return 0;
        }
        let mut min_count = 99;
        for (vid, vcount) in &v.items {
            if *vid <= 0 {
                continue;
            }
            if *vcount == 0 {
                return 0;
            }
            let count = self.get_count(*vid) / vcount;
            if count == 0 {
                return 0;
            }
            min_count = min_count.min(count);
        }
        min_count
    }
}

/// 源 Recipes::getRecipeFor(result)（:571-583）。
pub fn get_recipe_for<'a>(recipes: &'a [Recipe], result: &ItemInstance) -> Option<&'a Recipe> {
    for recipe in recipes {
        let (rid, rcount, raux) = recipe.result();
        if result.id != rid {
            continue;
        }
        if (result.count == 0 && result.aux_value == raux)
            || (result.count == rcount && result.aux_value == raux)
        {
            return Some(recipe);
        }
    }
    None
}

/// 源 Recipes::getItemFor(craftSlots)（:607-636）：修复合并 + 常规匹配。
pub fn get_item_for(recipes: &[Recipe], grid: &Grid) -> Option<ItemInstance> {
    // 源 :609-629：两件同 id、count 均 1、canBeDepleted → 修复合并
    let filled: Vec<&ItemInstance> = grid.iter().flatten().collect();
    if filled.len() == 2 {
        let (first, second) = (filled[0], filled[1]);
        let def = crate::item_table::item(first.id);
        if first.id == second.id
            && first.count == 1
            && second.count == 1
            && def.map(|d| d.can_be_depleted()).unwrap_or(false)
        {
            let max_damage = def.unwrap().max_damage;
            let remaining1 = max_damage - first.aux_value;
            let remaining2 = max_damage - second.aux_value;
            let remaining = (remaining1 + remaining2) + max_damage * 10 / 100;
            let result_damage = (max_damage - remaining).max(0);
            return Some(ItemInstance::new(first.id, 1, result_damage));
        }
    }
    for recipe in recipes {
        if recipe.matches(grid) {
            let (id, count, aux) = recipe.assemble();
            return Some(ItemInstance::new(id, count, aux));
        }
    }
    None
}
