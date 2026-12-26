---
id: PORT-NET-126
title: "ADR-002 阶段 4c 后续-9：CLI 默认 GUID 运行时生成（源 RakPeer::GetMyGUID）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/main.rs
  - docs/rewrite/tasks/PORT-NET-126.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-125]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-117 §4 差异 10 / PORT-NET-121 §4 差异 6）

`--connect` 的 `--guid` 默认固定 2002（源 `RakPeer::GetMyGUID()` 运行时生成 GUID；`LocalPlayer->owner = rakPeer->GetMyGUID()`，
ClientSideNetworkHandler.cpp:161）。本卡改为默认运行时生成，并保留 `--guid N` 显式覆盖。

## 1. 目标

1. `main.rs` 新增 `default_guid() -> u64`：`SystemTime::now().duration_since(UNIX_EPOCH).as_nanos() as u64`
   `^ ((process::id() as u64) << 32) ^ NEXT.fetch_add(1)`（每进程每次调用唯一）；
2. `guid_arg(args) -> u64`：`--guid N` 解析成功用 N，否则 `default_guid()`；
3. `run_connect`（headless）与窗口 `--connect` 分支统一改用 `guid_arg`；
4. 单元测试：`default_guid` 两次调用不同且非 0；`guid_arg` 优先显式 `2002`、缺省非 0。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 缺省 GUID | `default_guid()` 两次 | `a != b`；`a != 0` | L1 |
| 2 | 显式 GUID | `--guid 2002` | `guid_arg == 2002` | L1 |
| 3 | 无 `--guid` | 仅 `--connect host:port` | `guid_arg != 0`（运行时生成） | L1 |
| 4 | 不变项 | host/port/name/`--ticks` 解析与 headless/窗口分支 | 既有行为不变 | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(StartGamePacket*)`（ClientSideNetworkHandler.cpp:161）：`player->owner = rakPeer->GetMyGUID();`；
- `RakPeer` 的 `myGuid` 为运行时生成（非固定协议常量）；`RakNetInstance::connect`/`host` 不传入调用方 GUID；
- 协议线上 GUID 为 u64；客户端以该 GUID 作为 `owner` / `ShowPlayer` 身份；
- Rust `UdpRakPeer::new(guid)` 需注入 guid（ADR-002 阶段 1 设计）；此前 CLI 默认写死 2002。

## 4. 映射设计

- `crates/mc-client/src/main.rs`：
  - `fn default_guid() -> u64`：时间纳秒 `^` 进程号（高 32 位）`^` 原子自增计数器；
  - `fn guid_arg(args: &[String]) -> u64`：`next_arg(args, "--guid").and_then(parse).unwrap_or_else(default_guid)`；
  - `run_connect` 与窗口 `--connect` 分支：`let guid = guid_arg(...)`；
- 测试：`crates/mc-client/src/main.rs` `#[cfg(test)] mod tests` 2 项；
- 差异登记：源为 RakPeer 内部随机 `RakNetGUID` 实现；Rust 无随机 RakPeer，采用时间/进程/计数器保证唯一性（非同一随机算法；协议只要求 u64 唯一身份，L1 登记）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 未传 `--guid` 时运行时生成（非固定 2002），`--guid N` 仍可显式指定；headless 与窗口路径一致；
- [x] `default_guid`/`guid_arg` 单元测试通过；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-9：CLI 默认 GUID 运行时生成 |
| 实现 | `main.rs`：`default_guid()`（时间/进程/计数器）、`guid_arg()`；`run_connect` 与窗口 `--connect` 改用 `guid_arg` |
| 测试 | `cargo test -p mc-client --bin mcpe-rs` **2/2**（`default_guid_differs_between_calls`、`guid_arg_prefers_explicit_value`）；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 4c 收尾（剩余架构性差异见各卡 §4） |
