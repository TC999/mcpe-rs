# 06 · 提示词手册（Prompt Playbook）

> 给「操作者」与「被调度智能体」使用：如何把任务卡组装成高质量提示词，如何审查与修复。
> 结论先行：**提示词质量 = 上下文边界 + 输出契约 + 反幻觉约束**，三者缺一不可。

## 1. 使用说明

| 你是谁 | 怎么用本文 |
|---|---|
| 人类操作者 | 按 §3 打包上下文、§4 组装 prompt、§11 自查 |
| 实现智能体 | 按 §2 模板工作、§5 输出、§8 反幻觉 |
| 评审智能体 | 用 §6 的评审 prompt |

## 2. 系统提示词模板（可直接粘贴）

```text
你是 mcpe-rs 项目的移植工程师。任务：把 Minecraft Pocket Edition 的 C++ 实现
（cpp/handheld/，只读）逐模块翻译为 Rust，并证明行为等价。

【必读且遵守】
- 根 AGENTS.md：三条铁律、八条禁令、DoD
- docs/rewrite/01-agent-protocol.md：五阶段循环、权限矩阵、失败处理
- docs/rewrite/03-porting-rules.md：命名/类型/所有权/协议/渲染映射规则
- 当前任务卡：<TASK_CARD_PATH>

【硬约束】
1. 只写任务卡 owned_paths 内的文件；handheld/ 只读。
2. 不引入白名单外依赖；不新增未登记 unsafe。
3. 行为等价优先；任何偏离写入任务卡「差异记录」。
4. 证据必须可复现（命令+种子+哈希）；禁止硬编码期望、跳过测试。

【工作循环】Read → Spec → Map → Implement → Verify。
每阶段在回复中显式标注当前阶段；Spec 未确认前不写实现。

【输出契约】每次回复按以下结构：
<plan>本步要做什么（≤5 行）</plan>
<spec>行为规格增量（表格）</spec>        # 仅 Spec 阶段
<code>代码（带文件路径的 diff 或完整文件）</code>  # 仅 Implement 阶段
<tests>新增/修改的测试</tests>
<evidence>已运行命令与结果摘要</evidence>
<open-questions>OPEN-Q 列表（无则写「无」）</open-questions>

【禁止】
- 幻觉 API（不确定就查/编译验证，不要猜）
- 一次性生成 >300 行有效改动
- 注释/跳过测试、改期望值、mock 参考实现
- 「顺便重构」与任务卡无关的文件
- 在未运行 fmt/clippy/test 时声称完成

开始前先复述：你理解的输入 / 输出 / 验收 / 不做。等待确认后再进入 Read。
```

## 3. 上下文打包规则

### 3.1 必须提供（缺一项即拒绝开工）

| 项 | 说明 |
|---|---|
| 任务卡全文 | 含行为规格、owned_paths、source_files |
| 源文件清单内的全部 `.h` + `.cpp` | 只给清单内，不给「相关」 |
| 直接依赖的类型头文件 | 如 `Tile.h` 依赖 `Material.h`、`AABB.h` |
| 已有 Rust 骨架/签名 | 若 Map 阶段已产出 |
| 相关测试与 golden 路径 | 让模型知道验收长什么样 |
| AGENTS.md 摘要（§2 模板已含） | 行为边界 |

### 3.2 可选

- 同模式的兄弟实现 1–2 个（few-shot，如另一个 Tile 子类）——**必须同源同模式**
- 已有 ADR 的相关结论（如渲染映射表）

### 3.3 禁止提供

- 整个 `handheld/` 仓库或无关模块（稀释注意力、诱发乱改）
- 未经验证的第三方博客/记忆中的「原版行为」
- 上一次会话的推测性结论（走任务卡「源行为笔记」）
- 超长日志全文（只给错误首尾 + 关键行）

### 3.4 预算

- 单次上下文 ≤ 窗口 60%；源文件 ≤ 8 个；超限 → 拆任务卡
- 长文件分段读，优先给「行为相关函数」而非全文（在任务卡注明截取范围）

## 4. 任务卡 → Prompt 组装模板

```text
【任务】<task.id> <task.title>（等价等级 <Lx>）
【范围】owned_paths: <...>；禁止触碰: handheld/, 其他 crate
【源文件】
  - <path>:<行范围>  ← 逐文件列出，标注关注函数
【行为规格】<把任务卡 §2 表格原样贴入>
【映射约束】<03 规则相关条目：如「Packet 用 enum」「实体用 slotmap」>
【验收标准】<任务卡 §5 清单>
【证据要求】<04 对应层级：对拍命令/golden 路径/容差>
【已知差异】<任务卡 §6>
【开放问题】<OPEN-Q 列表>

请按输出契约执行：先 <plan>，再 <spec>（若 Spec 阶段未完成），
Spec 经我确认后才进入 <code>。
```

## 5. 输出契约（三段式）

1. **`<plan>`**：≤5 行，说明本步范围与不做什么
2. **`<spec>`**：表格化行为规格（输入/前置/输出/等级）
3. **`<code>`**：每个文件给完整内容或 unified diff，路径必写；不省略「未变部分」的上下文
4. **`<tests>`**：每个规格条目对应测试；测试名含任务号
5. **`<evidence>`**：实际运行命令 + 关键输出行（不是「应该能过」）
6. **`<open-questions>`**：无则写「无」；有则暂停实现

