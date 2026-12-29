#!/usr/bin/env python3
# 从 Item.cpp / Tile.cpp 提取物品注册表，生成 Rust 源文件与 golden JSON（PORT-WORLD-025）。
# 同源模式（与 extract_tiles.py 相同）：同一份提取结果驱动两边，避免转录分歧。
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ITEM_CPP = ROOT / 'cpp/handheld/src/world/item/Item.cpp'
TILE_CPP = ROOT / 'cpp/handheld/src/world/level/tile/Tile.cpp'
OUT_RS = ROOT / 'crates/mc-world/src/item_table.rs'
OUT_JSON = ROOT / 'tests/golden/item/cases.json'


def strip_comment(s):
    return re.sub(r'/\*.*?\*/', '', s)


def load_segments(text, start_marker, end_marker):
    lines = text.split("\n")
    si = next(i for i, l in enumerate(lines) if start_marker in l)
    ei = next(i for i in range(si + 1, len(lines)) if end_marker in lines[i])
    segs, cur, cur_start = [], [], None
    for i in range(si, ei):
        code = strip_comment(lines[i]).split('//')[0]
        if not code.strip():
            continue
        if cur_start is None:
            cur_start = i + 1
        cur.append(code.strip())
        if ';' in code:
            segs.append((cur_start, ' '.join(cur)))
            cur, cur_start = [], None
    return segs


TILE_NAME_ID = {}
for ln, seg in load_segments(TILE_CPP.read_text(encoding='utf-8'), 'void Tile::initTiles()', '/*static*/'):
    m = re.search(r'(\w+)\s*=', seg)
    if not m:
        continue
    m2 = re.search(r'new\s+[\w:]+\((\d+)', seg[m.end():])
    if m2:
        TILE_NAME_ID[m.group(1)] = int(m2.group(1))
TILE_ANCHORS = {'rock': 1, 'grass': 2, 'dirt': 3, 'wood': 5, 'sapling': 6, 'treeTrunk': 17, 'leaves': 18,
    'sandStone': 24, 'cloth': 35, 'stoneSlab': 43, 'stoneSlabHalf': 44, 'chest': 54,
    'stoneBrickSmooth': 98, 'quartzBlock': 155, 'crops': 59, 'farmland': 60, 'melonStem': 105,
    'reeds': 83, 'web': 30, 'obsidian': 49, 'topSnow': 78, 'snow': 80, 'ice': 79,
    'goldOre': 14, 'ironOre': 15, 'coalOre': 16, 'lapisOre': 21, 'redStoneOre': 73,
    'emeraldOre': 56, 'emeraldBlock': 57, 'ironBlock': 42, 'goldBlock': 41, 'lapisBlock': 22,
    'mossStone': 48, 'stoneBrick': 4, 'bookshelf': 47, 'grass_carried': 253, 'leaves_carried': 254}
for k, v in TILE_ANCHORS.items():
    assert TILE_NAME_ID.get(k) == v, 'tile 锚点失败: %s=%r 期望 %r' % (k, TILE_NAME_ID.get(k), v)

CAT_MAP = {"Structures": 1, "Tools": 2, "FoodArmor": 4, "Decorations": 8, "Mechanisms": 16}
TILE_CATEGORY = {i: -1 for i in TILE_NAME_ID.values()}
for ln, seg in load_segments(TILE_CPP.read_text(encoding='utf-8'), 'void Tile::initTiles()', '/*static*/'):
    m = re.search(r'(\w+)\s*=', seg)
    c = re.search(r'setCategory\(ItemCategory::(\w+)\)', seg)
    if m and m.group(1) in TILE_NAME_ID and c:
        TILE_CATEGORY[TILE_NAME_ID[m.group(1)]] = CAT_MAP[c.group(1)]
assert TILE_CATEGORY[1] == 1 and TILE_CATEGORY[50] == 2 and TILE_CATEGORY[54] == 1 and TILE_CATEGORY[39] == 8
assert TILE_CATEGORY[87] == -1 and TILE_CATEGORY[95] == -1 and TILE_CATEGORY[253] == -1 and TILE_CATEGORY[255] == -1

tile_text = TILE_CPP.read_text(encoding='utf-8')
SPECIAL_TILE_ITEMS = []
for m in re.finditer(r'Item::items\[(\w+)->id\] = \(new (\w+)\((\w+)->id - 256(?:,\s*(\w+))?\)\)'
                     r'(?:->setCategory\(ItemCategory::(\w+)\))?->setDescriptionId\("(\w+)"\)', tile_text):
    var, cls, pvar, parg, cat, desc = m.groups()
    tid = TILE_NAME_ID[var]
    parent = tid if parg is None else TILE_NAME_ID[parg]
    assert tid < 256 and TILE_NAME_ID[pvar] == tid
    SPECIAL_TILE_ITEMS.append({
        'id': tid, 'kind': cls, 'parent': parent,
        'category': CAT_MAP[cat] if cat else -1,
        'desc': desc, 'src_line': tile_text[:m.start()].count('\n') + 1,
    })
assert len(SPECIAL_TILE_ITEMS) == 8, '特殊 TileItem 数量 %d' % len(SPECIAL_TILE_ITEMS)
assert {s['id'] for s in SPECIAL_TILE_ITEMS} == {35, 17, 98, 44, 6, 18, 24, 155}

TIERS = {'WOOD': (0, 59, 2.0, 0), 'STONE': (1, 131, 4.0, 1), 'IRON': (2, 250, 6.0, 2),
         'EMERALD': (3, 1561, 8.0, 3), 'GOLD': (0, 32, 12.0, 0)}


def extract_digger(path):
    ids = []
    text = strip_comment(path.read_text(encoding='utf-8'))
    for m in re.finditer(r'push_back\(\(?\(?(?:Tile\*)?\)?Tile::(\w+)\)', text):
        name = m.group(1)
        if name in TILE_NAME_ID:
            ids.append(TILE_NAME_ID[name])
    return ids

