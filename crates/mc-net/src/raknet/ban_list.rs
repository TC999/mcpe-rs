//! 源 `raknet/RakPeer.cpp` 的 ban list 状态（PORT-NET-023，L0 golden）：
//!
//! - `BanStruct`（RakPeer.h:773-777）与 `banList`（RakPeer.h:810）；
//! - `AddToBanList`（RakPeer.cpp:1643-1682）；
//! - `RemoveFromBanList`（:1692-1724）；
//! - `ClearBanList`（:1730-1745）；
//! - `IsBanned`（:1763-1846，含过期清理、通配符 `*` 匹配）。
//!
//! `RakNet::TimeMS = uint32_t`（RakNetTime.h:13）。

/// 源 `BanStruct`：`IP`（最多 15 字节，C 字符串）与 `timeout`（0 = 永久）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanEntry {
    pub ip: String,
    /// 源 `RakNet::TimeMS timeout`（0 = infinite）。
    pub timeout: u32,
}

/// 源 `RakPeer::banList`（`DataStructures::List<BanStruct*>`）的行为子集。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BanList {
    entries: Vec<BanEntry>,
}

impl BanList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[BanEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 源 `AddToBanList`（:1643-1682）。
    ///
    /// `IP == 0 || IP[0] == 0 || strlen(IP) > 15` → 忽略；已存在同名 IP → 只更新时间
    /// （`milliseconds == 0 → timeout = 0`，否则 `now + milliseconds`，u32 回绕）；
    /// 否则追加到列表末尾。
    pub fn add(&mut self, ip: &str, milliseconds: u32, now: u32) {
        if ip.is_empty() || ip.len() > 15 {
            return;
        }
        let timeout = if milliseconds == 0 {
            0
        } else {
            now.wrapping_add(milliseconds)
        };
        for entry in self.entries.iter_mut() {
            if entry.ip == ip {
                entry.timeout = timeout;
                return;
            }
        }
        self.entries.push(BanEntry {
            ip: ip.to_string(),
            timeout,
        });
    }

    /// 源 `RemoveFromBanList`（:1692-1724）：
    /// 找到第一个同名条目 → 用末尾元素覆盖该位并弹出末尾（list 顺序改变）。
    pub fn remove(&mut self, ip: &str) {
        if ip.is_empty() || ip.len() > 15 {
            return;
        }
        if let Some(index) = self.entries.iter().position(|e| e.ip == ip) {
            self.entries.swap_remove(index);
        }
    }

    /// 源 `ClearBanList`（:1730-1745）。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 源 `IsBanned`（:1763-1846）。
    ///
    /// `IP == 0 || IP[0] == 0 || strlen(IP) > 15` → false；列表空 → false；
    /// 遍历时先清理过期条目（`timeout > 0 && timeout < now`，用末尾覆盖并 pop，**不递增下标**），
    /// 否则做通配符匹配（`*` 仅在字符不匹配且 ban 串该位为 `*` 时命中）。
    pub fn is_banned(&mut self, ip: &str, now: u32) -> bool {
        if ip.is_empty() || ip.len() > 15 {
            return false;
        }
        if self.entries.is_empty() {
            return false;
        }
        let mut index = 0usize;
        while index < self.entries.len() {
            if self.entries[index].timeout > 0 && self.entries[index].timeout < now {
                // Delete expired ban：末尾覆盖 + pop，不递增 index（源 :1783-1791）
                self.entries.swap_remove(index);
            } else {
                if wildcard_match(&self.entries[index].ip, ip) {
                    return true;
                }
                index += 1;
            }
        }
        false
    }
}

