---
id: PORT-CLIENT-005
title: 相机视图：getFov / bobView / bobHurt / moveCameraToPlayer 第一人称（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/camera.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_camera.rs
  - tests/golden/render/camera.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-005.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
depends_on: [PORT-RENDER-017]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-005 · 相机视图

## 1. 目标

移植 `GameRenderer` 的相机数学：`getFov`、`bobView`、`bobHurt` 与
`moveCameraToPlayer` 的**第一人称**分支，输出可对拍的浮点结果与变换轨迹。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `getFov`（水分/死亡/效果系数/偏移） | ✅ |
| `bobView`（行走摆动平移与三次旋转） | ✅ |
| `bobHurt`（死亡翻转 + 受伤三连旋转） | ✅ |
| `moveCameraToPlayer` 第一人称（roll、-0.1 前移、x/y 旋转、+180、高度偏移） | ✅ |
| 睡眠分支 / 第三人称（含 `Level::clip` 8 射线） | ❌ 需要 Level，后续卡 |
| 投影矩阵/视锥（`setupCamera`） | ❌ 需要 GL/宽高比，后续卡 |

## 3. 行为规格（Spec）

    getFov：fov=70；applyEffects 时 *= oFov+(fov-oFov)*a；水下→60；health<=0 →
      fov /= ((1-500/(death+a+500))*2+1)；返回 fov + offO + (off-offO)*a
    bobView：b=-(walkDist + (walkDist-walkDistO)*a)；
      translate(sin(bπ)*bob*0.5, -|cos(bπ)*bob|, 0)；rotate(sin(bπ)*bob*3, z)；
      rotate(|cos(bπ-0.2)*bob|*5, x)；rotate(tilt, x)
    bobHurt：死亡时 rotate(40-8000/(death+a+200), z)；hurtTime>0 时
      hurt/=duration → sin(hurt^4·π)；rotate(-dir,y)、rotate(-hurt*14,z)、rotate(dir,y)
    moveCamera：rotate(roll 插值, z)；translate(0,0,-0.1)；非 fixed 时 rotate(xRot,1,0,0)、
      rotate(yRot+180,0,1,0)；translate(0, heightOffset-1.62, 0)

**易错点**：`bobView` 的 y 分量取**绝对值**；`moveCamera` 的 +180 与 -0.1 前移；
`bobHurt` 在死亡时**先**翻转再处理受伤。

## 4. 映射设计

- `CameraEntity` 承载 Player 的相机字段；`TransformStack` 复用 PORT-RENDER-017
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：fov 5 组 + bobView 2 组 + bobHurt 3 组 + moveCamera 2 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `render/camera.json`：fov 位串 5 组 + 7 组变换轨迹逐操作一致 |
| 变异测试 | **10/10 捕获**（fov 基数/水下/死亡分母/偏移符号、bob 平移/z/x 系数、受伤系数、前移量、+180），`build/mutate_camera.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 睡眠/第三人称 | 读 Level 方块并做 8 射线裁剪 | 未实现 | Level 依赖，后续卡 |
| 投影/视锥 | GL 矩阵 | 未实现 | 后端卡 |

## 8. 开放问题

- **OPEN-Q-1**：第三人称与睡眠相机需要 `Level::clip`。
