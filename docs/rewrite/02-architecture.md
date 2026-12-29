# 02 · 目标架构（Architecture）

> 本文定义 Rust 重写的**静态结构**：workspace、crate 边界、所有权模型、线程/渲染/网络架构、依赖白名单。
> 修改本文任何「必须/禁止」条目需 ADR + 人类批准（AGENTS.md §4）。

## 1. 设计约束（来自原项目事实）

1. 原版逻辑是**单线程主循环**（tick + render 同线程），本重写一期保持该模型，避免并发语义漂移
2. 平台差异（Android/iOS/Win32/RPi）必须隔离在 `mc-platform`，业务代码不出现 `#[cfg(target_os)]` 分支（feature 选择平台实现除外）
3. 无渲染 dedicated server 必须可编译运行（对应原 `STANDALONE_SERVER`）
4. 存档（NBT）与网络协议必须**字节级兼容**（等价等级 L0）

## 2. Workspace 布局

```
mcpe-rs/
├── Cargo.toml                  # [workspace] members = crates/*
├── rust-toolchain.toml         # 固定工具链
├── crates/
│   ├── mc-core/                # 基础：数学、util、NBT、共享常量、随机数
│   ├── mc-world/               # 世界：level/chunk/tile/entity/ai/item/inventory/levelgen/phys
│   ├── mc-net/                 # 网络：RakNet 传输适配 + packet codec + 网络处理器
│   ├── mc-render/              # 渲染：tessellator、chunk mesh、模型、GUI 绘制、wgpu 后端
│   ├── mc-client/              # 客户端应用：主循环、Screen 栈、输入、声音
│   ├── mc-server/              # dedicated server（feature = "server"）
│   ├── mc-platform/            # 平台适配：win32 / android / ios / rpi
│   └── mc-tools/               # 工具：资产管线、golden 生成器（不进游戏构建）
├── assets/                     # 从 handheld/project/*/assets 复制（源只读）
├── tests/golden/               # golden data（见 04）
└── docs/rewrite/               # 本套规范
```

## 3. crate 职责与源目录映射

| crate | 对应原目录 | 主要内容 |
|---|---|---|
| `mc-core` | `src/util`, `src/nbt`, `SharedConstants` | `Mth`、`Random`、`DataIO`、`Tag`、常量表 |
| `mc-world` | `src/world/` | `Level`、`Chunk`、`Tile` 家族、`Entity` 家族、`Synth`/levelgen、`AABB`/物理、物品/合成/容器 |
| `mc-net` | `src/network/`, `src/raknet/` | `RakNetInstance`、`Packet` 家族（50 种）、`NetEventCallback`、`NATPunchHandler` |
| `mc-render` | `src/client/renderer/`, `model/`, `particle/` | `Tesselator`、`RenderChunk`、`LevelRenderer`、`GameRenderer`、实体渲染、模型 |
| `mc-client` | `src/client/`（除 renderer）、`main*.cpp` | `Minecraft`、`Gui`/Screen 栈、输入、`SoundEngine`、本地玩家 |
| `mc-server` | `src/server/`, `main_dedicated.cpp` | `ServerLevel`、`ServerPlayer`、命令行参数 |
| `mc-platform` | `src/platform/`, `AppPlatform*` | 音频后端、窗口/EGL、时间、线程封装、JNI/ObjC 桥 |
| `mc-tools` | `tools/` | WavToPCM、ImgToTex、golden 生成器、资产打包 |

## 4. 依赖方向（编译期强制）

```
mc-core ← mc-world ← mc-net ← mc-client ← mc-server
   ↑         ↑          ↑
   └── mc-render ───────┘
mc-platform ← mc-client / mc-server
mc-tools → (只依赖 mc-core/mc-world 的公开 API + 只读源文件)
```

| 允许 | 禁止 |
|---|---|
| `mc-world` → `mc-core` | `mc-core` → 任何上层 |
| `mc-render` → `mc-core`, `mc-world`（只读查询） | `mc-world` → `mc-render`（反向渲染依赖） |
| `mc-net` → `mc-core`, `mc-world` | `mc-net` → `mc-client` |
| `mc-client` → 以上全部 | `mc-world` → `mc-client` |
| `mc-server` → `mc-net`, `mc-world`, `mc-core` | `mc-platform` → 业务 crate（只允许反向） |

