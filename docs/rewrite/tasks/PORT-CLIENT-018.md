---
id: PORT-CLIENT-018
title: 单帧编排：GameRenderer::render 的转头/坐标/三路分支/收尾（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/frame.rs
  - crates/mc-client/src/app.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_frame.rs
  - tests/golden/client/frame.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-018.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
  - cpp/handheld/src/client/gui/Screen.h
depends_on: [PORT-CLIENT-009, PORT-CLIENT-005]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-018 · 单帧编排

## 1. 目标

移植 `GameRenderer::render(float a)` 的帧编排：鼠标转头（灵敏度曲线 + `deltaT` 上限 +
`invertY`）、鼠标坐标换算（GUI 缩放 / 触摸指针）、关卡渲染 → HUD → 屏幕的三路分支，
以及输入渲染与「非游戏内屏幕休眠 15ms」。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 转头：`ss=sens*0.6+0.2`、`sens=ss³*8`、`xo/yd`、`deltaT≤3`、转身调用参数 | ✅ |
| 鼠标坐标 / 触摸指针（`None` → -9999） | ✅ |
| 关卡渲染 + HUD（`hideGui`）/ 未生成关卡的 GUI-only 分支 / `_t_keepPic` | ✅ |
| `inputHolder`/`player->input` 渲染、屏幕渲染与休眠 | ✅ |
| `tick` 里 `pow(|rot|,1.2)` 的 `_rotXlast` 计算 | ❌ 跨平台 `pow` 位级不一致，见 OPEN-Q-1 |
| GL 调用、`setupGuiScreen` 细节 | ❌ 后端/后续卡 |

## 3. 行为规格（Spec）

    player && mouseGrabbed：ss = sensitivity*0.6+0.2；sens = ss*ss*ss*8；
      xo = mouseXd*sens*4；yo = mouseYd*sens*4；now = tick + a；
      deltaT = min(now-lastTickT, 3)；lastTickT = now；rotX += xo；rotY += yo；
      yAxis = invertY ? 1 : -1；screenCovering = screen && !passEvents；
      !screenCovering → turn(deltaT*rotXlast, deltaT*rotYlast*yAxis)
    xMouse/yMouse = (mouse*InvGuiScale)；触摸屏有指针用指针，无指针 -9999
    levelGenerated 且 keepPic<0 且 !(screen && !renderGameBehind) → renderLevel；
      !hideGui → setupGuiScreen + HUD
    未生成关卡 → viewport_reset + gui_screen_clear（已清屏/已 setup）；
    未 setup 时补一次 setupGuiScreen；player && !screen → input 渲染；
    screen 存在 → screen->render；!isInGameScreen → sleepMs(15)

**易错点**：`deltaT` 上限是**夹到 3**（不是丢弃）；`hideGui` 只影响 HUD，不影响屏幕渲染；
`screen && !renderGameBehind` 会跳过**整个**关卡渲染分支。

## 4. 映射设计

- `FrameState`/`FrameInput`/`FramePlan` + `render_frame`；`ScreenFlags` 增加 `pass_events`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：10 组条件（hideGui/遮挡/keepPic/未生成/触摸/指针/反转/长 deltaT）；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/frame.json`：步骤序列、转头参数、鼠标坐标、三标志、休眠、旋转累积全部一致 |
| 变异测试 | **10/10 捕获**（灵敏度、倍数、deltaT 上限、yAxis、遮挡判定、触摸缺省、hideGui、屏蔽判定、keepPic、休眠），`build/mutate_frame.py` |
| 关键发现 | `deltaT` 变异必须用 **(2,3] 区间**的时长才能观测（10.0 会被两者同样夹到 3） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `_rotXlast` 的 `pow` | `std::pow(\|rot\|,1.2)` | 由调用方传入 | 跨平台 `pow` 位级不可保证 |
| GL/输入设备 | 真实调用 | 轨迹 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：`pow` 位级一致性方案（可用定点/查表另立卡）。
