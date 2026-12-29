---
id: PORT-NET-023
title: "RakNet 协议子集阶段 2l：RakPeer ban list 状态（M5，L0 golden）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/raknet/ban_list.rs
  - crates/mc-net/src/raknet/mod.rs
  - crates/mc-net/tests/golden_ban_list.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/ban_list_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-012]
equivalence: L0
estimate: 1d
---

## 1. 目标

ADR-002 阶段 2l：移植 `RakPeer` ban list：`AddToBanList`（RakPeer.cpp:1643-1682）、
`RemoveFromBanList`（:1692-1724）、`ClearBanList`（:1730-1745）、`IsBanned`（:1763-1846）；
`BanStruct`（RakPeer.h:773-777）、`banList`（RakPeer.h:810）、`RakNet::TimeMS = uint32_t`（RakNetTime.h:13）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `add` 校验 | - | IP 为空或 `strlen > 15` | 忽略 | L0 |
| `add` 新条目 | - | IP/ms/now | `timeout = ms==0 ? 0 : now+ms`（u32 回绕）；追加到列表末尾 | L0 |
| `add` 已存在 | 同 IP 条目存在 | - | 仅更新 `timeout`（同上公式），位置不变 | L0 |
| `remove` | 找到首个同 IP | - | 用**末尾元素**覆盖该位并弹尾（列表顺序改变）；否则无效输入/不存在 → 无操作 | L0 |
| `clear` | - | - | 清空列表 | L0 |
| `is_banned` 校验 | - | IP 空或 `strlen > 15`，或列表空 | false | L0 |
| `is_banned` 过期清理 | 条目 `timeout>0 && timeout<now` | - | 末尾覆盖 + 弹尾，**不递增下标**；继续遍历 | L0 |
| `is_banned` 匹配 | - | - | 逐字符（含 NUL）比较：全等到串尾 → true；不等时任一串到 NUL → 不匹配；ban 串该位 `*` → true；否则不匹配 | L0 |

## 3. 源行为笔记

- `RakPeer.cpp:1648-1649`：`if (IP==0 || IP[0]==0 || strlen(IP) > 15) return;`（`remove` 同 :1697-1698，`IsBanned` 返回 false :1769-1770）。
- `AddToBanList`：先顺序查找 `strcmp(IP, banList[index]->IP)==0`：命中 → `timeout = (milliseconds==0) ? 0 : time+milliseconds` 后返回；
  未命中 → 新建条目 `timeout` 同上，`strcpy` IP，`banList.Insert(banStruct)` 追加到末尾。
- `RemoveFromBanList`：找到首个匹配 → `banList[index] = banList[size-1]; RemoveAtIndex(size-1); break;`。
- `IsBanned`：先查空表返回 false；`time = GetTimeMS()`；循环 `while (banListIndex < banList.Size())`：
  过期（`timeout>0 && timeout<time`）→ 末尾覆盖 + 弹尾（**不** `banListIndex++`）；
  否则字符比较循环：相等且 `IP[characterIndex]==0` → true；不等时 `banList[..]->IP[ci]==0 || IP[ci]==0` → break；
  `banList[..]->IP[ci]=='*'` → true；否则 break；循环结束 `banListIndex++`。
- 源使用 `SimpleMutex` 保护列表（线程同步）→ Rust 无锁模型（调用方保证串行）。

## 4. 映射设计

- `crates/mc-net/src/raknet/ban_list.rs`（新）：
  - `BanEntry { ip: String, timeout: u32 }`；
  - `BanList { entries: Vec<BanEntry> }`：`new / add(ip, milliseconds, now) / remove(ip) / clear / is_banned(ip, now) / entries / len / is_empty`；
  - `wildcard_match`（私有）：复刻字符比较循环（NUL 视为 0）。
- golden：`golden_gen.cpp` 新增 `make_ban_list_cases()`（复刻，C++ 侧同样用 `std::string` 模拟 C 字符串），
  操作程序 `a:<ip>,<ms>,<now>` / `rm:<ip>` / `cl` / `q:<ip>,<now>` / `s`（状态 `n=[ip@timeout,...]`）；
  `net/ban_list_cases.json`（8 组程序）；manifest files 188 → **189**。
- 差异：
  - 源 `IP == 0`（空指针）→ Rust `&str` 不可为 null；
  - 源 `SimpleMutex` 锁/解锁 → Rust 无锁；
  - 源 `BanStruct*` 堆分配/free → Rust `Vec<BanEntry>` 拥有所有权；
  - `RakNet::GetTimeMS()` 时间源由调用方传入 `now`（与源中调用顺序一致：add 先取时间）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] add 校验/新条目/更新已存在条目（位置不变）
- [x] remove 用末尾元素覆盖（顺序改变）与无效输入
- [x] 过期清理（`timeout < now` 严格小于）、`timeout==now` 仍有效、0=永久
- [x] 通配符 `*` 匹配与边界（前缀短于 IP、IP 短于前缀、长度 15/16）
- [x] u32 `now+ms` 回绕
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 2l：RakPeer ban list |
| golden | 新增 `net/ban_list_cases.json`（8 组程序）→ files=189；`golden_ban_list` 1/1；共 **20** 个 golden 测试二进制全绿 |
| 单元 | `mc-net --lib` **109/109**（新增 ban_list 5） |
| 关键发现（golden 锁定） | 过期判定是 `timeout < now`（严格小于）；过期删除与 remove 都用末尾覆盖 + 弹尾（列表顺序改变）；过期删除分支不递增下标；`*` 仅在字符不等且 ban 串该位为 `*` 时命中；`now+ms` 为 u32 回绕 |
| confirm | `python tools/golden/verify.py` files=189 |
| 后续 | PORT-NET-024：`RakPeer` 离线消息流程（ProcessOfflineNetworkPacket 主流程）或连接状态机；最后阶段 3 UDP 套接字与主循环 |
