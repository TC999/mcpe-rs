//! 源 `raknet/ReliabilityLayer.cpp` 的 ACK 接收处理（PORT-NET-027，L0 golden）：
//!
//! - `RemovePacketFromResendListAndDeleteOlderReliableSequenced`（:2316-2402）；
//! - `SendAcknowledgementPacket`（:2407-2420）；
//! - `AreAcksWaiting`（:2241-2244）；
//! - `resendBuffer[RESEND_BUFFER_ARRAY_LENGTH]`（512 槽，`RESEND_BUFFER_ARRAY_MASK = 511`，RakNetDefines.h:92-94）；
//! - 统计：`statistics.messagesInResendBuffer`（u32）、`statistics.bytesInResendBuffer`（u64）、
//!   `totalUserDataBytesAcked`（double，ReliabilityLayer.h:554）。
//!
//! 追加（PORT-NET-028/029）：`SendACKs` 报文组装（:3486-3526）、NAK 发送（:1704-1714）、
//! datagram 到达跳号生成（:842-870）。

use crate::raknet::congestion::CCRakNetSlidingWindow;
use crate::raknet::datagram::{serialize_ack, serialize_nak, RangeList};
use crate::raknet::reliability::{
    RELIABLE, RELIABLE_ORDERED, RELIABLE_ORDERED_WITH_ACK_RECEIPT, RELIABLE_SEQUENCED,
    RELIABLE_WITH_ACK_RECEIPT,
};
use crate::raknet::resend_list::{ResendList, ResendPacket};
use crate::raknet::send_layer::UDP_HEADER_SIZE;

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

/// 源 `ReliabilityLayer` 的 ACK/NAK 侧状态（`acknowlegements` + `NAKs` + `nextAckTimeToSend` +
/// `remoteSystemNeedsBAndAS` + `congestionManager`）：
///
/// - `SendACKs` 报文组装（:3486-3526，PORT-NET-028）；
/// - Update 的 NAK 发送分支（:1704-1714，PORT-NET-029）；
/// - datagram 到达的跳号/ACK/NAK 生成（:842-870，PORT-NET-029）。
#[derive(Debug, Clone)]
pub struct SendAcksState {
    acknowledgements: RangeList,
    naks: RangeList,
    congestion: CCRakNetSlidingWindow,
    next_ack_time_to_send: u64,
    remote_system_needs_b_and_as: bool,
}

impl SendAcksState {
    /// `reset_mtu` 同 `Reset` 的 `MTUSize`：`congestionManager.Init(0, reset_mtu - UDP_HEADER_SIZE)`（:349）；
    /// 默认 `DEFAULT_MTU_SIZE = 576`。
    pub fn new(reset_mtu: u32) -> Self {
        let mut congestion = CCRakNetSlidingWindow::new();
        congestion.init(0, reset_mtu.wrapping_sub(UDP_HEADER_SIZE));
        SendAcksState {
            acknowledgements: RangeList::default(),
            naks: RangeList::default(),
            congestion,
            next_ack_time_to_send: 0,
            remote_system_needs_b_and_as: false,
        }
    }

    pub fn congestion(&self) -> &CCRakNetSlidingWindow {
        &self.congestion
    }

    pub fn congestion_mut(&mut self) -> &mut CCRakNetSlidingWindow {
        &mut self.congestion
    }

    /// 源 `SendAcknowledgementPacket` 的 `acknowlegements.Insert(messageNumber)`（:2414）。
    pub fn insert_acknowledgement(&mut self, message_number: u32) {
        self.acknowledgements.insert(message_number);
    }

    /// 源 `SendAcknowledgementPacket(messageNumber, time)`（:2407-2420）：
    /// `nextAckTimeToSend = time`；`acknowlegements.Insert(messageNumber)`。
    pub fn send_acknowledgement_packet(&mut self, message_number: u32, time: u64) {
        self.next_ack_time_to_send = time;
        self.acknowledgements.insert(message_number);
    }

    pub fn acknowledgements(&self) -> &RangeList {
        &self.acknowledgements
    }

    pub fn next_ack_time_to_send(&self) -> u64 {
        self.next_ack_time_to_send
    }

    pub fn remote_system_needs_b_and_as(&self) -> bool {
        self.remote_system_needs_b_and_as
    }

    /// 源 `NAKs.Insert(messageNumber)`（如 :860）。
    pub fn insert_nak(&mut self, message_number: u32) {
        self.naks.insert(message_number);
    }

    pub fn naks(&self) -> &RangeList {
        &self.naks
    }

