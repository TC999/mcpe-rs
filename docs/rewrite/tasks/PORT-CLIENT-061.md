---
id: PORT-CLIENT-061
title: 方块坐标包含判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/tile_contains.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_tile_contains.rs
  - tests/golden/client/tile_contains.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-061.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-CLIENT-049]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-061 · 方块坐标包含
## 1. 目标
移植 Tile 的 containsX/Y/Z 坐标范围检查。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| containsX：y、z 范围 | ✅ |
| containsY：x、z 范围 | ✅ |
| containsZ：x、y 范围 | ✅ |
| 相交/碰撞 | ❌ 已由 AABB 覆盖 |
## 3. 行为规格（Spec）
containsX：y∈[yy0,yy1] && z∈[zz0,zz1]；containsY：x∈[xx0,xx1] && z∈[zz0,zz1]；
containsZ：x∈[xx0,xx1] && y∈[yy0,yy1]
**易错点**：各 contains 检查的是非自身轴的两轴范围；闭区间包含边界。
## 4. 映射设计
- TileShape + contains_x/y/z
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：5 基准 + 3 边界点；
2. 变异测试：≥2 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/tile_contains.json：坐标包含判定全部一致 |
| 变异测试 | 3/3 捕获（containsX/Y/Z 边界判据） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 坐标数组 | Vec3 | 元组 | 简化 |
## 8. 开放问题
- OPEN-Q-1：getTileAABB 的方块包围盒与碰撞。
