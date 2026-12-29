#!/usr/bin/env python3
# FillingContainer 容器用例生成（PORT-WORLD-027）：按源语义建模的参考实现 + 操作序列用例。
# 同源模式（extract_items.py 相同）：golden 期望值由本参考实现计算，Rust 侧独立实现后比对。
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT_JSON = ROOT / 'tests/golden/item/container_cases.json'

ITEM_MAX_STACK = {}
ITEM_MAX_DAMAGE = {}
ITEM_SBD = {}
tt = (ROOT / 'crates/mc-world/src/item_table.rs').read_text(encoding='utf-8')
for e in re.split(r'ItemDef \{', tt)[1:]:
    m = re.search(r'id: (\d+)', e)
    ms = re.search(r'max_stack: (-?\d+)', e)
    md = re.search(r'max_damage: (-?\d+)', e)
    sb = re.search(r'stacked_by_data: (true|false)', e)
    if not (m and ms and md and sb):
        continue
    iid = int(m.group(1))
    ITEM_MAX_STACK[iid] = int(ms.group(1))
    ITEM_MAX_DAMAGE[iid] = int(md.group(1))
    ITEM_SBD[iid] = sb.group(1) == 'true'
assert ITEM_MAX_STACK[260] == 64 and ITEM_MAX_STACK[267] == 1, 'anchor: apple 64 / sword 1'

ANY_AUX_EXCLUDED = [35, 44, 24]
def is_any_aux(id):
    if id >= 256:
        return False
    return id not in ANY_AUX_EXCLUDED

def is_null(it):
    return it is None or (it["id"] | it["count"] | it["aux"]) == 0

def mk_container(total, linked, seed):
    items = [None] * total
    for (slot, cnt, iid, aux) in seed:
        items[slot] = {"id": iid, "count": cnt, "aux": aux}
    return {"items": items, "linked": list(range(linked)), "num_linked": linked, "num_total": total}

def get_free(c):
    for i in range(c["num_linked"], c["num_total"]):
        if is_null(c["items"][i]):
            return i
    return -1

def get_slot(c, tile_id, aux=None, non_empty=False):
    for i in range(c["num_linked"], c["num_total"]):
        it = c["items"][i]
        if is_null(it):
            continue
        if it["id"] != tile_id:
            continue
        if aux is not None and it["aux"] != aux:
            continue
        if non_empty and it["count"] <= 0:
            continue
        return i
    return -1

def slot_with_remaining(c, item):
    for i in range(len(c["items"])):
        it = c["items"][i]
        if is_null(it):
            continue
        dms = ITEM_MAX_STACK[it["id"]]
        dmg = ITEM_MAX_DAMAGE[it["id"]]
        if it["id"] != item["id"]:
            continue
        if not (dms > 1 and (dmg <= 0 or it["aux"] <= 0)):
            continue
        if not it["count"] < ITEM_MAX_STACK[it["id"]]:
            continue
        if not it["count"] < 254:
            continue
        if ITEM_SBD[it["id"]] and it["aux"] != item["aux"]:
            continue
        return i
    return -1

def ref_get_linked(c, slot):
    if 0 <= slot < c["num_linked"]:
        i = c["linked"][slot]
        if c["num_linked"] <= i < c["num_total"]:
            return c["items"][i]
    return None

def link_empty(c, inv_slot):
    for i in range(c["num_linked"]):
        if c["linked"][i] == inv_slot:
            return True
    for i in range(c["num_linked"]):
        if ref_get_linked(c, i) is None:
            c["linked"][i] = inv_slot
            return True
    return False

def ref_link_slot(c, sel, inv, propagate):
    if sel < 0 or sel >= c["num_linked"]:
        return False
    if inv < c["num_linked"] or inv >= c["num_total"]:
        return False
    if inv == c["linked"][sel]:
        return False
    if propagate:
        i = 0
        while i < c["num_linked"] - 1:
            if c["linked"][i] == inv:
                break
            i += 1
        while i > sel:
            c["linked"][i] = c["linked"][i - 1]
            i -= 1
    c["linked"][sel] = inv
    return True

def ref_compress(c, slot):
    j = 0
    i = slot
    while True:
        i += 1
        if i >= c["num_linked"]:
            break
        c["linked"][i - j] = c["linked"][i]
        if ref_get_linked(c, i) is None:
            j += 1
    for k in range(i - j, i):
        c["linked"][k] = -1

def ref_add_resource(c, item):
    count = item["count"]
    ms = ITEM_MAX_STACK[item["id"]]
    if ms == 1:
        slot = get_free(c)
        if slot < 0:
            return count
        if is_null(c["items"][slot]):
            c["items"][slot] = {"id": item["id"], "count": item["count"], "aux": item["aux"]}
            link_empty(c, slot)
        return 0
    slot = slot_with_remaining(c, item)
    if slot < 0:
        slot = get_free(c)
    if slot < 0:
        return count
    if is_null(c["items"][slot]):
        c["items"][slot] = {"id": item["id"], "count": 0, "aux": item["aux"]}
    link_empty(c, slot)
    to_add = count
    cur = c["items"][slot]
    if to_add > ITEM_MAX_STACK[cur["id"]] - cur["count"]:
        to_add = ITEM_MAX_STACK[cur["id"]] - cur["count"]
    if to_add > 254 - cur["count"]:
        to_add = 254 - cur["count"]
    if to_add == 0:
        return count
    count -= to_add
    cur["count"] += to_add
    return count

