//! 源 `raknet/ReliabilityLayer.cpp` 的 ACK 接收处理（PORT-NET-027，L0 golden）：
//!
//! - `RemovePacketFromResendListAndDeleteOlderReliableSequenced`（:2316-2402）；
//! - `SendAcknowledgementPacket`（:2407-2420）；
//! - `AreAcksWaiting`（:2241-2244）；
//! - `resendBuffer[RESEND_BUFFER_ARRAY_LENGTH]`（512 槽，`RESEND_BUFFER_ARRAY_MASK = 511`，RakNetDefines.h:92-94）；
//! - 统计：`statistics.messagesInResendBuffer`（u32）、`statistics.bytesInResendBuffer`（u64）、
//!   `totalUserDataBytesAcked`（double，ReliabilityLayer.h:554）。

use crate::raknet::datagram::RangeList;
use crate::raknet::reliability::{
    RELIABLE, RELIABLE_ORDERED, RELIABLE_ORDERED_WITH_ACK_RECEIPT, RELIABLE_SEQUENCED,
    RELIABLE_WITH_ACK_RECEIPT,
};
use crate::raknet::resend_list::{ResendList, ResendPacket};

/// 源 `RESEND_BUFFER_ARRAY_LENGTH`（RakNetDefines.h:93）。
pub const RESEND_BUFFER_ARRAY_LENGTH: usize = 512;
/// 源 `RESEND_BUFFER_ARRAY_MASK`（RakNetDefines.h:94）。
pub const RESEND_BUFFER_ARRAY_MASK: u32 = 511;
/// 源 `MessageIdentifiers.h` `ID_SND_RECEIPT_ACKED`（DefaultMessageIDTypes 第 14 项）。
pub const ID_SND_RECEIPT_ACKED: u8 = 14;

const UINT24_MASK: u32 = 0x00FF_FFFF;

fn wrap24(value: u32) -> u32 {
    value & UINT24_MASK
}

fn bits_to_bytes(bits: u32) -> u64 {
    (bits >> 3) as u64
}

/// 存入 `resendBuffer` 的包（源 `InternalPacket` 相关字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResendBufferPacket {
    pub reliability: u8,
    /// 源 `internalPacket->dataBitLength`（位）。
    pub data_bit_length: u32,
    /// 源 `internalPacket->headerLength`（位）。
    pub header_length: u32,
    /// 源 `internalPacket->sendReceiptSerial`。
    pub send_receipt_serial: u32,
    /// 源 `internalPacket->splitPacketCount`。
    pub split_packet_count: u32,
    /// 源 `internalPacket->splitPacketIndex`。
    pub split_packet_index: u32,
}

#[derive(Debug, Clone)]
struct ResendBufferEntry {
    /// 源 `internalPacket->reliableMessageNumber`。
    message_number: u32,
    packet: ResendBufferPacket,
    /// `ResendList` 中的句柄（对应源中同一 `InternalPacket*` 在链表节点上的身份）。
    list_id: usize,
}

/// 源 `ReliabilityLayer` 的 ACK 接收路径状态子集（`resendBuffer` + `ResendList` + 统计 + outputQueue 的 receipt 包）。
#[derive(Debug, Clone)]
pub struct AckReceiveState {
    resend_buffer: Vec<Option<ResendBufferEntry>>,
    list: ResendList,
    messages_in_resend_buffer: u32,
    bytes_in_resend_buffer: u64,
    total_user_data_bytes_acked: f64,
    output_queue: Vec<Vec<u8>>,
}

impl Default for AckReceiveState {
    fn default() -> Self {
        Self::new()
    }
}

