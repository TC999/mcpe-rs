//! 源 `ServerLevel`（`server/ServerLevel.{h,cpp}`）的时间与睡眠子集（PORT-NET-106 · ADR-002 阶段 4b-3a）。
//!
//! 源 `ServerLevel : Level` 覆写 `tick()`/`updateSleepingPlayerList()`/`allPlayersSleeping()`/
//! `awakenAllPlayers()`。Rust 无继承：本模块以 `ServerLevel { all_players_are_sleeping }` + 传入
//! `&mut Level` / `&mut HashMap<u64, ServerPlayer>` / `&mut dyn ServerPacketSink` 表达。
//!
//! 未移植（差异登记）：`Level::tick` 的 mob spawner / `tickTiles` / `sendEntityData` /
//! `_chunkSource->tick()`（4b-3b/4b-3c）；`_nightMode` 分支（dedicated 默认 false）。

use std::collections::HashMap;

use mc_world::entity::mob::player::MAX_HEALTH;
use mc_world::level::{Level, TICKS_PER_DAY};

use crate::client_handler::ALL_PLAYERS_SLEEPING;
use crate::packet::{
    LevelEventPacket, Packet, SetEntityDataPacket, SetHealthPacket, SetTimePacket, TileEventPacket,
    UpdateBlockPacket,
};
use crate::server_handler::ServerPacketSink;
use crate::server_player::ServerPlayer;

/// 源 `ServerLevel` 的世界状态与 tick 逻辑。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerLevel {
    /// 源 `bool allPlayersAreSleeping`（`ServerLevel.h:15`，构造 false）。
    pub all_players_are_sleeping: bool,
}

impl ServerLevel {
    pub fn new() -> Self {
        ServerLevel {
            all_players_are_sleeping: false,
        }
    }

    /// 源 `ServerLevel::updateSleepingPlayerList()`（`ServerLevel.cpp:12-29`）：
    /// 重算「所有玩家都在睡觉」；由否变是时广播 `LevelEvent(ALL_PLAYERS_SLEEPING)` 并对每个玩家
    /// `setAllPlayersSleeping()`。
    ///
    /// 差异：源在玩家上床/起床时调用；Rust 入睡路径未移植，由 `NetServer::tick` 每 tick 调用（收敛 ≤1 tick）。
    pub fn update_sleeping_player_list(
        &mut self,
        level: &mut Level,
        sink: &mut dyn ServerPacketSink,
    ) {
        let all_players_were_sleeping = self.all_players_are_sleeping;
        self.all_players_are_sleeping = !level.entities.is_empty();
        for player in &level.entities {
            if !player.is_sleeping() {
                self.all_players_are_sleeping = false;
                break;
            }
        }
        if !all_players_were_sleeping && self.all_players_are_sleeping {
            // 源 `levelEvent(NULL, ALL_PLAYERS_SLEEPING, 0, 0, 0, 0)`：
            // `redistributePacket` 排除服务器自身 GUID → 等价发给所有客户端（send_all）。
            sink.send_all(Packet::LevelEvent(LevelEventPacket {
                event_id: ALL_PLAYERS_SLEEPING as i16,
                x: 0,
                y: 0,
                z: 0,
                data: 0,
            }));
            for player in &mut level.entities {
                player.set_all_players_sleeping();
            }
        }
    }

    /// 源 `ServerLevel::awakenAllPlayers()`（`ServerLevel.cpp:31-45`）：
    /// 清标志；对睡眠玩家 `stopSleepInBed(false,false,true)` + `health/lastHealth = MAX_HEALTH`；
    /// 最后广播 `SetHealthPacket(MAX_HEALTH)`。
    pub fn awaken_all_players(
        &mut self,
        level: &mut Level,
        server_players: &mut HashMap<u64, ServerPlayer>,
        sink: &mut dyn ServerPacketSink,
    ) {
        self.all_players_are_sleeping = false;
        // `ServerPlayer::stop_sleep_in_bed` 需要同时 `&mut Player` 与 `&mut Level`：先把玩家取出。
        let mut players = std::mem::take(&mut level.entities);
        for player in players.iter_mut() {
            if !player.is_sleeping() {
                continue;
            }
            if let Some(state) = server_players.get_mut(&player.owner) {
                state.stop_sleep_in_bed(player, level, false, false, true, sink);
            } else {
                player.stop_sleep_in_bed(level, false, false, true);
            }
            player.mob.health = MAX_HEALTH;
            player.mob.last_health = MAX_HEALTH;
        }
        level.entities = players;
        sink.send_all(Packet::SetHealth(SetHealthPacket { health: MAX_HEALTH }));
    }

