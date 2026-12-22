//! 源 `raknet/CCRakNetSlidingWindow.{h,cpp}`（PORT-NET-017，L0 golden）。
//!
//! 本构建 `USE_SLIDING_WINDOW_CONGESTION_CONTROL == 1`（RakNetDefines.h:109-110）→ 启用
//! 滑动窗口拥塞控制：慢启动/拥塞避免的 cwnd/ssThresh 状态机、ACK/NAK/RTO、序号回绕比较。
//! `CC_TIME_TYPE_BYTES == 8`（CCRakNetSlidingWindow.h:43）→ `CCTimeType = uint64_t`、`SYN = 10000`。

/// 源 `CCTimeType`（CCRakNetSlidingWindow.h:45，`CC_TIME_TYPE_BYTES == 8`）。
pub type CCTimeType = u64;
/// 源 `DatagramSequenceNumberType` = `uint24_t`。
pub type DatagramSequenceNumberType = u32;

/// 源 `UNSET_TIME_US`（CCRakNetSlidingWindow.cpp:5）。
const UNSET_TIME_US: f64 = -1.0;
/// 源 `SYN`（:10，`CC_TIME_TYPE_BYTES==8` 分支）。
const SYN: CCTimeType = 10000;
/// 源 `(CCTimeType) UNSET_TIME_US` 的语义化表示（MSVC 下为全 1）。
const UNSET_RTO_AS_CC: CCTimeType = u64::MAX;
/// 源 `uint24_t` 掩码。
const UINT24_MASK: u32 = 0x00FF_FFFF;

fn wrap24(value: u32) -> u32 {
    value & UINT24_MASK
}

/// 源 `RakNet::CCRakNetSlidingWindow`（CCRakNetSlidingWindow.h:54-...）。
#[derive(Debug, Clone, PartialEq)]
pub struct CCRakNetSlidingWindow {
    max_mtu_including_udp_header: u32,
    rtt: f64,
    cwnd: f64,
    ss_thresh: f64,
    oldest_unsent_ack: CCTimeType,
    next_datagram_sequence_number: u32,
    next_congestion_control_block: u32,
    backoff_this_block: bool,
    speed_up_this_block: bool,
    expected_next_sequence_number: u32,
    is_continuous_send: bool,
}

impl Default for CCRakNetSlidingWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl CCRakNetSlidingWindow {
    /// C++ 默认构造不初始化字段（源 :24-26）；Rust 构造给出确定零值，使用前须 `init`。
    pub fn new() -> Self {
        CCRakNetSlidingWindow {
            max_mtu_including_udp_header: 0,
            rtt: 0.0,
            cwnd: 0.0,
            ss_thresh: 0.0,
            oldest_unsent_ack: 0,
            next_datagram_sequence_number: 0,
            next_congestion_control_block: 0,
            backoff_this_block: false,
            speed_up_this_block: false,
            expected_next_sequence_number: 0,
            is_continuous_send: false,
        }
    }

    /// 源 `Init(curTime, maxDatagramPayload)`（:33-47）。
    pub fn init(&mut self, _cur_time: CCTimeType, max_datagram_payload: u32) {
        self.rtt = UNSET_TIME_US;
        self.max_mtu_including_udp_header = max_datagram_payload;
        self.cwnd = max_datagram_payload as f64;
        self.ss_thresh = 0.0;
        self.oldest_unsent_ack = 0;
        self.next_datagram_sequence_number = 0;
        self.next_congestion_control_block = 0;
        self.backoff_this_block = false;
        self.speed_up_this_block = false;
        self.expected_next_sequence_number = 0;
        self.is_continuous_send = false;
    }

    /// 源 `Update(curTime, hasDataToSendOrResend)`（:49-53）：空操作。
    pub fn update(&mut self, _cur_time: CCTimeType, _has_data_to_send_or_resend: bool) {}

    /// 源 `GetRetransmissionBandwidth`（:55-62）：返回 `unacknowledgedBytes`。
    #[allow(clippy::too_many_arguments)]
    pub fn get_retransmission_bandwidth(
        &self,
        _cur_time: CCTimeType,
        _time_since_last_tick: CCTimeType,
        unacknowledged_bytes: u32,
        _is_continuous_send: bool,
    ) -> i32 {
        unacknowledged_bytes as i32
    }

