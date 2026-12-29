//! 源 `raknet/ReliabilityLayer.cpp` 的 resend 链表（环形双向链表）+ `unacknowledgedBytes`
//! 记账（PORT-NET-025，L0 golden）。
//!
//! 覆盖：
//! - `MoveToListHead`（:3406-3427）；
//! - `RemoveFromList`（:3429-3449）；
//! - `AddToListTail`（:3451-3473）；
//! - `PopListHead`（:3475-3479）；
//! - `IsResendQueueEmpty`（:3481-3484）；
//! - `InsertPacketIntoResendList`（:3217-3226，忽略 `time`/`firstResend` → 直接 `AddToListTail`）。
//!
//! 源字段：`InternalPacket::resendNext/resendPrev`（`ReliabilityLayer.h`）、`resendLinkedListHead`（:378）、
//! `unacknowledgedBytes`（:529，`uint32_t`）。

/// 进入 resend 链表的包（仅建模链表记账所需字段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResendPacket {
    /// 源 `internalPacket->dataBitLength`（位）。
    pub data_bit_length: u32,
    /// 源 `internalPacket->headerLength`（位；源在 Update :1914 设为 `GetMessageHeaderLengthBits`）。
    pub header_length: u32,
}

#[derive(Debug, Clone)]
struct ResendNode {
    packet: ResendPacket,
    next: Option<usize>,
    prev: Option<usize>,
}

/// 源 `ReliabilityLayer` 的 resend 环形链表 + `unacknowledgedBytes`。
///
/// 包句柄由 `new_packet` 分配；链表操作使用句柄（对应源中的 `InternalPacket*`）。
#[derive(Debug, Clone, Default)]
pub struct ResendList {
    nodes: Vec<ResendNode>,
    head: Option<usize>,
    unacknowledged_bytes: u32,
}

impl ResendList {
    /// 源 `InitializeVariables`：`resendLinkedListHead=0`、`unacknowledgedBytes=0`（:416、:431）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 分配一个尚未入链的包句柄（0 起始）。
    pub fn new_packet(&mut self, packet: ResendPacket) -> usize {
        self.nodes.push(ResendNode {
            packet,
            next: None,
            prev: None,
        });
        self.nodes.len() - 1
    }

    /// 源 `resendLinkedListHead`。
    pub fn head(&self) -> Option<usize> {
        self.head
    }

    /// 源 `unacknowledgedBytes`。
    pub fn unacknowledged_bytes(&self) -> u32 {
        self.unacknowledged_bytes
    }

    /// 源 `IsResendQueueEmpty`（:3481-3484）。
    pub fn is_resend_queue_empty(&self) -> bool {
        self.head.is_none()
    }

    fn bytes_of(&self, id: usize) -> u32 {
        let p = &self.nodes[id].packet;
        (p.header_length.wrapping_add(p.data_bit_length)) >> 3
    }

    /// 源 `AddToListTail(internalPacket, modifyUnacknowledgedBytes)`（:3451-3473）。
    ///
    /// 先按 `BITS_TO_BYTES(headerLength + dataBitLength)` 加 `unacknowledgedBytes`（若 modify），
    /// 然后插入到 head 之前（即链表尾部）。空表时自环并设为 head。
    pub fn add_to_list_tail(&mut self, id: usize, modify_unacknowledged_bytes: bool) {
        if modify_unacknowledged_bytes {
            let bytes = self.bytes_of(id);
            self.unacknowledged_bytes = self.unacknowledged_bytes.wrapping_add(bytes);
        }
        match self.head {
            None => {
                self.nodes[id].next = Some(id);
                self.nodes[id].prev = Some(id);
                self.head = Some(id);
            }
            Some(h) => {
                let hprev = self.nodes[h].prev.expect("head 应已入链");
                self.nodes[id].next = Some(h);
                self.nodes[id].prev = Some(hprev);
                self.nodes[hprev].next = Some(id);
                self.nodes[h].prev = Some(id);
            }
        }
    }

