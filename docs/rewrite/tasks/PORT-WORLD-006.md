---
id: PORT-WORLD-006
title: 移植 buildSurfaces 地表材质生成（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level_source.rs
  - crates/mc-world/tests/golden_surfaces.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/surfaces/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-006.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/RandomLevelSource.cpp
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-WORLD-005]
equivalence: L1
estimate: 1d
---

# PORT-WORLD-006 · buildSurfaces 地表材质

## 1. 目标

地形生成最后一环：把 `prepareHeights` 产出的裸 rock/water 区块，
按生物群系与噪声替换表层为 grass/sand/gravel/sandstone 等。

完成后可得到一个「完整但无装饰（无树/矿/洞）」的区块。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 三张噪声图 | - | - | `sandBuffer`(16×16)、`gravelBuffer`(16×1×16)、`depthBuffer`(16×16) | L1 |
| S-2 噪声尺度 | - | - | `s = 1/32`；sand 用 `(s,s,1)`；gravel 用 `(s,1,s)` 且 `y=109.01340f`；depth 用 `(s*2,s*2,s*2)` | L1 |
| S-3 随机数消耗顺序 | - | 每列 | 先 `sand`(1 次)，再 `gravel`(1 次)，再 `runDepth`(1 次)，**严格按此顺序** | L1 |
| S-4 sand 判定 | - | - | `sandBuffer + nextFloat*0.2 > 0` | L1 |
| S-5 gravel 判定 | - | - | `gravelBuffer + nextFloat*0.2 > 3` | L1 |
| S-6 runDepth | - | - | `(int)(depthBuffer/3 + 3 + nextFloat*0.25)` | L1 |
| S-7 基岩层 | - | - | `y <= nextInt(5)` → unbreakable(7) | L1 |
| S-8 空气重置 | - | `old == 0` | `run = -1` | L1 |
| S-9 表层判定 | - | `old == rock && run == -1` | 按 `runDepth` 与水位分支决定 `top`/`material` | L1 |
| S-10 水下 | - | `y < waterHeight && top == 0` | `temp < 0.15` → ice，否则 calmWater | L1 |
| S-11 **temp 硬编码为 1** | - | - | 源 `float temp = 1; // @todo` → **ice 分支永不触发** | L1 |
| S-12 表层放置 | - | - | `y >= waterHeight-1` → `top`，否则 `material` | L1 |
| S-13 run 递减 | - | `run > 0` | `run--`；`blocks = material` | L1 |
| S-14 砂岩 | - | `run == 0 && material == sand` | `run = nextInt(4)`；`material = sandStone(24)` | L1 |
| S-15 索引 | - | - | `offs = (z*16 + x)*128 + y`（**x/z 顺序与 prepareHeights 相反**） | L1 |

## 3. 源行为笔记

`RandomLevelSource.cpp:138-215`。

```cpp
int waterHeight = Level::DEPTH - 64;   // 64
float s = 1 / 32.0f;
perlinNoise2.getRegion(sandBuffer,   xo*16, zo*16, 0, 16, 16, 1, s, s, 1);
perlinNoise2.getRegion(gravelBuffer, xo*16, 109.01340f, zo*16, 16, 1, 16, s, 1, s);
perlinNoise3.getRegion(depthBuffer,  xo*16, zo*16, 0, 16, 16, 1, s*2, s*2, s*2);

for (x = 0..15) for (z = 0..15) {
    float temp = 1;                       // @todo: read temp from BiomeSource
    Biome* b = biomes[x + z*16];
    bool sand   = (sandBuffer[x + z*16]   + random.nextFloat()*0.2f) > 0;
    bool gravel = (gravelBuffer[x + z*16] + random.nextFloat()*0.2f) > 3;
    int runDepth = (int)(depthBuffer[x + z*16]/3 + 3 + random.nextFloat()*0.25f);
    int run = -1;
    char top = b->topMaterial, material = b->material;

    for (y = 127; y >= 0; y--) {
        int offs = (z*16 + x)*128 + y;
        if (y <= 0 + random.nextInt(5)) {
            blocks[offs] = unbreakable;
        } else {
            int old = blocks[offs];
            if (old == 0) { run = -1; }
            else if (old == rock) {
                if (run == -1) {
                    if (runDepth <= 0) { top = 0; material = rock; }
                    else if (y >= waterHeight-4 && y <= waterHeight+1) {
                        top = b->topMaterial; material = b->material;
                        if (gravel) { top = 0; material = gravel; }
                        if (sand)   { top = sand; material = sand; }
                    }
                    if (y < waterHeight && top == 0) {
                        if (temp < 0.15f) top = ice; else top = calmWater;
                    }
                    run = runDepth;
                    if (y >= waterHeight - 1) blocks[offs] = top;
                    else blocks[offs] = material;
                } else if (run > 0) {
                    run--;
                    blocks[offs] = material;
                    if (run == 0 && material == sand) {
                        run = random.nextInt(4);
                        material = sandStone;
                    }
                }
            }
        }
    }
}
```