PICKAXE_TILES = extract_digger(ROOT / 'cpp/handheld/src/world/item/PickaxeItem.cpp')
SHOVEL_TILES = extract_digger(ROOT / 'cpp/handheld/src/world/item/ShovelItem.cpp')
HATCHET_TILES = extract_digger(ROOT / 'cpp/handheld/src/world/item/HatchetItem.cpp')
assert PICKAXE_TILES == [4, 43, 44, 1, 24, 48, 15, 42, 16, 41, 14, 56, 57, 79, 21, 22, 73, 74], PICKAXE_TILES
assert SHOVEL_TILES == [2, 3, 12, 13, 78, 80, 82, 60], SHOVEL_TILES
assert HATCHET_TILES == [5, 47, 17, 54, 43, 44], HATCHET_TILES

DIGGER_BASE = {'Shovel': 1, 'Pickaxe': 2, 'Hatchet': 3}

MAT_OF_TILE = {}
tt = (ROOT / 'crates/mc-world/src/tile_table.rs').read_text(encoding='utf-8')
for m in re.finditer(r'\((\d+),\s*materials::(\w+),', tt):
    MAT_OF_TILE[int(m.group(1))] = m.group(2)
assert MAT_OF_TILE[1] == "STONE" and MAT_OF_TILE[30] == "WEB"
MATERIAL_PAIRS = '("1", "stone"), ("2", "dirt"), ("3", "dirt"), ("4", "stone"), ("5", "wood"), ("6", "plant"), ("7", "stone"), ("8", "water"), ("9", "water"), ("10", "lava"), ("11", "lava"), ("12", "sand"), ("13", "sand"), ("14", "stone"), ("15", "stone"), ("16", "stone"), ("17", "wood"), ("18", "leaves"), ("20", "glass"), ("21", "stone"), ("22", "stone"), ("24", "stone"), ("26", "cloth"), ("30", "web"), ("31", "replaceable_plant"), ("35", "cloth"), ("37", "plant"), ("38", "plant"), ("39", "plant"), ("40", "plant"), ("41", "metal"), ("42", "metal"), ("43", "stone"), ("44", "stone"), ("45", "stone"), ("46", "explosive"), ("47", "wood"), ("48", "stone"), ("49", "stone"), ("50", "decoration"), ("51", "fire"), ("53", "wood"), ("54", "wood"), ("56", "stone"), ("57", "metal"), ("58", "wood"), ("59", "plant"), ("60", "dirt"), ("61", "stone"), ("62", "stone"), ("63", "wood"), ("64", "wood"), ("65", "decoration"), ("67", "stone"), ("68", "wood"), ("71", "metal"), ("73", "stone"), ("74", "stone"), ("78", "top_snow"), ("79", "ice"), ("80", "snow"), ("81", "cactus"), ("82", "clay"), ("83", "plant"), ("85", "wood"), ("87", "stone"), ("89", "glass"), ("95", "stone"), ("96", "wood"), ("98", "stone"), ("102", "glass"), ("103", "vegetable"), ("105", "plant"), ("107", "wood"), ("108", "stone"), ("109", "stone"), ("112", "stone"), ("114", "stone"), ("128", "stone"), ("155", "stone"), ("156", "stone"), ("245", "stone"), ("246", "stone"), ("247", "metal"), ("248", "dirt"), ("249", "dirt"), ("253", "dirt"), ("254", "leaves"), ("255", "dirt")'


def parse_args(raw):
    raw = strip_comment(raw).replace(' ', '')
    return [p for p in raw.split(",") if p]

KIND_RS = {'Item': 'Base', 'ShovelItem': 'Shovel', 'PickaxeItem': 'Pickaxe', 'HatchetItem': 'Hatchet',
           'BowItem': 'Bow',
           'WeaponItem': 'Weapon', 'HoeItem': 'Hoe', 'ShearsItem': 'Shears', 'FoodItem': 'Food',
           'BowlFoodItem': 'BowlFood', 'ArmorItem': 'Armor', 'SeedItem': 'Seed',
           'TilePlanterItem': 'TilePlanter', 'DoorItem': 'Door', 'FlintAndSteelItem': 'FlintAndSteel',
           'SignItem': 'Sign', 'SnowballItem': 'Snowball', 'EggItem': 'Egg', 'CameraItem': 'Camera',
           'HangingEntityItem': 'HangingEntity', 'DyePowderItem': 'DyePowder', 'CoalItem': 'Coal',
           'BedItem': 'Bed'}

items = []
text = ITEM_CPP.read_text(encoding='utf-8')
for ln, seg in load_segments(text, 'void Item::initItems()', '/*static*/'):
    m = re.match(r'Item::(\w+)\s*=\s*.*?new\s+(\w+)\((.*?)\)', seg)
    if not m:
        continue
    var, cls, argraw = m.groups()
    args = parse_args(argraw)
    first = int(args[0])
    kind = KIND_RS[cls]
    it = {'var': var, 'id': 256 + first, 'kind': kind, 'src_line': ln, 'desc': None,
          'stacked_by_data': False, 'hand_equipped': False, 'params': {}}

    def tier_of(s):
        t = re.match(r'Tier::(\w+)', s)
        assert t, '未识别 Tier: ' + s
        return t.group(1)

    def tile_ref(s):
        name = s.replace('Tile::', '').replace('->id', '')
        return TILE_NAME_ID[name]

    if kind in ('Shovel', 'Pickaxe', 'Hatchet', 'Weapon'):
        it['params']['tier'] = tier_of(args[1])
        it['params']['attack_base'] = 4 if kind == 'Weapon' else DIGGER_BASE[kind]
    elif kind == 'Hoe':
        it['params']['tier'] = tier_of(args[1])
    elif kind == 'Food':
        it['params'] = {'nutrition': int(args[1]), 'is_meat': args[2] == 'true'}
    elif kind == 'BowlFood':
        it['params'] = {'nutrition': int(args[1]), 'is_meat': False}
    elif kind == 'Armor':
        mat = re.match(r'ArmorItem::(\w+)', args[1]).group(1)
        slot_raw = args[3].replace('ArmorItem::SLOT_', '')
        slot = int(slot_raw) if slot_raw.isdigit() else {'HEAD': 0, 'TORSO': 1, 'LEGS': 2, 'FEET': 3}[slot_raw]
        it['params'] = {'material': mat, 'slot': slot, 'model_index': int(args[2])}
    elif kind == 'Seed':
        it['params'] = {'result_id': tile_ref(args[1]), 'target_land': tile_ref(args[2])}
    elif kind == 'TilePlanter':
        it['params'] = {'tile_id': tile_ref(args[1])}
    elif kind == 'Door':
        it['params'] = {'wood': 'wood' in args[1]}
    elif kind == 'HangingEntity':
        it['params'] = {'entity_type': 83}  # EntityTypes::IdPainting

    icon = re.search(r'->setIcon\((\d+),\s*(\d+)\)', seg)
    if icon:
        it['icon'] = int(icon.group(1)) + int(icon.group(2)) * 16
    if '->handEquipped()' in seg:
        it['hand_equipped'] = True
    ms = re.search(r'->setMaxStackSize\((\d+)\)', seg)
    if ms:
        it['max_stack'] = int(ms.group(1))
    d = re.search(r'->setDescriptionId\("(\w+)"\)', seg)
    if d:
        it['desc'] = d.group(1)
    c = re.search(r'->setCategory\(ItemCategory::(\w+)\)', seg)
    if c:
        it['category'] = CAT_MAP[c.group(1)]
    else:
        it['category'] = -1
    items.append(it)

