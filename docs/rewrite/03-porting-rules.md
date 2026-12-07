# 03 · C++ → Rust 移植规则手册

> 本文是 AI 编写 Rust 代码时的**逐条对照表**。原则：**先规格后代码、最小映射、不发明 API、不顺手优化**。
> 任何偏离本手册的写法，必须在任务卡「差异记录」中说明理由。

## 1. 总则

1. **语义优先**：先问「原 C++ 在这里观察到什么行为」，再问「Rust 怎么写」；顺序颠倒即违规
2. **最小映射**：一个 C++ 概念对应一个 Rust 概念；不合并、不抽象、不「顺便」加缓存/泛型
3. **不发明 API**：禁止引入源文件没有的状态、参数、返回值；需要扩展时先改任务卡
4. **差异显式化**：任何有意偏离（修 bug、换算法、改类型）都写入任务卡，未登记即视为缺陷

## 2. 命名映射

| C++ | Rust | 说明 |
|---|---|---|
| `class Level` / `struct AABB` | `struct Level` / `struct Aabb` | 类型名保持大驼峰；缩写按 Rust 习惯（AABB→Aabb） |
| `void tick()` | `fn tick(&mut self)` | 方法名 camelCase → snake_case |
| `int getX() const` | `fn x(&self) -> i32` | getter 去掉 `get_` 前缀（与 Rust 惯例一致）；保留原语义 |
| `bool isAlive() const` | `fn is_alive(&self) -> bool` | |
| `m_pos` / `this->pos` | `pos` | 成员去前缀 |
| `static const int MAX_X` | `const MAX_X: i32` | 常量 SCREAMING_SNAKE |
| `namespace net.minecraft.world` | `mod world` / crate 路径 | 包路径 → 模块层级 |
| `enum TileType { AIR, STONE }` | `enum TileKind { Air, Stone }` | 枚举变体 PascalCase |
| 自由函数 `void swap(a,b)` | `fn swap(a: &mut T, b: &mut T)` | 或关联函数 |
| `typedef std::vector<Entity*> EntityList` | `type EntityList = Vec<EntityId>` | 类型别名保留意图 |

**必须保留原名的情况**：协议字段名、NBT 键、资源路径、语言文件 key、命令名。这些是外部契约，改名即破坏兼容。

## 3. 类型映射

| C++ | Rust | 注意 |
|---|---|---|
| `int` / `int32_t` | `i32` | 原版大量用 int 表示坐标/ID |
| `unsigned int` / `uint32_t` | `u32` | 位掩码场景保持无符号 |
| `short` / `int16_t` | `i16` | 区块高度、NBT Short |
| `long` | `i32`（Win32/Android 32 位）或 `i64` | **必须查平台**：原注释提到「seed 常量对 long 太大」，此处显式用 `i64` 并登记 |
| `long long` / `int64_t` | `i64` | |
| `size_t` | `usize` | 仅容器长度/索引 |
| `float` | `f32` | 渲染/物理主类型 |
| `double` | `f64` | 原版混用处逐函数确认，禁止全局替换 |
| `char` | `u8` / `i8` | 按用途；文本用 `u8` |
| `std::string` | `String` | 传参用 `&str` |
| `const std::string&` | `&str` | |
| `std::vector<T>` | `Vec<T>` | |
| `std::map<K,V>` | `BTreeMap<K,V>`（需有序）或 `HashMap` | 遍历顺序影响行为时必须 BTreeMap |
| `std::set<T>` | `BTreeSet<T>` | 原版 tick 集合依赖有序 |
| `std::list` | `VecDeque` / `Vec` | 按插入删除模式 |
| `T*`（非拥有） | `&T` / `&mut T` | 生命周期由调用方保证 |
| `T*`（拥有） | `Box<T>` | 或 `Option<Box<T>>` |
| `T* arr + len` | `&[T]` / `Vec<T>` | |
| `void*` | 泛型或 enum | 禁止裸 `*mut c_void`，FFI 除外 |
| 函数指针 | `fn(..)` / `Box<dyn Fn(..)>` | 回调优先事件化（§5.2） |
| `std::shared_ptr`（无） | `Rc<RefCell<T>>` **慎用** | 原版没有；引入前需 ADR |

## 4. 类层次映射决策树

