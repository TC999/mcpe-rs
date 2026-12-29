//! 源 `raknet/RakPeer.cpp` 的请求连接队列重试状态机（PORT-NET-032，L0 golden）。
//!
//! 覆盖 `RakPeer::RunUpdateCycle` :5166-5315 的 `requestedConnectionQueue` 循环（忽略 socket 发送错误/耗时修正、
//! 插件回调；`condition1/condition2` 与移除、`requestsMade`、`nextRequestTime`、`MTUSizeIndex`、
//! `ID_OPEN_CONNECTION_REQUEST_1` 报文构建）。
//!
//! 常量：`NUM_MTU_SIZES = 3` 与 `mtuSizes = {1492, 1200, 576}`（RakPeer.cpp:92-96）、
//! `UDP_HEADER_SIZE = 28`（CCRakNetSlidingWindow.h:41）、`RAKNET_PROTOCOL_VERSION = 5`（offline_handshake）、
//! `RequestedConnectionStruct::CONNECT = 1`（RakPeer.h:798）。

use crate::bitstream::BitStream;
use crate::raknet::connection_state::PeerAddress;
use crate::raknet::offline::OFFLINE_MESSAGE_DATA_ID;
use crate::raknet::offline_handshake::RAKNET_PROTOCOL_VERSION;
use crate::raknet_instance::message_id;

/// 源 `NUM_MTU_SIZES`（RakPeer.cpp:92）。
pub const NUM_MTU_SIZES: usize = 3;
/// 源 `mtuSizes[NUM_MTU_SIZES] = {MAXIMUM_MTU_SIZE, 1200, 576}`（RakPeer.cpp:96；MAXIMUM_MTU_SIZE=1492）。
pub const MTU_SIZES: [u32; NUM_MTU_SIZES] = [1492, 1200, 576];
/// 源 `UDP_HEADER_SIZE`（CCRakNetSlidingWindow.h:41）。
pub const UDP_HEADER_SIZE: u32 = 28;
/// 源 `RequestedConnectionStruct::CONNECT`（RakPeer.h:798）。
pub const REQUESTED_CONNECTION_CONNECT: u8 = 1;

/// 源 `RakPeer::RequestedConnectionStruct`（RakPeer.h:778-799）在本卡用到的字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestedConnectionAttempt {
    pub action_to_take: u8,
    /// 源 `systemAddress`（相等性只看地址+端口；`PeerAddress::unassigned()` = UNASSIGNED_SYSTEM_ADDRESS）。
    pub system_address: PeerAddress,
    /// 源 `RakNet::Time nextRequestTime`（u64；赋值来自 u32 加法结果）。
    pub next_request_time: u64,
    /// 源 `unsigned char requestsMade`。
    pub requests_made: u8,
    /// 源 `unsigned sendConnectionAttemptCount`（`Connect` 默认 6）。
    pub send_connection_attempt_count: u32,
    /// 源 `unsigned timeBetweenSendConnectionAttemptsMS`（`Connect` 默认 1000）。
    pub time_between_send_connection_attempts_ms: u32,
}

/// 源 `RequestedConnectionStruct` 创建时的初值（`SendConnectionRequest` :2932-2933/:2985-2986）：
/// `nextRequestTime = GetTimeMS()`、`requestsMade = 0`。
impl RequestedConnectionAttempt {
    pub fn new_connect(
        system_address: PeerAddress,
        send_connection_attempt_count: u32,
        time_between_send_connection_attempts_ms: u32,
        now_ms: u32,
    ) -> Self {
        RequestedConnectionAttempt {
            action_to_take: REQUESTED_CONNECTION_CONNECT,
            system_address,
            next_request_time: now_ms as u64,
            requests_made: 0,
            send_connection_attempt_count,
            time_between_send_connection_attempts_ms,
        }
    }
}

/// `run_update_cycle` 的每步输出。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryAction {
    /// 发一次 `ID_OPEN_CONNECTION_REQUEST_1`（源 `SocketLayer::SendTo`）；`packet` 为本函数组装的报文。
    SendAttempt { to: PeerAddress, packet: Vec<u8> },
    /// 移除该项（`condition1 || condition2`）；`failed_notify` = 源是否投递 `ID_CONNECTION_ATTEMPT_FAILED`。
    Removed { failed_notify: bool },
}

