---
id: PORT-NET-124
title: "ADR-002 阶段 4c 后续-7：连接重试参数对齐（RakPeer::connect 12 次 × 500ms，源 RakNetInstance::connect）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/udp_peer.rs
  - docs/rewrite/tasks/PORT-NET-124.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-123]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-117 §4 差异 8 / PORT-NET-123 §4 差异 6 的关联项）

Rust `RakPeer::connect` 的重试参数固定为 6 次 × 1000ms，源 `RakNetInstance::connect`（RakNetInstance.cpp:93）传
`Connect(host, port, NULL, 0, NULL, 0, 12, 500, 0)`。本卡对齐这两个参数。

## 1. 目标

`crates/mc-net/src/raknet/udp_peer.rs` `UdpRakPeer::connect`：
`RequestedConnectionAttempt::new_connect(target, 12, 500, self.now_ms)`（原 `6, 1000`），
由既有 `RequestedConnectionQueue::run_update_cycle` 状态机按 12 次 / 500ms 驱动 `ID_OPEN_CONNECTION_REQUEST_1` 重试与
`requestsMade == sendConnectionAttemptCount + 1` 后的 `ID_CONNECTION_ATTEMPT_FAILED` 投递。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 入队参数 | `UdpRakPeer::connect("127.0.0.1", port)` | `requested.attempts[0].send_connection_attempt_count == 12`；`time_between_send_connection_attempts_ms == 500` | L1 |
| 2 | 重试节奏 | `update(now)` 逐步 +500ms（无服务端） | 前 12 轮各发一次 `ID_OPEN_CONNECTION_REQUEST_1`（既有状态机）；`requestsMade == 13` 后投递 `ID_CONNECTION_ATTEMPT_FAILED` | L1 |
| 3 | 失败事件回归 | `mc-client` `connection_attempt_failure_sets_unable_to_connect`（now += 1000，20 轮） | `session.client.unable_to_connect == true` | L1 |
| 4 | 非法地址 | `connect("::1", port)` | 返回 false（IPv4 only，既有行为不变） | L1 |

## 3. 源行为笔记

- `RakNetInstance::connect`（RakNetInstance.cpp:73-99）：`rakPeer->Connect(host, port, NULL, 0, NULL, 0, 12, 500, 0)`；
- `RakPeer::Connect(host, port, password, passwordLength, socketData, socketDataLength, numSentConnectionAttempts, timeBetweenSendConnectionAttemptsMS, ...)` 入 `requestedConnectionQueue`；
- `requestedConnectionQueue` 状态机（RakPeer.cpp:5166-5315，Rust `requested_connection.rs` 已移植）：
  `requestsMade == sendConnectionAttemptCount + 1` → 移除并投递 `ID_CONNECTION_ATTEMPT_FAILED`；
  每次尝试间隔 `timeBetweenSendConnectionAttemptsMS`；MTU 分档 `requestsMade / (count / 3)`。

## 4. 映射设计

- `crates/mc-net/src/raknet/udp_peer.rs`：`connect()` 内 `new_connect(target, 6, 1000, now)` → `new_connect(target, 12, 500, now)` + 注释引用源行；
- `crates/mc-net/src/raknet/requested_connection.rs` 不变（参数已由 `RequestedConnectionAttempt` 字段承载）；
- 测试：既有 `golden_requested_connection`（参数字段来自 golden）不变；新增/既有覆盖：`mc-client` 连接失败用例与 `mc-net` 既有 UDP 测试回归；
- 差异登记：无新增；本卡关闭「RakPeer::connect 6×1000ms」既有差异；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `UdpRakPeer::connect` 使用 12 × 500ms（源 `RakNetInstance::connect`）；
- [x] 既有连接失败/握手/UDP 测试与 golden 全绿；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-net -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

本卡关闭既有差异「RakPeer::connect 6×1000ms」；无新增差异。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-7：连接重试参数对齐（12 × 500ms） |
| 实现 | `mc-net/raknet/udp_peer.rs`：`UdpRakPeer::connect` 的 `RequestedConnectionAttempt::new_connect(target, 12, 500, self.now_ms)` + 源行注释 |
| 测试 | `cargo test -j 2 -p mc-net -p mc-client` 全绿（mc-net 既有 UDP/握手/golden + mc-client `multiplayer_loopback` 12/12，含连接失败用例）；`python tools/golden/verify.py`（files=203）通过 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过 |
| 后续 | 剩余 4c 差异收口（下一卡） |