    /// 源 `ServerLevel::allPlayersSleeping()`（`ServerLevel.cpp:47-56`）：
    /// `allPlayersAreSleeping && !isClientSide` 且每个玩家 `isSleepingLongEnough()`。
    pub fn all_players_sleeping(&self, level: &Level) -> bool {
        if !(self.all_players_are_sleeping && !level.is_client_side) {
            return false;
        }
        level
            .entities
            .iter()
            .all(|player| player.is_sleeping_long_enough())
    }

    /// 源 `Level::tick` 末尾的 `sendEntityData`（`Level.cpp:236-244`）：
    /// `data && data->isDirty()` → `SetEntityDataPacket(e->entityId, *data)` 广播；
    /// 构造内 `packDirty()` 清 dirty（`SetEntityDataPacket.h:18-23`）。
    ///
    /// 差异：源按单表 `entities` 顺序；Rust 分表 → players → mobs（既有分表差异）；
    /// 源 `getEntityData()==NULL` 的实体跳过（Rust ItemEntity 无 `entity_data` 字段 → 跳过等价）。
    fn send_entity_data(&self, level: &mut Level, sink: &mut dyn ServerPacketSink) {
        for player in &mut level.entities {
            if player.mob.entity_data.is_dirty() {
                let packed = player.mob.entity_data.pack_dirty();
                sink.send_all(Packet::SetEntityData(SetEntityDataPacket {
                    id: player.mob.entity.entity_id,
                    packed_items: packed,
                }));
            }
        }
        for mob in &mut level.mobs {
            if mob.entity_data.is_dirty() {
                let packed = mob.entity_data.pack_dirty();
                sink.send_all(Packet::SetEntityData(SetEntityDataPacket {
                    id: mob.entity.entity_id,
                    packed_items: packed,
                }));
            }
        }
    }

