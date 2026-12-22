//! 源 `raknet/ReliabilityLayer.cpp` 发送侧状态子集（PORT-NET-020，L0 golden）：
//!
//! - `Send` 对 `orderedWriteIndex` / `sequencedWriteIndex`（32 通道，`OrderingIndexType = uint24_t`）
//!   的赋值（:1528-1560）与参数修正（:1460-1467，仅 reliability / orderingChannel 部分）；
//! - `outgoingPacketBuffer`（`DS_Heap.h` 最小堆，`isMaxHeap == false`）+ `InitHeapWeights` /
//!   `GetNextWeight`（:3793-3816）；`reliabilityHeapWeightType = uint64_t`（ReliabilityLayer.h:62）。

use crate::raknet::reliability::{
    RELIABLE, RELIABLE_ORDERED, RELIABLE_ORDERED_WITH_ACK_RECEIPT, RELIABLE_SEQUENCED,
    UNRELIABLE_SEQUENCED,
};

/// 源 `NUMBER_OF_ORDERED_STREAMS`（ReliabilityLayer.h:54）= 32。
pub const NUMBER_OF_ORDERED_STREAMS: usize = 32;
/// 源 `NUMBER_OF_PRIORITIES`（PacketPriority.h）= 4。
pub const NUMBER_OF_PRIORITIES: usize = 4;
const UINT24_MASK: u32 = 0x00FF_FFFF;

fn wrap24(value: u32) -> u32 {
    value & UINT24_MASK
}

/// 源 `Send`（:1528-1560）对 `orderingChannel` / `orderingIndex` / `sequencingIndex` 的赋值结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SendWriteIndices {
    /// 是否执行了 `internalPacket->orderingChannel = orderingChannel`（仅 sequenced/ordered 类）。
    pub sets_ordering_channel: bool,
    /// `Some` = 赋值；`None` = 源不赋值（保持包内原值）。
    pub ordering_index: Option<u32>,
    /// `Some` = 赋值；`None` = 源不赋值。
    pub sequencing_index: Option<u32>,
}

/// 源 `orderedWriteIndex[NUMBER_OF_ORDERED_STREAMS]` / `sequencedWriteIndex[...]` 状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderingWriteState {
    ordered_write_index: [u32; NUMBER_OF_ORDERED_STREAMS],
    sequenced_write_index: [u32; NUMBER_OF_ORDERED_STREAMS],
}

impl Default for OrderingWriteState {
    fn default() -> Self {
        Self::new()
    }
}

impl OrderingWriteState {
    /// 源 `InitializeVariables`（:374-375）：两个数组清零。
    pub fn new() -> Self {
        OrderingWriteState {
            ordered_write_index: [0; NUMBER_OF_ORDERED_STREAMS],
            sequenced_write_index: [0; NUMBER_OF_ORDERED_STREAMS],
        }
    }

    /// 源 `Send` 的参数修正（:1466-1467）：`orderingChannel >= 32 → 0`；
    /// 本函数同时复刻 :1460-1461 的 reliability 修正（`> 7 → RELIABLE`）。
    fn fix_reliability(reliability: u8) -> u8 {
        if reliability > RELIABLE_ORDERED_WITH_ACK_RECEIPT {
            RELIABLE
        } else {
            reliability
        }
    }

    fn fix_channel(ordering_channel: u8) -> usize {
        if (ordering_channel as usize) >= NUMBER_OF_ORDERED_STREAMS {
            0
        } else {
            ordering_channel as usize
        }
    }

