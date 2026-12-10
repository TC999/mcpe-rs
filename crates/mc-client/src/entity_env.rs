//! 实体液体判定（源 world/entity/Entity.cpp 的 isInWater/isUnderLiquid）。
//! 对应 PORT-CLIENT-064：水中/液体内判定。

pub struct EntityEnv {
    /// 源 checkAndHandleWater（水中）。
    pub in_water: bool,
    /// 源 containsMaterial(bb, material)（指定材质中）。
    pub contains_material: bool,
}

impl EntityEnv {
    pub fn is_in_water(&self) -> bool {
        self.in_water
    }
    pub fn is_under_liquid(&self) -> bool {
        self.contains_material
    }
}
