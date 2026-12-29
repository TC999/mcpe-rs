//! HUD 绘制（源 client/gui/Gui.cpp:61-127 的 render 主体）。
//!
//! 与 `hud.rs` 的分工：`hud.rs` 是**纯逻辑**（槽位命中、itoa、淡出曲线）；
//! 本模块负责把它们变成**带真实纹理 UV 的顶点**，并按源的
//! `loadAndBindTexture` 语义切成若干批次：
//!
//! | 批次 | 源纹理 | 内容 |
//! |---|---|---|
//! | `gui/icons.png` | 准星、生命、气泡 | `Gui.cpp:506,509,594-612` |
//! | `gui/gui.png` | 快捷栏底、选中框 | `:711,720-721,733` |
//! | `gui/gui_blocks.png` | 槽内物品图标 | `ItemRenderer.cpp:201-226` |
//! | `font/default.png` | 数量文字、消息、物品名 | `Gui.cpp:806` |
//!
//! 所有 UV 以源的 **1/256** 单位换算（`textures::blit_uv`）。

use mc_render::tesselator::{Tesselator, Vertex};

use crate::font::Font;
use crate::hud::{render_on_select_item_name_text, render_slot_text, HudLayout};
use crate::item_icon::{render_gui_item_decorations, render_gui_item_quad};
use crate::textures::{blit_uv, name as tex_name};

/// 源 `Gui::renderHearts` 的心数（`Player::MAX_HEALTH / 2`）。
pub const MAX_HEARTS: i32 = 10;

/// 源 `Gui::blitOffset = -90`（Gui.cpp:72）。
pub const HUD_BLIT_OFFSET: f32 = -90.0;

/// 一批同纹理的顶点（源「绑定纹理 → 批量 draw」的等价结构）。
#[derive(Debug, Clone, PartialEq)]
pub struct HudBatch {
    /// 源 `loadAndBindTexture` 的名字（`terrain.png` / `gui/icons.png` …）。
    pub texture: &'static str,
    pub verts: Vec<Vertex>,
}

/// 快捷栏槽位物品（源 `ItemInstance` 的绘制所需字段）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudSlotItem {
    pub id: i32,
    pub aux: i32,
    pub count: i32,
    pub damage: i32,
    pub max_damage: i32,
}

/// 单次 HUD 绘制的输入（源 `Minecraft` / `Player` / `GameMode` 的只读快照）。
#[derive(Debug, Clone)]
pub struct HudInput {
    /// 源 `minecraft->width` / `height`（物理像素）。
    pub width: i32,
    pub height: i32,
    /// 源 `Gui::InvGuiScale`。
    pub inv_gui_scale: f32,
    /// 源 `gameMode->canHurtPlayer()`。
    pub can_hurt_player: bool,
    /// 源 `gameMode->isSurvivalType()`。
    pub is_survival: bool,
    /// 源 `player->health`。
    pub health: i32,
    /// 源 `player->lastHealth`。
    pub last_health: i32,
    /// 源 `player->invulnerableTime`。
    pub invulnerable_time: i32,
    /// 源 `player->isUnderLiquid(water)`。
    pub under_water: bool,
    /// 源 `player->airSupply`。
    pub air_supply: i32,
    /// 源 `inventory->selected`。
    pub selected: i32,
    /// 源 `Gui::tickCount`（心形抖动随机种子）。
    pub tick_count: i32,
    /// 源 `guiMessages`（text, ticks）。
    pub messages: Vec<(String, i32)>,
    /// 源 `itemNameOverlayTime`。
    pub item_name_overlay_time: f32,
    /// 当前选中物品的显示名（源 `item->getName()`）。
    pub selected_item_name: Option<String>,
    /// 快捷栏各槽物品（源 `inventory->getItem(i)`）。
    pub slots: Vec<Option<HudSlotItem>>,
}

impl HudInput {
    /// 源 `Gui::render` 里的 `screenWidth/screenHeight`（Gui.cpp:70-71）。
    pub fn screen_size(&self) -> (i32, i32) {
        (
            (self.width as f32 * self.inv_gui_scale) as i32,
            (self.height as f32 * self.inv_gui_scale) as i32,
        )
    }

