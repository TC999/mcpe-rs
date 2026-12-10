---
id: PORT-RENDER-017
title: 模型变换与矩阵栈：ModelPart render/renderRollable/translateTo/renderHorrible（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/transform.rs
  - crates/mc-render/src/model.rs
  - crates/mc-render/tests/golden_transform.rs
  - tests/golden/render/transform.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-017.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/model/geom/ModelPart.h
  - cpp/handheld/src/client/model/geom/ModelPart.cpp
  - cpp/handheld/src/util/Mth.h
depends_on: [PORT-RENDER-013, PORT-RENDER-014]
equivalence: L1
estimate: 1.5d
---

# PORT-RENDER-017 · 模型变换与矩阵栈

## 1. 目标

补上 PORT-RENDER-014 遗留的 OPEN-Q-1：`ModelPart` 的四个绘制入口
（`render` / `renderRollable` / `translateTo` / `renderHorrible`）以及它们依赖的
GL 固定管线矩阵运算（`glPushMatrix/glPopMatrix/glTranslatef/glRotatef/glScalef`），
输出每次 `draw` 时的**累计模型视图矩阵**轨迹。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 列主序 4×4 + 后乘 `mul` + `translation`/`scaling`/`rotation`（GL 规范公式） | ✅ |
| `TransformStack`（push/pop/translate/rotate/scale + 当前矩阵） | ✅ |
| `ModelPart::render`（三分支：旋转 / 仅平移（含反向平移复位） / 无） | ✅ |
| `ModelPart::renderRollable`（y→x→z，不渲染 children） | ✅ |
| `ModelPart::translateTo`（无 push/pop、无 draw） | ✅ |
| `ModelPart::renderHorrible`（`drawSlow`，不渲染 children） | ✅ |
| 子树递归（仅 `render`） | ✅ |
| `neverRender` 字段 | ❌ 013 已省略（无行为差异，见 013 §6） |
| 真实 GPU 矩阵上传 / 显示列表 | ❌ wgpu 后端卡 |

## 3. 行为规格（Spec）

### 3.1 矩阵语义（GL ES 1.1 固定管线）

    存储：列主序 m[col*4+row]；变换为**后乘**：M = M * T
    glRotatef(angleDeg, x, y, z)：轴归一化；rad = angleDeg * DEGRAD；c=cos(rad), s=sin(rad)
      m00=x²(1-c)+c   m01=xy(1-c)-zs  m02=xz(1-c)+ys
      m10=yx(1-c)+zs  m11=y²(1-c)+c   m12=yz(1-c)-xs
      m20=zx(1-c)-ys  m21=zy(1-c)+xs  m22=z²(1-c)+c
    cos/sin 用 Mth 查表（PORT-CORE-002 逐位对拍），不用 libm

### 3.2 四个入口

    render(scale)：
      不可见 → 返回
      有旋转：push；translate(x*scale,y*scale,z*scale)；
              if zRot: rotate(zRot*RADDEG,0,0,1)；if yRot: (0,1,0)；if xRot: (1,0,0)；
              draw；children.render(scale)；pop
      仅平移：translate；draw；children.render；translate(**-x*scale…**)
      否则：draw；children.render
    renderRollable(scale)：push；translate；if yRot:(0,1,0)；if xRot:(1,0,0)；if zRot:(0,0,1)；draw；pop
        （**不渲染 children**）
    translateTo(scale)：有旋转 → translate + rotate(z,y,x)；仅平移 → translate；**无 push/pop、无 draw**
    renderHorrible(scale)：同 render 的分支，但用 drawSlow 且**不渲染 children**

**易错点**：
- `render` 无旋转分支用**反向平移**复位（不是 push/pop），子树渲染会影响其后兄弟节点；
- `render` 的旋转顺序 z→y→x，`renderRollable` 是 y→x→z；
- `translateTo` 只改矩阵不绘制，常与后续 `render` 连用。

## 4. 映射设计

- `Mat4 = [f32; 16]`（列主序）+ `TransformStack { stack: Vec<Mat4>, trace: Vec<Op> }`
- `Op` 记录 push/pop/translate/rotate/scale/draw/drawSlow；draw 携带 16 项矩阵
- 源 `rotation * Mth::RADDEG`（度）→ 本实现 `angle * DEGRAD`（弧度），两步舍入与源一致
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：8 个场景（树/缩放树/humanoid 姿态/rollable/translateTo/三种 horrible）逐操作一致；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | `render/transform.json`（100 行）：8 场景 × (push/pop/translate/rotate/draw 序列 + 16 项矩阵位串) 全部逐位一致 |
| 变异测试 | **8/8 捕获**（旋转矩阵 m[1]/m[2]、矩阵乘操作数、角度未转弧度、平移丢失、rollable 顺序、render 反向平移、首分支 drawSlow），`build/mutate_transform.py` |
| 语义自检 | 单位测试：push/pop 恢复、平移后乘、`rotate(90°,0,0,1)` 把 +X 转到 +Y |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| GL 三角函数 | 由 GL 实现内部计算 | `Mth::cos/sin` 查表 | 跨平台确定；Mth 已逐位对拍 |
| 矩阵精度 | GL 固定管线（驱动相关） | f32 按规范公式 | 可复现；两级实现共用同一公式 |
| `neverRender` | 提前返回 | 013 起省略该字段 | 无行为差异 |

## 8. 开放问题

- **OPEN-Q-1**：实体渲染器（`MobRenderer` 等）的完整 render 流程仍需 Entity/Mob 抽象，留 PORT-RENDER-018。