    /// 源 `ServerLevel::tick()`（`ServerLevel.cpp:58-66`）：
    /// `super::tick()` → 全睡时把时间跳到当天起点并广播 `SetTime`，然后唤醒所有玩家。
    ///
    /// `Level::tick` 的服务端子集同时复刻源 `Level::tick` 的 `(time & 255) == 0` SetTime 广播。
    pub fn tick(
        &mut self,
        level: &mut Level,
        server_players: &mut HashMap<u64, ServerPlayer>,
        sink: &mut dyn ServerPacketSink,
    ) {
        // 源 `Level::tickEntities`（tileEntities 段）的 `ChestTileEntity::tick` → `level->tileEvent(x,y,z,1,openCount)`
        // → ServerSideNetworkHandler::tileEvent → `TileEventPacket` 广播（PORT-NET-115）。
        // Rust 在 tickEntities 阶段记录到 `level.pending_tile_events`，此处广播并清空
        // （源 TE tick 在 tickEntities、level.tick 之前 → 广播先于 Level::tick 的 SetTime 等）。
        for (x, y, z, b0, b1) in std::mem::take(&mut level.pending_tile_events) {
            sink.send_all(Packet::TileEvent(TileEventPacket { x, y, z, b0, b1 }));
        }
        // 源 `super::tick()`（Level::tick）。
        // 源 Level::tick 开头的 MobSpawner 段（Level.cpp:185-195；time 尚未 +1）。
        level.tick_mob_spawner();
        level.tick();
        // 源 Level::tick 非 nightMode 分支：`if ((time & 255) == 0) { SetTimePacket(time) 广播; }`
        // （本实现放在 super::tick() 之后，相对源 tickPendingTicks/tickTiles 的发送时点有差异，见任务卡）。
        if (level.time & 255) == 0 {
            sink.send_all(Packet::SetTime(SetTimePacket {
                time: level.time as i32,
            }));
        }
        // 源 `Tile::tick` 内 `setTile` → `tileChanged` 监听 → `ServerSideNetworkHandler::tileChanged`
        // → `UpdateBlockPacket` 广播（PORT-NET-110）。Rust 在 `level.tick()` 后统一发送。
        let tile_changes = std::mem::take(&mut level.tick_tile_changes);
        for (x, y, z) in tile_changes {
            sink.send_all(Packet::UpdateBlock(UpdateBlockPacket {
                x,
                z,
                y: (y & 0xff) as u8,
                block_id: (level.get_tile(x, y, z) & 0xff) as u8,
                block_data: (level.get_data(x, y, z) & 0xff) as u8,
            }));
        }
        // 非 tickTiles 路径的待广播 tile 变更（PORT-NET-116：`tile_liquid::update_liquid` 的
        // `setTile(obsidian/stoneBrick)`；源 `tileChanged` 监听即时广播 `UpdateBlock`）。
        let pending_changes = std::mem::take(&mut level.pending_tile_changes);
        for (x, y, z) in pending_changes {
            sink.send_all(Packet::UpdateBlock(UpdateBlockPacket {
                x,
                z,
                y: (y & 0xff) as u8,
                block_id: (level.get_tile(x, y, z) & 0xff) as u8,
                block_data: (level.get_data(x, y, z) & 0xff) as u8,
            }));
        }
        // 源 `Level::tick` 末尾的 `sendEntityData`（Level.cpp:236-244）。
        self.send_entity_data(level, sink);
        if self.all_players_sleeping(level) {
            let new_time = level.time + TICKS_PER_DAY;
            level.time = new_time - (new_time % TICKS_PER_DAY);
            sink.send_all(Packet::SetTime(SetTimePacket {
                time: level.time as i32,
            }));
            self.awaken_all_players(level, server_players, sink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::Packet;
    use mc_core::random::Random;
    use mc_world::entity::mob::player::{Player, SLEEP_DURATION};
    use mc_world::entity::EntityIdCounter;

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

    fn make_player(owner: u64, entity_id: i32, sleeping: bool) -> Player {
        let counter = EntityIdCounter::new();
        let mut random = Random::new(0);
        let mut p = Player::new(&counter, &mut random, false, (0, 64, 0));
        p.owner = owner;
        p.mob.entity.entity_id = entity_id;
        p.player_is_sleeping = sleeping;
        p.sleep_counter = if sleeping { SLEEP_DURATION as i16 } else { 0 };
        p
    }

    #[test]
    fn update_list_broadcasts_when_all_players_fall_asleep() {
        let mut level = Level::new();
        level.add_player(make_player(2002, 1, true));
        level.add_player(make_player(2003, 2, true));
        let mut server_level = ServerLevel::new();
        let mut sink = RecordSink::default();
        server_level.update_sleeping_player_list(&mut level, &mut sink);
        assert!(server_level.all_players_are_sleeping);
        assert_eq!(sink.all.len(), 1);
        assert!(
            matches!(&sink.all[0], Packet::LevelEvent(e) if e.event_id == ALL_PLAYERS_SLEEPING as i16)
        );
        assert!(level.entities.iter().all(|p| p.all_players_sleeping));
        // 重复调用不再广播。
        server_level.update_sleeping_player_list(&mut level, &mut sink);
        assert_eq!(sink.all.len(), 1);
    }

    #[test]
    fn update_list_stays_quiet_when_some_player_awake() {
        let mut level = Level::new();
        level.add_player(make_player(2002, 1, true));
        level.add_player(make_player(2003, 2, false));
        let mut server_level = ServerLevel::new();
        let mut sink = RecordSink::default();
        server_level.update_sleeping_player_list(&mut level, &mut sink);
        assert!(!server_level.all_players_are_sleeping);
        assert!(sink.all.is_empty());
        assert!(level.entities.iter().all(|p| !p.all_players_sleeping));
    }

    #[test]
    fn all_players_sleeping_requires_long_enough() {
        let mut level = Level::new();
        let mut p = make_player(2002, 1, true);
        p.sleep_counter = SLEEP_DURATION as i16;
        level.add_player(p);
        let mut server_level = ServerLevel::new();
        server_level.all_players_are_sleeping = true;
        assert!(server_level.all_players_sleeping(&level));
        level.entities[0].sleep_counter = SLEEP_DURATION as i16 - 1;
        assert!(!server_level.all_players_sleeping(&level));
        server_level.all_players_are_sleeping = false;
        assert!(!server_level.all_players_sleeping(&level));
        level.is_client_side = true;
        server_level.all_players_are_sleeping = true;
        assert!(!server_level.all_players_sleeping(&level));
    }

    #[test]
    fn awaken_all_players_sends_wake_up_health_and_clears_sleep() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(2002, 1, true);
        p.bed_position = (1, 63, 1);
        level.add_player(p);
        let mut server_level = ServerLevel::new();
        server_level.all_players_are_sleeping = true;
        let mut server_players = HashMap::new();
        server_players.insert(2002, ServerPlayer::new());
        let mut sink = RecordSink::default();
        server_level.awaken_all_players(&mut level, &mut server_players, &mut sink);
        assert!(!server_level.all_players_are_sleeping);
        assert!(!level.entities[0].is_sleeping());
        assert_eq!(level.entities[0].mob.health, MAX_HEALTH);
        assert_eq!(level.entities[0].mob.last_health, MAX_HEALTH);
        // owner 收 WAKE_UP（ServerPlayer::stop_sleep_in_bed）。
        assert_eq!(sink.to.len(), 1);
        assert!(
            matches!(&sink.to[0].1, Packet::Animate(a) if a.action == crate::packet::AnimatePacket::WAKE_UP)
        );
        // 广播 SetHealth(MAX_HEALTH)。
        assert_eq!(sink.all.len(), 1);
        assert!(matches!(&sink.all[0], Packet::SetHealth(h) if h.health == MAX_HEALTH));
    }

    #[test]
    fn tick_skips_night_and_wakes_players() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        level.time = 1000;
        let mut p = make_player(2002, 1, true);
        p.bed_position = (1, 63, 1);
        level.add_player(p);
        let mut server_level = ServerLevel::new();
        server_level.all_players_are_sleeping = true;
        let mut server_players = HashMap::new();
        server_players.insert(2002, ServerPlayer::new());
        let mut sink = RecordSink::default();
        server_level.tick(&mut level, &mut server_players, &mut sink);
        // 源：newTime = time + TICKS_PER_DAY; time = newTime - newTime % TICKS_PER_DAY。
        assert_eq!(level.time, TICKS_PER_DAY);
        assert!(!level.entities[0].is_sleeping());
        // 跳夜广播 SetTime(TICKS_PER_DAY)。
        assert!(sink
            .all
            .iter()
            .any(|p| matches!(p, Packet::SetTime(t) if t.time == TICKS_PER_DAY as i32)));
        assert!(sink
            .all
            .iter()
            .any(|p| matches!(p, Packet::SetHealth(h) if h.health == MAX_HEALTH)));
    }

    #[test]
    fn tick_broadcasts_set_time_every_256_ticks() {
        let mut level = Level::new();
        level.time = 255;
        let mut server_level = ServerLevel::new();
        let mut server_players = HashMap::new();
        let mut sink = RecordSink::default();
        server_level.tick(&mut level, &mut server_players, &mut sink);
        assert_eq!(level.time, 256);
        assert_eq!(sink.all.len(), 1);
        assert!(matches!(&sink.all[0], Packet::SetTime(t) if t.time == 256));
    }

    #[test]
    fn tick_broadcasts_dirty_entity_data_and_clears_it() {
        use mc_world::entity::mob::player::{DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG};

        let mut level = Level::new();
        let mut p = make_player(2002, 1, false);
        // 源 `SynchedEntityData::set` 置 item dirty + `_isDirty`。
        p.mob
            .entity_data
            .set_flag(DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG);
        level.add_player(p);
        let mut server_level = ServerLevel::new();
        let mut server_players = HashMap::new();
        let mut sink = RecordSink::default();
        server_level.tick(&mut level, &mut server_players, &mut sink);

        let packet = sink
            .all
            .iter()
            .find_map(|p| match p {
                Packet::SetEntityData(d) => Some(d),
                _ => None,
            })
            .expect("SetEntityData expected for dirty entity_data");
        assert_eq!(packet.id, 1);
        assert!(
            packet
                .packed_items
                .iter()
                .any(|i| i.get_id() == DATA_PLAYER_FLAGS_ID),
            "updated flag item must be packed"
        );
        // `packDirty()` 清 item dirty 与 `_isDirty`。
        assert!(!level.entities[0].mob.entity_data.is_dirty());

        // clean → 不再广播 SetEntityData。
        let mut sink2 = RecordSink::default();
        server_level.tick(&mut level, &mut server_players, &mut sink2);
        assert!(!sink2
            .all
            .iter()
            .any(|p| matches!(p, Packet::SetEntityData(_))));
    }

    #[test]
    fn tick_broadcasts_tile_changes_from_tick_tiles() {
        // 找 rand_value 使 tickTiles 第一次采样命中区块 (0,0) 的 (x,z,y)=(0,0,0)：
        // val = (rand*3 + ADDEND) >> 2；x=val&15, z=(val>>8)&15, y=(val>>16)&127。
        let addend = mc_world::level::ADDEND;
        let mut r = 0i32;
        loop {
            let v = r.wrapping_mul(3).wrapping_add(addend);
            let val = v >> 2;
            if (val & 15) == 0 && ((val >> 8) & 15) == 0 && ((val >> 16) & 127) == 0 {
                break;
            }
            r = r.wrapping_add(1);
        }

        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile(0, 0, 0, 74));
        let counter = EntityIdCounter::new();
        let mut rng = Random::new(3);
        let p = Player::new(&counter, &mut rng, false, (0, 64, 0));
        level.add_player(p);
        level.rand_value = r;

        let mut server_level = ServerLevel::new();
        let mut server_players = HashMap::new();
        let mut sink = RecordSink::default();
        server_level.tick(&mut level, &mut server_players, &mut sink);

        assert_eq!(level.get_tile(0, 0, 0), 73, "redstone ore lit → unlit");
        assert!(
            sink.all.iter().any(|p| matches!(p, Packet::UpdateBlock(u)
                if u.x == 0 && u.z == 0 && u.y == 0 && u.block_id == 73 && u.block_data == 0)),
            "UpdateBlock must be broadcast: {:?}",
            sink.all
        );
        assert!(
            level.tick_tile_changes.is_empty(),
            "changes cleared after broadcast"
        );
    }