```
该类型是否「由代码枚举完」的封闭集合？
├── 是 → enum（每个变体可带数据），方法用 impl + match
│        适用：Packet(50)、Tile(44)、Item(20)、Tag(11)、Particle(12)、Feature(12)
└── 否 → 是否有多种实现共享行为？
        ├── 是 → trait
        │        适用：Entity、Screen、EntityRenderer、LevelListener、AppPlatform
        │        规则：跨模块/异构容器 → Box<dyn Trait>；单态热路径 → 泛型 <T: Trait>
        └── 否 → struct（+ derive(Clone, Debug, PartialEq)）
                 适用：ItemInstance、AABB、Vec3、ChunkPos 等数据类
```

**判定示例**

| 原类型 | 形态 | 理由 |
|---|---|---|
| `Tile` 及 44 子类 | `enum TileKind` + `impl Tile` | 方块 ID 封闭，行为按 ID 分派；避免 44 个 `dyn` 分配 |
| `Packet` 及 50 子类 | `enum Packet` | 网络包 ID 封闭，codec 用 match |
| `Entity` → `Mob` → `Animal/Monster` | `trait Entity` + 具体 struct | 实体数量动态、需异构容器；层次用 trait 组合 |
| `Screen` 及 26 子类 | `trait Screen` + `Vec<Box<dyn Screen>>` | 界面栈动态 |
| `Tag` 及 11 子类 | `enum Tag` | NBT 类型封闭 |
| `LevelListener` | `trait` + 事件枚举 | 见 §5.2 |

## 5. 所有权与生命周期

### 5.1 裸指针网 → SLOTMAP + ID

原代码：实体互相持有裸指针（`Entity* rider`、`Player* owner`、`Level* level`）。

```rust
// 反例（禁止）
struct Entity { level: &'static Level, target: *mut Entity }

// 正例
new_key_type! { pub struct EntityId; }

struct Entity {
    rider: Option<EntityId>,
    target: Option<EntityId>,
}

struct World {
    entities: SlotMap<EntityId, Entity>,
    level: Level,
}
```

- 查找用 `world.entities.get(id)`；删除后 ID 失效（slotmap 的 generation 防止 ABA）
- 跨 tick 保存的引用必须存 `EntityId`，禁止存 `&Entity`
- 需要「实体 + 世界」同时可变时，按字段拆分借用；拆不开则用 `world.split_entity_mut(id)` 辅助方法，**禁止**整体 `RefCell`

### 5.2 回调/监听器 → 事件队列

```rust
// 原：void LevelListener::tileChanged(int x, int y, int z)
// Rust：事件枚举 + 注册表
pub enum WorldEvent {
    TileChanged { pos: TilePos, old: TileId, new: TileId },
    EntityAdded(EntityId),
    EntityRemoved(EntityId),
}

pub struct EventBus { listeners: Vec<Box<dyn Fn(&WorldEvent)>> }
```

- 同一 tick 内必须同步可见的事件：直接调用（保持原语义）
- 原版延迟/排队的更新（如 `tickNextTickData`）：显式 `PendingUpdates` 队列，顺序必须稳定

### 5.3 拥有关系表

| 所有者 | 被拥有 | 备注 |
|---|---|---|
| `MinecraftApp` | `Level`、`Options`、`Gui`、`SoundEngine` | 应用级单例，显式字段 |
| `Level` | `ChunkSource`、`LevelData`、`Dimension` | |
| `World`（新引入） | `SlotMap<EntityId, Entity>` | 原 `Level` 内 EntityList 的替代 |
| `ChunkSource` | `Chunk` 集合 | 区块卸载即释放 |
| `Gui` | `Vec<Box<dyn Screen>>` | 栈顶活跃 |
| `Renderer` | GPU 资源（buffer/texture/pipeline） | 与 World 分离 |

### 5.4 禁止自引用与 `'static` 逃逸

- 禁止 `struct X<'a> { world: &'a World }` 跨越 tick 边界
- 禁止 `Box::leak`、`mem::forget`（除 FFI 明确需要并登记）
- 禁止 `unsafe impl Send/Sync`（除登记的平台原语）

### 5.5 RAII → Drop

