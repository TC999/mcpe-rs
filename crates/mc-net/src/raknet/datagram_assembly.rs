//! 源 `raknet/ReliabilityLayer.cpp` 的 datagram 组包记账（PORT-NET-026，L0 golden）：
//!
//! - `ResetPacketsAndDatagrams`（:3322-3330）；
//! - `PushPacket`（:3332-3353）；
//! - `PushDatagram`（:3355-3376）；
//! - `TagMostRecentPushAsSecondOfPacketPair`（:3378-3387）；
//! - `AckTimeout`（:3298-3303）。
//!
//! 源字段：`packetsToSendThisUpdate` / `packetsToDeallocThisUpdate` /
//! `packetsToSendThisUpdateDatagramBoundaries` / `datagramsToSendThisUpdateIsPair` /
//! `datagramSizesInBytes` / `datagramSizeSoFar` / `allDatagramSizesSoFar`（`BitSize_t = uint32_t`，RakNetTypes.h:89）；
//! `AckTimeout` 中 `RakNet::Time = uint64_t`、`TimeMS = uint32_t`（RakNetTime.h，`__GET_TIME_64BIT == 1`）。

/// 源 `PushPacket` 需要的包字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssembledPacket {
    /// 源 `internalPacket->dataBitLength`（位）。
    pub data_bit_length: u32,
    /// 源 `internalPacket->headerLength`（位）。
    pub header_length: u32,
}

fn bits_to_bytes(bits: u32) -> u32 {
    bits >> 3
}

/// 源 `ReliabilityLayer` 的组包记账状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatagramAssembly {
    /// 源 `packetsToSendThisUpdate`（按推入顺序的包数据）。
    packets: Vec<AssembledPacket>,
    /// 源 `packetsToDeallocThisUpdate`：true = 本次更新后释放（`isReliable == false`）。
    to_dealloc: Vec<bool>,
    /// 源 `packetsToSendThisUpdateDatagramBoundaries`：每个 datagram 结束时 `packets.Size()`。
    boundaries: Vec<u32>,
    /// 源 `datagramsToSendThisUpdateIsPair`。
    is_pair: Vec<bool>,
    /// 源 `datagramSizesInBytes`。
    sizes_in_bytes: Vec<u32>,
    /// 源 `datagramSizeSoFar`（位）。
    datagram_size_so_far: u32,
    /// 源 `allDatagramSizesSoFar`（位）。
    all_datagram_sizes_so_far: u32,
}

impl DatagramAssembly {
    /// 源 `InitializeVariables` 后的零状态（`ResetPacketsAndDatagrams` 的等价初态）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 源 `ResetPacketsAndDatagrams`（:3322-3330）：
    /// 清空 5 个列表并 `datagramSizeSoFar = 0`；**不动** `allDatagramSizesSoFar`。
    pub fn reset_packets_and_datagrams(&mut self) {
        self.packets.clear();
        self.to_dealloc.clear();
        self.boundaries.clear();
        self.is_pair.clear();
        self.sizes_in_bytes.clear();
        self.datagram_size_so_far = 0;
    }

    /// 源 `PushPacket(time, internalPacket, isReliable)`（:3332-3353）。
    ///
    /// `bitsForThisPacket = BYTES_TO_BITS(BITS_TO_BYTES(dataBitLength) + BITS_TO_BYTES(headerLength))`；
    /// `datagramSizeSoFar += ...`；`allDatagramSizesSoFar += ...`；
    /// `packetsToSendThisUpdate.Push(包)`；`packetsToDeallocThisUpdate.Push(isReliable == false)`；
    /// 源最后调用 `congestionManager.OnSendBytes(time, BITS_TO_BYTES(data) + BITS_TO_BYTES(header))` —
    /// 本构建 `CCRackNetSlidingWindow::OnSendBytes` 为空实现（PORT-NET-017 已移植），故不建模。
    pub fn push_packet(&mut self, packet: AssembledPacket, is_reliable: bool) {
        let bytes =
            bits_to_bytes(packet.data_bit_length).wrapping_add(bits_to_bytes(packet.header_length));
        let bits_for_this_packet = bytes.wrapping_shl(3);
        self.datagram_size_so_far = self.datagram_size_so_far.wrapping_add(bits_for_this_packet);
        self.all_datagram_sizes_so_far = self
            .all_datagram_sizes_so_far
            .wrapping_add(bits_for_this_packet);
        self.packets.push(packet);
        self.to_dealloc.push(!is_reliable);
    }

    /// 源 `PushDatagram`（:3355-3376）：仅当 `datagramSizeSoFar > 0` 时
    /// 记录边界（当前包数）、`isPair=false`、`datagramSizesInBytes.push(BITS_TO_BYTES(datagramSizeSoFar))`、
    /// 并将 `datagramSizeSoFar = 0`。
    pub fn push_datagram(&mut self) {
        if self.datagram_size_so_far > 0 {
            self.boundaries.push(self.packets.len() as u32);
            self.is_pair.push(false);
            self.sizes_in_bytes.push(self.datagram_size_so_far >> 3);
            self.datagram_size_so_far = 0;
        }
    }

    /// 源 `TagMostRecentPushAsSecondOfPacketPair`（:3378-3387）：
    /// `isPair.Size() >= 2` 时把最后两个置 true 并返回 true；否则返回 false。
    pub fn tag_most_recent_push_as_second_of_packet_pair(&mut self) -> bool {
        let n = self.is_pair.len();
        if n >= 2 {
            self.is_pair[n - 2] = true;
            self.is_pair[n - 1] = true;
            true
        } else {
            false
        }
    }