    /// 源 `GetTransmissionBandwidth`（:64-75）。
    pub fn get_transmission_bandwidth(
        &mut self,
        _cur_time: CCTimeType,
        _time_since_last_tick: CCTimeType,
        unacknowledged_bytes: u32,
        is_continuous_send: bool,
    ) -> i32 {
        self.is_continuous_send = is_continuous_send;
        if (unacknowledged_bytes as f64) <= self.cwnd {
            (self.cwnd - unacknowledged_bytes as f64) as i32
        } else {
            0
        }
    }

    /// 源 `ShouldSendACKs(curTime, estimatedTimeToNextTick)`（:77-90）。
    pub fn should_send_acks(
        &self,
        cur_time: CCTimeType,
        _estimated_time_to_next_tick: CCTimeType,
    ) -> bool {
        let rto = self.get_sender_rto_for_ack();
        if rto == UNSET_RTO_AS_CC {
            return true;
        }
        cur_time >= self.oldest_unsent_ack.wrapping_add(SYN)
    }

    /// 源 `GetNextDatagramSequenceNumber`（:92-95）。
    pub fn get_next_datagram_sequence_number(&self) -> DatagramSequenceNumberType {
        self.next_datagram_sequence_number
    }

    /// 源 `GetAndIncrementNextDatagramSequenceNumber`（:97-102）。
    pub fn get_and_increment_next_datagram_sequence_number(
        &mut self,
    ) -> DatagramSequenceNumberType {
        let dsnt = self.next_datagram_sequence_number;
        self.next_datagram_sequence_number =
            wrap24(self.next_datagram_sequence_number.wrapping_add(1));
        dsnt
    }

    /// 源 `OnSendBytes`（:104-108）：空操作。
    pub fn on_send_bytes(&mut self, _cur_time: CCTimeType, _num_bytes: u32) {}

    /// 源 `OnGotPacketPair`（:110-115）：空操作。
    pub fn on_got_packet_pair(
        &mut self,
        _datagram_sequence_number: DatagramSequenceNumberType,
        _size_in_bytes: u32,
        _cur_time: CCTimeType,
    ) {
    }

    /// 源 `OnGotPacket`（:117-150）。
    pub fn on_got_packet(
        &mut self,
        datagram_sequence_number: DatagramSequenceNumberType,
        _is_continuous_send: bool,
        cur_time: CCTimeType,
        _size_in_bytes: u32,
        skipped_message_count: &mut u32,
    ) -> bool {
        if self.oldest_unsent_ack == 0 {
            self.oldest_unsent_ack = cur_time;
        }
        let ds = wrap24(datagram_sequence_number);
        if ds == self.expected_next_sequence_number {
            *skipped_message_count = 0;
            self.expected_next_sequence_number = wrap24(ds.wrapping_add(1));
        } else if Self::greater_than(ds, self.expected_next_sequence_number) {
            *skipped_message_count = wrap24(ds.wrapping_sub(self.expected_next_sequence_number));
            if *skipped_message_count > 1000 {
                if *skipped_message_count > 50000 {
                    return false;
                }
                *skipped_message_count = 1000;
            }
            self.expected_next_sequence_number = wrap24(ds.wrapping_add(1));
        } else {
            *skipped_message_count = 0;
        }
        true
    }

    /// 源 `OnResend`（:152-166）：连续发送且本周期未退避且 `cwnd > MTU*2` → 退避。
    pub fn on_resend(&mut self, _cur_time: CCTimeType) {
        if self.is_continuous_send
            && !self.backoff_this_block
            && self.cwnd > (self.max_mtu_including_udp_header as f64) * 2.0
        {
            self.ss_thresh = self.cwnd / 2.0;
            if self.ss_thresh < self.max_mtu_including_udp_header as f64 {
                self.ss_thresh = self.max_mtu_including_udp_header as f64;
            }
            self.cwnd = self.max_mtu_including_udp_header as f64;
            self.backoff_this_block = true;
        }
    }

    /// 源 `OnNAK`（:168-173）。
    pub fn on_nak(
        &mut self,
        cur_time: CCTimeType,
        _nak_sequence_number: DatagramSequenceNumberType,
    ) {
        self.on_resend(cur_time);
    }