/// 源 `RakPeer::requestedConnectionQueue` 的最小状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestedConnectionQueue {
    pub attempts: Vec<RequestedConnectionAttempt>,
}

impl RequestedConnectionQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, attempt: RequestedConnectionAttempt) {
        self.attempts.push(attempt);
    }

    /// 源 `RunUpdateCycle` :5177-5313 的队列循环。
    ///
    /// `while (index < Size())`：`if (nextRequestTime < timeMS)`：
    /// `condition1 = requestsMade == sendConnectionAttemptCount + 1`；
    /// `condition2 = systemAddress == UNASSIGNED_SYSTEM_ADDRESS`；
    /// 若任一成立 → 移除队列项（**index 不递增**），`condition1 && !condition2 && CONNECT` 时投递失败包；
    /// 否则 `MTUSizeIndex = requestsMade / (sendConnectionAttemptCount / 3)`（若 >= 3 截为 2）、
    /// `requestsMade++`、`nextRequestTime = timeMS + timeBetween`（u32 回绕后扩为 u64）、
    /// 组 `ID_OPEN_CONNECTION_REQUEST_1 + OFFLINE_MESSAGE_DATA_ID + RAKNET_PROTOCOL_VERSION + 零填充到
    /// mtuSizes[idx]-UDP_HEADER_SIZE` 的报文并 index++。
    pub fn run_update_cycle(&mut self, time_ms: u32) -> Vec<RetryAction> {
        let mut actions = Vec::new();
        let mut index = 0usize;
        while index < self.attempts.len() {
            let next_request_time = self.attempts[index].next_request_time;
            if next_request_time < time_ms as u64 {
                let condition1 = self.attempts[index].requests_made as u32
                    == self.attempts[index]
                        .send_connection_attempt_count
                        .wrapping_add(1);
                let condition2 = self.attempts[index].system_address == PeerAddress::unassigned();
                if condition1 || condition2 {
                    let failed_notify = condition1
                        && !condition2
                        && self.attempts[index].action_to_take == REQUESTED_CONNECTION_CONNECT;
                    self.attempts.remove(index);
                    actions.push(RetryAction::Removed { failed_notify });
                    // 源在移除分支不递增 index
                } else {
                    let per_attempt =
                        self.attempts[index].send_connection_attempt_count / NUM_MTU_SIZES as u32;
                    if per_attempt == 0 {
                        // 源：sendConnectionAttemptCount < NUM_MTU_SIZES 时 b/3 == 0 → 除零 UB；
                        // Rust 跳过本次尝试（安全差异）
                        index += 1;
                        continue;
                    }
                    let mut mtu_size_index =
                        (self.attempts[index].requests_made as u32) / per_attempt;
                    if mtu_size_index as usize >= NUM_MTU_SIZES {
                        mtu_size_index = (NUM_MTU_SIZES - 1) as u32;
                    }
                    let time_between =
                        self.attempts[index].time_between_send_connection_attempts_ms;
                    self.attempts[index].requests_made =
                        self.attempts[index].requests_made.wrapping_add(1);
                    let next = time_ms.wrapping_add(time_between);
                    self.attempts[index].next_request_time = next as u64;

                    let to = self.attempts[index].system_address;
                    let mut bs = BitStream::new();
                    bs.write_u8(message_id::ID_OPEN_CONNECTION_REQUEST_1);
                    bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
                    bs.write_u8(RAKNET_PROTOCOL_VERSION);
                    let target_bytes =
                        MTU_SIZES[mtu_size_index as usize].wrapping_sub(UDP_HEADER_SIZE) as usize;
                    pad_with_zero_to_byte_length(&mut bs, target_bytes);
                    actions.push(RetryAction::SendAttempt {
                        to,
                        packet: bs.data().to_vec(),
                    });
                    index += 1;
                }
            } else {
                index += 1;
            }
        }
        actions
    }
}