    /// 源 `Gui::render` 的 `ySlot = screenHeight - 16 - 3`（Gui.cpp:81）。
    pub fn y_slot(&self) -> i32 {
        self.screen_size().1 - 16 - 3
    }
}

/// 源 `Gui::renderHearts` 的闪烁判定（Gui.cpp:568-569）。
pub fn hearts_blink(invulnerable_time: i32) -> bool {
    let mut blink = (invulnerable_time / 3) % 2 == 1;
    if invulnerable_time < 10 {
        blink = false;
    }
    blink
}

/// 源 `Gui::renderBubbles` 的气泡计数（Gui.cpp:604-614）：返回 (满, 半) 个数。
pub fn bubble_counts(air_supply: i32, total_air_supply: i32) -> (i32, i32) {
    let count = ((air_supply - 2) as f32 * 10.0 / total_air_supply as f32).ceil() as i32;
    let extra = ((air_supply as f32) * 10.0 / total_air_supply as f32).ceil() as i32 - count;
    (count.max(0), extra.max(0))
}

/// 源 `Gui::renderChatMessages` 的单条透明度（Gui.cpp:686-693）。
pub fn message_alpha(ticks: i32) -> i32 {
    let mut t = ticks as f32 / (20.0 * 10.0);
    t = 1.0 - t;
    t *= 10.0;
    // 源为两个独立 if（Gui.cpp:690-691），用 clamp 语义等价
    t = t.clamp(0.0, 1.0);
    t = t * t;
    (255.0 * t) as i32
}

/// 源 `Gui::renderToolBar` 的槽位基址（Gui.cpp:715-717）。
pub fn toolbar_base(layout: &HudLayout) -> (i32, i32) {
    layout.get_slot_pos(0)
}

/// 按纹理分桶的 HUD 顶点累积器（源 `Tesselator` + `loadAndBindTexture` 的等价物）。
pub struct HudPainter {
    t: Tesselator,
    batches: Vec<HudBatch>,
    current: &'static str,
}

impl HudPainter {
    pub fn new() -> Self {
        HudPainter {
            t: Tesselator::new(),
            batches: Vec::new(),
            current: tex_name::GUI_ICONS,
        }
    }

    /// 源 `textures->loadAndBindTexture(name)`：切换当前批次。
    pub fn bind(&mut self, texture: &'static str) {
        self.current = texture;
    }

    fn push(&mut self, verts: Vec<Vertex>) {
        if verts.is_empty() {
            return;
        }
        if let Some(b) = self
            .batches
            .iter_mut()
            .rev()
            .find(|b| b.texture == self.current)
        {
            b.verts.extend(verts);
            return;
        }
        self.batches.push(HudBatch {
            texture: self.current,
            verts,
        });
    }

    /// 源 `GuiComponent::blit`：像素坐标 → 1/256 UV。
    #[allow(clippy::too_many_arguments)]
    pub fn blit(
        &mut self,
        x: f32,
        y: f32,
        sx: i32,
        sy: i32,
        w: f32,
        h: f32,
        sw: i32,
        sh: i32,
        color: u32,
        z: f32,
    ) {
        let sw = if sw == 0 { w as i32 } else { sw };
        let sh = if sh == 0 { h as i32 } else { sh };
        let [u0, v0, u1, v1] = blit_uv(sx, sy, sw, sh);
        self.t.begin_quads();
        self.t.color_abgr(color);
        // 源顶点序：(x, y+h, u0, v1) (x+w, y+h, u1, v1) (x+w, y, u1, v0) (x, y, u0, v0)
        self.t.vertex_uv(x, y + h, z, u0, v1);
        self.t.vertex_uv(x + w, y + h, z, u1, v1);
        self.t.vertex_uv(x + w, y, z, u1, v0);
        self.t.vertex_uv(x, y, z, u0, v0);
        let v = self.t.end();
        self.push(v);
    }

