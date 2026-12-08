---
id: PORT-RENDER-001
title: 移植 Tesselator 顶点累积与四边形展开（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/lib.rs
  - crates/mc-render/src/tesselator.rs
  - crates/mc-render/Cargo.toml
  - crates/mc-render/tests/golden_tesselator.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-001.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/Tesselator.h
  - cpp/handheld/src/client/renderer/Tesselator.cpp
  - cpp/handheld/src/client/renderer/VertecDecl.h
depends_on: [PORT-WORLD-022]
equivalence: L0
estimate: 2d
---

# PORT-RENDER-001 · Tesselator 顶点累积

## 1. 目标

移植 `Tesselator` 的**纯数据部分**：顶点累积、四边形→三角形展开、
颜色打包、缩放/偏移。

这是 M3 渲染管线的地基，且**完全不依赖 GPU**——可以在 CI 里逐位对拍。

## 2. 范围边界

| 项 | 本卡 | 理由 |
|---|---|---|
| `begin/end` 状态机 | ✅ | 纯状态 |
| `vertex/vertexUV` 顶点写入 | ✅ | 纯数据 |
| **四边形→三角形展开** | ✅ | 本卡核心 |
| `color` 系列（含 ABGR 打包） | ✅ | 纯位运算 |
| `tex` / `scale2d` / `resetScale` | ✅ | 纯数据 |
| `offset` / `addOffset` | ✅ | 纯数据 |
| `draw`（glDrawArrays） | ❌ | GPU 调用 |
| `end`（glBufferData） | ❌ | GPU 调用，只保留顶点数组 |
| VBO 管理（`vboIds`/`vboCounts`） | ❌ | GPU 资源 |
| `LOGI` 日志 | ❌ | 副作用 |

**关键设计**：Rust 侧的 `Tesselator::end()` 返回**顶点数组**（`Vec<Vertex>`），
不触碰 GPU。GPU 上传由 `mc-render` 的 wgpu 后端（后续卡）消费该数组。

## 3. 行为规格（Spec）

### 3.1 顶点结构（`VertecDecl.h`）

```cpp
struct VertexDeclPTC {
    float x, y, z;
    float u, v;
    unsigned int color;
};
```

即 **6 个 f32 = 24 字节**。注意 `normal` 字段在源中被注释掉了（`Tesselator.cpp:299-301`），
不在结构体里。

### 3.2 四边形展开（`Tesselator.cpp:258-309`）★ 本卡核心

```cpp
void Tesselator::vertex(float x, float y, float z) {
    count++;
    if (mode == GL_QUADS && (count & 3) == 0) {
        // 每第 4 个顶点到达时，先把前 2 个顶点复制一遍（构成两个三角形）
        for (int i = 0; i < 2; i++) {
            const int offs = 3 - i;          // i=0 ⇒ offs=3, i=1 ⇒ offs=2
            VERTEX& src = _varray[p - offs];
            VERTEX& dst = _varray[p];
            if (hasTexture) { dst.u = src.u; dst.v = src.v; }
            if (hasColor)   { dst.color = src.color; }
            dst.x = src.x; dst.y = src.y; dst.z = src.z;
            ++vertices; ++p;
        }
    }
    VERTEX& vertex = _varray[p];
    if (hasTexture) { vertex.u = u; vertex.v = v; }
    if (hasColor)   { vertex.color = _color; }
    vertex.x = _sx * (x + xo);
    vertex.y = _sy * (y + yo);
    vertex.z = z + zo;                       // ← z 不乘 _sx/_sy！
    ++p; ++vertices;
}
```

**四边形 ABCD 的展开顺序**（关键，极易写错）：

```
输入 4 顶点: v0 v1 v2 v3
第 4 个顶点到达时:
  先复制 p-3 (v0) → 输出
  再复制 p-2 (v1) → 输出
  然后写入 v3 本身
最终 6 顶点: v0 v1 v2 v0 v1 v3
```

即三角形 1 = `(v0, v1, v2)`，三角形 2 = `(v0, v1, v3)`。

