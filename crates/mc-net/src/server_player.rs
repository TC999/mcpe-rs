//! 源 `ServerPlayer`（`server/ServerPlayer.cpp:1-138`）的可移植子集（PORT-NET-105 · ADR-002 阶段 4b-2）。
//!
//! Rust 无继承：本模块以 `ServerPlayer { sent_health, container_counter }` 承载源 `_sentHealth` /
//! `_containerCounter` 每玩家状态，方法作用于 `mc_world::Player` 并经 `ServerPacketSink` 发包。
//!
//! 未移植（差异登记）：`openContainer`/`openFurnace`/`closeContainer`/`doCloseContainer`/
//! `hasResource`/IContainerListener 4 项/`nextContainerCounter`/`setContainerMenu`（依赖 ContainerMenu/FurnaceMenu），
//! 以及 `aiStep`、`super::tick()`（4b-3 世界 tick）。

use mc_world::entity::mob::entity_event;
use mc_world::entity::mob::player::Player;
use mc_world::level::Level;

use crate::packet::{
    AnimatePacket, ChatPacket, EntityEventPacket, HurtArmorPacket, Packet, SetHealthPacket,
    TakeItemEntityPacket,
};
use crate::server_handler::ServerPacketSink;

/// 源 `ServerPlayer` 的每玩家服务端状态与行为（`ServerPlayer.h:9-41`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerPlayer {
    /// 源 `int _sentHealth`（构造 -999）。
    pub sent_health: i32,
    /// 源 `int _containerCounter`（构造 0；容器系统未移植，仅保留状态）。
    pub container_counter: i32,
}

impl Default for ServerPlayer {
    fn default() -> Self {
        ServerPlayer::new()
    }
}

impl ServerPlayer {
    /// 源 `ServerPlayer::ServerPlayer(Minecraft*, Level*)`（`ServerPlayer.cpp:23-31`）：
    /// `_sentHealth(-999)`、`_containerCounter(0)`。
    ///
    /// `hasFakeInventory = true` / `footSize = 0` 由登录创建处设置（PORT-NET-061）。
    pub fn new() -> Self {
        ServerPlayer {
            sent_health: -999,
            container_counter: 0,
        }
    }

    /// 源 `ServerPlayer::tick()`（`ServerPlayer.cpp:50-65`）的可移植子集：
    ///
    /// ```cpp
    /// if (!useItem.isNull()) useItemDuration--;
    /// if (containerMenu) containerMenu->broadcastChanges();
    /// if (health != _sentHealth) { _sentHealth = health; send(owner, SetHealthPacket(health)); }
    /// ```
    ///
    /// `super::tick()` 与 `containerMenu` 分支未移植（差异登记）。
    pub fn tick(&mut self, player: &mut Player, sink: &mut dyn ServerPacketSink) {
        if !player.use_item.is_null() {
            player.use_item_duration -= 1;
        }
        if player.mob.health != self.sent_health {
            self.sent_health = player.mob.health;
            sink.send_to(
                player.owner,
                Packet::SetHealth(SetHealthPacket {
                    health: player.mob.health,
                }),
            );
        }
    }

    /// 源 `ServerPlayer::take(Entity* e, int orgCount)`（`ServerPlayer.cpp:68-73`）：
    /// `TakeItemEntityPacket(e->entityId, entityId)` 经 `raknetInstance->send(packet)` 广播；
    /// `Player::take` 为空实现（`Player.cpp:649-650`）。
    pub fn take(&mut self, item_entity_id: i32, player: &Player, sink: &mut dyn ServerPacketSink) {
        sink.send_all(Packet::TakeItemEntity(TakeItemEntityPacket {
            item_id: item_entity_id,
            player_id: player.mob.entity.entity_id,
        }));
    }

    /// 源 `ServerPlayer::hurtArmor(int dmg)`（`ServerPlayer.cpp:75-79`）：
    /// `super::hurtArmor(dmg)` + `HurtArmorPacket(dmg)` 单播 owner。
    pub fn hurt_armor(&mut self, dmg: i32, player: &mut Player, sink: &mut dyn ServerPacketSink) {
        player.hurt_armor(dmg);
        sink.send_to(
            player.owner,
            Packet::HurtArmor(HurtArmorPacket { dmg: dmg as i8 }),
        );
    }

