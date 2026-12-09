# 进度台账（progress.md）

> 本文件是项目**唯一可信进度源**；更新规则见 [05-workflow.md](05-workflow.md) §4。
> 状态图例：⬜ 未开始 / 🟡 进行中 / 🔵 待评审 / ✅ 已验收 / ⛔ 阻塞
> 最后更新：2026-12-09（**M3 GameMode 核心 024 完成**：PORT-RENDER-004~012 + PORT-WORLD-023/024 待评审；剩余光照引擎、GUI/实体渲染）

## 总览

| 里程碑 | 内容 | 状态 | 备注 |
|---|---|---|---|
| M0 | 骨架：workspace、CI、golden 基础设施、git 基线 | 🔵 待评审 | PORT-CORE-001；CI 与 golden 生成器本地全绿 |
| M1 | 核心数据层：常量/数学/NBT/区块存储 | 🔵 待评审 | 常量/数学/NBT/区块存储全部完成并对拍 |
| M2 | 世界生成 + 基础方块 + 物理 | 🔵 待评审 | Feature 层 12/12 + AABB/Vec3 几何层完成 |
| M3 | 渲染管线 + 单机可走可放方块 | 🟡 进行中 | 004~012 完成待评审（特殊形状 + wgpu 全链路 + 视锥剔除/排序）；M3 剩余遮挡查询、GUI/实体渲染 |
| M4 | 单人核心循环 | ⬜ 未开始 | 章程 S1 |
| M5 | 联机 | ⬜ 未开始 | |
| M6 | 平台铺开 + 性能达标 | ⬜ 未开始 | 章程 S4/S5 |

## 模块进度

| 模块 | crate | 状态 | 当前任务卡 | 覆盖率 | 对拍 | 备注 |
|---|---|---|---|---|---|---|
| 常量/数学 | mc-core | 🔵 | PORT-CORE-002 | - | 4/4 | SharedConstants + Mth + MT19937 全部逐位对拍通过 |
| NBT | mc-core | 🔵 | PORT-CORE-003 | - | 10/10 | L0 字节级；小端 + 字典序键，已对拍 |
| DataIO/工具 | mc-core | 🟡 | PORT-CORE-003 | - | 部分 | 字符串读写已随 NBT 移植；其余工具待开 |
| 方块定义 | mc-world | 🔵 | PORT-WORLD-007 | - | 89/89 | Material 27 种 + 89 个方块属性表；**材质字段已由 PORT-WORLD-018 修正 42 项** |
| 区块/Level | mc-world | 🔵 | PORT-WORLD-001 | - | 1/1 | 四段序列化整块对拍通过；LevelChunk 实体/光照待开 |
| 世界生成 | mc-world | 🔵 | PORT-WORLD-015 | - | 12/12 | 完整地形 + 12 个 Feature 全部完成并对拍 |
| 光照 | mc-world | ⬜ | - | - | - | 原版有缺陷，按正确语义 |
| 物理/AABB | mc-world | 🔵 | PORT-WORLD-024 | - | 15/15 | **M2 完成 + 射线拾取 + GameMode 核心**：几何 L0 + 碰撞箱 + `Entity::move` + `Level::clip`/`Tile::clip`（023）+ `destroyBlock`/`useItemOn` 判定链（024 待评审） |
| 实体/AI | mc-world | ⬜ | - | - | - | slotmap 模型 |
| 物品/合成/容器 | mc-world | ⬜ | - | - | - | 原版半成品，按完整实现 |
| 存档读写 | mc-world | ⬜ | - | - | - | L0 round-trip |
| RakNet 传输 | mc-net | ⬜ | - | - | - | ADR-002 待决 |
| 包 codec | mc-net | ⬜ | - | - | - | 50 包，L0 |
| 网络处理器 | mc-net | ⬜ | - | - | - | |
| NAT 穿透 | mc-net | ⬜ | - | - | - | |
| 渲染管线 | mc-render | 🔵 | PORT-RENDER-012 | - | 12/17 | 特殊形状 004~008 + wgpu 009~011 + 视锥剔除/排序 012（Frustum 四判定 L0 逐位 + 排序加权）；遮挡查询下一卡 |
| 区块网格 | mc-render | ⬜ | - | - | - | 脏标记重建 |
| GUI/屏幕 | mc-client | ⬜ | - | - | - | 26 个 Screen |
| 主循环/输入 | mc-client | ⬜ | - | - | - | |
| 声音 | mc-client | ⬜ | - | - | - | kira |
| 平台-Windows | mc-platform | ⬜ | - | - | - | 开发主平台 |
| 平台-Android | mc-platform | ⬜ | - | - | - | M6 |
| 平台-iOS | mc-platform | ⬜ | - | - | - | M6 |
| dedicated server | mc-server | ⬜ | - | - | - | 无渲染构建 |
| 资产工具 | mc-tools | ⬜ | - | - | - | Python 复刻 |

