---
id: PORT-NET-002
title: "包 codec 第一批（PacketUtil + 13 个包，M5）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/packet.rs
  - crates/mc-net/src/lib.rs
  - crates/mc-net/tests/golden_packet.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/net/packet_cases.json
  - tests/golden/manifest.json
depends_on: [PORT-NET-001]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

在 PORT-NET-001 的 `BitStream` 之上移植第一批包 codec 与 `PacketUtil`：
包 id 表（`MinecraftPacketIds` + `ID_USER_PACKET_ENUM`）、旋转/物品实例编解码、
13 个包的 `write`/`read`，并以 golden 做字节级对拍。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 包 id | - | 常量 | `ID_USER_PACKET_ENUM=129`，`PACKET_* 0..53`，`END_ID=54` | L0 |
| 包 id 写出 | 空流 | 任意包 `write` | 首字节 = `129 + PACKET_X`（如 LOGIN=130 `0x82`） | L0 |
| `read` 起点 | payload | 已剥去首字节的流 | 不读包 id，直接从字段开始（源 `data+1`） | L0 |
| `PacketUtil::Rot_degreesToChar` | - | 角度 f32 | `(signed char)(rot/360*256)`（180° → -128，-90° → -64） | L1 |
| `PacketUtil::Rot_charToDegrees` | - | i8 | `(float)rot/256*360` | L1 |
| `writeItemInstance` | - | ItemInstance | `short id; uchar count; short aux`（截断同源） | L0 |
| `readItemInstance` | 流 | 4+2 字节 | `ItemInstance(id,count,aux)` | L0 |
| 13 个包 write | - | 样本字段 | 字节 + 位数与 C++ 逐位一致 | L0 |
| 13 个包 read | payload | 样本字节 | 字段值一致；读取失败保留默认值 | L0 |
| Login 旧格式 | 仅名字的 payload | `LoginPacket::read` | 名字读出，版本字段保持默认 `-1` | L0 |
| Chat 字符串 | - | `Write(message.c_str())` / `Read(char*)` | `u16` 长度 + 对齐字节；`l==0` 时 char* 版**不对齐**（RakString 版对齐） | L0 |

## 3. 源行为笔记

- `Packet.h:8-80`：`MinecraftPacketIds` 枚举顺序（含注释掉的 `PACKET_PRELOGIN` 等不计）；
  `PACKET_END_ID = 54`；`ID_USER_PACKET_ENUM = 129`（`raknet/MessageIdentifiers.h`）。
- `RakNetInstance.cpp:177-233`：首个字节是包 id；`activeBitStream = data+1, length-1`；
  `createPacket(id)` 按 `id - ID_USER_PACKET_ENUM` 分派；`packet->read(&activeBitStream)`。
- 各包 `write/read` 字段顺序与类型（逐包锚点）：
  - LoginPacket.h:26-44：RakString name；int ver；int lowest；read 仅当 `unread>0` 读版本；
  - LoginStatusPacket.h:21-30：int status；常量 Success=0/Failed_ClientOld=1/Failed_ServerOld=2；
  - ReadyPacket.h:23-32：char type；常量 0/1/2；
  - MessagePacket.h:21-31：RakString message；
  - SetTimePacket.h:17-26：`long time`（Windows/Android 4 字节）；
  - AnimatePacket.h:26-38：char action 在前，int entityId 在后；Swing=1/WakeUp=3；
  - ChatPacket.h:22-31：`Write(message.c_str())`（RakString::Serialize）；
    `Read(char*)` → `RakString::Deserialize(char*, bs)`（l==0 不对齐）；MAX_LENGTH=100+16；
  - DropItemPacket.h:20-33：int entityId；uchar dropType；PacketUtil item；
  - PlayerActionPacket.h:35-51：action,x,y,z,face,entityId（全 int）；常量 0..6；
  - RemoveBlockPacket.h:28-45：entityId,x,z,y（y 是 uchar）；
  - UpdateBlockPacket.h:28-47：x,z,y,blockId,blockData；
  - RequestChunkPacket.h:22-33：x,z；
  - InteractPacket.h:25-39：char action, int sourceId, int targetId。
- `Packet.cpp:176-213`：`Rot_degreesToChar` = `(signed char)(rot / 360.0f * 256.0f)`；
  `Rot_charToDegrees` = `((float)rot) / 256.0f * 360.0f`；
  `writeItemInstance`/`readItemInstance` = short id / uchar count / short aux。
- C++ 的 `read()` 返回 void 且忽略 Read 的返回值：字段失败时保持默认构造值。

## 4. 映射设计

- `mc-net::packet`：`ID_USER_PACKET_ENUM`、`packet_id::*`、`packet_util`（旋转、物品实例）、
  `login_status::*`、`ready::*`、`player_action::*` 常量；13 个 `struct` 包，各自
  `Default` + `write(&self, &mut BitStream)` + `read(&mut BitStream) -> Self`。
- `read` 失败语义：先构造默认值，仅成功时赋值（`if let Some`）；Login 按源在
  `number_of_unread_bits() > 0` 时读版本字段。
- 字符串：`Read(RakString)` 用 `read_rak_string`（l==0 对齐）；`Read(char*)`（Chat）用内部
  `read_c_string`（l==0 不对齐，与源 RakString.cpp:1016-1028 一致）。
- golden：`golden_gen.cpp` 新增 `make_packet_cases()`，逐包复刻 `write/read` 字段序列，
  位流使用真实 `raknet/BitStream.cpp`；`tests/golden/net/packet_cases.json`
  （write 13 / read 14；read payload 已剥去首字节）。
- unsafe：无。新依赖：无。
- 已知差异：
  - 源默认构造的未初始化字段（ChatPacket::isSystem、各包未读字段）→ Rust 默认 `false`/0；
  - 源 `ChatPacket::read` 的 `char buff[MAX_LENGTH+30]` 无长度上限检查（l 过大即栈溢出）→
    Rust 按 l 分配（安全差异，登记）；
  - `rot_degrees_to_char` 的浮点越界是源 UB → Rust 先截断 i32 再按 8 位回绕（MSVC 行为）。

## 5. 验收标准

- [x] 包 id 常量全表（55 项）与源枚举一致；首字节写出验证
- [x] PacketUtil 旋转/物品实例单测与 golden
- [x] 13 个包 write 的字节/位数 L0 对拍
- [x] 13 个包 read 的字段对拍 + Login 旧格式 + 默认值语义
- [x] fmt/clippy/test/verify.py 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 未初始化字段 | C++ 默认构造不初始化（UB 值） | Rust 默认值（0 / false / null） | 安全确定；可观测等价不依赖 UB |
| Chat 读缓冲 | 固定栈数组无上限 | 按长度分配 | 避免栈溢出；正常输入等价 |
| 旋转越界 | 浮点→int 越界 UB | 截断 i32 再 8 位回绕 | MSVC 实际行为 |
| 字符串非 UTF-8 | 原样字节 | `from_utf8_lossy` | 协议文本均为 ASCII |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_packet` **1/1 通过**（write 13 / read 14） |
| 单元 | `mc-net --lib` **10/10**（bitstream 5 + packet 5：包 id 常量、旋转、物品实例 round-trip/截断、Chat 截断） |
| 生成器 | 重建 + 重跑仅新增 `net/packet_cases.json` 与 manifest（files 170 → 171） |
| 校验 | `python tools/golden/verify.py` OK |
| 后续 | PORT-NET-003 第二批包（容器/实体/装备/移动） |