**四个易错点**：

1. **`offs = 3 - i`**：i=0 取 `p-3`（v0），i=1 取 `p-2`（v1）。
   写成 `offs = 2 - i` 会取到 v1/v2，三角形错误。
2. **`z` 不乘缩放**：`vertex.z = z + zo`，而 x/y 乘 `_sx/_sy`。
   这是源的刻意设计（2D GUI 缩放不影响深度）。
3. **复制发生在「写入当前顶点之前」**：先 push 两个复制点，再写 v3。
4. **`count` 与 `p` 不同**：`count` 是**输入顶点数**（每 4 个触发一次），
   `p` 是**输出顶点索引**（每次触发 +2）。二者不等。

### 3.3 颜色打包（`Tesselator.cpp:192-212`）

```cpp
void Tesselator::color(int r, int g, int b, int a) {
    if (_noColor) return;
    // 钳位到 [0, 255]
    if (r > 255) r = 255;  ...  if (a < 0) a = 0;
    hasColor = true;
    _color = (a << 24) | (b << 16) | (g << 8) | (r);   // ABGR
}
```

**注意是 ABGR 而非 RGBA**（小端机上的 RGBA 字节序）。

浮点重载（`:182-185`）：
```cpp
void color(float r, float g, float b, float a) {
    color((int)(r * 255), (int)(g * 255), (int)(b * 255), (int)(a * 255));
}
```
**注意是 C 风格截断**（`(int)`），不是四舍五入。

### 3.4 其他

| 方法 | 行为 |
|---|---|
| `clear()` | `vertices=count=p=0`，`accessMode=STATIC`，`_voidBeginEnd=false` |
| `begin()` | 置 `tesselating=true`，重置 `p`/`vertices`/`count` |
| `tex(u,v)` | 存 `u/v`，置 `hasTexture=true` |
| `scale2d(sx,sy)` | `_sx *= sx; _sy *= sy`（**累乘**，不是赋值） |
| `resetScale()` | `_sx = _sy = 1` |
| `offset(x,y,z)` | `xo=x; yo=y; zo=z`（**赋值**） |
| `addOffset(x,y,z)` | `xo+=x; yo+=y; zo+=z`（**累加**） |
| `noColor()` | `_noColor=true` |
| `enableColor()` | `_noColor=false` |

## 4. 映射设计

- `mc_render::tesselator::Tesselator`
- `mc_render::tesselator::Vertex`（`#[repr(C)]`，6 个 f32）
- `Mode` enum：`Quads` / 其他
- `end() -> Vec<Vertex>`（不触 GPU）
- unsafe：**无**（`#[repr(C)]` 供后续 wgpu 使用）

## 5. 验收标准（Acceptance）