## M0 证据（PORT-CORE-001）

| 门禁 | 命令 | 结果 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | 通过 |
| 静态检查 | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 通过（0 warning） |
| 测试 | `cargo test --workspace` | 通过（常量单测 3 + golden 对拍 2） |
| 无渲染构建 | `cargo test --workspace --features mc-server/server` | 通过 |
| release 构建 | `cargo build --workspace --release` | 通过 |
| golden 校验 | `python tools/golden/verify.py` | 通过（files=1, inputs=1） |
| golden 可重生成 | `cmake --build build/golden && ./build/golden/golden-gen --out tests/golden` | 通过，产物字节稳定 |

环境：Windows x64 / MSVC 14.41 / CMake + Ninja / rustc 1.100.1（MSRV 声明 1.80）。

## M1 证据（PORT-CORE-002）

| 项 | 结果 |
|---|---|
| Mth 查表 | 65536 项 sin 表逐位相等 |
| Mth 纯函数 | floor / invSqrt / sqrt / intFloorDiv 对拍通过 |
| MT19937 | genrand_int32 前 1000 项逐位相等 |
| Random API | nextFloat/nextInt/nextBoolean/nextGaussian 200 组序列逐位相等 |
| 变异测试 | 4 个注入缺陷全部被捕获 |
| 门禁 | fmt / clippy -D warnings / test / golden verify 全绿 |

## M1 证据（PORT-CORE-003 · NBT）

| 项 | 结果 |
|---|---|
| 字节级对拍 | 10 用例 × 双向（encode 相等 + round-trip 相等） |
| 标签类型覆盖 | 11 种中 10 种（End 由终止符覆盖） |
| 变异测试 | 5 个注入缺陷全部被捕获 |
| 关键发现 | 源为**小端**（非标准 NBT 大端）；Compound 按**字典序**（非插入序） |

## M1 证据（PORT-WORLD-001 · 区块存储）

| 项 | 结果 |
|---|---|
| DataLayer 标量 | 构造长度 / 4-bit 打包 / 截断 / 3D 索引 / setAll 缺陷 全部一致 |
| 整块序列化 | 81920 字节，FNV-1a64 与 C++ 一致 |
| 采样点 | 9 个偏移逐字节相等 |
| round-trip | `set(get())` 四段数组完全还原 |
| 变异测试 | 4 个注入缺陷全部被捕获（含「修好 setAll」） |

## M2 证据（PORT-WORLD-002 · 噪声层）

| 项 | 结果 |
|---|---|
| ImprovedNoise | 偏移 + 置换表（经 hashCode 间接锁定）+ 1000 点采样，全部逐位相等 |
| PerlinNoise | getValue 2D/3D 各 200 点，getRegion 两个分支各 64 值 |
| 浮点确定性 | MSVC / MSVC+AVX2 / GCC / Rust 四方逐位一致 |
| 变异测试 | 4 个注入缺陷全部被捕获 |

## M2 证据（PORT-WORLD-003 · 生物群系）

| 项 | 结果 |
|---|---|
| 查找表 | 4096 项（64×64）逐项相等 |
| 决策树 | 15 个分支用例覆盖全部 11 种 biome |
| BiomeSource | 确定性 / 种子差异 / 温湿度钳制 单测通过 |
| 变异测试 | 4 个注入缺陷全部被捕获 |
| 技术债 | `Biome.cpp` 无法单独链接，golden 用逐行复刻（OPEN-Q-3） |

## M2 证据（PORT-WORLD-004 · 高度场）

| 项 | 结果 |
|---|---|
| 噪声哈希 | 8 个全部一致（构造顺序 + 层数强校验） |
| 高度场 | 6 组区块 × 68 值 = 408 个浮点逐位相等 |
| 索引边界 | 最大 204 < 256，已验证 |
| 变异测试 | 5 个注入缺陷全部被捕获 |
| 修正 | PORT-WORLD-002 关于 `printf` 消耗随机数的结论有误，已勘误 |

## M2 证据（PORT-WORLD-005 · 方块填充）