    /// 源 `Send`（:1528-1560）：
    ///
    /// - `RELIABLE_SEQUENCED` / `UNRELIABLE_SEQUENCED`：`orderingChannel=ch`，
    ///   `orderingIndex = orderedWriteIndex[ch]`（**不递增**），
    ///   `sequencingIndex = sequencedWriteIndex[ch]++`；
    /// - `RELIABLE_ORDERED` / `RELIABLE_ORDERED_WITH_ACK_RECEIPT`：`orderingChannel=ch`，
    ///   `orderingIndex = orderedWriteIndex[ch]++`，`sequencedWriteIndex[ch] = 0`（无 sequencingIndex 赋值）；
    /// - 其他 reliability：不赋值。
    pub fn assign(&mut self, reliability: u8, ordering_channel: u8) -> SendWriteIndices {
        let reliability = Self::fix_reliability(reliability);
        let ch = Self::fix_channel(ordering_channel);
        match reliability {
            RELIABLE_SEQUENCED | UNRELIABLE_SEQUENCED => {
                let ordering_index = self.ordered_write_index[ch];
                let sequencing_index = self.sequenced_write_index[ch];
                self.sequenced_write_index[ch] = wrap24(sequencing_index.wrapping_add(1));
                SendWriteIndices {
                    sets_ordering_channel: true,
                    ordering_index: Some(ordering_index),
                    sequencing_index: Some(sequencing_index),
                }
            }
            RELIABLE_ORDERED | RELIABLE_ORDERED_WITH_ACK_RECEIPT => {
                let ordering_index = self.ordered_write_index[ch];
                self.ordered_write_index[ch] = wrap24(ordering_index.wrapping_add(1));
                self.sequenced_write_index[ch] = 0;
                SendWriteIndices {
                    sets_ordering_channel: true,
                    ordering_index: Some(ordering_index),
                    sequencing_index: None,
                }
            }
            _ => SendWriteIndices::default(),
        }
    }

    pub fn ordered_write_index(&self, channel: usize) -> u32 {
        self.ordered_write_index[channel]
    }

    pub fn sequenced_write_index(&self, channel: usize) -> u32 {
        self.sequenced_write_index[channel]
    }
}

/// 源 `outgoingPacketBuffer`（`DS_Heap<reliabilityHeapWeightType, InternalPacket*, false>`）
/// 的最小堆 + `outgoingPacketBufferNextWeights` 权重分配状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingPacketBuffer {
    /// (weight, priority) 的二叉最小堆；堆内仅需 weight 与 packet 的 priority（`GetNextWeight` 读 `Peek()->priority`）。
    heap: Vec<(u64, u8)>,
    next_weights: [u64; NUMBER_OF_PRIORITIES],
    /// 源 `Heap::optimizeNextSeriesPush`（DS_Heap.h:58）。
    optimize_next_series_push: bool,
}

impl Default for OutgoingPacketBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl OutgoingPacketBuffer {
    /// 源 `InitializeVariables` 中调用 `InitHeapWeights`（:433）后的初始状态。
    pub fn new() -> Self {
        OutgoingPacketBuffer {
            heap: Vec::new(),
            next_weights: Self::base_weights(),
            optimize_next_series_push: false,
        }
    }

    /// 源 `InitHeapWeights`（:3793-3797）：`(1<<p)*p + p`（p = 0..3 → 0, 3, 10, 27）。
    fn base_weights() -> [u64; NUMBER_OF_PRIORITIES] {
        let mut w = [0u64; NUMBER_OF_PRIORITIES];
        for (p, slot) in w.iter_mut().enumerate() {
            let p64 = p as u64;
            *slot = (1u64 << p64).wrapping_mul(p64).wrapping_add(p64);
        }
        w
    }

    /// 源 `InitHeapWeights(void)`。
    pub fn init_heap_weights(&mut self) {
        self.next_weights = Self::base_weights();
    }

    /// 源 `GetNextWeight(int priorityLevel)`（:3799-3816）。
    ///
    /// 注意源在堆为空时先取 `next = nextWeights[p]`，再 `InitHeapWeights()` 重置数组后返回该 `next`
    /// （不是重置后的基值，golden 锁定此行为）。
    pub fn get_next_weight(&mut self, priority_level: usize) -> u64 {
        let mut next = self.next_weights[priority_level];
        if !self.heap.is_empty() {
            let (weight, peek_pl) = self.heap[0];
            let peek_pl = peek_pl as u64;
            let min = weight
                .wrapping_sub((1u64 << peek_pl).wrapping_mul(peek_pl))
                .wrapping_add(peek_pl);
            let p = priority_level as u64;
            let base = (1u64 << p).wrapping_mul(p).wrapping_add(p);
            if next < min {
                next = min.wrapping_add(base);
            }
            self.next_weights[priority_level] = next
                .wrapping_add((1u64 << p).wrapping_mul(p + 1))
                .wrapping_add(p);
        } else {
            self.init_heap_weights();
        }
        next
    }