    /// 源 `InsertPacketIntoResendList`（:3217-3226）：忽略 `time`/`firstResend`，调 `AddToListTail`。
    pub fn insert_packet_into_resend_list(
        &mut self,
        id: usize,
        _time: u64,
        _first_resend: bool,
        modify_unacknowledged_bytes: bool,
    ) {
        self.add_to_list_tail(id, modify_unacknowledged_bytes);
    }

    /// 源 `MoveToListHead`（:3406-3427）。
    ///
    /// 已是 head → 直接返回；空表 → 自环并设为 head；否则先从环中摘除再插到 head 之前并置为 head。
    pub fn move_to_list_head(&mut self, id: usize) {
        if self.head == Some(id) {
            return;
        }
        match self.head {
            None => {
                self.nodes[id].next = Some(id);
                self.nodes[id].prev = Some(id);
                self.head = Some(id);
            }
            Some(h) => {
                let (prev, next) = {
                    let n = &self.nodes[id];
                    (n.prev.expect("节点应已入链"), n.next.expect("节点应已入链"))
                };
                self.nodes[prev].next = Some(next);
                self.nodes[next].prev = Some(prev);
                let hprev = self.nodes[h].prev.expect("head 应已入链");
                self.nodes[id].next = Some(h);
                self.nodes[id].prev = Some(hprev);
                self.nodes[hprev].next = Some(id);
                self.nodes[h].prev = Some(id);
                self.head = Some(id);
            }
        }
    }

    /// 源 `RemoveFromList(internalPacket, modifyUnacknowledgedBytes)`（:3429-3449）。
    ///
    /// 从环中摘除；若摘除的是 head → head = 原 next；若 head 仍等于被摘除者（单元素自环）→ head=0；
    /// 若 modify → `unacknowledgedBytes -= BITS_TO_BYTES(headerLength + dataBitLength)`
    /// （源 `RakAssert(unacknowledgedBytes >= bytes)`；Rust 用 wrapping_sub，契约由调用方保证）。
    pub fn remove_from_list(&mut self, id: usize, modify_unacknowledged_bytes: bool) {
        let (prev, next) = match (self.nodes[id].prev, self.nodes[id].next) {
            (Some(p), Some(n)) => (p, n),
            _ => return, // 未入链（源为未定义行为）→ Rust 忽略（安全差异）
        };
        self.nodes[prev].next = Some(next);
        self.nodes[next].prev = Some(prev);
        let new_position = next;
        if self.head == Some(id) {
            self.head = Some(new_position);
        }
        if self.head == Some(id) {
            self.head = None;
        }
        if modify_unacknowledged_bytes {
            let bytes = self.bytes_of(id);
            self.unacknowledged_bytes = self.unacknowledged_bytes.wrapping_sub(bytes);
        }
    }

    /// 源 `PopListHead(modifyUnacknowledgedBytes)`（:3475-3479）。空表：源 `RakAssert` → Rust 无操作。
    pub fn pop_list_head(&mut self, modify_unacknowledged_bytes: bool) {
        if let Some(h) = self.head {
            self.remove_from_list(h, modify_unacknowledged_bytes);
        }
    }

    /// 调试/对拍：从 head 起沿 `resendNext` 的访问顺序（空表 → 空 Vec）。
    pub fn order(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let Some(h) = self.head else {
            return out;
        };
        let mut cur = h;
        for _ in 0..=self.nodes.len() {
            out.push(cur);
            cur = self.nodes[cur].next.expect("节点应已入链");
            if cur == h {
                break;
            }
        }
        out
    }

    /// 调试：单节点 `resendNext` / `resendPrev`。
    pub fn next_of(&self, id: usize) -> Option<usize> {
        self.nodes[id].next
    }

