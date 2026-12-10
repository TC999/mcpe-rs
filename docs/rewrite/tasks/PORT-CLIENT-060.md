---
id: PORT-CLIENT-060
title: 矿石掉落：物品/数量/aux（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/ore_resource.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_ore_resource.rs
  - tests/golden/client/ore_resource.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-060.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/OreTile.h
  - cpp/handheld/src/world/item/DyePowderItem.h
depends_on: [PORT-CLIENT-046]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-060 · 矿石掉落
## 1. 目标
移植 OreTile 的掉落：getResource、getResourceCount、getSpawnResourcesAuxValue。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| getResource：按矿石 id 返回掉落物品 | ✅ |
| getResourceCount：青金石 4+rand(5)，否则 1 | ✅ |
| getSpawnResourcesAuxValue：青金石→蓝染料，否则 0 | ✅ |
| 掉落概率、挖掘工具 | ❌ 依赖 Tile 未移植 |
## 3. 行为规格（Spec）
煤→coal(263)、绿宝石→emerald(388)、青金石→蓝染料(351 aux4)、否则矿石 id
数量：青金石 4+随机(0..4)，否则 1；aux：青金石→蓝染料(4)，否则 0
**易错点**：青金石掉落**蓝染料物品**（非青金石 id）且 aux 为 BLUE(4)。
## 4. 映射设计
- ore_resource + ore_resource_count + ore_aux
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：掉落 4 组 + 数量 3 组 + aux 3 组；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/ore_resource.json：掉落/数量/aux 全部一致 |
| 变异测试 | 4/4 捕获（煤判据、青金石掉落、数量公式、aux 判据） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 掉落概率 | Random | 整数注入 | 随机未移植 |
## 8. 开放问题
- OPEN-Q-1：挖掘工具/幸运对掉落的影响。