    fn max_datagram_payload_bits(&self) -> usize {
        crate::raknet::split::max_datagram_size_excluding_message_header_bits(
            self.congestion.get_mtu(),
        )
    }

    /// 源 Update 的 NAK 发送分支（:1704-1714）：
    /// `if (NAKs.Size()>0) { dhfNAK{isNAK=true,isACK=false,isPacketPair=false}; dhfNAK.Serialize;
    /// NAKs.Serialize(GetMaxDatagramSizeExcludingMessageHeaderBits(), true); SendBitStream(...); }`。
    ///
    /// 注意源只发**一帧**（不循环），装不下的区间保留到下次；`SendBitStream` socket 未建模 → 返回帧字节。
    pub fn send_naks(&mut self) -> Option<Vec<u8>> {
        if self.naks.size() == 0 {
            return None;
        }
        let max_bits = self.max_datagram_payload_bits();
        let (bytes, _bits) = serialize_nak(&mut self.naks, max_bits);
        Some(bytes)
    }

    /// 源 `SendACKs`（:3486-3526）：
    ///
    /// `maxDatagramPayload = GetMaxDatagramSizeExcludingMessageHeaderBits()`；
    /// 循环（`acknowlegements.Size() > 0`）：每帧 `DatagramHeaderFormat{isACK=true, isNAK=false,
    /// isPacketPair=false, hasBAndAS=false}` + `acknowlegements.Serialize(maxDatagramPayload, clearSerialized=true)`；
    /// 源 `SendBitStream(...)` 的 socket 发送未建模 → 记录帧字节；`congestionManager.OnSendAck(time, 帧字节数)`。
    ///
    /// `remoteSystemNeedsBAndAS` 分支：本构建滑窗 CC 的 `OnSendAckGetBAndAS` 恒置 `hasBAndAS=false`
    /// （PORT-NET-017），故 ACK 头恒无 B/AS，不建模该分支。
    ///
    /// 源在 `maxDatagramPayload` 不足以容纳一个区间（`countWritten == 0` 且 `acknowlegements` 非空）时
    /// 会无限循环发送空 ACK；Rust 检测「无进展」后中断（安全差异）。
    pub fn send_acks(&mut self, time: u64) -> Vec<Vec<u8>> {
        let max_bits = self.max_datagram_payload_bits();
        let mut frames = Vec::new();
        while self.acknowledgements.size() > 0 {
            let before = self.acknowledgements.size();
            let (bytes, _bits) = serialize_ack(false, 0.0, &mut self.acknowledgements, max_bits);
            self.congestion.on_send_ack(time, bytes.len() as u32);
            frames.push(bytes);
            if self.acknowledgements.size() == before {
                break; // 源死循环 → 安全中断
            }
        }
        frames
    }

