---
id: PORT-CLIENT-011
title: 物品图标：getAtlasPos 映射 + 图集四边形 + 伤害条（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/item_icon.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_item_icon.rs
  - tests/golden/gui/item_icon.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-011.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/ItemRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/ItemRenderer.h
depends_on: [PORT-CLIENT-010]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-011 · 物品图标

## 1. 目标

移植 `ItemRenderer` 的 GUI 路径：`getAtlasPos`（407 项映射表 + 10 个按 aux 的变体表）、
`renderGuiItem` 的图集四边形与 UV 布局、`fillRect`、以及 `renderGuiItemDecorations` 的伤害条。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `getAtlasPos`（mapper + `IRMAPCASE` 的 aux 表） | ✅ |
| 图集 UV（<128 用 48/512，否则 16/512 且 27 行下移） | ✅ |
| `renderGuiItem` 图集分支（颜色按 count） | ✅ |
| `fillRect` / 伤害条三连条 | ✅ |
| `renderGuiItemCorrect`（3D 方块图标） | ❌ 依赖 TileRenderer/ItemInHandRenderer |
| 纹理绑定 | ❌ 后端卡 |

## 3. 行为规格（Spec）

    getAtlasPos：id 越界→-1；mapper[id] != -2 → 直接返回；== -2 → 查 aux 表 [aux&15]
    icon_uv：i<128 → P=48/512，(i%10, i/10)*P；否则 i-=128，P=16/512，(i&31, 27+i>>5)*P
    四边形：(x,y+h,u0,v1)、(x+w,y+h,u1,v1)、(x+w,y,u1,v0)、(x,y,u0,v0)；
      颜色 count>0 ? 0xffffffff : 0x60ffffff（ABGR）
    伤害条：p = floor(13.5 - dmg*13/max)；cc = floor(255.5 - dmg*255/max)；
      ca = (255-cc)<<16 | cc<<8；cb = ((255-cc)/4)<<16 | 63<<8；三条 fillRect（底/背景/前景）

**易错点**：aux 表用 `& 15`；大图标 v 偏移是 **27 行**；伤害条第三条宽度是 `p`（可能为 0.5 的整数倍）。

## 4. 映射设计

- 映射表由脚本从源文件提取（407 项 + 10×16），Rust/C++ 两侧同源
- `ItemView` 以 (id, aux, count, damage, max_damage, exists) 表达
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：12 组 atlas、6 组四边形（含 none）、5 组伤害条、fillRect；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/item_icon.json`：映射值、四边形顶点、伤害条顶点全部一致 |
| 变异测试 | **10/10 捕获**（越界判据、aux 掩码、小图标步长、大图标行偏移、alpha、顶点序、伤害条高度/颜色、装饰判据、fillRect 序），`build/mutate_item_icon.py` |
| 关键发现 | 需 aux≥8 的用例才能覆盖 `&15`（否则 `&7` 等价） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 3D 方块图标 | TileRenderer + ItemInHand | 未实现 | 依赖未移植模块 |
| `t.isOverridden()` 批处理分支 | 结束/重开 override | 不建模 | 无 GPU 批处理 |

## 8. 开放问题

- **OPEN-Q-1**：`renderGuiItemCorrect` 与 `ItemInHandRenderer`。