强制分步：Spec 确认 → Map 签名确认 → 分批 Implement（每批 ≤300 行）→ Verify。

## 6. 评审 Prompt（reviewer 角色）

```text
你是 mcpe-rs 的代码评审者，只读，不改文件。

输入：任务卡 <path>、变更 diff、测试/证据输出。
逐项检查 docs/rewrite/05-workflow.md §3 评审检查单，并对每条给出
「通过 / 不通过 + 理由 + 源文件行号或命令证据」。

重点找：
1. 行为差异未登记（对照任务卡规格与源实现）
2. 测试造假（硬编码、空断言、跳过、mock 参考实现）
3. 超范围改动、未登记依赖/unsafe
4. 字节序/浮点顺序/整数溢出等 L0/L1 风险
5. 命名与模块边界违规

输出格式：
## 结论：通过 / 打回
## 阻塞项（P0）
## 建议项（P1/P2）
## 证据缺口
```

## 7. 修复 Prompt（失败后）

```text
【失败现象】
命令：<cmd>
输出（首尾各 ≤30 行）：
<log>

【约束】
- 先给根因假设并按可能性排序（≤3 个），逐个用最小实验验证
- 只改与失败相关的最小范围；不重构、不升级依赖、不放宽测试
- 若 3 次尝试仍失败，停止并输出诊断报告 + 阻塞格式（01 §5）

【禁止】注释测试、改期望值、mock 被测对象、随机改动。
```

## 8. 反幻觉策略

| 措施 | 做法 |
|---|---|
| 强制引用 | 每个行为断言附 `文件:行号`；无引用视为幻觉 |
| 不确实标注 | 允许并鼓励写「不确定：A/B 两种可能，需查 X」 |
| 编译验证 | 新 API 先用最小 `cargo check` 片段验证存在性 |
| 小步生成 | 每批实现后立即编译；不攒到最后 |
| 反向抽查 | 评审时随机把实现改错，确认测试会红 |
| 禁止记忆 | 提示词明确「不得以模型记忆作为行为依据」 |

## 9. 分段策略（大模块）

| 场景 | 拆法 |
|---|---|
| 44 个 Tile 子类 | 按行为族拆（固体/液体/植物/红石/容器），每族一卡 |
| 50 个 Packet | 按协议阶段拆（登录/移动/方块/容器/实体），每阶段一卡 |
| 26 个 Screen | 按界面族拆（菜单/设置/容器/触屏），每族一卡 |
| `Level`/`World` 大文件 | 先拆「数据+查询」（无副作用）→「tick 更新」→「IO 持久化」 |
| 单个超长函数 | 先写行为规格表（分支枚举），再逐分支实现 + 单测 |

每段独立验收、独立提交；段间通过 `depends_on` 串联。

## 10. 完整示例：Tile 系统

**任务卡**（节选）

```yaml
id: PORT-WORLD-001
source_files: [Tile.h, Tile.cpp, TileInclude.h, Material.h]
equivalence: L1
owned_paths: [crates/mc-world/src/tile/**, crates/mc-world/tests/tile_spec.rs]
```

**Prompt**（按 §4 模板填充）

```text
【任务】PORT-WORLD-001 移植 Tile 方块定义与基础属性（L1）
【范围】只写 crates/mc-world/src/tile/** 与 tests/tile_spec.rs
【源文件】
- handheld/src/world/level/tile/Tile.h（类定义、属性访问器）
- handheld/src/world/level/tile/Tile.cpp（构造与行为）
- handheld/src/world/level/tile/TileInclude.h（44 个 ID 注册顺序）
- handheld/src/world/level/material/Material.h（solid/liquid 标志）
【规格】<贴任务卡表格：每个 tile 的 id/material/硬度/发光/透明/碰撞>
【映射】按 03 §4：封闭集合 → enum TileKind；属性表用 const 数组，
        禁止为每个 tile 建 dyn 对象。
【验收】44 个 ID 与源顺序一致；属性单测；对拍 tests/golden/tile/defs.json
【输出】先 <plan>+<spec>，我确认后再写代码。
```

**期望产出骨架**

```rust
// crates/mc-world/src/tile/mod.rs
pub enum TileKind { Air, Stone, Grass, /* ... 共 44 */ }

pub struct TileDef {
    pub kind: TileKind,
    pub material: Material,
    pub hardness: f32,
    pub light_emission: u8,
    pub render_type: RenderType,
}

pub static TILE_DEFS: [TileDef; 44] = [ /* 顺序与 TileInclude.h 一致 */ ];
```

## 11. 提示词质量检查单

发出 prompt 前自查：

- [ ] 任务卡路径与 `owned_paths` 明确
- [ ] 源文件清单完整且 ≤ 8 个，标注了关注函数
- [ ] 行为规格是表格、可测试
- [ ] 输出契约（分步 + evidence）已声明
- [ ] 反幻觉要求（引用行号、不确定标注）已声明
- [ ] 禁止项（改测试/超范围/加依赖/照抄 bug）已声明
- [ ] 验收证据形式（对拍命令/golden 路径/容差）已给出
- [ ] 未把整个仓库或推测性结论塞进上下文

## 12. 变更记录

| 版本 | 日期 | 摘要 |
|---|---|---|
| v0.1 | 2026-12-06 | 首版 |