by_id = {i["id"]: i for i in items}
assert len(items) == 95, 'initItems 注册数 %d != 95' % len(items)
ids = {i['id'] for i in items}
expect_ids = {256 + x for x in list(range(0, 66)) + [67, 68, 74, 76, 78] + list(range(80, 86))
              + [88, 89, 91, 92, 95, 96, 97, 99, 103, 104] + list(range(106, 111)) + [149, 150, 200]}
assert ids == expect_ids, sorted(ids ^ expect_ids)
assert by_id[261]['kind'] == 'Bow'  # bow=5
assert by_id[260]['kind'] == 'Food' and by_id[260]['params'] == {'nutrition': 4, 'is_meat': False}
assert by_id[267]['kind'] == 'Weapon' and by_id[267]['params']['tier'] == 'IRON'
assert by_id[256]['kind'] == 'Shovel' and by_id[256]['params']['tier'] == 'IRON'
assert by_id[320]['kind'] == 'Food' and by_id[320]['params']['is_meat']
assert by_id[298]['kind'] == 'Armor' and by_id[298]['params']['material'] == 'CLOTH'
assert by_id[305]['params']['slot'] == 3
assert by_id[295]['params'] == {'result_id': 59, 'target_land': 60}
assert by_id[456]['kind'] == 'Camera'
assert by_id[291]['kind'] == 'Hoe' and by_id[291]['params']['tier'] == 'STONE'
assert by_id[258]['kind'] == 'Hatchet' and by_id[258]['params']['tier'] == 'IRON'
assert by_id[259]['kind'] == 'FlintAndSteel' and by_id[260]['kind'] == 'Food'
assert by_id[355]['kind'] == 'Bed'
assert by_id[359]['kind'] == 'Shears' and by_id[351]['kind'] == 'DyePowder'

ARMOR_MATERIALS = {'CLOTH': 5, 'CHAIN': 15, 'IRON': 15, 'GOLD': 7, 'DIAMOND': 33}
ARMOR_PROT = {'CLOTH': [1, 3, 2, 1], 'CHAIN': [2, 5, 4, 1], 'IRON': [2, 6, 5, 2],
              'GOLD': [2, 5, 3, 1], 'DIAMOND': [3, 8, 6, 3]}
HEALTH_PER_SLOT = [11, 16, 15, 13]


def compose(it):
    k = it['kind']
    p = it['params']
    d = {'id': it['id'], 'kind': k, 'icon': it.get('icon', -1), 'category': it['category'],
         'max_stack': 64, 'max_damage': 32, 'stacked_by_data': False, 'hand_equipped': it['hand_equipped'],
         'desc': ('item.' + it['desc']) if it['desc'] else '', 'params': p, 'src_line': it['src_line'],
         'special': False}
    if k in ('Shovel', 'Pickaxe', 'Hatchet', 'Weapon'):
        d['max_stack'] = 1
        d['max_damage'] = TIERS[p['tier']][1]
        d['hand_equipped'] = True
    elif k == 'Hoe':
        d['max_stack'] = 1
        d['max_damage'] = TIERS[p['tier']][1]
        d['hand_equipped'] = True
    elif k == 'Shears':
        d['max_stack'] = 1
        d['max_damage'] = 238
    elif k == 'BowlFood':
        d['max_stack'] = 1
    elif k == 'Armor':
        d['max_stack'] = 1
        d['max_damage'] = HEALTH_PER_SLOT[p['slot']] * ARMOR_MATERIALS[p['material']]
        d['params']['defense'] = ARMOR_PROT[p['material']][p['slot']]
    elif k == 'FlintAndSteel':
        d['max_stack'] = 1
        d['max_damage'] = 64
    elif k == 'Door':
        d['max_stack'] = 1
        d['max_damage'] = 64
    elif k == 'Sign':
        d['max_stack'] = 16
    elif k in ('Snowball', 'Egg'):
        d['max_stack'] = 16
    elif k == 'Bed':
        d['max_stack'] = 1
    elif k in ('Coal', 'DyePowder'):
        d['max_damage'] = 0
        d['stacked_by_data'] = True
    return d

defs = [compose(i) for i in items]

SPECIAL_KIND_RS = {'ClothTileItem': 'ClothTile', 'AuxDataTileItem': 'AuxTile',
                   'StoneSlabTileItem': 'SlabTile', 'SaplingTileItem': 'SaplingTile',
                   'LeafTileItem': 'LeafTile'}
for s in SPECIAL_TILE_ITEMS:
    defs.append({'id': s['id'], 'kind': SPECIAL_KIND_RS[s['kind']], 'icon': -1, 'category': s['category'],
                 'max_stack': 64, 'max_damage': 0, 'stacked_by_data': True, 'hand_equipped': False,
                 'desc': 'item.' + s['desc'], 'params': {'parent': s['parent']}, 'src_line': s['src_line'],
                 'special': True})

registered = {d["id"] for d in defs}
default_added = 0
for name, tid in sorted(TILE_NAME_ID.items(), key=lambda kv: kv[1]):
    if tid < 256 and tid not in registered:
        defs.append({'id': tid, 'kind': 'Tile', 'icon': -1, 'category': TILE_CATEGORY[tid],
                     'max_stack': 64, 'max_damage': 32, 'stacked_by_data': False, 'hand_equipped': False,
                     'desc': '', 'params': {'parent': tid}, 'src_line': 289, 'special': False})
        default_added += 1

