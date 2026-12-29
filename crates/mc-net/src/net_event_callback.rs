//! 源 `network/NetEventCallback.h` / `NetEventCallback.cpp`（PORT-NET-008）。
//!
//! 源以 C++ 虚函数重载族表示：`handle(const RakNetGUID&, XPacket*)` 共 48 个（TeleportEntity 被注释）；
//! 每个默认空实现，由 `ClientSideNetworkHandler` / `ServerSideNetworkHandler` 按需覆写。
//! Rust 中重载无法同名，映射为 `handle_<snake(packet_class)>`；`source` 用 `RakNetGUID.g` 的 `u64`。
//!
//! `NetEventCallback.cpp` 的公共实现：
//! - `findPlayer(Level*, int entityId)`：`level->getEntity(entityId)`，是玩家才返回（否则 LOGE）；
//! - `findPlayer(Level*, const RakNetGUID*)`：遍历 `level->players` 比较 `owner`；
//! - `findPlayer(Level*, int entityId, const RakNetGUID*)`：先 entityId（`!= -1`）、再 source；
//! - `handle(Level*, guid, RespawnPacket*)`：找到玩家后 `moveTo(x,y,z,yRot,xRot)` → `reset()` →
//!   `resetPos(true)`。

use crate::packet::*;
use mc_world::entity::mob::player::Player;
use mc_world::level::Level;

/// 源 `NetEventCallback`（NetEventCallback.h:77-164）。
pub trait NetEventCallback {
    /// 源 `levelGenerated(Level*)`（:78）。
    fn level_generated(&mut self, _level: &mut Level) {}

    /// 源 `onConnect(const RakNetGUID& hostGuid)`（:82）。
    fn on_connect(&mut self, _host_guid: u64) {}

    /// 源 `onUnableToConnect()`（:83）。
    fn on_unable_to_connect(&mut self) {}

    /// 源 `onNewClient(const RakNetGUID& clientGuid)`（:84）。
    fn on_new_client(&mut self, _client_guid: u64) {}

    /// 源 `onDisconnect(const RakNetGUID& guid)`（:85）。
    fn on_disconnect(&mut self, _guid: u64) {}

    /// 源 `NetEventCallback::handle(..., LoginPacket*)`。
    fn handle_login(&mut self, _source: u64, _packet: &LoginPacket) {}

    /// 源 `NetEventCallback::handle(..., ReadyPacket*)`。
    fn handle_ready(&mut self, _source: u64, _packet: &ReadyPacket) {}

    /// 源 `NetEventCallback::handle(..., LoginStatusPacket*)`。
    fn handle_login_status(&mut self, _source: u64, _packet: &LoginStatusPacket) {}

    /// 源 `NetEventCallback::handle(..., SetTimePacket*)`。
    fn handle_set_time(&mut self, _source: u64, _packet: &SetTimePacket) {}

    /// 源 `NetEventCallback::handle(..., MessagePacket*)`。
    fn handle_message(&mut self, _source: u64, _packet: &MessagePacket) {}

    /// 源 `NetEventCallback::handle(..., StartGamePacket*)`。
    fn handle_start_game(&mut self, _source: u64, _packet: &StartGamePacket) {}

    /// 源 `NetEventCallback::handle(..., AddItemEntityPacket*)`。
    fn handle_add_item_entity(&mut self, _source: u64, _packet: &AddItemEntityPacket) {}

    /// 源 `NetEventCallback::handle(..., AddPaintingPacket*)`。
    fn handle_add_painting(&mut self, _source: u64, _packet: &AddPaintingPacket) {}

    /// 源 `NetEventCallback::handle(..., TakeItemEntityPacket*)`。
    fn handle_take_item_entity(&mut self, _source: u64, _packet: &TakeItemEntityPacket) {}

    /// 源 `NetEventCallback::handle(..., AddEntityPacket*)`。
    fn handle_add_entity(&mut self, _source: u64, _packet: &AddEntityPacket) {}

    /// 源 `NetEventCallback::handle(..., AddMobPacket*)`。
    fn handle_add_mob(&mut self, _source: u64, _packet: &AddMobPacket) {}

    /// 源 `NetEventCallback::handle(..., AddPlayerPacket*)`。
    fn handle_add_player(&mut self, _source: u64, _packet: &AddPlayerPacket) {}

    /// 源 `NetEventCallback::handle(..., RemovePlayerPacket*)`。
    fn handle_remove_player(&mut self, _source: u64, _packet: &RemovePlayerPacket) {}

    /// 源 `NetEventCallback::handle(..., RemoveEntityPacket*)`。
    fn handle_remove_entity(&mut self, _source: u64, _packet: &RemoveEntityPacket) {}