    /// 源 `HandleSocketReceiveFromConnectedPlayer` 的 datagram 到达片段（:842-870）：
    ///
    /// `congestionManager.OnGotPacket(dn, isContinuousSend, timeRead, length, &skipped)` 失败 → None；
    /// 否则 `if (isPacketPair) OnGotPacketPair(dn, length, timeRead)`；
    /// `for (off=skipped; off>0; off--) NAKs.Insert(dn - off)`（`uint24_t` 回绕）；
    /// `remoteSystemNeedsBAndAS = dhf.needsBAndAs`；`SendAcknowledgementPacket(dn, 0)`
    /// （`INCLUDE_TIMESTAMP_WITH_DATAGRAMS==0` → time=0）。返回 `Some(skipped)`。
    pub fn on_got_datagram(
        &mut self,
        datagram_number: u32,
        is_continuous_send: bool,
        is_packet_pair: bool,
        needs_b_and_as: bool,
        time_read: u64,
        length: u32,
    ) -> Option<u32> {
        let mut skipped = 0u32;
        if !self.congestion.on_got_packet(
            wrap24(datagram_number),
            is_continuous_send,
            time_read,
            length,
            &mut skipped,
        ) {
            return None;
        }
        if is_packet_pair {
            self.congestion
                .on_got_packet_pair(wrap24(datagram_number), length, time_read);
        }
        let dn = wrap24(datagram_number);
        let mut offset = skipped;
        while offset > 0 {
            self.naks.insert(wrap24(dn.wrapping_sub(offset)));
            offset -= 1;
        }
        self.remote_system_needs_b_and_as = needs_b_and_as;
        self.send_acknowledgement_packet(dn, 0);
        Some(skipped)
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
    fn send_acks_frames_and_congestion_callback() {
        // reset 100 → congestion 72 → maxBits = (72-9)*8 = 504；单区间占用 40 bits（计数口径）
        // 11 个区间（bits_written 440）可入首帧，第 12 个（16+440+65=521>504）被截断 → 2 帧
        let mut st = SendAcksState::new(100);
        assert_eq!(st.congestion().get_mtu(), 72);
        let mut skipped = 0u32;
        st.congestion_mut()
            .on_got_packet(0, true, 12345, 0, &mut skipped);
        assert_eq!(st.congestion().get_oldest_unsent_ack(), 12345);
        for k in 0..12u32 {
            st.insert_acknowledgement(1 + k * 2); // 1,3,5,...,23 → 12 个单点区间
        }
        assert_eq!(st.acknowledgements().ranges.len(), 12);
        let frames = st.send_acks(999);
        assert_eq!(frames.len(), 2);
        assert!(!frames[0].is_empty());
        assert!(!frames[1].is_empty());
        assert_eq!(st.acknowledgements().size(), 0);
        // OnSendAck → oldestUnsentAck = 0
        assert_eq!(st.congestion().get_oldest_unsent_ack(), 0);
    }

    #[test]
    fn send_acks_stall_is_broken_safely() {
        // reset 40 → congestion 12 → maxBits = 24 < 16+64+1 → 一个区间也写不下（源死循环）
        let mut st = SendAcksState::new(40);
        assert_eq!(st.congestion().get_mtu(), 12);
        st.insert_acknowledgement(1);
        let frames = st.send_acks(1);
        assert_eq!(frames.len(), 1, "只发一帧后中断");
        assert_eq!(st.acknowledgements().size(), 1, "区间保留");
    }

    #[test]
    fn on_got_datagram_generates_acks_and_naks() {
        let mut st = SendAcksState::new(576); // congestion 548
        assert_eq!(st.on_got_datagram(0, true, false, false, 100, 50), Some(0));
        assert_eq!(st.acknowledgements().ranges, vec![(0, 0)]);
        assert_eq!(st.next_ack_time_to_send(), 0);
        assert_eq!(st.congestion().get_oldest_unsent_ack(), 100);
        assert!(st.naks().ranges.is_empty());
        // 跳号 4 → NAK 1-4，expected→6
        assert_eq!(st.on_got_datagram(5, true, false, true, 200, 50), Some(4));
        assert_eq!(st.naks().ranges, vec![(1, 4)]);
        assert!(st.remote_system_needs_b_and_as());
        assert_eq!(st.acknowledgements().ranges, vec![(0, 0), (5, 5)]);
    }

    #[test]
    fn on_got_datagram_skipped_clamped_and_error() {
        let mut st = SendAcksState::new(576);
        st.on_got_datagram(0, true, false, false, 0, 50);
        // skipped=1999 > 1000 → 截 1000；NAK 插入 dn-1000..dn-1 = 1000..1999
        assert_eq!(
            st.on_got_datagram(2000, true, false, false, 10, 50),
            Some(1000)
        );
        assert_eq!(st.naks().ranges, vec![(1000, 1999)]);
        // 大跳号 > 50000 → OnGotPacket false → None，NAK/ack 不变（oldestUnsentAck 已置）
        let mut st2 = SendAcksState::new(576);
        assert_eq!(st2.on_got_datagram(0, true, false, false, 0, 50), Some(0));
        assert_eq!(st2.on_got_datagram(60000, true, false, false, 10, 50), None);
        assert!(st2.naks().ranges.is_empty());
        assert_eq!(st2.acknowledgements().ranges, vec![(0, 0)]);
        assert_eq!(st2.congestion().get_oldest_unsent_ack(), 10);
    }

    #[test]
    fn send_naks_single_frame_retains_rest() {
        // reset 68 → congestion 40 → maxBits 248；单点区间 40 bits/个 → 5 个/帧
        let mut st = SendAcksState::new(68);
        assert_eq!(st.send_naks(), None);
        for dn in (0..=12u32).step_by(2) {
            let skipped = st
                .on_got_datagram(dn, true, false, false, 0, 50)
                .expect("ok");
            if dn == 0 {
                assert_eq!(skipped, 0);
            } else {
                assert_eq!(skipped, 1);
            }
        }
        assert_eq!(st.naks().ranges.len(), 6);
        let frame = st.send_naks().expect("frame");
        assert!(!frame.is_empty());
        assert_eq!(st.naks().ranges.len(), 1, "装不下的区间保留（源只发一帧）");
        let frame2 = st.send_naks().expect("frame2");
        assert!(!frame2.is_empty());
        assert_eq!(st.naks().ranges.len(), 0);
        assert_eq!(st.send_naks(), None);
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
