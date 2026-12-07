# 05 · 工作流程（Workflow）

> 本文定义「一个任务从想法到合并」的完整流程：任务卡、编号、分支/提交、评审、台账、里程碑、多智能体协作。
> 核心思想：**任务卡是唯一工作单元**；没有卡不写代码；卡不验收不合并。

## 1. 任务卡（Task Card）

### 1.1 编号与位置

- 编号：`PORT-<MODULE>-<NNN>`，MODULE 取 `CORE / WORLD / NET / RENDER / CLIENT / SERVER / PLAT / FIN`（FIN=收尾/资产）
- 位置：`docs/rewrite/tasks/PORT-WORLD-001.md`
- 一个任务卡 = 一个可独立验收的垂直切片；**默认规模 ≤ 400 行有效变更**

### 1.2 模板

```markdown
---
id: PORT-WORLD-001
title: 移植 Tile 方块定义与基础属性
status: draft            # draft | ready | in_progress | review | done | blocked
owner: ai                # ai | human:<name>
owned_paths:             # 本卡唯一允许写入的路径
  - crates/mc-world/src/tile/**
  - crates/mc-world/tests/tile_spec.rs
source_files:            # 只读：本卡需要读的源文件
  - handheld/src/world/level/tile/Tile.h
  - handheld/src/world/level/tile/Tile.cpp
  - handheld/src/world/level/tile/TileInclude.h
depends_on: []           # 前置任务卡
equivalence: L1          # L0 | L1 | L2 | L3
estimate: 1d
---

## 1. 目标
用 3–5 行说明「做完后什么可观测能力成立」。

## 2. 行为规格（Spec）
| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| ... | ... | ... | ... | ... |

## 3. 源行为笔记
- `Tile::isSolid()`：返回 material 的 solid 标志（源 Tile.cpp:NN）
- `Tile::getLightEmission()`：常量表（源 Tile.h:NN）

## 4. 映射设计
- 形态：enum TileKind / struct TileDef（依据 03 §4 决策树）
- 所有权：无实体引用；属性表用 const 数组
- unsafe：无

## 5. 验收标准（Acceptance）
- [ ] 44 个方块类型全部定义，ID 顺序与源一致
- [ ] 每个属性的单测覆盖
- [ ] clippy/fmt/test 全绿
- [ ] 无行为差异（差异记录：无）

## 6. 差异记录（Deviations）
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 无 | | | |

## 7. 证据
（完成后回填：命令、输入、输出哈希、环境）

## 8. 风险与开放问题
- OPEN-Q-1：...
```

### 1.3 状态机

```
draft ──人类确认──▶ ready ──AI开工──▶ in_progress ──自审通过──▶ review
  ▲                    ▲                                       │
  └────退回修改────────┴──────────── 评审不通过 ◀──────────────┘
                                                    │
                                              人类通过 → done
  （任何阶段遇到阻塞）──▶ blocked ──解除──▶ 回到原状态
```

规则：
- `draft` 不允许写代码；`ready` 才可开工
- `blocked` 必须写明阻塞原因、已排除项、需要谁决策
- 同一 `owned_paths` 同时只能有一张卡处于 `in_progress`（见 §7）

## 2. 分支与提交

### 2.1 仓库现状

当前仓库**未初始化 git**。一期动作：

1. 首次开工前执行 `git init` + 提交基线（`handheld/` 原样入库，作为只读参考）
2. 若团队决定不用 git，则用 `changes/<date>-<task>.md` 变更日志 + 目录快照替代本节的版本控制要求（效果打折，但必须保留可追溯性）

### 2.2 分支命名

```
port/<task-id>-<short-slug>     例：port/PORT-WORLD-001-tile-defs
adr/<slug>                      例：adr/ADR-001-wgpu
golden/<module>                 例：golden/levelgen（golden 变更独立 PR）
```

### 2.3 提交信息（Conventional Commits + 任务号）

```
feat(world): add Tile defs and material table

PORT-WORLD-001
- 44 tile kinds as enum, IDs aligned with handheld/src/world/level/tile/Tile.h
- unit tests for solidity/light per kind

Refs: tests/golden/tile/defs.json
```

- 类型：`feat|fix|refactor|test|docs|chore|perf|build`
- 一个提交只做一件事；跨 crate 公共 API 变更必须单独提交并说明

## 3. 评审检查单

评审者（人类或 AI reviewer）逐项检查，任一项失败即打回：

**范围**
- [ ] 改动只在 `owned_paths` 内
- [ ] 无「顺手重构」；无未登记依赖
- [ ] `cpp/handheld/` 零改动

