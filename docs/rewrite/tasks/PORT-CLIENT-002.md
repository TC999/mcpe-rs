---
id: PORT-CLIENT-002
title: 位图字体：Font init/buildChar/drawSlow/width/height（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/font.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_font.rs
  - tests/golden/gui/font.json
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/data/font_default.rgba
  - docs/rewrite/tasks/PORT-CLIENT-002.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/Font.h
  - cpp/handheld/src/client/gui/Font.cpp
  - assets/font/default.png
depends_on: [PORT-CLIENT-001, PORT-RENDER-011]
equivalence: L0
estimate: 1d
---

# PORT-CLIENT-002 · 位图字体

## 1. 目标

移植 `Font` 的数据与几何部分：从**真实字体纹理**（`assets/font/default.png`，128×128）
推导 256 个字符宽度、生成字形四边形、生成 `drawSlow`/`drawShadow` 顶点，并提供
`width`/`height`/`sanitize`。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `init`：逐字形自右向左扫描 8 列取首个非空列（`Font.cpp:52-108`） | ✅ |
| `buildChar`：s=7.99、UV/128（`Font.cpp:361-377`） | ✅ |
| `drawSlow` / `drawShadow`（VBO 路径，`Font.cpp:323-358,130-143`） | ✅ |
| `width` / `height` / `sanitize`（`Font.cpp:307-365`） | ✅ |
| `draw()` 的显示列表 + `§` 颜色码路径 | ❌ 依赖 glCallLists 与 16+16 预建色表 |
| 纹理绑定/GL 状态 | ❌ 后端卡 |

## 3. 行为规格（Spec）

    init：对 i∈[0,256)：xt=i%16、yt=i/16；x 从 7 递减到 0，检查列 (xt*8+x, yt*8+y) 是否有 alpha>0；
          首个非空列即 x；若 i==' ' 则强制 x = 4-2 = 2；charWidths[i] = x+2
    buildChar(i,x,y)：ix=(i&15)*8、iy=(i>>4)*8、s=7.99；
          四边形 (x,y+s)、(x+s,y+s)、(x+s,y)、(x,y)，UV = (ix[,+s]/128, iy[,+s]/128)
    drawSlow：darken 时 color = ((color & 0xfcfcfc) >> 2) + (color & 0xff000000)；
          alpha = (0xff000000 & color) >> 24（**无符号→逻辑右移**），为 0 时取 0xff；
          addOffset(x,y)；逐字符 buildChar 并累加 fcharWidths；'\n' 换行（xOffset=0, yOffset+=10）
    drawShadow：先 draw(x+1, y+1, darken=true)，再 draw(x, y)

**易错点**：
- `0xff000000` 在 C++ 是 unsigned 字面量，`& color` 后右移是**逻辑右移**（负数得 255 而非 -1）；
- 空格宽度特例是 4-2=2 → 最终宽度 4；
- `drawShadow` 的暗影偏移 +1 发生在**调用处**（drawShadow），不在 drawSlow 内。

## 4. 映射设计

- `Font { char_widths, fchar_widths, line_height, cols, rows, x, y }`
- `init(&TextureAtlas)`：复用 PORT-RENDER-011 的 PNG 解码（`mc_render::texture`）
- golden 生成器读 `cpp/tools/golden/data/font_default.rgba`（由 PIL 从同一 PNG 导出，含 8 字节头）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：宽度表 256 项、全部字形签名、3 组 drawSlow、阴影、无 alpha、metrics；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/font.json`：宽度表（真实字体推导）+ 256 字形签名 + Hello/多行/阴影/无 alpha 逐顶点 + metrics 全一致 |
| 变异测试 | **8/8 捕获**（扫描起始列、空格特例、字形边长、UV 缩放、alpha 缺省、darken 位移、换行宽度、行高），`build/mutate_font.py` |
| 关键发现 | C++ 无符号字面量导致 alpha 右移为逻辑右移；阴影偏移在调用处 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `draw()` 显示列表 + `§` 颜色码 | glCallLists 16+16 色表 | 略 | 需 GL 列表；`drawSlow` 已覆盖几何 |
| 纹理绑定 | `loadAndBindTexture` | 略 | 后端卡 |

## 8. 开放问题

- **OPEN-Q-1**：`draw()` 的 `§` 颜色码与显示列表路径留给 2D pipeline 卡。