defs.sort(key=lambda d: d['id'])
print('普通 %d + 特殊 %d + 默认补全 %d = %d' % (len(items), len(SPECIAL_TILE_ITEMS), default_added, len(defs)))


def destroy_speed(kind, tier, tile_id):
    mat = MAT_OF_TILE.get(tile_id)
    speed = TIERS[tier][2] if tier else None
    if kind == 'Shovel':
        return speed if tile_id in SHOVEL_TILES else 1.0
    if kind == 'Pickaxe':
        if mat in ('METAL', 'STONE'):
            return speed
        return speed if tile_id in PICKAXE_TILES else 1.0
    if kind == 'Hatchet':
        if mat == 'WOOD':
            return speed
        return speed if tile_id in HATCHET_TILES else 1.0
    if kind == 'Weapon':
        return 15.0 if tile_id == 30 else 1.5
    if kind == 'Shears':
        if tile_id in (30, 18):
            return 15.0
        if tile_id == 35:
            return 5.0
        return 1.0
    return 1.0


def can_destroy_special(kind, tier, tile_id):
    mat = MAT_OF_TILE.get(tile_id)
    lv = TIERS[tier][0] if tier else None
    if kind == 'Pickaxe':
        if tile_id == 49:
            return lv == 3
        if tile_id in (56, 57):
            return lv >= 2
        if tile_id in (14, 41):
            return lv >= 2
        if tile_id in (15, 42):
            return lv >= 1
        if tile_id in (21, 22):
            return lv >= 1
        if tile_id in (73, 74):
            return lv >= 2
        return mat in ('STONE', 'METAL')
    if kind == 'Shovel':
        return tile_id in (78, 80)
    if kind in ('Weapon', 'Shears'):
        return tile_id == 30
    return False


def attack_damage_of(d):
    k = d['kind']
    p = d['params']
    if k in ('Shovel', 'Pickaxe', 'Hatchet', 'Weapon'):
        return (4 if k == 'Weapon' else p['attack_base']) + TIERS[p['tier']][3]
    return 1

PROBE_TILES = [1, 5, 3, 43, 78, 30, 18, 35, 80, 60, 12, 24, 79]
SPECIAL_PROBES = [49, 56, 57, 14, 15, 21, 22, 73, 74, 30, 78, 80, 4, 2]
beh = []
seen = set()
for d in defs:
    k = d['kind']
    if k not in ('Shovel', 'Pickaxe', 'Hatchet', 'Weapon', 'Hoe', 'Shears'):
        continue
    tier = d['params'].get('tier')
    key = (k, tier, d['id'])
    if key in seen:
        continue
    seen.add(key)
    for tid in PROBE_TILES:
        beh.append({'case': 'destroy_speed', 'item': d['id'], 'tile': tid,
                    'out': destroy_speed(k, tier, tid)})
    if k != 'Hoe':
        for tid in SPECIAL_PROBES:
            beh.append({'case': 'can_destroy_special', 'item': d['id'], 'tile': tid,
                        'out': can_destroy_special(k, tier, tid)})
        beh.append({'case': 'attack_damage', 'item': d['id'], 'tile': 0, 'out': attack_damage_of(d)})
beh.append({'case': 'destroy_speed', 'item': 260, 'tile': 1, 'out': 1.0})
beh.append({'case': 'attack_damage', 'item': 260, 'tile': 0, 'out': 1})
beh.append({'case': 'destroy_speed', 'item': 262, 'tile': 5, 'out': 1.0})
beh.append({'case': 'attack_damage', 'item': 291, 'tile': 0, 'out': 1})
print('behavior 用例: %d' % len(beh))


def rs_kind(d):
    k = d['kind']
    p = d['params']
    if k in ('Shovel', 'Pickaxe', 'Hatchet'):
        return 'ItemKind::%s { tier: &TIER_%s, attack_base: %d }' % (k, p['tier'], p['attack_base'])
    if k == 'Weapon':
        return 'ItemKind::Weapon { tier: &TIER_%s }' % p['tier']
    if k == 'Hoe':
        return 'ItemKind::Hoe { tier: &TIER_%s }' % p['tier']
    if k == 'Food':
        return 'ItemKind::Food { nutrition: %d, is_meat: %s }' % (p['nutrition'], str(p['is_meat']).lower())
    if k == 'BowlFood':
        return 'ItemKind::BowlFood { nutrition: %d }' % p['nutrition']
    if k == 'Armor':
        return ('ItemKind::Armor { material: ArmorMaterial::%s, slot: %d, model_index: %d }'
                % (p['material'], p['slot'], p['model_index']))
    if k == 'Seed':
        return 'ItemKind::Seed { result_id: %d, target_land: %d }' % (p['result_id'], p['target_land'])
    if k == 'TilePlanter':
        return 'ItemKind::TilePlanter { tile_id: %d }' % p['tile_id']
    if k == 'Door':
        return 'ItemKind::Door { wood: %s }' % str(p['wood']).lower()
    if k == 'HangingEntity':
        return 'ItemKind::HangingEntity { entity_type: %d }' % p['entity_type']
    if k == 'Tile':
        return 'ItemKind::Tile { parent: %d }' % p['parent']
    if k == 'AuxTile':
        return 'ItemKind::AuxTile { parent: %d }' % p['parent']
    return 'ItemKind::' + k

