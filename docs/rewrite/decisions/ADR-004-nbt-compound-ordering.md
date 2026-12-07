# ADR-004: NBT Compound 采用 `BTreeMap`（键按字典序）

## 状态
已接受（2026-12-07）

> **修订记录**：本 ADR 的初版（同日早些时候）判定「Compound 必须保序，采用自研
> `Vec<(String, Tag)>`」，该前提**经实测证伪**。详见下文「背景」中的实验证据。

## 背景

### 初版判断为何是错的

初版依据是 03-porting-rules §8 的表述「字段顺序必须保留（写入顺序影响字节对拍）」。
但这句话的**依据不成立**：它假设源实现按插入顺序写出。

### 实测证据

源 `cpp/handheld/src/nbt/CompoundTag.h:26`：

```cpp
typedef std::map<std::string, Tag*> TagMap;
```

`std::map` 按键**字典序**遍历。实验（`build/probe/nbt_order.cpp`，编译源 `CompoundTag.h`
+ `Tag.cpp` + `DataIO.cpp`）按非字典序插入 `zeta, alpha, Mike, beta`，
经 `NbtIo::write` 后得到的字节序列：

```
0a 00 00                                    # TAG_Compound, 名字 ""
03 04 00 4d 69 6b 65 03 00 00 00            # TAG_Int  "Mike" = 3
03 05 00 61 6c 70 68 61 02 00 00 00         # TAG_Int  "alpha" = 2
03 04 00 62 65 74 61 04 00 00 00            # TAG_Int  "beta" = 4
03 04 00 7a 65 74 61 01 00 00 00            # TAG_Int  "zeta" = 1
00                                          # TAG_End
```

写出顺序为 `Mike → alpha → beta → zeta`，即 **`std::string` 的字典序**（大写字母 `M`=0x4D
小于小写 `a`=0x61），**不是**插入顺序。

### 由此产生的正确要求

L0 字节级等价要求 Rust 侧**同样按字典序写出**。`BTreeMap<String, Tag>` 正是这个语义，
且已在 std 中、零依赖、无需自研容器。

## 决策

**`Compound` 使用 `BTreeMap<String, Tag>`。**

- 与源 `std::map` 的遍历语义完全一致（同为字典序，同为 `std::string`/`String` 的字节序比较）
- 零新增依赖（P6 不动）
- 不变量天然成立：键唯一

## 备选（均已否决）

| 方案 | 否决理由 |
|---|---|
| 自研 `Vec<(String, Tag)>` 保序容器 | **前提错误**：源并不保插入序；反而会产生错误的字节序列 |
| `indexmap`（插入序） | 同上，且白名单外依赖 |
| `HashMap` | 遍历序不确定，无法对拍 |

## 后果

- 正面：实现最简（直接 std 容器）、语义与源逐位一致、少写约 80 行容器代码
- 负面：无法表达「同名键重复插入」——但源 `std::map::insert` 对已存在键也是**保留原值**，
  语义相同（见 `CompoundTag::put` 用 `insert` 而非 `operator[]`）

## 验证

- L0 对拍：由 C++ 参考实现生成的 `.dat` 样本，`encode(decode(bytes)) == bytes` 逐字节相等
- 键序用例：按非字典序插入，断言写出字节与 C++ 完全一致（覆盖大小写混合键）

## 教训（写入流程文档）

本 ADR 的初版**凭文档表述而非源码实证**做判断，被一次 5 分钟的编译实验推翻。
这正是章程 S1/S2 高于 S3/S4 的意义：**行为依据必须是源码或运行结果，不是文档转述。**
