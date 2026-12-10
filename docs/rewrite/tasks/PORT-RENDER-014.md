---
id: PORT-RENDER-014
title: 生物模型装配层：Model 基类 + Humanoid/Quadruped/Pig/Cow 构造与 setupAnim（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_model.rs
  - crates/mc-render/tests/golden_entity_model.rs
  - tests/golden/render/entity_model.json
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  # 上游缺陷修复（本卡对拍发现，见 §9）：
  - crates/mc-core/src/mth.rs
  - docs/rewrite/tasks/PORT-RENDER-014.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/model/Model.h
  - cpp/handheld/src/client/model/HumanoidModel.h
  - cpp/handheld/src/client/model/HumanoidModel.cpp
  - cpp/handheld/src/client/model/QuadrupedModel.h
  - cpp/handheld/src/client/model/QuadrupedModel.cpp
  - cpp/handheld/src/client/model/PigModel.h
  - cpp/handheld/src/client/model/PigModel.cpp
  - cpp/handheld/src/client/model/CowModel.h
  - cpp/handheld/src/client/model/CowModel.cpp
  - cpp/handheld/src/client/model/geom/ModelPart.h
  - cpp/handheld/src/client/model/geom/ModelPart.cpp
  - cpp/handheld/src/util/Mth.cpp
depends_on: [PORT-RENDER-013]
equivalence: L0
estimate: 2d
---

# PORT-RENDER-014 · 生物模型装配层

## 1. 目标

移植实体模型的**装配与姿态层**：`Model` 基类 + `HumanoidModel` / `QuadrupedModel` /
`PigModel` / `CowModel` 的部件构造（texOffs / addBox / setPos / mirror）与 `setupAnim`。
做完后，给定模型 + 动画输入，可输出与源逐位一致的部件几何顶点与姿态变换。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `Model` 基类字段（attackTime / riding / texWidth / texHeight / young，`Model.h:19-48`） | ✅ |
| `ModelPart::setTexSize` / `texOffs` / `mimic`（`ModelPart.cpp:212-232`） | ✅ |
| `HumanoidModel(g, yOffset)` 构造 + `setupAnim`（`HumanoidModel.cpp:7-52,119-220`） | ✅ |
| `QuadrupedModel(legSize, g)` 构造 + `setupAnim`（`QuadrupedModel.cpp:5-39,111-123`） | ✅ |
| `PigModel(g)`（`Quadruped(6,g)` + 头部鼻盒 + yHeadOffs=4，`PigModel.cpp:3-8`） | ✅ |
| `CowModel()`（`Quadruped(12,0)` + 重设 head/body + 双角 + 腿偏移 + zHeadOffs+=2，`CowModel.cpp:3-29`） | ✅ |
| `render()` / `renderHorrible()`（GE 状态、young 缩放） | ❌ 后续卡 |
| `prepareMobModel()`（依赖 Mob 实体状态） | ❌ 实体卡 |
| `ModelPart` 的 GPU 编译缓存/VBO | ❌ 由 gpu 卡负责 |

## 3. 行为规格（Spec）

### 3.1 装配（构造）

    Humanoid(g, yOffset)：头(0,0) 8×8×8 @y=yOffset；身(16,16) 8×12×4 @y=yOffset；
      臂0(40,16) 4×12×4 @(-5,2+yOffset)；臂1 同但 mirror @(5,2+yOffset)；
      腿0(0,16) 4×12×4 @(-2,12+yOffset)；腿1 同但 mirror @(2,12+yOffset)
    Quadruped(legSize, g)：头(0,0) 8×8×8 @(0, 18-legSize, -6)；身(28,8) 10×16×8 @(0, 17-legSize, 2)；
      四腿(0,16) 4×legSize×4 @(±3, 24-legSize, 7 / -5)
    Pig(g)：Quadruped(6, g) + head.texOffs(16,16).addBox(-2,0,-9, 4,3,1, g)；yHeadOffs=4
    Cow()：Quadruped(12,0) 后**整体替换** head(0,0)/body(18,4)，再对 leg0..3 做 ±1 微调；zHeadOffs+=2

### 3.2 setupAnim（姿态）

    Humanoid：head.yRot=yRot/(180/π)、head.xRot=xRot/(180/π)
      tcos0=cos(time*0.6662)*r，tcos1=cos(time*0.6662+π)*r
      arm0.xRot=tcos1、arm1.xRot=tcos0、leg0.xRot=tcos0*1.4、leg1.xRot=tcos1*1.4
      riding：双臂 -π/2*0.4，双腿 -π/2*0.8，腿 yRot ±π/2*0.2
      holdingLeft/Right：对应臂 xRot = xRot*0.5 - π/2*0.2
      attackTime > -9990：挥臂块（含 arm0.x = -cos(body.yRot)*5、arm1.z = -sin(body.yRot)*5 等）
      sneaking：body.xRot=0.5、双腿 z=4/y=9、head.y=1；否则 leg.y=12、head.y=0（**覆盖构造 yOffset**）
      末段 bob 抖动：bcos=cos(bob*0.09)*0.05+0.05，bsin=sin(bob*0.067)*0.05
      bowAndArrow：重置臂姿态为拉弓位（含 head.yRot/xRot 叠加）
    Quadruped：head.xRot=xRot/(180/π)、head.yRot=yRot/(180/π)、body.xRot=90/(180/π)
      pend=cos(time*0.6662)*1.4*r；腿 xRot = {pend, -pend, -pend, pend}

