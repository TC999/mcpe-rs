#!/usr/bin/env python3
"""Recipes 配方表提取（PORT-WORLD-029）。

解析 Recipes.cpp 直注册段 + 6 个分类 addRecipes（Tool/Weapon/Armor/Ore 模板循环在
Python 中按源循环参数展开），生成：
  1. crates/mc-world/src/recipes_table.rs —— 配方表数据（同源生成）
  2. tests/golden/item/recipes_cases.json —— 注册表摘要
同源模式：golden 期望值由本参考实现计算，Rust 匹配逻辑独立编码后比对。
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT_JSON = ROOT / 'tests/golden/item/recipes_cases.json'
OUT_RS = ROOT / 'crates/mc-world/src/recipes_table.rs'

DESC_TO_ID = {}
tt = (ROOT / 'crates/mc-world/src/item_table.rs').read_text(encoding='utf-8')
for e in re.split(r'ItemDef \{', tt)[1:]:
    m = re.search(r'id: (\d+)', e)
    d = re.search(r'desc_id: "([^"]*)"', e)
    if m and d:
        DESC_TO_ID[d.group(1).replace('item.', '')] = int(m.group(1))
assert DESC_TO_ID.get('swordIron') == 267
assert DESC_TO_ID.get('pickaxeIron') == 257
assert DESC_TO_ID.get('apple') == 260
assert DESC_TO_ID.get('ingotIron') == 265
assert DESC_TO_ID.get('emerald') == 264
assert DESC_TO_ID.get('ingotGold') == 266
assert DESC_TO_ID.get('flint') == 318
assert DESC_TO_ID.get('stick') == 280
assert DESC_TO_ID.get('string') == 287
assert DESC_TO_ID.get('snowball') == 332
assert DESC_TO_ID.get('dyePowder') == 351
assert DESC_TO_ID.get('netherbrickItem') == 405
assert DESC_TO_ID.get('netherquartz') == 406
assert DESC_TO_ID.get('leather') == 334
assert DESC_TO_ID.get('paper') == 339
assert DESC_TO_ID.get('book') == 340
assert DESC_TO_ID.get('brick') == 336
assert DESC_TO_ID.get('clay') == 337
assert DESC_TO_ID.get('yellowDust') == 348
assert DESC_TO_ID.get('sulphur') == 289
assert DESC_TO_ID.get('wheat') == 296
assert DESC_TO_ID.get('bread') == 297
assert DESC_TO_ID.get('bowl') == 281
assert DESC_TO_ID.get('melon') == 360
assert DESC_TO_ID.get('seedsMelon') == 362
assert DESC_TO_ID.get('feather') == 288
assert DESC_TO_ID.get('bone') == 352
assert DESC_TO_ID.get('shears') == 359
assert DESC_TO_ID.get('bow') == 261
assert DESC_TO_ID.get('arrow') == 262
assert DESC_TO_ID.get('mushroomStew') == 282

TILE_NAME_ID = {}
tile_cpp = (ROOT / 'cpp/handheld/src/world/level/tile/Tile.cpp').read_text(encoding='utf-8', errors='replace')
lines = tile_cpp.split('\n')
si = next(i for i, l in enumerate(lines) if 'void Tile::initTiles()' in l)
ei = next(i for i in range(si + 1, len(lines)) if lines[i].startswith('/*static*/'))
cur, cs = [], None
for i in range(si, ei):
    code = re.sub(r'/\*.*?\*/', '', lines[i]).split('//')[0]
    if not code.strip():
        continue
    if cs is None:
        cs = i + 1
    cur.append(code.strip())
    if ';' in code:
        seg = ' '.join(cur)
        m = re.search(r'(\w+)\s*=', seg)
        m2 = re.search(r'new\s+[\w:]+\((\d+)', seg)
        if m and m2:
            TILE_NAME_ID[m.group(1)] = int(m2.group(1))
        cur, cs = [], None
assert TILE_NAME_ID.get('rock') == 1
assert TILE_NAME_ID.get('wood') == 5
assert TILE_NAME_ID.get('stoneBrick') == 4
assert TILE_NAME_ID.get('sandStone') == 24
assert TILE_NAME_ID.get('stoneBrickSmooth') == 98
assert TILE_NAME_ID.get('cloth') == 35
assert TILE_NAME_ID.get('treeTrunk') == 17
assert TILE_NAME_ID.get('redBrick') == 45
assert TILE_NAME_ID.get('netherBrick') == 112
assert TILE_NAME_ID.get('mushroom1') == 39
assert TILE_NAME_ID.get('mushroom2') == 40
assert TILE_NAME_ID.get('flower') == 37
assert TILE_NAME_ID.get('glass') == 20
assert TILE_NAME_ID.get('sand') == 12
assert TILE_NAME_ID.get('chest') == 54
assert TILE_NAME_ID.get('furnace') == 61
assert TILE_NAME_ID.get('workBench') == 58
assert TILE_NAME_ID.get('stonecutterBench') == 245
assert TILE_NAME_ID.get('thinGlass') == 102
assert TILE_NAME_ID.get('stoneSlabHalf') == 44

SLAB = {"STONE_SLAB": 0, "SAND_SLAB": 1, "WOOD_SLAB": 2, "COBBLESTONE_SLAB": 3, "BRICK_SLAB": 4, "SMOOTHBRICK_SLAB": 5}
SANDSTONE = {"TYPE_HEIROGLYPHS": 1, "TYPE_SMOOTHSIDE": 2}
QUARTZ = {"TYPE_DEFAULT": 0, "TYPE_CHISELED": 1, "TYPE_LINES": 2}
DYE = {"BLACK": 0, "RED": 1, "GREEN": 2, "BROWN": 3, "BLUE": 4, "PURPLE": 5, "CYAN": 6, "SILVER": 7, "GRAY": 8, "PINK": 9, "LIME": 10, "YELLOW": 11, "LIGHT_BLUE": 12, "MAGENTA": 13, "ORANGE": 14, "WHITE": 15}

def strip_comment(s):
    return re.sub(r'/\*.*?\*/', '', s)

def eval_const(expr):
    expr = expr.strip()
    m = re.match(r'DyePowderItem::(\w+)', expr)
    if m:
        return DYE[m.group(1)]
    m = re.match(r'CoalItem::(\w+)', expr)
    if m:
        return 1 if m.group(1) == 'CHAR_COAL' else 0
    m = re.match(r'StoneSlabTile::(\w+)', expr)
    if m:
        return SLAB[m.group(1)]
    m = re.match(r'SandStoneTile::(\w+)', expr)
    if m:
        return SANDSTONE[m.group(1)]
    m = re.match(r'QuartzBlockTile::(\w+)', expr)
    if m:
        return QUARTZ[m.group(1)]
    if expr.lstrip('-').isdigit():
        return int(expr)
    raise ValueError('unknown const: ' + expr)

def base_stack(expr, count, aux):
    expr = expr.strip().rstrip(')').strip()
    if expr.startswith('Tile::'):
        name = expr[6:].replace('->id', '')
        return ('tile', TILE_NAME_ID[name], count, aux)
    if expr.startswith('Item::'):
        var = expr[6:].replace('->id', '')
        return ('item', DESC_TO_ID[ITEM_VAR_DESC[var]], count, aux)
    raise ValueError('unknown base: ' + expr)

def parse_stack(expr):
    expr = strip_comment(expr).strip()
    m = re.match(r'ItemInstance\((.*)\)$', expr)
    if not m:
        # 源 Recipes.cpp:496-497：definition 的 tile 型成分 aux = ANY_AUX_VALUE
        if expr.startswith('Tile::'):
            return base_stack(expr, 1, -1)
        return base_stack(expr, 1, 0)
    inner = m.group(1)
    depth, parts, cur = 0, [], ''
    for ch in inner:
        if ch == '(':
            depth += 1
        elif ch == ')':
            depth -= 1
        if ch == ',' and depth == 0:
            parts.append(cur.strip())
            cur = ''
        else:
            cur += ch
    parts.append(cur.strip())
    base = parts[0]
    count = 1
    aux = 0
    if len(parts) > 1:
        if parts[1].lstrip('-').isdigit():
            count = int(parts[1])
        else:
            return base_stack(base, 1, eval_const(parts[1]))
    if len(parts) > 2:
        aux = eval_const(parts[2])
    return base_stack(base, count, aux)

def stack_dict(s):
    kind, iid, count, aux = s
    return {"kind": kind, "id": iid, "count": count, "aux": aux}

recipes = []

def add_shaped(result, rows, types):
    width = len(rows[0])
    height = len(rows)
    mapping = dict(types)
    cells = []
    for row in rows:
        for ch in row:
            cells.append(mapping.get(ch))
    recipes.append({"kind": "shaped", "width": width, "height": height,
                    "cells": [None if c is None else stack_dict(c) for c in cells],
                    "result": stack_dict(result)})

def add_shapeless(result, ingredients):
    recipes.append({"kind": "shapeless",
                    "ingredients": [stack_dict(i) for i in ingredients if i],
                    "result": stack_dict(result)})

item_cpp = (ROOT / 'cpp/handheld/src/world/item/Item.cpp').read_text(encoding='utf-8', errors='replace')
ITEM_VAR_DESC = {}
for m in re.finditer(r'Item::(\w+)\s*=\s*[^;]*?setDescriptionId\("(\w+)"\)', strip_comment(item_cpp)):
    ITEM_VAR_DESC[m.group(1)] = m.group(2)
assert ITEM_VAR_DESC.get('sword_iron') == 'swordIron'
assert ITEM_VAR_DESC.get('netherbrick') == 'netherbrickItem'

rec_cpp = (ROOT / 'cpp/handheld/src/world/item/crafting/Recipes.cpp').read_text(encoding='utf-8', errors='replace')
rlines = rec_cpp.split('\n')
rsi = next(i for i, l in enumerate(rlines) if l.startswith('Recipes::Recipes()'))
rei = next(i for i in range(rsi, len(rlines)) if 'LOGI' in rlines[i])

def parse_definition(seg):
    body = seg[seg.index('(') + 1:seg.rindex(')')]
    depth, parts, cur = 0, [], ''
    for ch in body:
        if ch == '(':
            depth += 1
        elif ch == ')':
            depth -= 1
        if ch == ',' and depth == 0:
            parts.append(cur.strip())
            cur = ''
        else:
            cur += ch
    if cur:
        parts.append(cur.strip())
    out = []
    i = 0
    while i < len(parts):
        cpart = parts[i]
        epart = parts[i + 1] if i + 1 < len(parts) else None
        ch = cpart[1] if cpart.startswith("'") else cpart[0]
        stack = parse_stack(epart) if epart else None
        out.append((ch, stack))
        i += 2
    return out

def split_top_commas(body):
    depth, parts, cur = 0, [], ''
    for ch in body:
        if ch == '(':
            depth += 1
        elif ch == ')':
            depth -= 1
        if ch == ',' and depth == 0:
            parts.append(cur.strip())
            cur = ''
        else:
            cur += ch
    if cur:
        parts.append(cur.strip())
    return parts

count_direct = 0
i = rsi
while i < rei:
    stripped = strip_comment(rlines[i]).strip()
    if not (stripped.startswith('addShapedRecipe(') or stripped.startswith('addShapelessRecipe(')):
        i += 1
        continue
    stmt_lines = []
    j = i
    while j < rei:
        code = strip_comment(rlines[j]).split('//')[0]
        if code.strip():
            stmt_lines.append(code.strip())
        if ';' in code:
            break
        j += 1
    stmt = ' '.join(stmt_lines)
    i = j + 1
    head = stmt[stmt.index('(') + 1:]
    if head.endswith(';'):
        head = head[:-1]
    parts = split_top_commas(head)
    result = parse_stack(parts[0])
    if stmt.startswith('addShapelessRecipe('):
        ingredients = []
        for p in parts[1:]:
            if p.startswith('definition('):
                for (ch, s) in parse_definition(p):
                    ingredients.append(s)
            elif p:
                ingredients.append(parse_stack(p))
        add_shapeless(result, ingredients)
    else:
        rows = [p.strip('"') for p in parts[1:-1] if p.startswith('"')]
        types = parse_definition(parts[-1])
        add_shaped(result, rows, types)
    count_direct += 1
print('direct recipes:', count_direct)

TOOL_SHAPES = [("XXX", " # ", " # "), ("X", "#", "#"), ("XX", "X#", " #"), ("XX", " #", " #")]
TOOL_MATERIALS = [(TILE_NAME_ID['wood'], -1), (TILE_NAME_ID['stoneBrick'], -1),
                  (DESC_TO_ID['ingotIron'], 0), (DESC_TO_ID['emerald'], 0), (DESC_TO_ID['ingotGold'], 0)]
TOOL_TARGETS = [
    ['pickaxeWood', 'pickaxeStone', 'pickaxeIron', 'pickaxeDiamond', 'pickaxeGold'],
    ['shovelWood', 'shovelStone', 'shovelIron', 'shovelDiamond', 'shovelGold'],
    ['hatchetWood', 'hatchetStone', 'hatchetIron', 'hatchetDiamond', 'hatchetGold'],
    ['hoeWood', 'hoeStone', 'hoeIron', 'hoeDiamond', 'hoeGold'],
]
tool_count = 0
for m in range(5):
    mat_id, mat_aux = TOOL_MATERIALS[m]
    for t in range(4):
        target = DESC_TO_ID[TOOL_TARGETS[t][m]]
        add_shaped(('item', target, 1, 0), TOOL_SHAPES[t],
                   [('#', ('item', DESC_TO_ID['stick'], 1, 0)), ('X', ('item' if mat_aux == 0 else 'tile', mat_id, 1, mat_aux))])
        tool_count += 1
add_shaped(('item', DESC_TO_ID['shears'], 1, 0), [" #", "# "], [('#', ('item', DESC_TO_ID['ingotIron'], 1, 0))])
tool_count += 1
print('Tool:', tool_count)

WEAPON_TARGETS = ['swordWood', 'swordStone', 'swordIron', 'swordDiamond', 'swordGold']
weapon_count = 0
for m in range(5):
    mat_id, mat_aux = TOOL_MATERIALS[m]
    add_shaped(('item', DESC_TO_ID[WEAPON_TARGETS[m]], 1, 0), ["X", "X", "#"],
               [('#', ('item', DESC_TO_ID['stick'], 1, 0)), ('X', ('item' if mat_aux == 0 else 'tile', mat_id, 1, mat_aux))])
    weapon_count += 1
add_shaped(('item', DESC_TO_ID['bow'], 1, 0), [" #X", "# X", " #X"],
           [('X', ('item', DESC_TO_ID['string'], 1, 0)), ('#', ('item', DESC_TO_ID['stick'], 1, 0))])
add_shaped(('item', DESC_TO_ID['arrow'], 4, 0), ["X", "#", "Y"],
           [('X', ('item', DESC_TO_ID['flint'], 1, 0)), ('#', ('item', DESC_TO_ID['stick'], 1, 0)),
            ('Y', ('item', DESC_TO_ID['feather'], 1, 0))])
weapon_count += 2
print('Weapon:', weapon_count)

ORE = [('goldBlock', 'ingotGold', 0), ('ironBlock', 'ingotIron', 0),
       ('emeraldBlock', 'emerald', 0), ('lapisBlock', 'dyePowder', DYE['BLUE'])]
ore_count = 0
for (tile_name, ingot_desc, dye_aux) in ORE:
    to = ('item', DESC_TO_ID[ingot_desc], 9, dye_aux)
    frm = ('tile', TILE_NAME_ID[tile_name], 1, -1)
    add_shaped(('tile', TILE_NAME_ID[tile_name], 1, -1), ["###", "###", "###"], [('#', to)])
    add_shaped(to, ["#"], [('#', frm)])
    ore_count += 2
print('Ore:', ore_count)

add_shapeless(('item', DESC_TO_ID['mushroomStew'], 1, 0),
              [('tile', TILE_NAME_ID['mushroom1'], 1, -1), ('tile', TILE_NAME_ID['mushroom2'], 1, -1),
               ('item', DESC_TO_ID['bowl'], 1, 0)])
add_shaped(('tile', TILE_NAME_ID['melon'], 1, -1), ["MMM", "MMM", "MMM"],
           [('M', ('item', DESC_TO_ID['melon'], 1, 0))])
add_shaped(('item', DESC_TO_ID['seedsMelon'], 1, 0), ["M"],
           [('M', ('item', DESC_TO_ID['melon'], 1, 0))])
print('Food: 3')

ARMOR_SHAPES = [("XXX", "X X"), ("X X", "XXX", "XXX"), ("XXX", "X X", "X X"), ("X X", "X X")]
ARMOR_MATERIALS = [DESC_TO_ID['leather'], DESC_TO_ID['ingotIron'], DESC_TO_ID['emerald'], DESC_TO_ID['ingotGold']]
ARMOR_TARGETS = [
    ['helmetCloth', 'helmetIron', 'helmetDiamond', 'helmetGold'],
    ['chestplateCloth', 'chestplateIron', 'chestplateDiamond', 'chestplateGold'],
    ['leggingsCloth', 'leggingsIron', 'leggingsDiamond', 'leggingsGold'],
    ['bootsCloth', 'bootsIron', 'bootsDiamond', 'bootsGold'],
]
armor_count = 0
for m in range(4):
    for t in range(4):
        target = DESC_TO_ID[ARMOR_TARGETS[t][m]]
        add_shaped(('item', target, 1, 0), ARMOR_SHAPES[t], [('X', ('item', ARMOR_MATERIALS[m], 1, 0))])
        armor_count += 1
print('Armor:', armor_count)

ST = TILE_NAME_ID
add_shaped(('tile', ST['chest'], 1, -1), ["###", "# #", "###"], [('#', ('tile', ST['wood'], 1, -1))])
add_shaped(('tile', ST['furnace'], 1, -1), ["###", "# #", "###"], [('#', ('tile', ST['stoneBrick'], 1, -1))])
add_shaped(('tile', ST['workBench'], 1, -1), ["##", "##"], [('#', ('tile', ST['wood'], 1, -1))])
add_shaped(('tile', ST['stonecutterBench'], 1, -1), ["##", "##"], [('#', ('tile', ST['stoneBrick'], 1, -1))])
add_shaped(('tile', ST['sandStone'], 1, -1), ["##", "##"], [('#', ('tile', ST['sand'], 1, -1))])
add_shaped(('tile', ST['sandStone'], 4, SANDSTONE['TYPE_SMOOTHSIDE']), ["##", "##"], [('#', ('tile', ST['sandStone'], 1, -1))])
add_shaped(('tile', ST['sandStone'], 1, SANDSTONE['TYPE_HEIROGLYPHS']), ["#", "#"],
           [('#', ('tile', ST['stoneSlabHalf'], 1, SLAB['SAND_SLAB']))])
add_shaped(('tile', ST['stoneBrickSmooth'], 4, -1), ["##", "##"], [('#', ('tile', ST['rock'], 1, -1))])
add_shaped(('tile', ST['thinGlass'], 16, -1), ["###", "###"], [('#', ('tile', ST['glass'], 1, -1))])
add_shaped(('tile', ST['netherBrick'], 1, -1), ["NN", "NN"], [('N', ('item', DESC_TO_ID['netherbrickItem'], 1, 0))])
add_shaped(('tile', ST['quartzBlock'], 1, -1), ["NN", "NN"], [('N', ('item', DESC_TO_ID['netherquartz'], 1, 0))])
print('Structure: 11')

def cloth_result(dye):
    return ('tile', TILE_NAME_ID['cloth'], 1, (~dye) & 0xf)

cloth_count = 0
for i in range(16):
    if i in (DYE['BLACK'], DYE['BROWN'], DYE['SILVER'], DYE['GRAY'], DYE['WHITE']):
        continue
    add_shapeless(cloth_result(i),
                  [('item', DESC_TO_ID['dyePowder'], 1, i), ('tile', TILE_NAME_ID['cloth'], 1, 0)])
    cloth_count += 1
add_shapeless(('item', DESC_TO_ID['dyePowder'], 2, DYE['YELLOW']), [('tile', TILE_NAME_ID['flower'], 1, -1)])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 3, DYE['WHITE']), [('item', DESC_TO_ID['bone'], 1, 0)])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 2, DYE['PINK']),
              [('item', DESC_TO_ID['dyePowder'], 1, DYE['RED']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['WHITE'])])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 2, DYE['ORANGE']),
              [('item', DESC_TO_ID['dyePowder'], 1, DYE['RED']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['YELLOW'])])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 2, DYE['LIME']),
              [('item', DESC_TO_ID['dyePowder'], 1, DYE['GREEN']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['WHITE'])])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 2, DYE['LIGHT_BLUE']),
              [('item', DESC_TO_ID['dyePowder'], 1, DYE['BLUE']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['WHITE'])])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 2, DYE['CYAN']),
              [('item', DESC_TO_ID['dyePowder'], 1, DYE['BLUE']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['GREEN'])])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 2, DYE['PURPLE']),
              [('item', DESC_TO_ID['dyePowder'], 1, DYE['BLUE']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['RED'])])
add_shapeless(('item', DESC_TO_ID['dyePowder'], 4, DYE['MAGENTA']),
              [('item', DESC_TO_ID['dyePowder'], 1, DYE['BLUE']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['RED']),
               ('item', DESC_TO_ID['dyePowder'], 1, DYE['RED']), ('item', DESC_TO_ID['dyePowder'], 1, DYE['WHITE'])])
cloth_count += 8
print('ClothDye:', cloth_count)




print('TOTAL recipes:', len(recipes))

def sort_key(o):
    if isinstance(o, dict):
        return {k: sort_key(o[k]) for k in sorted(o)}
    if isinstance(o, list):
        return [sort_key(x) for x in o]
    return o

registry = []
for r in recipes:
    if r['kind'] == 'shaped':
        registry.append({"cells": r['cells'], "h": r['height'], "kind": "shaped",
                         "result": r['result'], "w": r['width']})
    else:
        registry.append({"ingredients": r['ingredients'], "kind": "shapeless", "result": r['result']})

cases = {"registry": registry}
OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
# 紧凑行格式（与其他 golden 一致）：每条 registry 一行，键字典序
out = ["{", '  "registry": [']
for i, row in enumerate(cases["registry"]):
    out.append("    " + json.dumps(sort_key(row), ensure_ascii=False, separators=(",", ": ")) + ("," if i + 1 < len(cases["registry"]) else ""))
out.append("  ]")
out.append("}")
OUT_JSON.write_text(chr(10).join(out) + chr(10), encoding='utf-8')
print('write', OUT_JSON.relative_to(ROOT), len(registry))



# ---------- Rust recipes_table.rs 输出 ----------
def rs_stack(s):
    return "Some((%d, %d, %d))" % (s[1], s[2], s[3])

rs = []
rs.append("// 由 tools/golden/extract_recipes.py 生成，请勿手改（PORT-WORLD-029）。")
rs.append("// 数据来源：Recipes.cpp 直注册 + Tool/Weapon/Ore/Food/Structure/Armor/ClothDye addRecipes。")
rs.append("// 重新生成：python tools/golden/extract_recipes.py")
rs.append("")
rs.append("/// 源 Recipes 注册表（%d 条，按构造顺序）。" % len(recipes))
rs.append("pub static RECIPES: [RecipeData; %d] = [" % len(recipes))
for r in recipes:
    if r["kind"] == "shaped":
        cells_full = list(r["cells"]) + [None] * (9 - len(r["cells"]))
        cells = ", ".join("None" if c is None else "Some((%d, %d, %d))" % (c["id"], c["count"], c["aux"]) for c in cells_full)
        res = r["result"]
        rs.append("    RecipeData {")
        rs.append("        kind: RecipeKind::Shaped,")
        rs.append("        width: %d," % r["width"])
        rs.append("        height: %d," % r["height"])
        rs.append("        cells: [%s]," % cells)
        rs.append("        result: (%d, %d, %d)," % (res["id"], res["count"], res["aux"]))
        rs.append("    },")
    else:
        ing_cells = list(r["ingredients"]) + [None] * (9 - len(r["ingredients"]))
        ings = ", ".join("None" if c is None else "Some((%d, %d, %d))" % (c["id"], c["count"], c["aux"]) for c in ing_cells)
        res = r["result"]
        rs.append("    RecipeData {")
        rs.append("        kind: RecipeKind::Shapeless,")
        rs.append("        width: 0,")
        rs.append("        height: 0,")
        rs.append("        cells: [%s]," % ings)
        rs.append("        result: (%d, %d, %d)," % (res["id"], res["count"], res["aux"]))
        rs.append("    },")
rs.append("];")
rs.append("")
rs.append("/// 生成表的条目（kind + cells + result；Shaped 用前 width*height 格，Shapeless 用非空 cells）。")
rs.append("#[derive(Debug, Clone, Copy, PartialEq)]")
rs.append("pub enum RecipeKind {")
rs.append("    Shaped,")
rs.append("    Shapeless,")
rs.append("}")
rs.append("")
rs.append("#[derive(Debug, Clone, Copy, PartialEq)]")
rs.append("pub struct RecipeData {")
rs.append("    pub kind: RecipeKind,")
rs.append("    pub width: i32,")
rs.append("    pub height: i32,")
rs.append("    pub cells: [Option<(i32, i32, i32)>; 9],")
rs.append("    pub result: (i32, i32, i32),")
rs.append("}")
OUT_RS.write_text(chr(10).join(rs) + chr(10), encoding="utf-8")