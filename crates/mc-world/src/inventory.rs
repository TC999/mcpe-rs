//! Inventory 玩家背包（PORT-WORLD-028）。
//!
//! 源 `world/entity/player/Inventory.h/.cpp`：36+9 槽布局、selected 选择槽、
//! getAttackDamage/canDestroy/getDestroySpeed 汇总、setupDefault（WIN32 分支）。
//! Player 交互（doDrop/stillValid）留 Player 卡。

use crate::filling_container::{container_type, FillingContainer};
use crate::item_instance::ItemInstance;

/// 源 `Inventory::MAX_SELECTION_SIZE`（Inventory.h:20）。
pub const MAX_SELECTION_SIZE: usize = 9;
/// 源 `Inventory::POP_TIME_DURATION`（Inventory.h:21）。
pub const POP_TIME_DURATION: i32 = 5;
/// 源 `INVENTORY_SIZE_DEMO`（Inventory.h:19）。
pub const INVENTORY_SIZE_DEMO: usize = 27;

/// setupDefault 的物品清单项（WIN32 非演示分支；源 Inventory.cpp:123-269 的 addItem 序列）。
#[derive(Debug, Clone, Copy)]
pub struct DefaultEntry {
    pub id: i32,
    pub count: i32,
    pub aux: i32,
    /// Sel[i]=addItem(...) 的选择槽映射（None = 不映射，源缺省 Sel[i]=0）。
    pub sel: Option<usize>,
}

/// 源 `Inventory`（组合 FillingContainer）。
#[derive(Debug, Clone)]
pub struct Inventory {
    pub base: FillingContainer,
    pub selected: i32,
    /// 源 `player->hasFakeInventory`（Player 卡接入前的字段占位）。
    pub fake_inventory: bool,
}

/// WIN32 非演示创造分支清单（源 Inventory.cpp:123-254 的顺序）。
static CREATIVE_WIN32: [DefaultEntry; 63] = [
    e(264, 1, 0, None), // stoneBrick -> TileItem id=4
    e(98, 1, 0, None),  // stoneBrickSmooth
    e(98, 1, 1, None),
    e(98, 1, 2, None),
    e(48, 1, 0, None),    // mossStone
    e(5, 1, 0, Some(5)),  // wood Sel[5]
    e(45, 1, 0, Some(2)), // redBrick Sel[2]
    e(1, 1, 0, Some(0)),  // rock Sel[0]
    e(3, 1, 0, Some(4)),  // dirt Sel[4]
    e(2, 1, 0, None),     // grass
    e(82, 1, 0, None),    // clay
    e(24, 1, 0, None),    // sandStone aux 0
    e(24, 1, 1, None),
    e(24, 1, 2, None),
    e(12, 1, 0, None),    // sand
    e(13, 1, 0, None),    // gravel
    e(17, 1, 0, Some(7)), // treeTrunk aux 0 Sel[7]
    e(17, 1, 1, None),
    e(17, 1, 2, None),
    e(112, 1, 0, None),    // netherBrick
    e(87, 1, 0, None),     // netherrack
    e(67, 1, 0, None),     // stairs_stone
    e(53, 1, 0, None),     // stairs_wood
    e(108, 1, 0, Some(6)), // stairs_brick Sel[6]
    e(128, 1, 0, None),    // stairs_sandStone
    e(109, 1, 0, None),    // stairs_stoneBrickSmooth
    e(114, 1, 0, None),    // stairs_netherBricks
    e(156, 1, 0, None),    // stairs_quartz
    e(44, 1, 0, None),     // stoneSlabHalf STONE_SLAB
    e(44, 1, 1, None),     // COBBLESTONE_SLAB
    e(44, 1, 2, None),     // WOOD_SLAB
    e(44, 1, 3, None),     // BRICK_SLAB
    e(44, 1, 4, None),     // SAND_SLAB
    e(44, 1, 5, None),     // SMOOTHBRICK_SLAB
    e(155, 1, 0, None),    // quartzBlock TYPE_DEFAULT
    e(155, 1, 1, None),    // TYPE_LINES
    e(155, 1, 2, None),    // TYPE_CHISELED
    e(16, 1, 0, None),     // coalOre
    e(15, 1, 0, None),     // ironOre
    e(14, 1, 0, None),     // goldOre
    e(56, 1, 0, None),     // emeraldOre
    e(21, 1, 0, None),     // lapisOre
    e(73, 1, 0, None),     // redStoneOre
    e(41, 1, 0, None),     // goldBlock
    e(42, 1, 0, None),     // ironBlock
    e(57, 1, 0, None),     // emeraldBlock
    e(22, 1, 0, None),     // lapisBlock
    e(49, 1, 0, None),     // obsidian
    e(80, 1, 0, None),     // snow
    e(20, 1, 0, None),     // glass
    e(89, 1, 0, None),     // lightGem
    e(247, 1, 0, None),    // netherReactor
    e(35, 1, 0, None),     // cloth aux 0
    e(35, 1, 7, None),
    e(35, 1, 6, None),
    e(35, 1, 5, None),
    e(35, 1, 4, None),
    e(35, 1, 3, None),
    e(35, 1, 2, None),
    e(35, 1, 1, None),
    e(65, 1, 0, None),    // ladder
    e(50, 1, 0, Some(3)), // torch Sel[3]
    e(102, 1, 0, None),   // thinGlass
];