| 项 | 结果 |
|---|---|
| 方块数组 | 10 区块 × 32768 字节 = 327,680 字节逐字节相等 |
| 方块类型 | air / rock / water / ice 全覆盖（ice 1056 格） |
| 变异测试 | 4/5 捕获；`val > 0` vs `>=` 未捕获（盲区，已登记） |
| 关键排查 | 局部样本 ice=0 ≠ 分支不可达，全局扫描后定位到 8 个含冰区块 |

## M2 证据（PORT-WORLD-006 · 地表材质）

| 项 | 结果 |
|---|---|
| 方块数组 | 10 区块 × 32768 字节 = 327,680 字节逐字节相等 |
| 方块类型 | air/rock/grass/sand/sandstone/water/bedrock 全覆盖 |
| 变异测试 | 4/5 捕获；`temp` 变异未捕获（分支双重死代码，已实测证明） |
| 关键发现 | `buildSurfaces` 的 ice 分支是**双重死代码**：`top==0` 需 `runDepth<=0`（地形高），与 `y<waterHeight` 互斥 |

## M2 证据（PORT-WORLD-007 · 方块表）

| 项 | 结果 |
|---|---|
| 材质 | 27 种，8 个布尔/虚方法全覆盖 |
| 方块 | 89 个已注册 ID 的属性表 |
| 语义陷阱 | 发现并修正 `setExplodeable`(×3) 与 `setDestroyTime`(联动) 两处 |
| 技术债 | Tile.cpp 无法单独链接（233 符号），改用源码文本提取 + 锚点断言（OPEN-Q-2） |

## M2 证据（PORT-WORLD-008 · OreFeature）

| 项 | 结果 |
|---|---|
| 对拍 | 6 用例 × 3 项（世界哈希 / 放置数 / 随机消耗序列）全等 |
| 变异测试 | 5 个注入缺陷全部被捕获 |
| 架构 | 用 `BlockWorld` trait 隔离 Level 依赖，Feature 可独立对拍 |

## M2 证据（PORT-WORLD-009 · Clay/Cactus/Flower）

| 项 | 结果 |
|---|---|
| 对拍 | 7 用例 × 3 项（世界哈希 / 放置数 / 随机消耗序列）全等 |
| 关键发现 | ClayFeature 用 `::sin`（非 `Mth::sin`），998/1000 采样不同 |
| 测试世界 | 修正 Clay 用例的沙/水分布，使其真正触及替换逻辑 |

## M2 证据（PORT-WORLD-010 · Tree/Birch）

| 项 | 结果 |
|---|---|
| 对拍 | 7 用例 × 4 项（blocks 哈希 / data 哈希 / 放置数 / 随机消耗）全等 |
| 关键 bug | `solid[0]`（空气）漏表导致树叶永不放置；修复后 placed 4→60 |
| 变异测试 | 7 个注入缺陷全部被捕获（初版 4 个漏网，补 dense 用例后修复） |

## M2 证据（PORT-WORLD-011 · Pine/Spruce）

| 项 | 结果 |
|---|---|
| 对拍 | 8 用例 × 4 项（blocks/data 哈希、放置数、随机消耗）全等 |
| 变异测试 | 6 个全部捕获（maxRadius 上限需补 leafRadius=2 用例后才捕获） |
| 排查方法 | 打印参数 → 手工推演 → 脚本扫 seed → 补用例 |

## M2 证据（PORT-WORLD-012 · Spring）

| 项 | 结果 |
|---|---|
| 对拍 | 10 场景 × 4 项（返回值 / 放置数 / 世界哈希 / 随机消耗）全等 |
| 变异测试 | 8 个全部捕获；2 个属等价变异（数学不可区分） |
| 方法修正 | 变异脚本需校验替换是否生效，否则误报「未捕获」 |

## M2 证据（PORT-WORLD-013 · LakeFeature）

| 项 | 结果 |
|---|---|
| 对拍 | 17 场景 × 8 项（返回/哈希/液体/草/岩/种草/加固/随机消耗）全等 |
| 变异测试 | 15 个全部捕获（初版「种草恒真」漏网，补 dirt_buried 用例后捕获） |
| 关键陷阱 | `Material` 是值类型且 WATER/LAVA 字段相同，`==` 无法区分液体，改按 id 判定 |
| 关键陷阱 | C++ 复刻与 Rust 的天光判据必须逐字一致，否则水下场景对不上 |

## M2 证据（PORT-WORLD-014 · LargeCaveFeature）

