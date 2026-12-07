---
id: PORT-CORE-003
title: 移植 NBT 标签体系与读写（L0 字节级）
status: review
owner: ai
owned_paths:
  - crates/mc-core/src/nbt/**
  - crates/mc-core/src/lib.rs
  - crates/mc-core/tests/golden_nbt.rs
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  - tests/golden/nbt/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-CORE-003.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/nbt/Tag.h
  - cpp/handheld/src/nbt/Tag.cpp
  - cpp/handheld/src/nbt/CompoundTag.h
  - cpp/handheld/src/nbt/ListTag.h
  - cpp/handheld/src/nbt/ByteArrayTag.h
  - cpp/handheld/src/nbt/StringTag.h
  - cpp/handheld/src/util/DataIO.h
  - cpp/handheld/src/util/DataIO.cpp
depends_on: [PORT-CORE-002]
equivalence: L0
estimate: 1.5d
---

# PORT-CORE-003 · NBT 标签体系与读写

## 1. 目标

把 `Tag` 家族（11 种标签）与 `NbtIo` 翻译为 Rust，达到 **L0 字节级等价**：
`encode(decode(bytes)) == bytes` 逐字节相等。这是存档兼容（章程 S2）的基础。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 标签类型 ID | - | - | End=0, Byte=1, Short=2, Int=3, Long=4, Float=5, Double=6, ByteArray=7, String=8, List=9, Compound=10 | L0 |
| S-2 **小端** | - | `int 0x01020304` | 写出 `04 03 02 01`（**非标准 NBT 的大端**） | L0 |
| S-3 命名标签 | - | `(type, name, payload)` | `[type:1][name_len:2 LE][name][payload]` | L0 |
| S-4 字符串长度 | - | `len(str) = 5` | `[05 00][5 字节原文]`；写入时 `len & 0x7fff` | L0 |
| S-5 **字符串含 NUL 被截断** | - | 写入 `"ab\\0cd"`(5) | 读回长度 **2**（`std::string(buffer)` 在 NUL 处截断） | L0 |
| S-6 Compound 键序 | - | 非字典序插入 | 按 **`std::string` 字典序**写出（大写 < 小写） | L0 |
| S-7 Compound 重复键 | - | 同名键插入两次 | 保留**第一次**的值（`map::insert` 语义） | L0 |
| S-8 **空 List 类型** | - | 空 `ListTag` | 写出 type = **TAG_Byte(1)**（源 `ListTag.h:29`） | L0 |
| S-9 List 写出类型 | - | 非空 list | `type = list.front()->getId()`，与元素实际类型无关 | L0 |
| S-10 List 元素 | - | n 个元素 | `[type:1][size:4 LE][各元素 payload，无名字]` | L0 |
| S-11 ByteArray | - | n 字节 | `[len:4 LE][原始字节]` | L0 |
| S-12 Long 宽度 | - | `0x0102030405060708` | 写出 `08 07 06 05 04 03 02 01`（8 字节） | L0 |
| S-13 Float/Double | - | IEEE-754 | 小端原始字节 | L0 |
| S-14 读 End 标签 | - | `type=0` | 返回 `Tag::End`，不读名字 | L0 |
| S-15 未知标签类型 | - | `type=11` | `newTag` 返回 NULL → `readNamedTag` 返回 NULL → `NbtIo::read` 返回 None | L0 |
| S-16 round-trip | - | 任意合法 NBT | `encode(decode(b)) == b` | L0 |

## 3. 源行为笔记

### 标签类型（`Tag.h:19-29`）

`TAG_End=0` … `TAG_Compound=10`，与标准 NBT 一致。**注意 `getTagName` 返回 `"TAG_End"` 等，
未知类型返回 `"UNKNOWN"`（`Tag.cpp:138`）。**

### 字节序：**小端**（本卡最重要的发现）

`DataIO.h:70-72`：

```cpp
virtual void writeInt(int v) { writeBytes(&v, 4); }   // 直接写内存原始字节
```

`BytesDataOutput::writeShort` 同理（`DataIO.h:67-69`）。在 x86/ARM 小端平台上，
这产生**小端**字节流。实验证实（`build/probe/nbt_detail.cpp`）：

```
int 0x01020304  →  04 03 02 01
long 0x0102030405060708  →  08 07 06 05 04 03 02 01
```

**这与 Java 版 MCPE 的标准 NBT（大端）不同。** 任何按标准 NBT 规范实现的解码器都无法读取本存档。

### 字符串（`DataIO.cpp:7-28`）

写入：`length = v.length() & 0x7fff`，然后 `writeShort(length)` + 原始字节。
读取：`len = readShort()`；若 `len > SHRT_MAX-1` 则截断到 `SHRT_MAX-1`；读 `len` 字节到缓冲，
末尾补 0，再 `std::string(buffer)` 构造。

**关键缺陷（S-5）**：`std::string(char*)` 在第一个 NUL 处截断。实验：写入 5 字节 `"ab\\0cd"`，
读回长度 **2**。这是原版行为，必须等价复刻（否则含 NUL 的字符串 round-trip 结果不同）。

### Compound（`CompoundTag.h`）

- 底层 `std::map<std::string, Tag*>`（:26）→ **字典序遍历**（实验证实：`Mike→alpha→beta→zeta`）
- `put` 系列用 `insert`（:68 等）→ 重复键**保留第一次**的值
- `write`（:38-43）：遍历所有子标签调 `writeNamedTag`，最后写 `TAG_End`
- `load`（:45-54）：循环 `readNamedTag` 直到 End 或 NULL；用 `insert` 放入 map
- `getString` 等 getter 在类型不符时返回默认值并置 `errorState |= TAGERR_BAD_TYPE`

### List（`ListTag.h`）

- `write`（:27-37）：**先按 `list.front()->getId()` 重设 type**；空 list 则 `type = TAG_Byte`
- `load`（:40-50）：读 type 与 size，用 `newTag(type, NullString)` 逐个创建并 `load`
- 元素**不带名字**（直接调 `->write(dos)`，不写名字）
- 注意 `ListTag::equals`（:116-128）有缺陷：任一元素相等即 `return false`——原版 bug，不复刻（见 §6）

### ByteArray（`ByteArrayTag.h:67-70`）

`[len:4 LE][原始字节]`，`TagMemoryChunk{ void* data; int len; }`。

### NbtIo（`NbtIo.h`）

- `read`：`readNamedTag` 后检查 `getId() == TAG_Compound`，否则返回 NULL（**丢弃已读标签，泄漏**）
- `write`：**恒返回 false**（`NbtIo.h:22`）——原版 bug，返回值无意义，见 §6

## 4. 映射设计

- 形态：`enum Tag`（03 §4 决策树：NBT 类型是封闭集合 → enum）
```rust
pub enum Tag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List { element_type: TagType, items: Vec<Tag> },
    Compound(BTreeMap<String, Tag>),
}
```
- **名字**：源的 `Tag::name` 是每个标签自带的字段。Rust 侧把名字放在**容器**里
  （Compound 的 key、List 元素无名），更安全且不丢信息——因为名字只在命名容器中出现。
  差异登记于 §6。
- **Compound 用 `BTreeMap<String, Tag>`**（ADR-004 修订版：源为 `std::map`，字典序）
- **小端**：手写 `read_i32_le` / `write_i32_le`，**禁止**用 `byteorder` 之外的隐式转换；
  白名单里虽有 `byteorder`，但本卡为零依赖，手写 6 个函数更直接且无版本风险
- 错误：`NbtError`（枚举），所有 IO 返回 `Result<T, NbtError>`（02 §11）
- 原版 UB（除零/越界）按用户决策 **B：`panic!`**（03 §6）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 11 种标签类型 ID 与源一致
- [x] 所有整数/浮点为**小端**，与 C++ 参考实现逐字节相等
- [x] Compound 按字典序写出（含大小写混合键用例）
- [x] Compound 重复键保留第一次
- [x] 空 List 写出 `type = TAG_Byte`
- [x] List 元素不带名字
- [x] 字符串含 NUL 时读回被截断（复刻源缺陷）
- [x] 未知标签类型返回 `Err`，不 panic
- [x] `encode(decode(b)) == b` round-trip 通过
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 标签自带 `name` 字段 | 每个 `Tag` 有 `std::string name` | 名字由容器持有（Compound key / 顶层命名标签） | List 元素无名；把名字留在每个标签里会产生「元素名与容器名不一致」的冗余状态。字节输出完全等价 |
| `NbtIo::write` 返回值 | **恒为 false**（`NbtIo.h:22`） | 返回 `Result<(), NbtError>` | 原版 bug（返回值恒 false，调用方全部忽略）。按 03 §1「等价 ≠ 复刻 bug」，且无调用方依赖该返回值 |
| `ListTag::equals` | 任一元素相等即 `return false`（`ListTag.h:121-123`，逻辑写反） | 正确实现逐元素相等 | 原版 bug，`bugs-handheld.txt` 未列；按 03 §1 不复刻。已登记 |
| `NbtIo::read` 类型不符 | 丢弃已读标签（**内存泄漏**）并返回 NULL | 返回 `Err(BadRootType)`，无泄漏 | 原版 bug；无调用方依赖泄漏行为 |
| `readString` 的 `new char[]` | 每次分配堆缓冲 | 直接切片 | 等价，无行为差异 |
| 字符串含 NUL | `std::string(buffer)` 截断 | **同样截断** | **这是原版行为，必须复刻**（S-5），不是 bug 修复 |
| `Tag::errorState` | 类型不符时 `errorState \|= TAGERR_BAD_TYPE` 并返回默认值 | 不复刻；getter 返回 `Option<T>` | 用户决策 A（2026-12-07）。该机制全仓库无调用方检查，属死代码；复刻只会污染 API |
| getter 命名 | `getInt` / `getString` / `getCompound` … | `get_int` / `get_string` / `get_compound` … | 03 §2 snake_case |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-core
python tools/golden/verify.py
```

### 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test -p mc-core` | 38 单测 + 2 常量 + 5 Mth + 2 Random + 3 NBT 对拍，全绿 |
| `python tools/golden/verify.py` | `OK（files=5, inputs=1, generator=golden@PORT-CORE-003）` |

**对拍规模**：10 个 NBT 用例，覆盖 11 种标签类型中的 10 种（End 由 Compound 终止符覆盖），
每个用例做**双向**验证：

1. `encode(树) == C++ 字节流`（逐字节）
2. `decode(C++ 字节流)` 成功，且 `encode(decode(b)) == b`（round-trip 逐字节）

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| `write_i16` 小端改大端 | ✅ |
| 空 List 类型 `TAG_Byte` 改 `TAG_End` | ✅ |
| 重复键改为「后者覆盖」 | ✅ |
| 字符串读取不再在 NUL 处截断 | ✅ |
| Compound 键序反转 | ✅ |

5 个变异全部被捕获。

### 被实验推翻的既有决策（重要）

**ADR-004 初版判断错误。** 初版依据 03-porting-rules §8 的表述「字段顺序必须保留」，
决定自研 `Vec<(String, Tag)>` 保序容器。但实测（`build/probe/nbt_order.cpp`）证明：
源 `CompoundTag` 内部是 `std::map`（`CompoundTag.h:26`），**按字典序写出**，不是插入序。

若按初版实现，Rust 会写出与 C++ **不同**的字节序列，L0 对拍必然失败。
ADR-004 已重写为「使用 `BTreeMap`」，并记录了这个教训：
**行为依据必须是源码或运行结果，不是文档转述。**

## 8. 风险与开放问题

- **RISK-1**：小端与标准 NBT 不同，若将来要兼容 Java 版存档需显式转换层。已记入 ADR。
- **RISK-2**：`readString` 的 `SHRT_MAX` 截断（32767）意味着超长字符串会被静默截断。
  源如此，复刻；但需测试覆盖。
- ~~**OPEN-Q-1**：`Tag::errorState` 机制是否保留？~~
  **已决（2026-12-07，用户选择 A）**：不复刻 `errorState`，getter 返回 `Option<T>`，
  类型不符返回 `None`。理由：`errorState` 在全仓库无任何调用方检查（已 grep 确认），
  属「写了但没用」的死机制；复刻它只会让 Rust API 变别扭而无任何行为收益。
  差异登记于 §6。