/// 源 `BitStream::PadWithZeroToByteLength(bytes)`（BitStream.h:629、:734-...）：
/// 当前字节数 < `bytes` 时先对齐字节边界，再补零到恰好 `bytes` 字节。
fn pad_with_zero_to_byte_length(bs: &mut BitStream, bytes: usize) {
    if bs.number_of_bytes_used() < bytes {
        bs.align_write_to_byte_boundary();
        let remaining = bytes - bs.number_of_bytes_used();
        for _ in 0..remaining {
            bs.write_u8(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(ip: u32, port: u16) -> PeerAddress {
        PeerAddress::new(ip, port, 0xFFFF)
    }

    #[test]
    fn first_attempt_builds_request1_with_full_mtu_padding() {
        let mut q = RequestedConnectionQueue::new();
        q.push(RequestedConnectionAttempt::new_connect(
            addr(100, 5000),
            6,
            1000,
            50,
        ));
        // nextRequestTime=50；time=100 > 50 → 发首次尝试
        let actions = q.run_update_cycle(100);
        assert_eq!(actions.len(), 1);
        match &actions[0] {
            RetryAction::SendAttempt { to, packet } => {
                assert_eq!(*to, addr(100, 5000));
                // 1 + 16 + 1 = 18 字节头 + 补零到 mtuSizes[0]-28 = 1464
                assert_eq!(packet.len(), 1464);
                assert_eq!(packet[0], message_id::ID_OPEN_CONNECTION_REQUEST_1);
                assert_eq!(&packet[1..17], &OFFLINE_MESSAGE_DATA_ID);
                assert_eq!(packet[17], RAKNET_PROTOCOL_VERSION);
                assert!(packet[18..].iter().all(|&b| b == 0));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(q.attempts[0].requests_made, 1);
        assert_eq!(q.attempts[0].next_request_time, 1100);
        // time 未超过 nextRequestTime → 无动作
        assert!(q.run_update_cycle(1100).is_empty());
        // 第二次：requestsMade=1，per=6/3=2 → mtu_index=0 → 仍 1464 字节
        let actions = q.run_update_cycle(1101);
        match &actions[0] {
            RetryAction::SendAttempt { packet, .. } => assert_eq!(packet.len(), 1464),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(q.attempts[0].requests_made, 2);
        // 第三次：requestsMade=2 → mtu_index=1 → mtuSizes[1]=1200 → 1172 字节
        let actions = q.run_update_cycle(2102);
        match &actions[0] {
            RetryAction::SendAttempt { packet, .. } => assert_eq!(packet.len(), 1200 - 28),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn attempt_exhaustion_removes_entry_and_notifies() {
        let mut q = RequestedConnectionQueue::new();
        q.push(RequestedConnectionAttempt::new_connect(
            addr(100, 5000),
            3,
            10,
            0,
        ));
        let mut notify = 0;
        for t in 1..100u32 {
            for a in q.run_update_cycle(t) {
                if let RetryAction::Removed { failed_notify } = a {
                    if failed_notify {
                        notify += 1;
                    }
                }
            }
            if q.attempts.is_empty() {
                break;
            }
        }
        assert!(q.attempts.is_empty());
        assert_eq!(notify, 1);
    }

    #[test]
    fn unassigned_address_or_short_count() {
        let mut q = RequestedConnectionQueue::new();
        q.push(RequestedConnectionAttempt::new_connect(
            PeerAddress::unassigned(),
            6,
            10,
            0,
        ));
        let actions = q.run_update_cycle(100);
        assert_eq!(
            actions,
            vec![RetryAction::Removed {
                failed_notify: false
            }]
        );
        assert!(q.attempts.is_empty());
        // sendConnectionAttemptCount < 3 → per_attempt=0（源除零 UB）→ Rust 跳过
        let mut q2 = RequestedConnectionQueue::new();
        q2.push(RequestedConnectionAttempt::new_connect(
            addr(1, 1),
            2,
            10,
            0,
        ));
        assert!(q2.run_update_cycle(100).is_empty());
        assert_eq!(q2.attempts[0].requests_made, 0);
    }
}