| 项 | 结果 |
|---|---|
| 对拍 | 2017 场景 × 9 项（哈希/六类方块计数/种草/随机消耗）全等 |
| 变异测试 | 21 个中 18 个捕获；3 个为等价变异或极低概率路径（已登记） |
| 关键发现 | 源的 `p` 指针初值比 `yy` 大 1，雕刻目标恒为 `y = yy+1`——照实复刻 |
| 关键发现 | `sin`/`cos` 解析到全局 `::sin(double)`，非 `Mth::sin` 查表（441/448 采样不同） |
| 教训 | 变异脚本被超时中断会**把源码留在变异状态**；必须 try/finally + 事后检查 |
| 教训 | 把 mtime 推到未来规避 cargo 时间戳竞态会导致**永久**不重编译，须 `cargo clean -p` |

## M2 证据（PORT-WORLD-015 · DungeonFeature）

| 项 | 结果 |
|---|---|
| 可达性 | 源中整个文件在 `#if 0` 内、无调用点、且含 `Tile.dirt.id` 语法错误（从未编译过） |
| 对拍 | 609 场景 × 9 项全等 |
| **核心结论** | 与 `LargeCaveFeature` **行为完全等价**：xz 门控是纯优化（`yd²≥0`） |
| 守门测试 | `dungeon_is_equivalent_to_large_cave` + `xz_gate_is_implied_by_full_ellipsoid` |
| 明确不做 | 刷怪笼/地牢实体：本版源中**不存在**任何实现，属 PC 版行为，无移植依据 |

## M2 证据（PORT-WORLD-016 · AABB / Vec3 / HitResult）

| 项 | 结果 |
|---|---|
| 对拍方式 | **直接 #include 真实源码**（非逐行复刻），L0 逐位（`f32::to_bits`） |
| 规模 | 64 盒对谓词 + 72 组位移变换 + 29 组夹取 + 13 组射线 + 13 向量 × 17 运算 |
| 变异测试 | 18 个中 17 个捕获；1 个等价变异（`expand` 零位移） |
| 关键陷阱 | `intersects` 相接算不相交、`intersectsInner` 相接算相交、`contains` 边界不算内部 |
| 关键陷阱 | `Vec3` 构造器把 -0.0 归一化为 +0.0，但 `set` 不归一化；`negate` 也不归一化 |
| 教训 | 变异脚本 `replace(...,1)` 只改第一处；三个 `clip*Collide` 共用同一行文本会误报 |
| 教训 | 手写 JSON 逗号易错，改用 `vector<string>` + 下标判断后一次通过 |

## M2 证据（PORT-WORLD-017 · 碰撞箱静态形状）

| 项 | 结果 |
|---|---|
| 对拍 | 100 id × 5 坐标 = 500 组形状位串全等 |
| 变异测试 | 18 个中 16 个捕获；2 个等价变异（`y0-1` 对满格方块空转） |
| 关键发现 | 8 个类恒返回 NULL；但 `Mushroom`/`Sapling`/`CropTile`/`StemTile`/`TallGrass` **不覆写**，走满格 |
| 关键发现 | `FarmTile` 的 `getAABB` 硬编码满格，不读 `setShape` 的 15/16 |
| 关键发现 | `y0-1` 对满格方块恒不命中，真实用途是 `y1 > y+1` 的超高方块 |
| 教训 | 测试用了非法坐标 `y=-1`（源语义 `y<0` 返回 0），负坐标只在 x/z 上有意义 |

## M2 证据（PORT-WORLD-018 · 动态碰撞形状）

| 项 | 结果 |
|---|---|
| 对拍 | 6 类 × data 0..15 × 16 邻居 = 1536 组 + ThinFence 16 组双段 |
| **关键产出** | 发现并修正 PORT-WORLD-007 的**系统性材质错标（42 项）** |
| 根因 | `extract_tiles.py` 的 `MAT.get(x, 'STONE')` 静默回退，把「解析失败」当「石头」 |
| 暴露契机 | `FenceTile::connectsTo` 需要 `isSolidBlocking()`，叶子错标后变可连接 |
| 为何此前没暴露 | 之前只有 Clay/Lake 用材质，其 golden 世界只有 air/water/lava/stone |
| 关键发现 | `FenceTile`/`FenceGateTile` 的 `y1 = y+1.5f`，是 `getCubes` 的 `y0-1` 的唯一理由 |
| 关键发现 | 孤立玻璃板是**十字形（2 个 AABB）**，不是单段 |
| 教训 | 静默回退掩盖数据缺陷；生成脚本不应同时管理手写代码 |

## M2 证据（PORT-WORLD-019 · 阶梯与门形状）

