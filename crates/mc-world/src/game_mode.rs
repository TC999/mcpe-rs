//! GameMode 核心语义（PORT-WORLD-024）。
//!
//! # 范围
//!
//! 复刻 `GameMode.cpp` 的判定核心：`destroyBlock`（`:55-85`）、`useItemOn`（`:87-112`）、
//! `startDestroyBlock`（`:48-52`）。Level 写入/tile 属性经 trait 抽象；
//! setTile 的光照/邻居副作用（`LevelChunk::setTile:79-93`）由调用方提供，登记光照卡依赖。

use crate::entity::mob::player::Abilities;

/// GameMode 所需的 Level 读写抽象（源直接引用 Level/Tile 静态表）。
pub trait GameModeLevel {
    /// 源 `Level::getTile`。
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32;

    /// 源 `Level::getData`。
    fn get_data(&self, x: i32, y: i32, z: i32) -> i32;

    /// 源 `Level::setTile`（含 tileUpdated 传播——光照/邻居由实现方负责）。
    fn set_tile(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool;

    /// 源 `Tile::use`（`GameMode.cpp:98`）。
    fn tile_use(&mut self, tile_id: i32, x: i32, y: i32, z: i32) -> bool;

    /// 源 `Tile::destroy`（`:76`）——掉落物等副作用。
    fn tile_destroy(&mut self, tile_id: i32, x: i32, y: i32, z: i32, data: i32);

    /// 源 `ItemInstance::useOn`（`:105/:110`）——物品在方块上的使用（放置等）。
    /// 消耗语义（count--）由实现方执行；creative 分支由 GameMode 恢复 aux/count。
    #[allow(clippy::too_many_arguments)]
    fn tile_item_use_on(
        &mut self,
        tile_id: i32,
        item: &mut ItemRef,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
        click_x: f32,
        click_y: f32,
        click_z: f32,
    ) -> bool;

    /// 源 `t == Tile::invisible_bedrock->id`（`:97`）。
    fn tile_is_invisible_bedrock(&self, tile_id: i32) -> bool;

    /// 源 `oldTile->material != Material::plant`（`:63`）。
    fn tile_material_is_plant(&self, tile_id: i32) -> bool;

    /// 源 `oldTile != Tile::leaves`（`:62`）。
    fn tile_is_leaves(&self, tile_id: i32) -> bool;
}

/// 物品使用抽象（源 `ItemInstance::useOn`，`:105/:110`）。
pub struct ItemRef {
    pub id: i32,
    pub aux: i32,
    pub count: i32,
}

/// GameMode 状态（源字段 `:20-24` 的 destroyProgress 系列属渲染交互，不在本卡）。
pub struct GameMode {
    /// 源 `isCreativeType`（CreativeMode=1 / SurvivalMode=0）。
    pub creative: bool,
    /// 源 `level->adventureSettings.immutableWorld`（`:61`）。
    pub immutable_world: bool,
}

impl GameMode {
    /// 源 `initAbilities(Abilities&)`（SurvivalMode.cpp:83-88 / CreativeMode.cpp:51-55）。
    ///
    /// - 生存（`!creative`）：flying/mayfly/instabuild/invulnerable 全部 false；
    /// - 创造：mayfly/instabuild/invulnerable = true（`flying` 不触碰，源 :51-55 未赋值）。
    pub fn init_abilities(&self, abilities: &mut Abilities) {
        if self.creative {
            abilities.mayfly = true;
            abilities.instabuild = true;
            abilities.invulnerable = true;
        } else {
            abilities.flying = false;
            abilities.mayfly = false;
            abilities.instabuild = false;
            abilities.invulnerable = false;
        }
    }

    /// 源 `getPickRange`（`:142-144`）。
    pub fn pick_range() -> f32 {
        5.0
    }

    /// 源 `startDestroyBlock`（`:48-52`）：持有弓时不破坏。
    /// `bow_held` 抽象 `carriedItem()->id == Item::bow->id`。
    pub fn start_destroy_block(
        &self,
        level: &mut impl GameModeLevel,
        bow_held: bool,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) -> bool {
        if bow_held {
            return false; // 源 :49-50（无显式 return，直接跳过 destroy）
        }
        self.destroy_block(level, x, y, z, face)
    }

    /// 源 `destroyBlock`（`:55-85`）。
    ///
    /// `old_tile_destroy_hook` 已并入 level.tile_destroy（掉落物语义由实现方处理）。
    /// 网络/声音/粒子/震动不在本卡。
    pub fn destroy_block(
        &self,
        level: &mut impl GameModeLevel,
        x: i32,
        y: i32,
        z: i32,
        _face: i32,
    ) -> bool {
        // 源 :57-59：oldTile 为空（tile 0）→ false
        let old_tile = level.get_tile(x, y, z);
        if old_tile == 0 {
            return false;
        }

        // 源 :61-66：immutableWorld 豁免 leaves/plant
        if self.immutable_world
            && !level.tile_is_leaves(old_tile)
            && !level.tile_material_is_plant(old_tile)
        {
            return false;
        }

        // 源 :70-71：data 先取（setTile 前旧值）
        let data = level.get_data(x, y, z);

        // 源 :71：setTile(0)（含 tileUpdated 传播）
        let changed = level.set_tile(x, y, z, 0);

        if changed {
            // 源 :76：oldTile->destroy（掉落物语义）
            level.tile_destroy(old_tile, x, y, z, data);
            // 源 :77-82：震动/网络不在本卡
        }

        changed
    }

    /// 源 `useItemOn`（`:87-112`）。
    ///
    /// `item_in` 是调用方传入物品；源 :91 用 inventory 重取覆盖——此处由 `item`
    /// 直接表达「选中槽位物品」（None = 空手）。
    /// `tile_item_use_on` 抽象 `ItemInstance::useOn`；creative 分支的 aux/count
    /// 备份/恢复由本函数显式执行（源 :102-108）。
    #[allow(clippy::too_many_arguments)]
    pub fn use_item_on(
        &self,
        level: &mut impl GameModeLevel,
        item_in: Option<&mut ItemRef>,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
        hit: (f32, f32, f32),
    ) -> bool {
        // 源 :88-90：click 相对坐标（useOn 的放置偏移依据）
        let _click_x = hit.0 - x as f32;
        let _click_y = hit.1 - y as f32;
        let _click_z = hit.2 - z as f32;

        // 源 :91：item = inventory->getSelected()（覆盖入参）
        let item = item_in;

        // 源 :96-97：invisible_bedrock 短路
        let t = level.get_tile(x, y, z);
        if level.tile_is_invisible_bedrock(t) {
            return false;
        }

        // 源 :98-99：方块交互优先于物品使用
        if t > 0 && level.tile_use(t, x, y, z) {
            return true;
        }

        // 源 :101：空手且无方块交互 → false
        let item = match item {
            Some(it) => it,
            None => return false,
        };

        if self.creative {
            // 源 :102-108：备份 aux/count → useOn → 恢复（物品不消耗）
            let aux = item.aux;
            let count = item.count;
            let success =
                level.tile_item_use_on(t, item, x, y, z, face, _click_x, _click_y, _click_z);
            item.aux = aux;
            item.count = count;
            success
        } else {
            // 源 :110：生存模式直接使用（消耗）
            level.tile_item_use_on(t, item, x, y, z, face, _click_x, _click_y, _click_z)
        }
    }
}
