---
id: PORT-RENDER-007
title: 移植楼梯/门/床渲染（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/tile_renderer.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_special_c.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/render/special_shapes_c.json
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-RENDER-007.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/world/level/tile/StairTile.h
  - cpp/handheld/src/world/level/tile/StairTile.cpp
  - cpp/handheld/src/world/level/tile/DoorTile.h
  - cpp/handheld/src/world/level/tile/DoorTile.cpp
  - cpp/handheld/src/world/level/tile/BedTile.h
  - cpp/handheld/src/world/level/tile/BedTile.cpp
  - cpp/handheld/src/world/Direction.h
  - cpp/handheld/src/world/Facing.h
depends_on: [PORT-RENDER-002, PORT-RENDER-006]
equivalence: L0
estimate: 2d
---

# PORT-RENDER-007 · 楼梯/门/床

## 1. 目标

移植三个**数据位驱动多段形状**的方块：楼梯（基座+台阶+内角件三段）、
门（开合 × 方向 × 铰链的六面形状）、床（头尾 × 方向的顶面旋转与侧面跳过）。
三者形状均由 `data` 位运算 + 邻居查询决定，本卡负责形状计算与渲染调度。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `tesselateStairsInWorld`（`TileRenderer.cpp:1621-1638`） | ✅ |
| `StairTile::setBaseShape/setStepShape/setInnerPieceShape`（`StairTile.h:57-65, StairTile.cpp:20-104, 110-170`） | ✅ |
| `tesselateDoorInWorld`（`TileRenderer.cpp:1640-1733`） | ✅ |
| `DoorTile::setShape/getTexture`（`DoorTile.cpp:18-41, 77-104`） | ✅ |
| `tesselateBedInWorld`（`TileRenderer.cpp:1447-1619`） | ✅ |
| `BedTile::isHeadPiece/getDirection/setShape`（`BedTile.cpp:200-209, BedTile.h:12-14, 203-205`） | ✅ |
| `Direction` 表（`Direction.h:9-25, Direction.cpp:4-23`） | ✅（纯常量） |
| 水/仙人掌/栅栏/栅栏门/薄栅栏 | ❌ 其他卡 |

## 3. 行为规格（Spec）

### 3.1 楼梯（`:1621-1638` + StairTile）★

    setBaseShape(level, x, y, z);        // data & UPSIDEDOWN_BIT
        upsidedown → setShape(0, .5, 0, 1, 1, 1)
        else       → setShape(0, 0, 0, 1, .5, 1)
    tesselateBlockInWorld(...);           // 第一段

    checkInnerPiece = setStepShape(...);  // 第二段
    tesselateBlockInWorld(...);

    if (checkInnerPiece) {
        if (setInnerPieceShape(...)) {     // 第三段（内角件）
            tesselateBlockInWorld(...);
        }
    }

**setStepShape**（`StairTile.cpp:20-104`）：
- 基础 `west=0, east=1, north=0, south=0.5`（或倒置 `bottom=0, top=0.5`）；
- 按方向调整：EAST → `west=0.5, south=1`；WEST → `east=0.5, south=1`；
  SOUTH → `north=0.5, south=1`；NORTH → 不变；
- **邻居查询**：检查背面方块是否为楼梯（`isStairs(backTile)`）且倒置位一致，
  若背面楼梯方向满足条件则收窄对应侧并 `checkInnerPiece = false`；
- 返回 `checkInnerPiece`（决定是否尝试内角件）。

**setInnerPieceShape**（`StairTile.cpp:110-170`）：仅当 `checkInnerPiece == true` 时调用，
同样按方向查询背面/侧面邻居，返回是否放置内角件（1/8 格凸出）。

**易错点**：
1. 三段顺序固定：基座 → 台阶 →（可选）内角件，每段独立 `setShape + tesselateBlockInWorld`；
2. 邻居查询的坐标随方向不同（EAST 查 `x+1`、WEST 查 `x-1`、SOUTH 查 `z+1`、NORTH 查 `z-1`）；
3. `isLockAttached` 的判断（查锁定的楼梯）参与 `checkInnerPiece = false` 的决定。