| 项 | 结果 |
|---|---|
| 楼梯对拍 | 7 id × 9 data × 49 邻居 = 3087 组（2 段 2681 / **3 段 406**） |
| 门对拍 | 2 id × 16 × 16 = 512 组（上下格 composite + 形状） |
| 变异测试 | 13 个中 12 个捕获；1 个等价变异（门 y1 初值被全分支覆盖） |
| 关键发现 | `setStepShape` 的 NORTH 分支**不重置**初值，沿用 `(0,1,0,.5)` |
| 关键发现 | 门的上下格 data 的 bit0 语义不同（上=铰链，下=方向） |
| 自查捕获 | 我初版**凭空加了** inner EAST 的 west/east 赋值，对照源后删除（幻觉） |
| 教训 | `replace(...,1)` 只改第一处——与 PORT-WORLD-016 同一个脚本 bug，第三次踩 |

## M2 证据（PORT-WORLD-020 · 射线拾取）

| 项 | 结果 |
|---|---|
| 对拍 | `Tile::clip` 483 组（7 形状 × 23 射线 × 3 坐标）+ `StairTile::clip` 184 组 |
| 变异测试 | **13/13 全部捕获（首次 100%）** |
| 100% 的原因 | 脚本加了锚点唯一性断言 `count(old) != 1` 显式报错 |
| 关键发现 | `containsX` 判的是 y/z 而非 x（名字误导） |
| 关键发现 | 多面等距时取**第一个**候选（严格 `<`），我初版测试预期写反 |
| 关键发现 | `StairTile::clip` 取离 `b` **最远**，与 `Tile::clip` 方向相反 |

## M2 证据（PORT-WORLD-021 · Level::clip 体素遍历）

| 项 | 结果 |
|---|---|
| 对拍 | 11 场景 × 22 射线 × 2 liquid × 2 solidOnly = 1320 组 |
| face 覆盖 | `{4:197, 5:33, 0:12, 1:8, 2:8, 3:8}` 六面全覆盖 |
| 变异测试 | 16 个中 12 个捕获；4 个逐一论证为等价变异 |
| 关键发现 | 「同格即停」是**三轴全等**，起点格不被拾取靠的是 face 计算而非该检查 |
| 关键发现 | face 判定三轴不对称：x 需两个严格小于、y 只需一个、等距落 z |
| 关键发现 | 起点格内方块**从不被检查**，源先推进再查 |

## M2 证据（PORT-WORLD-022 · Entity::move）

| 项 | 结果 |
|---|---|
| 对拍 | 7 场景 × 15 位移 × 8 状态 = 896 组，逐位比较 8 个 f32 + 4 个布尔 |
| 碰撞覆盖 | `{(0,0):813, (1,0):67, (0,1):10, (1,1):6}` 四种组合全覆盖 |
| 变异测试 | 16 个中 14 个捕获；2 个论证为近似等价/结构不可达 |
| 关键发现 | `og` 包含「本次向下被挡」，不等于 `onGround` |
| 关键发现 | 潜行循环内 `xaOrg = xa` 同步更新，影响碰撞判定 |
| 关键发现 | `ySlideOffset` 两处修改：台阶内 `+=0.5`、末尾 `*=0.4` |
| **严重教训** | **`(int)0.6f == 0`**：golden 浮点字段必须用位串传输，`%d`/`%f` 都会丢精度 |
| 该教训的代价 | 在「step 场景对不上」上误判排查 20+ 轮 |

## M3 证据（PORT-RENDER-001 · Tesselator）

| 项 | 结果 |
|---|---|
| 对拍 | 17 用例（7 顶点级 + 6 颜色打包 + 4 浮点截断），逐位比较 6 字段 |
| 变异测试 | **16/16 全部捕获（100%）** |
| **关键发现** | **四边形展开是 `v0 v1 v2 v0 v2 v3`（非 `v0 v1 v3`）——因 `p` 在循环内递增** |
| 隐蔽性 | 两种展开都是合法三角形扇，只是第二段形状略变，不逐位对拍发现不了 |
| 关键发现 | `z` 不乘 `scale2d` 缩放（2D 缩放不影响深度） |
| 关键发现 | `begin()` 重置 `hasColor`/`hasTexture`/`_noColor`，必须在之后设置 |

## M3 证据（PORT-RENDER-002 · TileRenderer）

