---
id: PORT-NET-001
title: "RakNet BitStream 子集（位级读写，M5 起点）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/bitstream.rs
  - crates/mc-net/src/lib.rs
  - crates/mc-net/tests/golden_bitstream.rs
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  - cpp/tools/golden/raknet_stub.cpp
  - tests/golden/net/bitstream.json
  - tests/golden/manifest.json
depends_on: [PORT-CORE-001]
equivalence: L0
estimate: 1d
---

## 1. 目标

M5 联机的第一张卡：把 packet codec 依赖的 RakNet `BitStream` 子集逐位对齐移植到
`mc-net::bitstream`（写/读、位对齐、大端整数/浮点、1-bit bool、长度前缀字符串），
并用直接链接只读源 `raknet/BitStream.cpp` 的 golden 做 L0 对拍。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| `Write<T>` 整数 | 空流 | u8/i8/u16/i16/u32/i32/u64/i64 | 多字节类型大端（小端主机先反转字节）按位写入；单字节直接 8 bit | L0 |
| `Write<T>` 浮点 | 空流 | f32/f64 | IEEE-754 位模式大端 32/64 bit | L0 |
| `Write(bool)` | 空流 | true/false | **1 bit**（Write1/Write0），不是 1 字节 | L0 |
| `WriteBits` | 任意位偏移 | 字节数组 + 位数 + rightAligned | 从每字节最高位起依次写入；跨字节拼接；`rightAligned=true` 时不足 8 位左移对齐 | L0 |
| `AlignWriteToByteBoundary` | 任意位偏移 | - | 跳过不足一字节的位到下一个字节边界（已对齐不动） | L0 |
| `WriteAlignedBytes` | 任意位偏移 | 字节数组 | 先对齐再整字节写入 | L0 |
| `Write(RakString)` | 任意位偏移 | 字符串 | u16 长度（位级）+ `WriteAlignedBytes`；空串只做对齐 | L0 |
| `Read<T>` | 有数据 | 同写类型 | 大端读取；越界返回 false 且**不修改**输出、不移动读游标 | L0 |
| `ReadBits` | 有数据 | 字节数 + 位数 | 越界返回 false 且不修改 out；`alignBitsToRight` 语义同源 | L0 |
| `Read(RakString)` | 有数据 | - | 读 u16 长度；>0 时对齐后读字节，==0 时仅对齐 | L0 |
| 对齐/游标 | 任意 | AlignRead/GetReadOffset/GetNumberOfUnreadBits | 与源一致 | L0 |

## 3. 源行为笔记（逐行锚点）

- `Write<T>`（BitStream.h:1068-1089）：`sizeof==1` 直接 `WriteBits(...,8,true)`；否则在
  `DoEndianSwap()` 为真时 `ReverseBytes` 后写入。源未定义 `__BITSTREAM_NATIVE_END`
  （RakNetDefines.h:24 注释掉），小端主机 `IsNetworkOrder()==false` → 交换 → 大端。
- `Write(bool)` 特化（BitStream.h:1116-1122）：`Write1()/Write0()` = 1 bit。
- `Write0/Write1`（BitStream.cpp:295-320）：新字节清零，最高位起写。
- `WriteBits`（BitStream.cpp:414-469）：对齐且 8 的倍数时 memcpy 快路径；否则按
  `numberOfBitsUsedMod8` 跨字节拼接（注意 mod8 在循环外计算、循环内不变）。
- `AddBitsAndReallocate`（:683-）：增长时不清零新字节，但 `WriteBits` 对首字节赋值、
  对后续跨字节部分赋值，因此输出字节确定。
- `AlignWriteToByteBoundary`（BitStream.h:580）：`used += 8 - (((used-1)&7)+1)`。
- `Read<T>`（BitStream.h:1429-1460）：`ReadBits(..., true)` 后按需 `ReverseBytes`。
- `ReadBits`（BitStream.cpp:541-604）：先检查越界（返回 false，不改 out）；读完整字节
  可 memcpy；最后不足 8 位按 `alignBitsToRight` 右移。
