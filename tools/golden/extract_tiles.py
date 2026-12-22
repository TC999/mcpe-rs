"""从 Tile.cpp 提取方块属性表，生成 Rust 源文件与 golden JSON。

同一份提取结果驱动两边，避免转录分歧；生成结果提交到仓库，
由 tests/golden/tile/cases.json 的哈希锁定，源变更会被 verify.py 捕获。
"""
import json
import re
from pathlib import Path

SRC = Path('cpp/handheld/src/world/level/tile/Tile.cpp')
OUT_RS = Path('crates/mc-world/src/tile_table.rs')
OUT_JSON = Path('tests/golden/tile/cases.json')

# 子类构造器内定的默认材质（从各 *Tile.h/.cpp 的 super(...) / Tile(...) 提取）。
# 源中 initTiles 只对部分方块显式写 Material::xxx；其余由子类构造器决定。
# 忽略此表会把 leaves/wood/plant 等一律错标为 stone（PORT-WORLD-007 遗留缺陷）。
CLASS_MATERIAL = {
    'BedTile': 'cloth',
    'BookshelfTile': 'wood',
    'Bush': 'plant',
    'CactusTile': 'cactus',
    'CarriedTile': 'dirt',
    'ChestTile': 'wood',
    'ClayTile': 'clay',
    'ClothTile': 'cloth',
    'DirtTile': 'dirt',
    'FarmTile': 'dirt',
    'FenceGateTile': 'wood',
    'FenceTile': 'wood',
    'FireTile': 'fire',
    'FurnaceTile': 'stone',
    'GrassTile': 'dirt',
    'HeavyTile': 'sand',
    'IceTile': 'ice',
    'LadderTile': 'decoration',
    'LeafTile': 'leaves',
    'LiquidTile': 'lava',
    'MelonTile': 'vegetable',
    'MetalTile': 'metal',
    'OreTile': 'stone',
    'QuartzBlockTile': 'stone',
    'RedStoneOreTile': 'stone',
    'ReedTile': 'plant',
    'SandStoneTile': 'stone',
    'SandTile': 'sand',
    'SignTile': 'wood',
    'SnowTile': 'snow',
    'StoneSlabTile': 'stone',
    'StoneTile': 'stone',
    'StonecutterTile': 'stone',
    'TallGrass': 'replaceable_plant',
    'Tile': 'stone',
    'TntTile': 'explosive',
    'TopSnowTile': 'topSnow',
    'TorchTile': 'decoration',
    'TreeTile': 'wood',
    'WebTile': 'web',
    'WorkbenchTile': 'wood',
    # ---- 继承链补充（父类决定材质） ----
    'Sapling': 'plant',
    'Mushroom': 'plant',
    'GravelTile': 'sand',
    'ObsidianTile': 'stone',
    'InvisibleTile': 'stone',
    'MultiTextureTile': 'stone',
    'HalfTransparentTile': 'stone',
    'GlassTile': 'glass',
    'LightGemTile': 'glass',
    'ThinFenceTile': 'glass',
    'StairTile': 'stone',
    'CropTile': 'plant',
    'StemTile': 'plant',
    'NetherReactor': 'metal',
    'HellSandTile': 'sand',
    'LiquidTileDynamic': 'water',
    'LiquidTileStatic': 'water',
    'DoorTile': 'wood',
    'TrapDoorTile': 'wood',
}

# StairTile 的材质取自 base tile（StairTile.h:35 super(id, base->tex, base->material)）
STAIR_BASE_MATERIAL = {
    53: 'wood', 67: 'stone', 108: 'stone', 109: 'stone',
    114: 'stone', 128: 'stone', 156: 'stone',
}

# 材质名 → Rust 常量名（按 initTiles 中出现的 Material::xxx）
MAT = {
    'stone': 'STONE', 'wood': 'WOOD', 'dirt': 'DIRT', 'metal': 'METAL',
    'water': 'WATER', 'lava': 'LAVA', 'glass': 'GLASS', 'sand': 'SAND',
    'leaves': 'LEAVES', 'plant': 'PLANT', 'cloth': 'CLOTH', 'ice': 'ICE',
    'cactus': 'CACTUS', 'clay': 'CLAY', 'snow': 'SNOW', 'web': 'WEB',
    'air': 'AIR', 'sponge': 'SPONGE', 'fire': 'FIRE', 'coral': 'CORAL',
    'cake': 'CAKE', 'portal': 'PORTAL', 'explosive': 'EXPLOSIVE',
    'decoration': 'DECORATION', 'vegetable': 'VEGETABLE',
    'topSnow': 'TOP_SNOW', 'replaceable_plant': 'REPLACEABLE_PLANT',
}