lines = []
A = lines.append
A('// 由 tools/golden/extract_items.py 生成，请勿手改（PORT-WORLD-025）。')
A('// 数据来源：cpp/handheld/src/world/item/Item.cpp 的 Item::initItems()（168-288 行）+')
A('//           cpp/handheld/src/world/level/tile/Tile.cpp:279-299 的 TileItem 注册段。')
A('// 重新生成：python tools/golden/extract_items.py')
A('')
A('')
A('/// 源 Item::Tier（Item.cpp:11-15），构造参数 (level, uses, speed, damage)。')
A('#[derive(Debug, Clone, Copy, PartialEq)]')
A('pub struct Tier {')
A('    pub level: i32,')
A('    pub uses: i32,')
A('    pub speed: f32,')
A('    pub damage_bonus: i32,')
A('}')
A('')
A('pub static TIER_WOOD: Tier = Tier { level: 0, uses: 59, speed: 2.0, damage_bonus: 0 };')
A('pub static TIER_STONE: Tier = Tier { level: 1, uses: 131, speed: 4.0, damage_bonus: 1 };')
A('pub static TIER_IRON: Tier = Tier { level: 2, uses: 250, speed: 6.0, damage_bonus: 2 };')
A('pub static TIER_EMERALD: Tier = Tier { level: 3, uses: 1561, speed: 8.0, damage_bonus: 3 };')
A('pub static TIER_GOLD: Tier = Tier { level: 0, uses: 32, speed: 12.0, damage_bonus: 0 };')
A('')
A('/// 源 ArmorItem::ArmorMaterial 单例（ArmorItem.cpp:66-88）。')
A('#[derive(Debug, Clone, Copy, PartialEq, Eq)]')
A('pub enum ArmorMaterial {')
A('    CLOTH,')
A('    CHAIN,')
A('    IRON,')
A('    GOLD,')
A('    DIAMOND,')
A('}')
A('')
A('impl ArmorMaterial {')
A('    /// 源 ArmorMaterial::getHealthForSlot：healthPerSlot[slot] * durabilityMultiplier。')
A('    pub fn health_for_slot(self, slot: usize) -> i32 {')
A('        const HEALTH_PER_SLOT: [i32; 4] = [11, 16, 15, 13];')
A('        const MULT: [i32; 5] = [5, 15, 15, 7, 33];')
A('        HEALTH_PER_SLOT[slot] * MULT[self as usize]')
A('    }')
A('')
A('    /// 源 ArmorMaterial::getDefenseForSlot。')
A('    pub fn defense_for_slot(self, slot: usize) -> i32 {')
A('        const PROT: [[i32; 4]; 5] = [')
A('            [1, 3, 2, 1], // CLOTH')
A('            [2, 5, 4, 1], // CHAIN')
A('            [2, 6, 5, 2], // IRON')
A('            [2, 5, 3, 1], // GOLD')
A('            [3, 8, 6, 3], // DIAMOND')
A('        ];')
A('        PROT[self as usize][slot]')
A('    }')
A('}')
A('')
A('/// 源 ItemCategory（ItemCategory.h:6-10）。')
A('pub mod item_category {')
A('    pub const STRUCTURES: i32 = 1;')
A('    pub const TOOLS: i32 = 2;')
A('    pub const FOOD_ARMOR: i32 = 4;')
A('    pub const DECORATIONS: i32 = 8;')
A('    pub const MECHANISMS: i32 = 16;')
A('}')
A('')
A('/// 物品实现变体（源 Item 子类族；字段为子类构造语义派生）。')
A('#[derive(Debug, Clone, Copy, PartialEq)]')
A('pub enum ItemKind {')
A('    /// 源 Item 基类。')
A('    Base,')
A('    /// 源 ShovelItem（DiggerItem 子类，attack_base=1）。')
A("    Shovel { tier: &'static Tier, attack_base: i32 },")
A('    /// 源 PickaxeItem（DiggerItem 子类，attack_base=2）。')
A("    Pickaxe { tier: &'static Tier, attack_base: i32 },")
A('    /// 源 HatchetItem（DiggerItem 子类，attack_base=3）。')
A("    Hatchet { tier: &'static Tier, attack_base: i32 },")
A('    /// 源 WeaponItem（damage = 4 + tier.damage_bonus）。')
A("    Weapon { tier: &'static Tier },")
A('    /// 源 HoeItem。')
A("    Hoe { tier: &'static Tier },")
A('    /// 源 ShearsItem。')
A('    Shears,')
A('    /// 源 BowItem（Item.cpp:173）。')
A('    Bow,')
A('    /// 源 FoodItem。')
A('    Food { nutrition: i32, is_meat: bool },')
A('    /// 源 BowlFoodItem。')
A('    BowlFood { nutrition: i32 },')
A('    /// 源 ArmorItem。')
A('    Armor { material: ArmorMaterial, slot: usize, model_index: i32 },')
A('    /// 源 SeedItem。')
A('    Seed { result_id: i32, target_land: i32 },')
A('    /// 源 TilePlanterItem。')
A('    TilePlanter { tile_id: i32 },')
A('    /// 源 DoorItem。')
A('    Door { wood: bool },')
A('    /// 源 FlintAndSteelItem。')
A('    FlintAndSteel,')
A('    /// 源 SignItem。')
A('    Sign,')
A('    /// 源 SnowballItem。')
A('    Snowball,')
A('    /// 源 EggItem。')
A('    Egg,')
A('    /// 源 CameraItem。')
A('    Camera,')
A('    /// 源 HangingEntityItem。')
A('    HangingEntity { entity_type: i32 },')
A('    /// 源 DyePowderItem。')
A('    DyePowder,')
A('    /// 源 CoalItem。')
A('    Coal,')
A('    /// 源 BedItem。')
A('    Bed,')
A('    /// 源 TileItem（Tile.cpp:289-299 默认补全）。')
A('    Tile { parent: i32 },')
A('    /// 源 AuxDataTileItem。')
A('    AuxTile { parent: i32 },')
A('    /// 源 ClothTileItem。')
A('    ClothTile,')
A('    /// 源 StoneSlabTileItem。')
A('    SlabTile,')
A('    /// 源 SaplingTileItem。')
A('    SaplingTile,')
A('    /// 源 LeafTileItem。')
A('    LeafTile,')
A('}')
A('')
A('/// 物品定义（源 Item 实例数据的纯数据快照）。')
A('#[derive(Debug, Clone, Copy, PartialEq)]')
A('pub struct ItemDef {')
A('    /// 源 Item::id（完整 id：普通物品 = 256 + 参数；TileItem = tile id）。')
A('    pub id: i32,')
A('    pub kind: ItemKind,')
A('    /// 源 Item::icon。TileItem 依赖 tile 纹理表，记 -1（差异登记）。')
A('    pub icon: i32,')
A('    /// 源 Item::category。')
A('    pub category: i32,')
A('    pub max_stack: i32,')
A('    pub max_damage: i32,')
A('    /// 源 _isStackedByData。')
A('    pub stacked_by_data: bool,')
A('    /// 源 _handEquipped（含子类 isHandEquipped 覆写为 true 的家族）。')
A('    pub hand_equipped: bool,')
A('    /// 源 descriptionId（含 item. 前缀；默认补全 TileItem 为空串）。')
A("    pub desc_id: &'static str,")
A('}')
A('')
A('/// Digger 家族的 tile 布尔表（源 _bTiles[256]），按家族列出 tile id。')
A('pub mod digger_tiles {')
A('    pub const PICKAXE: [u8; %d] = %s;' % (len(PICKAXE_TILES), repr(PICKAXE_TILES)))
A('    pub const SHOVEL: [u8; %d] = %s;' % (len(SHOVEL_TILES), repr(SHOVEL_TILES)))
A('    pub const HATCHET: [u8; %d] = %s;' % (len(HATCHET_TILES), repr(HATCHET_TILES)))
A('}')
A('')
A('/// tile id -> 材质名（源 Material 单例名的字符串锚，等价 C++ 指针身份）。')
A('pub static MATERIAL_NAME_OF_TILE: [(&str, &str); ' + str(len(MAT_OF_TILE)) + '] = [')
A('    ' + MATERIAL_PAIRS)
A('];')
A('')
A('/// 源 tile->material 指针身份的名字化。tile 0（无方块）返回 None。')
A('pub fn tile_material_name(tile_id: u8) -> Option<&' + chr(39) + 'static str> {')
A('    if tile_id == 0 {')
A('        return None;')
A('    }')
A('    MATERIAL_NAME_OF_TILE.iter().find(|(id, _)| id.parse::<u8>() == Ok(tile_id)).map(|(_, n)| *n)')
A('}')
A('')
A('impl ItemDef {')
A('    /// 源 DiggerItem::hasTile。')
A('    fn digger_has_tile(&self, tile_id: u8) -> bool {')
A('        let list: &[u8] = match self.kind {')
A('            ItemKind::Shovel { .. } => &digger_tiles::SHOVEL,')
A('            ItemKind::Pickaxe { .. } => &digger_tiles::PICKAXE,')
A('            ItemKind::Hatchet { .. } => &digger_tiles::HATCHET,')
A('            _ => &[],')
A('        };')
A('        list.contains(&tile_id)')
A('    }')
A('')
A('    /// 源 Item::getDestroySpeed 与 Digger/Pickaxe/Hatchet/Weapon/Shears 覆写。')
A('    /// tile 为 (id, material)；None 表示源中 tile==NULL。')
A('    pub fn get_destroy_speed(&self, tile_id: u8) -> f32 {')
A('        // 源按 tile->material 指针比较；Rust 用材质名比较（值相等不足以区分实例）。')
A('        let mat = tile_material_name(tile_id);')
A('        match self.kind {')
A('            ItemKind::Shovel { tier, .. } => {')
A('                if self.digger_has_tile(tile_id) {')
A('                    return tier.speed;')
A('                }')
A('                1.0')
A('            }')
A('            ItemKind::Pickaxe { tier, .. } => {')
A('                if mat.is_some_and(|m| m == "metal" || m == "stone") {')
A('                    return tier.speed;')
A('                }')
A('                if self.digger_has_tile(tile_id) {')
A('                    return tier.speed;')
A('                }')
A('                1.0')
A('            }')
A('            ItemKind::Hatchet { tier, .. } => {')
A('                if mat.is_some_and(|m| m == "wood") {')
A('                    return tier.speed;')
A('                }')
A('                if self.digger_has_tile(tile_id) {')
A('                    return tier.speed;')
A('                }')
A('                1.0')
A('            }')
A('            ItemKind::Weapon { .. } => if tile_id == 30 { 15.0 } else { 1.5 },')
A('            ItemKind::Shears => match tile_id {')
A('                30 | 18 => 15.0,')
A('                35 => 5.0,')
A('                _ => 1.0,')
A('            },')
A('            _ => 1.0,')
A('        }')
A('    }')
A('')
A('    /// 源 Item::getAttackDamage 与 Digger/Weapon 覆写。')
A('    pub fn attack_damage(&self) -> i32 {')
A('        match self.kind {')
A('            ItemKind::Shovel { tier, attack_base }')
A('            | ItemKind::Pickaxe { tier, attack_base }')
A('            | ItemKind::Hatchet { tier, attack_base } => attack_base + tier.damage_bonus,')
A('            ItemKind::Weapon { tier } => 4 + tier.damage_bonus,')
A('            _ => 1,')
A('        }')
A('    }')
A('')
A('    /// 源 Item::canDestroySpecial 与 Pickaxe/Shovel/Weapon/Shears 覆写。')
A('    pub fn can_destroy_special(&self, tile_id: u8) -> bool {')
A('        let mat = tile_material_name(tile_id);')
A('        match self.kind {')
A('            ItemKind::Pickaxe { tier, .. } => {')
A('                let lv = tier.level;')
A('                match tile_id {')
A('                    49 => lv == 3,')
A('                    56 | 57 => lv >= 2,')
A('                    14 | 41 => lv >= 2,')
A('                    15 | 42 => lv >= 1,')
A('                    21 | 22 => lv >= 1,')
A('                    73 | 74 => lv >= 2,')
A('                    _ => mat.is_some_and(|m| m == "stone" || m == "metal"),')
A('                }')
A('            }')
A('            ItemKind::Shovel { .. } => tile_id == 78 || tile_id == 80,')
A('            ItemKind::Weapon { .. } | ItemKind::Shears => tile_id == 30,')
A('            _ => false,')
A('        }')
A('    }')
A('')
A('    /// 源 Item::canBeDepleted。')
A('    pub fn can_be_depleted(&self) -> bool {')
A('        self.max_damage > 0 && !self.stacked_by_data')
A('    }')
A('}')
A('')
A('/// 源 Item::initItems() 与 Tile.cpp:279-299 的注册表快照（%d 项，按 id 升序）。' % len(defs))
A('pub static ITEMS: [ItemDef; %d] = [' % len(defs))
for d in defs:
    A('    ItemDef {')
    A('        id: %d,' % d['id'])
    A('        kind: %s,' % rs_kind(d))
    A('        icon: %d,' % d['icon'])
    A('        category: %d,' % d['category'])
    A('        max_stack: %d,' % d['max_stack'])
    A('        max_damage: %d,' % d['max_damage'])
    A('        stacked_by_data: %s,' % str(d['stacked_by_data']).lower())
    A('        hand_equipped: %s,' % str(d['hand_equipped']).lower())
    A('        desc_id: "%s",' % d['desc'])
    A('    },')
