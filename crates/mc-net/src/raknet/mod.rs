//! RakNet 协议子集（ADR-002 阶段 2；PORT-NET-012 起）。
//!
//! - `checksum`：源 `raknet/CheckSum.{h,cpp}` 的累加校验器（L0 golden）；
//! - `offline`：源 `raknet/RakPeer.cpp` `ProcessOfflineNetworkPacket`（:4149 起）中
//!   离线消息识别、`ID_UNCONNECTED_PING` → `ID_UNCONNECTED_PONG` 回应、
//!   `ID_UNCONNECTED_PONG` 交付包构造（L0 golden）。

pub mod ack;
pub mod ban_list;
pub mod checksum;
pub mod congestion;
pub mod connection;
pub mod connection_accepted;
pub mod connection_request;
pub mod connection_state;
pub mod datagram;
pub mod datagram_assembly;
pub mod offline;
pub mod offline_handshake;
pub mod ordered_receive;
pub mod receive_window;
pub mod reliability;
pub mod requested_connection;
pub mod resend_list;
pub mod send_layer;
pub mod send_state;
pub mod split;
pub mod udp_peer;
