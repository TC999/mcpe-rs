---
id: PORT-WORLD-015
title: 移植 DungeonFeature 地牢（L1，源中不可达）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/dungeon.rs
  - crates/mc-world/src/feature/mod.rs
  - crates/mc-world/tests/golden_dungeon.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/dungeon/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-015.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/DungeonFeature.h
  - cpp/handheld/src/world/level/levelgen/DungeonFeature.cpp
  - cpp/handheld/src/world/level/levelgen/LargeCaveFeature.h
  - cpp/handheld/src/world/level/levelgen/LargeFeature.cpp
  - cpp/handheld/src/world/level/levelgen/RandomLevelSource.cpp
depends_on: [PORT-WORLD-014]
equivalence: L1
estimate: 1.5d
---

# PORT-WORLD-015 · DungeonFeature 地牢

## 1. 目标

把 `DungeonFeature` 的洞穴雕刻逻辑移植为 Rust。**本卡的核心发现是：
该 Feature 在本版源中完全不可达，且源码本身无法编译。**

## 2. ⚠️ 关键事实（开工前必须知道）

### 2.1 整个文件在 `#if 0` 内

`DungeonFeature.h:4-22` 与 `DungeonFeature.cpp:1-176` 都被 `#if 0 ... #endif` 包裹：

```cpp
// DungeonFeature.h
#if 0
class DungeonFeature: public LargeFeature { ... };
#endif
```

### 2.2 没有任何调用点

全仓库搜索 `DungeonFeature` 只命中定义本身；`RandomLevelSource.cpp:259-264` 里
唯一相关的一行是**注释**，且写的是 `MonsterRoomFeature`（该类不存在）：

```cpp
//for (int i = 0; i < 8; i++) {
//    ...
//    MonsterRoomFeature().place(level, random, x, y, z);
//}
```

### 2.3 源码本身有语法错误

`DungeonFeature.cpp:130-135` 用了 `Tile.dirt.id`（**点号**）而非 `Tile::dirt->id`：

```cpp
if (block == Tile::rock->id || block == Tile.dirt.id || block == Tile.grass.id) {
    ...
    blocks[p] = (char) Tile.lava.id;
    ...
    if (hasGrass && blocks[p - 1] == Tile.dirt.id) blocks[p - 1] = (char) Tile.grass.id;
}
```

`Tile::dirt` 是 `Tile*`，**对指针用 `.成员` 是编译错误**。这段代码从未被编译过。

### 2.4 没有实体与刷怪笼

本版源中**不存在** `MobSpawnerTile`、`MonsterRoomFeature`、`TileEntity` 的地牢实现。
用户提到的「需要实体、刷怪笼」在本版源码中**没有任何依据**——属于 PC 版 Minecraft 的
`DungeonFeature` 行为，不是本项目的移植目标。

## 3. 行为规格（Spec）

按「与 `LargeCaveFeature` 逐行比对」的方式确定语义。

### 3.1 ⚠️ 表面上唯一的差异其实是等价变异（本卡最重要的结论）

`LargeCaveFeature.h:129` 在雕刻前有 `if (xd * xd + zd * zd < 1)` 的 xz 门控，
`DungeonFeature.cpp:127` **没有**。初看二者不等价，但：

```
内层判定：yd > -0.7 && xd² + yd² + zd² < 1
因为 yd² >= 0，所以 xd² + yd² + zd² < 1  ⟹  xd² + zd² < 1
```

即**门控为假时内层判定必然也为假**，那层 `if` 是**纯性能优化**，不改变任何方块数据。
实测 60 组输入下两者**逐字节相同**（`dungeon_is_equivalent_to_large_cave`），
另有 `xz_gate_is_implied_by_full_ellipsoid` 在参数网格上直接验证该蕴含关系。

