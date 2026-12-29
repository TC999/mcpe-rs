//! 源 `raknet/ReliabilityLayer.cpp` 可靠消息号接收窗口（PORT-NET-021，L0 golden）。
//!
//! 覆盖 `HandleSocketReceiveFromConnectedPlayer` 中的 `hasReceivedPacketQueue` 逻辑
//! （ReliabilityLayer.cpp:894-1017）：
//! - `resetReceivedPackets` 惰性重置（清队列、`receivedPacketsBaseIndex=0`）；
//! - corrupt orderingChannel 检查（`RELIABLE_SEQUENCED/UNRELIABLE_SEQUENCED/RELIABLE_ORDERED`
//!   且 `orderingChannel >= 32` → 丢弃）；
//! - 可靠类（`RELIABLE / RELIABLE_SEQUENCED / RELIABLE_ORDERED`）的 holeCount 判定、
//!   重复包丢弃、补齐队列并推进 `receivedPacketsBaseIndex`。
//!
//! 队列语义（ReliabilityLayer.h:463-474）：`hasReceivedPacketQueue[i]` 对应
//! `receivedPacketsBaseIndex + i`，`true` = 缺失（等待中），`false` = 已收到；队首为 `false`
//! 时逐个弹出并推进 baseIndex。`receivePacketCount`（回调参数）不在本卡。

use std::collections::VecDeque;

use crate::raknet::reliability::{
    RELIABLE, RELIABLE_ORDERED, RELIABLE_SEQUENCED, UNRELIABLE_SEQUENCED,
};

const UINT24_MASK: u32 = 0x00FF_FFFF;
/// 源 `NUMBER_OF_ORDERED_STREAMS`（ReliabilityLayer.h:54）。
pub const NUMBER_OF_ORDERED_STREAMS: u8 = 32;

fn wrap24(value: u32) -> u32 {
    value & UINT24_MASK
}

/// `process_packet` 的结果（对应源中的 `goto CONTINUE_SOCKET_DATA_PARSE_LOOP` 分支）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiveWindowResult {
    /// 通过（含不参与可靠窗口的非可靠类）。
    Accepted,
    /// 重复/过旧包（源 `USER_MESSAGE_BYTES_RECEIVED_IGNORED` 并释放包）。
    Duplicate,
    /// `orderingChannel >= 32`（"`internalPacket->orderingChannel >= NUMBER_OF_ORDERED_STREAMS`"）。
    InvalidOrderingChannel,
    /// `holeCount > 1000000`（"`holeCount > 1000000`"）。
    HoleCountTooHigh,
}

/// 源 `ReliabilityLayer` 的 `receivedPacketsBaseIndex` + `hasReceivedPacketQueue` 状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReceivedPacketWindow {
    /// 源 `hasReceivedPacketQueue`（bool 队列）。
    queue: VecDeque<bool>,
    /// 源 `receivedPacketsBaseIndex`（`DatagramSequenceNumberType = uint24_t`）。
    received_packets_base_index: u32,
    /// 源 `resetReceivedPackets`（InitializeVariables 置 true）。
    reset_received_packets: bool,
}

impl ReceivedPacketWindow {
    /// 源 `InitializeVariables`（:411-413）：`baseIndex=0`、`resetReceivedPackets=true`。
    pub fn new() -> Self {
        ReceivedPacketWindow {
            queue: VecDeque::new(),
            received_packets_base_index: 0,
            reset_received_packets: true,
        }
    }

    /// 源 `receivedPacketsBaseIndex`。
    pub fn received_packets_base_index(&self) -> u32 {
        self.received_packets_base_index
    }

    /// 源 `hasReceivedPacketQueue.Size()`。
    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    /// 队列内容快照（`true` = 缺失，`false` = 已收到），队首在前。
    pub fn queue_snapshot(&self) -> Vec<bool> {
        self.queue.iter().copied().collect()
    }

    /// 模拟外部置 `resetReceivedPackets = true`（下次 `process_packet` 时惰性重置）。
    pub fn request_reset(&mut self) {
        self.reset_received_packets = true;
    }