    /// 源 `Heap::Push`（DS_Heap.h:121-154，`isMaxHeap == false`：父 > 子则交换）。
    pub fn push(&mut self, weight: u64, priority: u8) {
        self.heap.push((weight, priority));
        let mut current = self.heap.len() - 1;
        while current != 0 {
            let parent = (current - 1) / 2;
            if self.heap[parent].0 > weight {
                self.heap.swap(current, parent);
                current = parent;
            } else {
                break;
            }
        }
    }

    /// 源 `Heap::StartSeries`（DS_Heap.h:42）：`optimizeNextSeriesPush=false`。
    pub fn start_series(&mut self) {
        self.optimize_next_series_push = false;
    }

    /// 源 `Heap::PushSeries`（DS_Heap.h:74-119，`isMaxHeap == false`）：
    /// 未优化时从 `Parent(Size())` 到 `Size()-1` 逐个检查 `weight < heap[i].weight`，任一成立则退回 `Push`；
    /// 否则直接追加到末尾并置 `optimizeNextSeriesPush=true`。优化状态下直接追加。
    pub fn push_series(&mut self, weight: u64, priority: u8) {
        if !self.optimize_next_series_push {
            let current_index = self.heap.len();
            if current_index > 0 {
                let mut parent_index = (current_index - 1) / 2;
                while parent_index < current_index {
                    if weight < self.heap[parent_index].0 {
                        self.push(weight, priority);
                        return;
                    }
                    parent_index += 1;
                }
            }
            self.heap.push((weight, priority));
            self.optimize_next_series_push = true;
        } else {
            self.heap.push((weight, priority));
        }
    }

    /// 源 `Heap::PeekWeight`（堆顶权重）。
    pub fn peek_weight(&self) -> Option<u64> {
        self.heap.first().map(|&(w, _)| w)
    }

    /// 源 `Heap::Peek()->priority`：堆顶元素的 priority。
    pub fn peek_priority(&self) -> Option<u8> {
        self.heap.first().map(|&(_, p)| p)
    }

    /// 源 `Heap::Pop`（DS_Heap.h:156-231，`isMaxHeap == false`）；返回 (weight, priority)。
    pub fn pop(&mut self) -> Option<(u64, u8)> {
        if self.heap.is_empty() {
            return None;
        }
        let return_value = self.heap[0];
        let last = self.heap.len() - 1;
        self.heap.swap(0, last);
        self.heap.pop();
        if self.heap.is_empty() {
            return Some(return_value);
        }
        let mut current = 0usize;
        let current_weight = self.heap[0].0;
        loop {
            let left = current * 2 + 1;
            let right = current * 2 + 2;
            if left >= self.heap.len() {
                break;
            }
            if right >= self.heap.len() {
                if current_weight > self.heap[left].0 {
                    self.heap.swap(left, current);
                }
                break;
            }
            if self.heap[left].0 >= current_weight && self.heap[right].0 >= current_weight {
                break;
            }
            if self.heap[left].0 < self.heap[right].0 {
                self.heap.swap(left, current);
                current = left;
            } else {
                self.heap.swap(right, current);
                current = right;
            }
        }
        Some(return_value)
    }