**结论**：`DungeonFeature` 与 `LargeCaveFeature` 的行为**完全等价**。
本卡因此没有「实质差异」需要复刻，规格表如下：

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| D-1 雕刻循环 | - | `for yy = y1-1 downto y0` | 与 LargeCave 相同的 `p` 指针错位（`blocks[p]` 是 `y = yy+1`） | L1 |
| D-2 xz 外层判定 | `LargeCaveFeature.h:129` 有 `if (xd*xd + zd*zd < 1)`，`DungeonFeature.cpp:127` **没有** | **两者等价**（见 §3.1）：该门控是纯性能优化 | L1 |
| D-3 `Tile.dirt.id` | - | 语法错误 | 按意图解读为 `Tile::dirt->id` = 3 | L1 |
| D-4 `hasGrass` 语义 | - | 与 LargeCave 相同 | 见 D-1 | L1 |
| D-5 其余 | - | `addRoom`/`addFeature`/`apply` 与 LargeCave **逐字相同** | 相同 | L1 |

## 4. 映射设计

- 复用 `large_cave::BlockArray`
- `DungeonFeature { radius: i32, random: Random }`，`add_tunnel` 只在与
  `LargeCaveFeature` 不同的地方（D-2）分叉
- **不抽参数、不共享实现**：两份代码各自独立，由 `dungeon_is_equivalent_to_large_cave`
  守门「行为必须相同」。这样任何一侧被改坏都会立刻暴露，而共享实现会让这类回归无从发现
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [ ] 与 C++ 复刻（**按 §2.3 的意图修正语法**）逐格一致
- [x] 与 `LargeCaveFeature` 在相同输入下**逐字节相同**（§3.1 的等价性结论）
- [ ] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [ ] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 可达性 | 文件在 `#if 0` 内，无调用点 | 实现为可调用 API，但**不接入** `RandomLevelSource` | 保持与源的可达性一致：源不生成地牢，本实现也不生成。移植仅为完整性 |
| D-2 语法错误 | `Tile.dirt.id` 无法编译 | 按意图解读为 `Tile::dirt->id` = 3 | 源显然笔误；不解读则无法移植 |
| D-3 xz 门控 | `LargeCaveFeature` 有、`DungeonFeature` 无 | 各自照源实现（结果等价） | 保留源码形态便于逐行对照；等价性由测试守门 |
| D-3 刷怪笼/实体 | 源中不存在 | 不实现 | 无源码依据，不得凭空发明 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 7.1 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 全绿 |
| `python tools/golden/verify.py` | `OK（files=21, inputs=1, generator=golden@PORT-WORLD-015）` |

**对拍规模**：609 个场景 × 8 项校验（世界哈希 / 空气 / 岩石 / 土 / 草 / 岩浆 / 水 / 种草次数 / 随机消耗）。

场景构成：9 个手工场景（`plain` ×3、`terrain` ×3、`watery`、`calm_water`、`dirt_ground`）
+ 600 个确定性种子扫描（seed = s*7919+13，s ∈ [1,600]）。

### 7.2 等价性验证

| 断言 | 结果 |
|---|---|
| `dungeon_is_equivalent_to_large_cave` | 60 组输入下两 Feature 结果**逐字节相同**，种草次数也相同 |
| `xz_gate_is_implied_by_full_ellipsoid` | 参数网格上直接验证 `xd²+yd²+zd²<1 ⟹ xd²+zd²<1` |
| `dungeon_seeding_matches_large_cave` | `apply` 的主随机流末态一致 |

## 8. 风险与开放问题

- **OPEN-Q-1（需人类决策）**：`DungeonFeature` 在本版源中**不可达且不可编译**。
  本卡按「意图解读 + 完整移植」处理，但**不接入地形生成**。
  若目标是「让地牢真的出现在世界里」，那是**新增功能**而非移植，需要单独立卡并请示。
- **RISK-1（已消解）**：初版任务卡断言「两者结果必须不同」，实测**证伪**。
  正确结论是二者等价（§3.1）。教训：把「看起来不同」当成「实际不同」是危险的，
  必须先做代数推导再写断言。
