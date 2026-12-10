//! 实体状态判定（源 world/entity/Entity.cpp 与 Mob 的 isAlive/isPlayer）。
//! 对应 PORT-CLIENT-059：存活、玩家、可攻击判定。

pub struct EntityFlags {
    pub removed: bool,
    pub is_player: bool,
}

impl EntityFlags {
    pub fn is_alive(&self) -> bool {
        !self.removed
    }
    pub fn is_player_entity(&self) -> bool {
        self.is_player
    }
}
