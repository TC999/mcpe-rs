---
id: PORT-WORLD-001
title: 移植 DataLayer 与区块数据序列化（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/data_layer.rs
  - crates/mc-world/src/chunk.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_chunk.rs
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  - tests/golden/chunk/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-001.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/chunk/DataLayer.h
  - cpp/handheld/src/world/level/chunk/LevelChunk.cpp
  - cpp/handheld/src/world/level/chunk/LevelChunk.h
  - cpp/handheld/src/world/level/LevelConstants.h
depends_on: [PORT-CORE-003]
equivalence: L0
estimate: 1d
---

# PORT-WORLD-001 · DataLayer 与区块数据序列化

## 1. 目标

移植区块的底层存储与序列化，为 levelgen / 光照 / 存档提供基础：

1. `DataLayer`：4-bit 紧凑数组（方块元数据、光照都用它）
2. `ChunkData`：区块的四段数组（blocks / data / blockLight / skyLight）+ `getBlocksAndData` / `setBlocksAndData` 序列化

**不含**：`LevelChunk` 的实体、TileEntity、光照传播（依赖 Level/Tile 全家桶，另立卡）。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 常量 | - | - | `LEVEL_HEIGHT=128`, `CHUNK_WIDTH=16`, `CHUNK_DEPTH=16`, `CHUNK_COLUMNS=256`, `CHUNK_BLOCK_COUNT=32768` | L0 |
| S-2 DataLayer 长度 | - | `DataLayer(32768)` | `length = 16384`（`length>>1`），`slotMax = 16384` | L0 |
| S-3 4-bit 打包 | - | `set(0,5); set(1,10)` | `data[0] == 0xa5`（低位存偶数 pos，高位存奇数 pos） | L0 |
| S-4 值截断 | - | `set(0, 0xff)` | 只保留低 4 位，`data[0] == 0x0f` | L0 |
| S-5 3D 索引 | - | `set(x=1,y=2,z=3,v=7)` | 扁平索引 `x<<11 \| z<<7 \| y` = 2307 | L0 |
| S-6 `setAll` 缺陷 | - | `setAll(br)` | `val = br & (br<<4)` **恒为 0**（任何 br∈[0,15]）→ 实际全部清零 | L0 |
| S-7 区块序列化顺序 | - | 整块 | 依次：blocks(32768) → data(16384) → blockLight(16384) → skyLight(16384) | L0 |
| S-8 序列化布局 | - | `(x0,y0,z0,x1,y1,z1)` | 外层 `x`，内层 `z`；每列取 `[y0,y1)` 连续字节 | L0 |
| S-9 半字节段偏移 | - | - | 数据段起点 `((x<<11 \| z<<7 \| y0) >> 1)`，长度 `(y1-y0)/2` | L0 |
| S-10 round-trip | - | 任意区块 | `set(get())` 后四段数组完全一致 | L0 |

## 3. 源行为笔记

### 常量（`LevelConstants.h`）

`LEVEL_HEIGHT=128`（:5）, `CHUNK_WIDTH=16`（:7）, `CHUNK_DEPTH=16`（:8）,
`CHUNK_COLUMNS=CHUNK_WIDTH*CHUNK_DEPTH=256`（:11）, `CHUNK_BLOCK_COUNT=256*128=32768`（:12）。

### DataLayer（`DataLayer.h`）

- 构造 `DataLayer(int length)`：`this->length = length >> 1`（**参数是元素数，内部存字节数**），
  `new unsigned char[length>>1]`，`setAll(0)`，`slotMax = this->length`（:16-21）
- `get(pos)`（:40-49）：`slot = pos>>1`；`part = pos&1`；
  `part==0` → `data[slot] & 0xf`；否则 `(data[slot] >> 4) & 0xf`
- `set(pos, val)`（:50-59）：`part==0` → `(data[slot] & 0xf0) | (val & 0xf)`；
  否则 `(data[slot] & 0x0f) | ((val & 0xf) << 4)`
- 3D 索引（:32-38）：`get(x<<11 | z<<7 | y)`、`set(x<<11 | z<<7 | y, val)`
- **`setAll(br)` 是缺陷**（:65-68）：`unsigned char val = (br & (br << 4)); memset(data, val, length);`
  —— `br` 在 `[0,15]` 时 `br & (br<<4)` **恒为 0**（两个操作数的置位区不重叠）。
  即 `setAll(任何值)` 都等价于清零。实验证实：`setAll(15)` → `data[0]=0x00`。

