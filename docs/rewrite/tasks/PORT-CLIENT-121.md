---
id: PORT-CLIENT-121
title: "GUI 图标纹理与 HUD 绘制批次"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/textures.rs
  - crates/mc-client/src/asset_paths.rs
  - crates/mc-client/src/hud_render.rs
  - crates/mc-client/build.rs
depends_on: [PORT-CLIENT-120, PORT-CLIENT-011]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

把 HUD 从「纯色块占位」升级为**真实图标纹理**：`gui/icons.png`（准星/生命/气泡）、
`gui/gui.png`（快捷栏底/选中框）、`gui/gui_blocks.png`（槽内物品）按源的
`loadAndBindTexture` 分批绘制；同时建立运行期资源查找与构建期资源复制。

## 2. 行为规格

- 所有 `blit` 的 UV 以**固定 1/256** 为单位（GuiComponent.cpp:31-32），与贴图尺寸无关
- 准星：`(screenWidth/2 - 8, screenHeight/2 - 8, 0, 0, 16, 16)`，**整数除法**（Gui.cpp:509）
- 生命：9×9 图标；闪烁 = `(invulnerableTime/3)%2==1 && invulnerableTime>=10`（:568-569）
- 心跳抖动：`health<=4` 时 `yo += random.nextInt(2)-1`，种子 `tickCount*312871`（:572、:591-593）
- 气泡：`count = ceil((airSupply-2)*10/300)`、`extra = ceil(airSupply*10/300)-count`（:604-614）
- 快捷栏：底色 `glColor4f2(1,1,1,.5)`（:710）→ 左段 `(0,0,slotsWidth,22)`、
  右段 `(180,0,2,22)`（:720-721）；选中框 `(0,22,24,22)`（:733，**仍在 0.5 alpha 状态**）
- 消息：`t = clamp(1 - ticks/200, 0, 1) * 10` 夹到 [0,1] 后平方 ×255（:686-693）
- `blitOffset = -90`（:72）
- 资源查找顺序：`MCPE_ASSETS` → 可执行文件同目录 `assets/` → 仓库根 `assets/`

## 3. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-3 地形图集 | `terrain.png` 打包进 app | 找到即用真实图，缺失回退程序化色块 | 仓库 assets 被 .gitignore 忽略 |
| 资源部署 | 随 app 包 | `build.rs` 复制运行期子集到 exe 同目录 | 进程 cwd 不可控 |
| 物品名 | `I18n::get(desc + ".name")` | 按 desc_id 可读化回退 | 语言表接入另卡 |

## 4. 验收标准

- [x] 准星/生命/气泡/快捷栏/选中框的顶点与 C++ 逐位一致
- [x] 批次按纹理分组，组内顶点数为 6 的倍数
- [x] 纹理集覆盖 8 个源纹理名；缺图回退占位
- [x] `build.rs` 把资源复制到 `target/<profile>/assets`
- [x] fmt / clippy 全绿

## 5. 证据

| 项 | 结果 |
|---|---|
| golden | `tests/golden/client/hud_icon.json`（8 闪烁 + 6 气泡 + 7 透明度 + 6 组顶点） |
| 对拍 | `cargo test -p mc-client --test golden_hud_icon` **2/2** |
| 资源 | `cargo build` 输出「已复制 128 个资源文件到 target/debug/assets」 |
| 实机 | `build/s2_hud_final.png`：心形/准星/快捷栏/选中框按真实纹理采样 |
| 实机发现 | HUD 必须走**独立 2D 管线**（`create_hud_pipeline_for`）且正交矩阵的 z 要按 wgpu 的 [0,1] 重算，否则整层被裁剪 |