    /// 源 `NetEventCallback::handle(..., MoveEntityPacket*)`。
    fn handle_move_entity(&mut self, _source: u64, _packet: &MoveEntityPacket) {}

    /// 源 `NetEventCallback::handle(..., MovePlayerPacket*)`。
    fn handle_move_player(&mut self, _source: u64, _packet: &MovePlayerPacket) {}

    /// 源 `NetEventCallback::handle(..., PlaceBlockPacket*)`。
    fn handle_place_block(&mut self, _source: u64, _packet: &PlaceBlockPacket) {}

    /// 源 `NetEventCallback::handle(..., RemoveBlockPacket*)`。
    fn handle_remove_block(&mut self, _source: u64, _packet: &RemoveBlockPacket) {}

    /// 源 `NetEventCallback::handle(..., UpdateBlockPacket*)`。
    fn handle_update_block(&mut self, _source: u64, _packet: &UpdateBlockPacket) {}

    /// 源 `NetEventCallback::handle(..., ExplodePacket*)`。
    fn handle_explode(&mut self, _source: u64, _packet: &ExplodePacket) {}

    /// 源 `NetEventCallback::handle(..., LevelEventPacket*)`。
    fn handle_level_event(&mut self, _source: u64, _packet: &LevelEventPacket) {}

    /// 源 `NetEventCallback::handle(..., TileEventPacket*)`。
    fn handle_tile_event(&mut self, _source: u64, _packet: &TileEventPacket) {}

    /// 源 `NetEventCallback::handle(..., EntityEventPacket*)`。
    fn handle_entity_event(&mut self, _source: u64, _packet: &EntityEventPacket) {}

    /// 源 `NetEventCallback::handle(..., RequestChunkPacket*)`。
    fn handle_request_chunk(&mut self, _source: u64, _packet: &RequestChunkPacket) {}

    /// 源 `NetEventCallback::handle(..., ChunkDataPacket*)`。
    fn handle_chunk_data(&mut self, _source: u64, _packet: &ChunkDataPacket) {}

    /// 源 `NetEventCallback::handle(..., PlayerEquipmentPacket*)`。
    fn handle_player_equipment(&mut self, _source: u64, _packet: &PlayerEquipmentPacket) {}

    /// 源 `NetEventCallback::handle(..., PlayerArmorEquipmentPacket*)`。
    fn handle_player_armor_equipment(
        &mut self,
        _source: u64,
        _packet: &PlayerArmorEquipmentPacket,
    ) {
    }

    /// 源 `NetEventCallback::handle(..., SetEntityDataPacket*)`。
    fn handle_set_entity_data(&mut self, _source: u64, _packet: &SetEntityDataPacket) {}

    /// 源 `NetEventCallback::handle(..., SetEntityMotionPacket*)`。
    fn handle_set_entity_motion(&mut self, _source: u64, _packet: &SetEntityMotionPacket) {}

    /// 源 `NetEventCallback::handle(..., SetHealthPacket*)`。
    fn handle_set_health(&mut self, _source: u64, _packet: &SetHealthPacket) {}

    /// 源 `NetEventCallback::handle(..., SetSpawnPositionPacket*)`。
    fn handle_set_spawn_position(&mut self, _source: u64, _packet: &SetSpawnPositionPacket) {}

    /// 源 `NetEventCallback::handle(..., InteractPacket*)`。
    fn handle_interact(&mut self, _source: u64, _packet: &InteractPacket) {}

    /// 源 `NetEventCallback::handle(..., UseItemPacket*)`。
    fn handle_use_item(&mut self, _source: u64, _packet: &UseItemPacket) {}

    /// 源 `NetEventCallback::handle(..., PlayerActionPacket*)`。
    fn handle_player_action(&mut self, _source: u64, _packet: &PlayerActionPacket) {}

    /// 源 `NetEventCallback::handle(..., HurtArmorPacket*)`。
    fn handle_hurt_armor(&mut self, _source: u64, _packet: &HurtArmorPacket) {}

    /// 源 `NetEventCallback::handle(..., SendInventoryPacket*)`。
    fn handle_send_inventory(&mut self, _source: u64, _packet: &SendInventoryPacket) {}

    /// 源 `NetEventCallback::handle(..., DropItemPacket*)`。
    fn handle_drop_item(&mut self, _source: u64, _packet: &DropItemPacket) {}

    /// 源 `NetEventCallback::handle(..., ContainerOpenPacket*)`。
    fn handle_container_open(&mut self, _source: u64, _packet: &ContainerOpenPacket) {}

    /// 源 `NetEventCallback::handle(..., ContainerClosePacket*)`。
    fn handle_container_close(&mut self, _source: u64, _packet: &ContainerClosePacket) {}

    /// 源 `NetEventCallback::handle(..., ContainerAckPacket*)`。
    fn handle_container_ack(&mut self, _source: u64, _packet: &ContainerAckPacket) {}