**正确性**
- [ ] 行为规格每条都有对应测试，且测试能因错误实现而失败
- [ ] 对拍证据存在且可复现（命令+种子+哈希）
- [ ] 数值/字节序/顺序语义与源一致（或差异已登记）

**质量**
- [ ] 无未登记 unsafe；无 `unwrap` 在可达错误路径
- [ ] 命名符合 03 §2；模块边界符合 02 §4
- [ ] 文档：任务卡/台账已更新

**诚信**
- [ ] 无跳过测试、无硬编码期望、无 mock 参考实现

## 4. 进度台账（progress.md）

`docs/rewrite/progress.md` 是唯一可信进度源，格式：

```markdown
# 进度台账

| 模块 | crate | 状态 | 当前任务卡 | 覆盖率 | 对拍 | 备注 |
|---|---|---|---|---|---|---|
| 常量/数学 | mc-core | ✅ done | - | 92% | - | |
| NBT | mc-core | 🟡 进行中 | PORT-CORE-003 | 61% | 12/12 | 编码待补 |
| 区块/Level | mc-world | ⬜ 未开始 | - | - | - | 依赖 NBT |
```

状态：⬜ 未开始 / 🟡 进行中 / 🔵 待评审 / ✅ 已验收 / ⛔ 阻塞

更新规则：开工/提交/验收/阻塞时**同一提交内**更新对应行；评审者核对台账与任务卡一致。

## 5. 里程碑

| 里程碑 | 内容 | 验收 |
|---|---|---|
| M0 | 骨架：workspace、CI、golden 基础设施、git 基线 | CI 绿；golden 生成器可跑 |
| M1 | 核心数据层：常量/数学/NBT/区块存储 | 对拍 NBT、chunk 序列化全绿 |
| M2 | 世界生成 + 基础方块 + 物理 | levelgen 对拍全绿；AABB 单测 |
| M3 | 渲染管线 + 单机可走可放方块 | 场景测试：进入世界→移动→放置 |
| M4 | 单人核心循环（合成/容器/生物/战斗/存档） | 章程 S1 验收 |
| M5 | 联机（RakNet + 包层 + NAT） | 协议对拍 + 双端联机 |
| M6 | 平台铺开（Android/iOS/RPi）+ 性能达标 | 章程 S4/S5 |

- 里程碑之间**不允许跳级**（P8）；每个里程碑结束更新台账并打 tag

## 6. 阻塞与升级

- 阻塞 SLA：自登记起 **1 个工作日**内必须有人类响应；超时由项目负责人指派
- 阻塞卡必须写：现象、已排除、需要决策、可选方案（含推荐）
- 连续 3 次同一失败自动阻塞（01 §7）

## 7. 多智能体协作

| 角色 | 权限 | 产物 |
|---|---|---|
| 实现智能体（writer） | 独占 `owned_paths` 写权限 | 代码 + 测试 + 任务卡回填 |
| 调研智能体（reader） | 只读；不改任何文件 | 源行为笔记、映射建议、风险清单 |
| 评审智能体（reviewer） | 只读；只写评审意见到任务卡 | 检查单结果、打回理由 |

规则：
1. 同一路径同一时间只允许一个 writer（台账「当前任务卡」列即锁）
2. 调研智能体的结论必须带源文件行号，否则不作数
3. 评审智能体不得修改被评审代码；发现问题写「打回」条目
4. 子智能体（subagent）任务必须自包含：上下文、任务卡路径、验收标准、禁止事项

## 8. ADR（架构决策记录）

触发条件：跨 crate 边界、依赖选型、协议/存档布局、所有权模型变更。

模板 `docs/rewrite/decisions/ADR-NNN-title.md`：

```markdown
# ADR-001: 渲染后端选 wgpu

## 状态
已接受（2026-12-06）

## 背景
原版 GLES1.1 固定管线；需跨 Win/Android/iOS。

## 决策
使用 wgpu，一期不做 GLES 兼容层。

## 备选
glow（更贴近原 API，但 Android/iOS 后端维护弱）；自研 GL 绑定。

## 后果
- 正面：跨平台统一、可 headless
- 负面：固定管线语义需 shader 模拟，工作量 +N

## 验证
渲染几何对拍 + SSIM 场景测试见 04 §5。
```

## 9. 交接与周报

- 交接包（会话结束/换人）：已完成、未完成、证据、阻塞、下一步、文件清单
- 周报（里程碑内每周）：台账截图、对拍通过率、新增风险、下阶段计划
- 交接后接手者**先复述再动手**

## 10. 变更记录

| 版本 | 日期 | 摘要 |
|---|---|---|
| v0.1 | 2026-12-06 | 首版 |