| 项 | 结果 |
|---|---|
| 对拍 | 5 形状 × 5 剔除 × 3 亮度 × 5 颜色 × 2 贴图 = 750 组，13,500 顶点逐位比较 |
| 变异测试 | **19/19 全部捕获（100%）** |
| 关键发现 | UP 面亮度替换是**唯一双条件**（`yy1 != 1 && !liquid`），其余五面单条件 |
| 关键发现 | 中心亮度替换后**仍要乘面系数**（0.5/1.0/0.8/0.6） |
| 关键发现 | 上下两面用 Z 作 V 轴；四个侧面用 Y 且**反转**（`16 - yy*16`） |
| 教训 | 变异 MISSED ≠ 等价变异，可能是**测试输入空间有洞**（WEST 条件反转项） |
| 教训 | 6 面 × 4 输入 = 24，经 Tesselator 展开成 **36** 输出顶点，跨模块耦合须在测试体现 |

## M3 证据（PORT-RENDER-003 · ChunkMesh）

| 项 | 结果 |
|---|---|
| 对拍 | 9 场景 × 4 区块盒 = 36 次 rebuild × 3 层 = 108 行，4752 顶点逐位比较 |
| 变异测试 | 13 个中 **10 个捕获**；3 个论证为等价/近似等价 |
| 关键发现 | `started`（已 begin）与 `rendered`（有面渲染）是**两个独立标志** |
| 关键发现 | `renderLayer < l` 的方块被静默忽略，且**不触发** `renderNextLayer` |
| 关键发现 | 遍历顺序 `y→z→x` 决定顶点排列；改成其他顺序**视觉无差异**，只有逐位对拍能发现 |
| 教训 | golden 解析器必须区分「带引号字符串」与「裸数字」，不能统一用分隔符截断 |

## M3 证据（PORT-RENDER-004 · 特殊形状A：十字/火把/茎/梯子/行）

| 项 | 结果 |
|---|---|
| 对拍 | 456 用例（火把 5方向×3亮度×2发光×2贴图 / 十字 2×5坐标×3亮度×3颜色×2贴图 / 茎 5dir×2h×3亮度×3颜色×2贴图 / 梯子 4面×3亮度×2贴图 / 行 2data×3亮度×2贴图），全部顶点 6 字段逐位比较 |
| 变异测试 | **10/10 全部捕获**（含注入验证：v1不乘h、漏+16、抖动失效 3 个典型缺陷均被对应测试捕获） |
| 关键发现 | tallgrass 种子 `long` 在 Win/Android 为 **32 位**，必须 `wrapping_mul`（i64 溢出 panic） |
| 关键发现 | 火把 `x += 0.5` 先于 `x0/x1` 计算；顶面用 uc/vc 子格、四面用全格 |
| 关键发现 | 茎方向纹理 `tex + 16` 换贴图行、形状为满格（非 0.05/0.95） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-005 · 水方块）

| 项 | 结果 |
|---|---|
| 对拍 | 180 顶点用例（3 高度形状 × 3 坡角 × 5 剔除 × 2 贴图 × 2 亮度）+ 15 water_height 用例（12 water + 3 lava），全部顶点 6 字段/水位浮点位模式逐位比较 |
| 变异测试 | 9/9 通过；注入验证 2 个典型缺陷（256.5→256、getWaterHeight 漏×10）均被捕获 |
| 关键发现 | 顶面 UV 分母是 **256.5f**（消除大海洋 fp 抖动），不是 256 |
| 关键发现 | `getWaterHeight` 四角为 **(x,z), (x-1,z), (x,z-1), (x-1,z-1)**（x 取 x-1）；`d>=8||d==0` 深度权重 **×10** |
| 关键发现 | sin/cos 依赖 `Mth::init_mth()` 查表初始化，测试必须先调用（未初始化返回 0） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-006 · 仙人掌/栅栏/栅栏门）

| 项 | 结果 |
|---|---|
| 对拍 | 76 用例（仙人掌 4 剔除 × 2 亮度 × 2 贴图 / 栅栏 16 连接 × 2 × 2 / 栅栏门 2 开关 × 4 方向 × 2 × 2），全部顶点逐位比较 |
| 变异测试 | 5/5 通过；注入验证（NORTH 内缩方向反）被 golden 对拍捕获 |
| 关键发现 | C++ 复刻仙人掌必须逐面调用 + `t.xo/t.zo` 偏移模拟 `addOffset`（六面一体调用无法表达内缩） |
| 关键发现 | 栅栏恒返回 `true`（非实际 changed）；孤立栅栏强制 vertical → 3 段 108 顶点，全连 5 段 180 顶点 |
| 关键发现 | 栅栏门开/关都是 8 段（2 边柱 + 6 门板），顶点数相同但形状不同——golden 对拍锁定坐标 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-007 · 楼梯/门/床）

