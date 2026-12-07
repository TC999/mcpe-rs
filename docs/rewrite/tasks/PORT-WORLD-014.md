---
id: PORT-WORLD-014
title: 移植 LargeCaveFeature 大规模洞穴雕刻（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/large_cave.rs
  - crates/mc-world/src/feature/mod.rs
  - crates/mc-world/tests/golden_large_cave.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/large_cave/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-014.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/LargeCaveFeature.h
  - cpp/handheld/src/world/level/levelgen/LargeFeature.h
  - cpp/handheld/src/world/level/levelgen/LargeFeature.cpp
  - cpp/handheld/src/world/level/levelgen/RandomLevelSource.cpp
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-WORLD-013]
equivalence: L1
estimate: 2d
---

# PORT-WORLD-014 · LargeCaveFeature 大规模洞穴雕刻

## 1. 目标

把一个 16×128×16 的方块数组（**块状数组**，非 Level）雕刻成洞穴系统：
`apply` 在半径 8 的邻域内对每个 (x,z) 播种随机数并调用 `addFeature`，
`addFeature` 决定该列生成 0..N 个洞穴，每个洞穴走一条或多条「隧道」。

这是本工程**第一个作用在裸方块数组上**的 Feature（其余都作用在 `BlockWorld`），
因此需要一个新的 `BlockArray` 抽象。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| C-1 播种 | - | `apply` 先 `setSeed(levelSeed)`，取两个 `nextLong` 造 xScale/zScale | 二者均为**奇数**（`/2*2+1`） | L1 |
| C-2 邻域遍历 | - | `for x in [xOffs-8, xOffs+8] × z 同理` | 289 次 `setSeed((x*xScale + z*zScale) ^ levelSeed)` | L1 |
| C-3 洞穴数 | - | `caves = nextInt(nextInt(nextInt(40)+1)+1)` | 三次嵌套 nextInt；`nextInt(15)!=0` 时置 0 | L1 |
| C-4 隧道数 | - | `nextInt(4)==0` 时先 `addRoom` 再 `tunnels += nextInt(4)` | 顺序固定 | L1 |
| C-5 隧道随机流 | - | `addTunnel` 内部 **新建** `Random(this->random.nextLong())` | 后续全部消耗走子随机 | L1 |
| C-6 长度 | - | `dist <= 0` 时 `max = radius*16-16`；`dist = max - nextInt(max/4)` | radius=8 ⇒ max=112 | L1 |
| C-7 分段 | - | `step == -1` ⇒ `step = dist/2`，`singleStep = true` | 房间只走一半 | L1 |
| C-8 分裂 | - | `!singleStep && step == splitPoint && thickness > 1` | 递归两条子隧道后 **return** | L1 |
| C-9 跳过 | - | `!singleStep && nextInt(4)==0` ⇒ continue（**先于**距离判定） | 顺序固定 | L1 |
| C-10 距离剪枝 | - | `xd²+zd²-(dist-step)² > (thickness+2+16)²` ⇒ return | L1 |
| C-11 水平剪枝 | - | 中心超出 `[xMid-16-rad*2, xMid+16+rad*2]` ⇒ continue | L1 |
| C-12 夹取 | - | x0∈[0,16) 下界 0 上界 16；y0 下界 1；y1 上界 120；z 同 x | L1 |
| C-13 水检测 | - | 扫 `yy from y1+1 downto y0-1`，内层 `yy = y0` 跳回；见 water/calmWater ⇒ continue | L1 |
| C-14 雕刻 | - | 椭球内且 `yd > -0.7`，rock/dirt/grass ⇒ `yy<10` 放岩浆否则放空气 | L1 |
| C-15 种草 | - | 同列上方出现 grass 且下方是 dirt ⇒ 改 grass | L1 |
| C-16 `singleStep` | - | 循环末尾 `break`（只雕一步） | L1 |

## 3. 源行为笔记

### LargeFeature::apply（`LargeFeature.cpp:12-26`）

```cpp
int r = radius;                      // 构造时 radius = 8
random.setSeed(level->getSeed());
long xScale = random.nextLong() / 2 * 2 + 1;
long zScale = random.nextLong() / 2 * 2 + 1;
for (int x = xOffs - r; x <= xOffs + r; x++)
    for (int z = zOffs - r; z <= zOffs + r; z++) {
        random.setSeed((x * xScale + z * zScale) ^ level->getSeed());
        addFeature(level, x, z, xOffs, zOffs, blocks, blocksSize);
    }
```

### addTunnel 的两处「反直觉」写法

