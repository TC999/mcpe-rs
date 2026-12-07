# unsafe 使用登记表（unsafe-register.md）

> 规则见 [03-porting-rules.md](03-porting-rules.md) §11。**未登记 = 违规**（AGENTS.md 禁令 3）。
> 每次新增 `unsafe` 必须在同一 PR 内追加一行，并附 SAFETY 注释位置。

## 登记表

| ID | 位置（文件:行） | 级别 | 用途 | SAFETY 要点 | 替代方案 | 审查人 | 日期 |
|---|---|---|---|---|---|---|---|
| U-XXX | *(示例，勿当作真实条目)* crates/mc-platform/src/jni.rs:42 | L1 | JNI byte[] 零拷贝 | 指针来自 GetByteArrayElements，长度已校验，调用后立即 Release | 复制为 Vec（有拷贝开销） | - | - |

## 级别定义

| 级别 | 场景 | 要求 |
|---|---|---|
| L1 | 平台 FFI（JNI/ObjC/NDK/Win32） | 最小封装 + SAFETY 注释 + 集成测试 |
| L2 | 性能原语（SIMD、零拷贝解析） | 基准证明收益 ≥10%，否则改安全实现 |
| L3 | 字节解析（from_raw_parts 等） | 长度/对齐校验；优先安全实现 |

## 统计

| 项 | 值 |
|---|---|
| 当前条目数 | 0（除示例行外） |
| L1 / L2 / L3 | 0 / 0 / 0 |
| 最近审查日期 | - |

## 审查要求

- 新增条目需在评审检查单中单独勾选（05-workflow.md §3）
- 每季度复审一次：能否用安全代码替换；替换后删除条目并记录
