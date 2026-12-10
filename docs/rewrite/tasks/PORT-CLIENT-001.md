---
id: PORT-CLIENT-001
title: GUI 2D 绘制基座：GuiComponent 的 fill/gradient/blit（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/gui2d.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_gui_component.rs
  - tests/golden/gui/component.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-001.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/GuiComponent.h
  - cpp/handheld/src/client/gui/GuiComponent.cpp
depends_on: [PORT-RENDER-001]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-001 · GUI 2D 绘制基座

## 1. 目标

在 `mc-client` 建立 GUI 2D 底座：`GuiComponent` 的 `fill` / `fillGradient` /
`fillHorizontalGradient` / 两个 `blit` 重载，全部输出 `Tesselator` 顶点。
26 个 Screen 与 HUD 后续都复用这一层。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `fill`（ARGB→ABGR 交换 R/B + 四边形） | ✅ |
| `fillGradient` / `fillHorizontalGradient`（逐顶点色） | ✅ |
| `blit(int...)` / `blit(float...)`（UV=1/256，z=blitOffset，sw/sh 缺省） | ✅ |
| `drawString` / `drawCenteredString` | ❌ 依赖 Font（下一卡） |
| GL 状态（混合/纹理开关/shade model） | ❌ 由 2D pipeline 卡负责 |

## 3. 行为规格（Spec）

    fill(x0,y0,x1,y1,col)：color = (c&0xff00ff00) | ((c&0xff0000)>>16) | ((c&0xff)<<16)；
      顶点顺序 (x0,y1)、(x1,y1)、(x1,y0)、(x0,y0)
    fillGradient：col1 用于 y0 两顶点、col2 用于 y1 两顶点；顺序 (x1,y0)、(x0,y0)、(x0,y1)、(x1,y1)
    fillHorizontalGradient：col2(x1,y0)、col1(x0,y0)、col1(x0,y1)、col2(x1,y1)
    blit：us=vs=1/256；四边形 (x,y+h)、(x+w,y+h)、(x+w,y)、(x,y)；
      int 版 sw/sh 缺省取 w/h；float 版缺省取 (int)w/(int)h

**易错点**：`fill` 的颜色通道交换只交换 R/B（alpha 与 G 不动）；两个 gradient 的
首顶点配色**相反**（vertical 先 col1，horizontal 先 col2）。

## 4. 映射设计

- `GuiComponent { blit_offset }` + 方法返回 `Vec<Vertex>`（`Tesselator::end`）
- `fill_int`/`fill_gradient_int`/`fill_horizontal_gradient_int`/`blit_int` 对应源的重载
- 新增依赖：无（复用 mc-render::tesselator）；unsafe：无

## 5. 验收标准

1. golden 对拍：9 个用例（int/float fill、两种 gradient、blit 三态 + 两种缺省）；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | `gui/component.json`：9 用例逐顶点位串一致（含 sw/sh 缺省两条路径） |
| 变异测试 | **8/8 捕获**（R/B 交换、fill 顶点序、两种 gradient 首色、UV 缩放、blit 顶点序、int/float 版 sh 缺省），`build/mutate_gui2d.py` |
| 自检 | `fill` 颜色 0x80ff0000 → ABGR 0x800000ff；blit 256px → UV=1.0 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 立即模式 `t.draw()` | 上传 GPU | 返回顶点数组 | 后端分离（02 §8） |
| GL 状态切换 | 调用 `glEnable/glBlendFunc` | 省略 | 2D pipeline 卡 |

## 8. 开放问题

- **OPEN-Q-1**：`Font`（字符四边形/宽度表）需要字体纹理像素数据，单独成卡。
- **OPEN-Q-2**：`drawString/drawCenteredString` 依赖 Font。
