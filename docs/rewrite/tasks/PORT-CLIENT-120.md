---
id: PORT-CLIENT-120
title: "粒子系统：Particle/ParticleEngine 与六种子类"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/particle.rs
  - crates/mc-client/src/particle_render.rs
  - crates/mc-client/src/particle_engine.rs
depends_on: [PORT-CLIENT-119, PORT-WORLD-022]
equivalence: L0
estimate: 1.5d
---

## 1. 目标

移植 `client/particle/`：`Particle` 基类、`ParticleEngine` 的桶管理与 tick 回收、
破坏/裂纹粒子生成，以及 `Particle::render` 的四边形几何。子类覆盖
Terrain/Smoke/Flame/Lava/Bubble/Crit 六种（Splash 与 WaterDrop 的父类缺失，暂以
Bubble 的 tick 语义登记为差异）。

## 2. 行为规格

- `Particle::Particle`（Particle.cpp:8-37）：速度抖动 ×0.4、归一化到 `0.4*speed`、
  `yd += 0.1`、`uo/vo = sharedRandom.nextFloat()*3`、`size = (r*0.5+0.5)*2`、
  `lifetime = (int)(4/(r*0.9+0.1))`
- `Particle::tick`（:54-72）：先 `xo=x`、`age++ >= lifetime → remove`、
  `yd -= 0.04*gravity`、move、三个 0.98 衰减、onGround 时 x/z ×0.7
- `Particle::render`（:74-94）：UV `(tex%16)/16`、步长 `0.999f/16`；
  四个顶点按 `(x-xa*r-xa2*r, y-ya*r, z-za*r-za2*r)` 顺序
- `TerrainParticle::render`（TerrainParticle.h:41-44）：UV 再加 `uo/4`，
  步长 `0.999f/16/4`
- `ParticleEngine::destroy`（ParticleEngine.cpp:100-119）：3×2×3 = **18** 个碎屑
  （yy 从 1 开始，不是 0）
- `ParticleEngine::crack`（:121-139）：位置随机抖动 + 按面贴边 + `setPower(0.2)` + `scale(0.6)`
- `ParticleEngine::render`（:40-72）：按 MISC/TERRAIN/ITEM 三个纹理桶分批次

## 3. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-7 随机源 | 全局 `Mth::_rand` / `Entity::sharedRandom`（时间播种） | 显式注入 `Random` 实例 | 跨进程不可复现，无法对拍 |
| 粒子碰撞 | `Entity::move` 完整求解 | 复用 `entity_move`（0.2 立方碰撞箱） | 与源同路径 |
| WaterDrop/Splash | 独立父类 | 未移植（父类源文件缺失） | 登记为未覆盖 |
| `ParticleEngine::render` 的 GL 状态 | 逐桶 bind + draw | 返回 `HudBatch`（按纹理分组） | 渲染后端解耦 |

## 4. 验收标准

- [x] `base_uv` / `terrain_uv` / 相机基向量 / 四边形顶点与 C++ 逐位一致
- [x] `destroy` 生成 18 个 Terrain 粒子；空气方块不生成
- [x] 六个子类的 tick 语义与源逐行对应
- [x] fmt / clippy 全绿

## 5. 证据

| 项 | 结果 |
|---|---|
| golden | `tests/golden/client/particle.json`（UV 14 项 + 3 组四边形 18 顶点） |
| 对拍 | `cargo test -p mc-client --test golden_particle` **2/2** |
| 单元 | `particle::tests`（UV 收缩、子 tile 步长、纹理桶常量）、`particle_engine::tests`（18 个碎屑 / 空气跳过） |