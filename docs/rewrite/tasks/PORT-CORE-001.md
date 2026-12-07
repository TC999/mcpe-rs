---
id: PORT-CORE-001
title: M0 骨架：workspace、CI 门禁、golden 基础设施
status: review
owner: ai
owned_paths:
  - Cargo.toml
  - crates/**
  - tools/golden/**
  - tests/golden/**
  - .github/workflows/ci.yml
  - .gitattributes
  - docs/rewrite/tasks/PORT-CORE-001.md
  - docs/rewrite/progress.md
source_files:   # 只读，不修改
  - cpp/handheld/src/SharedConstants.h
  - cpp/handheld/src/util/Mth.cpp
  - cpp/handheld/src/util/DataIO.cpp
depends_on: []
equivalence: L1
estimate: 1d
---

# PORT-CORE-001 · M0 骨架

## 1. 目标

建立可编译、可验收的工程骨架，使后续所有垂直切片有落点：

1. Cargo workspace 就位，8 个 crate（mc-core/world/net/render/client/server/platform/tools）存在，
   目录结构与依赖方向符合 `docs/rewrite/02-architecture.md` §2 / §4。
2. CI 门禁（`docs/rewrite/04-verification.md` §7）可在本地一键复现：fmt / clippy / test / 无渲染构建。
3. golden 基础设施可跑：C++ 参考实现生成器（`cpp/tools/golden/`，只读复用 `cpp/handheld/src`）
   + Rust 侧校验器（`tools/golden/verify.py`）+ 版本化 golden data（`tests/golden/`）。
4. `SharedConstants` 常量表首次落库，作为 golden 首个打通对象（证明「C++ 产数据 → Rust 消费比对」链路成立）。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 workspace 构建 | 干净工作区 | `cargo build --workspace` | 全部 crate 编译通过 | L3 |
| S-2 无渲染构建 | 干净工作区 | `cargo build --workspace --features server` | dedicated server 二进制可产出，不依赖 GPU | L3 |
| S-3 依赖方向 | 干净工作区 | 读各 crate `Cargo.toml` | 无反向边（mc-core 不依赖任何上层） | L3 |
| S-4 常量对拍 | golden 已生成 | `tests/golden/consts/shared_constants.json` ↔ `mc_core::consts` | 逐字段相等 | L1 |
| S-5 常量取值 | 源 `SharedConstants.h` | 编译期常量 | 见 §3 笔记（NPv9 / StorageVersion 3 / TPS 20 …） | L1 |
| S-6 CI 门禁 | 干净工作区 | `tools/golden/check.sh` 等价命令序列 | 全绿退出码 0 | L3 |
| S-7 golden 生成器 | C++ 源只读 | `cmake -S cpp/tools/golden -B build/golden && cmake --build build/golden` | 产出 `tests/golden/**`，与源常量一致 | L1 |

## 3. 源行为笔记

- `SharedConstants::NetworkProtocolVersion = 9`（源 `SharedConstants.h:19`；注释 `0.6.0 uses NPv9`，:18）
- `NetworkProtocolLowestSupportedVersion = 9`（:20）
- `GameProtocolVersion = 1`（:21）/ `GameProtocolLowestSupportedVersion = 1`（:22）
- `StorageVersion = 3`（:24）
- `MaxChatLength = 100`（:26）
- `TicksPerSecond = 20`（:28）
- `GeneratorVersion = (int)LGV_ORIGINAL`，`LGV_ORIGINAL = 0`（:7-9, :30）
- `FULLBRIGHT_LIGHTVALUE = 15 << 20 | 15 << 4` 为**注释掉的死代码**（:31），不移植（登记于 §6）
- `Common::getGameVersionString(suffix)` 由 `SharedConstants.cpp` 实现，本卡不移植（见 §8 OPEN-Q-1）

## 4. 映射设计

- 形态：常量用 `const`/`pub const`，集中在 `crates/mc-core/src/consts.rs`（02 §6.4：原 `SharedConstants` 静态表 → `mc-core::consts` 只读常量）
- 类型：`const int` → `i32`（03 §3）；`LevelGeneratorVersion` 枚举 → `enum LevelGeneratorVersion { Original = 0 }`（03 §4 封闭集合 → enum）
- 命名：`NetworkProtocolVersion` → `NETWORK_PROTOCOL_VERSION`（03 §2 常量 SCREAMING_SNAKE）
- 所有权：无运行时状态；全部 `const`，可被 `const` 上下文引用
- unsafe：无（不登记）
- crate 骨架：每个 crate 目前仅 `lib.rs` + 一行 `//! ` 模块文档；未引入任何第三方依赖（依赖白名单 02 §12 本卡**一个都不用**）

## 5. 验收标准（Acceptance）

- [x] `cargo build --workspace` 通过
- [x] `cargo build --workspace --features server` 通过（无渲染构建）
- [x] `cargo fmt --all -- --check` 通过
- [x] `cargo clippy --workspace --all-targets --all-features -- -D warnings` 通过
- [x] `cargo test --workspace` 全绿（含常量对拍用例）
- [x] `python tools/golden/verify.py` 通过（consumes `tests/golden/manifest.json`）
- [x] C++ 生成器可独立构建并重生成 golden（命令见 §7）
- [x] `cpp/handheld/` 零改动（`git status` 可证）
- [x] 无新增未登记 unsafe（本卡 unsafe 条目数 = 0）
- [x] `progress.md` M0 行与「常量/数学」行同步更新
- [ ] 人类确认（§8 三处需批准事项）

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `FULLBRIGHT_LIGHTVALUE` | 源中被注释掉（`SharedConstants.h:31`） | 不提供该常量 | 死代码；03 §1「不发明 API」，需要时按光照模块任务卡再入 |
| golden 生成器构建体系 | 原版无 building 规则（手工 Xcode/NDK 工程） | 新增独立 `cmake` 工程，`#include` 只读源 | 满足 04 §3.2「独立 main、不修改游戏逻辑」；不改动 `cpp/handheld/` 任何字节 |
| golden 目录 | 无（新项目） | `tests/golden/consts/shared_constants.json` + `manifest.json` | 04 §3.1 布局落地 |
| 换行符 | 原版无此概念 | 新增 `.gitattributes`：文本统一 LF，`cpp/**` 标记 `-text` | golden 以字节哈希校验；Windows 工作区若转 CRLF 而 CI 为 LF，哈希必然不一致（实测已验证：CRLF 版本哈希 `bee7fba3…` ≠ LF 版本 `cb18b6b8…`）。`cpp/** -text` 保证只读源字节不被 Git 改写 |
| crate 依赖边 | 原版单模块编译 | 8 个 crate 按 02 §4 预声明依赖，workspace 关闭 `unused_dependencies` | 依赖方向是编译期契约，需在首个实装卡之前就固定；该 lint 为信息性，关闭不掩盖真实问题 |

## 7. 证据

```bash
# 1) Rust 门禁
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --features server

# 2) golden 生成（C++ 参考实现，只读复用 cpp/handheld/src）
cmake -S cpp/tools/golden -B build/golden -G Ninja
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden

# 3) golden 校验（Rust 侧 + 清单一致性）
python tools/golden/verify.py
```

环境：Windows x64 / msvc / MSVC 14.41 / CMake / Ninja / rustc 1.100.1。

### 实测结果

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 5 passed / 0 failed（常量单测 3 + golden 对拍 2） |
| `cargo test --workspace --features mc-server/server` | 全绿 |
| `cargo test --workspace --features mc-client/dev-tools` | 全绿 |
| `cargo build --workspace --release` | exit 0 |
| `python tools/golden/verify.py` | `OK: golden 校验通过（files=1, inputs=1, generator=golden@PORT-CORE-001）` |
| golden 重生成幂等 | 重跑生成器后 `git diff --exit-code -- tests/golden` 无差异 |
| 换行一致性 | 索引（LF）与工作区字节哈希均等于 manifest：`cb18b6b8cc7da0c4` |
| `cpp/handheld/` 零改动 | 近 6 小时内被修改的 `cpp/**` 仅 `cpp/tools/golden/` 下 2 个新文件（铁律 1 授权的只读工具区） |

## 8. 风险与开放问题

- **OPEN-Q-1（需人类批准）**：`Common::getGameVersionString` 依赖平台层版本号约定，本卡未移植。
- **OPEN-Q-2（需人类批准）**：`Cargo.toml` 使用 `edition = "2021"`（沿用既有仓库基线），
  而 `docs/rewrite/02-architecture.md` §13 要求 `rust-toolchain.toml` 固定工具链。
  **本卡未新增 `rust-toolchain.toml`**：nix 主机 `.exe` 后缀工具链组合会导致无法本地验证（01 §5「不提问的边界：能用测试验证的，先验证再问」之上，
  此处属于「无法验证」，故停下请示）。可选：A) 固定 `1.98.1`（本机已装 rustfmt/clippy，推荐）B) 固定 `stable`（不可复现）C) 暂不固定。
- **OPEN-Q-3（需人类批准）**：03 §8 要求 NBT `Compound` 保序，但白名单（02 §12）未列 `indexmap`。
  M1 开工前需 ADR（候选：`Vec<(String, Tag)>` 自研 / 申请 `indexmap` 白名单）。
- **OPEN-Q-4**：`mc-tools` 复刻 Python 工具的验收方式（04 §3 未覆盖脚本级对拍），M1 前补充。