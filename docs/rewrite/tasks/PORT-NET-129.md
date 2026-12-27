---
id: PORT-NET-129
title: "ADR-002 阶段 4c 后续-12：HUD 消息字体宽度自动折行（Gui::addMessage wrap）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-129.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-128]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-125 §4 差异 1）

源 `Gui::addMessage`（Gui.cpp:234-254）按 `font->width` 折行（`MAX_MESSAGE_WIDTH = c.guiWidth = width * invGuiScale`）。
Rust 此前 HUD 直接显示原始字符串（长消息溢出屏幕），本卡补字体宽度折行。

## 1. 目标

1. `play::wrap_message_lines(font: &Font, message: &str, max_width: i32) -> Vec<String>`：
   复刻源折行循环（Gui.cpp:239-246）：整串宽度 > max 时取最大前缀（`font.width(prefix) <= max_width`）为一行，循环至剩余不超限；
2. `PlayApp::hud_batches`（remote 模式）：`max_width = (width as f32 * (1.0 / 3.0)) as i32`（源 `Gui::init` 的 `c.guiWidth = (int)(width * invGuiScale)`）；
   对每条 `remote_gui_messages` 折行，输出 `(line, ticks)` 到 `HudInput.messages`；
3. 单元测试 `wrap_message_lines_splits_by_font_width`（字宽 6、max 12 → 2 字符/行；含空串/边界）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 常规折行 | 字宽 6，max 12，`"abcdef"` | `["ab", "cd", "ef"]` | L1 |
| 2 | 尾段不足 | 字宽 6，max 12，`"abcde"` | `["ab", "cd", "e"]` | L1 |
| 3 | 不需折行 | `"ab"` max 12 | `["ab"]` | L1 |
| 4 | 空串 | `""` max 12 | `[""]` | L1 |
| 5 | HUD 接入 | remote `hud_batches(width=360,...)`，消息超 `width/3` | 多行 `(line, ticks)`，ticks 与原消息一致；单机 messages 仍空 | L1 |

## 3. 源行为笔记

- `Gui::Gui()`（Gui.cpp:44）：`MAX_MESSAGE_WIDTH(240)` 初值；
- `Gui::onConfigChanged(const Config& c)`（Gui.cpp:417）：`MAX_MESSAGE_WIDTH = c.guiWidth`；
- `IConfigListener.h:16`：`this->guiWidth = (int)(width * invGuiScale);`；
- `Gui::addMessage`（Gui.cpp:234-254）：`while (font->width(string) > MAX_MESSAGE_WIDTH) { i=1; while (i < len && font->width(substr(0,i+1)) <= MAX) i++; addMessage(substr(0,i)); string = string.substr(i); }` 然后 `GuiMessage{ticks=0}` 插入 `guiMessages.begin()`，>30 条 `pop_back`；
- `Gui::renderChatMessages`（Gui.cpp:685-707）：遍历 guiMessages 前 10 条，`ticks < 200 || isChatting` 才显示，alpha 按 ticks（Rust `hud_render::message_alpha` 已实现）。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：新增 `pub fn wrap_message_lines(font, message, max_width)`：
  `rest: Vec<char>`；`while font.width(&whole) > max_width`：`i = 1`，`while i < len && font.width(prefix[i+1]) <= max_width { i += 1 }`，push 前 i 字符并截断；最后 push 剩余；
- `PlayApp::hud_batches`：`let max_width = (width as f32 * (1.0 / 3.0)) as i32;`；对 `game.remote_gui_messages` 折行展开成 `(line, ticks)`（仅 remote）；
- 测试：`play.rs` 单元 `wrap_message_lines_splits_by_font_width`（`Font::new()` 后直接设置 `char_widths = 6`）；
- 差异登记：
  1. 源把折行结果逐段递归 `addMessage` 插入 `guiMessages.begin()` → 显示顺序为**末段在前**（源行为怪癖）；Rust 在显示时按自然阅读顺序展开（`lines` 原序），登记差异；
  2. 源按字节 `substr` 折行（多字节 UTF-8 可能被截断）；Rust 按 `char` 边界折行（ASCII 等价；非 ASCII 更安全，差异）；
  3. 源 30 条上限按折行后的 `GuiMessage` 计数；Rust 上限按 handler 原始消息（`remote_gui_messages`，≤30）计，折行后可多于 30 行；差异；
  4. `isChatting` 强制显示未建模（无聊天屏，既有）；单机 HUD messages 仍空（无消息源，既有）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `wrap_message_lines` 与源折行循环等价（ASCII 字符）；HUD `HudInput.messages` 接入；
- [x] 单元测试覆盖常规/尾段/不折行/空串；既有测试与 golden 全绿；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-12：HUD 消息字体宽度自动折行 |
| 实现 | `play.rs`：`wrap_message_lines`（字体宽度贪心折行）；`PlayApp::hud_batches` remote 消息按 `width * invGuiScale` 折行展开 `(line, ticks)` |
| 测试 | `mc-client --lib` **60/60**（+1 `wrap_message_lines_splits_by_font_width`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、网格粒度等） |