| 项 | 结果 |
|---|---|
| 对拍 | 136 用例（楼梯 10 场景 × 2 亮度 × 2 贴图 / 门 16 composite × 2 上下扇 × 2 × 2 / 床 2 头尾 × 4 方向 × 2 × 2），全部顶点逐位比较 |
| 变异测试 | 3/3 通过；注入验证（床 flipEdge 映射错）被 golden 对拍捕获 |
| 关键发现 | `DoorTile::getTexture` 关闭时铰链位**再取负一次**（与 dir/face 组合叠加，dir=2+face=4+hinge 三次中两次 → 正）；重构合并成单次取负会被 golden 捕获 |
| 关键发现 | 床 flipEdge 映射：NORTH→WEST、SOUTH→EAST、EAST→NORTH、WEST→SOUTH（源默认 WEST） |
| 关键发现 | 测试夹具必须覆写 `RenderLevel::get_data`（默认 0 会让楼梯 dir 恒为 EAST） |
| 接口扩展 | `render_north/south/west/east` 增加 `x_flip` 参数（源 `xFlipTexture`），002 回归通过 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-008 · 薄栅栏）

| 项 | 结果 |
|---|---|
| 对拍 | 32 用例（8 连接组合 × up/down × 2 贴图），全部顶点逐位比较；顶点数分布锁定分支结构（孤立 48/单边 36/直通 24/三边 48） |
| 变异测试 | 3/3 通过；注入验证（孤立条件 s 位错）被 golden 对拍捕获 |
| 关键发现 | 薄栅栏连接由 `level.get_tile` 驱动——测试夹具必须在邻居坐标返回模拟 id，否则全部退化为孤立分支（首次对拍失败根因） |
| 关键发现 | `attachsTo = solid[tile] || tile == id || tile == glass`；`noZFightingOffset = 0.01`；`y0 = y + 0.001`（防 Z-fighting 的面内微缩） |
| 关键发现 | 分支结构：东西/南北双轴面板独立判断；孤立时两轴全宽都渲染 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-RENDER-009 · wgpu 上传链路）

| 项 | 结果 |
|---|---|
| 对拍 | 3 测试：随机 3000 顶点（3 种子）上传→读回**逐位相等**；ChunkMesh 三层批量上传（OPAQUE 6 顶点读回一致 + 空层边界）；量化哈希确定性 |
| 环境降级 | 适配器不可得 → 测试打印 SKIP 并通过（ADR-001 §3.3）；本机 GPU 适配器可用，真实执行 |
| feature 组合 | gpu（默认）+ headless（--no-default-features）双组合全绿；gpu_upload 测试经 `[[test]] required-features` 门控 |
| 关键发现 | wgpu 22 `request_adapter` 返回 **Option**（非 Result）；`create_buffer` 不允许 size=0（空层缓冲以 size=1 规避） |
| 依赖 | wgpu 22.1.0（workspace.dependencies，ADR-001 白名单补档）；dev-dep pollster 0.4 |
| 门禁 | fmt / clippy -D warnings（--all-features）/ cargo test --workspace（含 --no-default-features）/ golden verify 全绿 |

## M3 证据（PORT-RENDER-010 · wgpu 渲染管线 + 离屏渲染）

| 项 | 结果 |
|---|---|
| 对拍 | 3 基线（OPAQUE 全屏块 / ALPHATEST 白块 / BLEND 半透明白），64×64 像素逐字节与基线一致（`offscreen_*.hex`） |
| 语义验证 | BLEND 中心像素 ≈128（SRC_ALPHA/ONE_MINUS 混入黑背景）；ALPHATEST discard 路径基线锁定 |
| 关键发现 | 源**无显式 glAlphaFunc**——GLES 默认 GREATER ref=0（alpha>0 保留） |
| 关键发现 | 多测试并发跑会卡死（Windows D3D12 poll 交互），须 `--test-threads=1`；已用单线程验证 |
| 关键发现 | 基线管理：首跑生成 hex 文本基线入 golden；同机驱动变更时位锁定失效，跨驱动用量化哈希（04 §5.3） |
| 关键发现 | 测试打包 bug（`0xFF000000 | alpha<<24` 覆盖 alpha）曾致 BLEND 误判——对拍捕获 |
| 门禁 | fmt / clippy -D warnings（--all-features）/ cargo test --workspace --all-features / golden verify 全绿 |

## M3 证据（PORT-RENDER-011 · 纹理图集）

