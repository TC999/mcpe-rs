//! 源 `raknet/ReliabilityLayer.cpp` ordered/sequenced 接收投递状态（PORT-NET-022，L0 golden）。
//!
//! 覆盖 `HandleSocketReceiveFromConnectedPlayer` 中的投递判定（ReliabilityLayer.cpp:1207-1379）：
//! - `orderedReadIndex[32]` / `highestSequencedReadIndex[32]` / `heapIndexOffsets[32]`（`uint24_t`）；
//! - `orderingHeaps[32]`（`Heap<reliabilityHeapWeightType, InternalPacket*, false>`，最小堆）；
//! - 既定序号到达（sequenced 按 `IsOlderOrderedPacket` 丢弃迟到包 / ordered 递增并排空堆）；
//! - 更大序号缓存（`weight = hole*1048576 + (sequenced ? sequencingIndex : 1048575)`）；
//! - 过旧包丢弃。

use crate::raknet::reliability::{
    InternalPacket, RELIABLE_ORDERED, RELIABLE_SEQUENCED, UNRELIABLE_SEQUENCED,
};
use crate::raknet::split::is_older_ordered_packet;

/// 源 `NUMBER_OF_ORDERED_STREAMS`（ReliabilityLayer.h:54）。
pub const NUMBER_OF_ORDERED_STREAMS: usize = 32;
/// 源 `1048576`（:1353，`1 << 20`）。
const ORDERING_WEIGHT_SCALE: u64 = 1048576;
const UINT24_MASK: u32 = 0x00FF_FFFF;

fn wrap24(value: u32) -> u32 {
    value & UINT24_MASK
}

/// `process` 的结果（对应源的三条 `goto CONTINUE_SOCKET_DATA_PARSE_LOOP` 与 fallthrough）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderedReceiveAction {
    /// 非 `RELIABLE_ORDERED / RELIABLE_SEQUENCED / UNRELIABLE_SEQUENCED`，本状态机不处理。
    NotHandled,
    /// 投递（1 个或多于 1 个：有序包触发排空；投递内容见 `take_output`）。
    Delivered,
    /// 序号更大 → 压入通道堆缓存。
    Buffered,
    /// 过旧/迟到 → 丢弃（源释放包）。
    Dropped,
}

/// 源 `ReliabilityLayer` 的 ordered/sequenced 接收投递状态。
///
/// `heaps[ch]` 为 `DS_Heap` 规则的最小堆（`isMaxHeap=false`）：元素 `(weight, packet)`。
#[derive(Debug, Clone)]
pub struct OrderedReceiveState {
    ordered_read_index: [u32; NUMBER_OF_ORDERED_STREAMS],
    highest_sequenced_read_index: [u32; NUMBER_OF_ORDERED_STREAMS],
    heap_index_offsets: [u32; NUMBER_OF_ORDERED_STREAMS],
    heaps: Vec<Vec<(u64, InternalPacket)>>,
    output: Vec<InternalPacket>,
}

impl Default for OrderedReceiveState {
    fn default() -> Self {
        Self::new()
    }
}

impl OrderedReceiveState {
    /// 源 `InitializeVariables`（:376-377、:379）：三个数组清零；堆空。
    pub fn new() -> Self {
        OrderedReceiveState {
            ordered_read_index: [0; NUMBER_OF_ORDERED_STREAMS],
            highest_sequenced_read_index: [0; NUMBER_OF_ORDERED_STREAMS],
            heap_index_offsets: [0; NUMBER_OF_ORDERED_STREAMS],
            heaps: (0..NUMBER_OF_ORDERED_STREAMS).map(|_| Vec::new()).collect(),
            output: Vec::new(),
        }
    }

    pub fn ordered_read_index(&self, channel: usize) -> u32 {
        self.ordered_read_index[channel]
    }

    pub fn highest_sequenced_read_index(&self, channel: usize) -> u32 {
        self.highest_sequenced_read_index[channel]
    }

    pub fn heap_index_offset(&self, channel: usize) -> u32 {
        self.heap_index_offsets[channel]
    }

    pub fn heap_len(&self, channel: usize) -> usize {
        self.heaps[channel].len()
    }

    pub fn heap_peek_weight(&self, channel: usize) -> Option<u64> {
        self.heaps[channel].first().map(|&(w, _)| w)
    }

    pub fn output_len(&self) -> usize {
        self.output.len()
    }

    /// 取出已投递的包（源 `outputQueue.Push` 的结果）。
    pub fn take_output(&mut self) -> Vec<InternalPacket> {
        std::mem::take(&mut self.output)
    }

