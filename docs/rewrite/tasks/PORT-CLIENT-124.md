---
id: PORT-CLIENT-124
title: "I18n 语言表接入与物品描述串（另卡收尾）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/i18n.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/build.rs
  - crates/mc-client/tests/golden_i18n.rs
  - crates/mc-world/src/item_instance.rs
  - crates/mc-world/src/tile_table.rs
  - tools/golden/extract_tiles.py
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/client/i18n.json
  - tests/golden/manifest.json
depends_on: [PORT-CLIENT-121, PORT-CLIENT-123, PORT-WORLD-025]
equivalence: L0
estimate: 1d
---

## 1. 目标

把源 `locale/I18n.cpp` 的语言表加载/查询/描述串移植到 Rust，并在 HUD 的
「选中物品名」上接入（关闭 PORT-CLIENT-121/123 的差异登记「物品名 I18n 另卡」）。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 解析 | 空表 | lang 文本含 CRLF、空格、无 `=` 行、空值、重复键、值含 `=` | key/value 各 trim `" \t\n\r"`；无 `=` 跳过；重复键**首次出现**胜出（std::map::insert 不覆盖） | L0 |
| 加载顺序 | 已有旧表 | `load_language("en_US")` / `load_language("zh_CN")` | 先清空；读 `lang/en_US.lang`；code≠en_US 再读 `lang/<code>.lang`；已存在键不被覆盖 | L0 |
| get | 已加载 | 存在的 key / 不存在的 key | 命中返回值；缺失返回 `key + '<'`（`I18n::get(id)`） | L0 |
| getDescriptionString | 已加载 | 物品实例 | 见 §3 | L0 |
| 物品描述 id | 已加载 | `ItemInstance(id,aux)` | 见 §3 虚派发表 | L0 |
| 物品显示名 | 已加载 | 选中的物品实例 | `I18n::get(descriptionId + ".name")`（缺失 `id + '<'`） | L0 |

## 3. 源行为笔记

- `loadLanguage`（I18n.cpp:11-18）：`_strings.clear()` → `lang/en_US.lang`（overwrite=true）
  → `languageCode != "en_US"` 时 `lang/<code>.lang`（overwrite=true）。
- `fillTranslations`（:39-64）：`std::getline` 按 `\n` 断行（`\r` 由 trim 吸收）；
  每行 `find('=')`，`npos` 跳过；key/value 都 `Util::stringTrim`（`" \t\n\r"`）；
  `_strings.insert(pair)` **不覆盖已存在键** → 重复键首次胜出（即使 overwrite=true）。
- `get(id)`（:30-37）：未命中返回 `id + '<'`（不是空串）。
- `getDescriptionId()`（ItemInstance.cpp:196-198）：`id ? Item::items[id]->getDescriptionId(this)
  : "EmptyItemInstance"`，经 `Item*` 调用 `Item::getDescriptionId(const ItemInstance*) const`
  虚方法，覆写情况：
  - TileItem（Tile/AuxData/Sapling/Leaf）：`Tile::tiles[tileId]->getDescriptionId()`
    = `tile.` + `Tile::descriptionId` 名（Tile.cpp:653-657）。未调用 `setDescriptionId`
    的方块（95、255）为 `""`（Tile.h:386 默认构造）。
  - ClothTileItem（ClothTileItem.h:32-34）：`super::getDescriptionId() + "." +
    COLOR_DESCS[ClothTile::getTileDataForItemAuxValue(aux)]`（`(~aux)&0xf`）。
  - StoneSlabTileItem（StoneSlabTileItem.h:35-41）：`tile.stoneSlab.` + SLAB_NAMES[clamp]
    （`SLAB_NAMES_COUNT = 6`）。
  - DyePowderItem（DyePowderItem.cpp:35-39）：`item.dyePowder.` + COLOR_DESCS[clamp(aux,0,15)]。
  - **CoalItem（CoalItem.h:21）的 `getDescriptionId(ItemInstance*)` 不带 `const`、
    参数非 const，不构成对虚函数的覆写**；经 `Item*` 调用走基类 → 恒 `item.coal`
    （aux=1 不返回 `item.charcoal`）。
- `getDescriptionString`（I18n.cpp:66-129）：
  - 特判：cloth(35) → `aux ? desc.wool : desc.woolstring`；fenceGate(107) → `desc.fence`；
    stoneSlabHalf(44) → `desc.slab`（这三条走 `I18n::get(id)` 的 `id+'<'` 回退）；
  - 逐字符 tolower → 首字符 `t` 时全替换 `tile.`→`desc.`，首字符 `i` 时 `item.`→`desc.`；
  - 命中直接返回；否则删去 9 个材质词（wood/iron/stone/diamond/gold/brick/emerald/lapis/cloth）
    再查；再否则 `desc == "tile.workbench"` 时查 `desc.craftingtable`；
  - 都没有返回 `desc + " : couldn't find desc"`（原 descriptionId）。