    #[test]
    fn tick_broadcasts_pending_tile_events() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        level.pending_tile_events.push((1, 2, 3, 1, 5));
        let mut server_level = ServerLevel::new();
        let mut server_players = HashMap::new();
        let mut sink = RecordSink::default();
        server_level.tick(&mut level, &mut server_players, &mut sink);
        assert!(
            sink.all.iter().any(|p| matches!(p, Packet::TileEvent(e)
                if e.x == 1 && e.y == 2 && e.z == 3 && e.b0 == 1 && e.b1 == 5)),
            "TileEvent must be broadcast: {:?}",
            sink.all
        );
        assert!(
            level.pending_tile_events.is_empty(),
            "tile events cleared after broadcast"
        );
    }

    #[test]
    fn tick_entities_only_runs_tile_entity_ticks() {
        use mc_world::item_instance::ItemInstance;
        use mc_world::storage::entities_dat::StoredTileEntity;

        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile(8, 63, 8, 61));
        match level.get_tile_entity_mut(8, 63, 8).expect("furnace TE") {
            StoredTileEntity::Furnace(f) => {
                f.items[0] = ItemInstance::new(15, 1, 0);
                f.items[1] = ItemInstance::new(263, 1, 0);
            }
            _ => panic!("expected furnace TE"),
        }
        let handler = crate::server_handler::ServerSideNetworkHandler::new();
        let mut sink = RecordSink::default();
        let mut rng = Random::new(0);
        handler.tick_entities_only(Some(&mut level), &mut sink, &mut rng);
        assert_eq!(
            level.get_tile(8, 63, 8),
            62,
            "furnace lit in tickEntities TE segment"
        );
    }

    #[test]
    fn tick_broadcasts_pending_tile_changes() {
        // 端到端：静态岩浆(11) 旁放水 → 邻居 updateLiquid → obsidian(49) → pending_tile_changes → UpdateBlock。
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile(1, 63, 1, 11));
        assert!(level.set_tile(2, 63, 1, 9));
        assert_eq!(level.get_tile(1, 63, 1), 49, "lava + water → obsidian");
        let mut server_level = ServerLevel::new();
        let mut server_players = HashMap::new();
        let mut sink = RecordSink::default();
        server_level.tick(&mut level, &mut server_players, &mut sink);
        assert!(
            sink.all.iter().any(|p| matches!(p, Packet::UpdateBlock(u)
                if u.x == 1 && u.z == 1 && u.y == 63 && u.block_id == 49 && u.block_data == 0)),
            "obsidian UpdateBlock must be broadcast: {:?}",
            sink.all
        );
        assert!(
            level.pending_tile_changes.is_empty(),
            "pending changes cleared after broadcast"
        );
    }
}
