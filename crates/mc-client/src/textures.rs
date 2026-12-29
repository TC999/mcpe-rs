//! 运行期纹理集（源 `client/renderer/Textures.cpp`）。
//!
//! # 范围
//!
//! 源 `Textures` 维护 `name -> TextureId` 的缓存，并在 `loadAndBindTexture`
//! 时按名字上传到 GL。Rust 侧同样按名字缓存**解码后的 RGBA**，由渲染层
//! 一次性上传；本模块只负责「名字 → 图像」与图集坐标，不碰 GPU。
//!
//! # 与源的关键差异
//!
//! - 源按需惰性加载并上传；这里一次性把运行期用到的几张图解码好（体积小，
//!   启动开销可忽略），避免逐帧 IO。
//! - 缺图时回退程序化占位（差异登记 D-3）：`terrain.png` → 256×256 色块图集，
//!   `gui/icons.png` → 全透明（HUD 图标不画而不是画错色块）。
//!
//! # 图集坐标
//!
//! 源所有 `blit` 都以 **1/256** 为单位给出像素坐标（`GuiComponent.cpp:31`），
//! 因此 UV 换算固定为 `px / 256`，与贴图实际尺寸无关——见
//! [`blit_uv`]。这一点是 PORT-CLIENT-001 对拍确认的源行为。

use mc_render::texture::{decode_png, TextureAtlas};

use crate::asset_paths::read_asset;
use crate::atlas::procedural_atlas;

/// 源 `Textures` 用到的纹理名（与源字符串逐字一致）。
pub mod name {
    pub const TERRAIN: &str = "terrain.png";
    pub const PARTICLES: &str = "particles.png";
    pub const GUI: &str = "gui/gui.png";
    pub const GUI_ICONS: &str = "gui/icons.png";
    pub const GUI_ITEMS: &str = "gui/items.png";
    pub const GUI_BLOCKS: &str = "gui/gui_blocks.png";
    pub const DIRT: &str = "gui/background.png";
    pub const FONT: &str = "font/default.png";
    /// 开始菜单标题（源 `StartMenuScreen::render` 的 `gui/title.png`）。
    pub const TITLE: &str = "gui/title.png";
    /// 选世界屏的存档预览图（源 `WorldSelectionList::commit` 的 `gui/default_world.png`）。
    pub const DEFAULT_WORLD: &str = "gui/default_world.png";
    /// 纯色填充用的 1x1 白纹理（源关闭 GL_TEXTURE_2D 的 `fill`/纯色 quad 的等价物，PORT-NET-134）。
    pub const WHITE: &str = "white";
    // ---- 生物贴图（源 `Mob::getTexture()` 的 `mob/*.png`；PORT-CLIENT-127）----
    pub const MOB_CHAR: &str = "mob/char.png";
    pub const MOB_CHICKEN: &str = "mob/chicken.png";
    pub const MOB_COW: &str = "mob/cow.png";
    pub const MOB_CREEPER: &str = "mob/creeper.png";
    pub const MOB_PIG: &str = "mob/pig.png";
    pub const MOB_PIGZOMBIE: &str = "mob/pigzombie.png";
    pub const MOB_SHEEP: &str = "mob/sheep.png";
    pub const MOB_SHEEP_FUR: &str = "mob/sheep_fur.png";
    pub const MOB_SKELETON: &str = "mob/skeleton.png";
    pub const MOB_SPIDER: &str = "mob/spider.png";
    pub const MOB_ZOMBIE: &str = "mob/zombie.png";
    // ---- 护甲贴图（源 `PlayerRenderer.cpp:7-13` 的 `armorFilenames[10]`；PORT-CLIENT-133）----
    pub const ARMOR_CLOTH_1: &str = "armor/cloth_1.png";
    pub const ARMOR_CLOTH_2: &str = "armor/cloth_2.png";
    pub const ARMOR_CHAIN_1: &str = "armor/chain_1.png";
    pub const ARMOR_CHAIN_2: &str = "armor/chain_2.png";
    pub const ARMOR_IRON_1: &str = "armor/iron_1.png";
    pub const ARMOR_IRON_2: &str = "armor/iron_2.png";
    pub const ARMOR_DIAMOND_1: &str = "armor/diamond_1.png";
    pub const ARMOR_DIAMOND_2: &str = "armor/diamond_2.png";
    pub const ARMOR_GOLD_1: &str = "armor/gold_1.png";
    pub const ARMOR_GOLD_2: &str = "armor/gold_2.png";
}

/// 源 `blit` 的像素→UV 换算（`GuiComponent.cpp:31-32`）：固定 1/256。
pub const BLIT_UNIT: f32 = 1.0 / 256.0;

/// 纹理集：名字 → 解码后的 RGBA。
#[derive(Debug, Clone, Default)]
pub struct Textures {
    entries: Vec<(String, TextureAtlas)>,
}