    /// 源 `HandleSocketReceiveFromConnectedPlayer` 中 :894-1017 的窗口逻辑。
    pub fn process_packet(
        &mut self,
        reliability: u8,
        ordering_channel: u8,
        reliable_message_number: u32,
    ) -> ReceiveWindowResult {
        if self.reset_received_packets {
            self.queue.clear();
            self.received_packets_base_index = 0;
            self.reset_received_packets = false;
        }

        // Check for corrupt orderingChannel（:903-921）
        if matches!(
            reliability,
            RELIABLE_SEQUENCED | UNRELIABLE_SEQUENCED | RELIABLE_ORDERED
        ) && ordering_channel >= NUMBER_OF_ORDERED_STREAMS
        {
            return ReceiveWindowResult::InvalidOrderingChannel;
        }

        // 可靠类才进入窗口（:925）
        if matches!(
            reliability,
            RELIABLE | RELIABLE_SEQUENCED | RELIABLE_ORDERED
        ) {
            let hole_count =
                wrap24(reliable_message_number.wrapping_sub(self.received_packets_base_index));
            let type_range: u32 = UINT24_MASK;
            if hole_count == 0 {
                // 期望的包
                if !self.queue.is_empty() {
                    self.queue.pop_front();
                }
                self.received_packets_base_index =
                    wrap24(self.received_packets_base_index.wrapping_add(1));
            } else if hole_count > type_range / 2 {
                // 重复/过旧
                return ReceiveWindowResult::Duplicate;
            } else if (hole_count as usize) < self.queue.len() {
                // 队列内更高序号的乱序包
                if self.queue[hole_count as usize] {
                    self.queue[hole_count as usize] = false;
                } else {
                    return ReceiveWindowResult::Duplicate;
                }
            } else {
                // holeCount >= queue.Size()
                if hole_count > 1_000_000 {
                    return ReceiveWindowResult::HoleCountTooHigh;
                }
                while (hole_count as usize) > self.queue.len() {
                    self.queue.push_back(true);
                }
                self.queue.push_back(false);
            }

            while self.queue.front() == Some(&false) {
                self.queue.pop_front();
                self.received_packets_base_index =
                    wrap24(self.received_packets_base_index.wrapping_add(1));
            }
        }

        ReceiveWindowResult::Accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_order_advances_base() {
        let mut w = ReceivedPacketWindow::new();
        assert_eq!(
            w.process_packet(RELIABLE, 0, 0),
            ReceiveWindowResult::Accepted
        );
        assert_eq!(w.received_packets_base_index(), 1);
        assert_eq!(w.queue_len(), 0);
        assert_eq!(
            w.process_packet(RELIABLE, 0, 1),
            ReceiveWindowResult::Accepted
        );
        assert_eq!(w.received_packets_base_index(), 2);
    }

    #[test]
    fn out_of_order_fills_holes_and_drains() {
        let mut w = ReceivedPacketWindow::new();
        w.process_packet(RELIABLE, 0, 0); // base 1
        assert_eq!(
            w.process_packet(RELIABLE, 0, 3),
            ReceiveWindowResult::Accepted
        );
        assert_eq!(w.received_packets_base_index(), 1);
        assert_eq!(w.queue_snapshot(), vec![true, true, false]);
        assert_eq!(
            w.process_packet(RELIABLE, 0, 1),
            ReceiveWindowResult::Accepted
        );
        assert_eq!(w.received_packets_base_index(), 2);
        assert_eq!(w.queue_snapshot(), vec![true, false]);
        assert_eq!(
            w.process_packet(RELIABLE, 0, 2),
            ReceiveWindowResult::Accepted
        );
        assert_eq!(w.received_packets_base_index(), 4);
        assert_eq!(w.queue_len(), 0);
        // 已过序号 → duplicate
        assert_eq!(
            w.process_packet(RELIABLE, 0, 3),
            ReceiveWindowResult::Duplicate
        );
        assert_eq!(w.received_packets_base_index(), 4);
    }

    #[test]
    fn duplicate_within_queue_and_hole_count_too_high() {
        let mut w = ReceivedPacketWindow::new();
        w.process_packet(RELIABLE, 0, 0); // base 1
        w.process_packet(RELIABLE, 0, 2); // queue [T,F]
        assert_eq!(w.queue_snapshot(), vec![true, false]);
        assert_eq!(
            w.process_packet(RELIABLE, 0, 2),
            ReceiveWindowResult::Duplicate
        );
        assert_eq!(
            w.process_packet(RELIABLE, 0, 1_000_002),
            ReceiveWindowResult::HoleCountTooHigh
        );
        assert_eq!(w.queue_len(), 2, "队列未被修改");
    }

    #[test]
    fn ordering_channel_check_and_non_reliable_types() {
        let mut w = ReceivedPacketWindow::new();
        assert_eq!(
            w.process_packet(RELIABLE_ORDERED, 32, 0),
            ReceiveWindowResult::InvalidOrderingChannel
        );
        assert_eq!(
            w.process_packet(RELIABLE, 32, 0),
            ReceiveWindowResult::Accepted
        );
        assert_eq!(w.received_packets_base_index(), 1);
        assert_eq!(
            w.process_packet(UNRELIABLE_SEQUENCED, 40, 0),
            ReceiveWindowResult::InvalidOrderingChannel
        );
        // UNRELIABLE (0) 不影响窗口
        assert_eq!(w.process_packet(0, 40, 5), ReceiveWindowResult::Accepted);
        assert_eq!(w.received_packets_base_index(), 1);
        assert_eq!(w.queue_len(), 0);
    }

    #[test]
    fn lazy_reset() {
        let mut w = ReceivedPacketWindow::new();
        w.process_packet(RELIABLE, 0, 0);
        w.process_packet(RELIABLE, 0, 3);
        assert_eq!(w.received_packets_base_index(), 1);
        assert_eq!(w.queue_len(), 3);
        w.request_reset();
        // 下次处理时先清空
        w.process_packet(RELIABLE, 0, 1);
        assert_eq!(w.received_packets_base_index(), 0);
        assert_eq!(w.queue_snapshot(), vec![true, false]);
    }
}