> 用 `cargo-deny` / 自定义 CI 脚本检查循环依赖；出现反向边即拒绝合并。

## 5. Feature 矩阵

| feature | 默认 | 作用 |
|---|---|---|
| `client` | ✅ | 构建客户端主程序 |
| `server` | ❌ | 构建 dedicated server（替代 `STANDALONE_SERVER`） |
| `gpu` | ✅ | 启用 wgpu 渲染；关闭时 `mc-render` 只提供 headless 网格构建 |
| `android` / `ios` / `win32` / `rpi` | ❌ | 选择平台实现（互斥，编译期唯一） |
| `dev-tools` | ❌ | 启用调试叠加层、场景回放、golden 导出 |

> 规则：业务代码禁止 `#[cfg(target_os)]`；平台差异只能通过 feature + `mc-platform` 的 trait 实现选择。

## 6. 核心所有权模型

### 6.1 世界与实体

```rust
// mc-world
pub struct World {
    entities: SlotMap<EntityId, Entity>,   // 唯一所有者
    players: SmallVec<[EntityId; 4]>,
    level: Level,
}

impl World {
    pub fn entity(&self, id: EntityId) -> Option<&Entity>;
    pub fn entity_mut(&mut self, id: EntityId) -> Option<&mut Entity>;
    pub fn level(&self) -> &Level;
}
```

- 实体**不持有** `&World`/`&Level`；需要世界信息的方法一律 `fn tick(&mut self, world: &mut World)` 形式
- 原 C++ 的 `Entity*` 裸指针字段 → `EntityId`（`slotmap` 的 `new_key_type!`）
- 实体间引用（如 `rider`、`owner`、`target`）→ `Option<EntityId>`
- **禁止** `Rc<RefCell<...>>` 互指；禁止 `Box::leak`

### 6.2 Level / ChunkSource

- `Level` 持有 `ChunkSource`（唯一所有者），`ChunkSource` 不反向持有 `Level`
- 区块坐标索引用 `HashMap<ChunkPos, Chunk>` + 访问器；热路径可换 `Vec` 索引表（需基准证明）
- 光照/高度图等派生数据挂在 `Chunk` 上，随区块生命周期管理

### 6.3 回调与观察者

- 原 `LevelListener` / `NetEventCallback` / `IConfigListener` → **事件枚举 + 队列**
- 同 tick 内同步分发可保留直接调用，但监听者集合改为 `Vec<ListenerId>` + 注册表，避免悬垂指针

### 6.4 全局状态

- 原 `SharedConstants`、静态表 → `mc-core::consts` 的 `const`/`static`（只读）
- 运行时单例（如 `Minecraft` app）→ 显式 `GameContext` 传参，禁止 `static mut`

## 7. 线程模型

```
┌──────────── 主线程（tick+render）────────────┐
│ World tick → 渲染提交 → 输入处理 → GUI        │
└──────┬───────────────────────┬───────────────┘
       │ 任务提交（rayon）      │ 结果回收（channel）
┌──────▼──────────┐    ┌───────▼──────────────┐
│ 区块生成/光照    │    │ 网络线程（raknet recv）│
│ 网格构建（可选） │    │ → mpsc → 主线程消费    │
└─────────────────┘    └──────────────────────┘
```

- 主线程持有唯一 `&mut World`；工作线程只接收不可变快照/参数，产出 `ChunkData` 等消息
- **禁止**跨线程共享 `&mut`；禁止在工作线程触碰 GPU 资源
- 网络层 `send` 可跨线程（内部有锁），`recv` 由主线程 drain

## 8. 渲染架构

| 原概念 | Rust 对应 | 说明 |
|---|---|---|
| `Tesselator`（立即模式顶点累积） | `MeshBuilder` | 写顶点缓冲，字段顺序固定，浮点精度保持 f32 |
| `RenderChunk`（display list 模拟） | `ChunkMesh`（wgpu buffer + 脏标记） | 区块变更 → 标脏 → 重建 → 上传 |
| `LevelRenderer` | `WorldRenderer` | 按区块/距离/视锥排序提交 |
| 固定管线状态（alpha test / fog / 光照） | pipeline + shader uniform/顶点色 | 语义映射表见 03 §10 |
| GUI（正交 2D） | 独立 2D pipeline，批量四边形 | 与 3D 分开 pass |