    /// 源 `OnAck`（:175-222）。
    #[allow(clippy::too_many_arguments)]
    pub fn on_ack(
        &mut self,
        _cur_time: CCTimeType,
        rtt: CCTimeType,
        _has_b_and_as: bool,
        _b: f64,
        _as: f64,
        _total_user_data_bytes_acked: f64,
        is_continuous_send: bool,
        sequence_number: DatagramSequenceNumberType,
    ) {
        self.rtt = rtt as f64;
        self.is_continuous_send = is_continuous_send;
        if !is_continuous_send {
            return;
        }
        let is_new_congestion_control_period =
            Self::greater_than(sequence_number, self.next_congestion_control_block);
        if is_new_congestion_control_period {
            self.next_congestion_control_block = self.next_datagram_sequence_number;
            self.backoff_this_block = false;
            self.speed_up_this_block = false;
        }
        let mtu_sq = self
            .max_mtu_including_udp_header
            .wrapping_mul(self.max_mtu_including_udp_header) as f64;
        if self.is_in_slow_start() {
            if self.cwnd < 10000000.0 {
                self.cwnd *= 2.0;
                if self.cwnd > self.ss_thresh && self.ss_thresh != 0.0 {
                    self.cwnd = self.ss_thresh;
                    self.cwnd += mtu_sq / self.cwnd;
                }
            }
        } else if is_new_congestion_control_period {
            self.cwnd += mtu_sq / self.cwnd;
        }
    }

    /// 源 `OnDuplicateAck`（:224-229）。
    pub fn on_duplicate_ack(
        &mut self,
        cur_time: CCTimeType,
        _sequence_number: DatagramSequenceNumberType,
    ) {
        self.on_resend(cur_time);
    }

    /// 源 `OnSendAckGetBAndAS`（:231-238）：`*hasBAndAS = false`（B/AS 不改）。
    pub fn on_send_ack_get_b_and_as(
        &mut self,
        _cur_time: CCTimeType,
        has_b_and_as: &mut bool,
        _b: &mut f64,
        _as: &mut f64,
    ) {
        *has_b_and_as = false;
    }

    /// 源 `OnSendAck`（:240-246）。
    pub fn on_send_ack(&mut self, _cur_time: CCTimeType, _num_bytes: u32) {
        self.oldest_unsent_ack = 0;
    }

    /// 仅用于对拍/诊断观察：源字段 `oldestUnsentAck`。
    pub fn get_oldest_unsent_ack(&self) -> CCTimeType {
        self.oldest_unsent_ack
    }

    /// 源 `OnSendNACK`（:248-253）：空操作。
    pub fn on_send_nack(&mut self, _cur_time: CCTimeType, _num_bytes: u32) {}

    /// 源 `GetRTOForRetransmission`（:255-275；`CC_TIME_TYPE_BYTES==8` 分支）。
    pub fn get_rto_for_retransmission(&self) -> CCTimeType {
        const MAX_THRESHOLD: CCTimeType = 2000000;
        const MIN_THRESHOLD: CCTimeType = 100000;
        if self.rtt == UNSET_TIME_US {
            return MAX_THRESHOLD;
        }
        if self.rtt * 3.0 > MAX_THRESHOLD as f64 {
            return MAX_THRESHOLD;
        }
        if self.rtt * 3.0 < MIN_THRESHOLD as f64 {
            return MIN_THRESHOLD;
        }
        (self.rtt as CCTimeType).wrapping_mul(3)
    }

    /// 源 `SetMTU`。
    pub fn set_mtu(&mut self, bytes: u32) {
        self.max_mtu_including_udp_header = bytes;
    }

    /// 源 `GetMTU`。
    pub fn get_mtu(&self) -> u32 {
        self.max_mtu_including_udp_header
    }

    /// 源 `GetLocalReceiveRate`（:287-292）：恒返回 0。
    pub fn get_local_receive_rate(&self, _current_time: CCTimeType) -> f64 {
        0.0
    }

    /// 源 `GetRTT`（:294-299）。
    pub fn get_rtt(&self) -> f64 {
        if self.rtt == UNSET_TIME_US {
            return 0.0;
        }
        self.rtt
    }

    /// 源 `IsInSlowStart`（protected）：`cwnd <= ssThresh || ssThresh == 0`。
    fn is_in_slow_start(&self) -> bool {
        self.cwnd <= self.ss_thresh || self.ss_thresh == 0.0
    }

    /// 源 `GetIsInSlowStart`：转调 `IsInSlowStart`。
    pub fn get_is_in_slow_start(&self) -> bool {
        self.is_in_slow_start()
    }

    /// 源 `GetCWNDLimit`：恒 0。
    pub fn get_cwnd_limit(&self) -> u32 {
        0
    }