**五个易错点**：
1. **`temp = 1` 是硬编码**（`@todo` 未完成）→ `temp < 0.15` 恒 false → **ice 分支死代码**
2. `nextInt(5)` 在 **y 循环内每层都调用**，即每列消耗 128 次随机数（加上初始 3 次）
3. `offs = (z*16 + x)*128 + y` —— 与 `prepareHeights` 的 `x<<11 | z<<7 | y` **不同**
   （两者数学上等价：`(z*16+x)*128+y = x*128 + z*2048 + y`，而 `x<<11|z<<7|y = x*2048 + z*128 + y`）
   **等等——这不等价！** 需实测确认。
4. `run == -1` 是「尚未找到表面」的哨兵；`runDepth <= 0` 时 `top = 0`（空气）
5. `run == 0 && material == sand` 时才转 sandstone，且 `run` 被重置为 `nextInt(4)`

## 4. 映射设计

- 在 `TerrainGenerator` 上新增 `build_surfaces(&mut self, x_offs, z_offs, blocks, biomes: &[BiomeKind])`
- 需要 `perlin_noise2` / `perlin_noise3`（当前是私有字段，改为 pub(crate) 或提供访问器）
- `random` 必须是**可变**的（`build_surfaces` 消耗随机数，影响后续特征装饰）
- 需要 `Tile::unbreakable=7`, `sand=12`, `gravel=13`, `sandStone=24` 常量
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [ ] 多组区块的方块数组与 C++ 逐字节相等
- [ ] 覆盖 grass/sand/gravel/sandstone/water/unbreakable/rock 全部输出
- [ ] 随机数消耗序列与源一致（通过后续 `random` 状态校验）
- [ ] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [ ] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `temp = 1` 硬编码 | `@todo` 未从 BiomeSource 读取 | **照抄硬编码 1** | 等价优先；若擅自读取真实温度会改变地形，破坏对拍。已登记 §8 |
| `sandBuffer` 等成员 | 成员数组复用 | 局部 `Vec` | 无行为差异 |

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
| `cargo test -p mc-world` | 31 单测 + 2 surfaces + 2 prepare + 2 heights + 3 biome + 4 chunk + 7 synth，全绿 |
| `python tools/golden/verify.py` | `OK（files=11, inputs=1, generator=golden@PORT-WORLD-006）` |

**对拍规模**：10 个区块 × 32768 字节 = **327,680 字节逐字节相等**。

方块覆盖：air / rock / grass / sand / sandstone / water / **bedrock** 全部出现。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 基岩层 `nextInt(5)` → `nextInt(4)` | ✅ |
| 地表窗口 `waterHeight-4` → `-3` | ✅ |
| `offs` 的 x/z 互换 | ✅ |
| 砂岩判定 `material == SAND` → `GRAVEL` | ✅ |
| **`temp = 1` → `0.1`** | ❌ **未捕获**（分支不可达，见 RISK-2） |

### 关键排查：为什么 `temp` 变异捕获不到

我没有把「未捕获」当作测试缺陷草草收尾，而是插探针实测：