def extract():
    text = SRC.read_text(encoding='utf-8', errors='replace')
    lines = text.split('\n')
    start = next(i for i, l in enumerate(lines) if 'void Tile::initTiles()' in l)
    end = next(i for i in range(start + 1, len(lines)) if lines[i].startswith('/*static*/'))

    entries = []
    # 按分号切分整段函数体（语句可跨行），并记录每段起始行号
    segments = []  # (起始行号, 语句文本)
    cur_start = None
    cur = []
    for i in range(start, end):
        code = lines[i].split('//')[0]
        if not code.strip():
            continue
        if cur_start is None:
            cur_start = i + 1
        cur.append(code.strip())
        if ';' in code:
            segments.append((cur_start, ' '.join(cur)))
            cur_start = None
            cur = []
    if cur:
        segments.append((cur_start, ' '.join(cur)))

    for st, stmt in segments:
        if '->init()' not in stmt:
            continue
        # 兼容三种写法：
        #   = new Tile(4, ...)
        #   = (GrassTile*) (new GrassTile(2))
        #   = (FireTile*) (new FireTile(51, ...))
        m = re.search(
            r'=\s*(?:\(\s*[\w:]+\s*\*\s*\)\s*)?\(?\s*new\s+([\w:]+)\s*\(\s*(\d+)',
            stmt,
        )
        if not m:
            continue
        cls, tid = m.group(1), int(m.group(2))

        dt = re.search(r'setDestroyTime\(\s*(-?[\d.]+)\s*f?\s*\)', stmt)
        ex = re.search(r'setExplodeable\(\s*(-?[\d.]+)\s*f?\s*\)', stmt)
        lb = re.search(r'setLightBlock\(\s*(\d+)\s*\)', stmt)
        le = re.search(r'setLightEmission\(\s*([^)]+?)\s*\)', stmt)
        mat = re.search(r'Material::(\w+)', stmt)
        # 源 `Tile::setDescriptionId`（Tile.cpp:653-657）：descriptionId = "tile." + id；
        # 未调用时 descriptionId 为空串（Tile.h:386 默认构造）。
        de = re.search(r'setDescriptionId\("([^"]*)"\)', stmt)

        # 模拟源的 setter 语义（Tile.cpp:681-692）：
        #   setDestroyTime(v): destroySpeed = v;
        #                      if explosionResistance < v*5: explosionResistance = v*5
        #   setExplodeable(v): explosionResistance = v*3
        # 注意：链式调用顺序会影响最终值，故按语句中出现的先后顺序处理。
        destroy_speed = 0.0          # 源 Tile 构造函数未显式初始化 → 依赖类内默认
        explosion = 0.0

        # 按出现位置排序两个 setter，还原链式调用顺序
        calls = []
        if dt:
            calls.append((dt.start(), 'destroy', float(dt.group(1))))
        if ex:
            calls.append((ex.start(), 'explode', float(ex.group(1))))
        for _, kind, val in sorted(calls):
            if kind == 'destroy':
                destroy_speed = val
                if explosion < val * 5:
                    explosion = val * 5
            else:
                explosion = val * 3

        entries.append({
            'id': tid,
            'class': cls,
            'material': mat.group(1) if mat else None,
            'destroySpeed': destroy_speed,
            'explosionResistance': explosion,
            'lightBlock': int(lb.group(1)) if lb else None,
            'lightEmissionExpr': le.group(1) if le else None,
            'descName': de.group(1) if de else '',
            'srcLine': st,
        })
    return entries


def eval_light_emission(expr):
    """把源表达式转成 Level::MAX_BRIGHTNESS 的乘数。

    源：lightEmission[id] = (int)(Level::MAX_BRIGHTNESS * f)，MAX_BRIGHTNESS = 15。
    表达式形如 `15 / 16.0f`、`1.0f`、`2 / 16.0f`。
    """
    if expr is None:
        return 0
    e = expr.replace('f', '').replace('F', '').strip()
    # 只允许数字与四则运算
    if not re.fullmatch(r'[\d./+*\- ]+', e):
        raise ValueError(f'无法求值的 lightEmission 表达式: {expr!r}')
    val = eval(e, {'__builtins__': {}}, {})  # noqa: S307 - 已用正则白名单校验
    return int(15 * val)