- 原版 `~ChestTileEntity()` 释放资源 → `impl Drop`
- GPU 资源用 `wgpu` 的持有者生命周期，不手写释放
- 文件句柄/网络连接用 RAII 包装

## 6. 控制流映射

| C++ | Rust |
|---|---|
| `virtual void tick() = 0` | `trait Tick { fn tick(&mut self); }` |
| 模板函数 | 泛型函数 / `macro_rules!`（仅当泛型表达不了） |
| `#define MAX_X 16` | `const MAX_X: usize = 16;` |
| `#ifdef ANDROID` | `#[cfg(feature = "android")]` 或平台 trait |
| `switch` 贯穿（fallthrough） | `match` 合并分支 + 注释「原版贯穿」 |
| `goto cleanup` | `loop`/`? ` 提前返回；不引入 `goto` 模拟 |
| 异常 `throw` | `Result`（原版基本不用异常，注意 `new` 失败路径） |
| 原版 UB（除零/越界/空指针解引用） | **`panic!`**，并写明触发条件（用户决策 2026-12-07） |
| 多重继承（5 处） | trait 组合；冲突方法显式限定 |

## 7. 数值语义

1. **整数溢出**：原版存在有符号溢出/未定义行为的地方，Rust 必须显式选择：
   - 语义是回绕 → `wrapping_add` 等，并注释「原版依赖回绕」
   - 语义是错误 → `checked_*` + `Result`
   - 禁止默认 `+`（debug 会 panic、release 回绕，行为不一致）
2. **浮点**：保持 `f32`/`f64` 原类型；**禁止重排运算顺序**（影响对拍）；常数用原字面量
   - **单精度数学函数必须走 `f64`**：`sin/cos/atan/atan2/sqrt/exp/log/pow` 的 `f32` 版本在不同 libm 下结果不同
     （实测：C++ `sinf` 与 Rust `f32::sin` 在 65536 项中 **170 项不一致**）。
     正确写法 `(x as f64).sin() as f32`；已验证 MSVC / GCC / Rust 三平台的 `f64` 路径逐位一致（200k 样本 0 差异）。
     **直接调用 `f32::sin` 等会破坏 L1 对拍，视为缺陷。**
3. **位运算**：掩码/移位保持；Rust 移位越界会 panic，需 `wrapping_shl` 或先校验
4. **字节序**：协议/NBT 用 `byteorder` 显式 `BigEndian`/`LittleEndian`；禁止用 `#[repr(C)]` + `transmute` 偷懒
5. **位域**：C++ 位域 → 显式移位/掩码 + 单测

## 8. NBT 规则（等价等级 L0）

- 11 种 Tag → `enum Tag { End, Byte(i8), Short(i16), Int(i32), Long(i64), Float(f32), Double(f64), ByteArray(Vec<u8>), String(String), List(Vec<Tag>), Compound(BTreeMap<String, Tag>) }`
- **字段顺序**：源 `CompoundTag` 内部是 `std::map<std::string, Tag*>`（`CompoundTag.h:26`），**按字典序写出**，不是插入序。
  Rust 侧用 `BTreeMap<String, Tag>`（ADR-004，已由实验证实；切勿用插入序容器）
- 字符串编码按原实现（MCPE 为 UTF-8；若发现 modified UTF-8 需专项 ADR）
- 读写必须 round-trip：`decode(encode(x)) == x` 且 `encode(decode(bytes)) == bytes`
- 未知 Tag 类型：按原版行为（跳过/报错）实现，禁止静默丢弃

## 9. 网络协议规则（等价等级 L0）

- 包 ID 常量与 C++ `Packet.h` 逐一对齐，建 `ids.rs` 对照表并附源文件行号注释
- 编解码**手写**，显式字节序；禁止 `derive(Serialize)` 直接上协议
- 变长整数（如原版 varint 风格）与字符串长度前缀逐字段对齐
- 未知包：记录 warn 并忽略（与原版一致），禁止 panic
- 每个包必须有：构造 → 编码 → 解码 → 结构相等 的单测 + hexdump 对拍

## 10. 渲染语义映射（GLES 1.1 → wgpu）