    pub fn datagram_size_so_far(&self) -> u32 {
        self.datagram_size_so_far
    }

    pub fn all_datagram_sizes_so_far(&self) -> u32 {
        self.all_datagram_sizes_so_far
    }

    /// 直接置 `allDatagramSizesSoFar`（源 Update 在 :1788/:1875 调 `allDatagramSizesSoFar=0`）。
    pub fn set_all_datagram_sizes_so_far(&mut self, value: u32) {
        self.all_datagram_sizes_so_far = value;
    }

    pub fn packets(&self) -> &[AssembledPacket] {
        &self.packets
    }

    pub fn to_dealloc(&self) -> &[bool] {
        &self.to_dealloc
    }

    pub fn boundaries(&self) -> &[u32] {
        &self.boundaries
    }

    pub fn is_pair(&self) -> &[bool] {
        &self.is_pair
    }

    pub fn sizes_in_bytes(&self) -> &[u32] {
        &self.sizes_in_bytes
    }
}

/// 源 `AckTimeout(RakNet::Time curTime)`（:3298-3303）：
/// `(timeLastDatagramArrived - curTime) > 10000 && curTime - timeLastDatagramArrived > timeoutTime`。
///
/// `RakNet::Time = uint64_t`、`timeLastDatagramArrived/timeoutTime = TimeMS = uint32_t`；
/// 减法在 64 位无符号域（`timeLastDatagramArrived` 提升为 u64），下溢回绕。
pub fn ack_timeout(time_last_datagram_arrived: u32, cur_time: u64, timeout_time: u32) -> bool {
    let tla = time_last_datagram_arrived as u64;
    tla.wrapping_sub(cur_time) > 10000 && cur_time.wrapping_sub(tla) > timeout_time as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(data: u32, header: u32) -> AssembledPacket {
        AssembledPacket {
            data_bit_length: data,
            header_length: header,
        }
    }

    #[test]
    fn push_packet_and_datagram_bookkeeping() {
        let mut a = DatagramAssembly::new();
        a.push_packet(p(160, 24), true); // 20+3 = 23 字节 → 184 位
        assert_eq!(a.datagram_size_so_far(), 184);
        assert_eq!(a.all_datagram_sizes_so_far(), 184);
        assert_eq!(a.packets().len(), 1);
        assert_eq!(a.to_dealloc(), &[false]);
        a.push_packet(p(80, 16), false); // 10+2 = 12 字节 → 96 位
        assert_eq!(a.datagram_size_so_far(), 280);
        assert_eq!(a.all_datagram_sizes_so_far(), 280);
        assert_eq!(a.to_dealloc(), &[false, true]);
        a.push_datagram();
        assert_eq!(a.boundaries(), &[2]);
        assert_eq!(a.is_pair(), &[false]);
        assert_eq!(a.sizes_in_bytes(), &[35]);
        assert_eq!(a.datagram_size_so_far(), 0);
        // dsf==0 时 push_datagram 无效果
        a.push_datagram();
        assert_eq!(a.boundaries(), &[2]);
        assert_eq!(a.sizes_in_bytes(), &[35]);
    }

    #[test]
    fn tag_pair() {
        let mut a = DatagramAssembly::new();
        a.push_packet(p(8, 8), true);
        a.push_datagram();
        assert!(!a.tag_most_recent_push_as_second_of_packet_pair());
        a.push_packet(p(8, 8), true);
        a.push_datagram();
        assert!(a.tag_most_recent_push_as_second_of_packet_pair());
        assert_eq!(a.is_pair(), &[true, true]);
    }

    #[test]
    fn reset_keeps_all_sizes() {
        let mut a = DatagramAssembly::new();
        a.push_packet(p(160, 24), true);
        a.push_datagram();
        a.push_packet(p(8, 8), false);
        a.reset_packets_and_datagrams();
        assert!(a.packets().is_empty());
        assert!(a.to_dealloc().is_empty());
        assert!(a.boundaries().is_empty());
        assert!(a.is_pair().is_empty());
        assert!(a.sizes_in_bytes().is_empty());
        assert_eq!(a.datagram_size_so_far(), 0);
        assert_eq!(
            a.all_datagram_sizes_so_far(),
            200,
            "Reset 不动 allDatagramSizesSoFar"
        );
        assert!(!a.tag_most_recent_push_as_second_of_packet_pair());
    }

    #[test]
    fn zero_length_packet_pushes_nothing_to_datagram() {
        let mut a = DatagramAssembly::new();
        a.push_packet(p(0, 0), true);
        assert_eq!(a.datagram_size_so_far(), 0);
        a.push_datagram();
        assert!(a.boundaries().is_empty());
        assert_eq!(a.packets().len(), 1);
    }

    #[test]
    fn ack_timeout_edges() {
        assert!(ack_timeout(100, 5000, 1000));
        assert!(ack_timeout(100, 96000, 1000));
        assert!(ack_timeout(100, 100000, 1000));
        assert!(ack_timeout(100, 100100, 1000));
        assert!(ack_timeout(100, 200, 50));
        assert!(!ack_timeout(100, 200, 100));
        assert!(ack_timeout(100, 200, 99));
        assert!(!ack_timeout(100000, 96000, 1000));
        assert!(!ack_timeout(100000, 100000, 5000));
        assert!(!ack_timeout(5, 5, 0));
    }
}