/// 源 `IsBanned` 的字符比较循环（:1794-1836）。
///
/// 以 NUL（`0`）结束比较：字符相等且到串尾（`ip` 的 NUL）→ true；
/// 字符不等时：任一串到 NUL → 不匹配；ban 串该位为 `*` → true；否则不匹配。
fn wildcard_match(ban_ip: &str, ip: &str) -> bool {
    let a = ban_ip.as_bytes();
    let b = ip.as_bytes();
    let mut character_index = 0usize;
    loop {
        let ca = a.get(character_index).copied().unwrap_or(0);
        let cb = b.get(character_index).copied().unwrap_or(0);
        if ca == cb {
            if cb == 0 {
                return true;
            }
            character_index += 1;
        } else {
            if ca == 0 || cb == 0 {
                return false;
            }
            if ca == b'*' {
                return true;
            }
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_update_and_invalid_ip() {
        let mut list = BanList::new();
        list.add("1.2.3.4", 0, 0);
        assert_eq!(
            list.entries(),
            &[BanEntry {
                ip: "1.2.3.4".into(),
                timeout: 0
            }]
        );
        // 空/超长被忽略
        list.add("", 0, 0);
        list.add("1234567890123456", 0, 0);
        assert_eq!(list.len(), 1);
        // 已存在 → 只更新时间
        list.add("1.2.3.4", 1000, 500);
        assert_eq!(list.entries()[0].timeout, 1500);
        assert_eq!(list.len(), 1);
        // 再次 0 → 变永久
        list.add("1.2.3.4", 0, 600);
        assert_eq!(list.entries()[0].timeout, 0);
    }

    #[test]
    fn timed_expiry_and_update() {
        let mut list = BanList::new();
        list.add("1.2.3.4", 1000, 100);
        assert!(list.is_banned("1.2.3.4", 500));
        // timeout == now → 未过期（条件为 timeout < time）
        assert!(list.is_banned("1.2.3.4", 1100));
        // now > timeout → 清理并返回 false
        assert!(!list.is_banned("1.2.3.4", 1101));
        assert!(list.is_empty());
    }

    #[test]
    fn wildcard_matching() {
        let mut list = BanList::new();
        list.add("128.0.0.*", 0, 0);
        assert!(list.is_banned("128.0.0.5", 10));
        assert!(list.is_banned("128.0.0.12", 10));
        assert!(!list.is_banned("128.0.1.5", 10));
        assert!(!list.is_banned("128.0.0.", 10));
        assert!(!list.is_banned("128.0.0", 10));
        // 长度超过 15 的 IP 直接 false（15 字符 "128.0.0.5.6.7.8" 仍会被通配符命中）
        assert!(list.is_banned("128.0.0.5.6.7.8", 10));
        assert!(!list.is_banned("128.0.0.5.6.7.89", 10));
    }

    #[test]
    fn remove_swap_with_last_and_clear() {
        let mut list = BanList::new();
        list.add("1.1.1.1", 0, 0);
        list.add("2.2.2.2", 0, 0);
        list.add("3.3.3.3", 0, 0);
        list.remove("2.2.2.2");
        assert_eq!(
            list.entries()
                .iter()
                .map(|e| e.ip.as_str())
                .collect::<Vec<_>>(),
            vec!["1.1.1.1", "3.3.3.3"]
        );
        list.remove("9.9.9.9");
        assert_eq!(list.len(), 2);
        list.remove("");
        assert_eq!(list.len(), 2);
        list.clear();
        assert!(list.is_empty());
    }

    #[test]
    fn expired_entry_swap_removal_does_not_skip() {
        let mut list = BanList::new();
        list.add("1.1.1.1", 50, 0); // 过期于 now=100
        list.add("2.2.2.2", 0, 0);
        list.add("3.3.3.3", 0, 0);
        assert!(!list.is_banned("9.9.9.9", 100));
        // 1.1.1.1 被末尾（3.3.3.3）覆盖并弹尾；不出错
        assert_eq!(
            list.entries()
                .iter()
                .map(|e| e.ip.as_str())
                .collect::<Vec<_>>(),
            vec!["3.3.3.3", "2.2.2.2"]
        );
        assert!(!list.is_banned("1.1.1.1", 100));
        assert!(list.is_banned("3.3.3.3", 100));
    }
}