impl Textures {
    /// 空集（全部回退占位）。
    pub fn new() -> Self {
        Textures {
            entries: Vec::new(),
        }
    }

    /// 按源顺序加载运行期纹理；缺图时回退占位图（D-3）。
    pub fn load_default() -> Self {
        let mut t = Textures::new();

        // terrain.png：3D 图集；缺失时用程序化图集（差异登记 D-3）
        match load_png("images/terrain.png") {
            Some(a) => t.insert(name::TERRAIN, a),
            None => t.insert(
                name::TERRAIN,
                TextureAtlas {
                    width: crate::atlas::ATLAS_SIZE,
                    height: crate::atlas::ATLAS_SIZE,
                    rgba: procedural_atlas(),
                },
            ),
        }
        // 其余贴图：缺失时插入全透明占位，保证 UV 与尺寸稳定
        for (rel, key, size) in [
            ("images/particles.png", name::PARTICLES, 128u32),
            ("images/gui/gui.png", name::GUI, 256),
            ("images/gui/icons.png", name::GUI_ICONS, 256),
            ("images/gui/items.png", name::GUI_ITEMS, 256),
            ("images/gui/gui_blocks.png", name::GUI_BLOCKS, 512),
            ("images/gui/background.png", name::DIRT, 16),
            ("font/default.png", name::FONT, 128),
            ("images/gui/title.png", name::TITLE, 64),
            ("images/gui/default_world.png", name::DEFAULT_WORLD, 64),
        ] {
            let atlas = load_png(rel).unwrap_or_else(|| transparent(size, size));
            t.insert(key, atlas);
        }
        // 生物贴图（源 `Mob::getTexture()`；实体渲染按名字绑定）。
        // 缺图回退 64×32 全透明：模型 UV 是 64/32 表空间，尺寸需保持比例。
        for (rel, key) in [
            ("images/mob/char.png", name::MOB_CHAR),
            ("images/mob/chicken.png", name::MOB_CHICKEN),
            ("images/mob/cow.png", name::MOB_COW),
            ("images/mob/creeper.png", name::MOB_CREEPER),
            ("images/mob/pig.png", name::MOB_PIG),
            ("images/mob/pigzombie.png", name::MOB_PIGZOMBIE),
            ("images/mob/sheep.png", name::MOB_SHEEP),
            ("images/mob/sheep_fur.png", name::MOB_SHEEP_FUR),
            ("images/mob/skeleton.png", name::MOB_SKELETON),
            ("images/mob/spider.png", name::MOB_SPIDER),
            ("images/mob/zombie.png", name::MOB_ZOMBIE),
        ] {
            let atlas = load_png(rel).unwrap_or_else(|| transparent(64, 32));
            t.insert(key, atlas);
        }
        // 护甲贴图（源 `PlayerRenderer.cpp:7-13`；PORT-CLIENT-133）。
        for (rel, key) in [
            ("images/armor/cloth_1.png", name::ARMOR_CLOTH_1),
            ("images/armor/cloth_2.png", name::ARMOR_CLOTH_2),
            ("images/armor/chain_1.png", name::ARMOR_CHAIN_1),
            ("images/armor/chain_2.png", name::ARMOR_CHAIN_2),
            ("images/armor/iron_1.png", name::ARMOR_IRON_1),
            ("images/armor/iron_2.png", name::ARMOR_IRON_2),
            ("images/armor/diamond_1.png", name::ARMOR_DIAMOND_1),
            ("images/armor/diamond_2.png", name::ARMOR_DIAMOND_2),
            ("images/armor/gold_1.png", name::ARMOR_GOLD_1),
            ("images/armor/gold_2.png", name::ARMOR_GOLD_2),
        ] {
            let atlas = load_png(rel).unwrap_or_else(|| transparent(64, 32));
            t.insert(key, atlas);
        }
        // 1x1 白纹理：屏幕 UI 的无纹理纯色填充（源 `glDisable(GL_TEXTURE_2D)`）
        t.insert(
            name::WHITE,
            TextureAtlas {
                width: 1,
                height: 1,
                rgba: vec![255, 255, 255, 255],
            },
        );
        t
    }

    /// 插入/替换一张纹理（源 `Textures::loadTexture` 的缓存语义）。
    pub fn insert(&mut self, key: &str, atlas: TextureAtlas) {
        if let Some(slot) = self.entries.iter_mut().find(|(k, _)| k == key) {
            slot.1 = atlas;
        } else {
            self.entries.push((key.to_string(), atlas));
        }
    }

    /// 按名取纹理（源 `Textures::get`）。
    pub fn get(&self, key: &str) -> Option<&TextureAtlas> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, a)| a)
    }

    /// 遍历全部纹理（`(名字, 图集)`，按插入顺序）。
    pub fn iter(&self) -> impl Iterator<Item = (&str, &TextureAtlas)> + '_ {
        self.entries.iter().map(|(k, a)| (k.as_str(), a))
    }

    /// 纹理数量（测试用）。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空集。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// 源 `GuiComponent::blit` 的 UV：`(sx, sy, sw, sh)` 像素 → `[u0, v0, u1, v1]`。
