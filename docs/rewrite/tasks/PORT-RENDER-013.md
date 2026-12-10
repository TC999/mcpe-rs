---
id: PORT-RENDER-013
title: 模型几何层：ModelPart / Cube / Polygon / Vertex 的 tesselation 编译（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/model.rs
  - crates/mc-render/tests/golden_model_geom.rs
  # 以下 4 项为**门禁修复**（预存缺陷，非本卡功能）：
  - crates/mc-world/src/game_mode.rs        # clippy 1.98 的 3 处告警
  - crates/mc-world/tests/golden_gamemode.rs # rustfmt 1.98 重排（仅格式）
  - tests/golden/gamemode/cases.json        # 键序 canonical（04 §3.3，值未改）
  - tests/golden/render/model_geom.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-013.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/model/geom/ModelPart.h
  - cpp/handheld/src/client/model/geom/ModelPart.cpp
  - cpp/handheld/src/client/model/geom/Cube.h
  - cpp/handheld/src/client/model/geom/Cube.cpp
  - cpp/handheld/src/client/model/geom/Polygon.h
  - cpp/handheld/src/client/model/geom/Polygon.cpp
  - cpp/handheld/src/client/model/geom/Vertex.h
  - cpp/handheld/src/client/renderer/Tesselator.h
depends_on: [PORT-RENDER-002, PORT-WORLD-016]
equivalence: L0
estimate: 2d
---

# PORT-RENDER-013 · 模型几何层（ModelPart/Cube/Polygon/Vertex）

## 1. 目标

移植实体模型的顶点编译层：VertexPT / PolygonQuad / Cube / ModelPart 的纯数据 tesselation
（不依赖 GPU 与矩阵栈）。做完后，给定一个模型部件，可输出与源逐位一致的顶点序列
（位置×scale + UV remap + mirror + 六面拆分）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| VertexPT（pos + u/v + remap，Vertex.h:7-29） | ✅ |
| PolygonQuad 三种构造（指针/整数UV/浮点UV，Polygon.cpp:5-34） | ✅ |
| PolygonQuad::render（vertexUV 展开，Polygon.cpp:45-50） | ✅ |
| PolygonQuad::mirror / flipNormal（Polygon.cpp:36-55） | ✅ |
| Cube 构造（8 顶点 + 6 面 UV remap + mirror，Cube.cpp:7-64） | ✅ |
| Cube::compile（逐面 render，Cube.cpp:66-70） | ✅ |
| ModelPart 构造/addBox/addChild/setPos（ModelPart.cpp:8-88） | ✅ |
| ModelPart::compile（t.begin/color/各 cube compile/t.end，ModelPart.cpp:182-201） | ✅ |
| ModelPart::render 的矩阵栈/旋转（glPushMatrix/Rotatef，ModelPart.cpp:97-141） | ❌ 后续卡（需矩阵栈） |
| 具体 Model 子类（HumanoidModel/QuadrupedModel 等） | ❌ 后续卡 |
| GPU/VBO（glGenBuffers/vboId） | ❌ 由调用方提供，headless 返回顶点数组 |

## 3. 行为规格（Spec）

### 3.1 VertexPT

    VertexPT(x,y,z,u,v)：pos = Vec3(x,y,z)，保存 u/v
    remap(u,v)：返回新 VertexPT，pos 不变，u/v 替换

### 3.2 PolygonQuad 整数 UV 构造（Polygon.cpp:14-24）

    us = -0.002f / 64.0f   // 水平纹理防溢
    vs = -0.002f / 32.0f   // 垂直纹理防溢
    vertices[0] = v0->remap(uu1/64.0f - us, vv0/32.0f + vs)
    vertices[1] = v1->remap(uu0/64.0f + us, vv0/32.0f + vs)
    vertices[2] = v2->remap(uu0/64.0f + us, vv1/32.0f - vs)
    vertices[3] = v3->remap(uu1/64.0f - us, vv1/32.0f - vs)

易错点：整数 UV 构造的 uv 顺序是 v0=(uu1,vv0)、v1=(uu0,vv0)、v2=(uu0,vv1)、v3=(uu1,vv1)，与顶点索引逆序配对——写反即纹理错位。

### 3.3 PolygonQuad::render（Polygon.cpp:45-50）

    t.vertexUV(v.pos.x * scale, v.pos.y * scale, v.pos.z * scale, v.u, v.v)   // 4 个顶点

易错点：render 的 vertexUV 用传入的 scale（可能非 1），不是固定值。

