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

# 材质名 → Rust 常量名（按 initTiles 中出现的 Material::xxx）
MAT = {
    'stone': 'STONE', 'wood': 'WOOD', 'dirt': 'DIRT', 'metal': 'METAL',
    'water': 'WATER', 'lava': 'LAVA', 'glass': 'GLASS', 'sand': 'SAND',
    'leaves': 'LEAVES', 'plant': 'PLANT', 'cloth': 'CLOTH', 'ice': 'ICE',
    'cactus': 'CACTUS', 'clay': 'CLAY', 'snow': 'SNOW', 'web': 'WEB',
    'air': 'AIR', 'sponge': 'SPONGE', 'fire': 'FIRE', 'coral': 'CORAL',
    'cake': 'CAKE', 'portal': 'PORTAL', 'explosive': 'EXPLOSIVE',
    'decoration': 'DECORATION', 'vegetable': 'VEGETABLE',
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


entries = extract()

# 锚点校验
by_id = {e['id']: e for e in entries}
assert by_id[7]['destroySpeed'] == -1.0, 'bedrock destroySpeed'
assert by_id[8]['lightBlock'] == 3, 'water lightBlock'
assert by_id[79]['lightBlock'] == 3, 'ice lightBlock'
assert by_id[1]['destroySpeed'] == 1.5, 'rock destroySpeed'
assert len(entries) >= 80, f'条目过少 {len(entries)}'

for e in entries:
    e['lightEmission'] = eval_light_emission(e['lightEmissionExpr'])

# 生成 Rust
rows = []
for e in sorted(entries, key=lambda x: x['id']):
    mat = MAT.get(e['material'], 'STONE')
    ds = e['destroySpeed']
    ex = e['explosionResistance']
    lb = e['lightBlock'] if e['lightBlock'] is not None else -1
    le = e['lightEmission']
    rows.append('    ({}, materials::{}, {}, {}, {}, {}),'.format(e['id'], mat, ds, ex, lb, le))

rs = '''//! 方块属性表（由 `tools/golden/extract_tiles.py` 从源生成，请勿手改）。
//!
//! 数据来源：`cpp/handheld/src/world/level/tile/Tile.cpp` 的 `Tile::initTiles()`。
//! 重新生成：`python tools/golden/extract_tiles.py`
//!
//! 每行：(id, material, destroySpeed, explosionResistance, lightBlock, lightEmission, srcLine)
//! 注意：`lightBlock = -1` 表示源未显式调用 `setLightBlock`，
//!       此时由 `Tile::init()` 的 `lightBlock[id] = isSolidRender() ? 255 : 0` 决定。

use crate::material::Material;
use crate::material::materials;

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
'''.format(count=len(rows), rows='\n'.join(rows))

OUT_RS.parent.mkdir(parents=True, exist_ok=True)
OUT_RS.write_text(rs, encoding='utf-8')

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