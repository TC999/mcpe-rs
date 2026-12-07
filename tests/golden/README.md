# tests/golden · Golden Data

> 规范见 [04-verification.md](../../docs/rewrite/04-verification.md) §3。
> **本目录的生成产物由生成器产出，禁止手工编辑**（04 §3.2 / §3.4）；本 README 与目录结构除外。

## 当前内容（PORT-CORE-001）

| 路径 | 内容 | 等级 |
|---|---|---|
| `consts/shared_constants.json` | `SharedConstants` 常量表（源 `cpp/handheld/src/SharedConstants.h`） | L1 |
| `manifest.json` | 文件哈希 + 输入源文件哈希 + 生成器标识 | - |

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