- 渲染后端用 `wgpu`；一期不追求性能超越原版，先保语义
- headless 模式（`--no-gpu`）必须可构建，用于 CI 与 server

## 9. 网络架构

```
mc-net
├── transport.rs      # trait Transport { send / recv / poll }；RakNet 实现 + MemoryTransport（测试）
├── protocol/
│   ├── ids.rs        # 包 ID 常量表（与 C++ 逐一对齐）
│   ├── packet.rs     # enum Packet { Login(..), MovePlayer(..), ... }
│   └── codec.rs      # encode/decode：字节级，显式大端/小端
├── handlers.rs       # ClientSideNetworkHandler / ServerSideNetworkHandler 的 Rust 化
└── nat.rs            # NATPunchHandler
```

- `Packet` 为 enum（50 个变体），codec 手写而非 derive，保证字节布局可控
- 所有变长整数、字符串长度前缀、压缩标记按原协议逐字段对齐，见 04 §4 对拍矩阵

## 10. 资源与工具管线

- `tools/*.py` 的行为（WavToPCM、ImgToTex、JConvert 等）用 `mc-tools` 复刻，并用同一输入对比输出
- 纹理图集：运行时按原 `terrain.png` 图集坐标索引（不做重排，避免 UV 漂移）
- `build.rs` 仅做索引生成与资源清单校验，不联网、不隐式修改源码

## 11. 错误处理与日志

- 每个 crate 定义 `Error`（`thiserror`），公共 API 返回 `Result<T, Error>`
- 不可恢复的不变量破坏才 `panic!`；IO/解析/网络一律 Result
- 日志用 `tracing`（`info!/warn!/error!`），禁止 `println!` 进库代码
- 原版断言 → `debug_assert!` + 明确的用户可见错误路径

## 12. 依赖白名单（新增需 ADR + 人类批准）

| 用途 | crate | 备注 |
|---|---|---|
| 图形 | `wgpu` | 主后端；GLES 兼容层一期不做 |
| 窗口/输入 | `winit` | 桌面；Android 用 `android-activity` |
| 数学 | `glam` | f32 为主，保留原版 double 精度处显式 f64 |
| 实体索引 | `slotmap` | 替代裸指针网 |
| 错误 | `thiserror` | 分 crate 错误 |
| 日志 | `tracing` + `tracing-subscriber` | |
| 并行 | `rayon` | 仅区块生成/网格 |
| 音频 | `kira`（`cpal` 后端） | 3D 定位音效；PORT-PLAT-001 启用 `aac` + `isomp4` feature（AAC/M4A 解码，传递引入 symphonia 系列；ADR-006） |
| 网络 | `rust-raknet`（或自研，见 ADR） | 协议兼容性另评 |
| 图像 | `image` | 替代 libpng |
| 字节序 | `byteorder` | 协议/存档 |
| NBT | 自研（`mc-core::nbt`） | 优先保证字节兼容；`fastnbt` 仅参考 |
| 位标志 | `bitflags` | |
| 随机 | `rand`（或自研 LCG 对齐原版） | levelgen 必须对齐原算法 |
| 噪声 | 自研/对照原 `Synth` | 不直接换 `noise` 除非逐点对拍通过 |
| 平台 | `android-activity`, `objc2` | 按平台启用 |
| 基准 | `criterion`（dev） | |

## 13. 工具链与 MSRV

- 固定 `rust-toolchain.toml`；MSRV 以 CI 实际矩阵为准（建议 ≥ 1.85；kira 0.12 为 edition 2024）
- 平台矩阵：Windows x64（主）、Linux x64（CI/server）、Android arm64、iOS arm64（后置）
- 强制 `rustfmt` + `clippy`（`-D warnings`）+ `cargo test`

## 14. 初始 ADR 清单（待写）

| ADR | 主题 |
|---|---|
| ADR-001 | 渲染后端选型：wgpu vs glow |
| ADR-002 | RakNet 复用 vs 自研协议栈 |
| ADR-003 | 实体模型：slotmap+trait vs ECS |
| ADR-004 | NBT 编解码：自研 vs fastnbt |
| ADR-005 | 平台入口：android-activity vs 保留 Java 壳 |

## 15. 变更记录

| 版本 | 日期 | 摘要 |
|---|---|---|
| v0.1 | 2026-12-06 | 首版 |