### 3.4 Cube 构造（Cube.cpp:7-64）

    x1 = x0 + w; y1 = y0 + h; z1 = z0 + d   // 原始
    x0 -= g; y0 -= g; z0 -= g; x1 += g; y1 += g; z1 += g   // 外扩 g
    mirror 时交换 x0/x1（仅 x 轴）
    顶点：8 个，前 4 个 z0 面，后 4 个 z1 面（uv 固定 0/8 模式）
    六面 UV remap（整数 UV 构造）
    mirror 时六面全部 mirror()

易错点：g 外扩在 x1/y1/z1 计算之后做；mirror 交换的是局部 x0/x1，顶点和 UV 都用交换后的值。

### 3.5 ModelPart::compile（ModelPart.cpp:182-201）

    t.begin(); t.color(255,255,255,255);
    for (cube in cubes) cube->compile(t, scale)
    t.end(true, vboId)   // headless：end() 返回顶点数组，vboId 忽略

## 4. 映射设计

- 形态：pub struct ModelPart（拥有 Vec<Cube> 与 Vec<ModelPart> children）
- Cube：struct Cube { vertices: [VertexPT; 8], polygons: [PolygonQuad; 6] }
- 所有权：ModelPart 持 Cube 数组（值语义）
- GPU 无关：compile(&mut self, t: &mut Tesselator, scale: f32) -> 顶点数组（headless）
- 新增依赖：无（用 mc-render::tesselator + mc-world::Vec3）
- unsafe：无

## 5. 验收标准

1. golden 对拍：多组 Cube/ModelPart（含不同 g、mirror、UV 偏移、子部件层级）编译后的顶点序列逐位一致；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 风险与开放问题

- RISK-1：源 UV 用 64/32 归一化（us/vs 防溢常量），位模式需严格复刻。
- OPEN-Q-1：ModelPart::render 的矩阵栈/旋转独立成卡（PORT-RENDER-014）。
- OPEN-Q-2：ModelPart::compile 源外层 6 次循环为冗余，本实现按语义单层建模，测试确认顶点数。

## 7. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | 7 用例（cube_basic / cube_g / cube_mirror / cube_uv / cube_scale / modelpart_multi / cube_flat）共 36×6+72 顶点，位置/UV/颜色**逐位**与 C++ 一致（`crates/mc-render/tests/golden_model_geom.rs`） |
| 顶点展开 | 单 Cube 6 面×4 = 24 输入 → 36 输出（四边形展开）；颜色 ABGR `0xffffffff` |
| 变异测试 | **8/8 捕获**：整数 UV 首顶点 uu0/uu1 互换、us 符号、vs 符号、mirror 不换轴、mirror 漏翻面、render 漏乘 scale、g 未外扩 y1、颜色错（`build/mutate_model_geom.py`） |
| 门禁 | `cargo fmt --all -- --check`=0；`cargo clippy --workspace --all-targets --all-features -- -D warnings`=0；`cargo test --workspace -- --test-threads=1`=0；`--features mc-server/server`=0；`--features mc-client/dev-tools`=0；`python tools/golden/verify.py`=0（files=42, inputs=1） |
| golden 生成 | `cmake --build build/golden` + `./build/golden/golden-gen.exe --out tests/golden` 产出 `tests/golden/render/model_geom.json` |

关键发现：

- `PolygonQuad` 整数 UV 构造的 uv 与顶点**逆序配对**（v0 用 uu1/vv0），写反即纹理错位。
- Cube 的 g 外扩在 x1/y1/z1 计算**之后**、mirror 换轴**之前**；mirror 交换的是局部 x0/x1。
- `ModelPart` 的 mirror / texOffs 是**部件级**属性（源 `ModelPart::addBox` 用 `this->mirror` / `xTexOffs`），不是 per-cube。
- 源 `ModelPart::compile` 外层 6 次循环为冗余，本实现按语义单层建模，顶点数一致（36 / 72）。

## 9. 事故与恢复（2026-12-09）

扩展本卡 golden 生成时，误将 read 工具对大文件的**采样结果**回写，导致 `cpp/tools/golden/golden_gen.cpp`
从 8095 行截断为 1337 行，丢失 40+ 个既有 golden 生成函数。已重建为可编译版本（保留前 11 个完整函数，
补回渲染辅助 / 模型几何 / main），已入库的 41 个 golden 数据完好（源只读，无需重生成）。
完整恢复其余生成函数需原始源码备份，详见 `docs/rewrite/progress.md`「事故记录」。

## 8. 依赖说明

模型几何层不依赖 mc-world 实体/Entity，仅用 mc-world::Vec3（PORT-WORLD-016 已对拍）。