    /// 源 `GreaterThan`（:300-...）：24 位回绕比较。
    pub fn greater_than(a: DatagramSequenceNumberType, b: DatagramSequenceNumberType) -> bool {
        let a = wrap24(a);
        let b = wrap24(b);
        let half_span = UINT24_MASK / 2;
        b != a && wrap24(b.wrapping_sub(a)) > half_span
    }

    /// 源 `LessThan`。
    pub fn less_than(a: DatagramSequenceNumberType, b: DatagramSequenceNumberType) -> bool {
        let a = wrap24(a);
        let b = wrap24(b);
        let half_span = UINT24_MASK / 2;
        b != a && wrap24(b.wrapping_sub(a)) < half_span
    }

    /// 源 `GetBytesPerSecondLimitByCongestionControl`：恒 0。
    pub fn get_bytes_per_second_limit_by_congestion_control(&self) -> u64 {
        0
    }

    /// 源 `GetSenderRTOForACK`（protected，:...）：RTT 未设置 → `(CCTimeType)UNSET_TIME_US`；
    /// 否则 `(CCTimeType)(RTT + SYN)`。
    pub fn get_sender_rto_for_ack(&self) -> CCTimeType {
        if self.rtt == UNSET_TIME_US {
            return UNSET_RTO_AS_CC;
        }
        (self.rtt + SYN as f64) as CCTimeType
    }