A('];')
A('')
A('/// 按 id 查找物品定义（源 Item::items[id]）。')
A("pub fn item(id: i32) -> Option<&'static ItemDef> {")
A('    ITEMS.iter().find(|d| d.id == id)')
A('}')

OUT_RS.write_text('\n'.join(lines) + '\n', encoding='utf-8')
print('写入 %s（%d 项）' % (OUT_RS.relative_to(ROOT), len(defs)))


def entry_json(d):
    p = d['params']
    kind_obj = {'kind': d['kind']}
    for key in sorted(p):
        kind_obj[key] = p[key]
    return {'category': d['category'], 'desc': d['desc'], 'handEquipped': d['hand_equipped'],
            'icon': d['icon'], 'id': d['id'], 'kind': kind_obj, 'maxDamage': d['max_damage'],
            'maxStack': d['max_stack'], 'special': d['special'], 'stackedByData': d['stacked_by_data'],
            'srcLine': d['src_line']}


def sort_key(o):
    if isinstance(o, dict):
        return {k: sort_key(o[k]) for k in sorted(o)}
    if isinstance(o, list):
        return [sort_key(x) for x in o]
    return o

# 紧凑行格式（与 tile/cases.json 一致）：每条 entry/behavior 一行，键字典序，便于 Rust 侧无依赖解析。
out_lines = ["{", '  "behavior": [']
for i, b in enumerate(beh):
    out_lines.append("    " + json.dumps(sort_key(b), ensure_ascii=False, separators=(",", ": ")) + ("," if i + 1 < len(beh) else ""))