/// WIN32 生存分支清单（源 Inventory.cpp:256-269，仅 WIN32 编译）。
static SURVIVAL_WIN32: [DefaultEntry; 10] = [
    e(265, 64, 0, None), // ironIngot 64
    e(265, 34, 0, None), // ironIngot 34
    e(245, 1, 0, None),  // stonecutterBench
    e(58, 1, 0, None),   // workBench
    e(61, 1, 0, None),   // furnace
    e(5, 54, 0, None),   // wood 54
    e(280, 14, 0, None), // stick 14
    e(263, 31, 0, None), // coal 31
    e(12, 6, 0, None),   // sand 6
    e(351, 23, 5, None), // dye_powder 23 PURPLE
];

const fn e(id: i32, count: i32, aux: i32, sel: Option<usize>) -> DefaultEntry {
    DefaultEntry {
        id,
        count,
        aux,
        sel,
    }
}

impl Inventory {
    /// 源构造（:11-21）：super(36+9, 9, INVENTORY, creative) + setupDefault + compress(0)。
    pub fn new(is_creative: bool) -> Self {
        let mut inv = Inventory {
            base: FillingContainer::new(
                36 + MAX_SELECTION_SIZE as i32,
                MAX_SELECTION_SIZE as i32,
                container_type::INVENTORY,
                is_creative,
            ),
            selected: 0,
            fake_inventory: false,
        };
        inv.setup_default();
        inv.base.compress_linked_slot_list(0);
        inv
    }

    /// 源 `getSelected()`（:26-28）。
    pub fn get_selected(&self) -> Option<ItemInstance> {
        self.base.get_linked(self.selected)
    }

    /// 源 `selectSlot(slot)`（:30-33）。
    pub fn select_slot(&mut self, slot: i32) {
        if slot < MAX_SELECTION_SIZE as i32 && slot >= 0 {
            self.selected = slot;
        }
    }

    /// 源静态 `getSelectionSize()`（Inventory.h:33）。
    pub fn selection_size() -> i32 {
        MAX_SELECTION_SIZE as i32
    }

    /// 源 `moveToSelectedSlot(inv, propagate)`（:35-37 转发）。
    pub fn move_to_selected_slot(&mut self, inventory_slot: i32, propagate: bool) -> bool {
        self.base
            .link_slot(self.selected, inventory_slot, propagate)
    }

    /// 源 `moveToSelectionSlot(sel, inv, propagate)`（:35）。
    pub fn move_to_selection_slot(
        &mut self,
        selection_slot: i32,
        inventory_slot: i32,
        propagate: bool,
    ) -> bool {
        self.base
            .link_slot(selection_slot, inventory_slot, propagate)
    }

    /// 源 `moveToEmptySelectionSlot(inv)`（:329-331）。
    pub fn move_to_empty_selection_slot(&mut self, inventory_slot: i32) -> bool {
        self.base.link_empty_slot(inventory_slot)
    }

    /// 源 `getAttackDamage(entity)`（:300-305）。
    pub fn attack_damage(&self) -> i32 {
        if let Some(item) = self.get_selected() {
            return item.attack_damage();
        }
        1
    }

    /// 源 `canDestroy(tile)`（:307-314）。
    pub fn can_destroy(&self, tile_id: u8) -> bool {
        let always = crate::tile_table::tile(tile_id)
            .map(|t| t.material.always_destroyable)
            .unwrap_or(false);
        if always {
            return true;
        }
        if let Some(item) = self.get_selected() {
            return item.can_destroy_special(tile_id);
        }
        false
    }

    /// 源 `getDestroySpeed(tile)`（:316-323）：id>=256 才查表。
    pub fn destroy_speed(&self, tile_id: u8) -> f32 {
        if let Some(item) = self.get_selected() {
            if item.id >= 256 {
                return crate::item_table::item(item.id)
                    .map(|d| d.get_destroy_speed(tile_id))
                    .unwrap_or(1.0);
            }
        }
        1.0
    }

    /// 源 `add(item)`（:344-349）。
    pub fn add(&mut self, item: &mut ItemInstance) -> bool {
        if self.base.is_creative || self.fake_inventory {
            return true;
        }
        self.base.add(item)
    }

    /// 源 `removeItem(samePtr)`（:351-359）：值全等替代指针身份（差异登记）。
    pub fn remove_instance(&mut self, same: &ItemInstance) -> bool {
        for i in MAX_SELECTION_SIZE..self.base.items.len() {
            if let Some(it) = &self.base.items[i] {
                if it.matches(same) {
                    self.base.clear_slot(i as i32);
                    return true;
                }
            }
        }
        false
    }

    /// 源 `setupDefault()`（:43-292，WIN32 分支）。
    /// 顺序：addItem 塞满 [0..) → 前 9 槽清空 → isCreative 全部 count=5 → linkedSlots=Sel。
    pub fn setup_default(&mut self) {
        let entries: &[DefaultEntry] = if self.base.is_creative {
            &CREATIVE_WIN32
        } else {
            &SURVIVAL_WIN32
        };
        let mut sel = [0i32; MAX_SELECTION_SIZE];
        for entry in entries {
            let slot = self
                .base
                .add_item(ItemInstance::new(entry.id, entry.count, entry.aux));
            if let Some(s) = entry.sel {
                sel[s] = slot;
            }
        }
        // 后处理 1：前 9 槽（选择区）强制清空
        for i in 0..MAX_SELECTION_SIZE {
            self.base.items[i] = None;
        }
        // 后处理 2：isCreative 全部 count=5
        if self.base.is_creative {
            for item in self.base.items.iter_mut().flatten() {
                item.count = 5;
            }
        }
        // 后处理 3：linkedSlots[i] = Sel[i]
        self.base.linked_slots[..MAX_SELECTION_SIZE].copy_from_slice(&sel);
    }

    /// 源 `clearInventoryWithDefault()`（:294-298）。
    pub fn clear_inventory_with_default(&mut self) {
        self.base.clear_inventory();
        self.setup_default();
    }
}