1. 在 Rust 实现的 ice 分支内插入 `eprintln!`，跑 10 个测试区块 → **一次都没打印**
2. 排查第一重条件：`top == 0` 需要 `runDepth <= 0` → `chunk(18,-10)` 有 187 列满足
3. 排查第二重条件：`runDepth <= 0` 时地形高于水位，`y < waterHeight` 不成立
4. 结论：**两个条件互斥，冰分支是双重死代码**

所以 `temp` 的取值在该分支不可达时完全不影响输出，变异测试捕获不到是**正确结果**，
不是测试写坏了。真正的测试缺陷是「没有覆盖该分支」，已登记 OPEN-Q-3。

## 8. 风险与开放问题

- **OPEN-Q-1（需确认）**：源中 `temp = 1` 硬编码。这是原版缺陷（`@todo` 未完成）。
  按 03 §1「等价 ≠ 复刻 bug」：本卡**照抄**以保持地形一致。
  **注意**：即使修复成读取真实温度，ice 分支仍然不可达（见下方 RISK-2 结论）。
### RISK-2 / OPEN-Q-1 最终结论（实测，2026-12-07）

**`buildSurfaces` 的 ice 分支是双重死代码，`temp` 硬编码只是第二重。**

第一重（更根本）：进入 ice 分支需要 `top == 0`，而 `top` 只在 `runDepth <= 0` 时被设为 0。
但 `runDepth <= 0` 意味着 `depthBuffer <= -9` 附近，此时地形**高于水位**，
使得 `y < waterHeight` 在同一层不成立。两个条件互斥。

实测验证（`build/probe/ice_direct.cpp` + 在 Rust 实现中插入探针）：
- `chunk(18,-10)` 有 187 列 `runDepth <= 0`（第一重条件成立）
- 但在这些列上 `y < waterHeight` 均不成立
- 在 10 个测试区块上插入 `eprintln!` 探针，冰分支**一次都未进入**

因此：
1. 把 `temp = 1` 改成 `0.1` **不会改变任何输出**，变异测试无法捕获——这不是测试缺陷，
   而是该分支在当前地形下确实不可达。
2. 若要覆盖冰分支，必须构造人造输入（直接构造 `blocks` 与 `depthBuffer`），
   而不是靠真实地形。已登记为 OPEN-Q-3。

**这解释了 PORT-WORLD-005 中 ice 能出现的原因**：那是 `prepareHeights` 里的冰判定
（`yc*8+y < waterHeight` 且 `temp < SNOW_CUTOFF`），与 `buildSurfaces` 是两套独立逻辑。
`prepareHeights` 的冰判定可达，`buildSurfaces` 的不可达。
- **OPEN-Q-2（需人类判断）**：`buildSurfaces` 的 `offs` 公式与 `prepareHeights` 的
  x/z 角色互换（见上方 RISK-1 实测结论）。这可能导致地表材质被应用到**转置**的列上。
  两种可能：
  A) 源的本意（虽然可疑，但游戏实际运行就是这样）→ 照抄
  B) 源作者的笔误 → 但修复会改变地形，且需要证明「修复后更接近原版观感」
  本卡按 A 处理（照抄），因为 P2「行为等价优先」且无证据表明 B。
  若要修复，必须另立任务卡并提供视觉/行为证据。
### RISK-1 实测结论（2026-12-07）

**两个公式不等价，且差异是系统性的。**

```
prepareHeights:  offs = (x << 11) | (z << 7) | y   =  x*2048 + z*128 + y
buildSurfaces:   offs = (z*16 + x)*128 + y         =  z*2048 + x*128 + y
```

即 **x 与 z 的角色互换**。实测 4×4×4 采样中 48/64 不同，仅在 `x == z` 时重合。

含义：`buildSurfaces` 遍历 `(x, z)` 时读写的方块位置，与 `prepareHeights` 写入的
不是同一个 `(x, z)` —— 它实际处理的是**转置**后的列。

由于 `buildSurfaces` 是「读 old → 按规则替换」，转置不影响它对每个位置的判定逻辑，
但会影响**读取到的高度数据与噪声的对应关系**（噪声 buffer 是按 `x + z*16` 索引的）。

**本卡照抄源公式**，不做「修正」。是否属于 bug 需人类判断（见 OPEN-Q-2）。