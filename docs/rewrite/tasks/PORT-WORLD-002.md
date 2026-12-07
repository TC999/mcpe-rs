---
id: PORT-WORLD-002
title: 移植 Synth / ImprovedNoise / PerlinNoise 噪声（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/synth/**
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_synth.rs
  - cpp/tools/golden/golden_gen.cpp
  - cpp/tools/golden/CMakeLists.txt
  - tests/golden/synth/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-002.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/synth/Synth.h
  - cpp/handheld/src/world/level/levelgen/synth/Synth.cpp
  - cpp/handheld/src/world/level/levelgen/synth/ImprovedNoise.h
  - cpp/handheld/src/world/level/levelgen/synth/ImprovedNoise.cpp
  - cpp/handheld/src/world/level/levelgen/synth/PerlinNoise.h
  - cpp/handheld/src/world/level/levelgen/synth/PerlinNoise.cpp
  - cpp/handheld/src/world/level/levelgen/RandomLevelSource.cpp
depends_on: [PORT-WORLD-001]
equivalence: L1
estimate: 1.5d
---

# PORT-WORLD-002 · Synth / ImprovedNoise / PerlinNoise

## 1. 目标

移植 levelgen 最底层的噪声实现，做到**逐值位相等**（L1，容差 0）。
这是「逐层对拍」策略（用户决策 A）的第一层：噪声正确后，上层地形填充才有意义。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 `ImprovedNoise` 初始化 | `Random(seed)` | - | `xo/yo/zo = nextFloat()*256`，`p[512]` 置换表与源一致 | L1 |
| S-2 置换表 | - | - | 256 次 Fisher-Yates 变体：`j = nextInt(256-i) + i`；`p[i+256] = p[i]` | L1 |
| S-3 `noise(x,y,z)` | 已初始化 | 任意 | 8 角梯度插值，逐位相等 | L1 |
| S-4 负坐标取整 | - | `x = -0.5` | `(int)x = 0`，但 `x < xf` → `xf = -1`（向负无穷） | L1 |
| S-5 `grad` | - | `hash, x,y,z` | 12 梯度方向，`h = hash & 15` | L1 |
| S-6 `grad2` | - | `hash, x,z` | 2D 变体（`v` 的取值分支不同） | L1 |
| S-7 `getValue(x,y)` | - | - | 等价于 `noise(x, y, 0)` | L1 |
| S-8 `add` 的 ySize==1 分支 | - | - | 独立的快路径，`grad2` 与 `grad` 混用 | L1 |
| S-9 `add` 的通用分支 | - | ySize>1 | 含 `yOld` 缓存：`Y` 不变时**复用上一轮的 vv0..vv3** | L1 |
| S-10 `PerlinNoise` 多倍频 | `levels` | - | `value += noise[i](x*pow, y*pow)/pow; pow /= 2` | L1 |
| S-11 `getRegion` | - | - | `add(buffer, ..., pow)`，`pow` 逐层减半 | L1 |
| S-12 `hashCode` | - | - | `ImprovedNoise`: `x = x*37 + p[i]`（512 次，i32 溢出回绕）；`PerlinNoise`: `x *= noise[i].hashCode()` | L1 |
| S-13 构造函数用默认种子 | `ImprovedNoise()` | - | 内部 `Random random(1)` —— **种子 1** | L1 |

## 3. 源行为笔记

### Synth（`Synth.h` / `Synth.cpp`，抽象基类）

- `getDataSize(w,h) = w*h*sizeof(float)`（:8-11）
- `create(w,h,result)`：`result[x + y*width] = getValue(x, y)`（:13-20）

### ImprovedNoise（`ImprovedNoise.cpp`，205 行）

**初始化**（:15-32）：
```cpp
xo = random->nextFloat() * 256.f;   // 注意顺序：先 xo, yo, zo
yo = random->nextFloat() * 256.f;
zo = random->nextFloat() * 256.f;
for (i=0..255) p[i] = i;
for (i=0..255) {
    int j = random->nextInt(256 - i) + i;   // 注意 nextInt 的参数随 i 变化
    swap(p[i], p[j]);
    p[i + 256] = p[i];
}
```

**关键**：`nextInt(256-i)` 的参数从 256 递减到 1，与标准 Perlin 实现不同，必须照抄。

**noise**（:34-70）：经典 Perlin 8 角插值。注意：
- 取整用 `(int)x` 再 `if (x < xf) xf--`（向负无穷，**不是** `floor` 库函数）
- `X = xf & 255`（负数按位与，得 0..255）
- 哈希链：`A = p[X]+Y, AA = p[A]+Z, AB = p[A+1]+Z, B = p[X+1]+Y, BA = p[B]+Z, BB = p[B+1]+Z`
  —— 注意 `p[A]` 中 `A` 可能 > 255（最大 255+255=510），故 `p` 需要 512 长度
- 渐变函数 `grad(p[AA], x, y, z)` 等 8 次调用，顺序固定

**grad**（:87-95）：
```cpp
int h = hash & 15;
float u = h < 8 ? x : y;
float v = h < 4 ? y : (h == 12 || h == 14 ? x : z);
return ((h&1)==0 ? u : -u) + ((h&2)==0 ? v : -v);
```

**grad2**（:77-85）：2D 变体，**`u` 的公式不同**：
```cpp
float u = (1-((h&8)>>3))*x;   // 注意：不是 h<8?x:y
float v = h < 4 ? 0 : (h == 12 || h == 14 ? x : z);
```

**add**（:107-197）：两个分支

- `ySize == 1`（:109-143）：快路径，混用 `grad2(p[AA], x, z)` 与 `grad(p[BA], x-1, 0, z)`
- 通用（:144-196）：
  - 缓存 `yOld`：仅当 `yy == 0 || Y != yOld` 时重算 `vv0..vv3`
  - **这是有意的优化，但会改变浮点累加顺序吗？不会**——只影响是否重算，值相同。
    但必须照抄，因为 `A/AA/AB/B/BA/BB` 是跨迭代的**可变状态**。

**hashCode**（:199-204）：`int x = 4711; for i in 0..512 { x = x*37 + p[i]; }` —— i32 溢出回绕。

### PerlinNoise（`PerlinNoise.cpp`，88 行）

- `init(levels)`：创建 `levels` 个 `ImprovedNoise`，**共用同一个 `Random*`**（:4-11）
- 两个构造函数：`PerlinNoise(int)` 用内部 `_random`（**默认时间播种，不确定**）；
  `PerlinNoise(Random*, int)` 用外部（:20-30）
- `getValue(x,y)`（:32-43）：`pow` 从 1 开始，每层 `/2`
- `getRegion`（:58-75）：先清零 buffer，再逐层 `add`
- `getRegion(sr, x, z, ...)`（:77-80）：固定 `y=10.0f, ySize=1`

### 实际使用方式（`RandomLevelSource.cpp:19-42`）——**对拍必须照抄**

```cpp
RandomLevelSource::RandomLevelSource(Level* level, long seed, int version, bool spawnMobs)
:   random(seed),                                   // 1. 主 Random
    lperlinNoise1(&random, 16),                     // 2. 按声明顺序构造，共用 random
    lperlinNoise2(&random, 16),                     //    （RandomLevelSource.h:71-78 的顺序）
    perlinNoise1(&random, 8),
    perlinNoise2(&random, 4),
    perlinNoise3(&random, 4),
    scaleNoise(&random, 10),
    depthNoise(&random, 16),
    forestNoise(&random, 8),
...
    Random randomCopy = random;
    printf("random.get : %d\n", randomCopy.nextInt());   // 3. 调试语句
}
```

**三个关键点**：

1. **构造顺序决定噪声种子**：C++ 按成员声明顺序初始化，8 个 PerlinNoise 依次从**同一个** `random` 消耗随机数。Rust 侧必须严格按此顺序。
2. **levels 各不相同**：16/16/8/4/4/10/16/8 —— 每层消耗 1 个 `ImprovedNoise`（各消耗 3 次 nextFloat + 256 次 nextInt）。
3. **那句 `printf` 会消耗随机数**（`nextInt()` 无参），虽不影响已构造的噪声，但影响后续 `random` 状态。
   → 移植时必须保留这次消耗，否则后续 levelgen 全部错位。

## 4. 映射设计

- `Synth` → trait `Synth { fn get_value_2d(&self, x: f32, y: f32) -> f32; fn create(...) }`
- `ImprovedNoise` → `struct ImprovedNoise { p: [i32; 512], scale: f32, xo: f32, yo: f32, zo: f32 }`
- `PerlinNoise` → `struct PerlinNoise { levels: Vec<ImprovedNoise> }`
- 所有 `f32` 运算**保持原顺序**，不做代数化简（03 §7）
- **浮点确定性**：已实测 MSVC/GCC/AVX2 三者对 `ImprovedNoise` 逐位一致（1000 采样点 0 差异）。
  Rust 侧需验证同样一致；若发现 FMA 收缩差异，需 `#[target_feature]` 或拆分表达式。
- 越界（`p[X]` 中 X 超界）按决策 B panic；但 X 恒在 `0..255`，不会触发。
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] `ImprovedNoise` 的 `xo/yo/zo` 与置换表 `p[512]` 与 C++ 逐值相等
- [x] `noise(x,y,z)` 在 1000+ 采样点上逐位相等
- [x] `getRegion` 的 `add` 两个分支（`ySize==1` 与通用）都覆盖
- [x] `PerlinNoise` 多倍频输出逐位相等
- [x] `hashCode` 与源一致（含 i32 溢出回绕）
- [x] 8 个噪声按 `RandomLevelSource` 的声明顺序从同一 `Random` 构造，结果与 C++ 一致
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `PerlinNoise(int)` | 内部 `Random` 时间播种 | **不提供**该构造函数 | 非确定性破坏对拍；02 §6.4 禁止隐式全局状态。只提供显式 `Random` 版本 |
| `ImprovedNoise()` | 内部 `Random random(1)` | 提供 `Default`，内部用种子 1 | 保持等价；种子 1 是源写死的 |
| `Synth` 继承 | 抽象基类 + 虚函数 | trait | 03 §4 |
| `PerlinNoise` 析构 | `delete[] noiseLevels` | `Vec` 自动 | 03 §3 |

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
| `cargo test -p mc-world` | 21 单测 + 4 区块对拍 + 7 Synth 对拍，全绿 |
| `python tools/golden/verify.py` | `OK（files=7, inputs=1, generator=golden@PORT-WORLD-002）` |

**对拍规模**（全部为 f32 位模式逐位相等）：

| 项 | 规模 |
|---|---|
| `ImprovedNoise` 偏移 `xo/yo/zo` | 3 个 |
| `ImprovedNoise` 置换表 | 经 `hashCode()`（遍历全部 512 项）间接锁定 |
| `noise(x,y,z)` | 1000 点 |
| `PerlinNoise::getValue` 2D | 200 点 |
| `PerlinNoise::getValue` 3D | 200 点 |
| `getRegion_2d`（ySize==1 快路径） | 8×8 = 64 值 |
| `getRegion` 3D（通用分支） | 4×4×4 = 64 值 |
| `PerlinNoise::hashCode` | 1 个 |

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 置换表 `nextInt(256-i)` 改成 `nextInt(256)` | ✅ |
| `grad` 的 `h < 8` 改成 `h < 4` | ✅ |
| `xo` 乘数 `256.0` 改成 `255.0` | ✅ |
| Perlin 的 `/ pow` 改成 `* pow` | ✅ |

### 关键实验结论

**浮点确定性已验证**：`ImprovedNoise` 在 MSVC `/O2`、MSVC `/O2 /arch:AVX2`、GCC `-O2` 三种编译下，
1000 个采样点输出**逐位一致**（`build/probe/noise_probe.cpp`）。
Rust 侧同样逐位一致，说明本实现不含 FMA 收缩风险。

**`grad2` 与 `grad` 等价**：虽然 `grad2` 的 `u = (1-((h&8)>>3))*x` 与 `grad` 的 `u = h<8?x:y` 形式不同，
但在 `y = 0` 时二者完全等价（实测 16 个 h 值全部 `same`）。已在测试中锁定。

**`getRegion` 与逐点 `getValue` 不等价**：`add()` 的 `ySize == 1` 快路径**完全不使用 y**，
而 `getValue(x,y)` 走 `noise(x,y,0)` 会用到 y。两者结果不同——这是源实现的设计，
已写成「反等价」测试防止有人「优化」成一致。

## 8. 风险与开放问题

- **RISK-1（已缓解）**：浮点 FMA 收缩可能让 Rust 与 C++ 不一致。
  已实测 MSVC `/O2`、MSVC `/O2 /arch:AVX2`、GCC `-O2` 三者对 `ImprovedNoise` 输出**逐位一致**。
  仍需验证 Rust（rustc 默认不生成 FMA，除非 `-C target-feature=+fma`）。
- **RISK-2**：`add` 的 `yOld` 缓存依赖跨迭代可变状态。若 Rust 实现「优化」成每轮重算，
  浮点结果相同但会掩盖潜在的顺序依赖。测试需覆盖 `ySize>1` 且 `Y` 变化的场景。
- ~~**OPEN-Q-1**：`printf("random.get : %d\n", randomCopy.nextInt())` 是否保留？~~
  **已决（2026-12-07，用户选择 A）：保留随机数消耗，删除打印。**

  ⚠️ **勘误（2026-12-07）**：本卡初版断言「该 `nextInt()` 会推进 `random` 状态」是**错误的**。
  实测（`build/probe/rls_ctor.cpp`）证明：`Random randomCopy = random;` 复制了状态，
  `randomCopy.nextInt()` 只推进**副本**，主 `random` 状态不变（10 次 `nextDouble` 与全新实例完全一致）。

  因此：
  - **不需要**在 Rust 侧保留任何「空转的随机数消耗」；
  - 但**必须**保留 `randomCopy` 这次 `nextInt()` 的**结果**，因为它来自副本的初始状态；
    若将来要复刻该调试输出（例如诊断日志），需用副本重新计算；
  - 对 levelgen 的确定性**无影响**。

  结论不变（删除打印），但理由从「保留消耗」更正为「本就不消耗」。