    /// 源 `GuiComponent::fill`（无纹理；用 icons 批次承载，顶点色为纯色）。
    pub fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, col: i32, z: f32) {
        let c = col as u32;
        let color = (c & 0xff00_ff00) | ((c & 0x00ff_0000) >> 16) | ((c & 0x0000_00ff) << 16);
        self.t.begin_quads();
        self.t.color_abgr(color);
        // 源 fill 的 UV 取当前绑定纹理的左上角像素（GL_MODULATE 下近似纯色）
        let uv = blit_uv(0, 0, 1, 1);
        let (u, v) = (uv[0] + 0.5 / 256.0, uv[1] + 0.5 / 256.0);
        self.t.vertex_uv(x0, y1, z, u, v);
        self.t.vertex_uv(x1, y1, z, u, v);
        self.t.vertex_uv(x1, y0, z, u, v);
        self.t.vertex_uv(x0, y0, z, u, v);
        let verts = self.t.end();
        self.push(verts);
    }

    /// 位图字体绘制（源 `Font::drawShadow`）。
    pub fn text_shadow(&mut self, font: &Font, s: &str, x: f32, y: f32, color: i32) {
        let verts = font.draw_shadow_slow(&mut self.t, s, x, y, color);
        self.push(verts);
    }

    /// 取出全部批次（顺序 = 源的绑定顺序）。
    pub fn finish(self) -> Vec<HudBatch> {
        self.batches
    }
}

impl Default for HudPainter {
    fn default() -> Self {
        Self::new()
    }
}