| 原行为 | 语义 | Rust 实现 |
|---|---|---|
| 立即模式 `glBegin/glVertex` | 顶点流 | `MeshBuilder` 写 `Vec<Vertex>`，一次性上传 |
| 纹理图集坐标 | UV 在 `terrain.png` 内 | 完全保留图集布局与 UV 计算 |
| `GL_LIGHTING` + 顶点法线 | 每顶点光照 | 顶点色（CPU 计算）或 shader 内等价光照；先保数值 |
| `GL_FOG` | 线性/指数雾 | pipeline + uniform（fog color/start/end） |
| `GL_ALPHA_TEST` | `alpha < 0.1` 丢弃 | fragment shader `discard` |
| `GL_BLEND` | 半透明排序 | pipeline blend state + 原排序规则 |
| `GL_CULL_FACE` | 背面剔除 | `cull_mode` 保持一致（注意左手/右手系） |
| 显示列表（`glNewList`） | 静态网格缓存 | `ChunkMesh` 复用 buffer + 脏标记 |
| `glOrtho` GUI | 正交投影 | 2D pipeline + 相同矩阵约定 |
| 纹理矩阵/texgen | 部分方块旋转 | 在 UV 计算中显式实现，禁止省略 |

> 渲染等价等级 L2：允许驱动差异，不允许几何/UV/颜色/雾参数差异（见 04 §5）。

## 11. UNSAFE 政策

**默认禁止**。仅以下场景允许，且必须先登记：

| 级别 | 场景 | 要求 |
|---|---|---|
| L1 | 平台 FFI（JNI、ObjC、Android NDK、Win32） | 最小封装 + SAFETY 注释 + 集成测试 |
| L2 | 性能原语（SIMD、零拷贝解析） | 必须有基准证明收益 ≥10%，否则用安全实现 |
| L3 | 存档/协议字节解析 | **优先安全实现**；确需 `from_raw_parts` 时长度/对齐必须校验 |

```rust
// SAFETY: 调用方保证 ptr 指向 len 字节的有效内存，且生命周期覆盖本次调用；
// 该指针来自 JNI GetByteArrayElements，调用结束后立即 Release。
let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
```

`docs/rewrite/unsafe-register.md` 每条记录：位置、用途、级别、SAFETY 要点、替代方案、审查人。

## 12. 禁止移植清单（来自 `cpp/docs/bugs-handheld.txt` 与已知 UB）

| 禁止 | 说明 |
|---|---|
| 光照系统的已知错误 | 原版「Lighting's broken」；Rust 实现按正确语义写并登记差异 |
| 实体视锥剔除缺陷 | 原版剔除不全；实现正确剔除，差异登记 |
| Item/ItemInstance 半成品 | 原版「over half package done」；按完整功能实现 |
| 故意 segfault 退出 | Android 退出路径改为正常关闭 |
| `@memleak` 静态泄漏 | Rust 所有权管理，不复刻 |
| 依赖 UB 的「优化」 | 如未初始化读、有符号溢出假设 |
| 平台 hack（空 context 调 GL） | 生命周期显式化，禁止无上下文调用 |

## 13. 三类对象的验收样例

### 13.1 Tile（enum）

```rust
pub enum TileKind { Air, Stone, Grass, /* ...44 */ }

pub struct TileDef {
    pub kind: TileKind,
    pub material: Material,
    pub light_emission: u8,
    pub hardness: f32,
}

impl TileDef {
    pub fn is_solid(&self) -> bool { !matches!(self.kind, TileKind::Air) }
}
```

### 13.2 Entity（trait + slotmap）

```rust
pub trait Entity {
    fn id(&self) -> EntityId;
    fn tick(&mut self, world: &mut World);
    fn aabb(&self) -> Aabb;
    fn serialize(&self) -> Tag;   // 原版 save/load 对应
}
```

### 13.3 Packet（enum + codec）

```rust
pub enum Packet {
    Login { protocol: u8, /* ... */ },
    MovePlayer { entity_id: i32, x: f32, y: f32, z: f32, /* ... */ },
    // ... 共 50 种
}

impl Packet {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), CodecError> { /* 显式字节序 */ }
    pub fn decode(id: u8, input: &mut &[u8]) -> Result<Self, CodecError> { /* ... */ }
}
```

## 14. 变更记录

| 版本 | 日期 | 摘要 |
|---|---|---|
| v0.1 | 2026-12-06 | 首版 |