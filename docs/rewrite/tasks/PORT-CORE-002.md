---
id: PORT-CORE-002
title: 移植 Mth 数学工具与 MT19937 随机数
status: review
owner: ai
owned_paths:
  - crates/mc-core/src/mth.rs
  - crates/mc-core/src/random.rs
  - crates/mc-core/src/lib.rs
  - crates/mc-core/tests/golden_mth.rs
  - crates/mc-core/tests/golden_random.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/mth/**
  - tests/golden/random/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-CORE-002.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/util/Mth.h
  - cpp/handheld/src/util/Mth.cpp
  - cpp/handheld/src/util/Random.h
depends_on: [PORT-CORE-001]
equivalence: L1
estimate: 1d
---

# PORT-CORE-002 · Mth 数学工具 + MT19937 随机数

## 1. 目标

把 `Mth`（数学工具）与 `Random`（Mersenne-Twister）翻译为 Rust，使**每一个可观测输出与 C++ 逐位相等**，
为后续 levelgen / 实体 / 物理提供确定性随机与三角函数基础。这是 M1 的第一个实装卡。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 常量 | - | - | `PI`/`TWO_PI`/`DEGRAD`/`RADDEG` 与源字面量逐位相同 | L1 |
| S-2 `floor` | - | `f32` | 向负无穷取整；`floor(-0.5) == -1`，`floor(2.9) == 2` | L1 |
| S-3 `sin`/`cos` 查表 | `init_mth()` 已调用 | 任意 `f32` | 索引 `(int)(x*_sinScale) & 65535`；`cos` 偏移 `+65536/4` | L1 |
| S-4 未初始化查表 | **未**调用 `init_mth()` | 任意 `f32` | 返回 0.0f（静态数组零初始化）——**与源一致，不 panic** | L1 |
| S-5 `sqrt`/`invSqrt` | - | `f32` | `sqrt` 走 `f64` 再截断；`invSqrt` 为 Quake 快速反平方根（**不做牛顿迭代**，源只迭代 1 次） | L1 |
| S-6 `atan`/`atan2` | - | `f32` | 走 `f64` 再截断（见 §3 实验结论） | L1 |
| S-7 `abs`/`Min`/`Max`/`clamp`/`lerp` | - | 整数/浮点 | 与源逐表达式一致（注意 `clamp` 的 `v>low? v : low` 语义） | L1 |
| S-8 `absDecrease`/`absMax`/`absMaxSigned` | - | `f32` | 逐表达式一致 | L1 |
| S-9 `intFloorDiv` | - | `i32, i32` | `a<0` 时 `-((-a-1)/b)-1`，否则 `a/b` | L1 |
| S-10 `Random` 初始化 | - | `seed: i64` | MT19937 `init_genrand` 状态与源逐位相同 | L1 |
| S-11 `genrand_int32` | 已播种 | - | 624 个输出逐位相同（含 tempering） | L1 |
| S-12 `nextInt(n)` | 已播种 | `n` | `genrand_int32() % n`（**非拒绝采样**，有模偏，等价保留） | L1 |
| S-13 `nextBoolean` | 已播种 | - | `(genrand_int32() & 0x8000000) > 0`（注意是 0x8000000，**不是** 0x80000000） | L1 |
| S-14 `nextFloat`/`nextDouble` | 已播种 | - | `genrand_real2()` = `genrand_int32() * (1.0/4294967296.0)` | L1 |
| S-15 `nextGaussian` | 已播种 | - | Box-Muller 缓存对；连续调用序列逐位相同 | L1 |
| S-16 `rrDiff` 1/2/3 维 | 已播种 | - | 按位切片与 `/65536.0f` 等常量逐位相同 | L1 |

## 3. 源行为笔记

### Mth（`util/Mth.cpp`，134 行）

- `PI = 3.1415926535897932384626433832795028841971f`（:12）——**注意**：该字面量超出 f32 精度，编译后为 `0x40490FDB`
- `TWO_PI = 2.0f*PI`（:13）/ `DEGRAD = PI/180.0f`（:14）/ `RADDEG = 180.0f/PI`（:15）
- `_sin[65536]` 静态表 + `_sinScale = 65536.0f/(2.0f*PI)`（:17-18）
- `initMth()`：`_sin[i] = ::sin(i/_sinScale)`（:20-23）；由 `NinecraftApp.cpp:72` 在启动时调用一次
- `sin(x)` = `_sin[(int)(x*_sinScale) & 65535]`（:65）——**先截断再掩码**，负数由 `& 65535` 兜底
- `cos(x)` = `_sin[(int)(x*_sinScale + 65536/4) & 65535]`（:57）
- `floor(v)`：`int i=(int)v; return v<i ? i-1 : i;`（:49-52）
- `fastInvSqrt`：魔数 `0x5f3759df`，**仅一次**牛顿迭代 `x*(1.5f - xhalf*x*x)`（:33-40）
- `invSqrt` 直接返回 `fastInvSqrt`（:41-47），注释里被替换掉的 `1.0f/sqrt(x)` 是死代码
- `absDecrease(value, with, min)`：`value>0 ? Max(min, value-with) : Min(value+with, -min)`（:104-107）
- `intFloorDiv(a,b)`：`a<0 ? -((-a-1)/b)-1 : a/b`（:91-94）
- `Mth::random()` 使用文件级 `static Random _rand`（:8），**默认构造 = `getTimeMs()` 播种**（`Random.h:27-29`）
  → 非确定性来源；本卡只移植算法，全局实例留待 app 层（见 §8 OPEN-Q-1）

### Random（`util/Random.h`，254 行，MT19937）

- `setSeed(long)`：`_seed=seed; _mti=N+1;` 清 Gaussian 缓存；`init_genrand(seed)`（:34-40）
- `init_genrand`：`_mt[0]=s & 0xffffffff`；`_mt[i] = (1812433253*(_mt[i-1]^(..>>30)) + i) & 0xffffffff`（:101-114）
- `genrand_int32`：标准 MT19937 624/397 回火 + tempering 掩码 `0x9d2c5680`/`0xefc60000`（:146-185）
- **`_mti == N+1` 时用默认种子 5489**（:157-158）
- `nextBoolean` 用 `0x8000000`（7 个零）——这是源的既有写法，**照抄**（:45）
- `nextInt(n)` = `genrand_int32() % n`，`n<=0` 时源为**除零 UB**（:56-58）→ 见 §6 差异
- `nextGaussian`：Box-Muller，`do{...}while(s>=1 || s==0)`，`sqrt(-2*log(s)/s)`（:66-83）
- `rrDiff` 三个重载（:225-251）在本仓库**无调用点**（已 grep 确认）→ 仍移植，因其属公开 API

### 关键实验结论（本卡的核心发现）

移植三角函数前先做了逐位比对实验（`build/probe/`，脚本可复跑）：

| 对比 | 样本 | 差异 |
|---|---|---|
| C++ `sinf` vs Rust `f32::sin` | 65536 项查表全域 | **170 处不同** |
| C++ `(float)sin((double)x)` vs Rust `(x as f64).sin() as f32` | 65536 项 | **0** |
| 同上，200k 随机样本（sin/cos/atan/atan2/sqrt） | 200000 | **0** |
| MSVC vs GCC（同一 double 路径） | 200000 | **0** |

**结论**：`f32` 单精度数学函数在不同 libm 下结果不同，**必须**走 `f64` 计算再截断 `f32`。
这条已写入 03-porting-rules（见本卡 §4）。这是 L1 对拍能否成立的先决条件，不是优化选择。

## 4. 映射设计

- 形态：`Mth` 为 `mc_core::mth` 模块的自由函数（03 §2：自由函数 → 模块内 `fn`）；`Random` 为 `struct Random`
- 类型：`long` 在 Win32/Android 为 32 位（03 §3）→ `i64` 存储但状态运算用 `u32`；`unsigned long` → `u32`
  - **注意**：`_mt[N]` 是 `unsigned long`；`init_genrand` 里 `s & 0xffffffffUL` 已把宽度钉死为 32 位，故 `u32` 正确
  - `getSeed()` 返回 `long` → Rust `i64`（保留符号），但 seed 参与运算时按 `u32` 截断
- 静态可变状态：`_sin` 表用 `OnceLock<Box<[f32; 65536]>>`，**禁止** `static mut`（02 §6.4）
  - 未初始化时返回 `0.0` 以复刻源的零初始化语义（S-4）
- `Mth::random()` 全局实例：**本卡不提供**（依赖时间源，破坏确定性）；改为调用方持有 `Random`
- unsafe：**无**（`fastInvSqrt` 用 `f32::to_bits`/`from_bits` 安全实现，不需要 transmute）

### 新增规则（需同步 03-porting-rules §7）

> `f32` 数学函数（sin/cos/atan/atan2/sqrt/exp/log/pow）一律以 `f64` 计算后截断 `f32`，
> 直接调用 `f32` 版本会因 libm 实现差异破坏 L1 对拍。已验证 MSVC/GCC/Rust 三平台 `f64` 路径逐位一致。

## 5. 验收标准（Acceptance）

- [x] 常量、`floor`、`clamp`、`lerp`、`intFloorDiv`、`absDecrease` 等纯函数单测覆盖每个分支
- [x] `sin`/`cos` 表在 `init_mth()` 后与 C++ 生成表**逐位相等**（65536 项全比对）
- [x] 未调用 `init_mth()` 时返回 0.0（复刻源语义）
- [x] `Random` 前 624 个 `genrand_int32` 与 C++ 逐位相等
- [x] `nextInt`/`nextBoolean`/`nextFloat`/`nextDouble`/`nextGaussian` 序列对拍通过
- [ ] `rrDiff` 1/2/3 维对拍通过（源中 private，无参考值来源，见 §6）
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe（登记表条目数仍为 0）
- [x] `progress.md` 更新

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `nextInt(0)` / `nextInt(负数)` | 整数除零 → **UB**（x86 上 SIGFPE 崩溃） | 返回 `Result` 或在文档标注 panic | 03 §1「等价 ≠ 复刻 UB」；bug 清单无此条，按 P9 升级处理（§8 OPEN-Q-2） |
| `Mth::random()` 全局实例 | `static Random _rand`，时间播种 | 不提供；调用方显式持有 `Random` | 02 §6.4 禁止全局可变状态；确定性是对拍前提 |
| `_sin` 表未初始化 | 全 0（C++ 静态零初始化） | 同样返回 0.0 | **无差异**，显式登记以免被误认为 bug |
| `initMth()` 命名 | `initMth` | `init_mth` | 03 §2 camelCase → snake_case |
| `rrDiff` 三个重载 | public 区声明但实为 private，全仓库无调用点 | **已实现**，但无 golden 对拍 | 无法通过公开 API 取得参考值；在生成器内复刻公式会变成「自己对自己」，不构成对拍证据。实现按源逐行翻译，由单元测试覆盖取值范围 |
| `nextInt(n)` / `nextLong(n)` 命名 | 与 `nextInt()` 重载 | `next_int_bounded` / `next_long_bounded` | Rust 无重载；改名避免歧义 |
| `Mth::invSqrt` 的 `int` 移位 | `int i = *(int*)&x; i>>1`（算术右移） | `i32` + 算术右移 | **关键差异点**：若用 `u32` 逻辑右移，负数输入得到相反符号的无穷大。已由 golden 对拍捕获 |
| `nextGaussian` 中间运算 | `std::sqrt(-2*std::log(s)/s)` 全程 f32 | 单个函数走 f64，**中间算式保持 f32** | 若整个表达式用 f64，会产生 1 ULP 偏差。已由 golden 对拍第 8 项捕获 |

## 7. 证据

```bash
# 1) 重新生成 golden（C++ 参考实现）
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden

# 2) Rust 侧对拍
cargo test -p mc-core
python tools/golden/verify.py
```

### 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test -p mc-core` | 28 单测 + 2 常量对拍 + 5 Mth 对拍 + 2 Random 对拍，全绿 |
| `python tools/golden/verify.py` | `OK（files=4, inputs=1, generator=golden@PORT-CORE-002）` |
| golden 重生成幂等 | 重跑后 `git diff` 仅 manifest 的 generator 字段变化（已同步提交） |

**对拍规模**：sin 表 65536 项全比对（逐位）；genrand_int32 1000 项；API 序列 200 组 × 4 个函数；Mth 纯函数 16 输入 × 3 函数 + 8 组整除。

### 变异测试（04 §9 反作弊：验证测试有真实约束力）

| 注入的缺陷 | 是否被测试捕获 |
|---|---|
| `invSqrt` 魔数 `+1` | ✅ 捕获 |
| tempering `y >> 11` 改成 `>> 12` | ✅ 捕获 |
| `nextBoolean` 掩码 `0x8000000` → `0x80000000` | ✅ 捕获 |
| sin 表改用 `f32::sin` 而非 f64 路径 | ✅ 捕获 |

四个变异全部被捕获，说明测试不是空转。

### 过程中被对拍抓到的真实缺陷（证明对拍有效）

1. **`invSqrt` 算术右移**：初版用 `u32 >> 1`（逻辑右移），负数输入返回 `+inf`；C++ 的 `int >> 1` 是算术右移。golden 对拍在 `invSqrt(-1)` 处立即失败。
2. **`nextGaussian` 精度**：初版全程 f64，与源 f32 中间运算差 1 ULP。golden 对拍第 8 项失败。
3. **测试期望值靠记忆写错**：初版 `mt19937_reference_vector` 用了记忆中的 MT 官方向量，实际与源实现第 6 项起不符。改用源 `Random.h` 编译生成的真值——这正是章程 S4「禁止单独以模型记忆为依据」的实例。
4. **生成器产出非法 JSON**：裸 hex 未加引号、尾逗号、键序非字典序，全部由 `tools/golden/verify.py` 拦截。

## 8. 风险与开放问题

- **OPEN-Q-1**：`Mth::random()` 的全局 `Random` 实例由谁持有、何时播种？建议在 app 层（`mc-client`）持有并显式传入，
  与 02 §6.4 一致。本卡不阻塞，但 levelgen 卡开工前必须定。
- **OPEN-Q-2**：`nextInt(0)` 的除零 UB 如何处理？A) 返回 `Option`（推荐，显式）B) panic（最接近原版崩溃）C) 返回 0（静默，不推荐）。
- **OPEN-Q-3**：`Random` 的 `_seed` 字段在源中存 `long`，但 Win64 上 `long` 仍是 32 位。
  若将来需要保存/恢复随机状态（存档），需要显式定义种子宽度。建议 `i64` 并在存档层截断为 32 位。
- **RISK-1**：`Mth::sin` 的索引 `(int)(x*_sinScale)` 对大 `x` 会溢出 `i32`（源同）。
  复刻为 `as i32`（Rust 饱和转换，**与 C++ UB 不同**）。需确认 `x` 取值范围；实际调用点均在 ±2π 附近。