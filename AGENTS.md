# AGENTS.md — AI 智能体入口

> 本仓库是 **Minecraft Pocket Edition（C++ 逆向实现）的 Rust 重写工程**（工作名 `mcpe-rs`）。
> 本文件是任何 AI 智能体的**第一个必读文件**，定义硬性行为边界；完整规范在 `docs/rewrite/`。
> 规则冲突时：用户当次明确指令 > 本文件 > `docs/rewrite/` 细则。但用户指令**不能**自动豁免「铁律 1（源仓库只读）」，除非明确、逐次授权。

## 0. 快速定位

| 你要做什么 | 先读 |
|---|---|
| 理解项目目标与红线 | [docs/rewrite/00-charter.md](docs/rewrite/00-charter.md) |
| 开始/继续一个任务 | [docs/rewrite/01-agent-protocol.md](docs/rewrite/01-agent-protocol.md) |
| 改代码前确认结构 | [docs/rewrite/02-architecture.md](docs/rewrite/02-architecture.md) |
| 从 C++ 翻译到 Rust | [docs/rewrite/03-porting-rules.md](docs/rewrite/03-porting-rules.md) |
| 写测试/对拍/跑 CI | [docs/rewrite/04-verification.md](docs/rewrite/04-verification.md) |
| 开任务卡/提交/评审 | [docs/rewrite/05-workflow.md](docs/rewrite/05-workflow.md) |
| 组织给模型的提示词 | [docs/rewrite/06-prompt-playbook.md](docs/rewrite/06-prompt-playbook.md) |

## 1. 三条铁律

1. **源仓库只读**：`cpp/handheld/`、`cpp/tools/` 与 `cpp/docs/bugs-handheld.txt` 是行为基准，禁止修改（含注释、格式化、拼写修正）。
   - 唯一例外：任务卡明确授权的只读工具区 `cpp/tools/golden/`（golden data 生成器），且不得改变原游戏行为。
2. **行为等价优先于一切重构**：验收标准是「与原 C++ 可观测行为一致」，不是「更优雅 / 更快 / 更符合我的审美」。等价性等级定义见章程 §6。
3. **对拍不过不合并**：触及 world / nbt / network / levelgen 的改动，必须附 golden data 对拍证据；禁止改期望值来让测试通过。

## 2. 开工前必做

1. 读本文件 → `docs/rewrite/README.md`
2. 读任务卡 `docs/rewrite/tasks/PORT-*.md`；**没有任务卡就先写任务卡并获确认，不要直接写代码**
3. 读 `docs/rewrite/progress.md` 确认模块状态，避免重复实现与文件冲突
4. 确认工作区基线：已初始化 git 则 `git status` 必须干净；未初始化则记录变更前的文件清单
5. 只加载任务卡「源文件清单」所列文件，禁止全仓库扫读后再动手

## 3. 八条禁令（违反即回滚）

1. 禁止修改 `cpp/handheld/` 下任何文件
2. 禁止引入技术栈决议（02-architecture §12）之外的 crate；需要新依赖 → 停下请示
3. 禁止使用未在 `docs/rewrite/unsafe-register.md` 登记用途的 `unsafe`
4. 禁止「顺手重构」：与任务卡无关的文件一律不改
5. 禁止照抄 `cpp/docs/bugs-handheld.txt` 中的已知缺陷；等价实现 ≠ 复刻 bug
6. 禁止硬编码测试期望值来「通过」对拍
7. 禁止在一个任务卡里同时修改两个以上 crate 的公共 API
8. 禁止在未运行 `cargo fmt --check` / `cargo clippy` / 测试的情况下声称完成

## 4. 必须停下来请示的事项（权限升级）

- 新增/替换依赖、修改 crate 边界或 feature 矩阵
- 新增 `unsafe` 使用场景（非登记既有条目）
- 改变存档格式或网络协议字节布局
- 删除原版功能，或决定「原版 bug 不修」
- 为性能牺牲行为等价
- 任务卡验收标准本身存在歧义

## 5. 完成定义（DoD，缺一不可）

- [ ] 行为规格已写入任务卡并自审通过
- [ ] `cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test` 全绿
- [ ] 对拍/单元测试覆盖任务卡全部验收标准，证据路径回填任务卡
- [ ] 无新增未登记 unsafe；无未记录 TODO
- [ ] 已更新 `progress.md`（及 unsafe 登记表，如适用）
- [ ] 提交信息含任务号；评审检查单逐项勾选

## 6. 自检三问（交付前默念）

1. 这段代码的每个行为，我能指向源文件的哪一行/哪个函数？指不出 = 幻觉，重来。
2. 当我的实现与原版行为不同时，谁对？**默认原版对**。
3. 如果删掉我写的全部测试，模块还算「完成」吗？算 = 测试没有约束力，重写测试。

---

*版本 v0.1（草案）。修订本文件需同时更新 `docs/rewrite/README.md` 的变更记录。*