out_lines.append("  ],")
out_lines.append('  "entries": [')
for i, d in enumerate(defs):
    out_lines.append("    " + json.dumps(sort_key(entry_json(d)), ensure_ascii=False, separators=(",", ": ")) + ("," if i + 1 < len(defs) else ""))
out_lines.append("  ]")
out_lines.append("}")
OUT_JSON.write_text(chr(10).join(out_lines) + chr(10), encoding='utf-8')
print('write %s entries %d behavior %d' % (OUT_JSON.relative_to(ROOT), len(defs), len(beh)))

# ---------------------------------------------------------------- ItemInstance 用例（PORT-WORLD-026）
# 按源语义建模的操作序列：每条 {op:..., args:..., state 期望}。golden 期望值由本参考实现计算。

def ref_hurt(d, count, aux, i):
    """ItemInstance::hurt（ItemInstance.cpp:130-140）+ 家族消耗。"""
    if d['max_damage'] <= 0:
        return count, aux
    aux += i
    if aux > d['max_damage']:
        count -= 1
        if count < 0:
            count = 0
        aux = 0
    return count, aux

def ref_is_damageable(d):
    """ItemInstance::isDamageableItem（ItemInstance.cpp:97-99）：getMaxDamage() > 0。"""
    return d['max_damage'] > 0

def ref_is_stackable_member(d, count, aux):
    """ItemInstance.cpp:88-90。"""
    if not ref_is_damageable(d):
        return d['max_stack'] > 1
    return d['max_stack'] > 1 and not (aux > 0)

def ref_is_stackable_static(a, b):
    """ItemInstance.cpp:92-95（b 为主）。"""
    if a is None or b is None:
        return False
    if a['id'] != b['id']:
        return False
    if not ref_is_stackable_member(b, b['_count'], b['_aux']):
        return False
    if b['stacked_by_data'] and a['_aux'] != b['_aux']:
        return False
    return True

inst_cases = []

def emit_case(cid, ops, final):
    inst_cases.append({'id': cid, 'ops': ops, 'final': final})

# 1) 构造 + isNull（ItemInstance.cpp:6-57）
emit_case('ctor_default', [], {'count': 0, 'aux': 0, 'null': True})
emit_case('ctor_item256', [{'op': 'new', 'id': 260, 'count': 1, 'aux': 0}],
          {'count': 1, 'aux': 0, 'null': False})
emit_case('ctor_all_zero', [{'op': 'new', 'id': 0, 'count': 0, 'aux': 0}],
          {'count': 0, 'aux': 0, 'null': True})
emit_case('ctor_aux_only', [{'op': 'new', 'id': 1, 'count': 0, 'aux': 0}],
          {'count': 0, 'aux': 0, 'null': False})

# 2) hurt 链（各家族）
# sword_iron(267): maxDamage=250；hurt(2) x10 → aux=20；hurt 至超限
ops = [{'op': 'new', 'id': 267, 'count': 2, 'aux': 0}] + [{'op': 'hurt', 'i': 2} for _ in range(10)]
emit_case('hurt_sword_partial', ops, {'count': 2, 'aux': 20, 'null': False})
ops = [{'op': 'new', 'id': 267, 'count': 2, 'aux': 0}] + [{'op': 'hurt', 'i': 2} for _ in range(125)] + [{'op': 'hurt', 'i': 2}]
# aux 累计 252 < 250? 2*125=250，第 126 次 aux=252>250 → count-- → 1, aux=0
emit_case('hurt_sword_break', ops, {'count': 1, 'aux': 0, 'null': False})
# count=1 再断 → count clamp 0
ops = [{'op': 'new', 'id': 267, 'count': 1, 'aux': 0}] + [{'op': 'hurt', 'i': 2} for _ in range(126)]
emit_case('hurt_sword_last_break', ops, {'count': 0, 'aux': 0, 'null': False})  # id 仍在 → (0|0|267)!=0 → 非 null
# apple(260) maxDamage=32：hurt 不受（>32 才销毁）
ops = [{'op': 'new', 'id': 260, 'count': 1, 'aux': 0}, {'op': 'hurt', 'i': 32}]
emit_case('hurt_apple_exact', ops, {'count': 1, 'aux': 32, 'null': False})
ops = [{'op': 'new', 'id': 260, 'count': 1, 'aux': 0}, {'op': 'hurt', 'i': 33}]
emit_case('hurt_apple_over', ops, {'count': 0, 'aux': 0, 'null': False})  # id 仍在 → 非 null
# coal(263) maxDamage=0：hurt 无操作
ops = [{'op': 'new', 'id': 263, 'count': 5, 'aux': 0}, {'op': 'hurt', 'i': 10}]
emit_case('hurt_coal_noop', ops, {'count': 5, 'aux': 0, 'null': False})