    /// 源 `ServerPlayer::completeUsingItem()`（`ServerPlayer.cpp:120-125`）：
    /// `EntityEventPacket(entityId, EntityEvent::USE_ITEM_COMPLETE)` 单播 owner → `super::completeUsingItem()`。
    pub fn complete_using_item(&mut self, player: &mut Player, sink: &mut dyn ServerPacketSink) {
        sink.send_to(
            player.owner,
            Packet::EntityEvent(EntityEventPacket {
                entity_id: player.mob.entity.entity_id,
                event_id: entity_event::USE_ITEM_COMPLETE as u8,
            }),
        );
        player.complete_using_item();
    }

    /// 源 `ServerPlayer::displayClientMessage(const std::string& messageId)`（`ServerPlayer.cpp:134-137`）：
    /// `ChatPacket(messageId)` 单播 owner。
    pub fn display_client_message(
        &mut self,
        message: &str,
        player: &Player,
        sink: &mut dyn ServerPacketSink,
    ) {
        sink.send_to(
            player.owner,
            Packet::Chat(ChatPacket {
                message: message.to_string(),
                is_system: false,
            }),
        );
    }

    /// 源 `ServerPlayer::stopSleepInBed(bool forcefulWakeUp, bool updateLevelList, bool saveRespawnPoint)`
    /// （`ServerPlayer.cpp:33-41`）：睡眠中先单播 `AnimatePacket(WAKE_UP, this)`，再 `super::stopSleepInBed`。
    #[allow(clippy::too_many_arguments)]
    pub fn stop_sleep_in_bed(
        &mut self,
        player: &mut Player,
        level: &mut Level,
        forceful_wake_up: bool,
        update_level_list: bool,
        save_respawn_point: bool,
        sink: &mut dyn ServerPacketSink,
    ) {
        if player.is_sleeping() {
            sink.send_to(
                player.owner,
                Packet::Animate(AnimatePacket {
                    entity_id: player.mob.entity.entity_id,
                    action: AnimatePacket::WAKE_UP,
                }),
            );
        }
        player.stop_sleep_in_bed(
            level,
            forceful_wake_up,
            update_level_list,
            save_respawn_point,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::Packet;
    use mc_core::random::Random;
    use mc_world::entity::mob::player::Player;
    use mc_world::entity::EntityIdCounter;
    use mc_world::item_instance::ItemInstance;

    #[derive(Default)]
    struct RecordSink {
        all: Vec<Packet>,
        to: Vec<(u64, Packet)>,
        except: Vec<(u64, Packet)>,
    }

    impl ServerPacketSink for RecordSink {
        fn send_all(&mut self, packet: Packet) {
            self.all.push(packet);
        }
        fn send_except(&mut self, packet: Packet, except: u64) {
            self.except.push((except, packet));
        }
        fn send_to(&mut self, guid: u64, packet: Packet) {
            self.to.push((guid, packet));
        }
    }

    fn player_with_owner(owner: u64, entity_id: i32) -> Player {
        let counter = EntityIdCounter::new();
        let mut random = Random::new(0);
        let mut p = Player::new(&counter, &mut random, false, (0, 64, 0));
        p.owner = owner;
        p.mob.entity.entity_id = entity_id;
        p
    }

    #[test]
    fn new_matches_source_field_defaults() {
        let sp = ServerPlayer::new();
        assert_eq!(sp.sent_health, -999);
        assert_eq!(sp.container_counter, 0);
    }

    #[test]
    fn tick_sends_health_only_on_change() {
        let mut sp = ServerPlayer::new();
        let mut p = player_with_owner(2002, 5);
        let mut sink = RecordSink::default();
        sp.tick(&mut p, &mut sink);
        assert_eq!(sp.sent_health, p.mob.health);
        assert_eq!(sink.to.len(), 1);
        assert_eq!(sink.to[0].0, 2002);
        assert!(matches!(&sink.to[0].1, Packet::SetHealth(h) if h.health == 20));

        // 同 health 再 tick → 无包。
        sp.tick(&mut p, &mut sink);
        assert_eq!(sink.to.len(), 1);

        // health 变化 → 再发。
        p.mob.health = 12;
        sp.tick(&mut p, &mut sink);
        assert_eq!(sink.to.len(), 2);
        assert!(matches!(&sink.to[1].1, Packet::SetHealth(h) if h.health == 12));
        assert_eq!(sp.sent_health, 12);
    }

    #[test]
    fn tick_decrements_use_item_duration_only_when_using() {
        let mut sp = ServerPlayer::new();
        let mut p = player_with_owner(2002, 5);
        let mut sink = RecordSink::default();
        p.use_item_duration = 32;
        sp.tick(&mut p, &mut sink);
        assert_eq!(p.use_item_duration, 32, "空 useItem 不减 duration");
        p.use_item = ItemInstance::new(1, 1, 0);
        sp.tick(&mut p, &mut sink);
        assert_eq!(p.use_item_duration, 31);
    }

    #[test]
    fn take_broadcasts_take_item_entity() {
        let mut sp = ServerPlayer::new();
        let p = player_with_owner(2002, 3);
        let mut sink = RecordSink::default();
        sp.take(7, &p, &mut sink);
        assert!(sink.to.is_empty(), "take 用广播而非单播");
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::TakeItemEntity(t) => assert_eq!((t.item_id, t.player_id), (7, 3)),
            other => panic!("expected TakeItemEntity, got {other:?}"),
        }
    }

    #[test]
    fn hurt_armor_damages_armor_and_sends_packet() {
        let mut sp = ServerPlayer::new();
        let mut p = player_with_owner(2002, 3);
        // id 298 = cloth helmet（ArmorMaterial::CLOTH，max_damage 55）。
        p.armor[0] = ItemInstance::new(298, 1, 0);
        let mut sink = RecordSink::default();
        sp.hurt_armor(8, &mut p, &mut sink);
        // 源 hurtArmor：dmg = dmg/4（<1 → 1）→ item->hurt(dmg)。
        assert_eq!(p.armor[0].aux_value, 2, "hurtArmor 以 dmg/4 扣耐久");
        assert_eq!(p.armor[0].count, 1);
        assert_eq!(sink.to.len(), 1);
        assert!(matches!(&sink.to[0].1, Packet::HurtArmor(h) if h.dmg == 8));
    }

    #[test]
    fn complete_using_item_sends_entity_event() {
        let mut sp = ServerPlayer::new();
        let mut p = player_with_owner(2002, 3);
        let mut sink = RecordSink::default();
        sp.complete_using_item(&mut p, &mut sink);
        assert_eq!(sink.to.len(), 1);
        match &sink.to[0].1 {
            Packet::EntityEvent(e) => {
                assert_eq!(e.entity_id, 3);
                assert_eq!(e.event_id, entity_event::USE_ITEM_COMPLETE as u8);
            }
            other => panic!("expected EntityEvent, got {other:?}"),
        }
    }

    #[test]
    fn display_client_message_sends_chat() {
        let mut sp = ServerPlayer::new();
        let p = player_with_owner(2002, 3);
        let mut sink = RecordSink::default();
        sp.display_client_message("Alice joined the game", &p, &mut sink);
        assert_eq!(sink.to.len(), 1);
        assert!(matches!(&sink.to[0].1, Packet::Chat(c) if c.message == "Alice joined the game"));
    }

    #[test]
    fn stop_sleep_in_bed_sends_wake_up_then_clears_sleep() {
        let mut sp = ServerPlayer::new();
        let mut p = player_with_owner(2002, 3);
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        p.player_is_sleeping = true;
        p.bed_position = (1, 63, 1);
        let mut sink = RecordSink::default();
        sp.stop_sleep_in_bed(&mut p, &mut level, false, true, true, &mut sink);
        assert_eq!(sink.to.len(), 1, "睡眠中必须发 WAKE_UP");
        match &sink.to[0].1 {
            Packet::Animate(a) => {
                assert_eq!(a.entity_id, 3);
                assert_eq!(a.action, AnimatePacket::WAKE_UP);
            }
            other => panic!("expected Animate, got {other:?}"),
        }
        assert!(!p.is_sleeping(), "super::stopSleepInBed 清睡眠");

        // 非睡眠：不发 Animate。
        let mut sink2 = RecordSink::default();
        sp.stop_sleep_in_bed(&mut p, &mut level, false, true, true, &mut sink2);
        assert!(sink2.to.is_empty());
    }
}