    /// 堆大小。
    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// 源 `Heap::Clear`。
    pub fn clear(&mut self) {
        self.heap.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordering_write_state_sequenced_and_ordered() {
        let mut s = OrderingWriteState::new();
        // sequenced：orderingIndex 不递增，sequencingIndex++
        let r = s.assign(RELIABLE_SEQUENCED, 0);
        assert_eq!(
            r,
            SendWriteIndices {
                sets_ordering_channel: true,
                ordering_index: Some(0),
                sequencing_index: Some(0)
            }
        );
        let r = s.assign(RELIABLE_SEQUENCED, 0);
        assert_eq!(r.ordering_index, Some(0));
        assert_eq!(r.sequencing_index, Some(1));
        // ordered：orderingIndex++，sequenced 归零（且不赋 sequencingIndex）
        let r = s.assign(RELIABLE_ORDERED, 0);
        assert_eq!(r.ordering_index, Some(0));
        assert_eq!(r.sequencing_index, None);
        assert_eq!(s.sequenced_write_index(0), 0);
        let r = s.assign(RELIABLE_ORDERED_WITH_ACK_RECEIPT, 0);
        assert_eq!(r.ordering_index, Some(1));
        assert_eq!(s.ordered_write_index(0), 2);
        // sequenced 继续：orderingIndex 取当前 orderedWriteIndex（2）
        let r = s.assign(UNRELIABLE_SEQUENCED, 0);
        assert_eq!(r.ordering_index, Some(2));
        assert_eq!(r.sequencing_index, Some(0));
        // 非 sequenced/ordered：不赋值
        let r = s.assign(RELIABLE, 3);
        assert_eq!(r, SendWriteIndices::default());
        // channel >= 32 → 修正为 0
        let r = s.assign(RELIABLE_ORDERED, 32);
        assert_eq!(r.ordering_index, Some(2));
        assert_eq!(s.ordered_write_index(0), 3);
        // reliability > 7 → 修正为 RELIABLE（不赋值）
        let r = s.assign(9, 0);
        assert_eq!(r, SendWriteIndices::default());
    }

    #[test]
    fn heap_weights_empty_and_basic() {
        let mut buf = OutgoingPacketBuffer::new();
        // 堆空：返回 next 并重置权重数组
        assert_eq!(buf.get_next_weight(0), 0);
        assert_eq!(buf.get_next_weight(0), 0);
        assert_eq!(buf.get_next_weight(1), 3);
        assert_eq!(buf.get_next_weight(2), 10);
        assert_eq!(buf.get_next_weight(3), 27);
        // push 后再取
        buf.push(0, 0);
        // next=weights[0]=0；堆顶 (0,0)：min = 0 - 0 + 0 = 0；next < min 否；
        // weights[0] = 0 + (1<<0)*(0+1)+0 = 1
        assert_eq!(buf.get_next_weight(0), 0);
        assert_eq!(buf.get_next_weight(0), 1);
    }

    #[test]
    fn heap_push_pop_min_order() {
        let mut buf = OutgoingPacketBuffer::new();
        buf.push(5, 1);
        buf.push(3, 0);
        buf.push(9, 2);
        buf.push(3, 3);
        assert_eq!(buf.peek_weight(), Some(3));
        // 相等权重：堆顶为 (3,0) 还是 (3,3) 取决 push 稳定交换（不交换等值）→ 先入的 (3,0) 在堆顶
        assert_eq!(buf.peek_priority(), Some(0));
        assert_eq!(buf.pop(), Some((3, 0)));
        assert_eq!(buf.pop(), Some((3, 3)));
        assert_eq!(buf.pop(), Some((5, 1)));
        assert_eq!(buf.pop(), Some((9, 2)));
        assert_eq!(buf.pop(), None);
        assert!(buf.is_empty());
    }

    #[test]
    fn get_next_weight_uses_peek_priority() {
        let mut buf = OutgoingPacketBuffer::new();
        buf.push(5, 3);
        buf.push(3, 1); // 堆顶 (3,1)
                        // next = weights[2] = 10；min = 3 - (1<<1)*1 + 1 = 2；10 < 2 否；
                        // weights[2] = 10 + (1<<2)*(2+1)+2 = 10+12+2 = 24
        assert_eq!(buf.get_next_weight(2), 10);
        // push 一个更小的权重让堆顶变化
        buf.push(1, 0);
        // next = weights[2] = 24；peek (1,0)：min = 1 - 0 + 0 = 1；24 < 1 否；
        // weights[2] = 24 + 14 = 38
        assert_eq!(buf.get_next_weight(2), 24);
    }
}