### 3.2 门（`:1640-1733` + DoorTile）★

    dt->updateShape(level, x, y, z);   // = setShape(getCompositeData(...))

**DoorTile::setShape**（`DoorTile.cpp:77-104`，r = 3/16）：
- 默认 `setShape(0, 0, 0, 1, 2, 1)`（占两格高，yy1=2）；
- 按 `dir（data&3）× open（data&4）× rightHinge（data&16）` 16 种组合确定形状，
  例如 `dir=0, open, 无右铰链 → (0,0,0,1,1,r)`，即向 NORTH 侧开；
- 上半扇门（`data & 8 != 0`）形状计算方式相同（compositeData 含方向位）。

**tesselateDoorInWorld** 六面（每面无条件渲染，不做剔除）：
- DOWN：亮度 `br = getBrightness(x,y-1,z)`，若 `dt->yy0 > 0` 替换为中心亮度，
  **lightEmission > 0 时 br = 1.0**（`:1655-1657`）；
- UP：类似，条件 `dt->yy1 < 1`；
- 四侧面：条件替换 `zz0>0/zz1<1/xx0>0/xx1<1` + lightEmission 置 1.0；
- **贴图负值翻转**：`tex = getTexture(face)`，若 `tex < 0` 则 `xFlipTexture = true; tex = -tex;`，
  渲染后复位 `xFlipTexture = false;`（四侧面各一处）。

**DoorTile::getTexture**（`DoorTile.cpp:18-41`）：上半扇 `texture -= 16`；
开合与方向决定哪个面取负贴图（`dir=0 && face=2 → -tex` 等，开与关的映射不同）；
右铰链（`C_RIGHT_HINGE_MASK`）在关闭时额外翻转。**本卡渲染层消费 getTexture 的结果**，
位运算映射实现为纯函数（对拍需要）。

**易错点**：
1. 门**不做面剔除**（六面全渲染），靠形状 `xx0..zz1` 收窄隐式隐藏内面；
2. `xFlipTexture` 是渲染器状态，本卡以局部变量模拟（002 的 `renderFace*` 需支持 x 翻转）；
3. 上半扇的 `yy0/yy1	范围是 1..2（占两格），亮度替换条件的语义需按源逐面核对。

### 3.3 床（`:1447-1619`）★

    data = getData(x,y,z);
    direction = BedTile::getDirection(data);   // DirectionalTile::getDirection，data & 3
    isHead = BedTile::isHeadPiece(data);       // (data & 0x8) != 0

**顶面**（`:1500-1558`）：
- 颜色 `r11*brightness（brightness = getBrightness(x,y+1,z)），系数 1.0；
- 贴图 `getTexture(UP)	，UV 用 `u1 = (xt + 16)/256`（**不减 0.01**，与普通面不同）；
- **按方向旋转 UV**：默认（WEST）不旋转；SOUTH → 90° 顺时针；NORTH → 90° 逆时针；
  EAST → 180°（两组赋值组合）；
- 顶点顺序：`(x1,y1,z1) (x1,y1,z0) (x0,y1,z0) (x0,y1,z1)`，UV 对应 bottomLeft/topLeft/topRight/bottomRight。

**底面（木底）**（`:1475-1498`）：固定渲染，位置 `y + yy0 + 3/16揞，
UV 同样 `+16 不减 0.01	。

**四侧面**（`:1560-1616`）：
- **跳过边**：`skipEdge = DIRECTION_FACING[direction]`，头件时取反方向
  （`DIRECTION_OPPOSITE[direction]	）；被跳过的面不渲染；
- **翻转边**：按方向映射 `flipEdge = WEST/EAST/NORTH/SOUTH	，
  该面渲染时 `xFlipTexture = (flipEdge == 该面)`；
- 亮度：条件替换 `zz0>0/zz1<1/xx0>0/xx1<1	+ 系数 0.8/0.6。