**易错点**：`180 / Mth::PI` 是 int→float 除法；`90 / (180.f/π)` 同理；
`-π/2*0.4` 的运算顺序为 `(-π)/2*0.4`；sneaking=false 分支会把腿 y 强制为 12（忽略构造 yOffset）。

## 4. 映射设计

- 形态：`Model` 为普通 struct；各模型 struct 内嵌 `Model`（Rust 无继承，用组合）
- 部件：`ModelPart`（PORT-RENDER-013），新增 `set_tex_size`/`tex_offs`/`mimic`
- 省略 C++ 的 `Model*` 反向指针与 `model->cubes` 注册（无行为差异：golden 不依赖）
- `QuadrupedModel::hair` 声明但从未初始化/使用，Rust 省略（已登记差异）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 个模型 × 各部件（24 条几何/装配态）+ humanoid/quadruped × 4 组动画（48 条姿态）逐位一致；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `ModelBackPtr` | ModelPart 持有 Model* 并注册进 model->cubes | 不做反向注册 | 仅用于 onGraphicsReset 遍历；本卡不含 GPU 缓存 |
| `QuadrupedModel::hair` | 声明但未初始化、未渲染 | 省略 | 无行为差异 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | 24 条装配态（顶点位串 + x/y/z/xRot/yRot/zRot/mirror/visible/texOffs）+ 48 条姿态（humanoid / quadruped × 4 组输入）逐位一致 |
| 部件规模 | humanoid 各部件 36 顶点；cow.head=108（3 Cube）、cow.body=72（2 Cube）、pig.head=72（2 Cube） |
| 变异测试 | **8/8 捕获**（arm1 未 mirror、cow 腿 x 偏移、pig 鼻宽、leg2 相位、bow 漏 +0.4、站立腿 y 复位、挥臂阈值、躯干 90°），`build/mutate_entity_model.py` |
| 门禁 | fmt=0 / clippy -D warnings=0 / cargo test --workspace（串行）=0 / server 与 dev-tools feature=0 / golden verify=0（files=43） |
| golden 生成 | `cmake --build build/golden` + `golden-gen --out tests/golden` 产出 `render/entity_model.json`（72 用例：24 装配 + 48 姿态） |
| 浮点确定性 | C++ 侧显式分步求值 + 关闭 FP 收缩（`/fp:strict` 或 `-ffp-contract=off`），与 Rust 逐位一致 |

## 8. 风险与开放问题

- **OPEN-Q-1**：`render()`/`renderHorrible()` 的 young 缩放与 GE 状态（glScalef/glPushMatrix）留待渲染循环卡。
- **OPEN-Q-2**：`prepareMobModel()` 需要 Mob（Sheep 吃草姿态），随实体卡。
- **RISK-1**：`Mth::cos/sin` 依赖查表初始化（`Mth::initMth()`）；测试须先初始化，否则返回 0。
## 9. 上游依赖修复（本卡对拍发现）

| 缺陷 | 源行为 | 原实现 | 修复 |
|---|---|---|---|
| `Mth::cos` 负数输入索引 | `Mth.cpp:57`：`(int)(x*_sinScale + 65536/4) & 65535`（**先加 16384 再截断**） | `((x*scale) as i32 + 16384)`（先截断再加）——负数 x 差 1 个索引 | `crates/mc-core/src/mth.rs` 改为先加后截断，并加回归测试 `cos_negative_uses_source_index_formula` |

说明：该缺陷在 PORT-CORE-002 未被发现（当时的 golden 未覆盖负数 cos）。本卡 `arm0.x = -cos(body.yRot)*5`（body.yRot 为负）首次触发。已按「默认原版对」修复。

另：golden 生成器的 `bcos = cos(bob*0.09f)*0.05f + 0.05f` 曾被编译器收缩为 FMA，与 Rust 分步求值差 1 ULP；
已在生成器内改为显式分步（`bcosC` 中间量）并为构建关闭 FP 收缩。

## 10. 开放问题

- **RISK-1**：`mth::sin/cos` 依赖 `init_mth()`；未初始化返回 0（复刻源静态数组）。测试与生成器均已显式初始化。