    /// 源 `NetEventCallback::handle(..., ContainerSetDataPacket*)`。
    fn handle_container_set_data(&mut self, _source: u64, _packet: &ContainerSetDataPacket) {}

    /// 源 `NetEventCallback::handle(..., ContainerSetSlotPacket*)`。
    fn handle_container_set_slot(&mut self, _source: u64, _packet: &ContainerSetSlotPacket) {}

    /// 源 `NetEventCallback::handle(..., ContainerSetContentPacket*)`。
    fn handle_container_set_content(&mut self, _source: u64, _packet: &ContainerSetContentPacket) {}

    /// 源 `NetEventCallback::handle(..., ChatPacket*)`。
    fn handle_chat(&mut self, _source: u64, _packet: &ChatPacket) {}

    /// 源 `NetEventCallback::handle(..., SignUpdatePacket*)`。
    fn handle_sign_update(&mut self, _source: u64, _packet: &SignUpdatePacket) {}

    /// 源 `NetEventCallback::handle(..., AdventureSettingsPacket*)`。
    fn handle_adventure_settings(&mut self, _source: u64, _packet: &AdventureSettingsPacket) {}

    /// 源 `NetEventCallback::handle(..., AnimatePacket*)`。
    fn handle_animate(&mut self, _source: u64, _packet: &AnimatePacket) {}

    /// 源 `NetEventCallback::handle(..., RespawnPacket*)`。
    fn handle_respawn(&mut self, _source: u64, _packet: &RespawnPacket) {}
}

/// 源 `NetEventCallback::findPlayer(Level*, int entityId)`（NetEventCallback.cpp:33-42）。
///
/// 源先取任意实体再判 `isPlayer()`，非玩家会 LOGE；Rust 侧只在玩家列表里找
/// （本工程 Level 的实体分列表存放；日志属可观测差异之外，登记为差异）。
pub fn find_player_by_entity_id(level: &Level, entity_id: i32) -> Option<&Player> {
    level
        .entities
        .iter()
        .find(|p| p.mob.entity.entity_id == entity_id)
}

/// 源 `NetEventCallback::findPlayer(Level*, const RakNetGUID* source)`（:44-48）：
/// 遍历 `level->players` 比较 `owner == *source`。
pub fn find_player_by_source(level: &Level, source: u64) -> Option<&Player> {
    level.entities.iter().find(|p| p.owner == source)
}

/// 源 `NetEventCallback::findPlayer(Level*, int entityId, const RakNetGUID* source)`（:50-57）：
/// `entityId != -1` 先按 id 找；找不到再按 source 找。
pub fn find_player(level: &Level, entity_id: i32, source: Option<u64>) -> Option<&Player> {
    if entity_id != -1 {
        if let Some(p) = find_player_by_entity_id(level, entity_id) {
            return Some(p);
        }
    }
    if let Some(source) = source {
        if let Some(p) = find_player_by_source(level, source) {
            return Some(p);
        }
    }
    None
}