impl AckReceiveState {
    /// 源 `InitializeVariables`：`messagesInResendBuffer=0`、`bytesInResendBuffer=0`、
    /// `totalUserDataBytesAcked=0`（:408-409、:430）；`resendBuffer` 由 `FreeMemory` 清空（`memset`）。
    pub fn new() -> Self {
        AckReceiveState {
            resend_buffer: (0..RESEND_BUFFER_ARRAY_LENGTH).map(|_| None).collect(),
            list: ResendList::new(),
            messages_in_resend_buffer: 0,
            bytes_in_resend_buffer: 0,
            total_user_data_bytes_acked: 0.0,
            output_queue: Vec::new(),
        }
    }

    /// 源 Update 的发送侧存储步骤（:1970-1981）：
    /// `resendBuffer[msg & 511] = packet`（槽被占用时源 `RakAssert(0)` 后覆盖）；
    /// `messagesInResendBuffer++`；`bytesInResendBuffer += BITS_TO_BYTES(dataBitLength)`；
    /// `InsertPacketIntoResendList(packet, time, true, isReliable)`。
    ///
    /// 返回 `ResendList` 句柄（用于后续 `receive_ack` 摘链）。
    pub fn store_packet(
        &mut self,
        message_number: u32,
        packet: ResendBufferPacket,
        time: u64,
        is_reliable: bool,
    ) -> usize {
        let message_number = wrap24(message_number);
        let slot = (message_number & RESEND_BUFFER_ARRAY_MASK) as usize;
        let list_id = self.list.new_packet(ResendPacket {
            data_bit_length: packet.data_bit_length,
            header_length: packet.header_length,
        });
        self.resend_buffer[slot] = Some(ResendBufferEntry {
            message_number,
            packet: packet.clone(),
            list_id,
        });
        self.messages_in_resend_buffer = self.messages_in_resend_buffer.wrapping_add(1);
        self.bytes_in_resend_buffer = self
            .bytes_in_resend_buffer
            .wrapping_add(bits_to_bytes(packet.data_bit_length));
        self.list
            .insert_packet_into_resend_list(list_id, time, true, is_reliable);
        list_id
    }

    /// 源 `RemovePacketFromResendListAndDeleteOlderReliableSequenced(messageNumber, time, ...)`
    /// （:2316-2402）。返回 true 表示命中并移除（源返回 0）；false 表示未命中（源返回 `(unsigned)-1`）。
    ///
    /// 命中时：清槽位；`messagesInResendBuffer--`；`bytesInResendBuffer -= BITS_TO_BYTES(dataBitLength)`；
    /// `totalUserDataBytesAcked += (double) BITS_TO_BYTES(headerLength + dataBitLength)`；
    /// 若 `reliability >= RELIABLE_WITH_ACK_RECEIPT` 且（`splitPacketCount == 0` 或
    /// `splitPacketIndex+1 == splitPacketCount`）→ 向 outputQueue 压入 5 字节 receipt 包
    /// `[ID_SND_RECEIPT_ACKED, sendReceiptSerial (native LE u32)]`；
    /// `isReliable` 同 Update 判定 → `RemoveFromList(internalPacket, isReliable)`。
    pub fn receive_ack(&mut self, message_number: u32) -> bool {
        let message_number = wrap24(message_number);
        let slot = (message_number & RESEND_BUFFER_ARRAY_MASK) as usize;
        let entry = match self.resend_buffer[slot].take() {
            Some(e) if e.message_number == message_number => e,
            other => {
                // 槽空或 messageNumber 不匹配：源仅返回 (unsigned)-1，槽位保持原样
                self.resend_buffer[slot] = other;
                return false;
            }
        };

        self.messages_in_resend_buffer = self.messages_in_resend_buffer.wrapping_sub(1);
        self.bytes_in_resend_buffer = self
            .bytes_in_resend_buffer
            .wrapping_sub(bits_to_bytes(entry.packet.data_bit_length));
        self.total_user_data_bytes_acked += bits_to_bytes(
            entry
                .packet
                .header_length
                .wrapping_add(entry.packet.data_bit_length),
        ) as f64;

        if entry.packet.reliability >= RELIABLE_WITH_ACK_RECEIPT
            && (entry.packet.split_packet_count == 0
                || entry.packet.split_packet_index.wrapping_add(1)
                    == entry.packet.split_packet_count)
        {
            let mut data = Vec::with_capacity(5);
            data.push(ID_SND_RECEIPT_ACKED);
            data.extend_from_slice(&entry.packet.send_receipt_serial.to_le_bytes());
            self.output_queue.push(data);
        }

        let is_reliable = matches!(
            entry.packet.reliability,
            RELIABLE
                | RELIABLE_SEQUENCED
                | RELIABLE_ORDERED
                | RELIABLE_WITH_ACK_RECEIPT
                | RELIABLE_ORDERED_WITH_ACK_RECEIPT
        );
        self.list.remove_from_list(entry.list_id, is_reliable);
        true
    }

