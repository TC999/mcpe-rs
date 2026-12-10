---
id: PORT-RENDER-015
title: 其余生物模型：Chicken/Creeper/Sheep/SheepFur/Zombie/Skeleton 装配与 setupAnim（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_model.rs
  - crates/mc-render/tests/golden_entity_model.rs
  - tests/golden/render/entity_model.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-015.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/model/ChickenModel.h
  - cpp/handheld/src/client/model/ChickenModel.cpp
  - cpp/handheld/src/client/model/CreeperModel.h
  - cpp/handheld/src/client/model/SheepModel.h
  - cpp/handheld/src/client/model/SheepModel.cpp
  - cpp/handheld/src/client/model/SheepFurModel.h
  - cpp/handheld/src/client/model/SheepFurModel.cpp
  - cpp/handheld/src/client/model/ZombieModel.h
  - cpp/handheld/src/client/model/SkeletonModel.h
depends_on: [PORT-RENDER-014]
equivalence: L0
estimate: 1.5d
---

# PORT-RENDER-015 · 其余生物模型

## 1. 目标

补齐实体模型层剩余 6 个模型：`ChickenModel` / `CreeperModel` / `SheepModel` / `SheepFurModel` /
`ZombieModel` / `SkeletonModel` 的构造装配与 `setupAnim` 姿态计算，与 PORT-RENDER-014 共用
`Model` / `ModelPart` / `QuadrupedModel` / `HumanoidModel` 基础设施。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `ChickenModel` 8 部件构造 + setupAnim（`ChickenModel.cpp:4-100`） | ✅ |
| `CreeperModel(g)` 6 部件 + setupAnim（`CreeperModel.h:17-79`） | ✅ |
| `SheepModel` 重设 head/body + setupAnim 覆盖（`SheepModel.cpp:6-32`） | ✅ |
| `SheepFurModel` 重设 head/body/四腿 + g 外扩 + setupAnim（`SheepFurModel.cpp:6-49`） | ✅ |
| `ZombieModel` 继承 HumanoidModel + setupAnim 手臂覆盖（`ZombieModel.h:12-34`） | ✅ |
| `SkeletonModel` 继承 ZombieModel + 重设四肢 + bowAndArrow（`SkeletonModel.h:13-43`） | ✅ |
| `prepareMobModel()`（Sheep 吃草，需 Mob） | ❌ 实体卡；本卡以 `head_x_rot` 字段模拟其输出 |
| `render()` / young 缩放 / 实体调度 | ❌ 后续卡 |

## 3. 行为规格（Spec）

### 3.1 装配要点

    Chicken：yo=16；head(0,0) 4×6×3 @(0,15,-4)；beak(14,0) 4×2×2 @(0,15,-4)；redThing(14,4) 2×2×2 @(0,15,-4)；
      body(0,9) 6×8×6 @(0,16,0)；leg0/1(26,0) 3×5×3 @(∓2/±1,19,1)；wing0/1(24,13) 1×4×6 @(∓4,13,0)
    Creeper(g)：head 8×8×8 @(0,4,0)；body 8×12×4 @(0,4,0)；四腿 4×6×4 @(±2,16,±4)
    Sheep：Quadruped(12,0) 后整体替换 head(0,0) 6×6×8 @(0,6,-8)、body(28,8) 8×16×6 @(0,5,2)
    SheepFur：同上但 head 6×6×6 g=0.6、body 8×16×6 g=1.75；四腿 4×6×4 g=0.5 @(±3,12,7/-5)
    Skeleton：Humanoid(0,0) 后替换四肢为 2×12×2（arm@(∓5,2,0)、leg@(∓2,12,0)，mirror 同 Humanoid）

### 3.2 setupAnim 要点

    Chicken：head.xRot=-(xRot/d)、head.yRot=yRot/d（d=180/π）；beak/redThing 跟随头；body.xRot=90/d；
      pend=cos(time*0.6662)*1.4*r；leg0=pend、leg1=-pend；wing0.zRot=bob、wing1.zRot=-bob
    Creeper：head 两轴；pend=(cos(time*0.6662)*1.4)*r；腿相位 {+,-,-,+}
    Sheep/SheepFur：super（Quadruped）后 head.xRot = headXRot
    Zombie：super（Humanoid）后若未持物：arm.zRot=0；arm.yRot=±(0.1-attack2*0.6)；arm.xRot=-π/2；
      xRot -= attack2*1.2 - attack*0.4；再叠加 zBob=cos(bob*0.09)*0.05+0.05、xBob=sin(bob*0.067)*0.05
    Skeleton：置 bowAndArrow=true 后走 Zombie→Humanoid 链

**易错点**：
- `ChickenModel::head.xRot` 带**负号**（与 Creeper/Quadruped 相反）；
- `CreeperModel` 的 `pend` 括号：`(cos*1.4)*r`，与 Quadruped 的 `cos*1.4*r` 结合顺序不同；
- `ZombieModel` 的手臂覆盖会**完全覆盖** Skeleton 置的 bow 姿态——bow 分支对骨架手臂不可观测（等价变异，见 §7）；
- `Sheep` 的 `headXRot` 由 `prepareMobModel` 写入，本卡以字段注入模拟。

## 4. 映射设计

- Rust 无继承：`ZombieModel { humanoid }`、`SkeletonModel { zombie }` 组合 + 方法转发模拟继承链
- `Sheep`/`SheepFur` 组合 `QuadrupedModel` + `head_x_rot` 字段
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 模型 × 部件（38 条装配态）+ 6 模型 × 4 组动画（152 条姿态）逐位一致；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | entity_model.json 累计 62 条装配态 + 200 条姿态，全部逐位一致 |
| 部件布局 | Chicken 8 部件；Creeper/Sheep/SheepFur/Zombie/Skeleton 各 6 部件；Skeleton 手臂几何 ≠ Zombie |
| 变异测试 | **8/8 捕获**（chicken 头负号/翅膀同相、creeper 漏 r、sheep 头深、sheepfur 躯干 g、zombie 手臂符号、skeleton 腿宽、sheep headXRot 覆盖）`build/mutate_entity_model_b.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `prepareMobModel` | Sheep 吃草时改写 head.y/headXRot | 字段 `head_x_rot` 注入 | 依赖 Mob（实体卡） |
| 继承 | C++ 虚函数/继承链 | 组合 + 转发 | Rust 无继承（02 §6） |

等价变异登记：`SkeletonModel::setupAnim` 的 `bowAndArrow=true` 在 Zombie 手臂覆盖下不可观测（手臂姿态被完全覆写），
故该变异不会被对拍捕获，属**等价变异**。

## 8. 开放问题

- **OPEN-Q-1**：`EntityRenderDispatcher` 与各 `*Renderer` 尚未移植（下一卡）。