    fn heap_push(&mut self, ch: usize, weight: u64, packet: InternalPacket) {
        // 源 DS_Heap::Push（isMaxHeap=false）：父 > 新权重才交换
        let heap = &mut self.heaps[ch];
        heap.push((weight, packet));
        let mut current = heap.len() - 1;
        while current != 0 {
            let parent = (current - 1) / 2;
            if heap[parent].0 > weight {
                heap.swap(current, parent);
                current = parent;
            } else {
                break;
            }
        }
    }

    fn heap_pop(&mut self, ch: usize) -> (u64, InternalPacket) {
        // 源 DS_Heap::Pop（isMaxHeap=false）：末元素上移，currentWeight = 被下沉元素权重
        let heap = &mut self.heaps[ch];
        let return_value = heap[0].clone();
        let last = heap.len() - 1;
        heap.swap(0, last);
        heap.pop();
        if heap.is_empty() {
            return return_value;
        }
        let mut current = 0usize;
        let current_weight = heap[0].0;
        loop {
            let left = current * 2 + 1;
            let right = current * 2 + 2;
            if left >= heap.len() {
                break;
            }
            if right >= heap.len() {
                if current_weight > heap[left].0 {
                    heap.swap(left, current);
                }
                break;
            }
            if heap[left].0 >= current_weight && heap[right].0 >= current_weight {
                break;
            }
            if heap[left].0 < heap[right].0 {
                heap.swap(left, current);
                current = left;
            } else {
                heap.swap(right, current);
                current = right;
            }
        }
        return_value
    }