    pub fn messages_in_resend_buffer(&self) -> u32 {
        self.messages_in_resend_buffer
    }

    pub fn bytes_in_resend_buffer(&self) -> u64 {
        self.bytes_in_resend_buffer
    }

    pub fn total_user_data_bytes_acked(&self) -> f64 {
        self.total_user_data_bytes_acked
    }

    /// 源 `outputQueue` 中由 ACK 路径产生的 receipt 包（按入队顺序；每项 5 字节数据）。
    pub fn output_queue(&self) -> &[Vec<u8>] {
        &self.output_queue
    }

    pub fn take_output(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.output_queue)
    }

    /// 底层 resend 链表（用于观察 `head` / `unacknowledgedBytes`）。
    pub fn resend_list(&self) -> &ResendList {
        &self.list
    }
}

/// 源 `ReliabilityLayer` 的 ACK 发送侧状态子集（`nextAckTimeToSend` + `acknowlegements`）。
///
/// `acknowlegements` 类型为 `DataStructures::RangeList<DatagramSequenceNumberType>`
/// （ReliabilityLayer.h:566）；`nextAckTimeToSend` 为 `CCTimeType = uint64_t`（:519）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AckSendState {
    next_ack_time_to_send: u64,
    acknowledgements: RangeList,
}

impl AckSendState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 源 `SendAcknowledgementPacket(messageNumber, time)`（:2407-2420）：
    /// `nextAckTimeToSend = time; acknowlegements.Insert(messageNumber);`。
    pub fn send_acknowledgement_packet(&mut self, message_number: u32, time: u64) {
        self.next_ack_time_to_send = time;
        self.acknowledgements.insert(message_number);
    }

    /// 源 `AreAcksWaiting`（:2241-2244）：`acknowlegements.Size() > 0`。
    pub fn are_acks_waiting(&self) -> bool {
        self.acknowledgements.size() > 0
    }

    pub fn next_ack_time_to_send(&self) -> u64 {
        self.next_ack_time_to_send
    }

    pub fn acknowledgements(&self) -> &RangeList {
        &self.acknowledgements
    }

    pub fn acknowledgements_mut(&mut self) -> &mut RangeList {
        &mut self.acknowledgements
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkt(
        rel: u8,
        data_bits: u32,
        header_bits: u32,
        serial: u32,
        cnt: u32,
        idx: u32,
    ) -> ResendBufferPacket {
        ResendBufferPacket {
            reliability: rel,
            data_bit_length: data_bits,
            header_length: header_bits,
            send_receipt_serial: serial,
            split_packet_count: cnt,
            split_packet_index: idx,
        }
    }

    #[test]
    fn store_then_ack_removes_and_updates_stats() {
        let mut st = AckReceiveState::new();
        st.store_packet(5, pkt(RELIABLE, 160, 24, 0, 0, 0), 100, true);
        assert_eq!(st.messages_in_resend_buffer(), 1);
        assert_eq!(st.bytes_in_resend_buffer(), 20);
        assert_eq!(st.resend_list().unacknowledged_bytes(), (160 + 24) >> 3);
        assert!(!st.resend_list().is_resend_queue_empty());
        assert!(st.receive_ack(5));
        assert_eq!(st.messages_in_resend_buffer(), 0);
        assert_eq!(st.bytes_in_resend_buffer(), 0);
        assert_eq!(st.total_user_data_bytes_acked(), 23.0);
        assert_eq!(st.resend_list().unacknowledged_bytes(), 0);
        assert!(st.resend_list().is_resend_queue_empty());
        assert!(st.output_queue().is_empty(), "RELIABLE 不发 receipt");
        // 再次 ACK → 未命中
        assert!(!st.receive_ack(5));
    }

    #[test]
    fn unknown_or_colliding_slot_ack() {
        let mut st = AckReceiveState::new();
        assert!(!st.receive_ack(7));
        st.store_packet(1, pkt(RELIABLE, 8, 8, 0, 0, 0), 0, true);
        st.store_packet(513, pkt(RELIABLE, 16, 8, 0, 0, 0), 0, true); // 同槽 1（1&511 == 513&511）
                                                                      // msg 1 不匹配（槽里是 513）→ false 且槽保留
        assert!(!st.receive_ack(1));
        assert!(st.receive_ack(513));
        assert_eq!(
            st.messages_in_resend_buffer(),
            1,
            "只减了 513 的计数（1 从未成功移除）"
        );
    }

    #[test]
    fn receipt_only_for_ack_receipt_reliability() {
        let mut st = AckReceiveState::new();
        st.store_packet(
            10,
            pkt(RELIABLE_WITH_ACK_RECEIPT, 80, 16, 0xA1B2C3D4, 0, 0),
            0,
            true,
        );
        assert!(st.receive_ack(10));
        let out = st.take_output();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0], vec![ID_SND_RECEIPT_ACKED, 0xD4, 0xC3, 0xB2, 0xA1]);
        // RELIABLE_ORDERED_WITH_ACK_RECEIPT 分片：仅最后一片给 receipt
        let mut st2 = AckReceiveState::new();
        st2.store_packet(
            11,
            pkt(RELIABLE_ORDERED_WITH_ACK_RECEIPT, 80, 16, 7, 2, 0),
            0,
            true,
        );
        st2.store_packet(
            12,
            pkt(RELIABLE_ORDERED_WITH_ACK_RECEIPT, 80, 16, 8, 2, 1),
            0,
            true,
        );
        assert!(st2.receive_ack(11));
        assert!(st2.take_output().is_empty());
        assert!(st2.receive_ack(12));
        assert_eq!(st2.take_output().len(), 1);
    }

    #[test]
    fn unreliable_with_receipt_is_not_reliable_removal() {
        let mut st = AckReceiveState::new();
        // 源对 UNRELIABLE_WITH_ACK_RECEIPT 的 isReliable 判定为 false → RemoveFromList 不改 unack
        st.store_packet(20, pkt(5, 80, 16, 42, 0, 0), 0, false);
        assert_eq!(st.resend_list().unacknowledged_bytes(), 0);
        assert!(st.receive_ack(20));
        assert_eq!(st.resend_list().unacknowledged_bytes(), 0);
        // 5 < RELIABLE_WITH_ACK_RECEIPT(6) → 不发 receipt（源如此）
        assert!(st.take_output().is_empty());
    }

    #[test]
    fn ack_send_state_collects_ranges() {
        let mut st = AckSendState::new();
        assert!(!st.are_acks_waiting());
        st.send_acknowledgement_packet(3, 100);
        assert_eq!(st.next_ack_time_to_send(), 100);
        assert!(st.are_acks_waiting());
        st.send_acknowledgement_packet(4, 120);
        st.send_acknowledgement_packet(10, 130);
        assert_eq!(st.next_ack_time_to_send(), 130);
        assert_eq!(st.acknowledgements().ranges, vec![(3, 4), (10, 10)]);
    }
}
