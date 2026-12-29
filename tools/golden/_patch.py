from pathlib import Path
p = Path("crates/mc-world/tests/golden_inventory.rs")
t = p.read_text(encoding="utf-8")
t = t.replace("    let mut item = ItemInstance::new(260, 3, 0);\n    assert!(inv.add(&mut item));\n    assert_eq!(item.count, 3);", "    let item = ItemInstance::new(260, 3, 0);\n    assert!(inv.add(&mut item.clone()));\n    assert_eq!(item.count, 3);")
p.write_text(t, encoding="utf-8")
print("mut fixed")