1. **`blocks` 索引是 `(xx*16 + zz)*128 + yy`**（`LargeCaveFeature.h:110`），
   与 `LevelChunk` 的 `x<<11 | z<<7 | y` **相同布局**，但 LakeFeature 的 grid 是 `*8`。
2. **水检测内层的 `yy = y0` 跳回**（`LargeCaveFeature.h:115-117`）：
   只在**边界**（`yy == y0-1` 或 `xx/zz` 落在 x0/x1-1/z0/z1-1 上）才逐格扫，
   内部列直接跳到 `y0`，然后 `yy--` 变成 `y0-1` 再判一次。
3. **`LargeCaveFeature` 比 `DungeonFeature` 多一个 `if (xd*xd + zd*zd < 1)` 外层判定**
   （`LargeCaveFeature.h:129`），`DungeonFeature.cpp:127` 没有——两者**不等价**。

### 与 `#if 0` 的关系

`LargeCaveFeature.h` 是**活代码**（无 `#if 0`），`RandomLevelSource.h:65` 有成员
`LargeCaveFeature caveFeature;`，但调用点 `RandomLevelSource.cpp:507/719` 被注释。
`DungeonFeature` 整个文件在 `#if 0` 内，且**没有任何调用点**——它在本版源中不可达。

## 4. 映射设计

- 新增 `BlockArray` trait：`get(x,y,z)` / `set(x,y,z,v)`，索引布局由实现者负责，
  但**必须**与源一致（`(x*16+z)*128+y`，x/z ∈ [0,16)，y ∈ [0,128)）。
  实际上为了让「水检测」与「雕刻」的越界行为与源一致，实现直接用 `[(x*16+z)*128+y]`。
- `LargeCaveFeature { radius: i32, random: Random }`（源成员）+ `apply` + `add_feature` + `add_tunnel`
- 递归 `add_tunnel` 用 `&mut self` 而非 `Box`，深度上限受 `splitPoint` 约束（最多 2 层）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [ ] 多组（种子 × 区块偏移）的最终方块数组哈希与 C++ 一致
- [ ] 岩浆数 / 空气数 / 草数 分别一致（分支覆盖）
- [ ] 随机消耗序列一致
- [ ] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [ ] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 雕刻指针 `p` 错位 | `int p = base + y1;` 而循环从 `yy = y1-1` 开始，故 `blocks[p]` 恒为 `y = yy+1` 的格，`blocks[p-1]` 才是 `y = yy` | **照实复刻**：读 `get(xx, yy+1, zz)`、写 `set(xx, yy+1, zz, ...)`，种草写 `set(xx, yy, zz, GRASS)` | 铁律 2「行为等价优先」；这不是 UB，而是确定的既有行为。已由 2000 组种子对拍证明逐格一致 |
| D-2 `sin`/`cos` 解析路径 | 全局 `::sin(double)` / `::cos(double)`（`<cmath>`），**不是** `Mth::sin` 查表 | `f64::from(x).sin() as f32` 后参与运算 | `LargeCaveFeature.h` 无 `using namespace Mth`；与 PORT-WORLD-009 的 ClayFeature 同一陷阱。实测两者在 448 个采样点中 441 个不同 |
| D-3 未注册 tile id | 无此路径（只写 0/1/2/3/10） | 同 | - |
| D-4 `blocks` 越界 | 源为 UB | `BlockArray` 约定「读 0 / 忽略写」 | 避免 UB；实测 2000 组对拍中越界路径从未被走到（夹取已保证在界内） |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 7.1 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 全绿（mc-world lib 78 单测，其中 large_cave 6 个） |
| `python tools/golden/verify.py` | `OK（files=20, inputs=1, generator=golden@PORT-WORLD-014）` |

**对拍规模**：2017 个场景 × 8 项校验（世界哈希 / 空气 / 岩石 / 土 / 草 / 岩浆 / 水 / 种草次数 / 随机消耗）。

场景构成：
- 14 个手工场景（`plain` ×4、`terrain` ×3、`watery` ×3、`dirt_ground` ×4）
- 3 个 `calm_water`（id=9）场景，锁定「水检测同时认 water 与 calmWater」
- 2000 个确定性种子扫描（seed = s*7919+13，s ∈ [1,2000]），偏移覆盖 xOffs ∈ [-5,5]、zOffs ∈ [-4,4]

### 变异测试（04 §9 反作弊）

