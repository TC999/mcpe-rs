# tests/golden · Golden Data

> 规范见 [04-verification.md](../../docs/rewrite/04-verification.md) §3。
> **本目录的生成产物由生成器产出，禁止手工编辑**（04 §3.2 / §3.4）；本 README 与目录结构除外。

## 当前内容（PORT-CORE-001）

| 路径 | 内容 | 等级 |
|---|---|---|
| `consts/shared_constants.json` | `SharedConstants` 常量表（源 `SharedConstants.h`） | L1 |
| `mth/sin_table.json` | 65536 项 sin 查表位模式（源 `util/Mth.cpp`） | L1 |
| `mth/cases.json` | `floor` / `intFloorDiv` / `invSqrt` / `sqrt` 用例 | L1 |
| `random/cases.json` | MT19937 `genrand_int32` 1000 项 + API 序列 200 组 | L1 |
| `nbt/cases.json` | NBT 10 用例的 C++ 编码字节流（hex）+ 结构描述 | L0 |
| `chunk/cases.json` | DataLayer 标量探针 + 整块序列化（81920 字节）的哈希与采样点 | L0 |
| `synth/cases.json` | ImprovedNoise/PerlinNoise 的偏移、置换表哈希、噪声采样、区域采样 | L1 |
| `biome/cases.json` | 64×64 生物群系查找表 + 决策树分支用例 | L1 |
| `heights/cases.json` | 地形高度场（6 区块 × 68 浮点） | L1 |
| `prepare_heights/cases.json` | 方块数组（10 区块 × 32768 字节的哈希 + 四类计数） | L1 |
| `surfaces/cases.json` | 地表材质后方块数组（10 区块的哈希 + 7 类方块计数） | L1 |
| `ore/cases.json` | OreFeature 6 用例（世界哈希 + 放置数 + 随机消耗序列） | L1 |
| `tile/cases.json` | 89 个方块的属性表（由 extract_tiles.py 生成） | L1 |
| `manifest.json` | 文件哈希 + 输入源文件哈希 + 生成器标识 | - |

浮点一律用 IEEE-754 位模式（8 位 hex 字符串）表达：无精度歧义、跨平台稳定。

## 重新生成

```bash
# 1) 构建 C++ 参考实现生成器（只读复用 cpp/handheld/src）
cmake -S cpp/tools/golden -B build/golden -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build/golden

# 2) 生成（从仓库根目录执行，--out 为相对仓库根的路径）
./build/golden/golden-gen.exe --out tests/golden
# Linux/macOS: ./build/golden/golden-gen --out tests/golden

# 3) 校验
python tools/golden/verify.py
cargo test --workspace
```

## 变更规则

- 任何 golden 变更必须**独立提交**，说明「为何原期望错 / 源或协议变更」（04 §3.4）。
- `manifest.json` 的 `inputs` 记录了 C++ 源文件哈希：源被改动而未重生成时，`verify.py` 会失败。
- 禁止把本目录的内容写进 `src`；测试只读引用。