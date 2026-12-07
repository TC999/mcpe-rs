# ADR-004: NBT Compound 保序采用自研顺序容器

## 状态
已接受（2026-12-07，用户决策：自研）

## 背景

03-porting-rules.md §8 要求 NBT `Compound` **保留字段写入顺序**：MCPE 存档为 L0 字节级等价，
`encode(decode(bytes)) == bytes` 是硬指标。若用 `BTreeMap` 会按字典序重排，字节对拍必然失败。

原 C++ 实现中以 `std::map<std::string, Tag*>` 承载，但**字节顺序由写入顺序决定**（见 `cpp/handheld/src/nbt/`），
因此 Rust 侧不能依赖任何按键排序的容器。

02-architecture.md §12 依赖白名单未包含 `indexmap`，新增依赖需 ADR + 人类批准。

## 决策

**自研保序 `Compound`，不引入 `indexmap`。**

形态：`Vec<(String, Tag)>` + 惰性查找。理由：

- 顺序天然保真，`insert/remove/iterate` 语义直接对应原版写入序列；
- 零依赖（P6 依赖白名单不动）；
- NBT 树规模小（单个存档 Compound 常见 < 100 键），线性查找开销可忽略；
- 若后续基准证明是热点，可**在同一 API 后**换成内部哈希索引 + 顺序向量（约 30 行改动，调用方无感）。

## 备选

| 方案 | 否决理由 |
|---|---|
| `indexmap` | 白名单外依赖；为一个容器开 ADR 引入外部 crate 不划算 |
| `BTreeMap` | 重排 → L0 字节对拍必然失败（03 §8 明令禁止） |
| `Vec<(String, Tag)>` 直接当公开类型 | API 泄漏实现；外部可破坏唯一性不变量 |

## 后果

- 正面：零依赖、顺序绝对保真、可随时换内部表示而不改 API
- 负面：需要自写约 80 行容器 + 不变量测试（重复键必须拒绝、remove 保持相对顺序）
- 风险：线性查找在超大 Compound 上退化 → 由 §验证 的基准兜底

## 验证

- 不变量单测：重复键插入返回既有值不变 / `remove` 后其余键相对顺序不变 / 迭代顺序 == 插入顺序
- L0 对拍：MCPE 存档样本 `encode(decode(bytes)) == bytes` 逐字节相等（04 §4 对拍矩阵）
- 基准：`criterion` 建立 get/insert 基线，退化即触发内部表示替换