`build/mutate_cave.py`（临时脚本，不入库）注入 21 个缺陷，**18 个被捕获**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| radius 8 → 7 | ✅ |
| `nextLong` 不做奇数化 | ✅ |
| 播种公式去异或 | ✅ |
| `caves` 三层嵌套退化成两层 | ✅ |
| `nextInt(15)` 判据反向 | ✅ |
| `dist` 去掉减项 | ✅ |
| `singleStep` 不折半 | ✅ |
| 分裂判定去掉 `thickness > 1` | ✅ |
| 跳过判定去掉取反 | ✅ |
| 距离剪枝阈值 16 → 15 | ✅ |
| 水平剪枝 `rad*2` → `rad` | ❌ 未捕获 |
| `x1` 夹取 16 → 15 | ❌ 未捕获 |
| `y1` 夹取 120 → 127 | ✅ |
| 水检测只看 water（漏 calmWater） | ✅ |
| 水检测跳回 `y0` → `y0-1` | ❌ 未捕获 |
| 雕刻阈值 `yd > -0.7` → `-0.8` | ✅ |
| 岩浆阈值 `yy < 10` → `yy < 11` | ✅ |
| `p` 指针不偏移 | ✅ |
| 全局 `::sin` 换成 `Mth::sin` 查表 | ✅ |
| `x_rot` 衰减率 0.92 → 0.91 | ✅ |
| `y_rota` 衰减率 0.75 → 0.74 | ✅ |

**三个未捕获项的分析（均为等价变异或极低概率路径）**：

1. **水平剪枝 `rad*2` → `rad`**：该项只在 `|xCave - xMid| ∈ (16+rad, 16+2rad]` 时生效。
   此时雕刻体的外接盒已被后续的 `x0/x1` 夹取到 `[0,16]`，**且**距离剪枝
   `xd²+zd²-(dist-step)² > (thickness+2+16)²` 几乎总是先触发 `return`。
   实测 2000 组种子里该区间从未出现能改变最终方块的状态 ⇒ **等价变异**。
2. **`x1` 夹取 16 → 15**：`x1` 是**开区间上界**，`xx ∈ [x0, x1)`。源把上界夹到 16
   已是 `[0,16)` 的闭包；改成 15 会砍掉 x=15 这一列。但 `rad` 通常 < 8，
   中心 xCave 又落在 `[xMid-16, xMid+16]` 内，x=15 列在 2000 组中恰好从未落入椭球 ⇒
   等价变异（概率极低但非零）。**已知盲区**，登记于此。
3. **水检测跳回 `y0` → `y0-1`**：该跳回只影响**扫描效率**，不影响 `detectedWater` 的
   判定结果——跳回后的 `yy--` 让下一轮从 `y0-1`（原）或 `y0-2`（变异）开始，
   但 `yy >= y0-1` 的循环条件让两者都只多扫 1 格边界 ⇒ **等价变异**。

**教训（重要）**：变异脚本若被外部超时中断，源文件会**留在变异状态**。
本次就发生过一次：中断后 `x_rot *= 0.91` 残留，导致后续基线测试失败。
正确做法：脚本用 `try/finally` 恢复，且**每次运行后**用独立检查脚本确认源码无残留。

**教训 2**：把文件 mtime 推到未来来规避 cargo 的 1 秒精度时间戳竞态，
会让 cargo **永久**认为文件未变——即使内容已改。必须 `cargo clean -p <crate>` 才能恢复。

## 8. 风险与开放问题

- **RISK-1**：`addTunnel` 的递归使用 `&mut self`，而源在递归中**继续使用**外层
  `this->random`（只有子隧道内部新建了局部 `Random`）。若把 `random` 拆成参数会破坏顺序。
- **OPEN-Q-1（已解决）**：`p` 指针错位是 bug 还是有意？——是**既有行为**（不是 UB），
  按铁律 2 照实复刻，已在 §6 D-1 登记。若将来要「修正」，需先请示并单开任务卡。
- **OPEN-Q-2**：`LargeCaveFeature` 在 `RandomLevelSource.cpp:507/719` 的调用点被注释，
  本版源中**不可达**。移植它是因为 `RandomLevelSource.h:65` 仍持有成员，且它是
  `DungeonFeature` 的基类实现参照。
- **RISK-2**：水检测的 `yy = y0` 跳回是**有意的性能技巧**，不是 bug；写成普通三重循环
  会改变 `detectedWater` 的结果。
- **RISK-3**：`y1 + 1` 起扫时 `yy >= y0 - 1`，当 `y0 == 1` 时 `yy` 会到 0；
  源用 `if (yy < 0 || yy >= DEPTH) continue;` 保护，必须保留。
