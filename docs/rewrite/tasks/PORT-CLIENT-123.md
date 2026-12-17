---
id: PORT-CLIENT-123
title: "文字渲染接入与音效引擎"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/sound.rs
depends_on: [PORT-CLIENT-122, PORT-CLIENT-002]
equivalence: L1
estimate: 1d
---

## 1. 目标

把位图字体（PORT-CLIENT-002 已对拍的几何）真正接到 HUD 绘制链路上，
并移植音效仓库与播放判定（`SoundRepository` / `SoundEngine`）。

## 2. 行为规格

- 字体：`Font::init` 从 `font/default.png` 推导 256 项宽度表；`drawShadow` 先画 (x+1,y+1)
  暗影（`darken` 走 `(color & 0xfcfcfc) >> 2 + alpha`）
- 数量文字：坐标乘 `k = 0.5*GuiScale`（Gui.cpp:793-794、:802）
- `SoundEngine::_getVolumeMult`（SoundEngine.cpp:180-188）：`clamp(1.1 - dist*(1/16), -1, 1)`
- `play`（:230-242）：`volume *= options.sound` → `clamp(volume*mult, 0, 1)`，
  `<= 0` 直接返回
- `playUI`（:243-253）：不做距离衰减
- `SoundRepository::get`（SoundRepository.h:27-35）：同名多文件随机取一个
- 音效表：源 `SoundEngine::init` 注册的 44 个名字 / 108 个文件

## 3. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 音频后端 | 平台相关（OpenSL/OpenAL/DirectSound） | 只产出「要播什么」指令 | 02 §12 白名单含 `kira`，接入需 ADR |
| 音效解码 | AAC（`.m4a`） | 未解码 | 同上 |
| 物品名 | `I18n` 语言表 | desc_id 可读化回退 | 另卡 |

## 4. 验收标准

- [x] 音量衰减曲线与源公式一致（0 / 16 / 32 距离三点）
- [x] 静音与未知音效返回 None
- [x] 仓库注册 44 个名字，变体数正确
- [x] `playUI` 不受听者距离影响
- [x] HUD 数量文字与消息/物品名走真实字体

## 5. 证据

| 项 | 结果 |
|---|---|
| 单元 | `sound::tests` 5 项（衰减三点、静音、未知、仓库计数、UI 不衰减） |
| 接线 | `Game::play_sound` / `play_ui_sound` / `drain_sounds`；破坏方块触发 `random.pop` |