- [x] 四边形展开顺序 `v0 v1 v2 v0 v1 v3` 逐位一致
- [x] `z` 不乘缩放
- [x] ABGR 颜色打包逐位一致
- [x] 浮点颜色用截断而非四舍五入
- [x] `scale2d` 累乘、`offset` 赋值、`addOffset` 累加
- [x] `_noColor` 时 color 调用被忽略
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `_varray` 预分配 | `new VERTEX[maxVertices]`，超限越界写 | `Vec<Vertex>` 自动增长 | 源无边界检查，是潜在 UB；Rust 侧安全且可观测行为相同 |
| D-2 `instance` 全局单例 | `static Tesselator instance` | 调用方持有实例 | 消除全局可变状态 |
| D-3 `draw`/`end` 的 GL 调用 | 直接调 `glBufferData` 等 | 只返回顶点数组 | 见 §2 |
| D-4 `LOGI` | 打印顶点大小 | 省略 | 副作用 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-render
python tools/golden/verify.py
```

### 7.1 实测结果（2026-12-08）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 全绿（golden_tesselator 13 个） |
| `python tools/golden/verify.py` | `OK（files=31, inputs=1, generator=golden@PORT-RENDER-001）` |

**对拍规模**：17 个用例，其中 7 个顶点级（逐位比较 6 字段 × 最多 12 顶点）
+ 6 个颜色打包 + 4 个浮点颜色截断。

### 7.2 变异测试（04 §9 反作弊）

`build/mutate_tess.py` 注入 16 个缺陷，**16 个全部被捕获（100%）**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 四边形 `offs` 改 `2 - i` | ✅ |
| `z` 也乘缩放 | ✅ |
| `x` 不乘缩放 | ✅ |
| ABGR 改 RGBA | ✅ |
| 颜色不钳位 | ✅ |
| 浮点颜色四舍五入 | ✅ |
| `scale2d` 改赋值 | ✅ |
| `add_offset` 改赋值 | ✅ |
| `offset` 改累加 | ✅ |
| `noColor` 不生效 | ✅ |
| `begin` 不重置 `hasColor` | ✅ |
| 非四边形也展开 | ✅ |
| `count` 用 `p` 代替 | ✅ |
| 复制时不带纹理 | ✅ |
| 复制时不带颜色 | ✅ |
| `end` 不返回顶点 | ✅ |

### 7.3 ⚠️ 关键发现：四边形展开顺序是 `v0 v1 v2 v0 v2 v3`，不是 `v0 v1 v2 v0 v1 v3`

我最初写的单测预期是 `v0 v1 v2 v0 v1 v3`（直觉：复制前两个顶点）。
**测试失败**，golden 显示实际是 `v0 v1 v2 v0 v2 v3`。

重新推演源 `Tesselator.cpp:264-288`：

```cpp
for (int i = 0; i < 2; i++) {
    const int offs = 3 - i;
    VERTEX& src = _varray[p - offs];
    ...
    ++vertices;
    ++p;              // ← p 每轮都递增！
}
```

| 轮次 | 进入时 `p` | `offs` | `src = varray[p-offs]` | 实际取到 |
|---|---|---|---|---|
| i=0 | 3 | 3 | `varray[0]` | **v0** |
| i=1 | **4**（已递增） | 2 | `varray[2]` | **v2** |

所以三角形 2 是 `(v0, v2, v3)`，不是 `(v0, v1, v3)`。

**这个 bug 的隐蔽性**：两种展开都构成合法三角形扇，视觉上只是**第二个三角形的形状略变**，
不逐位对拍根本发现不了。这正是 §9 反作弊条款存在的理由。

### 7.4 其他两个发现

**1. `z` 不乘 `scale2d`**

```cpp
vertex.x = _sx * (x + xo);
vertex.y = _sy * (y + yo);
vertex.z = z + zo;          // ← 不乘缩放
```

源的刻意设计：2D GUI 缩放不应影响深度值。已由 `z_is_not_scaled` 与变异双重守护。

**2. `begin()` 会重置 `hasColor` / `hasTexture` / `_noColor`**

```cpp
void Tesselator::begin(int mode) {
    ...
    hasNormal = false;
    hasColor = false;
    hasTexture = false;
    _noColor = false;
}
```

容易误以为这些标志是「全局设置」而在 `begin` 前设一次即可。
实际上每次 `begin` 都会清空，必须在其后重新设置。

## 8. 风险与开放问题

- **RISK-1**：四边形展开的 `offs = 3 - i` 是本卡最易错处。
  写成 `2 - i` 会静默产出错误三角形，且**视觉上可能只是轻微形变**，
  必须靠逐位对拍才能发现。
- **RISK-2**：`z` 不乘 `_sx/_sy` 违反直觉。若「顺手统一」会让 2D GUI 的
  深度值错误。
- **RISK-3**：`(int)(r * 255)` 是截断。`0.999f * 255 = 254.745` 截断为 **254**，
  而非 255。若改用 `round` 会产生 ±1 的颜色差异。
- **OPEN-Q-1**：源 `VERTEX` 的 `normal` 字段被注释掉了（`Tesselator.cpp:299-301`），
  但 `hasNormal` 标志与 `normal()` 方法仍在。本卡只保留标志，不写 normal 字段。