appendix = '\n\n/// 非实心方块 ID（源 `Tile::solid[id] = false`）。\n///\n/// 由各子类覆写 `isSolidRender()` 返回 false 决定。\n///\n/// **注意**：ID **0（空气）** 必须包含。源 `Tile.cpp:52` 的\n/// `bool Tile::solid[] = {false};` 让整个数组零初始化，而 `initTiles` 中\n/// id=0 没有方块实例，故 `solid[0]` **保持 false**。\npub const NON_SOLID_IDS: [u8; 27] = [\n    0, 8, 9, 10, 11, 30, 37, 38, 50, 51, 53, 60, 63, 65, 67, 68, 78, 81, 83, 85, 102, 107, 108,\n    109, 114, 128, 156,\n];\n\n/// 源 `Tile::solid[id]`。\npub fn is_solid(id: u8) -> bool {\n    !NON_SOLID_IDS.contains(&id)\n}\n\n/// 源 `Tile::transformToValidBlockId(int blockId)`（Tile.cpp:311-313）：以 (0,0,0) 调四参版。\npub fn transform_to_valid_block_id_origin(block_id: i32) -> i32 {\n    transform_to_valid_block_id(block_id, 0, 0, 0)\n}\n\n/// 源 `Tile::transformToValidBlockId(int blockId, int x, int y, int z)`（Tile.cpp:315-319）：\n/// `blockId != 0 && Tile::tiles[blockId] == NULL` 时按 `(x+y+z)&1` 替换为\n/// `info_updateGame1`(248) / `info_updateGame2`(249)。越界 id（源为 OOB/UB）按无效处理。\npub fn transform_to_valid_block_id(block_id: i32, x: i32, y: i32, z: i32) -> i32 {\n    if block_id != 0 {\n        let valid = (0..=255).contains(&block_id) && tile(block_id as u8).is_some();\n        if !valid {\n            return if ((x + y + z) & 1) == 1 { 248 } else { 249 };\n        }\n    }\n    block_id\n}\n'

entries = extract()

# 锚点校验
by_id = {e['id']: e for e in entries}
assert by_id[7]['destroySpeed'] == -1.0, 'bedrock destroySpeed'
assert by_id[8]['lightBlock'] == 3, 'water lightBlock'
assert by_id[79]['lightBlock'] == 3, 'ice lightBlock'
assert by_id[1]['destroySpeed'] == 1.5, 'rock destroySpeed'
assert len(entries) >= 80, f'条目过少 {len(entries)}'
by_class = {e['id']: e['class'] for e in entries}
assert by_class[18] == 'LeafTile', 'id=18 应为 LeafTile'
assert by_id[1]['descName'] == 'stone', 'id=1 描述名 '
assert by_id[35]['descName'] == 'cloth', 'id=35 描述名 '
assert by_id[95]['descName'] == '' and by_id[255]['descName'] == '', 'id=95/255 无描述名'
assert CLASS_MATERIAL['LeafTile'] == 'leaves'
assert CLASS_MATERIAL['FenceTile'] == 'wood'

for e in entries:
    e['lightEmission'] = eval_light_emission(e['lightEmissionExpr'])

# 生成 Rust
rows = []
for e in sorted(entries, key=lambda x: x['id']):
    # 显式 Material::xxx 优先；否则用子类构造器的默认材质。
    # 两者都没有 => 报错（禁止静默回退，PORT-WORLD-007 的 STONE 误标就是这么来的）。
    if e['class'] == 'StairTile':
        mat_name = STAIR_BASE_MATERIAL.get(e['id'], 'stone')
    else:
        mat_name = e['material'] or CLASS_MATERIAL.get(e['class'])
    if mat_name is None:
        raise SystemExit(
            'id={} class={} 无显式材质且不在 CLASS_MATERIAL 表中'.format(e['id'], e['class'])
        )
    if mat_name not in MAT:
        raise SystemExit('id={} 的材质 {!r} 不在 MAT 表中'.format(e['id'], mat_name))
    mat = MAT[mat_name]
    ds = e['destroySpeed']
    ex = e['explosionResistance']
    lb = e['lightBlock'] if e['lightBlock'] is not None else -1
    le = e['lightEmission']
    rows.append('    ({}, materials::{}, {}, {}, {}, {}),'.format(e['id'], mat, ds, ex, lb, le))

# 源 Tile::descriptionId（Tile.cpp:653-657："tile." + id；未调用 setDescriptionId 为空串）。
# PORT-CLIENT-124：I18n 物品名/描述串。
desc_rows = []
for e in sorted(entries, key=lambda x: x['id']):
    full = ('tile.' + e['descName']) if e['descName'] else ''
    desc_rows.append('    ({}, "{}"),'.format(e['id'], full))

