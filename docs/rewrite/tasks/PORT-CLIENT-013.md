---
id: PORT-CLIENT-013
title: 开始菜单：按钮布局/许可证状态机/点击动作/标题渲染（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/start_menu.rs
  - crates/mc-client/src/font.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_start_menu.rs
  - tests/golden/gui/start_menu.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-013.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/StartMenuScreen.h
  - cpp/handheld/src/client/gui/screens/StartMenuScreen.cpp
  - cpp/handheld/src/SharedConstants.cpp
depends_on: [PORT-CLIENT-012, PORT-CLIENT-002]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-013 · 开始菜单

## 1. 目标

移植 `StartMenuScreen` 的可测逻辑：五个按钮的构造参数与 `setupPositions` 布局，
`_updateLicense` 状态机，`buttonClicked` 动作映射，以及标题四边形/版本/版权的渲染几何。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 按钮构造参数与 `setupPositions` 全部坐标 | ✅ |
| `_updateLicense`（未就绪/正常/无效）与按钮 active | ✅ |
| `buttonClicked` → 动作（选世界/加入/设置/购买/空） | ✅ |
| 标题四边形（`wh = min(width/2, texW/2)`、`scale`） | ✅ |
| 版本/版权字符串位置（含 `0xFF` 首字节的版权串） | ✅ |
| `renderBackground`/`Screen::render` 的按钮绘制 | ❌ 已由 CLIENT-003/004 覆盖 |
| `tick`→`_updateLicense` 的许可证读取与 InvalidLicense 屏幕内容 | ❌ 依赖 LicenseCodes，输入化 |

## 3. 行为规格（Spec）

    构造：host(2,160x24) join(3,160x24) options(4,78x22) buy(5,78x22) test(999,78x22)
    init：version = "v0.6.1 alpha"；host/join/options.active = false
    setupPositions：yBase = height/2+25；host.y=yBase-28；join.y=yBase；options.y=yBase+30；
      test.y=buy.y=options.y；host.x=(w-160)/2；join.x=(w-160)/2；**options.x=(w-join.width)/2**；
      test.x=buy.x=options.x+options.width+4；copyrightPosX=w-width(copyright)-1；versionPosX=(w-width(version))/2
    _updateLicense：ready&&ok → 三按钮启用；ready&&!ok → OpenInvalid；!ready → 三按钮禁用
    buttonClicked：2→选世界、3→加入、4→设置、999→无、5→购买
    标题：x=w/2、y=4、wh=min(w/2, texW/2)、scale=2*wh/texW、h=scale*texH

**易错点**：`options.x` 用的是 **join.width（160）** 而不是自身宽度；
`copyright` 首字节是 **0xFF**（非 UTF-8），需字节宽度接口。

## 4. 映射设计

- `MenuButton`/`StartMenu`/`MenuClick`/`LicenseAction`；`Font::width_bytes` 新增
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组布局 + 4 组许可证 + 6 组点击 + 标题四边形；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/start_menu.json`：坐标、许可证掩码、点击动作、标题顶点全部一致 |
| 变异测试 | **12/12 捕获**（yBase/host.y/options.y/options.x/buy.x/版权 x/版本 x/禁用分支/无效动作/缩放/UV/点击），`build/mutate_start_menu.py` |
| 关键发现 | 禁用分支需「先启用再禁用」的序列用例才可观测 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `LicenseCodes::isReady/isOk` | 读许可证 | 布尔输入 | 许可证系统未移植 |
| `setScreen(...)` 跳转 | 构造屏幕 | 返回动作枚举 | 具体屏幕未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`OptionsScreen`/`SelectWorldScreen`/`JoinGameScreen` 内容。