def ref_remove_resource(c, item, exact):
    count = item["count"]
    while count > 0:
        slot = -1
        if not exact and (is_any_aux(item["id"]) or item["aux"] == -1):
            slot = get_slot(c, item["id"], non_empty=True)
        else:
            slot = get_slot(c, item["id"], aux=item["aux"], non_empty=True)
        if slot < 0:
            return count
        it = c["items"][slot]
        to_remove = min(count, it["count"])
        it["count"] -= to_remove
        count -= to_remove
        if it["count"] <= 0:
            c["items"][slot] = None
    return 0

def snap(c):
    return {"items": [None if is_null(it) else dict(it) for it in c["items"]], "linked": list(c["linked"])}

cases = []
def emit(cid, total, linked, seed, kind, op, left=None, extra=None):
    c = mk_container(total, linked, seed)
    if kind == "add_resource":
        left = ref_add_resource(c, op)
    elif kind == "remove_any":
        left = ref_remove_resource(c, op, False)
    elif kind == "remove_exact":
        left = ref_remove_resource(c, op, True)
    elif kind == "link_clear":
        c["linked"][op["sel"]] = op["inv"]
        ref_compress(c, op["after"])
    row = {"case": cid, "final": snap(c), "id": cid, "init": [
        {"aux": a, "count": n, "item": i, "slot": s} for (s, n, i, a) in seed],
        "kind": kind, "numLinked": linked, "numTotal": total, "op": op}
    if left is not None:
        row["left"] = left
    if extra:
        row.update(extra)
    cases.append(row)

# 1 addResource merge into existing stack (cap 64)
emit("add_stack_merge", 9, 0, [(0, 10, 260, 0)], "add_resource", {"aux": 0, "count": 60, "id": 260})
# 2 overflow: 60+10 -> add 4, left 6
emit("add_stack_overflow", 9, 0, [(0, 60, 260, 0)], "add_resource", {"aux": 0, "count": 10, "id": 260})
# 3 maxStack==1 (sword) into empty slot
emit("add_sword_single", 9, 0, [], "add_resource", {"aux": 0, "count": 1, "id": 267})
# 4 container-level 254 clamp
emit("add_254_clamp", 9, 0, [(0, 253, 260, 0)], "add_resource", {"aux": 0, "count": 5, "id": 260})
# 5 removeResource ANY_AUX: dye(351) two slots aux 1/5, request aux=99
emit("remove_any_aux", 9, 0, [(1, 2, 351, 1), (2, 3, 351, 5)], "remove_any", {"aux": 99, "count": 4, "id": 351})
# 6 exact aux miss -> remaining
emit("remove_exact_miss", 9, 0, [(1, 2, 351, 1)], "remove_exact", {"aux": 5, "count": 4, "id": 351})
# 7 ANY_AUX whitelist: cloth(35) id<256 but excluded -> exact match only
emit("remove_cloth_excluded", 9, 0, [(1, 2, 35, 3)], "remove_any", {"aux": 5, "count": 2, "id": 35})
# 8 request aux == -1 (ANY slot)
emit("remove_request_aux_neg1", 9, 0, [(1, 2, 351, 1), (2, 3, 351, 5)], "remove_any", {"aux": -1, "count": 4, "id": 351})
# 9 linked slot link + clear + compress
emit("link_compress", 9, 2, [(3, 1, 260, 0)], "link_clear", {"after": 4, "inv": 3, "sel": 0})
# 10 add onto full 254 stack: to_add=0 -> left = original count
emit("add_full_254", 9, 0, [(0, 254, 260, 0)], "add_resource", {"aux": 0, "count": 5, "id": 260})
# 11 fresh container add 64 apples -> single slot 64
emit("add_fresh_64", 9, 0, [], "add_resource", {"aux": 0, "count": 64, "id": 260})
# 12 cross-slot removal: slots 1(2)/2(3), remove 4 -> slot1 empty, slot2 has 1
emit("remove_cross_slots", 9, 0, [(1, 2, 351, 1), (2, 3, 351, 5)], "remove_any", {"aux": 1, "count": 4, "id": 351})

for c in cases:
    if c["case"] == "link_compress":
        c["linkedAfter"] = c["final"]["linked"]

out = ["{", '  "cases": [']
for i, cc in enumerate(cases):
    s = json.dumps(cc, ensure_ascii=False, separators=(",", ": "), sort_keys=True)
    out.append("    " + s + ("," if i + 1 < len(cases) else ""))
out.append("  ]")
out.append("}")
OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
OUT_JSON.write_text(chr(10).join(out) + chr(10), encoding='utf-8')
print('write %s cases %d' % (OUT_JSON.relative_to(ROOT), len(cases)))