### 区块序列化（`LevelChunk.cpp:630-704`）

`getBlocksAndData(data, x0,y0,z0, x1,y1,z1, p)`：

```cpp
int len = y1 - y0;                       // 每列的字节数
for (x = x0..x1) for (z = z0..z1) {
    int slot = x << 11 | z << 7 | y0;
    memcpy(data + p, blocks + slot, len); p += len;   // 1 字节/方块
}
len = (y1 - y0) / 2;                     // 半字节段
for (x...) for (z...) {
    int slot = (x << 11 | z << 7 | y0) >> 1;
    memcpy(data + p, this->data.data + slot, len); p += len;
}
// blockLight、skyLight 同构
return p;
```

`setBlocksAndData` 是严格逆操作，且**在写完 blocks 后立即 `recalcHeightmapOnly()`**（:677）。

## 4. 映射设计

- `DataLayer` → `struct DataLayer { data: Vec<u8>, length: i32, slot_max: i32 }`
  - 3D 索引保留原式，用 `i32` 位运算（03 §3）
- 区块 → `struct ChunkData { blocks: Vec<u8>, data: DataLayer, block_light: DataLayer, sky_light: DataLayer }`
- 序列化 API 保留原签名形态：`get_blocks_and_data(&self, buf, x0,y0,z0, x1,y1,z1, p) -> i32`
- 越界按决策 B **panic!**（源为越界读 UB）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 常量与源一致
- [x] DataLayer 的构造长度、4-bit 打包、截断、3D 索引全部与源逐位相等
- [x] `set_all` 复刻源缺陷（任何输入都清零），并显式登记
- [x] 区块序列化的段顺序与布局与 C++ 参考实现**逐字节相等**
- [x] `set(get())` round-trip 通过
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `setAll(br)` | `br & (br<<4)` 恒 0 → 实际清零 | **同样清零**，但函数签名保留并在文档标注 | 这是原版行为，必须复刻（否则光照初值不同）。但它是缺陷，另见 §8 |
| `DataLayer` 裸指针 | `unsigned char* data` + 手写 `delete[]` | `Vec<u8>` | 03 §3 所有权映射；字节布局完全一致 |
| `set/get` 越界 | UB | panic（决策 B） | 03 §6 |
| 序列化越界 | `memcpy` 越界 UB | panic（决策 B） | 同上 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test -p mc-world` | 10 单测 + 4 对拍，全绿 |
| `python tools/golden/verify.py` | `OK（files=6, inputs=1, generator=golden@PORT-WORLD-001）` |

**对拍规模**：整块序列化 81920 字节，与 C++ 参考实现 FNV-1a64 哈希一致
（`9065f3d71ee9a562`），另加 9 个采样点逐字节校验。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 光照三段顺序反转 | ✅ |
| blocks 索引 `y0` → `y0+1` | ✅ |
| 半字节段长度 `+1` | ✅ |
| **把 `setAll` 「修好」成 `br \| (br<<4)`** | ✅ |

最后一项尤其重要：它证明测试确实**锁定了源缺陷**，而不是碰巧通过。
若有人「顺手修复」setAll，对拍会立刻失败。

### 过程中被发现的自身错误

**3D 索引公式我一开始写错了。** 源是 `x<<11 | z<<7 | y`（**z 在中间，y 在最后**），
我按 `(x,y,z)` 的自然顺序算成了 2307。单元测试立即失败。
修正后正确索引为 2434（`1<<11 | 3<<7 | 2`），并补了反证断言。

## 8. 风险与开放问题

- **BUG-1（需人类确认）**：`DataLayer::setAll(br)` 恒清零，导致光照层无法用该函数批量设为 15。
  当前全仓库只有 `setAll(0)` 调用（构造函数 + `PathFinder`），**暂无行为差异**。
  但 M2 光照实现时若需要「全亮」，必须显式逐元素 set 或新写函数——不能指望 setAll。
  按 03 §1「等价 ≠ 复刻 bug」：本卡复刻现状（清零），但**不提供**一个「正确的」setAll 混淆视听。
  建议：将来光照卡新增 `fill(value)` 并单独登记。
- **RISK-1**：`getBlocksAndData` 的 `len = (y1-y0)/2` 在 `y1-y0` 为奇数时向下取整，
  会少读半字节。源如此；测试需覆盖奇数列高。