| 项 | 结果 |
|---|---|
| 对拍 | terrain.png 解码哈希 `395f8a328ac3733b`（256×256 rgba8，L1 确定性）锁定 `texture_atlas.json`；atlas_tile_uv 边界（idx 0/37/255）与 002 UV 公式一致；GPU 真机离屏采样 tile 0 基线（NEAREST + REPEAT） |
| 关键发现 | `Textures.cpp:91-105`：MIPMAP=false → NEAREST + REPEAT（blur/clamp 为选项覆盖） |
| 关键发现 | 解码失败缓存 InvalidId 语义（:60-78）——本卡以 Result 表达，缓存语义留 mc-client 接线 |
| 依赖 | image 0.25（workspace.dependencies，白名单「图像：image 替代 libpng」，仅 png feature） |
| 门禁 | fmt / clippy -D warnings（--all-features）/ cargo test --workspace（含 --no-default-features）/ golden verify 全绿 |

## M3 证据（PORT-RENDER-012 · 视锥剔除与区块排序）

| 项 | 结果 |
|---|---|
| 对拍 | 84 用例：3 矩阵场景（单位/正交/平移）× 24 平面分量逐位 + 12 判定（点/球/cube/cubeFull 四向 × 边界采样） |
| 变异测试 | 4/4 通过；注入验证（cubeInFrustum 比较方向反）被 golden 对拍捕获 |
| 关键发现 | `cubeInFrustum`（全≤0 剔除）与 `cubeFullyInFrustum`（全>0 保留）比较方向**相反**——写反即剔除逻辑全错 |
| 关键发现 | normalize 用 `Mth::invSqrt`（Quake 魔数）——不得替换为 1/sqrt（位模式差） |
| 关键发现 | 排序加权 ×10 仅当 d>1024（32²）且区块 y<64；`distanceToSqr` 复用 Chunk.cpp:187-193 公式 |
| 关键发现 | 源 `m_Frustum[16][16]` 声明过大（应 [6][4]）但仅用 [6][4] 区域——行为无差，已按 [6][4] 建模 |
| 门禁 | fmt / clippy -D warnings（--all-features，含 neg_cmp_op 豁免）/ cargo test --workspace / golden verify 全绿 |

## M3 证据（PORT-WORLD-023 · 射线拾取 Level::clip）

| 项 | 结果 |
|---|---|
| 对拍 | 7 场景（垂直命中/水平 face=4/天空 miss/solidOnly/水 data=1 不可拾取/对角/liquid=true 可拾取）全部 HitResult 字段逐位；另有 Tile::clip 半格形状（顶面/侧面）与 Vec3::clip 语义单元 |
| 变异测试 | 4/4 通过：face 配对反（x_hit 用例捕获）、y 回退方向反均被捕获 |
| 关键发现 | face 编号语义是「进入方向」：向 +x 行进 face=4（WEST）；face 5/1/3 时 tile 坐标回退（源 Level.cpp:925-938） |
| 关键发现 | `Vec3::clipX` 阈值是**平方** `xd*xd < 1e-7`；NaN 起点在 clipX 层穿透（源行为），由 `Level::clip:854` 的 `x != x` 检查拦截 |
| 关键发现 | DDA 起点在格边界（y=10.0）时首步 yDist=0——face=1 从 UP 面离开起点格 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿（files=40） |

## M3 证据（PORT-WORLD-024 · GameMode 核心语义）

| 项 | 结果 |
|---|---|
| 对拍 | 11 场景（destroy: 普通/immutable/leaves/plant/bow/air；use: bedrock 短路/tile_use 优先/creative 恢复/survival 消耗/空手）返回值 + destroy 调用点 + post_aux/count + useOn 调用点全对拍 |
| 变异测试 | 4/4 捕获：creative 恢复漏（消耗语义可观测后）、tile_use 优先级降级等 |
| 关键发现 | `:91` 的 item 重取覆盖入参（selected 槽位）；creative 分支 aux/count **先备份后恢复**（破坏性使用不消耗）——mock 加 count-- 语义后恢复才可观测 |
| 关键发现 | `immutableWorld` 豁免 = leaves 或 plant material；invisible_bedrock(95) 在 tile->use 之前短路 |
| 依赖登记 | setTile 的光照/邻居传播（`LevelChunk::setTile:79-93`）由 trait 实现方提供——光照卡（⬜）前置依赖 |
| 门禁 | fmt / clippy / cargo test / golden verify 全绿（files=41） |

## 更新规则（摘要）

1. 开工：状态 → 🟡，填「当前任务卡」；同一行即该模块的写锁
2. 提交评审：→ 🔵；验收通过：→ ✅，填覆盖率与对拍结果
3. 阻塞：→ ⛔，备注写阻塞原因；解除后回到原状态
4. 台账变更必须与任务卡状态在同一提交内保持一致