    pub fn prev_of(&self, id: usize) -> Option<usize> {
        self.nodes[id].prev
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkt(data_bits: u32, header_bits: u32) -> ResendPacket {
        ResendPacket {
            data_bit_length: data_bits,
            header_length: header_bits,
        }
    }

    #[test]
    fn add_tail_pop_head_and_unack_bytes() {
        let mut list = ResendList::new();
        let a = list.new_packet(pkt(160, 24)); // 23 字节
        let b = list.new_packet(pkt(80, 16)); // 12 字节
        assert!(list.is_resend_queue_empty());
        list.add_to_list_tail(a, true);
        list.add_to_list_tail(b, true);
        assert_eq!(list.unacknowledged_bytes(), 35);
        assert_eq!(list.order(), vec![a, b]);
        assert!(!list.is_resend_queue_empty());
        list.pop_list_head(true);
        assert_eq!(list.head(), Some(b));
        assert_eq!(list.unacknowledged_bytes(), 12);
        assert_eq!(list.order(), vec![b]);
        list.pop_list_head(true);
        assert!(list.is_resend_queue_empty());
        assert_eq!(list.unacknowledged_bytes(), 0);
        // 空表 pop：无操作
        list.pop_list_head(true);
        assert!(list.is_resend_queue_empty());
    }

    #[test]
    fn move_to_head_reorders() {
        let mut list = ResendList::new();
        let a = list.new_packet(pkt(8, 8));
        let b = list.new_packet(pkt(16, 8));
        let c = list.new_packet(pkt(24, 8));
        list.add_to_list_tail(a, true);
        list.add_to_list_tail(b, true);
        list.add_to_list_tail(c, true);
        assert_eq!(list.order(), vec![a, b, c]);
        list.move_to_list_head(c);
        assert_eq!(list.order(), vec![c, a, b]);
        list.move_to_list_head(a);
        assert_eq!(list.order(), vec![a, c, b]);
        list.move_to_list_head(b);
        assert_eq!(list.order(), vec![b, a, c]);
        // 已是 head → 不变
        list.move_to_list_head(b);
        assert_eq!(list.order(), vec![b, a, c]);
    }

    #[test]
    fn move_to_head_on_empty_list() {
        let mut list = ResendList::new();
        let a = list.new_packet(pkt(8, 8));
        list.move_to_list_head(a);
        assert_eq!(list.head(), Some(a));
        assert_eq!(list.order(), vec![a]);
        // 自环：next/prev 都为自身
        assert_eq!(list.next_of(a), Some(a));
        assert_eq!(list.prev_of(a), Some(a));
        list.remove_from_list(a, false);
        assert!(list.is_resend_queue_empty());
    }

    #[test]
    fn remove_middle_and_single_element() {
        let mut list = ResendList::new();
        let a = list.new_packet(pkt(8, 8));
        let b = list.new_packet(pkt(16, 8));
        let c = list.new_packet(pkt(24, 8));
        list.add_to_list_tail(a, true);
        list.add_to_list_tail(b, true);
        list.add_to_list_tail(c, true);
        assert_eq!(
            list.unacknowledged_bytes(),
            (16 >> 3) + (24 >> 3) + (32 >> 3)
        );
        list.remove_from_list(b, true);
        assert_eq!(list.order(), vec![a, c]);
        assert_eq!(list.unacknowledged_bytes(), 2 + 4);
        // 单元素自环 remove
        list.remove_from_list(a, false);
        assert_eq!(list.order(), vec![c]);
        list.remove_from_list(c, false);
        assert!(list.is_resend_queue_empty());
        assert_eq!(list.head(), None);
        // 未入链 remove：安全忽略
        let d = list.new_packet(pkt(8, 8));
        list.remove_from_list(d, true);
        assert_eq!(list.unacknowledged_bytes(), 6);
    }

    #[test]
    fn insert_packet_ignores_time_and_first_resend() {
        let mut list = ResendList::new();
        let a = list.new_packet(pkt(64, 16)); // 10 字节
        list.insert_packet_into_resend_list(a, 12345, true, true);
        assert_eq!(list.unacknowledged_bytes(), 10);
        assert_eq!(list.head(), Some(a));
        let b = list.new_packet(pkt(32, 8)); // 5 字节
        list.insert_packet_into_resend_list(b, 0, false, false);
        assert_eq!(list.unacknowledged_bytes(), 10);
        assert_eq!(list.order(), vec![a, b]);
    }
}