    /// 源 `GetLocalSendRate` / `GetLinkCapacityBytesPerSecond` / `GetRemoveReceiveRate`：恒 0。
    pub fn get_local_send_rate(&self) -> f64 {
        0.0
    }
    pub fn get_link_capacity_bytes_per_second(&self) -> f64 {
        0.0
    }
    pub fn get_remove_receive_rate(&self) -> f64 {
        0.0
    }
    /// 源 `GetEstimatedBandwidth`：`GetLinkCapacityBytesPerSecond()*1000000.0` = 0。
    pub fn get_estimated_bandwidth(&self) -> f64 {
        self.get_link_capacity_bytes_per_second() * 1000000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initcc(payload: u32) -> CCRakNetSlidingWindow {
        let mut cc = CCRakNetSlidingWindow::new();
        cc.init(0, payload);
        cc
    }

    #[test]
    fn init_and_bandwidth() {
        let mut cc = initcc(1400);
        assert_eq!(cc.get_mtu(), 1400);
        assert_eq!(cc.get_rtt(), 0.0);
        assert!(cc.get_is_in_slow_start());
        assert_eq!(cc.get_rto_for_retransmission(), 2000000);
        // cwnd = 1400
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 1400);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 500, true), 900);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 1400, true), 0);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 1401, true), 0);
        assert_eq!(cc.get_retransmission_bandwidth(0, 0, 500, true), 500);
    }

    #[test]
    fn slow_start_and_backoff() {
        let mut cc = initcc(1400);
        // ack 新周期 + 连续发送 → cwnd=2800
        cc.on_ack(0, 1000, false, 0.0, 0.0, 0.0, true, 1);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 2800);
        cc.on_ack(0, 1000, false, 0.0, 0.0, 0.0, true, 2);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 5600);
        // OnResend：5600 > 2800 → ssThresh=2800, cwnd=1400
        cc.on_resend(0);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 1400);
        // 本周期已退避，再次 OnResend 无效果
        cc.on_resend(0);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 1400);
        // 新 ack：新周期重置 backoff；cwnd(1400)<=ssThresh(2800) → 慢启动：1400*2=2800；
        // 2800 > ssThresh(2800) 不成立 → 不截断 → 2800
        cc.on_ack(0, 1000, false, 0.0, 0.0, 0.0, true, 3);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 2800);
        // 再次慢启动（2800<=2800）：*2=5600 > ssThresh → 截到 2800，再 +1960000/2800=700 → 3500
        cc.on_ack(0, 1000, false, 0.0, 0.0, 0.0, true, 4);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 3500);
        // 之后非慢启动（3500 > 2800）且新周期：+1960000/3500=560 → 4060
        cc.on_ack(0, 1000, false, 0.0, 0.0, 0.0, true, 5);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 4060);
    }

    #[test]
    fn ack_when_not_continuous_send() {
        let mut cc = initcc(1400);
        cc.on_ack(0, 500, false, 0.0, 0.0, 0.0, false, 1);
        // RTT 更新，但 cwnd 不变
        assert_eq!(cc.get_rtt(), 500.0);
        assert_eq!(cc.get_transmission_bandwidth(0, 0, 0, true), 1400);
    }

    #[test]
    fn on_got_packet_sequence_logic() {
        let mut cc = initcc(1400);
        let mut skipped = 0u32;
        // RTT 未设置时 should_send_acks 恒 true（源：better send right away）
        assert!(cc.should_send_acks(0, 0));
        // 设 RTT（非连续发送不推进 cwnd）
        cc.on_ack(0, 1000, false, 0.0, 0.0, 0.0, false, 0);
        // oldestUnsentAck 0 → 设为 curTime
        assert!(cc.on_got_packet(5, true, 100, 64, &mut skipped));
        assert_eq!(skipped, 5);
        assert!(!cc.should_send_acks(100 + 9999, 0));
        assert!(cc.should_send_acks(100 + 10000, 0));
        // OnSendAck 将 oldestUnsentAck 复位为 0 → cur < SYN 时 false
        cc.on_send_ack(0, 0);
        assert!(!cc.should_send_acks(9999, 0));
        assert!(cc.should_send_acks(10000, 0));
        // 旧包 → skipped 0
        assert!(cc.on_got_packet(5, true, 100, 64, &mut skipped));
        assert_eq!(skipped, 0);
        // clamp >1000 → 1000
        assert!(cc.on_got_packet(3000, true, 100, 64, &mut skipped));
        assert_eq!(skipped, 1000);
        // >50000 → false（不再 clamp），skipped 保留原始差值 = 60000 - 3001
        assert!(!cc.on_got_packet(60000, true, 100, 64, &mut skipped));
        assert_eq!(skipped, 56999);
    }

    #[test]
    fn rto_and_rtt_conversion() {
        let mut cc = initcc(1400);
        cc.on_ack(0, 50000, false, 0.0, 0.0, 0.0, true, 1);
        assert_eq!(cc.get_rto_for_retransmission(), 150000);
        assert_eq!(cc.get_rtt(), 50000.0);
        cc.on_ack(0, 10000, false, 0.0, 0.0, 0.0, true, 2);
        assert_eq!(cc.get_rto_for_retransmission(), 100000); // 30000 < min
        cc.on_ack(0, 1000000, false, 0.0, 0.0, 0.0, true, 3);
        assert_eq!(cc.get_rto_for_retransmission(), 2000000); // 3e6 > max
    }

    #[test]
    fn wrap_comparisons() {
        assert!(!CCRakNetSlidingWindow::greater_than(1, 2));
        assert!(CCRakNetSlidingWindow::greater_than(2, 1));
        assert!(!CCRakNetSlidingWindow::greater_than(1, 1));
        // 回绕：0 视为在 0xFFFFFF 之后 → greater_than(0, 0xFFFFFF)=true，反向 false
        assert!(!CCRakNetSlidingWindow::greater_than(0x00FF_FFFF, 0));
        assert!(CCRakNetSlidingWindow::greater_than(0, 0x00FF_FFFF));
        assert!(CCRakNetSlidingWindow::less_than(1, 2));
        assert!(!CCRakNetSlidingWindow::less_than(2, 1));
        assert!(!CCRakNetSlidingWindow::less_than(1, 1));
    }

    #[test]
    fn misc_accessors() {
        let mut cc = initcc(1400);
        assert_eq!(cc.get_next_datagram_sequence_number(), 0);
        assert_eq!(cc.get_and_increment_next_datagram_sequence_number(), 0);
        assert_eq!(cc.get_and_increment_next_datagram_sequence_number(), 1);
        assert_eq!(cc.get_next_datagram_sequence_number(), 2);
        cc.set_mtu(1200);
        assert_eq!(cc.get_mtu(), 1200);
        assert_eq!(cc.get_cwnd_limit(), 0);
        assert_eq!(cc.get_local_receive_rate(0), 0.0);
        assert_eq!(cc.get_local_send_rate(), 0.0);
        assert_eq!(cc.get_estimated_bandwidth(), 0.0);
        assert_eq!(cc.get_bytes_per_second_limit_by_congestion_control(), 0);
        let mut has = true;
        let mut b = 1.0;
        let mut as_val = 2.0;
        cc.on_send_ack_get_b_and_as(0, &mut has, &mut b, &mut as_val);
        assert!(!has);
        assert_eq!(b, 1.0);
        assert_eq!(as_val, 2.0);
    }
}