    /// 源 `HandleSocketReceiveFromConnectedPlayer` 的 :1207-1379 投递判定。
    ///
    /// 注意：源在此之前已由 corrupt orderingChannel 检查保证 `orderingChannel < 32`；
    /// Rust 对越界 channel 返回 `Dropped`（安全差异）。
    pub fn process(&mut self, packet: InternalPacket) -> OrderedReceiveAction {
        let reliability = packet.reliability;
        if !matches!(
            reliability,
            RELIABLE_SEQUENCED | UNRELIABLE_SEQUENCED | RELIABLE_ORDERED
        ) {
            return OrderedReceiveAction::NotHandled;
        }
        let ch = packet.ordering_channel as usize;
        if ch >= NUMBER_OF_ORDERED_STREAMS {
            return OrderedReceiveAction::Dropped;
        }

        if packet.ordering_index == self.ordered_read_index[ch] {
            if matches!(reliability, RELIABLE_SEQUENCED | UNRELIABLE_SEQUENCED) {
                // 是 sequenced 类
                if !is_older_ordered_packet(
                    packet.sequencing_index,
                    self.highest_sequenced_read_index[ch],
                ) {
                    // 期望值或更高 → 更新 highest 并投递
                    self.highest_sequenced_read_index[ch] = wrap24(packet.sequencing_index);
                    self.output.push(packet);
                    OrderedReceiveAction::Delivered
                } else {
                    // 低于已知最高值 → 丢弃
                    OrderedReceiveAction::Dropped
                }
            } else {
                // RELIABLE_ORDERED：立即投递，递增 orderedReadIndex，清 highest
                self.output.push(packet);
                self.ordered_read_index[ch] = wrap24(self.ordered_read_index[ch].wrapping_add(1));
                self.highest_sequenced_read_index[ch] = 0;
                // 从堆排出直到顺序断裂
                while self.heaps[ch]
                    .first()
                    .map(|(_, p)| p.ordering_index == self.ordered_read_index[ch])
                    .unwrap_or(false)
                {
                    let (_, popped) = self.heap_pop(ch);
                    self.output.push(popped.clone());
                    if popped.reliability == RELIABLE_ORDERED {
                        self.ordered_read_index[ch] =
                            wrap24(self.ordered_read_index[ch].wrapping_add(1));
                    } else {
                        self.highest_sequenced_read_index[ch] = wrap24(popped.sequencing_index);
                    }
                }
                OrderedReceiveAction::Delivered
            }
        } else if !is_older_ordered_packet(packet.ordering_index, self.ordered_read_index[ch]) {
            // orderingIndex 更大 → 缓存入堆
            if self.heaps[ch].is_empty() {
                self.heap_index_offsets[ch] = self.ordered_read_index[ch];
            }
            let ordered_hole_count = wrap24(
                packet
                    .ordering_index
                    .wrapping_sub(self.heap_index_offsets[ch]),
            ) as u64;
            let mut weight = ordered_hole_count.wrapping_mul(ORDERING_WEIGHT_SCALE);
            if matches!(reliability, RELIABLE_SEQUENCED | UNRELIABLE_SEQUENCED) {
                weight = weight.wrapping_add(wrap24(packet.sequencing_index) as u64);
            } else {
                weight = weight.wrapping_add(ORDERING_WEIGHT_SCALE - 1);
            }
            self.heap_push(ch, weight, packet);
            OrderedReceiveAction::Buffered
        } else {
            // 过旧 → 丢弃
            OrderedReceiveAction::Dropped
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkt(rel: u8, chan: u8, oi: u32, si: u32, tag: u8) -> InternalPacket {
        InternalPacket {
            reliability: rel,
            ordering_channel: chan,
            ordering_index: oi,
            sequencing_index: si,
            data: vec![tag],
            ..Default::default()
        }
    }

    fn tags(out: Vec<InternalPacket>) -> Vec<u8> {
        out.into_iter().map(|p| p.data[0]).collect()
    }

    #[test]
    fn ordered_in_order_and_drain() {
        let mut st = OrderedReceiveState::new();
        // 先缓存 oi=1, oi=2
        assert_eq!(
            st.process(pkt(3, 0, 1, 0, 1)),
            OrderedReceiveAction::Buffered
        );
        assert_eq!(
            st.process(pkt(3, 0, 2, 0, 2)),
            OrderedReceiveAction::Buffered
        );
        assert_eq!(st.heap_len(0), 2);
        assert_eq!(st.take_output().len(), 0);
        // oi=0 到达 → 投递自己 + 排空 1,2
        assert_eq!(
            st.process(pkt(3, 0, 0, 0, 0)),
            OrderedReceiveAction::Delivered
        );
        assert_eq!(tags(st.take_output()), vec![0, 1, 2]);
        assert_eq!(st.ordered_read_index(0), 3);
        assert_eq!(st.heap_len(0), 0);
        // 过旧 oi=1 → 丢弃
        assert_eq!(
            st.process(pkt(3, 0, 1, 0, 9)),
            OrderedReceiveAction::Dropped
        );
    }

    #[test]
    fn sequenced_delivery_and_late_drop() {
        let mut st = OrderedReceiveState::new();
        assert_eq!(
            st.process(pkt(4, 0, 0, 5, 1)),
            OrderedReceiveAction::Delivered
        );
        assert_eq!(st.highest_sequenced_read_index(0), 5);
        // 迟到 sequenced（si=4 < 5）→ 丢弃
        assert_eq!(
            st.process(pkt(4, 0, 0, 4, 2)),
            OrderedReceiveAction::Dropped
        );
        assert_eq!(
            st.process(pkt(4, 0, 0, 6, 3)),
            OrderedReceiveAction::Delivered
        );
        assert_eq!(st.highest_sequenced_read_index(0), 6);
        assert_eq!(tags(st.take_output()), vec![1, 3]);
    }

    #[test]
    fn sequenced_buffered_drained_by_ordered() {
        let mut st = OrderedReceiveState::new();
        // oi=1 的 sequenced 两片（不同 sequencingIndex），缓存在堆
        assert_eq!(
            st.process(pkt(1, 0, 1, 2, 12)),
            OrderedReceiveAction::Buffered
        );
        assert_eq!(
            st.process(pkt(4, 0, 1, 1, 11)),
            OrderedReceiveAction::Buffered
        );
        assert_eq!(st.heap_len(0), 2);
        // 权重：si=1 < si=2
        assert_eq!(st.heap_peek_weight(0), Some(1048576 + 1));
        // oi=0 的 ordered 到达 → 投递自己 + 排空 si=1,2
        assert_eq!(
            st.process(pkt(3, 0, 0, 0, 10)),
            OrderedReceiveAction::Delivered
        );
        assert_eq!(tags(st.take_output()), vec![10, 11, 12]);
        // 排空过程不走 orderedReadIndex（pop 的不是 RELIABLE_ORDERED）
        assert_eq!(st.ordered_read_index(0), 1);
        assert_eq!(st.highest_sequenced_read_index(0), 2);
    }

    #[test]
    fn not_handled_and_channel_oob() {
        let mut st = OrderedReceiveState::new();
        assert_eq!(
            st.process(pkt(0, 0, 0, 0, 1)),
            OrderedReceiveAction::NotHandled
        );
        assert_eq!(
            st.process(pkt(3, 32, 0, 0, 1)),
            OrderedReceiveAction::Dropped
        );
        assert_eq!(st.heap_len(0), 0);
    }
}