# 3) mineBlock 消耗差异（ItemInstance.cpp:146-148 + 子类）
# pickaxe_iron(257) mineBlock → hurt(1)；weapon sword_iron(267) → hurt(2)；shears(359) leaves→hurt(1)
emit_case('mine_pickaxe', [{'op': 'new', 'id': 257, 'count': 1, 'aux': 0}] + [{'op': 'mine_block', 'tile': 1} for _ in range(3)],
          {'count': 1, 'aux': 3, 'null': False})
emit_case('mine_weapon', [{'op': 'new', 'id': 267, 'count': 1, 'aux': 0}] + [{'op': 'mine_block', 'tile': 1} for _ in range(3)],
          {'count': 1, 'aux': 6, 'null': False})
emit_case('mine_shears_leaves', [{'op': 'new', 'id': 359, 'count': 1, 'aux': 0}, {'op': 'mine_block', 'tile': 18}],
          {'count': 1, 'aux': 1, 'null': False})
emit_case('mine_shears_dirt', [{'op': 'new', 'id': 359, 'count': 1, 'aux': 0}, {'op': 'mine_block', 'tile': 3}],
          {'count': 1, 'aux': 0, 'null': False})
emit_case('mine_apple', [{'op': 'new', 'id': 260, 'count': 1, 'aux': 0}, {'op': 'mine_block', 'tile': 1}],
          {'count': 1, 'aux': 0, 'null': False})

# 4) hurtEnemy 消耗（DiggerItem.h:24-27 hurt(2)；WeaponItem.h:37-40 hurt(1)；Shears 无覆写）
emit_case('hurt_enemy_pickaxe', [{'op': 'new', 'id': 257, 'count': 1, 'aux': 0}, {'op': 'hurt_enemy'}],
          {'count': 1, 'aux': 2, 'null': False})
emit_case('hurt_enemy_sword', [{'op': 'new', 'id': 267, 'count': 1, 'aux': 0}, {'op': 'hurt_enemy'}],
          {'count': 1, 'aux': 1, 'null': False})
emit_case('hurt_enemy_shears', [{'op': 'new', 'id': 359, 'count': 1, 'aux': 0}, {'op': 'hurt_enemy'}],
          {'count': 1, 'aux': 0, 'null': False})

# 5) remove（ItemInstance.cpp:63-66）
emit_case('remove_5_of_10', [{'op': 'new', 'id': 256, 'count': 10, 'aux': 3}, {'op': 'remove', 'n': 5}],
          {'count': 5, 'aux': 3, 'null': False, 'removed': {'id': 256, 'count': 5, 'aux': 3}})
emit_case('remove_beyond', [{'op': 'new', 'id': 256, 'count': 3, 'aux': 0}, {'op': 'remove', 'n': 5}],
          {'count': -2, 'aux': 0, 'null': False, 'removed': {'id': 256, 'count': 5, 'aux': 0}})

# 6) 堆叠判定
emit_case('stack_apple64', [{'op': 'new', 'id': 260, 'count': 1, 'aux': 0}],
          {'count': 1, 'aux': 0, 'null': False, 'stackable': True})
emit_case('stack_damaged_sword', [{'op': 'new', 'id': 267, 'count': 1, 'aux': 5}],
          {'count': 1, 'aux': 5, 'null': False, 'stackable': False})
emit_case('stack_sword_fresh', [{'op': 'new', 'id': 267, 'count': 1, 'aux': 0}],
          {'count': 1, 'aux': 0, 'null': False, 'stackable': False})  # maxStack=1
emit_case('stack_damaged_apple', [{'op': 'new', 'id': 260, 'count': 1, 'aux': 40}],
          {'count': 1, 'aux': 40, 'null': False, 'stackable': True})  # apple maxStack=64
emit_case('stack_coal_sbd', [{'op': 'new', 'id': 263, 'count': 1, 'aux': 0}],
          {'count': 1, 'aux': 0, 'null': False, 'stackable': True})

# 7) NBT save/load round-trip（字段三元组；编码字节由 mc-core NBT L0 保障）
emit_case('nbt_roundtrip', [{'op': 'new', 'id': 298, 'count': 3, 'aux': 7}, {'op': 'save'}],
          {'count': 3, 'aux': 7, 'null': False, 'nbt': {'id': 298, 'Count': 3, 'Damage': 7}})
emit_case('nbt_count_byte_wrap', [{'op': 'new', 'id': 256, 'count': 256, 'aux': 0}, {'op': 'save'}],
          {'count': 256, 'aux': 0, 'null': False, 'nbt': {'id': 256, 'Count': 0, 'Damage': 0}})
emit_case('nbt_negative_damage', [{'op': 'new', 'id': 256, 'count': 1, 'aux': -5}, {'op': 'save'}],
          {'count': 1, 'aux': -5, 'null': False, 'nbt': {'id': 256, 'Count': 1, 'Damage': -5}})
emit_case('nbt_load_overflow', [{'op': 'new', 'id': 298, 'count': 1, 'aux': 0}, {'op': 'load', 'id': 298, 'Count': 300, 'Damage': 1}],
          {'count': 44, 'aux': 1, 'null': False})  # 300 & 0xFF = 44

print('instance 用例: %d' % len(inst_cases))

# 输出 tests/golden/item/instance_cases.json（紧凑行格式，键字典序）
out2 = ['{', '  "cases": [']
for i, c in enumerate(inst_cases):
    out2.append('    ' + json.dumps(sort_key(c), ensure_ascii=False, separators=(',', ': ')) + (',' if i + 1 < len(inst_cases) else ''))
out2.append('  ]')
out2.append('}')
p2 = OUT_JSON.parent / 'instance_cases.json'
p2.write_text(chr(10).join(out2) + chr(10), encoding='utf-8')
print('write %s cases %d' % (p2.relative_to(ROOT), len(inst_cases)))
