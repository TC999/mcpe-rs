---
id: PORT-NET-038
title: "阶段 3 起点：UDP 传输层最小封装（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/udp_transport.rs
  - crates/mc-net/src/lib.rs
depends_on: [PORT-NET-011, PORT-NET-013]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3 起点：为 `RakPeer` trait 提供真实 UDP 传输封装（源 `raknet/SocketLayer.{h,cpp}` 的 IPv4 socket 操作），
并用本地回环集成测试验证收发与地址字节序换算。协议字节行为由既有 34 组 golden 锁定，本卡不改任何线上布局。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `UdpTransport::bind(port)` | port（0=自动） | 绑定 `0.0.0.0:port`，设非阻塞 | L1 |
| `local_port()` | - | 实际绑定端口 | L1 |
| `send_to(data, target)` | SystemAddress | `UdpSocket::send_to`，返回字节数 | L1 |
| `recv_from(buf)` | - | 非阻塞：有数据 `Ok(Some((len, sender)))`；`WouldBlock` → `Ok(None)`；其他 IO 错 → `Err` | L1 |
| `socket_addr_to_system_address` | SocketAddrV4 | `binary_address = u32::from_le_bytes(octets)`（127.0.0.1 → `0x0100_007F`）、`port` 主机序；V6 → 0.0.0.0:0 | L1 |
| `system_address_to_socket_addr` | SystemAddress | 逆变换（`Ipv4Addr::from(binary_address.to_le_bytes())`） | L1 |

## 3. 源行为笔记

- 源 `SocketLayer::CreateBoundSocket(port, ...)`：绑定 UDP socket + `SetNonBlocking`；本卡以 `UdpSocket::bind` + `set_nonblocking(true)` 对应。
- 源 `SocketLayer::SendTo(sock, data, len, systemAddress, ...)` → `UdpSocket::send_to`。
- 源 `RecvFromLoop`/`RakNetRecvFrom` 的读取 → 非阻塞 `recv_from`（`WouldBlock` 返回无数据）。
- 地址字节序约定沿用 `offline_handshake::write_system_address`：`SystemAddress.binary_address` 为 `sin_addr.s_addr` 在 LE 主机上的 u32 值。
- IPv6 未启用（`RAKNET_SUPPORT_IPV6 == 0`）→ V6 地址映射为 0.0.0.0:0（差异登记）。

## 4. 映射设计

- `crates/mc-net/src/udp_transport.rs`（新）：`UdpTransport { bind / local_port / send_to / recv_from }`，
  `socket_addr_to_system_address`、`system_address_to_socket_addr`；
- `crates/mc-net/src/lib.rs` 注册 `pub mod udp_transport;`。
- 等价性等级：L1（传输封装本身无 C++ 协议字节逻辑；所有报文格式由既有 golden 对拍锁定）；
  集成测试：`udp_transport::tests::{address_conversion_roundtrip_and_loopback_value, loopback_send_and_recv}`（本机 loopback 收发）。
- 差异：
  - 仅封装了本工程需要的 IPv4 单 socket 最小面（不建模 `SocketLayer` 的多 socket、线程、`RakNetSocket` 智能指针、广播/端口复用、`SetDoNotFragment`）；
  - IPv6 / PS3 等平台分支未建模。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 地址换算往返与 127.0.0.1 的 `0x0100_007F` 约定
- [x] 两个 loopback socket 收发成功、发送方地址正确、空队列返回 None
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 起点：UDP 传输封装 |
| 测试 | `cargo test -p mc-net --lib udp_transport` **2/2**（本地 loopback 收发 + 字节序）；lib 共 **153/153** |
| golden | 无新增（纯传输封装，无 C++ 协议字节逻辑）；既有 **34** 个 golden 二进制全绿，verify files=203 |
| 后续 | PORT-NET-039：基于 `UdpTransport` + 已移植协议模块的最小 `RakPeer` 实现（offline 握手 + ping/pong + 离线消息分发） |