/// 源 `NetEventCallback::handle(Level*, const RakNetGUID& source, RespawnPacket*)`
/// （NetEventCallback.cpp:59-67）：公共重生逻辑。
///
/// 源调用 `findPlayer(level, packet->entityId, NULL)`（忽略 source），随后
/// `p->moveTo(x, y, z, p->yRot, p->xRot); p->reset(); p->resetPos(true);`。
pub fn handle_respawn_common(level: &mut Level, _source: u64, packet: &RespawnPacket) {
    let Some(idx) = level
        .entities
        .iter()
        .position(|p| p.mob.entity.entity_id == packet.entity_id)
    else {
        return;
    };
    let mut p = level.entities[idx].clone();
    let (y_rot, x_rot) = (p.mob.entity.y_rot, p.mob.entity.x_rot);
    p.mob
        .entity
        .move_to(packet.x, packet.y, packet.z, y_rot, x_rot);
    p.reset();
    p.reset_pos(level, true);
    level.entities[idx] = p;
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc_core::random::Random;
    use mc_world::entity::mob::player::Player;
    use mc_world::entity::EntityIdCounter;
    use mc_world::level::Level;

    fn make_level_with_player(owner: u64) -> (Level, usize) {
        let mut level = Level::new();
        for cx in 0..2 {
            for cz in 0..2 {
                let chunk = level.ensure_chunk(cx, cz);
                for x in 0..16 {
                    for z in 0..16 {
                        for y in 0..64 {
                            let slot = ((x << 11) | (z << 7) | y) as usize;
                            chunk.data.blocks[slot] = 1;
                        }
                    }
                }
            }
        }
        let mut rng = Random::new(7);
        let counter = EntityIdCounter::new();
        let mut p = Player::new(&counter, &mut rng, true, (0, 64, 0));
        p.owner = owner;
        p.mob.entity.set_pos(8.5, 65.0, 8.5);
        let idx = level.add_player(p);
        (level, idx)
    }

    #[test]
    fn find_player_variants() {
        let (level, idx) = make_level_with_player(0x1122_3344_5566_7788);
        let id = level.entities[idx].mob.entity.entity_id;
        assert_eq!(
            find_player_by_entity_id(&level, id).map(|p| p.owner),
            Some(0x1122_3344_5566_7788)
        );
        assert!(find_player_by_entity_id(&level, id + 999).is_none());
        assert_eq!(
            find_player_by_source(&level, 0x1122_3344_5566_7788)
                .map(|p| { p.mob.entity.entity_id }),
            Some(id)
        );
        assert!(find_player_by_source(&level, 0xdead).is_none());
        // 3 参：entityId 命中优先
        assert_eq!(
            find_player(&level, id, Some(0xdead)).map(|p| p.owner),
            Some(0x1122_3344_5566_7788)
        );
        // entityId == -1 回退 source
        assert_eq!(
            find_player(&level, -1, Some(0x1122_3344_5566_7788))
                .map(|p| { p.mob.entity.entity_id }),
            Some(id)
        );
        // entityId 找不到时回退 source
        assert_eq!(
            find_player(&level, id + 999, Some(0x1122_3344_5566_7788))
                .map(|p| { p.mob.entity.entity_id }),
            Some(id)
        );
        assert!(find_player(&level, -1, None).is_none());
        assert!(find_player(&level, id + 999, Some(0xdead)).is_none());
    }

    #[test]
    fn common_respawn_moves_and_resets_player() {
        let (mut level, idx) = make_level_with_player(1);
        let id = level.entities[idx].mob.entity.entity_id;
        level.entities[idx].mob.health = 3;
        level.entities[idx].mob.death_time = 5;
        level.entities[idx].player_is_sleeping = false;
        let packet = RespawnPacket {
            entity_id: id,
            x: 5.5,
            y: 64.9,
            z: 6.5,
        };
        handle_respawn_common(&mut level, 0, &packet);
        let p = &level.entities[idx];
        assert_eq!(p.mob.health, 20, "resetPos(true) 补满血");
        assert_eq!(p.mob.death_time, 0);
        assert_eq!(p.mob.entity.x_rot, 0.0, "resetPos 清 xRot");
        // move_to 后 resetPos 若碰撞会向上抬升，无碰撞则保持在给定 y
        assert_eq!(p.mob.entity.x, 5.5);
        assert_eq!(p.mob.entity.z, 6.5);
        assert!(p.mob.entity.y >= 64.9);
    }

    #[test]
    fn common_respawn_ignores_unknown_entity() {
        let (mut level, _) = make_level_with_player(1);
        let before = level.entities[0].mob.health;
        let packet = RespawnPacket {
            entity_id: 12345,
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        handle_respawn_common(&mut level, 0, &packet);
        assert_eq!(level.entities[0].mob.health, before);
    }

    struct Recorder {
        log: Vec<String>,
    }

    impl NetEventCallback for Recorder {
        fn handle_chat(&mut self, source: u64, packet: &ChatPacket) {
            self.log.push(format!("chat:{source}:{}", packet.message));
        }
        fn handle_move_entity(&mut self, source: u64, packet: &MoveEntityPacket) {
            self.log.push(format!(
                "move:{source}:{}:{}",
                packet.entity_id, packet.has_rot
            ));
        }
        fn handle_respawn(&mut self, source: u64, packet: &RespawnPacket) {
            self.log
                .push(format!("respawn:{source}:{}", packet.entity_id));
        }
        fn on_disconnect(&mut self, guid: u64) {
            self.log.push(format!("disconnect:{guid}"));
        }
    }

    #[test]
    fn packet_dispatch_calls_matching_trait_method() {
        let mut cb = Recorder { log: Vec::new() };
        let chat = Packet::Chat(ChatPacket {
            message: "hi".to_string(),
            is_system: true,
        });
        chat.handle(7, &mut cb);
        let posrot = Packet::MoveEntityPosRot(MoveEntityPacketPosRot {
            entity_id: 42,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            has_rot: true,
        });
        posrot.handle(7, &mut cb);
        let respawn = Packet::Respawn(RespawnPacket {
            entity_id: 9,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        });
        respawn.handle(3, &mut cb);
        // 默认空实现不应有副作用
        Packet::SetTime(SetTimePacket { time: 5 }).handle(9, &mut cb);
        assert_eq!(
            cb.log,
            vec![
                "chat:7:hi".to_string(),
                "move:7:42:true".to_string(),
                "respawn:3:9".to_string()
            ]
        );
    }
}