**方向表**（`Direction.cpp:4-23`）：
- `DIRECTION_FACING = [SOUTH, WEST, NORTH, EAST]	（direction → facing）
- `DIRECTION_OPPOSITE = [NORTH, EAST, SOUTH, WEST]	
- `Direction::SOUTH=0, WEST=1, NORTH=2, EAST=3	（`Direction.h:10-13`）

**易错点**：
1. 顶面 UV 旋转是**两组四个角的重映射**，EAST（180°）需要两组同时赋值；
2. `skipEdge	的 facing 值是 `Facing::*	（2..5），与 Direction 值（0..3）不同，勿混用；
3. 床的 `setShape()	默认 `yy1 = 9/16揞（`BedTile.cpp:203-205`），但渲染用 `tt->yy1	（updateShape 的结果）。

## 4. 接口设计

    // 楼梯：形状计算为纯函数（输入 data + 邻居查询结果）
    pub fn stair_set_base_shape(data: i32) -> FaceParams;
    pub fn stair_set_step_shape<L: RenderLevel + ?Sized>(level: &L, x: i32, y: i32, z: i32) -> (FaceParams, bool);
    pub fn stair_set_inner_piece_shape<L: RenderLevel + ?Sized>(level: &L, x: i32, y: i32, z: i32) -> bool;
    pub fn tesselate_stairs_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, tex_faces, no_culling) -> bool;

    // 门
    pub fn door_set_shape(composite_data: i32) -> FaceParams;   // DoorTile::setShape
    pub fn door_get_texture(tex: i32, composite_data: i32, face: i32) -> i32;  // DoorTile::getTexture（纯函数）
    pub fn tesselate_door_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, tex_base, light_emission) -> bool;

    // 床
    pub fn bed_is_head_piece(data: i32) -> bool;                 // (data & 0x8) != 0
    pub fn bed_direction(data: i32) -> i32;                     // data & 3
    pub fn tesselate_bed_in_world<L: RenderLevel + ?Sized>(t, level, x, y, z, params: &FaceParams, tex_up, tex_down, tex_sides, light_emission) -> bool;

**RenderLevel 扩展**（004/006 已加）：本卡复用 `get_data/get_color/light_emission/get_tile/can_fence_connect，
楼梯邻居查询需要 `fn get_tile_and_data(&self, x, y, z) -> (i32, i32)（一次查询返回两个值，
避免渲染层多次查询造成调用方负担——与 003 的 `Region	抽象一致）。

**xFlipTexture 支持**：002 的 `render_face_*	增加 `x_flip: bool	参数（默认 false），
本卡门/床在需要翻转的面传入 true。这是对 002 已验收代码的**接口扩展**，
默认参数保持原行为，002 的 golden 对拍不受影响（需回归验证）。

## 5. 验收标准

1. golden 对拍：
   - 楼梯：4 方向 × 倒置 × 邻居组合（无/背面楼梯同向/背面楼梯反向/锁附）× 2 亮度，
     逐位比较（覆盖三段与内角件两种分支）；
   - 门：16 种 compositeData 组合 × 上下半扇 × 2 亮度，逐位比较（含负贴图翻转）；
   - 床：4 方向 × 头/尾 × 2 亮度，逐位比较（含顶面 UV 旋转与跳过边）；
2. 变异测试：≥14 个注入缺陷（方向常量错位、倒置位漏、内角件漏、门开合映射反、
   铰链位漏、床 skipEdge 反、UV 旋转组错、0.01 多加）全部捕获；
3. `cargo fmt --check / `cargo clippy -- -D warnings	/ `cargo test	全绿（含 002 回归）；
4. 无新增未登记 unsafe；progress.md 回填证据。

## 6. 风险与开放问题

- **RISK-1**：楼梯 `setStepShape/setInnerPieceShape	的邻居查询逻辑分支多（4 方向 × 2 背面方向 × 锁附），
  对拍用例必须构造完整的邻居世界（夹具需支持任意坐标的 tile/data 查询）。
- **RISK-2**：门的 16 种组合 + 上下半扇 + 负贴图，是三形状中状态空间最大的，
  golden 用例需全覆盖，变异测试重点覆盖位掩码。
- **RISK-3**：床的顶面 UV 旋转逻辑（`:1515-1547	）是三组赋值交错，抄写极易漏组。
- **OPEN-Q-1**：`DoorTile::getCompositeData	（上下扇合并）依赖 mc-world 方块状态，
  本卡以参数接收 compositeData，不实现合并逻辑。