- `Read(bool)`（BitStream.h:1461-1470）：读 1 bit；越界返回 false 不改输出。
- `AlignReadToByteBoundary`（:587）：`readOffset += 8 - (((readOffset-1)&7)+1)`（下溢时 &7 也成立）。
- `RakString::Serialize`（RakString.cpp:980-985）：`unsigned short l = strlen; Write(l);
  WriteAlignedBytes(str, l)`；`Deserialize`（:988-1002）：读 u16 l；l>0 时
  `ReadAlignedBytes`；l==0 时 `AlignReadToByteBoundary()`。
- `BitStream(data, bytes, copyData=false)` 接收缓冲区：`numberOfBitsUsed=bytes*8`、`readOffset=0`。

## 4. 映射设计

- `mc-net::bitstream::BitStream { data: Vec<u8>, number_of_bits_used: usize, read_offset: usize }`；
  `new/from_data/data/number_of_bits_used/number_of_bytes_used/number_of_unread_bits/read_offset/set_read_offset`；
  `write_bits/write_bytes_bits/write0/write1/align_write_to_byte_boundary/write_aligned_bytes`；
  `write_u8/i8/u16/i16/u32/i32/u64/i64/f32/f64/bool/write_rak_string`；
  `read_bits/align_read_to_byte_boundary/read_aligned_bytes/read_bit/read_u8...i64/f32/f64/bool/read_rak_string`。
- 读结果用 `Option<T>`（源 bool 返回值）；越界不移动读游标、不改输出。
- golden：`cpp/tools/golden/golden_gen.cpp` 新增 `make_bitstream_cases()`，**直接链接**
  只读源 `raknet/BitStream.cpp` + `RakMemoryOverride.cpp`（不复制实现）；`raknet_stub.cpp`
  只补链接符号（`SystemAddress::SystemAddress()` 与源 RakNetTypes.cpp:347-354 一致；
  `RakString::Deserialize(char*, BitStream*)` 返回 false 且 golden 不调用该路径）。
  `CMakeLists.txt` 增加这两个源 + ws2_32（htonl）。
- 写/读用例自描述：`args = 程序|期望`；Rust 测试解析同一程序语法执行。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 写：整数/浮点/bool/WriteBits/对齐字节/字符串的字节与位数与 C++ 逐位一致（12 组）
- [x] 读：完整回读 + 偏移/unread + 字符串含空串 + ReadBits 两种对齐（11 组）
- [x] 越界读：返回 false/None 且不改输出、不移动游标（5 组）
- [x] 单元测试覆盖基本布局、round-trip、越界、对齐、空串
- [x] golden 由真实 C++ BitStream 生成；fmt/clippy/test/verify 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 读游标越界保护 | `ReadBit`/部分函数无检查 | `read_bit` 检查越界返回 None | 安全等价（源在 packet 路径上不触发越界） |
| 字符串编码 | `const char*` 任意字节 | `&str`/UTF-8 + lossy 解码 | packet 文本均为 ASCII；NUL 截断按 strlen 语义 |
| `WriteBits` 零初始化 | 依赖分配内存初值 | 增长时清零 | 等价且确定 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-net`：`golden_bitstream` **1/1 通过**（write 12 / read 11 / read_fail 5 = 28 用例） |
| 变异 | 7/7 捕获（bool 写 1 字节、u16 小端、写对齐公式、空串读不对齐、越界先清输出、读末字节不右对齐、WriteBits rightAligned 失效）；初版漏网空串/末字节对齐，补 `b,1;s,` 与 `rb,n,right` golden 用例后捕获 |
| 单元 | `mc-net --lib bitstream` **5/5 通过**（布局/round-trip/越界/对齐/空串） |
| 生成器 | `cmake --build build/golden` + `golden-gen --out tests/golden`：仅新增 `net/bitstream.json` + manifest（files 169 → 170） |
| 校验 | `python tools/golden/verify.py` OK |
| 后续 | PORT-NET-002 包 codec（50 包分批） |