/// 构建一帧 HUD 的批次序列（源 `Gui::render` 的绘制顺序）。
///
/// 顺序：准星 → 生命/气泡 → 快捷栏底 → 选中框 → 物品图标 → 伤害条
///       → 数量文字 → 消息 → 选中物品名。
pub fn build_hud(input: &HudInput, font: &Font, layout: &HudLayout) -> Vec<HudBatch> {
    let mut p = HudPainter::new();
    let (sw, sh) = input.screen_size();
    let y_slot = input.y_slot();
    let z = HUD_BLIT_OFFSET;

    // ---- 准星（Gui.cpp:505-510）
    p.bind(tex_name::GUI_ICONS);
    // 源 Gui.cpp:509 用整数除法 screenWidth/2（不是浮点 /2）
    p.blit(
        (sw / 2 - 8) as f32,
        (sh / 2 - 8) as f32,
        0,
        0,
        16.0,
        16.0,
        16,
        16,
        0xffff_ffff,
        z,
    );

    // ---- 生命 + 气泡（Gui.cpp:83-91）
    if input.can_hurt_player {
        let blink = hearts_blink(input.invulnerable_time);
        // 源 Gui.cpp:572：random.setSeed(tickCount * 312871)
        let mut rnd = mc_core::random::Random::new(input.tick_count as i64 * 312_871);
        for i in 0..MAX_HEARTS {
            let ip2 = i + i + 1;
            let mut yo = 2;
            let xo = 2 + i * 8;
            if input.health <= 4 {
                yo += rnd.next_int_bounded(2) - 1;
            }
            let bg = if blink { 1 } else { 0 };
            p.blit(
                xo as f32,
                yo as f32,
                16 + bg * 9,
                0,
                9.0,
                9.0,
                9,
                9,
                0xffff_ffff,
                z,
            );
            if blink {
                if ip2 < input.last_health {
                    heart(&mut p, xo, yo, 6, z);
                } else if ip2 == input.last_health {
                    heart(&mut p, xo, yo, 7, z);
                }
            }
            if ip2 < input.health {
                heart(&mut p, xo, yo, 4, z);
            } else if ip2 == input.health {
                heart(&mut p, xo, yo, 5, z);
            }
        }
        if input.under_water {
            let (full, half) = bubble_counts(input.air_supply, mc_world::entity::TOTAL_AIR_SUPPLY);
            for i in 0..(full + half) {
                let xo = i * 8 + 2;
                let sx = if i < full { 16 } else { 25 };
                p.blit(xo as f32, 12.0, sx, 18, 9.0, 9.0, 9, 9, 0xffff_ffff, z);
            }
        }
    }

    // ---- 快捷栏底（Gui.cpp:710-721）：半透明白 + gui.png 两段
    p.bind(tex_name::GUI);
    let (x_base, y_base) = toolbar_base(layout);
    let slots_width = 20 * layout.num_slots;
    p.blit(
        x_base as f32,
        y_base as f32,
        0,
        0,
        slots_width as f32,
        22.0,
        slots_width,
        22,
        0x80ff_ffff,
        z,
    );
    p.blit(
        (x_base + slots_width) as f32,
        y_base as f32,
        180,
        0,
        2.0,
        22.0,
        2,
        22,
        0x80ff_ffff,
        z,
    );
    // 选中框（:733）：源此处仍在 glColor4f2(1,1,1,.5) 状态（:734 才复位）
    let sel_x = x_base - 1 + 20 * input.selected;
    p.blit(
        sel_x as f32,
        (y_base - 1) as f32,
        0,
        22,
        24.0,
        22.0,
        24,
        22,
        0x80ff_ffff,
        z,
    );

    // ---- 槽内物品（Gui.cpp:752-772）+ 伤害条（:774-785）
    p.bind(tex_name::GUI_BLOCKS);
    let base_item_x = x_base + 3;
    for i in 0..(layout.num_slots - 1) {
        let x = (base_item_x + i * 20) as f32;
        let y = y_slot as f32;
        if let Some(item) = input.slots.get(i as usize).copied().flatten() {
            if let Some(verts) = render_gui_item_quad(
                &mut p.t, item.id, item.aux, item.count, true, x, y, 16.0, 16.0,
            ) {
                p.push(verts);
            }
            let dec = render_gui_item_decorations(
                &mut p.t,
                item.count,
                item.damage,
                item.max_damage,
                x,
                y,
            );
            p.push(dec);
        }
    }

    // ---- 数量文字（Gui.cpp:790-807）：坐标乘 k = 0.5*GuiScale
    if input.is_survival {
        p.bind(tex_name::FONT);
        let k = 0.5 * layout.gui_scale;
        for i in 0..(layout.num_slots - 1) {
            let x = (base_item_x + i * 20) as f32;
            if let Some(item) = input.slots.get(i as usize).copied().flatten() {
                if item.count >= 0 {
                    if let Some(verts) = render_slot_text(
                        font,
                        &mut p.t,
                        item.count,
                        true,
                        k * x,
                        k * y_slot as f32 + 1.0,
                        true,
                    ) {
                        p.push(verts);
                    }
                }
            }
        }
    }

    // ---- 消息（Gui.cpp:670-707）
    let base_y = sh - 48;
    for (i, (msg, ticks)) in input.messages.iter().take(10).enumerate() {
        if *ticks >= 20 * 10 {
            continue;
        }
        let alpha = message_alpha(*ticks);
        if alpha <= 0 {
            continue;
        }
        let x = 2.0f32;
        let y = (base_y - i as i32 * 9) as f32;
        p.bind(tex_name::GUI_ICONS);
        p.fill(x, y - 1.0, x + 120.0, y + 8.0, (alpha / 2) << 24, z);
        p.bind(tex_name::FONT);
        let color = 0x00ff_ffffi32.wrapping_add(alpha << 24);
        p.text_shadow(font, msg, x, y, color);
    }

    // ---- 选中物品名（Gui.cpp:652-668）
    if input.item_name_overlay_time < 1.0 {
        if let Some(name) = &input.selected_item_name {
            p.bind(tex_name::FONT);
            if let Some((_alpha, verts)) = render_on_select_item_name_text(
                font,
                &mut p.t,
                input.item_name_overlay_time,
                name,
                sw,
                y_slot,
            ) {
                p.push(verts);
            }
        }
    }

    p.finish()
}

/// 单颗心的图标（源 `Gui.cpp:596-600` 的 `16 + n*9, 0, 9, 9`）。
fn heart(p: &mut HudPainter, xo: i32, yo: i32, n: i32, z: f32) {
    p.blit(
        xo as f32,
        yo as f32,
        16 + n * 9,
        0,
        9.0,
        9.0,
        9,
        9,
        0xffff_ffff,
        z,
    );
}