rs = '''//! 方块属性表（由 `tools/golden/extract_tiles.py` 从源生成，请勿手改）。
//!
//! 数据来源：`cpp/handheld/src/world/level/tile/Tile.cpp` 的 `Tile::initTiles()`。
//! 重新生成：`python tools/golden/extract_tiles.py`
//!
//! 每行：(id, material, destroySpeed, explosionResistance, lightBlock, lightEmission, srcLine)
//! 注意：`lightBlock = -1` 表示源未显式调用 `setLightBlock`，
//!       此时由 `Tile::init()` 的 `lightBlock[id] = isSolidRender() ? 255 : 0` 决定。

use crate::material::materials;
use crate::material::Material;

/// 常用方块 ID（源 `Tile::initTiles`，`Tile.cpp:161-268`）。
pub mod tile_id {{
    /// `Tile::rock`（`Tile.cpp:161`）。
    pub const ROCK: u8 = 1;
    /// `Tile::grass`（`Tile.cpp:162`）。
    pub const GRASS: u8 = 2;
    /// `Tile::dirt`（`Tile.cpp:163`）。
    pub const DIRT: u8 = 3;
    /// `Tile::calmWater`（`Tile.cpp:169`）。
    pub const CALM_WATER: u8 = 9;
    /// `Tile::sand`（`Tile.cpp:172`）。
    pub const SAND: u8 = 12;
    /// `Tile::gravel`（`Tile.cpp:173`）。
    pub const GRAVEL: u8 = 13;
    /// `Tile::sandStone`（`Tile.cpp:183`）。
    pub const SAND_STONE: u8 = 24;
    /// `Tile::ice`（`Tile.cpp:227`）。
    pub const ICE: u8 = 79;
    /// `Tile::unbreakable`（`Tile.cpp:167`）。
    pub const UNBREAKABLE: u8 = 7;
    /// `Tile::cactus`（`Tile.cpp:229`）。
    pub const CACTUS: u8 = 81;
    /// `Tile::clay`（`Tile.cpp:230`）。
    pub const CLAY: u8 = 82;
    /// `Tile::farmland`（`Tile.cpp:211`）。
    pub const FARMLAND: u8 = 60;
    /// `Tile::treeTrunk`（`Tile.cpp:177`）。
    pub const TREE_TRUNK: u8 = 17;
    /// `Tile::leaves`（`Tile.cpp:178`）。
    pub const LEAVES: u8 = 18;
}}

/// 方块属性（源的 `Tile` 实例数据字段）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileDef {{
    pub id: u8,
    pub material: Material,
    pub destroy_speed: f32,
    pub explosion_resistance: f32,
    /// 源 `Tile::lightBlock[id]`；`-1` 表示未显式设置（由 init 派生）。
    pub light_block: i32,
    /// 源 `Tile::lightEmission[id]`。
    pub light_emission: i32,
}}

/// 源 `Tile::initTiles()` 的完整方块表（{count} 项，按 id 升序）。
pub static TILES: [(u8, Material, f32, f32, i32, i32); {count}] = [
{rows}
];

/// 按 id 查找方块属性。
pub fn tile(id: u8) -> Option<TileDef> {{
    TILES.iter().find(|t| t.0 == id).map(|t| TileDef {{
        id: t.0,
        material: t.1,
        destroy_speed: t.2,
        explosion_resistance: t.3,
        light_block: t.4,
        light_emission: t.5,
    }})
}}

/// 源 `Tile::descriptionId`（`Tile::setDescriptionId` 写入：`"tile." + name`）。
///
/// 未调用 `setDescriptionId` 的方块（95、255）为空串（`Tile.h:386` 默认构造）。
pub static TILE_DESC_IDS: [(u8, &str); {count}] = [
{desc_rows}
];

/// 源 `Tile::getDescriptionId()`（`Tile.cpp:664-667`）：返回 `descriptionId`。
pub fn tile_description_id(id: u8) -> &'static str {{
    TILE_DESC_IDS
        .iter()
        .find(|t| t.0 == id)
        .map(|t| t.1)
        .unwrap_or("")
}}
'''.format(count=len(rows), rows='\n'.join(rows), desc_rows='\n'.join(desc_rows))

OUT_RS.parent.mkdir(parents=True, exist_ok=True)
OUT_RS.write_text(rs + appendix, encoding='utf-8')
rs += appendix


# 生成 golden（键字典序：entries < source）
lines_out = ['{', '  "entries": [']
for i, e in enumerate(sorted(entries, key=lambda x: x['id'])):
    obj = '{{"destroySpeed": {ds}, "explode": {ex}, "id": {id}, "lightBlock": {lb}, "lightEmission": {le}}}'.format(
        ds=repr(float(e['destroySpeed'])),
        ex=repr(float(e['explosionResistance'])),
        id=e['id'],
        lb=e['lightBlock'] if e['lightBlock'] is not None else 'null',
        le=e['lightEmission'],
    )
    lines_out.append('    ' + obj + (',' if i + 1 < len(entries) else ''))
lines_out.append('  ],')
lines_out.append('  "source": "cpp/handheld/src/world/level/tile/Tile.cpp:initTiles"')
lines_out.append('}')
OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
OUT_JSON.write_text('\n'.join(lines_out) + '\n', encoding='utf-8')

print('generated {} tiles'.format(len(entries)))
print('  {}'.format(OUT_RS))
print('  {}'.format(OUT_JSON))