- `ItemInstance::getName()`（:203-205）= `I18n::get(getDescriptionId() + ".name")`。

## 4. 映射设计

- `mc-world::tile_table`：新增生成表 `TILE_DESC_IDS`（89 项，id → `tile.<name>` 或 `""`）
  与 `tile_description_id(id)`；由 `tools/golden/extract_tiles.py` 从 Tile.cpp 的
  `setDescriptionId` 提取（不手抄），并加锚点断言（1=stone、35=cloth、95/255 为空）。
- `mc-world::item_instance`：`description_id()` 由 `&'static str` 改为 `String`，
  实现上述虚派发表；新增 `DYE_COLOR_DESCS[16]` / `SLAB_NAMES[6]` 常量。
  （该函数此前无调用方，改动无外部影响。）
- `mc-client::i18n`：`I18n` 实例持有 `BTreeMap<String,String>`；`string_trim`/`string_replace`
  按 StringUtils 语义；`load_language` 走 `asset_paths::read_asset`；
  `load_language_with` 允许注入读取器（测试用）。
- `mc-client::play`：`PlayApp` 新增 `i18n` 字段，`PlayApp::new` 加载 `en_US`；
  `item_display_name(i18n, item)` = `get_or_fallback(description_id + ".name")`；
  语言表为空（资产缺失）时回退到旧的可读化占位（差异 D-1）。
- `build.rs`：运行期资源复制清单加 `lang/en_US.lang`（129 个文件）。
- `cpp/tools/golden/golden_gen.cpp`（只读工具区授权修改）：新增 `make_i18n_cases()`，
  复刻 I18n 解析/加载/描述串 + 描述 id 派发表；Tile 描述名在生成期从只读 Tile.cpp
  提取（不手抄）；读取 `assets/lang/en_US.lang` 作为输入。
- golden：`tests/golden/client/i18n.json`（parse 8 + load 7 + desc_id 26 +
  desc_string 26 + name 26 = 93 state 用例）；`manifest.json` files 168 → 169。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 语言表解析（trim/无 =/空值/重复键/值含 =/CRLF）与源一致
- [x] 加载顺序（clear → en_US → 叠加语言）与源一致
- [x] get 缺失返回 `id + '<'`
- [x] getDescriptionId 全部覆写分支（Tile/Aux/Sapling/Leaf/Cloth/Slab/Dye/Coal）
- [x] getDescriptionString 特判、tolower、去材质、workbench 映射、fallback
- [x] HUD 选中物品名走真实语言表（`item_display_name`）
- [x] golden 对拍 + 单元测试 + fmt / clippy / verify.py 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 语言表载体 | 进程级静态 `I18n::_strings` | `I18n` 实例，调用方持有 | 可测试、无全局可变状态 |
| 资源缺失回退 | 表为空 → 返回 `id + '<'` | 表为空时 `item_display_name` 回退到旧可读化占位（D-1） | assets 未入库时的既有可玩性兜底（PORT-CLIENT-121 D-3 同口径） |
| 语言包 | 源仅随包提供 en_US.lang | 仅加载 `lang/en_US.lang`（其余 code 按同一算法尝试读取） | 资产仅入库 en_US.lang |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | `cargo test -p mc-client --test golden_i18n`：**1/1 通过**（93 条 state 用例） |
| 变异测试 | 10/10 捕获（trim 漏 \r、重复键覆盖、缺失键漏 '<'、cloth 颜色索引漏 ~、slab 钳制 `>=`→`>`、tile.→desc. 跳过、去材质跳过、dye clamp→&0xf、cloth 特判取反、workbench 映射失效）；初跑 slab 钳制漏网，补 `{44,6}` 用例后捕获 |
| 单元 | `cargo test -p mc-client --lib i18n`：**6/6 通过** |
| golden 生成器 | `cmake --build build/golden && ./build/golden/golden-gen.exe --out tests/golden` 仅新增 i18n.json + manifest 变更（其余 golden 字节稳定） |
| verify.py | **OK（files=169, inputs=1）** |
| 回归 | `cargo test -p mc-client` / `cargo test -p mc-world` 全绿；fmt/clippy 全绿 |
| 关键发现 | `std::map::insert` 不覆盖已存在键 → 重复键首次胜出（overwrite 参数在源实现里对重复键无效） |
| 关键发现 | CoalItem 的 `getDescriptionId(ItemInstance*)` 不覆写虚方法 → aux=1 仍返回 `item.coal` |
| 关键发现 | cloth 的 aux 颜色索引是 `(~aux) & 0xf`（aux=0 → white，aux=1 → orange） |