///
/// `sw`/`sh` 为 0 时取 `w`/`h`（源 `GuiComponent.cpp:29-30` 与 :43-44 的两套缺省）。
pub fn blit_uv(sx: i32, sy: i32, sw: i32, sh: i32) -> [f32; 4] {
    [
        sx as f32 * BLIT_UNIT,
        sy as f32 * BLIT_UNIT,
        (sx + sw) as f32 * BLIT_UNIT,
        (sy + sh) as f32 * BLIT_UNIT,
    ]
}

/// 源 `Tile::getTexture` 的图集 UV（16×16 tile / 256 图集）。
pub fn tile_uv(idx: i32) -> [f32; 4] {
    mc_render::texture::atlas_tile_uv(idx)
}

fn load_png(relative: &str) -> Option<TextureAtlas> {
    let bytes = read_asset(relative)?;
    decode_png(&bytes).ok()
}

fn transparent(w: u32, h: u32) -> TextureAtlas {
    TextureAtlas {
        width: w,
        height: h,
        rgba: vec![0u8; (w * h * 4) as usize],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blit_uv_uses_fixed_256_unit() {
        let uv = blit_uv(0, 0, 16, 16);
        assert_eq!(uv, [0.0, 0.0, 16.0 / 256.0, 16.0 / 256.0]);
        // 源 :35-38 的顶点顺序：(x,y+h) 用 (sx, sy+sh)、(x+w,y) 用 (sx+sw, sy)
        let uv = blit_uv(182, 0, 2, 22);
        assert_eq!(uv[2], 184.0 / 256.0);
        assert_eq!(uv[3], 22.0 / 256.0);
    }

    #[test]
    fn default_textures_cover_all_source_names() {
        let t = Textures::load_default();
        for key in [
            name::TERRAIN,
            name::PARTICLES,
            name::GUI,
            name::GUI_ICONS,
            name::GUI_ITEMS,
            name::GUI_BLOCKS,
            name::DIRT,
            name::FONT,
            name::TITLE,
            // 选世界屏列表预览图（`WorldSelectionList::commit` 的 `gui/default_world.png`；PORT-CLIENT-126）。
            name::DEFAULT_WORLD,
            // 生物贴图（源 `Mob::getTexture()`；PORT-CLIENT-127）。
            name::MOB_CHAR,
            name::MOB_CHICKEN,
            name::MOB_COW,
            name::MOB_CREEPER,
            name::MOB_PIG,
            name::MOB_PIGZOMBIE,
            name::MOB_SHEEP,
            name::MOB_SHEEP_FUR,
            name::MOB_SKELETON,
            name::MOB_SPIDER,
            name::MOB_ZOMBIE,
            // 护甲贴图（源 `PlayerRenderer.cpp:7-13`；PORT-CLIENT-133）。
            name::ARMOR_CLOTH_1,
            name::ARMOR_CLOTH_2,
            name::ARMOR_CHAIN_1,
            name::ARMOR_CHAIN_2,
            name::ARMOR_IRON_1,
            name::ARMOR_IRON_2,
            name::ARMOR_DIAMOND_1,
            name::ARMOR_DIAMOND_2,
            name::ARMOR_GOLD_1,
            name::ARMOR_GOLD_2,
        ] {
            assert!(t.get(key).is_some(), "缺少纹理 {key}");
        }
        assert!(t.get(name::WHITE).is_some());
        // 10 张运行期 + 1 张白纹理 + 11 张生物贴图 + 10 张护甲贴图
        assert_eq!(t.len(), 32);
    }

    #[test]
    fn terrain_falls_back_to_procedural_when_asset_missing() {
        // 无论仓库里有没有 terrain.png，terrain 都必须是 256×256 的 RGBA。
        let t = Textures::load_default();
        let terrain = t.get(name::TERRAIN).expect("terrain");
        assert_eq!(terrain.width, 256);
        assert_eq!(terrain.height, 256);
        assert_eq!(terrain.rgba.len(), 256 * 256 * 4);
    }

    #[test]
    fn missing_asset_inserts_transparent_placeholder() {
        let t = Textures::load_default();
        let font = t.get(name::FONT).expect("font");
        // 字体图必须存在且边长 128（源 Font 的 16×16 字形网格）
        assert_eq!(font.width, 128);
        assert_eq!(font.height, 128);
    }

    #[test]
    fn insert_replaces_existing_entry() {
        let mut t = Textures::new();
        t.insert("a", transparent(2, 2));
        t.insert("a", transparent(4, 4));
        assert_eq!(t.len(), 1);
        assert_eq!(t.get("a").unwrap().width, 4);
    }
}