/// 源 `Gui::renderVignette` 的全屏四边形（Gui.cpp:268-291）。
pub fn vignette_quad(width: f32, height: f32) -> Vec<Vertex> {
    let mut t = Tesselator::new();
    t.begin_quads();
    t.vertex_uv(0.0, height, -90.0, 0.0, 1.0);
    t.vertex_uv(width, height, -90.0, 1.0, 1.0);
    t.vertex_uv(width, 0.0, -90.0, 1.0, 0.0);
    t.vertex_uv(0.0, 0.0, -90.0, 0.0, 0.0);
    t.end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hearts_blink_matches_source_rule() {
        assert!(!hearts_blink(0));
        assert!(!hearts_blink(9), "invulnerableTime < 10 时不闪");
        assert!(!hearts_blink(12), "12/3=4 为偶数 → 不闪");
        assert!(hearts_blink(15), "15/3=5 为奇数 → 闪");
    }

    #[test]
    fn bubble_counts_follow_ceil_rule() {
        let total = mc_world::entity::TOTAL_AIR_SUPPLY;
        assert_eq!(bubble_counts(total, total), (10, 0));
        // airSupply=2 → count = ceil(0) = 0，extra = ceil(20/300) = 1
        let (full, half) = bubble_counts(2, total);
        assert_eq!(full, 0);
        assert_eq!(half, 1);
        // airSupply=0 → count = ceil(-2*10/300) = ceil(-0.067) = 0（clamp 后 0），extra = 0
        assert_eq!(bubble_counts(0, total), (0, 0));
    }

    #[test]
    fn message_alpha_fades_over_ten_seconds() {
        // 源 Gui.cpp:686-693：t = 1 - ticks/200，再 ×10 夹到 [0,1]，平方后 ×255。
        // ticks=0 → t=10 → 夹 1 → 255；ticks=200 → t=0 → 0。
        assert_eq!(message_alpha(0), 255);
        assert_eq!(message_alpha(20 * 10), 0);
        // 只有 ticks > 180（最后 1 秒）才真正开始淡出：t=1-190/200=0.05 → ×10=0.5 → 0.25*255=63
        assert_eq!(message_alpha(100), 255, "前 9 秒保持全不透明");
        let mid = message_alpha(190);
        assert!(mid > 0 && mid < 255, "最后 1 秒应处于淡出区间：{mid}");
    }

    #[test]
    fn y_slot_matches_source_formula() {
        let input = HudInput {
            width: 640,
            height: 480,
            inv_gui_scale: 1.0 / 3.0,
            can_hurt_player: true,
            is_survival: true,
            health: 20,
            last_health: 20,
            invulnerable_time: 0,
            under_water: false,
            air_supply: 300,
            selected: 0,
            tick_count: 0,
            messages: Vec::new(),
            item_name_overlay_time: 2.0,
            selected_item_name: None,
            slots: Vec::new(),
        };
        assert_eq!(input.screen_size(), (213, 160));
        assert_eq!(input.y_slot(), 160 - 19);
    }

    #[test]
    fn batches_are_grouped_by_texture() {
        let font = Font::new();
        let input = HudInput {
            width: 640,
            height: 480,
            inv_gui_scale: 1.0 / 3.0,
            can_hurt_player: true,
            is_survival: true,
            health: 20,
            last_health: 20,
            invulnerable_time: 0,
            under_water: false,
            air_supply: 300,
            selected: 0,
            tick_count: 0,
            messages: Vec::new(),
            item_name_overlay_time: 2.0,
            selected_item_name: None,
            slots: vec![None; 9],
        };
        let batches = build_hud(&input, &font, &HudLayout::default());
        assert!(!batches.is_empty());
        // 每个批次内顶点数必须是 6 的倍数（quad 展开）
        for b in &batches {
            assert_eq!(b.verts.len() % 6, 0, "{} 的顶点数应为 6 的倍数", b.texture);
        }
        // 准星 + 生命 + 快捷栏 至少各占一个批次
        assert!(batches.iter().any(|b| b.texture == tex_name::GUI_ICONS));
        assert!(batches.iter().any(|b| b.texture == tex_name::GUI));
    }
}
