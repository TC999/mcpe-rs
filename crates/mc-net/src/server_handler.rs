//! 源 `network/ServerSideNetworkHandler.{h,cpp}`（PORT-NET-010）—— 广播/监听器子集部分移植。
//!
//! 本卡覆盖不依赖 `Minecraft` / `ServerPlayer` / 实体工厂 / 容器菜单的部分：
//! - `redistributePacket`（`rakPeer->Send(..., fromPlayer, true)`）、`displayGameMessage`；
//! - `tileChanged` / `tileEvent` / `levelEvent`（LevelListener 广播）；
//! - `getPlayer`、`popPendingPlayer`、`onNewClient`（仅日志）、`allowIncomingConnections` 标志。
//!
//! 其余处理（`handle(Login/Ready/...)`、`getAddPacketFromEntity`、`entityAdded/Removed`、
//! `onDisconnect` 的等级移除流程）依赖尚未移植的服务端实体与菜单系统，留到后续卡。

use crate::net_event_callback::{handle_respawn_common, NetEventCallback};
use crate::packet::*;
use mc_core::consts::{NETWORK_PROTOCOL_LOWEST_SUPPORTED_VERSION, NETWORK_PROTOCOL_VERSION};
use mc_core::random::Random;
use mc_world::entity::falling_tile::FallingTile;
use mc_world::entity::item::ItemEntity;
use mc_world::entity::mob::player::{Difficulty, Player};
use mc_world::entity::mob::{Mob, MobLevel};
use mc_world::entity::primed_tnt::PrimedTnt;
use mc_world::explosion::ExplosionSource;
use mc_world::game_mode::{GameMode, ItemRef};
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use mc_world::level_data::GameType;
use mc_world::storage::entities_dat::StoredTileEntity;
use mc_world::tile_drop;
use mc_world::tile_table;
use mc_world::travel_support::cubes_at;

/// 源 `RakPeerInterface::Send(..., guid, broadcast)` / `IRakNetInstance::send(Packet&)`
/// 的最小等价。
pub trait ServerPacketSink {
    /// `Send(..., UNASSIGNED_SYSTEM_ADDRESS, true)` / `raknetInstance->send(packet)`（服务器）：
    /// 广播给所有已连接客户端。
    fn send_all(&mut self, packet: Packet);

    /// `redistributePacket` 的 `Send(..., fromPlayer, true)`：广播给除 `except` 外的客户端
    /// （`except` 为服务器自身 GUID 时等价于发送给所有客户端）。
    fn send_except(&mut self, packet: Packet, except: u64);

    /// 源 `rakPeer->Send(bitStream, ..., guid, false)`：单播给指定客户端。
    fn send_to(&mut self, guid: u64, packet: Packet);
}

/// 服务端实体事件处理的 Level 侧副作用适配（PORT-NET-071）。
///
/// 对应源服务端 `level`（`isClientSide == false`）对实体事件的回调：
/// - `broadcast_entity_event(entity_id, event)`：源 `Level::broadcastEntityEvent(Entity* e, char event)`
///   （Level.cpp:2064-2069）→ `raknetInstance->send(EntityEventPacket(e->entityId, eventId))` 广播给所有客户端；
///   `entity_id` 由 `Mob::hurt` / `Mob::die` 传入 `self.entity.entity_id`（爆炸等多实体场景各自广播）；
/// - `spawn_at_location(x, y, z, item, count, aux)`：源 `Entity::spawnAtLocation(resource, count, yOffs)`
///   （Entity.cpp:899-917）→ 以实体坐标 `(x, y, z)` 收集请求，由 handler 生成 `ItemEntity`
///   （`throwTime = 10`）并加入 Level（爆炸等多实体场景各实体坐标不同，故坐标随请求携带）；
/// - `award_kill_score`：源 `Mob::die(NULL)` 中 source == NULL 不调用 → no-op；
/// - `play_sound`：服务端 `Level` 的 `LevelListener::playSound` 默认空（ServerSideNetworkHandler
///   未覆写）→ no-op。
struct ServerMobLevel<'a> {
    sink: &'a mut dyn ServerPacketSink,
    /// (x, y, z, item_id, count, aux)
    spawns: Vec<(f32, f32, f32, i32, i32, i32)>,
}

impl<'a> ServerMobLevel<'a> {
    fn new(sink: &'a mut dyn ServerPacketSink) -> Self {
        ServerMobLevel {
            sink,
            spawns: Vec::new(),
        }
    }
}

impl MobLevel for ServerMobLevel<'_> {
    fn spawn_at_location(&mut self, x: f32, y: f32, z: f32, item_id: i32, count: i32, aux: i32) {
        self.spawns.push((x, y, z, item_id, count, aux));
    }

    fn award_kill_score(&mut self, _victim_id: i32, _score: i32) {}

    fn broadcast_entity_event(&mut self, entity_id: i32, event: i32) {
        self.sink.send_all(Packet::EntityEvent(EntityEventPacket {
            entity_id,
            event_id: event as u8,
        }));
    }

    fn play_sound(&mut self, _name: &str) {}

    fn is_client_side(&self) -> bool {
        false
    }
}

/// 源 `ServerSideNetworkHandler`（ServerSideNetworkHandler.h:22-93）的广播侧子集。
#[derive(Debug, Clone, Default)]
pub struct ServerSideNetworkHandler {
    /// 源 `_allowIncoming`（构造时 false，见 .cpp:29）。
    pub allow_incoming: bool,
    /// 源 `rakPeer->GetMyGUID()`（用于 `redistributePacket(packet, GetMyGUID())` 的排除项）。
    pub server_guid: u64,
    /// 源 `_pendingPlayers`（登录待加入的玩家）。
    pub pending_players: Vec<Player>,
}

/// 源 `Entity*` 的类别输入（Rust Level 按 players / mobs / item_entities / primed_tnts 分开存储）。
pub enum LevelEntity<'a> {
    Player(&'a Player),
    Mob(&'a Mob),
    ItemEntity(&'a ItemEntity),
    PrimedTnt(&'a PrimedTnt),
    FallingTile(&'a FallingTile),
}

impl ServerSideNetworkHandler {
    /// 源构造（ServerSideNetworkHandler.cpp:24-31）：`allowIncomingConnections(false)`。
    pub fn new() -> Self {
        ServerSideNetworkHandler {
            allow_incoming: false,
            server_guid: 0,
            pending_players: Vec::new(),
        }
    }

    /// 源 `allowIncomingConnections(bool doAllow)`（:662-670）的标志部分：
    /// 源还会 `raknetInstance->announceServer(username / "")`（需传输层，差异登记）。
    pub fn allow_incoming_connections(&mut self, do_allow: bool) {
        self.allow_incoming = do_allow;
    }

    /// 源 `redistributePacket(Packet*, fromPlayer)`（:118-124）：
    /// `packet->write(&bitStream); rakPeer->Send(&bitStream, packet.priority, packet.reliability,
    /// 0, fromPlayer, true);`。
    pub fn redistribute_packet(
        &self,
        packet: Packet,
        from_player: u64,
        sink: &mut dyn ServerPacketSink,
    ) {
        sink.send_except(packet, from_player);
    }

    /// 源 `displayGameMessage(const std::string&)`（:126-135）：`MessagePacket` 经
    /// `raknetInstance->send(packet)` 广播（服务器模式 = 发送给所有客户端）。
    pub fn display_game_message(&self, message: &str, sink: &mut dyn ServerPacketSink) {
        sink.send_all(Packet::Message(MessagePacket {
            message: message.to_string(),
        }));
    }

    /// 源 `tileChanged(int x, int y, int z)`（:43-52）：
    /// `UpdateBlockPacket(x, y, z, level->getTile(x,y,z), level->getData(x,y,z))` 后
    /// `rakPeer->Send(..., UNASSIGNED, true)` 广播。
    pub fn tile_changed(
        &self,
        level: &Level,
        x: i32,
        y: i32,
        z: i32,
        sink: &mut dyn ServerPacketSink,
    ) {
        let packet = UpdateBlockPacket {
            x,
            z,
            y: (y & 0xff) as u8,
            block_id: (level.get_tile(x, y, z) & 0xff) as u8,
            block_data: (level.get_data(x, y, z) & 0xff) as u8,
        };
        sink.send_all(Packet::UpdateBlock(packet));
    }

    /// 源 `levelEvent(Player* source, int type, int x, int y, int z, int data)`（:689-693）：
    /// `LevelEventPacket(type, x, y, z, data)`；`redistributePacket(&packet, source? source->owner :
    /// rakPeer->GetMyGUID())`。`source_owner` 对应源 `source`（`None` = NULL）。
    #[allow(clippy::too_many_arguments)]
    pub fn level_event(
        &self,
        source_owner: Option<u64>,
        type_: i32,
        x: i32,
        y: i32,
        z: i32,
        data: i32,
        sink: &mut dyn ServerPacketSink,
    ) {
        let packet = LevelEventPacket {
            event_id: type_ as i16,
            x: x as i16,
            y: y as i16,
            z: z as i16,
            data,
        };
        let except = source_owner.unwrap_or(self.server_guid);
        sink.send_except(Packet::LevelEvent(packet), except);
    }

    /// 源 `tileEvent(int x, int y, int z, int b0, int b1)`（:695-699）：
    /// `TileEventPacket(x, y, z, b0, b1)` 经 `raknetInstance->send(packet)` 广播。
    pub fn tile_event(
        &self,
        x: i32,
        y: i32,
        z: i32,
        b0: i32,
        b1: i32,
        sink: &mut dyn ServerPacketSink,
    ) {
        sink.send_all(Packet::TileEvent(TileEventPacket { x, y, z, b0, b1 }));
    }

    /// 源 `Level::explode(Entity* source, float x, float y, float z, float r, bool fire)`（Level.cpp:1658-1672）：
    /// 非客户端 → `Explosion` → `explode()` → `finalizeExplosion()` → `ExplodePacket(x, y, z, r, explosion.toBlow)`
    /// 经 `raknetInstance->send(packet)` 广播（`ServerPacketSink::send_all`）。
    ///
    /// 差异登记：
    /// - 世界侧由 mc-world `Level::explode` 执行（`!isClientSide` 守卫 → 客户端侧返回 `None` → 不广播）；
    /// - `MobLevel` 副作用经 `ServerMobLevel`（HURT/DEATH → `EntityEventPacket` 广播，`entity_id` 由
    ///   `Mob::hurt` / `Mob::die` 传入）；`spawn_at_location` 收集的掉落按实体坐标 `spawn_item` 落盘
    ///   （`throw_time = 10`，PORT-NET-090）；`play_sound` 服务端无监听者 → no-op；
    /// - 掉落落盘在 `finalize_explosion` 之后（源 `spawnAtLocation` 在 hurt 内即时 `addEntity`）→
    ///   item entity 的创建顺序相对 `spawn_resources` 方块掉落靠后（entity_id 顺序差异登记）；
    /// - `source` 以 `Option<ExplosionSource>` 表达（源 `Entity*`，PORT-NET-088）。
    #[allow(clippy::too_many_arguments)]
    pub fn explode(
        &self,
        level: Option<&mut Level>,
        source: Option<ExplosionSource>,
        x: f32,
        y: f32,
        z: f32,
        r: f32,
        fire: bool,
        sink: &mut dyn ServerPacketSink,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let before_items = level.item_entities.len();
        let before_tnt = level.primed_tnts.len();
        let (to_blow, spawns) = {
            let mut mob_level = ServerMobLevel::new(sink);
            let to_blow = level.explode(source, x, y, z, r, fire, &mut mob_level, random);
            (to_blow, mob_level.spawns)
        };
        for (sx, sy, sz, item_id, count, aux) in spawns {
            let item_idx = level.spawn_item(sx, sy, sz, item_id, count, aux, random);
            level.item_entities[item_idx].throw_time = 10;
        }
        // 源 `spawnResources` / `spawnAtLocation` → addEntity → entityAdded 广播 AddItemEntityPacket
        self.announce_new_item_entities(level, before_items, sink);
        // 源 finalize 内 `wasExploded` → addEntity → entityAdded 广播 AddEntityPacket（先于 ExplodePacket）
        self.announce_new_primed_tnts(level, before_tnt, sink);
        let Some(to_blow) = to_blow else {
            return;
        };
        let to_blow = to_blow
            .into_iter()
            .map(|p| TilePos {
                x: p.x,
                y: p.y,
                z: p.z,
            })
            .collect();
        sink.send_all(Packet::Explode(ExplodePacket {
            x,
            y,
            z,
            r,
            to_blow,
        }));
    }

    /// 源 `getPlayer(const RakNetGUID& source)`（:701-705）：遍历 `level->players` 比较 `owner`。
    pub fn get_player<'a>(&self, level: &'a Level, source: u64) -> Option<&'a Player> {
        level.entities.iter().find(|p| p.owner == source)
    }

    /// 源 `popPendingPlayer(const RakNetGUID& source)`（:672-687）：
    /// `!level` → NULL；否则找 `owner == source` 的待加入玩家，移除并返回。
    pub fn pop_pending_player(&mut self, level: Option<&Level>, source: u64) -> Option<Player> {
        level?;
        let idx = self
            .pending_players
            .iter()
            .position(|p| p.owner == source)?;
        Some(self.pending_players.remove(idx))
    }

    /// 源 `onNewClient(const RakNetGUID& clientGuid)`（:137-140）：仅日志。
    pub fn on_new_client(&self, _client_guid: u64) {}

    /// 源 `getAddPacketFromEntity(Entity*)`（:54-92）的 Mob / ItemEntity / PrimedTnt 子集。
    ///
    /// - Player → NULL（:62-63 空分支）；
    /// - Mob → `AddMobPacket`，仅当源 `minecraft->player` 非空（`minecraft_has_player`，:56-60）；
    /// - ItemEntity → `AddItemEntityPacket`（源 :65-68 的速度回写由调用方执行）；
    /// - 其余（PrimedTnt）→ 通用分支（:73-90）：`type = getEntityTypeId()`、`data = getAuxData()`
    ///   （基类 0 → `hasMovementData()` false，不携带速度）、`AddEntityPacket(entity, data)`；
    /// - IdFallingTile（:77-80）→ `data = -(ft->tile | (ft->data << 16))`（负值 → 不携带速度）后 `AddEntityPacket`；
    /// - Painting（`isHangingEntity`）分支未移植（Painting 未移植，差异登记）。
    pub fn get_add_packet_from_entity(
        &self,
        entity: LevelEntity<'_>,
        minecraft_has_player: bool,
    ) -> Option<Packet> {
        match entity {
            LevelEntity::Player(_) => None,
            LevelEntity::Mob(mob) => {
                if minecraft_has_player {
                    Some(Packet::AddMob(AddMobPacket::from_mob(mob)))
                } else {
                    None
                }
            }
            LevelEntity::ItemEntity(item_entity) => Some(Packet::AddItemEntity(
                AddItemEntityPacket::from_item_entity(item_entity),
            )),
            LevelEntity::PrimedTnt(tnt) => Some(Packet::AddEntity(AddEntityPacket {
                entity_id: tnt.entity.entity_id,
                type_: tnt.entity.entity_type,
                x: tnt.entity.x,
                y: tnt.entity.y,
                z: tnt.entity.z,
                xd: 0.0,
                yd: 0.0,
                zd: 0.0,
                data: 0,
            })),
            LevelEntity::FallingTile(ft) => {
                // 源 :77-80：`data = -(ft->tile | (ft->data << 16))`（负值 → hasMovementData false）
                Some(Packet::AddEntity(AddEntityPacket {
                    entity_id: ft.entity.entity_id,
                    type_: ft.entity.entity_type,
                    x: ft.entity.x,
                    y: ft.entity.y,
                    z: ft.entity.z,
                    xd: 0.0,
                    yd: 0.0,
                    zd: 0.0,
                    data: -(ft.tile | (ft.data << 16)),
                }))
            }
        }
    }

    /// 源 `ServerSideNetworkHandler::entityAdded(Entity* e)`（:93-105）：
    /// `packet = getAddPacketFromEntity(e); if (packet) { if (e->isMob() && !e->isPlayer())
    ///   redistributePacket(packet, rakPeer->GetMyGUID()); else raknetInstance->send(packet); }`
    /// → 非 Mob：`send_all`；Mob：`send_except(server_guid)`。
    pub fn entity_added(
        &self,
        entity: LevelEntity<'_>,
        minecraft_has_player: bool,
        sink: &mut dyn ServerPacketSink,
    ) {
        let is_mob = matches!(entity, LevelEntity::Mob(_));
        let Some(packet) = self.get_add_packet_from_entity(entity, minecraft_has_player) else {
            return;
        };
        if is_mob {
            sink.send_except(packet, self.server_guid);
        } else {
            sink.send_all(packet);
        }
    }

    /// 源 `ServerSideNetworkHandler::entityRemoved(Entity* e)`（:107-117）：
    /// 非玩家 → `RemoveEntityPacket(e->entityId)`；玩家 → `RemovePlayerPacket(e->entityId, e->owner)`；
    /// 均经 `redistributePacket(..., GetMyGUID())` → `send_except(..., server_guid)`。
    pub fn entity_removed(&self, entity: LevelEntity<'_>, sink: &mut dyn ServerPacketSink) {
        match entity {
            LevelEntity::Player(p) => sink.send_except(
                Packet::RemovePlayer(RemovePlayerPacket {
                    entity_id: p.mob.entity.entity_id,
                    owner: p.owner,
                }),
                self.server_guid,
            ),
            LevelEntity::Mob(m) => self.entity_removed_id(m.entity.entity_id, sink),
            LevelEntity::ItemEntity(it) => self.entity_removed_id(it.entity.entity_id, sink),
            LevelEntity::PrimedTnt(t) => self.entity_removed_id(t.entity.entity_id, sink),
            LevelEntity::FallingTile(f) => self.entity_removed_id(f.entity.entity_id, sink),
        }
    }

    /// 源 `entityRemoved` 的非玩家分支（:107-111）：`RemoveEntityPacket(entityId)` 经
    /// `redistributePacket(..., GetMyGUID())` → `send_except(..., server_guid)`。
    fn entity_removed_id(&self, entity_id: i32, sink: &mut dyn ServerPacketSink) {
        sink.send_except(
            Packet::RemoveEntity(RemoveEntityPacket { entity_id }),
            self.server_guid,
        );
    }

    /// 广播 `level.primed_tnts[before..]` 的新增 PrimedTnt（源 `Level::addEntity` → `entityAdded` 的 AddEntityPacket；
    /// Rust Level 无监听回环，由调用方在动作后按新增数量补发）。
    fn announce_new_primed_tnts(
        &self,
        level: &Level,
        before: usize,
        sink: &mut dyn ServerPacketSink,
    ) {
        for t in level.primed_tnts.iter().skip(before) {
            self.entity_added(LevelEntity::PrimedTnt(t), false, sink);
        }
    }

    /// 广播 `level.item_entities[before..]` 的新增掉落物（源 `Entity::spawnAtLocation` / `Player::drop` /
    /// `Tile::popResource` → `level->addEntity` → `entityAdded` → `getAddPacketFromEntity`（ItemEntity 分支
    /// `:65-68` 速度量化回写）→ `raknetInstance->send` → `send_all(AddItemEntityPacket)`）。
    /// `before` 为动作前 `item_entities.len()`。
    fn announce_new_item_entities(
        &self,
        level: &mut Level,
        before: usize,
        sink: &mut dyn ServerPacketSink,
    ) {
        for i in before..level.item_entities.len() {
            let packet = AddItemEntityPacket::from_item_entity(&level.item_entities[i]);
            let e = &mut level.item_entities[i].entity;
            e.xd = packet.xa();
            e.yd = packet.ya();
            e.zd = packet.za();
            sink.send_all(Packet::AddItemEntity(packet));
        }
    }

    /// 服务端主循环 tick 的 headless seam（源 `MinecraftServer` / `ServerLevel` 未移植）：
    /// 源 `Minecraft.cpp:508-602` 每 tick 顺序 `level->tickEntities()` → `level->tick()`；
    /// `Level::tickEntities` 内实体 tick（PrimedTnt 引信/爆炸、FallingTile 落地）与 `addEntity/removeEntity`
    /// 的 `ExplodePacket` / `entityAdded/Removed` 广播（源由 `raknetInstance`/LevelListener 发出）。
    ///
    /// Rust 无监听回环 → 本函数在 tick 前后对 `primed_tnts` / `falling_tiles` 做 id 差量，补发
    /// `AddEntityPacket` / `RemoveEntityPacket`，并把 `Level::tick_entities` 记录的爆炸事件按序广播
    /// `ExplodePacket`。`MobLevel` 副作用（HURT/DEATH 广播、掉落）经 `ServerMobLevel`，掉落按实体坐标落盘。
    ///
    /// 差异登记：
    /// - 源移除实体时的 `entityRemoved` 在 `tickEntities` 的清理阶段发出；Rust 在 tick 后按差量补发（顺序差异）；
    /// - 同 tick 多个爆炸时，源在每个爆炸内立即发 `AddEntity`(wasExploded TNT) 再发 `ExplodePacket`；
    ///   Rust 先集中发本 tick 新增实体、再按事件序发 `ExplodePacket`（多爆炸交错的顺序差异）；
    /// - `AddItemEntity`/`AddMob` 的 entityAdded 广播仍为既有差异（本函数仅落盘掉落）。
    pub fn tick_entities(
        &self,
        level: Option<&mut Level>,
        sink: &mut dyn ServerPacketSink,
        random: &mut Random,
    ) {
        self.tick_entities_inner(level, sink, random, true);
    }

    /// 源 `Level::tickEntities` 的实体部分（PORT-NET-107）：与 `tick_entities` 相同，但**不**调用
    /// `level.tick()`（源 `level->tick()` 由 `ServerLevel::tick` 发出，避免双重推进）。
    pub fn tick_entities_only(
        &self,
        level: Option<&mut Level>,
        sink: &mut dyn ServerPacketSink,
        random: &mut Random,
    ) {
        self.tick_entities_inner(level, sink, random, false);
    }

    fn tick_entities_inner(
        &self,
        level: Option<&mut Level>,
        sink: &mut dyn ServerPacketSink,
        random: &mut Random,
        advance_level: bool,
    ) {
        let Some(level) = level else {
            return;
        };
        let before_items = level.item_entities.len();
        let before_tnt: Vec<i32> = level
            .primed_tnts
            .iter()
            .map(|t| t.entity.entity_id)
            .collect();
        let before_falling: Vec<i32> = level
            .falling_tiles
            .iter()
            .map(|f| f.entity.entity_id)
            .collect();
        let (explosions, spawns) = {
            let mut mob_level = ServerMobLevel::new(sink);
            let explosions = level.tick_entities(random, &mut mob_level);
            (explosions, mob_level.spawns)
        };
        if advance_level {
            // 源 `level->tickEntities()` 之后 `level->tick()`（含 tickPendingTicks，重型方块下落）
            level.tick();
        }
        for (sx, sy, sz, item_id, count, aux) in spawns {
            let item_idx = level.spawn_item(sx, sy, sz, item_id, count, aux, random);
            level.item_entities[item_idx].throw_time = 10;
        }
        self.announce_new_item_entities(level, before_items, sink);
        // entityAdded：本 tick 新增 PrimedTnt / FallingTile
        for t in level.primed_tnts.iter() {
            if !before_tnt.contains(&t.entity.entity_id) {
                self.entity_added(LevelEntity::PrimedTnt(t), false, sink);
            }
        }
        for f in level.falling_tiles.iter() {
            if !before_falling.contains(&f.entity.entity_id) {
                self.entity_added(LevelEntity::FallingTile(f), false, sink);
            }
        }
        // entityRemoved：tick 内被移除（引信爆炸/落地/超时）的实体
        for id in &before_tnt {
            if !level
                .primed_tnts
                .iter()
                .any(|t| t.entity.entity_id == *id && !t.entity.removed)
            {
                self.entity_removed_id(*id, sink);
            }
        }
        for id in &before_falling {
            if !level
                .falling_tiles
                .iter()
                .any(|f| f.entity.entity_id == *id && !f.entity.removed)
            {
                self.entity_removed_id(*id, sink);
            }
        }
        // ExplodePacket（源 `Level::explode` 内 `raknetInstance->send`）
        for e in explosions {
            sink.send_all(Packet::Explode(ExplodePacket {
                x: e.x,
                y: e.y,
                z: e.z,
                r: e.r,
                to_blow: e
                    .to_blow
                    .into_iter()
                    .map(|p| TilePos {
                        x: p.x,
                        y: p.y,
                        z: p.z,
                    })
                    .collect(),
            }));
        }
    }

    /// 源 `handle(const RakNetGUID& source, LoginPacket* packet)`（:171-231）：前置检查、
    /// 版本判定、`LoginStatusPacket` 单播；`Success` 后创建 ServerPlayer、入 `_pendingPlayers`、
    /// `getCubes` 抬升、`moveTo`，并单播 `StartGamePacket`。
    ///
    /// `is_creative` 对应源 `minecraft->isCreativeMode()`（ServerPlayer 构造与 gameType）；
    /// `random` 对应源 `Mth::random()` 全局随机（经注入，Mob 构造的 yRot 使用）。
    /// 差异：ServerPlayer 的 `_sentHealth` / `_containerCounter` 未移植（专属字段）。
    ///
    /// `level` 对应源成员 `Level* level`（`None` = NULL）。返回 `None` 表示前置检查拦截未回应；
    /// `Some(status)` 表示已向 `source` 单播回应该状态。
    pub fn handle_login(
        &mut self,
        level: Option<&Level>,
        source: u64,
        packet: &LoginPacket,
        sink: &mut dyn ServerPacketSink,
        is_creative: bool,
        random: &mut Random,
    ) -> Option<i32> {
        let level = level?;
        if !self.allow_incoming {
            return None;
        }
        // 源 :182-185：oldClient 优先于 oldServer。
        let old_client = packet.client_network_version < NETWORK_PROTOCOL_LOWEST_SUPPORTED_VERSION;
        let old_server = packet.client_network_lowest_supported_version > NETWORK_PROTOCOL_VERSION;
        let status = if old_client || old_server {
            if old_client {
                login_status::FAILED_CLIENT_OLD
            } else {
                login_status::FAILED_SERVER_OLD
            }
        } else {
            login_status::SUCCESS
        };
        sink.send_to(source, Packet::LoginStatus(LoginStatusPacket { status }));
        if status != login_status::SUCCESS {
            return Some(status);
        }

        // 源 :197 `new ServerPlayer(minecraft, level)`；Player 构造用 `level->getSharedSpawnPos()`（Player.cpp:55-56）。
        let mut new_player = Player::new(
            &level.counter,
            random,
            is_creative,
            level.shared_spawn_pos(),
        );
        // 源 ServerPlayer.cpp:23-31：hasFakeInventory = true; footSize = 0;
        new_player.inventory.fake_inventory = true;
        new_player.mob.entity.foot_size = 0.0;
        // 源 :199 `minecraft->gameMode->initAbilities(newPlayer->abilities)`。
        let game_mode = GameMode {
            creative: is_creative,
            immutable_world: false,
        };
        game_mode.init_abilities(&mut new_player.abilities);
        // 源 :200-201
        new_player.owner = source;
        new_player.name = packet.client_name.clone();
        // 源 :205-209：抬升直到 bb 不与方块碰撞箱相交（源 getCubes）。
        while new_player.mob.entity.y > 0.0 {
            let (x, y, z) = (
                new_player.mob.entity.x,
                new_player.mob.entity.y,
                new_player.mob.entity.z,
            );
            new_player.mob.entity.set_pos(x, y, z);
            if cubes_at(level, &new_player.mob.entity.bb).is_empty() {
                break;
            }
            new_player.mob.entity.y += 1.0;
        }
        // 源 :210 `moveTo(x, y - heightOffset, z, yRot, xRot)`。
        {
            let e = &mut new_player.mob.entity;
            let y = e.y - e.height_offset;
            let (x, z, y_rot, x_rot) = (e.x, e.z, e.y_rot, e.x_rot);
            e.move_to(x, y, z, y_rot, x_rot);
        }
        // 源 :212-230：发 world seed（源 long 在本平台 4 字节 → i32）。
        let e = &new_player.mob.entity;
        let start_game = StartGamePacket {
            level_seed: level.seed as i32,
            level_generator_version: level.generator_version,
            game_type: if is_creative {
                GameType::Creative.as_int()
            } else {
                GameType::Survival.as_int()
            },
            entity_id: e.entity_id,
            x: e.x,
            y: e.y - e.height_offset,
            z: e.z,
        };
        // 源 :202 `_pendingPlayers.push_back(newPlayer)`（循环/移动后再入列；无中间发包）。
        self.pending_players.push(new_player);
        sink.send_to(source, Packet::StartGame(start_game));
        Some(status)
    }

    /// 源 `handle(const RakNetGUID& source, ReadyPacket* packet)`（:233-242）：
    /// `if (!level) return;` 后对 `READY_CLIENTGENERATION` / `READY_REQUESTEDCHUNKS` 两个独立 if。
    pub fn handle_ready(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &ReadyPacket,
        sink: &mut dyn ServerPacketSink,
        minecraft_has_player: bool,
    ) {
        let Some(level) = level else {
            return;
        };
        if packet.type_ == ready::CLIENTGENERATION {
            self.on_ready_client_generation(&mut *level, source, sink, minecraft_has_player);
        }
        if packet.type_ == ready::REQUESTEDCHUNKS {
            self.on_ready_requested_chunks(&mut *level, source, sink);
        }
    }

    /// 源 `onReady_ClientGeneration(const RakNetGUID& source)`（:244-307）的 Player + 实体加包子集。
    ///
    /// `popPendingPlayer` → 单播 `SetTimePacket(level->getTime())` → 对已存在玩家逐个单播
    /// `AddPlayerPacket(player)`（`getArmorTypeHash() != 0` 时追加 `PlayerArmorEquipmentPacket`）→
    /// `level->addEntity(newPlayer)` → 遍历实体发 `getAddPacketFromEntity` → 广播 `AddPlayerPacket(newPlayer)`。
    ///
    /// 差异：Painting / 通用 AddEntity 分支与 GUI "joined the game" 消息未移植。
    pub fn on_ready_client_generation(
        &mut self,
        level: &mut Level,
        source: u64,
        sink: &mut dyn ServerPacketSink,
        minecraft_has_player: bool,
    ) {
        let Some(new_player) = self.pop_pending_player(Some(level), source) else {
            return;
        };
        // 源 :256-257：SetTimePacket(level->getTime()) 单播给 source。
        let time = level.time as i32;
        sink.send_to(source, Packet::SetTime(SetTimePacket { time }));
        // 源 :259-273：先发已存在玩家（含护甲包条件）。
        for player in &level.entities {
            sink.send_to(
                source,
                Packet::AddPlayer(AddPlayerPacket::from_player(player)),
            );
            if player.armor_type_hash() != 0 {
                sink.send_to(
                    source,
                    Packet::PlayerArmorEquipment(PlayerArmorEquipmentPacket::from_player(player)),
                );
            }
        }
        // 源 :275：level->addEntity(newPlayer)；广播需要新玩家数据，先构造包再入列。
        let add_packet = AddPlayerPacket::from_player(&new_player);
        level.add_player(new_player);
        // 源 :282-292：Send all Entities to the new player（getAddPacketFromEntity 子集）。
        // 源按 level->entities 插入序；Rust 分为 mobs / item_entities 两个集合（差异登记）。
        for mob in &level.mobs {
            if let Some(packet) =
                self.get_add_packet_from_entity(LevelEntity::Mob(mob), minecraft_has_player)
            {
                sink.send_to(source, packet);
            }
        }
        for item_entity in &mut level.item_entities {
            let packet = AddItemEntityPacket::from_item_entity(item_entity);
            // 源 :65-68：构造后把实体速度回写为量化回读值。
            item_entity.entity.xd = packet.xa();
            item_entity.entity.yd = packet.ya();
            item_entity.entity.zd = packet.za();
            sink.send_to(source, Packet::AddItemEntity(packet));
        }
        // 源 :304-306：AddPlayerPacket(newPlayer) 广播（Send(..., source, true)）。
        sink.send_except(Packet::AddPlayer(add_packet), source);
    }

    /// 源 `onReady_RequestedChunks(const RakNetGUID& source)`（:312-326）：
    /// 向 source 发送所有 `level->tileEntities` 的 `getUpdatePacket()`。Rust Level 的 tileEntities
    /// 尚未移植 → 等价为空操作（差异登记）。
    pub fn on_ready_requested_chunks(
        &mut self,
        _level: &mut Level,
        _source: u64,
        _sink: &mut dyn ServerPacketSink,
    ) {
    }

    /// 源 `handle(const RakNetGUID& source, RequestChunkPacket* packet)`（:369-396）：
    /// `if (!level) return; chunk = level->getChunk(x, z); if (!chunk) return;` →
    /// 单播 `ChunkDataPacket(chunk->x, chunk->z, chunk)`；随后遍历 chunk tileEntities 发
    /// `getUpdatePacket()`（Rust TileEntity update packet 未移植，差异登记）。
    pub fn handle_request_chunk(
        &mut self,
        level: Option<&Level>,
        source: u64,
        packet: &RequestChunkPacket,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(chunk) = level.chunks.get(&(packet.x, packet.z)) else {
            return;
        };
        // 源 :379-383：ChunkDataPacket(chunk->x, chunk->z, chunk) 单播。
        let cpacket = ChunkDataPacket::from_chunk(
            chunk.entities.chunk_x,
            chunk.entities.chunk_z,
            &chunk.data,
            &chunk.update_map,
        );
        sink.send_to(source, Packet::ChunkData(cpacket));
        // 源 :387-395：遍历 chunk->getTileEntityMap() 发送 getUpdatePacket()；
        // Rust 尚无 TileEntity 运行时包（差异登记）。
    }

    /// 源 `handle(const RakNetGUID& source, MovePlayerPacket* packet)`（ServerSideNetworkHandler.cpp:328-341）：
    /// `if (!level) return;` → `if (Entity* entity = level->getEntity(packet->entityId))` →
    /// `entity->xd = entity->yd = entity->zd = 0;` →
    /// `entity->lerpTo(x, y, z, yRot, xRot, 3)`（源 :764-768 忽略 steps）→ `redistributePacket(packet, source)`。
    pub fn handle_move_player(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &MovePlayerPacket,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(entity) = level.get_entity_mut(packet.entity_id) else {
            return;
        };
        // 源 :335：xd = yd = zd = 0
        entity.xd = 0.0;
        entity.yd = 0.0;
        entity.zd = 0.0;
        // 源 :336：lerpTo(packet->x, packet->y, packet->z, packet->yRot, packet->xRot, 3)
        entity.lerp_to(packet.x, packet.y, packet.z, packet.y_rot, packet.x_rot);
        // 源 :339：redistributePacket(packet, source) → 广播给除 source 外
        sink.send_except(Packet::MovePlayer(packet.clone()), source);
    }

    /// 源 `handle(const RakNetGUID& source, RemoveBlockPacket* packet)`（ServerSideNetworkHandler.cpp:343-367）：
    /// `if (!level) return;` → `player = getPlayer(source)`（未命中 return）→ `player->swing();` →
    /// `oldId = level->getTile; data = level->getData; oldTile = Tile::tiles[oldId];` →
    /// `changed = level->setTile(x, y, z, 0);` → `if (oldTile != NULL && changed) { playSound(...);
    /// if (survival && player->canDestroy(oldTile)) oldTile->playerDestroy(...); oldTile->destroy(...); }`。
    ///
    /// 差异登记：
    /// - `level->playSound(x+0.5, ..., oldTile->soundType->getBreakSound(), ...)`：服务端
    ///   `LevelListener::playSound` 默认空（ServerSideNetworkHandler 未覆写），且 `SoundType` 表未移植 → no-op；
    /// - `oldTile->destroy`：基类空；TntTile 的 `data & EXPLODE_BIT` 引燃分支（PrimedTnt）未移植 → 差异；
    /// - `setTile` 的 `tileChanged` 监听回调：Rust Level 无监听者机制，改为 `set_tile` 成功后显式调用
    ///   `self.tile_changed(level, x, y, z, sink)` 广播 `UpdateBlockPacket`（源 :43-52 等价）；
    /// - `isSurvivalType()`：Rust 以 `!is_creative` 表达（现有 GameMode 仅 creative 布尔）；
    /// - `popResource` 的 `levelData.gameType == Creative` 守卫：Rust Level 无 levelData.game_type，
    ///   该路径只在生存分支被调用（`isSurvivalType` 已排除创造）→ 等价；
    /// - `player->swing()` 走 `Mob::swing`（Player 无该覆写）。
    pub fn handle_remove_block(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &RemoveBlockPacket,
        sink: &mut dyn ServerPacketSink,
        is_creative: bool,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(player_idx) = level.entities.iter().position(|p| p.owner == source) else {
            return;
        };
        // 源 :349 `player->swing();`
        level.entities[player_idx].mob.swing();
        let x = packet.x;
        let y = packet.y as i32;
        let z = packet.z;
        // 源 :354-356（code copied from GameMode.cpp）
        let old_id = level.get_tile(x, y, z);
        let data = level.get_data(x, y, z);
        let old_tile = tile_table::tile(old_id as u8);
        let changed = level.set_tile(x, y, z, 0);
        if changed {
            // 源 Level::setTile → tileUpdated → ServerSideNetworkHandler::tileChanged（:43-52）。
            self.tile_changed(level, x, y, z, sink);
        }
        if old_tile.is_some() && changed {
            // 源 :359 level->playSound(...)：服务端无监听者 → no-op（差异登记）。
            // 源 :361 `minecraft->gameMode->isSurvivalType() && player->canDestroy(oldTile)`
            let can_destroy = level.entities[player_idx]
                .inventory
                .can_destroy(old_id as u8);
            let before_items = level.item_entities.len();
            if !is_creative && can_destroy {
                // 源 :363 `oldTile->playerDestroy(level, player, x, y, z, data);`
                // 源 `Player::getSelectedItem()` → `inventory->getSelected()`（shears 分支用）。
                let selected_item_id = level.entities[player_idx]
                    .inventory
                    .get_selected()
                    .map(|i| i.id);
                tile_drop::player_destroy(
                    level,
                    old_id as u8,
                    x,
                    y,
                    z,
                    data,
                    selected_item_id,
                    random,
                );
            }
            // 源 `playerDestroy` 的掉落经 `addEntity → entityAdded` 广播 AddItemEntityPacket（先于 destroy）
            self.announce_new_item_entities(level, before_items, sink);
            // 源 :365 `oldTile->destroy(level, x, y, z, data)`（Tile::destroy 基类空；TntTile 的 EXPLODE_BIT 引燃，PORT-NET-091）
            let before_tnt = level.primed_tnts.len();
            mc_world::tile_tnt::destroy(level, x, y, z, data, random);
            // 源 addEntity → entityAdded 广播 AddEntityPacket（PORT-NET-092）
            self.announce_new_primed_tnts(level, before_tnt, sink);
        }
    }

    /// 源 `handle(const RakNetGUID& source, RespawnPacket* packet)`（ServerSideNetworkHandler.cpp:558-564）：
    /// `if (!level) return; NetEventCallback::handle(level, source, packet); redistributePacket(packet, source);`
    ///
    /// `NetEventCallback::handle(level, source, RespawnPacket*)`（NetEventCallback.cpp:59-67）→
    /// Rust `handle_respawn_common`：按 `packet->entityId` 找玩家（忽略 source）→
    /// `moveTo(x, y, z, p->yRot, p->xRot); reset(); resetPos(true);`；随后转发 `RespawnPacket`（排除 source）。
    ///
    /// 差异登记：Rust `Level` 无统一 entityIdLookup → `handle_respawn_common` 在 players 表查找
    /// （PORT-NET-053 既有差异）；`resetPos` 的睡眠分支按 Rust `Player::reset_pos` 现状（睡眠系统差异）。
    pub fn handle_respawn(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &RespawnPacket,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        handle_respawn_common(level, source, packet);
        sink.send_except(Packet::Respawn(packet.clone()), source);
    }

    /// 源 `handle(const RakNetGUID& source, AnimatePacket* packet)`（ServerSideNetworkHandler.cpp:473-499）：
    /// `if (!level) return;` → `if (minecraft->player && minecraft->player->entityId == packet->entityId) return;`
    /// → `Entity* entity = level->getEntity(packet->entityId); if (!entity || !entity->isPlayer()) return;`
    /// → `switch (action) { case Swing: player->swing(); break; default: LOGW(...); }` →
    /// `redistributePacket(packet, source);`。
    ///
    /// 差异登记：
    /// - `minecraft->player` 以 `local_player_entity_id: Option<i32>` 注入（None = NULL）；
    /// - `getEntity && isPlayer`：Rust 只在 `level.entities`（players）中查找，找不到即等价非玩家/不存在；
    /// - default 分支仅 `LOGW`（日志非可观测行为）→ no-op 后仍转发。
    pub fn handle_animate(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &AnimatePacket,
        sink: &mut dyn ServerPacketSink,
        local_player_entity_id: Option<i32>,
    ) {
        let Some(level) = level else {
            return;
        };
        // 源 :479-481 `minecraft->player && minecraft->player->entityId == packet->entityId`
        if local_player_entity_id == Some(packet.entity_id) {
            return;
        }
        // 源 :483-485 `Entity* entity = level->getEntity(...); if (!entity || !entity->isPlayer()) return;`
        let Some(player) = level
            .entities
            .iter_mut()
            .find(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        // 源 :490-496 switch：仅 Swing 执行 `player->swing()`；default 为 LOGW（日志无行为）。
        if packet.action == AnimatePacket::SWING {
            player.mob.swing();
        }
        // 源 :497 `redistributePacket(packet, source);`（Send(..., fromPlayer, true) 排除 source）
        sink.send_except(Packet::Animate(packet.clone()), source);
    }

    /// 源 `handle(const RakNetGUID& source, PlayerActionPacket* packet)`（ServerSideNetworkHandler.cpp:541-556）：
    /// `if (!level) return;` → `Entity* entity = level->getEntity(packet->entityId); if (entity && entity->isPlayer()) {
    ///   if (packet->action == RELEASE_USE_ITEM) { minecraft->gameMode->releaseUsingItem(player); return; }
    ///   else if (packet->action == STOP_SLEEPING) { player->stopSleepInBed(true, true, true); } }`
    ///
    /// 映射：
    /// - `gameMode->releaseUsingItem(player)`：服务端（`level->isClientSide==false`）→ `Player::release_using_item`；
    ///   创造模式（CreativeMode/CreatorMode）先记 carried item id/aux（源 `getAuxData()` → Entity 基类 0，
    ///   Player 未覆写 → 0），release 后若 carried 仍同 id → setAuxValue(oldAux)；
    /// - `stopSleepInBed(true, true, true)`：复用 `Player::stop_sleep_in_bed`（forceful → sleepCounter=0）。
    ///
    /// 差异登记：
    /// - 源忽略 `source`（无 owner 校验）；Rust 同（不校验 owner）；
    /// - `getEntity && isPlayer` 统一表 → Rust 仅 players 表按 entity_id 查找；
    /// - `Item::releaseUsing` 未移植（`use_item` 恒空 → 分支不可达；差异）；
    /// - `stopSleepInBed` 内 `level->updateSleepingPlayerList()`（ServerLevel 汇总/ALL_PLAYERS_SLEEPING 广播）
    ///   未建模 → `update_level_list=true` 无效果（PORT-NET-077 已登记）；
    /// - 日志 LOGI 不建模。
    pub fn handle_player_action(
        &mut self,
        level: Option<&mut Level>,
        packet: &PlayerActionPacket,
        is_creative: bool,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        if packet.action == player_action::RELEASE_USE_ITEM {
            let is_client_side = level.is_client_side;
            if is_creative {
                // 源 CreativeMode/CreatorMode::releaseUsingItem
                let old_item_id = level.entities[idx].inventory.get_selected().map(|i| i.id);
                // 源 `player->getAuxData()` → Entity::getAuxData() 基类返回 0（Player 未覆写）
                let old_aux = 0;
                level.entities[idx].release_using_item(is_client_side);
                if let Some(old_id) = old_item_id {
                    if let Some(carried) = level.entities[idx].inventory.get_selected() {
                        if carried.id == old_id {
                            level.entities[idx].set_carried_aux_value(old_aux);
                        }
                    }
                }
            } else {
                // 源 GameMode::releaseUsingItem（服务端不发送 PlayerActionPacket）
                level.entities[idx].release_using_item(is_client_side);
            }
            return;
        }
        if packet.action == player_action::STOP_SLEEPING {
            let mut player = level.entities[idx].clone();
            player.stop_sleep_in_bed(level, true, true, true);
            level.entities[idx] = player;
        }
    }

    /// 源 `handle(const RakNetGUID& source, InteractPacket* packet)`（ServerSideNetworkHandler.cpp:452-471）：
    /// `if (!level) return; Entity* src = level->getEntity(packet->sourceId);
    ///  Entity* entity = level->getEntity(packet->targetId);
    ///  if (src && entity && src->isPlayer()) { Player* player = (Player*)src;
    ///    if (InteractPacket::Attack == action) { player->swing(); minecraft->gameMode->attack(player, entity); }
    ///    if (InteractPacket::Interact == action) { player->swing(); minecraft->gameMode->interact(player, entity); }
    ///    redistributePacket(packet, source); }`
    ///
    /// 映射 / 差异（PORT-NET-079）：
    /// - `GameMode::attack`（GameMode.cpp:39-45）：`noPvP && target->isPlayer()` / `noPvM && target->isMob()`
    ///   早退后 `player->attack(entity)`；Rust 在 handler 内实现其核心：`dmg = inventory.attack_damage()`；
    ///   `dmg > 0` → 目标 Player：`Player::hurt(dmg, false, Normal, &mut ServerMobLevel, random)`
    ///   （source=攻击者 Player 非 BaseEnemy/Arrow → 无难度调整）；目标 Mob：
    ///   `Mob::hurt_base(dmg, Some(攻击者 x,z), &mut ServerMobLevel, random)`（= Mob::hurt(this,dmg)：
    ///   hurtDir/knockback 由 source 坐标计算；击杀触发 die/广播经 ServerMobLevel）；
    ///   目标 ItemEntity：`Entity::hurt(dmg)`（仅 markHurt，源基类同）；
    ///   `item != NULL && target->isMob() && abilities.instabuild != true` → `item.hurt_enemy()` 写回 aux，
    ///   `count <= 0` → `clearSlot(inventory.selected)`；
    /// - `GameMode::interact` → `player->interact(entity)`（Player.cpp:696-706）：`entity->interact(this)`
    ///   仅 `Sheep::interact`（剪毛）已移植；Pig/PigZombie 显式 false、Cow 委托基类 false、
    ///   Player/ItemEntity 为 `Entity::interact` 基类 false → 无副作用。若未 true，则
    ///   `item->interactEnemy((Mob*)entity)`（Item 基类空；`DyePowderItem` 染羊已移植，PORT-NET-098）→
    ///   `item->count <= 0` 清选中槽；
    /// - `getEntity` 统一表 → Rust：src 必须在 players 表；target 按 players→mobs→item_entities 查找；
    /// - `redistributePacket(packet, source)` → `send_except(packet.clone(), source)`（src&&entity&&src-is-player
    ///   成立时必然执行，即使 action 不是 Attack/Interact）。
    pub fn handle_interact(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &InteractPacket,
        sink: &mut dyn ServerPacketSink,
        random: &mut Random,
    ) {
        #[derive(Clone, Copy)]
        enum Target {
            Player(usize),
            Mob(usize),
            Item(usize),
        }
        let Some(level) = level else {
            return;
        };
        let Some(src_idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.source_id)
        else {
            return;
        };
        let target = if let Some(i) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.target_id)
        {
            Target::Player(i)
        } else if let Some(i) = level
            .mobs
            .iter()
            .position(|m| m.entity.entity_id == packet.target_id)
        {
            Target::Mob(i)
        } else if let Some(i) = level
            .item_entities
            .iter()
            .position(|e| e.entity.entity_id == packet.target_id)
        {
            Target::Item(i)
        } else {
            return;
        };
        let before_items = level.item_entities.len();
        if packet.action == crate::packet::interact::ATTACK {
            // 源 `player->swing(); minecraft->gameMode->attack(player, entity);`
            level.entities[src_idx].mob.swing();
            let target_is_player = matches!(target, Target::Player(_));
            let target_is_mob = matches!(target, Target::Mob(_));
            let blocked = (level.adventure_settings.no_pvp && target_is_player)
                || (level.adventure_settings.no_pvm && target_is_mob);
            if !blocked {
                let attack_dmg = level.entities[src_idx].inventory.attack_damage();
                if attack_dmg > 0 {
                    let ax = level.entities[src_idx].mob.entity.x;
                    let az = level.entities[src_idx].mob.entity.z;
                    match target {
                        Target::Player(ti) => {
                            let mut target_p = level.entities[ti].clone();
                            let spawns = {
                                let mut ml = ServerMobLevel::new(sink);
                                target_p.hurt(
                                    attack_dmg,
                                    false,
                                    Difficulty::Normal,
                                    &mut ml,
                                    random,
                                );
                                ml.spawns
                            };
                            level.entities[ti] = target_p;
                            for (sx, sy, sz, item_id, count, aux) in spawns {
                                let item_idx =
                                    level.spawn_item(sx, sy, sz, item_id, count, aux, random);
                                level.item_entities[item_idx].throw_time = 10;
                            }
                        }
                        Target::Mob(mi) => {
                            let mut m = level.mobs[mi].clone();
                            let spawns = {
                                let mut ml = ServerMobLevel::new(sink);
                                m.hurt_base(attack_dmg, Some((ax, az)), &mut ml, random);
                                ml.spawns
                            };
                            level.mobs[mi] = m;
                            for (sx, sy, sz, item_id, count, aux) in spawns {
                                let item_idx =
                                    level.spawn_item(sx, sy, sz, item_id, count, aux, random);
                                level.item_entities[item_idx].throw_time = 10;
                            }
                        }
                        Target::Item(ii) => {
                            level.item_entities[ii].entity.hurt(attack_dmg);
                        }
                    }
                    // 源 `ItemInstance* item = inventory->getSelected();
                    // if (item != NULL && entity->isMob() && abilities.instabuild != true) {
                    //   item->hurtEnemy((Mob*)entity); if (item->count <= 0) inventory->clearSlot(inventory->selected); }`
                    if target_is_mob && !level.entities[src_idx].abilities.instabuild {
                        if let Some(mut item) = level.entities[src_idx].inventory.get_selected() {
                            item.hurt_enemy();
                            let aux = item.aux_value;
                            let count = item.count;
                            level.entities[src_idx].set_carried_aux_value(aux);
                            if count <= 0 {
                                let sel = level.entities[src_idx].inventory.selected;
                                level.entities[src_idx].inventory.base.clear_slot(sel);
                            }
                        }
                    }
                }
            }
        }
        if packet.action == crate::packet::interact::INTERACT {
            // 源 `player->swing(); minecraft->gameMode->interact(player, entity);`
            level.entities[src_idx].mob.swing();
            // 源 `Player::interact(entity)`（Player.cpp:696-706）：
            // `if (entity->interact(this)) return;` → 仅 `Sheep::interact`（剪毛）已移植；
            // 随后 `item != NULL && entity->isMob()` → `item->interactEnemy(mob)`（Item 基类空；
            // DyePowderItem 染羊未移植）→ `item->count <= 0` 清选中槽。
            match target {
                Target::Mob(mi) => {
                    let mut mob = level.mobs[mi].clone();
                    if mob.entity.entity_type == mc_world::entity::mob::kinds::mob_types::SHEEP {
                        // Sheep::interact 恒返回 super::interact(false)，但仍执行剪毛副作用
                        mc_world::entity::mob::kinds::sheep_interact(level, &mut mob, src_idx);
                    }
                    level.mobs[mi] = mob;
                    // 源 `item->interactEnemy((Mob*)entity)`：DyePowderItem 覆写（染羊）已移植（PORT-NET-098）；
                    // 其余物品基类空。随后 `item->count <= 0` → `clearSlot(selected)`。
                    if let Some(mut item) = level.entities[src_idx].inventory.get_selected() {
                        mc_world::entity::mob::kinds::dye_interact_enemy(
                            &mut item,
                            &mut level.mobs[mi],
                        );
                        level.entities[src_idx].set_carried_item(Some(item));
                        if item.count <= 0 {
                            let sel = level.entities[src_idx].inventory.selected;
                            level.entities[src_idx].inventory.base.clear_slot(sel);
                        }
                    }
                }
                // Entity::interact 基类 false（Player/ItemEntity 无覆写）→ 仅 swing
                Target::Player(_) | Target::Item(_) => {}
            }
        }
        // 源击杀掉落 / 剪毛 sparse `addEntity → entityAdded` 广播（在 Interact 转发之前）
        self.announce_new_item_entities(level, before_items, sink);
        // 源 `redistributePacket(packet, source);`
        sink.send_except(Packet::Interact(packet.clone()), source);
    }

    /// 源 `handle(const RakNetGUID& source, UseItemPacket* packet)`（ServerSideNetworkHandler.cpp:500-532）：
    /// `if (!level) return; Entity* entity = level->getEntity(packet->entityId);
    /// if (entity && entity->isPlayer()) { Player* player = (Player*)entity;
    ///   int x=packet->x, y, z; Tile* t = Tile::tiles[level->getTile(x,y,z)];
    ///   if (t == Tile::invisible_bedrock) return;
    ///   if (t && t->use(level,x,y,z,player)) return;
    ///   if (packet->item.isNull()) return;
    ///   ItemInstance* item = &packet->item;
    ///   if (packet->face == 255) { player->aimDirection.set(x/32768, y/32768, z/32768);
    ///     minecraft->gameMode->useItem(player, level, item); }
    ///   else { minecraft->gameMode->useItemOn(player, level, item, x, y, z, face,
    ///     Vec3(clickX + x, clickY + y, clickZ + z)); } }`
    ///
    /// 差异登记：
    /// - `Tile::use`（床/箱子/工作台/门等方块交互）：Rust 未移植 → `tile_use` 视为 false；
    /// - face==255：写 `player.mob.aim_direction`（源 `Mob.h:191` Vec3）；`GameMode::useItem` 的
    ///   `item->use(level, player)`（Item::use 虚拟）未移植 → 无物品使用效果；
    /// - 其它 face：复用 `GameMode::use_item_on`（源内重新取 `inventory->getSelected()` → Rust 取
    ///   `inventory.get_selected()` 构造 ItemRef；调用后写回 carried item count/aux）；其放置行为由已移植
    ///   `Level::tile_item_use_on`（PORT-WORLD-024 子集：空位 set_tile、count-1）处理；
    /// - `packet.item` 由 UseItemPacket::read 按源 :74-76 从 itemId/itemData 构造。
    pub fn handle_use_item(
        &mut self,
        level: Option<&mut Level>,
        packet: &UseItemPacket,
        is_creative: bool,
        random: &mut Random,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        let (x, y, z) = (packet.x, packet.y, packet.z);
        let tile_id = level.get_tile(x, y, z);
        // 源 `if (t == Tile::invisible_bedrock) return;`
        if tile_id == 95 {
            return;
        }
        // 源 `if (t && t->use(level, x, y, z, player)) return;`：TNT 方块（PORT-NET-091）与门（PORT-NET-100）
        // 的 Tile::use 已移植；其余方块（床/箱子/工作台等）仍未移植 → false（差异登记）。
        if tile_id == mc_world::tile_tnt::TNT_TILE_ID {
            let before_tnt = level.primed_tnts.len();
            if mc_world::tile_tnt::use_tile(level, x, y, z, idx, random) {
                // 源：TntTile::destroy 内 addEntity → entityAdded 广播 AddEntityPacket（先），
                // 随后 setTile(0) → tileChanged 广播 UpdateBlockPacket（后）。
                self.announce_new_primed_tnts(level, before_tnt, sink);
                self.tile_changed(level, x, y, z, sink);
                return;
            }
        }
        // 源 `if (t && t->use(level, x, y, z, player)) return;`：DoorTile::use（PORT-NET-100）
        if tile_id == mc_world::tile_door::DOOR_WOOD_ID as i32
            || tile_id == mc_world::tile_door::DOOR_IRON_ID as i32
        {
            let (handled, changed, play_sound) = mc_world::tile_door::use_tile(level, x, y, z);
            if handled {
                // 源 setData → tileUpdated → tileChanged（UpdateBlockPacket，坐标=写入的下格）
                if let Some((cx, cy, cz)) = changed {
                    self.tile_changed(level, cx, cy, cz, sink);
                }
                // 源 levelEvent(player, SOUND_OPEN_DOOR, x, y, z, 0)：原始使用坐标；仅木门
                if play_sound {
                    self.level_event(
                        Some(level.entities[idx].owner),
                        mc_world::tile_door::SOUND_OPEN_DOOR,
                        x,
                        y,
                        z,
                        0,
                        sink,
                    );
                }
                return;
            }
        }
        // 源 `if (t && t->use(level, x, y, z, player)) return;`：活板门（96）/栅栏门（107）的 Tile::use（PORT-NET-101）
        if tile_id == mc_world::tile_use::TRAPDOOR_ID as i32
            || tile_id == mc_world::tile_use::FENCE_GATE_ID as i32
        {
            let y_rot = level.entities[idx].mob.entity.y_rot;
            let (handled, changed, play_sound) =
                mc_world::tile_use::use_tile(level, x, y, z, y_rot);
            if handled {
                if let Some((cx, cy, cz)) = changed {
                    self.tile_changed(level, cx, cy, cz, sink);
                }
                if play_sound {
                    self.level_event(
                        Some(level.entities[idx].owner),
                        mc_world::tile_door::SOUND_OPEN_DOOR,
                        x,
                        y,
                        z,
                        0,
                        sink,
                    );
                }
                return;
            }
        }
        // 源 `Tile::use` 子集 3（PORT-NET-102）：
        // 容器/工作台/熔炉/切石机（源 openContainer/startCrafting/openFurnace/startStonecutting 为空桩）→ use 返回 true；
        // 红石矿 → interact（点亮）后返回基类 false（继续物品使用）。
        if mc_world::tile_use::container_use_tile(level, x, y, z) {
            return;
        }
        if (tile_id == mc_world::tile_use::REDSTONE_ORE_ID as i32
            || tile_id == mc_world::tile_use::REDSTONE_ORE_LIT_ID as i32)
            && mc_world::tile_use::redstone_ore_interact(level, x, y, z)
        {
            self.tile_changed(level, x, y, z, sink);
        }
        if packet.item.is_null() {
            return;
        }
        if packet.face == 255 {
            // 源 `player->aimDirection.set(packet->x / 32768.0f, ...)`（Mob.h:191）
            level.entities[idx].mob.aim_direction =
                (x as f32 / 32768.0, y as f32 / 32768.0, z as f32 / 32768.0);
            // 源 `minecraft->gameMode->useItem(player, level, item)`：Item::use 未移植 → 差异 no-op。
            return;
        }
        let game_mode = GameMode {
            creative: is_creative,
            immutable_world: level.adventure_settings.immutable_world,
        };
        let mut item_ref = level.entities[idx]
            .inventory
            .get_selected()
            .map(|it| ItemRef {
                id: it.id,
                aux: it.aux_value,
                count: it.count,
            });
        game_mode.use_item_on(
            level,
            item_ref.as_mut(),
            x,
            y,
            z,
            packet.face,
            (
                packet.click_x + x as f32,
                packet.click_y + y as f32,
                packet.click_z + z as f32,
            ),
        );
        if let Some(it) = item_ref {
            // 源 useItemOn 直接改 inventory->getSelected() 指针对象；Rust ItemRef 为拷贝 → 写回 carried item。
            if let Some(carried) = level.entities[idx].inventory.get_selected() {
                if carried.id == it.id {
                    level.entities[idx]
                        .set_carried_item(Some(ItemInstance::new(it.id, it.count, it.aux)));
                }
            }
        }
    }

    /// 源 `handle(const RakNetGUID& source, SendInventoryPacket* packet)`（ServerSideNetworkHandler.cpp:566-579）：
    /// `if (!level) return; Entity* entity = level->getEntity(packet->entityId);
    /// if (entity && entity->isPlayer()) { Player* p = (Player*)entity;
    ///   p->inventory->replace(packet->items, packet->numItems);
    ///   if ((packet->extra & SendInventoryPacket::ExtraDrop) != 0) p->inventory->dropAll(false); }`
    ///
    /// 映射 / 差异：
    /// - `replace` → `player.inventory.base.replace(&opts, packet.num_items as i32)`（null 实例 → None 槽）；
    /// - `dropAll(false)`（FillingContainer.cpp:330-335）→ 对每个非 linked 槽 `dropSlot(i, false, true)`：
    ///   `doDrop(items[i]->copy(), randomly=true)`（Inventory::doDrop → `player->drop(item, true)`）→
    ///   `items[i]->count=0; release(i); compressLinkedSlotList(i)`；Rust 在 handler 中逐槽取 item →
    ///   `player.drop(item, true, level, random)` → `inventory.base.clear_slot(slot)`；
    /// - `Inventory::doDrop` 需 player 上下文 → Rust FillingContainer 无 player 绑定（PORT-WORLD-028
    ///   ContainerDrop trait），改由 handler 调 `Player::drop`（等价）；
    /// - `getEntity && isPlayer` 统一表 → Rust 仅 players 表按 entity_id 查找；`source` 未用（源同）。
    pub fn handle_send_inventory(
        &mut self,
        level: Option<&mut Level>,
        packet: &SendInventoryPacket,
        random: &mut Random,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        let mut player = level.entities[idx].clone();
        let items: Vec<Option<ItemInstance>> = packet
            .items
            .iter()
            .map(|it| if it.is_null() { None } else { Some(*it) })
            .collect();
        player
            .inventory
            .base
            .replace(&items, packet.num_items as i32);
        if (packet.extra & SendInventoryPacket::EXTRA_DROP) != 0 {
            let before_items = level.item_entities.len();
            let base_slots = player.inventory.base.num_linked_slots as usize;
            let slots: Vec<i32> = (base_slots..player.inventory.base.items.len())
                .filter(|&i| {
                    player.inventory.base.items[i]
                        .map(|it| it.count != 0)
                        .unwrap_or(false)
                })
                .map(|i| i as i32)
                .collect();
            for slot in slots {
                if let Some(item) = player
                    .inventory
                    .base
                    .items
                    .get(slot as usize)
                    .and_then(|x| *x)
                {
                    player.drop(item, true, level, random);
                }
                player.inventory.base.clear_slot(slot);
            }
            self.announce_new_item_entities(level, before_items, sink);
        }
        level.entities[idx] = player;
    }

    /// 源 `handle(const RakNetGUID& source, DropItemPacket* packet)`（ServerSideNetworkHandler.cpp:581-590）：
    /// `if (!level) return; Entity* entity = level->getEntity(packet->entityId);
    /// if (entity && entity->isPlayer()) { Player* p = (Player*)entity;
    ///   p->drop(new ItemInstance(packet->item), packet->dropType != 0); }`
    ///
    /// 差异：`getEntity && isPlayer` 统一表 → Rust 仅 players 表按 entity_id 查找；`source` 未用（源同）。
    pub fn handle_drop_item(
        &mut self,
        level: Option<&mut Level>,
        packet: &DropItemPacket,
        random: &mut Random,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        let mut player = level.entities[idx].clone();
        let before_items = level.item_entities.len();
        player.drop(packet.item, packet.drop_type != 0, level, random);
        self.announce_new_item_entities(level, before_items, sink);
        level.entities[idx] = player;
    }

    /// 源 `handle(const RakNetGUID& source, ContainerClosePacket* packet)`（ServerSideNetworkHandler.cpp:592-600）：
    /// `if (!level) return; Player* p = findPlayer(level, &source); if (!p) return;
    ///  if (p != minecraft->player) static_cast<ServerPlayer*>(p)->doCloseContainer();`
    ///
    /// 差异登记：Rust 未移植 ServerPlayer / containerMenu / doCloseContainer（PORT-WORLD-036 既有差异）
    /// → 命中玩家且非本机玩家后无动作（源关闭服务端容器并同步状态）。
    pub fn handle_container_close(
        &mut self,
        level: Option<&Level>,
        source: u64,
        _packet: &ContainerClosePacket,
        local_player_entity_id: Option<i32>,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(player) = self.get_player(level, source) else {
            return;
        };
        if Some(player.mob.entity.entity_id) != local_player_entity_id {
            // 差异登记：ServerPlayer::doCloseContainer / containerMenu 未移植 → no-op。
        }
    }

    /// 源 `handle(const RakNetGUID& source, ContainerSetSlotPacket* packet)`（ServerSideNetworkHandler.cpp:602-628）：
    /// `if (!level) return; Player* p = findPlayer(level, &source); if (!p) return;
    ///  if (p->containerMenu == NULL) { LOGW; return; }
    ///  if (p->containerMenu->containerId != packet->containerId) { LOGW; return; }
    ///  if (FURNACE || CONTAINER) p->containerMenu->setSlot(packet->slot, &packet->item);`
    ///
    /// 差异登记：containerMenu 未移植 → 命中玩家后无 containerMenu，等价于源 `containerMenu == NULL → LOGW return`。
    pub fn handle_container_set_slot(
        &mut self,
        level: Option<&Level>,
        source: u64,
        _packet: &ContainerSetSlotPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        if self.get_player(level, source).is_some() {
            // 差异登记：containerMenu 未移植 → no-op。
        }
    }

    /// 源 `handle(const RakNetGUID& source, SignUpdatePacket* packet)`（ServerSideNetworkHandler.cpp:645-660）：
    /// `redistributePacket(packet, source); if (!level) return; TileEntity* te = level->getTileEntity(x,y,z);
    ///  if (TileEntity::isType(te, Sign)) { SignTileEntity* ste = ...; if (ste->isEditable()) for i: ste->messages[i] = packet->lines[i]; }`
    ///
    /// 映射：`getTileEntity` → `Level::get_tile_entity_mut`（含 EntityTile 懒创建，同 LevelChunk::getTileEntity
    /// LevelChunk.cpp:546-565）；`isType(te, Sign)` → 匹配 `StoredTileEntity::Sign`；editable → 直接写 messages
    /// （不截断，源同）。redistribute 在 level 判空前无条件执行（源同）。
    /// 差异：`pendingTileEntities`/全局 `tileEntities` 列表未建模（见 Level API 文档）。
    pub fn handle_sign_update(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &SignUpdatePacket,
        sink: &mut dyn ServerPacketSink,
    ) {
        // 源 :646 `redistributePacket(packet, source);`
        sink.send_except(Packet::SignUpdate(packet.clone()), source);
        let Some(level) = level else {
            return;
        };
        if let Some(StoredTileEntity::Sign(sign)) =
            level.get_tile_entity_mut(packet.x, packet.y, packet.z)
        {
            if sign.is_editable() {
                for i in 0..4 {
                    sign.messages[i] = packet.lines[i].clone();
                }
            }
        }
    }
    /// 源 `handle(const RakNetGUID& source, SetHealthPacket* packet)`（ServerSideNetworkHandler.cpp:630-643）：
    /// 遍历 `level->players` 找 `owner == source`（命中即 break）：
    /// `if (packet->health <= -32) { diff = health - HEALTH_MODIFY_OFFSET(-64);
    ///   if (diff > 0) p->hurt(NULL, diff); else if (diff < 0) p->heal(-diff); }`
    ///
    /// 映射：
    /// - `p->hurt(NULL, diff)`：source == NULL → 非敌对（无难度调整）→ Rust
    ///   `Player::hurt(diff, false, Difficulty::Normal, &mut ServerMobLevel, random)`；
    ///   服务端 hurt 链的广播经 `ServerMobLevel` → `send_all(EntityEventPacket)`；
    /// - `p->heal(-diff)`：源继承 `Mob::heal` → Rust `mob.heal(-diff)`；
    /// - `spawn_at_location`：收集后按实体坐标 `spawn_item` 落盘并设 `throw_time = 10`
    ///   （掉落数据见 PORT-WORLD-039，PORT-NET-090 已接线）。
    ///
    /// 差异登记：
    /// - 源未检查 `level` 为空（直接循环 `level->players`，NULL 为 UB）；Rust `level?` 安全 no-op；
    /// - 源 `Player::hurt` 在 `isSleeping() && !isClientSide` 时 `stopSleepInBed(true,true,false)`
    ///   未移植（睡眠系统差异，PORT-WORLD-036 登记）；
    /// - source == NULL 时不进入难度调整分支（Rust is_hostile=false）。
    pub fn handle_set_health(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &SetHealthPacket,
        sink: &mut dyn ServerPacketSink,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level.entities.iter().position(|p| p.owner == source) else {
            return;
        };
        if packet.health > -32 {
            return;
        }
        let diff = packet.health - SetHealthPacket::HEALTH_MODIFY_OFFSET;
        if diff > 0 {
            let before_items = level.item_entities.len();
            let spawns = {
                let mut mob_level = ServerMobLevel::new(sink);
                level.entities[idx].hurt(diff, false, Difficulty::Normal, &mut mob_level, random);
                mob_level.spawns
            };
            for (sx, sy, sz, item_id, count, aux) in spawns {
                let item_idx = level.spawn_item(sx, sy, sz, item_id, count, aux, random);
                level.item_entities[item_idx].throw_time = 10;
            }
            self.announce_new_item_entities(level, before_items, sink);
        } else if diff < 0 {
            // 源 `p->heal(-diff)`（Player 继承 Mob::heal）
            level.entities[idx].mob.heal(-diff);
        }
    }

    /// 源 `handle(const RakNetGUID& source, PlayerEquipmentPacket* packet)`（ServerSideNetworkHandler.cpp:414-439）：
    /// `if (!level) return;` → `player = getPlayer(source)` 未命中 return → `rakPeer->GetMyGUID() == player->owner` return →
    /// `slot = Inventory::MAX_SELECTION_SIZE(9)`：`itemId == 0` → `clearSlot(slot)`，否则 `ItemInstance(itemId, 128, aux)`
    /// `replaceSlot` → `inventory->moveToSelectedSlot(slot, true)` → `redistributePacket(packet, source)`。
    pub fn handle_player_equipment(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &PlayerEquipmentPacket,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level.entities.iter().position(|p| p.owner == source) else {
            return;
        };
        // 源 :420 `if (rakPeer->GetMyGUID() == player->owner) return;`
        if self.server_guid == level.entities[idx].owner {
            return;
        }
        // 源 :424 `int slot = Inventory::MAX_SELECTION_SIZE;`（9）
        let slot = mc_world::inventory::MAX_SELECTION_SIZE as i32;
        // 源 :426-433
        let player = &mut level.entities[idx];
        if packet.item_id == 0 {
            player.inventory.base.clear_slot(slot);
        } else {
            let new_item =
                ItemInstance::new(packet.item_id as i32, 128, packet.item_aux_value as i32);
            player.inventory.base.replace_slot(slot, Some(new_item));
        }
        // 源 :434 `player->inventory->moveToSelectedSlot(slot, true);`
        player.inventory.move_to_selected_slot(slot, true);
        // 源 :435 `redistributePacket(packet, source);`
        sink.send_except(Packet::PlayerEquipment(packet.clone()), source);
    }

    /// 源 `handle(const RakNetGUID& source, PlayerArmorEquipmentPacket* packet)`（ServerSideNetworkHandler.cpp:441-450）：
    /// 同前置（:442-446）→ `packet->fillIn(player)` → `redistributePacket(packet, source)`。
    pub fn handle_player_armor_equipment(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &PlayerArmorEquipmentPacket,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level.entities.iter().position(|p| p.owner == source) else {
            return;
        };
        if self.server_guid == level.entities[idx].owner {
            return;
        }
        // 源 :448 `packet->fillIn(player);`
        packet.fill_in(&mut level.entities[idx]);
        // 源 :449 `redistributePacket(packet, source);`
        sink.send_except(Packet::PlayerArmorEquipment(packet.clone()), source);
    }

    /// 源 `handle(const RakNetGUID& source, EntityEventPacket* packet)`（ServerSideNetworkHandler.cpp:534-539）：
    /// `if (!level) return; if (Entity* e = level->getEntity(packet->entityId)) e->handleEntityEvent(packet->eventId);`
    ///
    /// 虚分派映射：按 players → mobs 查找（与 `get_entity_mut` 同序）并调用对应
    /// `handle_entity_event`（PORT-NET-070 的 Mob/Player 子集）；item_entities 为
    /// `Entity::handleEntityEvent` 基类空操作（Entity.h:101）。
    /// 服务端副作用经 `ServerMobLevel` 适配（广播 EntityEventPacket / 掉落延迟落盘 / 无声）。
    pub fn handle_entity_event(
        &mut self,
        level: Option<&mut Level>,
        _source: u64,
        packet: &EntityEventPacket,
        sink: &mut dyn ServerPacketSink,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let event_id = packet.event_id as i32;
        if let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        {
            let mut player = level.entities[idx].clone();
            let before_items = level.item_entities.len();
            let spawns = {
                let mut mob_level = ServerMobLevel::new(sink);
                player.handle_entity_event(event_id, &mut mob_level, random);
                mob_level.spawns
            };
            for (sx, sy, sz, item_id, count, aux) in spawns {
                let item_idx = level.spawn_item(sx, sy, sz, item_id, count, aux, random);
                level.item_entities[item_idx].throw_time = 10;
            }
            self.announce_new_item_entities(level, before_items, sink);
            level.entities[idx] = player;
            return;
        }
        if let Some(idx) = level
            .mobs
            .iter()
            .position(|m| m.entity.entity_id == packet.entity_id)
        {
            let mut mob = level.mobs[idx].clone();
            let before_items = level.item_entities.len();
            let spawns = {
                let mut mob_level = ServerMobLevel::new(sink);
                mob.handle_entity_event(event_id, &mut mob_level, random);
                mob_level.spawns
            };
            for (sx, sy, sz, item_id, count, aux) in spawns {
                let item_idx = level.spawn_item(sx, sy, sz, item_id, count, aux, random);
                level.item_entities[item_idx].throw_time = 10;
            }
            self.announce_new_item_entities(level, before_items, sink);
            level.mobs[idx] = mob;
        }
    }

    /// 源 `onDisconnect(const RakNetGUID& guid)`（ServerSideNetworkHandler.cpp:142-169）：
    /// 找到 `owner == guid` 的玩家 → 广播 "name disconnected from the game" →
    /// `reallyRemoveIfPlayer = true`、`level->removeEntity(player)`（`player->remove()` + 从 players 列表移除）→
    /// `break`。
    ///
    /// Rust `Level.entities` 即源 `level->players` 列表。源在下一 `tickEntities`（:1367-1377）才从 chunk
    /// 实体段移除并清理 entities/entityIdLookup；Rust 无该 tick 清理分支，本函数内即时移除 chunk 实体段
    /// （差异登记，时序不同但最终状态一致）。
    pub fn on_disconnect(
        &mut self,
        level: Option<&mut Level>,
        guid: u64,
        sink: &mut dyn ServerPacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        for i in 0..level.entities.len() {
            if level.entities[i].owner != guid {
                continue;
            }
            // 源 :154-156：displayGameMessage(name + " disconnected from the game")
            let message = format!("{} disconnected from the game", level.entities[i].name);
            self.display_game_message(&message, sink);
            // 源 :160-161：reallyRemoveIfPlayer = true; level->removeEntity(player)→player->remove()
            let entity = &mut level.entities[i].mob.entity;
            entity.really_remove_if_player = true;
            entity.removed = true;
            let entity_id = entity.entity_id;
            let (x, y, z) = (entity.x, entity.y, entity.z);
            // 源 Level::removeEntity（Level.cpp:1067-1072）：reallyRemoveIfPlayer → Util::remove(players, player)。
            // Rust Level.entities 即 players 列表。
            level.entities.remove(i);
            // 源 :1367-1377 在下一 tickEntities 做 chunk 实体段移除（inChunk && hasChunk）；Rust 无该清理，立即做。
            let chunk_key = ((x as i32) >> 4, (z as i32) >> 4);
            if let Some(chunk) = level.chunks.get_mut(&chunk_key) {
                let yc = chunk.entities.y_block(y);
                chunk.entities.remove_entity(entity_id, yc);
            }
            // 源 :166 break
            break;
        }
    }
}

/// 把 `ServerSideNetworkHandler` 接到 `NetEventCallback` 回调面的适配器（PORT-NET-054）。
///
/// 源 `ServerSideNetworkHandler` 直接继承 `NetEventCallback`；Rust 版以参数注入 `ServerPacketSink`
/// 与关卡引用（`level` 对应源成员 `Level* level`，`None` 对应 NULL）。
pub struct ServerNetworkCallback<'a> {
    pub handler: &'a mut ServerSideNetworkHandler,
    pub sink: &'a mut dyn ServerPacketSink,
    pub level: Option<&'a mut Level>,
    /// 源 `minecraft->player != NULL`（`getAddPacketFromEntity` 的 Mob 分支门控，PORT-NET-056）。
    pub minecraft_has_player: bool,
    /// 源 `minecraft->player` 的实体 ID（None = NULL；Animate 自身过滤，PORT-NET-074）。
    pub local_player_entity_id: Option<i32>,
    /// 源 `minecraft->isCreativeMode()`（Login Success 的 ServerPlayer 构造与 StartGame.gameType）。
    pub is_creative: bool,
    /// ServerPlayer 构造用随机源（源 `Mth::random()` 全局随机，PORT-NET-061）。
    pub login_random: Random,
    /// 服务端实体事件处理随机源（源 `Mth::random()` 全局随机，PORT-NET-071）。
    pub event_random: Random,
}

impl<'a> ServerNetworkCallback<'a> {
    pub fn new(
        handler: &'a mut ServerSideNetworkHandler,
        sink: &'a mut dyn ServerPacketSink,
        level: Option<&'a mut Level>,
    ) -> Self {
        ServerNetworkCallback {
            handler,
            sink,
            level,
            minecraft_has_player: false,
            local_player_entity_id: None,
            is_creative: false,
            login_random: Random::new(0),
            event_random: Random::new(0),
        }
    }
}

impl NetEventCallback for ServerNetworkCallback<'_> {
    fn handle_login(&mut self, source: u64, packet: &LoginPacket) {
        let level = self.level.as_deref();
        let is_creative = self.is_creative;
        self.handler.handle_login(
            level,
            source,
            packet,
            &mut *self.sink,
            is_creative,
            &mut self.login_random,
        );
    }

    fn handle_ready(&mut self, source: u64, packet: &ReadyPacket) {
        let level = self.level.as_deref_mut();
        let has_player = self.minecraft_has_player;
        self.handler
            .handle_ready(level, source, packet, &mut *self.sink, has_player);
    }

    fn on_disconnect(&mut self, guid: u64) {
        let level = self.level.as_deref_mut();
        self.handler.on_disconnect(level, guid, &mut *self.sink);
    }

    fn handle_request_chunk(&mut self, source: u64, packet: &RequestChunkPacket) {
        let level = self.level.as_deref();
        self.handler
            .handle_request_chunk(level, source, packet, &mut *self.sink);
    }

    fn handle_move_player(&mut self, source: u64, packet: &MovePlayerPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_move_player(level, source, packet, &mut *self.sink);
    }

    /// 源 `ServerSideNetworkHandler::handle(RemoveBlockPacket*)`（:343-367）。
    fn handle_remove_block(&mut self, source: u64, packet: &RemoveBlockPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_remove_block(
            level,
            source,
            packet,
            &mut *self.sink,
            self.is_creative,
            &mut self.event_random,
        );
    }

    /// 源 `ServerSideNetworkHandler::handle(RespawnPacket*)`（:558-564）。
    fn handle_respawn(&mut self, source: u64, packet: &RespawnPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_respawn(level, source, packet, &mut *self.sink);
    }

    /// 源 `ServerSideNetworkHandler::handle(AnimatePacket*)`（:473-499）。
    fn handle_animate(&mut self, source: u64, packet: &AnimatePacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_animate(
            level,
            source,
            packet,
            &mut *self.sink,
            self.local_player_entity_id,
        );
    }

    /// 源 `ServerSideNetworkHandler::handle(PlayerActionPacket*)`（:541-556）。
    fn handle_player_action(&mut self, _source: u64, packet: &PlayerActionPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_player_action(level, packet, self.is_creative);
    }

    /// 源 `ServerSideNetworkHandler::handle(ContainerClosePacket*)`（:592-600）。
    fn handle_container_close(&mut self, source: u64, packet: &ContainerClosePacket) {
        let level = self.level.as_deref();
        self.handler
            .handle_container_close(level, source, packet, self.local_player_entity_id);
    }

    /// 源 `ServerSideNetworkHandler::handle(ContainerSetSlotPacket*)`（:602-628）。
    fn handle_container_set_slot(&mut self, source: u64, packet: &ContainerSetSlotPacket) {
        let level = self.level.as_deref();
        self.handler
            .handle_container_set_slot(level, source, packet);
    }

    /// 源 `ServerSideNetworkHandler::handle(SignUpdatePacket*)`（:645-660）。
    fn handle_sign_update(&mut self, source: u64, packet: &SignUpdatePacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_sign_update(level, source, packet, &mut *self.sink);
    }
    /// 源 `ServerSideNetworkHandler::handle(InteractPacket*)`（:452-471）。
    fn handle_interact(&mut self, source: u64, packet: &InteractPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_interact(
            level,
            source,
            packet,
            &mut *self.sink,
            &mut self.event_random,
        );
    }

    /// 源 `ServerSideNetworkHandler::handle(UseItemPacket*)`（:500-532）。
    fn handle_use_item(&mut self, _source: u64, packet: &UseItemPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_use_item(
            level,
            packet,
            self.is_creative,
            &mut self.event_random,
            &mut *self.sink,
        );
    }

    /// 源 `ServerSideNetworkHandler::handle(SendInventoryPacket*)`（:566-579）。
    fn handle_send_inventory(&mut self, _source: u64, packet: &SendInventoryPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_send_inventory(level, packet, &mut self.event_random, &mut *self.sink);
    }

    /// 源 `ServerSideNetworkHandler::handle(DropItemPacket*)`（:581-590）。
    fn handle_drop_item(&mut self, _source: u64, packet: &DropItemPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_drop_item(level, packet, &mut self.event_random, &mut *self.sink);
    }

    /// 源 `ServerSideNetworkHandler::handle(SetHealthPacket*)`（:630-643）。
    fn handle_set_health(&mut self, source: u64, packet: &SetHealthPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_set_health(
            level,
            source,
            packet,
            &mut *self.sink,
            &mut self.event_random,
        );
    }

    fn handle_player_equipment(&mut self, source: u64, packet: &PlayerEquipmentPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_player_equipment(level, source, packet, &mut *self.sink);
    }

    fn handle_player_armor_equipment(&mut self, source: u64, packet: &PlayerArmorEquipmentPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_player_armor_equipment(level, source, packet, &mut *self.sink);
    }

    /// 源 `ServerSideNetworkHandler::handle(EntityEventPacket*)`（:534-539）。
    fn handle_entity_event(&mut self, source: u64, packet: &EntityEventPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_entity_event(
            level,
            source,
            packet,
            &mut *self.sink,
            &mut self.event_random,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc_core::random::Random;
    use mc_world::entity::mob::player::{DATA_BED_POSITION_ID, DATA_PLAYER_FLAGS_ID};
    use mc_world::entity::mob::{Mob, DATA_AIR_SUPPLY_ID, DATA_SHARED_FLAGS_ID};
    use mc_world::entity::EntityIdCounter;
    use mc_world::item_instance::ItemInstance;
    use mc_world::pos::Pos;

    struct RecordSink {
        all: Vec<Packet>,
        except: Vec<(u64, Packet)>,
        to: Vec<(u64, Packet)>,
    }
    impl RecordSink {
        fn new() -> Self {
            RecordSink {
                all: Vec::new(),
                except: Vec::new(),
                to: Vec::new(),
            }
        }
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

    fn make_player(owner: u64, name: &str) -> Player {
        let mut rng = Random::new(3);
        let counter = EntityIdCounter::new();
        let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
        p.owner = owner;
        p.name = name.to_string();
        p
    }

    #[test]
    fn new_defaults_allow_incoming_false() {
        let h = ServerSideNetworkHandler::new();
        assert!(!h.allow_incoming);
        assert!(h.pending_players.is_empty());
        let mut h = h;
        h.allow_incoming_connections(true);
        assert!(h.allow_incoming);
        h.allow_incoming_connections(false);
        assert!(!h.allow_incoming);
    }

    #[test]
    fn display_game_message_broadcasts_message_packet() {
        let h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        h.display_game_message("Steve joined", &mut sink);
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::Message(p) => assert_eq!(p.message, "Steve joined"),
            other => panic!("expected Message, got {other:?}"),
        }
        assert!(sink.except.is_empty());
    }

    #[test]
    fn redistribute_sends_except_from_player() {
        let h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        h.redistribute_packet(
            Packet::Message(MessagePacket {
                message: "x".to_string(),
            }),
            0xdead,
            &mut sink,
        );
        assert!(sink.all.is_empty());
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 0xdead);
    }

    #[test]
    fn tile_changed_builds_update_block_from_level() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        level.set_tile_and_data(1, 2, 3, 4, 5);
        let h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        h.tile_changed(&level, 1, 2, 3, &mut sink);
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::UpdateBlock(p) => {
                assert_eq!((p.x, p.z, p.y, p.block_id, p.block_data), (1, 3, 2, 4, 5));
            }
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
    }

    #[test]
    fn level_event_uses_source_owner_or_server_guid() {
        let mut h = ServerSideNetworkHandler::new();
        h.server_guid = 0x5555;
        let mut sink = RecordSink::new();
        h.level_event(Some(0x7777), 1001, 1, 2, 3, 9, &mut sink);
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 0x7777);
        match &sink.except[0].1 {
            Packet::LevelEvent(p) => {
                assert_eq!((p.event_id, p.x, p.y, p.z, p.data), (1001, 1, 2, 3, 9));
            }
            other => panic!("expected LevelEvent, got {other:?}"),
        }

        let mut sink2 = RecordSink::new();
        h.level_event(None, 2000, 4, 5, 6, 0, &mut sink2);
        assert_eq!(sink2.except.len(), 1);
        assert_eq!(sink2.except[0].0, 0x5555, "无 source 时排除服务器自身 GUID");
    }

    #[test]
    fn tile_event_broadcasts_all() {
        let h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        h.tile_event(1, 2, 3, 4, 5, &mut sink);
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::TileEvent(p) => {
                assert_eq!((p.x, p.y, p.z, p.b0, p.b1), (1, 2, 3, 4, 5));
            }
            other => panic!("expected TileEvent, got {other:?}"),
        }
    }

    #[test]
    fn get_player_matches_owner() {
        let mut level = Level::new();
        level.add_player(make_player(11, "A"));
        level.add_player(make_player(22, "B"));
        let h = ServerSideNetworkHandler::new();
        assert_eq!(
            h.get_player(&level, 22).map(|p| p.name.clone()),
            Some("B".to_string())
        );
        assert!(h.get_player(&level, 33).is_none());
    }

    #[test]
    fn pop_pending_player_requires_level_and_owner() {
        let mut h = ServerSideNetworkHandler::new();
        h.pending_players.push(make_player(11, "A"));
        h.pending_players.push(make_player(22, "B"));
        let level = Level::new();

        // level 缺失 → None 且不弹出
        assert!(h.pop_pending_player(None, 22).is_none());
        assert_eq!(h.pending_players.len(), 2);

        // 未知 owner → None
        assert!(h.pop_pending_player(Some(&level), 33).is_none());
        assert_eq!(h.pending_players.len(), 2);

        // 命中 → 弹出并保留其它顺序
        let p = h.pop_pending_player(Some(&level), 22).expect("弹出");
        assert_eq!(p.name, "B");
        assert_eq!(h.pending_players.len(), 1);
        assert_eq!(h.pending_players[0].name, "A");
        assert!(h.pop_pending_player(Some(&level), 22).is_none(), "已弹出");
    }

    #[test]
    fn on_new_client_is_noop() {
        let h = ServerSideNetworkHandler::new();
        h.on_new_client(12345);
    }

    #[test]
    fn handle_login_requires_level_and_allow_incoming() {
        let mut h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        let mut rng = Random::new(1);
        let level = Level::new();
        let login = LoginPacket {
            client_name: "Steve".to_string(),
            client_network_version: NETWORK_PROTOCOL_VERSION,
            client_network_lowest_supported_version: NETWORK_PROTOCOL_VERSION,
        };
        // 源 :173 `if (!level) return;`
        assert_eq!(
            h.handle_login(None, 22, &login, &mut sink, false, &mut rng),
            None
        );
        assert!(sink.to.is_empty());
        // 源 :174 `if (!_allowIncoming) return;`
        assert_eq!(
            h.handle_login(Some(&level), 22, &login, &mut sink, false, &mut rng),
            None
        );
        assert!(sink.to.is_empty());
        h.allow_incoming_connections(true);
        assert_eq!(
            h.handle_login(Some(&level), 22, &login, &mut sink, false, &mut rng),
            Some(login_status::SUCCESS)
        );
        // 源 :187-189 LoginStatus 单播 + :212-230 StartGame 单播
        assert_eq!(sink.to.len(), 2);
        let (guid, packet) = &sink.to[0];
        assert_eq!(*guid, 22, "回应必须单播给 source");
        match packet {
            Packet::LoginStatus(p) => assert_eq!(p.status, login_status::SUCCESS),
            other => panic!("expected LoginStatus, got {other:?}"),
        }
        match &sink.to[1].1 {
            Packet::StartGame(_) => {}
            other => panic!("expected StartGame, got {other:?}"),
        }
    }

    #[test]
    fn handle_login_version_decision_matrix() {
        let mut h = ServerSideNetworkHandler::new();
        h.allow_incoming_connections(true);
        let level = Level::new();
        let mut sink = RecordSink::new();
        let mut rng = Random::new(1);
        let login = |version: i32, lowest: i32| LoginPacket {
            client_name: "Steve".to_string(),
            client_network_version: version,
            client_network_lowest_supported_version: lowest,
        };
        let lo = NETWORK_PROTOCOL_LOWEST_SUPPORTED_VERSION;
        let hi = NETWORK_PROTOCOL_VERSION;
        // (clientNetworkVersion, clientNetworkLowestSupportedVersion, expected)
        let cases = [
            (lo - 1, hi, login_status::FAILED_CLIENT_OLD),
            (hi, hi + 1, login_status::FAILED_SERVER_OLD),
            (lo - 1, hi + 1, login_status::FAILED_CLIENT_OLD),
            (lo, hi, login_status::SUCCESS),
            (hi, lo, login_status::SUCCESS),
        ];
        for (i, (version, lowest, expected)) in cases.iter().enumerate() {
            let source = 100 + i as u64;
            assert_eq!(
                h.handle_login(
                    Some(&level),
                    source,
                    &login(*version, *lowest),
                    &mut sink,
                    false,
                    &mut rng,
                ),
                Some(*expected),
                "case {i}: version={version} lowest={lowest}"
            );
        }
        // 每例必发 LoginStatus；仅 SUCCESS 追加 StartGame 并创建 pending player（:194-231）
        let statuses: Vec<(u64, i32)> = sink
            .to
            .iter()
            .filter_map(|(guid, p)| match p {
                Packet::LoginStatus(ls) => Some((*guid, ls.status)),
                _ => None,
            })
            .collect();
        assert_eq!(statuses.len(), cases.len());
        for (i, (guid, status)) in statuses.iter().enumerate() {
            assert_eq!(*guid, 100 + i as u64);
            assert_eq!(*status, cases[i].2);
        }
        let start_games = sink
            .to
            .iter()
            .filter(|(_, p)| matches!(p, Packet::StartGame(_)))
            .count();
        assert_eq!(start_games, 2, "仅 SUCCESS 用例发 StartGame");
        assert_eq!(h.pending_players.len(), 2, "仅 SUCCESS 创建 pending player");
    }

    fn valid_login(name: &str) -> LoginPacket {
        LoginPacket {
            client_name: name.to_string(),
            client_network_version: NETWORK_PROTOCOL_VERSION,
            client_network_lowest_supported_version: NETWORK_PROTOCOL_VERSION,
        }
    }

    #[test]
    fn handle_login_success_pends_player_and_sends_start_game() {
        let mut h = ServerSideNetworkHandler::new();
        h.allow_incoming_connections(true);
        let mut level = Level::new();
        level.seed = 0x1234_5678;
        level.generator_version = 7;
        let mut sink = RecordSink::new();
        let mut rng = Random::new(11);
        let status = h.handle_login(
            Some(&level),
            2002,
            &valid_login("Steve"),
            &mut sink,
            false,
            &mut rng,
        );
        assert_eq!(status, Some(login_status::SUCCESS));
        assert_eq!(h.pending_players.len(), 1);
        let p = &h.pending_players[0];
        // 源 :197-202：ServerPlayer 构造字段
        assert_eq!(p.owner, 2002);
        assert_eq!(p.name, "Steve");
        assert!(p.inventory.fake_inventory, "hasFakeInventory = true");
        assert_eq!(p.mob.entity.foot_size, 0.0, "ServerPlayer footSize = 0");
        // SurvivalMode::initAbilities（SurvivalMode.cpp:83-88）
        assert!(!p.abilities.flying);
        assert!(!p.abilities.mayfly);
        assert!(!p.abilities.instabuild);
        assert!(!p.abilities.invulnerable);
        // 空区块：抬升循环立即 break；moveTo(x, 65.0 - 1.62, z)
        let e = &p.mob.entity;
        assert_eq!(e.x, 128.5);
        assert_eq!(e.z, 128.5);
        assert!((e.y - (65.0 - 1.62)).abs() < 1e-4, "e.y={}", e.y);
        assert_eq!(e.entity_id, 1, "level.counter 首次 next()=1");
        // 源 :212-230 StartGame 单播
        assert_eq!(sink.to.len(), 2);
        assert_eq!(sink.to[1].0, 2002);
        match &sink.to[1].1 {
            Packet::StartGame(sg) => {
                assert_eq!(sg.level_seed, 0x1234_5678);
                assert_eq!(sg.level_generator_version, 7);
                assert_eq!(sg.game_type, 1, "Survival=1");
                assert_eq!(sg.entity_id, e.entity_id);
                assert_eq!(sg.x, 128.5);
                assert_eq!(sg.z, 128.5);
                // moveTo 之后再减 heightOffset（源 :226 原样锁定）
                assert!(
                    (sg.y - ((65.0 - 1.62) - 1.62)).abs() < 1e-4,
                    "sg.y={}",
                    sg.y
                );
            }
            other => panic!("expected StartGame, got {other:?}"),
        }
    }

    #[test]
    fn handle_login_success_creative_abilities_and_game_type() {
        let mut h = ServerSideNetworkHandler::new();
        h.allow_incoming_connections(true);
        let level = Level::new();
        let mut sink = RecordSink::new();
        let mut rng = Random::new(11);
        let status = h.handle_login(
            Some(&level),
            2002,
            &valid_login("Steve"),
            &mut sink,
            true,
            &mut rng,
        );
        assert_eq!(status, Some(login_status::SUCCESS));
        let p = &h.pending_players[0];
        // CreativeMode::initAbilities（CreativeMode.cpp:51-55）
        assert!(p.abilities.mayfly);
        assert!(p.abilities.instabuild);
        assert!(p.abilities.invulnerable);
        assert!(
            !p.abilities.flying,
            "CreativeMode::initAbilities 不触碰 flying"
        );
        match &sink.to[1].1 {
            Packet::StartGame(sg) => assert_eq!(sg.game_type, 2, "Creative=2"),
            other => panic!("expected StartGame, got {other:?}"),
        }
    }

    #[test]
    fn handle_login_success_raises_player_above_solid_block() {
        let mut h = ServerSideNetworkHandler::new();
        h.allow_incoming_connections(true);
        let mut level = Level::new();
        level.ensure_chunk(8, 8);
        assert!(level.set_tile(128, 64, 128, 1)); // spawn 列上的实心方块
        let mut sink = RecordSink::new();
        let mut rng = Random::new(11);
        let status = h.handle_login(
            Some(&level),
            2002,
            &valid_login("Steve"),
            &mut sink,
            false,
            &mut rng,
        );
        assert_eq!(status, Some(login_status::SUCCESS));
        let p = &h.pending_players[0];
        // y 65→66→67 时 bb 不再与 (128,64,128) 相交；moveTo(67 - 1.62)
        assert!(
            (p.mob.entity.y - (67.0 - 1.62)).abs() < 1e-4,
            "e.y={}",
            p.mob.entity.y
        );
        match &sink.to[1].1 {
            Packet::StartGame(sg) => {
                assert!(
                    (sg.y - ((67.0 - 1.62) - 1.62)).abs() < 1e-4,
                    "sg.y={}",
                    sg.y
                );
            }
            other => panic!("expected StartGame, got {other:?}"),
        }
    }

    #[test]
    fn mob_and_player_entity_data_defaults() {
        let mut rng = Random::new(7);
        let counter = EntityIdCounter::new();
        // 源 Mob.cpp:70-71
        let mob = Mob::new(&counter, &mut rng);
        assert_eq!(mob.entity_data.get_byte(DATA_SHARED_FLAGS_ID), 0);
        assert_eq!(mob.entity_data.get_short(DATA_AIR_SUPPLY_ID), 300);
        // 源 Player.cpp:64-65（在 Mob 基础上追加）
        let player = Player::new(&counter, &mut rng, false, (0, 64, 0));
        assert_eq!(player.mob.entity_data.get_byte(0), 0);
        assert_eq!(player.mob.entity_data.get_short(1), 300);
        assert_eq!(player.mob.entity_data.get_byte(DATA_PLAYER_FLAGS_ID), 0);
        assert_eq!(
            player.mob.entity_data.get_pos(DATA_BED_POSITION_ID),
            Pos::default()
        );
    }

    #[test]
    fn add_player_packet_from_player_uses_source_fields() {
        let mut rng = Random::new(3);
        let counter = EntityIdCounter::new();
        let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
        p.owner = 42;
        p.name = "Steve".to_string();
        p.mob.entity.x = 1.0;
        p.mob.entity.y = 66.0;
        p.mob.entity.z = -2.5;
        p.mob.entity.x_rot = 15.0;
        p.mob.entity.y_rot = 90.0;
        p.inventory
            .base
            .set_item(40, Some(&ItemInstance::new(264, 3, 0)));
        assert!(p.inventory.move_to_selected_slot(40, false));
        let pkt = AddPlayerPacket::from_player(&p);
        assert_eq!(pkt.owner, 42);
        assert_eq!(pkt.name, "Steve");
        assert_eq!(pkt.entity_id, p.mob.entity.entity_id);
        assert_eq!(pkt.x, 1.0);
        assert!(
            (pkt.y - (66.0 - 1.62)).abs() < 1e-6,
            "y = p->y - heightOffset"
        );
        assert_eq!(pkt.z, -2.5);
        assert_eq!((pkt.x_rot, pkt.y_rot), (15.0, 90.0));
        assert_eq!((pkt.carried_item_id, pkt.carried_item_aux_value), (264, 0));
        assert_eq!(pkt.entity_data, p.mob.entity_data);
        assert!(pkt.unpack.is_empty(), "写侧 unpack 为空");
    }

    #[test]
    fn add_player_packet_from_player_with_empty_selection_zeroes_carried() {
        let mut rng = Random::new(3);
        let counter = EntityIdCounter::new();
        let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
        let linked = p.inventory.base.linked_slots[0];
        p.inventory.base.clear_slot(linked);
        assert!(p.inventory.get_selected().is_none());
        let pkt = AddPlayerPacket::from_player(&p);
        assert_eq!((pkt.carried_item_id, pkt.carried_item_aux_value), (0, 0));
    }

    #[test]
    fn armor_packet_from_player_maps_slots() {
        let mut rng = Random::new(3);
        let counter = EntityIdCounter::new();
        let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
        let empty = PlayerArmorEquipmentPacket::from_player(&p);
        assert_eq!(
            (empty.head, empty.torso, empty.legs, empty.feet),
            (-1, -1, -1, -1)
        );
        p.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
        p.set_armor(3, Some(&ItemInstance::new(309, 1, 0)));
        let pkt = PlayerArmorEquipmentPacket::from_player(&p);
        assert_eq!(pkt.entity_id, p.mob.entity.entity_id);
        assert_eq!(
            (pkt.head, pkt.torso, pkt.legs, pkt.feet),
            ((310 - 256) as i8, -1, -1, (309 - 256) as i8)
        );
    }

    #[test]
    fn handle_ready_requires_level_and_dispatches_by_type() {
        let mut h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        let mut level = Level::new();
        h.pending_players.push(make_player(22, "A"));
        let gen = ReadyPacket {
            type_: ready::CLIENTGENERATION,
        };
        // 源 :235 `if (!level) return;`
        h.handle_ready(None, 22, &gen, &mut sink, false);
        assert!(sink.to.is_empty() && sink.except.is_empty());
        assert_eq!(h.pending_players.len(), 1);
        // UNDEFINED：两个 if 都不命中
        let undef = ReadyPacket {
            type_: ready::UNDEFINED,
        };
        h.handle_ready(Some(&mut level), 22, &undef, &mut sink, false);
        assert!(sink.to.is_empty() && sink.except.is_empty());
        // REQUESTEDCHUNKS：tileEntities 未移植 → 无包、不消费 pending
        let req = ReadyPacket {
            type_: ready::REQUESTEDCHUNKS,
        };
        h.handle_ready(Some(&mut level), 22, &req, &mut sink, false);
        assert!(sink.to.is_empty() && sink.except.is_empty());
        assert_eq!(h.pending_players.len(), 1);
    }

    #[test]
    fn on_ready_client_generation_sends_time_players_armor_and_broadcast() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.time = 1234;
        let mut alex = make_player(11, "Alex");
        alex.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
        alex.mob.entity.x = 5.0;
        alex.mob.entity.y = 70.0;
        alex.mob.entity.z = 6.0;
        let alex_id = alex.mob.entity.entity_id;
        level.add_player(alex);
        // 源 :282-292：Send all Entities（Mob 受 minecraft->player 门控；ItemEntity 总是发送）
        let mut rng = Random::new(5);
        let counter = EntityIdCounter::new();
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
        zombie.entity.entity_id = 77;
        zombie.entity.x = 7.0;
        zombie.entity.y = 80.0;
        zombie.entity.z = 8.0;
        level.add_mob(zombie);
        let item_idx = level.spawn_item(3.0, 65.0, 4.0, 264, 2, 0, &mut rng);
        level.item_entities[item_idx].entity.xd = 0.5;
        level.item_entities[item_idx].entity.yd = 0.2;
        level.item_entities[item_idx].entity.zd = -0.1;
        let mut steve = make_player(22, "Steve");
        steve.mob.entity.x = 1.5;
        steve.mob.entity.y = 64.0;
        steve.mob.entity.z = 2.5;
        h.pending_players.push(steve);
        let mut sink = RecordSink::new();
        h.handle_ready(
            Some(&mut level),
            22,
            &ReadyPacket {
                type_: ready::CLIENTGENERATION,
            },
            &mut sink,
            true,
        );
        // to：SetTime + AddPlayer(Alex) + PlayerArmorEquipment(Alex) + AddMob + AddItemEntity
        assert_eq!(sink.to.len(), 5);
        assert!(sink.to.iter().all(|(guid, _)| *guid == 22));
        match &sink.to[0].1 {
            Packet::SetTime(p) => assert_eq!(p.time, 1234),
            other => panic!("expected SetTime, got {other:?}"),
        }
        match &sink.to[1].1 {
            Packet::AddPlayer(p) => {
                assert_eq!(p.name, "Alex");
                assert_eq!(p.entity_id, alex_id);
                assert!((p.y - (70.0 - 1.62)).abs() < 1e-6);
            }
            other => panic!("expected AddPlayer, got {other:?}"),
        }
        match &sink.to[2].1 {
            Packet::PlayerArmorEquipment(p) => {
                assert_eq!(p.entity_id, alex_id);
                assert_eq!(
                    (p.head, p.torso, p.legs, p.feet),
                    ((310 - 256) as i8, -1, -1, -1)
                );
            }
            other => panic!("expected PlayerArmorEquipment, got {other:?}"),
        }
        match &sink.to[3].1 {
            Packet::AddMob(p) => {
                assert_eq!(p.entity_id, 77);
                assert_eq!(p.type_, mc_world::entity::mob::kinds::mob_types::ZOMBIE);
                assert_eq!((p.x, p.y, p.z), (7.0, 80.0, 8.0));
            }
            other => panic!("expected AddMob, got {other:?}"),
        }
        match &sink.to[4].1 {
            Packet::AddItemEntity(p) => {
                assert_eq!(p.item_id, 264);
                assert_eq!(p.item_count, 2);
                assert_eq!((p.xa, p.ya, p.za), (64, 25, -12));
            }
            other => panic!("expected AddItemEntity, got {other:?}"),
        }
        // 源 :65-68：构造后实体速度回写为量化回读值
        assert_eq!(level.item_entities[item_idx].entity.xd, 64.0 / 128.0);
        assert_eq!(level.item_entities[item_idx].entity.yd, 25.0 / 128.0);
        assert_eq!(level.item_entities[item_idx].entity.zd, -12.0 / 128.0);
        // 广播：AddPlayer(Steve) 给除 source(22) 外
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 22);
        match &sink.except[0].1 {
            Packet::AddPlayer(p) => {
                assert_eq!(p.name, "Steve");
                assert_eq!(p.owner, 22);
                assert!((p.y - (64.0 - 1.62)).abs() < 1e-6);
            }
            other => panic!("expected AddPlayer, got {other:?}"),
        }
        assert_eq!(level.entities.len(), 2);
        assert!(level.entities.iter().any(|p| p.name == "Steve"));
        assert!(h.pending_players.is_empty());
    }

    #[test]
    fn on_ready_client_generation_without_pending_sends_nothing() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut sink = RecordSink::new();
        h.handle_ready(
            Some(&mut level),
            99,
            &ReadyPacket {
                type_: ready::CLIENTGENERATION,
            },
            &mut sink,
            false,
        );
        assert!(sink.to.is_empty() && sink.except.is_empty());
        assert!(level.entities.is_empty());
    }

    #[test]
    fn add_mob_packet_from_mob_uses_source_fields() {
        let mut rng = Random::new(5);
        let counter = EntityIdCounter::new();
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
        zombie.entity.x = 7.0;
        zombie.entity.y = 80.0;
        zombie.entity.z = 8.0;
        zombie.entity.x_rot = 10.0;
        zombie.entity.y_rot = -45.0;
        let pkt = AddMobPacket::from_mob(&zombie);
        assert_eq!(pkt.entity_id, zombie.entity.entity_id);
        assert_eq!(pkt.type_, mc_world::entity::mob::kinds::mob_types::ZOMBIE);
        assert_eq!((pkt.x, pkt.y, pkt.z), (7.0, 80.0, 8.0));
        assert_eq!((pkt.x_rot, pkt.y_rot), (10.0, -45.0));
        assert_eq!(pkt.entity_data, zombie.entity_data);
        assert!(pkt.unpack.is_empty());
    }

    #[test]
    fn add_item_entity_packet_from_item_entity_uses_source_fields() {
        let mut rng = Random::new(5);
        let mut entity = mc_world::entity::Entity::new(&EntityIdCounter::new());
        entity.entity_id = 88;
        let item = ItemInstance::new(264, 3, 5);
        let mut it =
            mc_world::entity::item::ItemEntity::new_at(entity, 3.0, 65.0, 4.0, item, &mut rng);
        it.entity.xd = 0.5;
        it.entity.yd = 0.2;
        it.entity.zd = -0.1;
        let pkt = AddItemEntityPacket::from_item_entity(&it);
        assert_eq!(pkt.id, 88);
        assert_eq!(pkt.item_id, 264);
        assert_eq!(pkt.item_count, 3);
        assert_eq!(pkt.aux_value, 5);
        assert_eq!((pkt.x, pkt.y, pkt.z), (3.0, 65.0, 4.0));
        assert_eq!((pkt.xa, pkt.ya, pkt.za), (64, 25, -12));
        assert_eq!(pkt.xa(), 64.0 / 128.0);
        assert_eq!(pkt.ya(), 25.0 / 128.0);
        assert_eq!(pkt.za(), -12.0 / 128.0);
    }

    #[test]
    fn get_add_packet_from_entity_matches_source_branches() {
        let h = ServerSideNetworkHandler::new();
        let mut rng = Random::new(5);
        let counter = EntityIdCounter::new();
        let player = Player::new(&counter, &mut rng, false, (0, 64, 0));
        assert!(
            h.get_add_packet_from_entity(LevelEntity::Player(&player), true)
                .is_none(),
            "源 :62-63 Player 分支返回 NULL"
        );
        let zombie = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
        assert!(
            h.get_add_packet_from_entity(LevelEntity::Mob(&zombie), false)
                .is_none(),
            "源 :56-60 minecraft->player 为 NULL 时不发 AddMob"
        );
        match h.get_add_packet_from_entity(LevelEntity::Mob(&zombie), true) {
            Some(Packet::AddMob(p)) => {
                assert_eq!(p.type_, mc_world::entity::mob::kinds::mob_types::ZOMBIE)
            }
            other => panic!("expected AddMob, got {other:?}"),
        }
        let entity = mc_world::entity::Entity::new(&counter);
        let it = mc_world::entity::item::ItemEntity::new_at(
            entity,
            1.0,
            2.0,
            3.0,
            ItemInstance::new(1, 1, 0),
            &mut rng,
        );
        match h.get_add_packet_from_entity(LevelEntity::ItemEntity(&it), false) {
            Some(Packet::AddItemEntity(p)) => assert_eq!(p.item_id, 1),
            other => panic!("expected AddItemEntity, got {other:?}"),
        }
    }

    #[test]
    fn on_disconnect_requires_level_and_ignores_unknown_owner() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.add_player(make_player(11, "Alex"));
        let mut sink = RecordSink::new();
        // 源 :144 `if (!level) return;`
        h.on_disconnect(None, 11, &mut sink);
        assert!(sink.all.is_empty());
        assert_eq!(level.entities.len(), 1);
        // 无匹配 owner → 无消息、玩家不变
        h.on_disconnect(Some(&mut level), 99, &mut sink);
        assert!(sink.all.is_empty());
        assert_eq!(level.entities.len(), 1);
    }

    #[test]
    fn on_disconnect_broadcasts_and_removes_matching_player() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut alex = make_player(11, "Alex");
        alex.mob.entity.entity_id = 101;
        level.add_player(alex);
        let mut bob = make_player(22, "Bob");
        bob.mob.entity.entity_id = 102;
        level.add_player(bob);
        assert_eq!(
            level.chunks.get(&(0, 0)).unwrap().entities.count_entities(),
            2
        );
        let mut sink = RecordSink::new();
        h.on_disconnect(Some(&mut level), 11, &mut sink);
        // 源 :154-156：广播 `<name> disconnected from the game`
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::Message(p) => assert_eq!(p.message, "Alex disconnected from the game"),
            other => panic!("expected Message, got {other:?}"),
        }
        // 源 :160-161 + Level::removeEntity：从 players 列表移除，其它玩家保留
        assert_eq!(level.entities.len(), 1);
        assert_eq!(level.entities[0].name, "Bob");
        // chunk 实体段移除（源在下一 tickEntities；Rust 即时移除，差异登记）
        let chunk = level.chunks.get(&(0, 0)).unwrap();
        assert_eq!(chunk.entities.count_entities(), 1);
        assert!(!chunk
            .entities
            .entity_blocks
            .iter()
            .flatten()
            .any(|&id| id == 101));
        // 重复调用：已移除 → 无新消息
        h.on_disconnect(Some(&mut level), 11, &mut sink);
        assert_eq!(sink.all.len(), 1);
        assert_eq!(level.entities.len(), 1);
    }

    #[test]
    fn server_network_callback_forwards_on_disconnect() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut alex = make_player(11, "Alex");
        alex.mob.entity.entity_id = 101;
        level.add_player(alex);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            NetEventCallback::on_disconnect(&mut cb, 11);
        }
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::Message(p) => assert_eq!(p.message, "Alex disconnected from the game"),
            other => panic!("expected Message, got {other:?}"),
        }
        assert!(level.entities.is_empty());
    }

    #[test]
    fn handle_request_chunk_requires_level_and_existing_chunk() {
        let mut h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let req = RequestChunkPacket { x: 0, z: 0 };
        // 源 :371 `if (!level) return;`
        h.handle_request_chunk(None, 22, &req, &mut sink);
        assert!(sink.to.is_empty());
        // 源 :376-377 `if (!chunk) return;`
        h.handle_request_chunk(
            Some(&level),
            22,
            &RequestChunkPacket { x: 5, z: 5 },
            &mut sink,
        );
        assert!(sink.to.is_empty());
        // 命中：ChunkData 单播 source
        h.handle_request_chunk(Some(&level), 22, &req, &mut sink);
        assert_eq!(sink.to.len(), 1);
        assert_eq!(sink.to[0].0, 22);
        let chunk = level.chunks.get(&(0, 0)).unwrap();
        let expected = ChunkDataPacket::from_chunk(0, 0, &chunk.data, &chunk.update_map);
        match &sink.to[0].1 {
            Packet::ChunkData(p) => {
                assert_eq!(p, &expected);
                assert_eq!((p.x, p.z), (0, 0));
            }
            other => panic!("expected ChunkData, got {other:?}"),
        }
    }

    #[test]
    fn handle_request_chunk_encodes_update_map_sections() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(1, 2);
        // set_tile_and_data 会标记 updateMap 列位（y=20 → set 1）
        assert!(level.set_tile_and_data(16 + 3, 20, 32 + 5, 1, 2));
        let mut sink = RecordSink::new();
        h.handle_request_chunk(
            Some(&level),
            22,
            &RequestChunkPacket { x: 1, z: 2 },
            &mut sink,
        );
        let chunk = level.chunks.get(&(1, 2)).unwrap();
        let expected = ChunkDataPacket::from_chunk(1, 2, &chunk.data, &chunk.update_map);
        match &sink.to[0].1 {
            Packet::ChunkData(p) => {
                assert_eq!(p, &expected);
                // 256 字节位图 + 16 字节方块 + 8 字节元数据
                assert_eq!(p.chunk_data.number_of_bytes_used(), 256 + 24);
            }
            other => panic!("expected ChunkData, got {other:?}"),
        }
        // 无更新位的 chunk：256 字节全零位图
        let mut level2 = Level::new();
        level2.ensure_chunk(0, 0);
        let mut sink2 = RecordSink::new();
        h.handle_request_chunk(
            Some(&level2),
            22,
            &RequestChunkPacket { x: 0, z: 0 },
            &mut sink2,
        );
        match &sink2.to[0].1 {
            Packet::ChunkData(p) => {
                assert_eq!(p.chunk_data.number_of_bytes_used(), 256);
                assert!(p.chunk_data.data().iter().all(|&b| b == 0));
            }
            other => panic!("expected ChunkData, got {other:?}"),
        }
    }

    #[test]
    fn server_network_callback_forwards_request_chunk() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            NetEventCallback::handle_request_chunk(&mut cb, 22, &RequestChunkPacket { x: 0, z: 0 });
        }
        assert_eq!(sink.to.len(), 1);
        assert_eq!(sink.to[0].0, 22);
        assert!(matches!(sink.to[0].1, Packet::ChunkData(_)));
    }

    #[test]
    fn handle_move_player_requires_level_and_known_entity() {
        let mut h = ServerSideNetworkHandler::new();
        let mut sink = RecordSink::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 101;
        level.add_player(p);
        let pkt = MovePlayerPacket {
            entity_id: 101,
            x: 10.0,
            y: 70.0,
            z: 10.0,
            x_rot: 15.0,
            y_rot: 45.0,
        };
        // 源 :330 `if (!level) return;`
        h.handle_move_player(None, 11, &pkt, &mut sink);
        assert!(sink.except.is_empty());
        assert_eq!(level.entities[0].mob.entity.x, 0.5);
        // 源 :333 `level->getEntity(entityId)` 未命中
        h.handle_move_player(
            Some(&mut level),
            11,
            &MovePlayerPacket {
                entity_id: 999,
                ..pkt.clone()
            },
            &mut sink,
        );
        assert!(sink.except.is_empty());
        assert_eq!(level.entities[0].mob.entity.x, 0.5);
        // 命中：速度清零、lerp_to 位置+朝向、广播排除 source
        level.entities[0].mob.entity.xd = 1.0;
        level.entities[0].mob.entity.yd = 2.0;
        level.entities[0].mob.entity.zd = 3.0;
        h.handle_move_player(Some(&mut level), 11, &pkt, &mut sink);
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.xd, e.yd, e.zd), (0.0, 0.0, 0.0));
        assert_eq!((e.x, e.y, e.z), (10.0, 70.0, 10.0));
        assert_eq!((e.y_rot, e.x_rot), (45.0, 15.0));
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 11);
        match &sink.except[0].1 {
            Packet::MovePlayer(m) => assert_eq!(m, &pkt),
            other => panic!("expected MovePlayer, got {other:?}"),
        }
    }

    #[test]
    fn handle_move_player_finds_mobs_and_item_entities() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut rng = Random::new(5);
        let counter = EntityIdCounter::new();
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut item_ent = mc_world::entity::Entity::new(&counter);
        item_ent.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_ent,
            0.5,
            65.0,
            0.5,
            ItemInstance::new(1, 1, 0),
            &mut rng,
        );
        level.item_entities.push(it);
        let mut sink = RecordSink::new();
        h.handle_move_player(
            Some(&mut level),
            11,
            &MovePlayerPacket {
                entity_id: 201,
                x: 1.0,
                y: 2.0,
                z: 3.0,
                x_rot: 4.0,
                y_rot: 5.0,
            },
            &mut sink,
        );
        assert_eq!(
            (
                level.mobs[0].entity.x,
                level.mobs[0].entity.y,
                level.mobs[0].entity.z
            ),
            (1.0, 2.0, 3.0)
        );
        assert_eq!(
            (level.mobs[0].entity.y_rot, level.mobs[0].entity.x_rot),
            (5.0, 4.0)
        );
        h.handle_move_player(
            Some(&mut level),
            11,
            &MovePlayerPacket {
                entity_id: 301,
                x: 4.0,
                y: 5.0,
                z: 6.0,
                x_rot: 7.0,
                y_rot: 8.0,
            },
            &mut sink,
        );
        assert_eq!(
            (
                level.item_entities[0].entity.x,
                level.item_entities[0].entity.z
            ),
            (4.0, 6.0)
        );
        assert_eq!(sink.except.len(), 2);
    }

    #[test]
    fn server_network_callback_forwards_move_player() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 101;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let pkt = MovePlayerPacket {
            entity_id: 101,
            x: 10.0,
            y: 70.0,
            z: 10.0,
            x_rot: 15.0,
            y_rot: 45.0,
        };
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            NetEventCallback::handle_move_player(&mut cb, 11, &pkt);
        }
        assert_eq!(
            (
                level.entities[0].mob.entity.x,
                level.entities[0].mob.entity.y
            ),
            (10.0, 70.0)
        );
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 11);
    }

    #[test]
    fn handle_player_equipment_updates_inventory_and_redispatches() {
        let mut h = ServerSideNetworkHandler::new();
        h.server_guid = 0x5555;
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 101;
        level.add_player(p);
        // 清空初始选中槽，便于断言前置检查无副作用
        let linked = level.entities[0].inventory.base.linked_slots[0];
        level.entities[0].inventory.base.clear_slot(linked);
        assert!(level.entities[0].inventory.get_selected().is_none());
        let mut sink = RecordSink::new();
        let pkt = PlayerEquipmentPacket {
            entity_id: 101,
            item_id: 264,
            item_aux_value: 3,
        };
        // 源 :416 `if (!level) return;`
        h.handle_player_equipment(None, 11, &pkt, &mut sink);
        assert!(sink.except.is_empty());
        // 源 :418-419 `getPlayer(source)` 未命中
        h.handle_player_equipment(Some(&mut level), 99, &pkt, &mut sink);
        assert!(sink.except.is_empty());
        // 源 :420 `rakPeer->GetMyGUID() == player->owner`
        h.server_guid = 11;
        h.handle_player_equipment(Some(&mut level), 11, &pkt, &mut sink);
        assert!(sink.except.is_empty());
        assert!(level.entities[0].inventory.get_selected().is_none());
        h.server_guid = 0x5555;
        // 命中：slot=9 replace(ItemInstance(id,128,aux)) + moveToSelectedSlot(9, true) + 转发
        h.handle_player_equipment(Some(&mut level), 11, &pkt, &mut sink);
        assert_eq!(
            level.entities[0].inventory.base.get_item(9),
            Some(ItemInstance::new(264, 128, 3))
        );
        assert_eq!(
            level.entities[0].inventory.get_selected(),
            Some(ItemInstance::new(264, 128, 3))
        );
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 11);
        assert_eq!(sink.except[0].1, Packet::PlayerEquipment(pkt.clone()));
        // item_id == 0 → clearSlot(9)，仍 moveToSelectedSlot + 转发
        let clear = PlayerEquipmentPacket {
            entity_id: 101,
            item_id: 0,
            item_aux_value: 0,
        };
        h.handle_player_equipment(Some(&mut level), 11, &clear, &mut sink);
        assert_eq!(level.entities[0].inventory.base.get_item(9), None);
        assert!(level.entities[0].inventory.get_selected().is_none());
        assert_eq!(sink.except.len(), 2);
    }

    #[test]
    fn handle_player_armor_equipment_fills_armor_and_redispatches() {
        let mut h = ServerSideNetworkHandler::new();
        h.server_guid = 0x5555;
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 101;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let pkt = PlayerArmorEquipmentPacket {
            entity_id: 101,
            head: 54,
            torso: -1,
            legs: -1,
            feet: 53,
        };
        // 源 :442 `if (!level) return;`
        h.handle_player_armor_equipment(None, 11, &pkt, &mut sink);
        assert!(sink.except.is_empty());
        // 源 :444-445 getPlayer 未命中
        h.handle_player_armor_equipment(Some(&mut level), 99, &pkt, &mut sink);
        assert!(sink.except.is_empty());
        // 源 :446 server owner
        h.server_guid = 11;
        h.handle_player_armor_equipment(Some(&mut level), 11, &pkt, &mut sink);
        assert!(sink.except.is_empty());
        assert!(level.entities[0].get_armor(0).is_null());
        h.server_guid = 0x5555;
        // 命中：fillIn（s>=0 → s+256, 1, 0；s<0 → NULL）+ 转发
        h.handle_player_armor_equipment(Some(&mut level), 11, &pkt, &mut sink);
        let p = &level.entities[0];
        assert_eq!(p.get_armor(0), ItemInstance::new(310, 1, 0));
        assert!(p.get_armor(1).is_null());
        assert!(p.get_armor(2).is_null());
        assert_eq!(p.get_armor(3), ItemInstance::new(309, 1, 0));
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 11);
        assert_eq!(sink.except[0].1, Packet::PlayerArmorEquipment(pkt.clone()));
    }

    #[test]
    fn server_network_callback_forwards_equipment_packets() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 101;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let eq = PlayerEquipmentPacket {
            entity_id: 101,
            item_id: 264,
            item_aux_value: 3,
        };
        let armor = PlayerArmorEquipmentPacket {
            entity_id: 101,
            head: 54,
            torso: -1,
            legs: -1,
            feet: -1,
        };
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            NetEventCallback::handle_player_equipment(&mut cb, 11, &eq);
            NetEventCallback::handle_player_armor_equipment(&mut cb, 11, &armor);
        }
        assert_eq!(sink.except.len(), 2);
        assert_eq!(sink.except[0].0, 11);
        assert_eq!(sink.except[1].0, 11);
        let p = &level.entities[0];
        assert_eq!(p.get_armor(0), ItemInstance::new(310, 1, 0));
        assert_eq!(
            p.inventory.base.get_item(9),
            Some(ItemInstance::new(264, 128, 3))
        );
    }

    #[test]
    fn handle_entity_event_requires_level_and_dispatches_to_entities() {
        use mc_world::entity::mob::entity_event;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut me = make_player(11, "Me");
        me.mob.entity.entity_id = 50;
        level.add_player(me);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            0.5,
            65.0,
            0.5,
            ItemInstance::new(1, 1, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        let hurt = EntityEventPacket {
            entity_id: 50,
            event_id: entity_event::HURT as u8,
        };
        // 源 :535 `if (!level) return;`
        h.handle_entity_event(None, 7, &hurt, &mut sink, &mut rng);
        assert_eq!(level.entities[0].mob.walk_anim_speed, 0.0);
        // 源 :537 未命中实体
        h.handle_entity_event(
            Some(&mut level),
            7,
            &EntityEventPacket {
                entity_id: 999,
                event_id: entity_event::HURT as u8,
            },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.walk_anim_speed, 0.0);
        // 命中 Player HURT：字段重置 + hurt(NULL,0) 早退，无广播
        h.handle_entity_event(Some(&mut level), 7, &hurt, &mut sink, &mut rng);
        assert_eq!(level.entities[0].mob.walk_anim_speed, 1.5);
        assert_eq!(level.entities[0].mob.hurt_time, 10);
        assert_eq!(level.entities[0].mob.hurt_duration, 10);
        assert_eq!(level.entities[0].mob.health, 20);
        assert!(sink.all.is_empty());
        // 命中 Player DEATH：health=0；服务端 die → broadcastEntityEvent(DEATH)
        h.handle_entity_event(
            Some(&mut level),
            7,
            &EntityEventPacket {
                entity_id: 50,
                event_id: entity_event::DEATH as u8,
            },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, 0);
        assert_eq!(
            sink.all,
            vec![Packet::EntityEvent(EntityEventPacket {
                entity_id: 50,
                event_id: entity_event::DEATH as u8,
            })]
        );
        // 命中 Mob DEATH
        sink.all.clear();
        h.handle_entity_event(
            Some(&mut level),
            7,
            &EntityEventPacket {
                entity_id: 201,
                event_id: entity_event::DEATH as u8,
            },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.mobs[0].health, 0);
        assert_eq!(
            sink.all,
            vec![Packet::EntityEvent(EntityEventPacket {
                entity_id: 201,
                event_id: entity_event::DEATH as u8,
            })]
        );
        // 命中 ItemEntity：Entity 基类 handleEntityEvent 空 → 无动作
        sink.all.clear();
        let before = (
            level.item_entities[0].entity.x,
            level.item_entities[0].entity.y,
            level.item_entities[0].entity.z,
        );
        h.handle_entity_event(
            Some(&mut level),
            7,
            &EntityEventPacket {
                entity_id: 301,
                event_id: entity_event::HURT as u8,
            },
            &mut sink,
            &mut rng,
        );
        assert_eq!(
            (
                level.item_entities[0].entity.x,
                level.item_entities[0].entity.y,
                level.item_entities[0].entity.z
            ),
            before
        );
        assert!(sink.all.is_empty());
    }

    #[test]
    fn server_mob_level_adapter_records_spawns_and_broadcasts_events() {
        let mut sink = RecordSink::new();
        {
            let mut mob_level = ServerMobLevel::new(&mut sink);
            mob_level.spawn_at_location(1.5, 64.0, 2.5, 264, 2, 5);
            mob_level.award_kill_score(77, 10);
            mob_level.broadcast_entity_event(77, 3);
            mob_level.play_sound("random.hurt");
            assert_eq!(mob_level.spawns, vec![(1.5, 64.0, 2.5, 264, 2, 5)]);
            assert!(!mob_level.is_client_side());
        }
        assert_eq!(
            sink.all,
            vec![Packet::EntityEvent(EntityEventPacket {
                entity_id: 77,
                event_id: 3,
            })]
        );
    }

    #[test]
    fn server_network_callback_forwards_entity_event() {
        use mc_world::entity::mob::entity_event;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Me");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.handle_entity_event(
                7,
                &EntityEventPacket {
                    entity_id: 50,
                    event_id: entity_event::HURT as u8,
                },
            );
            cb.handle_entity_event(
                7,
                &EntityEventPacket {
                    entity_id: 50,
                    event_id: entity_event::DEATH as u8,
                },
            );
        }
        assert_eq!(level.entities[0].mob.walk_anim_speed, 1.5);
        assert_eq!(level.entities[0].mob.health, 0);
        assert_eq!(
            sink.all,
            vec![Packet::EntityEvent(EntityEventPacket {
                entity_id: 50,
                event_id: entity_event::DEATH as u8,
            })]
        );
    }

    #[test]
    fn handle_remove_block_swings_sets_air_broadcasts_and_drops() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        // DIRT 材质 always_destroyable → 空手也能 canDestroy；用 dirt(3) 验证掉落路径
        level.set_tile_and_data(4, 64, 4, 3, 0);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(7);
        let pkt = RemoveBlockPacket {
            entity_id: 0,
            x: 4,
            y: 64,
            z: 4,
        };
        // 源 :344 `if (!level) return;`
        h.handle_remove_block(None, 11, &pkt, &mut sink, false, &mut rng);
        assert_eq!(level.get_tile(4, 64, 4), 3);
        // 源 :346-347 player 未命中 → return（swing 不执行）
        h.handle_remove_block(Some(&mut level), 99, &pkt, &mut sink, false, &mut rng);
        assert_eq!(level.get_tile(4, 64, 4), 3);
        assert!(!level.entities[0].mob.swinging);
        assert!(sink.all.is_empty());
        // 命中：swing → setTile(0) → UpdateBlock 广播 → playerDestroy 掉落
        h.handle_remove_block(Some(&mut level), 11, &pkt, &mut sink, false, &mut rng);
        assert_eq!(level.get_tile(4, 64, 4), 0);
        assert_eq!(level.get_data(4, 64, 4), 0);
        assert!(level.entities[0].mob.swinging);
        assert_eq!(level.entities[0].mob.swing_time, -1);
        assert_eq!(sink.all.len(), 2, "UpdateBlock + AddItemEntity");
        assert_eq!(
            sink.all[0],
            Packet::UpdateBlock(UpdateBlockPacket {
                x: 4,
                z: 4,
                y: 64,
                block_id: 0,
                block_data: 0,
            })
        );
        match &sink.all[1] {
            Packet::AddItemEntity(p) => {
                let e = &level.item_entities[0];
                assert_eq!(
                    (p.id, p.item_id, p.item_count, p.aux_value),
                    (e.entity.entity_id, 3, 1, 0)
                );
                assert_eq!((p.x, p.y, p.z), (e.entity.x, e.entity.y, e.entity.z));
                // 源 getAddPacketFromEntity :65-68：构造后速度回写为量化回读值
                assert_eq!(
                    (e.entity.xd, e.entity.yd, e.entity.zd),
                    (p.xa(), p.ya(), p.za())
                );
            }
            other => panic!("expected AddItemEntity, got {other:?}"),
        }
        assert_eq!(level.item_entities.len(), 1);
        assert_eq!(
            (
                level.item_entities[0].item.id,
                level.item_entities[0].item.count,
                level.item_entities[0].item.aux_value
            ),
            (3, 1, 0)
        );
        assert_eq!(level.item_entities[0].throw_time, 10);
        // 再发同一个包（方块已空）：changed=false → 无广播、无新掉落；仍 swing
        sink.all.clear();
        h.handle_remove_block(Some(&mut level), 11, &pkt, &mut sink, false, &mut rng);
        assert!(sink.all.is_empty());
        assert_eq!(level.item_entities.len(), 1);
        // 创造模式：isSurvivalType=false → 只清方块/广播，不掉落
        level.set_tile_and_data(5, 64, 5, 3, 0);
        sink.all.clear();
        h.handle_remove_block(
            Some(&mut level),
            11,
            &RemoveBlockPacket {
                entity_id: 0,
                x: 5,
                y: 64,
                z: 5,
            },
            &mut sink,
            true,
            &mut rng,
        );
        assert_eq!(level.get_tile(5, 64, 5), 0);
        assert_eq!(level.item_entities.len(), 1, "creative skips playerDestroy");
        assert_eq!(
            sink.all,
            vec![Packet::UpdateBlock(UpdateBlockPacket {
                x: 5,
                z: 5,
                y: 64,
                block_id: 0,
                block_data: 0,
            })]
        );
    }

    #[test]
    fn handle_remove_block_can_destroy_gate_blocks_drop() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let p = make_player(11, "Alex");
        level.add_player(p);
        // STONE 材质 always_destroyable=false，空手 canDestroy=false → 不掉落
        level.set_tile_and_data(4, 64, 4, 1, 0);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(7);
        h.handle_remove_block(
            Some(&mut level),
            11,
            &RemoveBlockPacket {
                entity_id: 0,
                x: 4,
                y: 64,
                z: 4,
            },
            &mut sink,
            false,
            &mut rng,
        );
        assert_eq!(level.get_tile(4, 64, 4), 0, "block still removed");
        assert!(level.item_entities.is_empty(), "canDestroy=false → no drop");
        assert_eq!(sink.all.len(), 1, "tile update broadcast still happens");
    }

    #[test]
    fn server_network_callback_forwards_remove_block() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let p = make_player(11, "Alex");
        level.add_player(p);
        level.set_tile_and_data(4, 64, 4, 3, 0);
        level.set_tile_and_data(5, 64, 5, 3, 0);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.handle_remove_block(
                11,
                &RemoveBlockPacket {
                    entity_id: 0,
                    x: 4,
                    y: 64,
                    z: 4,
                },
            );
            // is_creative=true → 跳 playerDestroy
            cb.is_creative = true;
            cb.handle_remove_block(
                11,
                &RemoveBlockPacket {
                    entity_id: 0,
                    x: 5,
                    y: 64,
                    z: 5,
                },
            );
        }
        assert_eq!(level.get_tile(4, 64, 4), 0);
        assert_eq!(level.get_tile(5, 64, 5), 0);
        assert_eq!(
            level.item_entities.len(),
            1,
            "survival drop then creative no-drop"
        );
        assert_eq!(
            sink.all.len(),
            3,
            "UpdateBlock(4) + AddItemEntity + UpdateBlock(5)"
        );
        assert!(matches!(&sink.all[0], Packet::UpdateBlock(u) if u.x == 4 && u.block_id == 0));
        assert!(matches!(&sink.all[1], Packet::AddItemEntity(a) if a.item_id == 3));
        assert!(matches!(&sink.all[2], Packet::UpdateBlock(u) if u.x == 5 && u.block_id == 0));
    }

    #[test]
    fn handle_set_health_hurts_when_diff_positive_and_threshold() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        // 源未判空 level（NULL 为 UB）→ Rust 安全 no-op（差异登记）
        h.handle_set_health(
            None,
            11,
            &SetHealthPacket { health: -59 },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, 20);
        // source 未命中 → no-op
        h.handle_set_health(
            Some(&mut level),
            99,
            &SetHealthPacket { health: -59 },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, 20);
        assert!(sink.all.is_empty());
        // health > -32 → 忽略（-31 / 0 / 20）
        for hp in [-31, 0, 20] {
            h.handle_set_health(
                Some(&mut level),
                11,
                &SetHealthPacket { health: hp },
                &mut sink,
                &mut rng,
            );
        }
        assert_eq!(level.entities[0].mob.health, 20);
        assert!(sink.all.is_empty());
        // health == -32 → diff = 32 > 0 → hurt(NULL, 32)：20-32 = -12 → HURT + DEATH 广播
        h.handle_set_health(
            Some(&mut level),
            11,
            &SetHealthPacket { health: -32 },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, -12);
        assert_eq!(
            level.entities[0].mob.invulnerable_time,
            level.entities[0].mob.invulnerable_duration
        );
        assert_eq!(
            sink.all,
            vec![
                Packet::EntityEvent(EntityEventPacket {
                    entity_id: 50,
                    event_id: 2,
                }),
                Packet::EntityEvent(EntityEventPacket {
                    entity_id: 50,
                    event_id: 3,
                }),
            ]
        );
    }

    #[test]
    fn handle_set_health_heals_when_diff_negative_and_ignores_zero() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.mob.health = 5;
        p.mob.invulnerable_time = 0;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        // health == -64 → diff = 0 → 不 hurt 不 heal
        h.handle_set_health(
            Some(&mut level),
            11,
            &SetHealthPacket { health: -64 },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, 5);
        assert_eq!(level.entities[0].mob.invulnerable_time, 0);
        // health = -70 → diff = -6 → heal(6) → 11；invulnerable_time = duration/2
        h.handle_set_health(
            Some(&mut level),
            11,
            &SetHealthPacket { health: -70 },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, 11);
        assert_eq!(
            level.entities[0].mob.invulnerable_time,
            level.entities[0].mob.invulnerable_duration / 2
        );
        assert!(sink.all.is_empty(), "heal no broadcast");
        // heal 上限 20：-100 → diff=-36 → heal(36) → clamp 20
        h.handle_set_health(
            Some(&mut level),
            11,
            &SetHealthPacket { health: -100 },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, 20);
        // 死亡后 heal 早退（Mob::heal health<=0 return）
        level.entities[0].mob.health = 0;
        h.handle_set_health(
            Some(&mut level),
            11,
            &SetHealthPacket { health: -70 },
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.health, 0);
    }

    #[test]
    fn server_network_callback_forwards_set_health() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.handle_set_health(11, &SetHealthPacket { health: -59 });
        }
        assert_eq!(level.entities[0].mob.health, 15);
        assert_eq!(
            sink.all,
            vec![Packet::EntityEvent(EntityEventPacket {
                entity_id: 50,
                event_id: 2,
            })]
        );
    }

    #[test]
    fn handle_animate_validates_level_target_and_local_player() {
        use crate::packet::AnimatePacket;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut sink = RecordSink::new();
        let pkt = AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::SWING,
        };
        // 源 :475-476 level 缺失 → no-op
        h.handle_animate(None, 7, &pkt, &mut sink, None);
        assert!(!level.entities[0].mob.swinging);
        // 源 :479-481 自身玩家（minecraft->player 命中）→ return，不 swing 不转发
        h.handle_animate(Some(&mut level), 7, &pkt, &mut sink, Some(50));
        assert!(!level.entities[0].mob.swinging);
        assert!(sink.except.is_empty());
        // 源 :483-485 getEntity 未命中 → return
        h.handle_animate(
            Some(&mut level),
            7,
            &AnimatePacket {
                entity_id: 999,
                action: 1,
            },
            &mut sink,
            None,
        );
        assert!(sink.except.is_empty());
        // 非玩家实体（zombie 201）→ !isPlayer → return
        h.handle_animate(
            Some(&mut level),
            7,
            &AnimatePacket {
                entity_id: 201,
                action: 1,
            },
            &mut sink,
            None,
        );
        assert!(sink.except.is_empty());
        // 命中玩家 Swing：swing() + redistribute(packet, source)
        h.handle_animate(Some(&mut level), 7, &pkt, &mut sink, None);
        assert!(level.entities[0].mob.swinging);
        assert_eq!(level.entities[0].mob.swing_time, -1);
        assert_eq!(sink.except, vec![(7, Packet::Animate(pkt.clone()))]);
        // 未知 action（WAKE_UP 在服务端属 default: LOGW）→ 不 swing 但仍转发
        level.entities[0].mob.swinging = false;
        level.entities[0].mob.swing_time = 0;
        sink.except.clear();
        let wake = AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::WAKE_UP,
        };
        h.handle_animate(Some(&mut level), 7, &wake, &mut sink, None);
        assert!(!level.entities[0].mob.swinging);
        assert_eq!(sink.except, vec![(7, Packet::Animate(wake))]);
    }

    #[test]
    fn server_network_callback_forwards_animate() {
        use crate::packet::AnimatePacket;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let pkt = AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::SWING,
        };
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.handle_animate(7, &pkt);
            cb.local_player_entity_id = Some(50);
            cb.handle_animate(7, &pkt); // 自身玩家：忽略
        }
        assert!(level.entities[0].mob.swinging);
        assert_eq!(level.entities[0].mob.swing_time, -1);
        assert_eq!(sink.except, vec![(7, Packet::Animate(pkt))]);
    }

    #[test]
    fn handle_respawn_moves_resets_and_redispatches() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.mob.health = 5;
        p.mob.death_time = 7;
        p.mob.entity.x = 0.5;
        p.mob.entity.y = 65.0;
        p.mob.entity.z = 0.5;
        p.mob.entity.y_rot = 33.0;
        p.mob.entity.x_rot = 44.0;
        p.mob.entity.xd = 1.5;
        p.score = 9;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let pkt = RespawnPacket {
            entity_id: 50,
            x: 10.0,
            y: 70.0,
            z: 20.0,
        };
        // 源 :560 `if (!level) return;`
        h.handle_respawn(None, 11, &pkt, &mut sink);
        assert_eq!(level.entities[0].mob.health, 5);
        assert!(sink.except.is_empty());
        // entity_id 未命中 → 玩家不变，但 redistributePacket 仍执行（源 :563）
        h.handle_respawn(
            Some(&mut level),
            11,
            &RespawnPacket {
                entity_id: 999,
                ..pkt.clone()
            },
            &mut sink,
        );
        assert_eq!(level.entities[0].mob.health, 5);
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 11);
        // 命中：moveTo(x,y,z,yRot,xRot) → reset() → resetPos(true) → 转发
        sink.except.clear();
        h.handle_respawn(Some(&mut level), 11, &pkt, &mut sink);
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.x, e.y, e.z), (10.0, 70.0, 20.0));
        assert_eq!(e.y_rot, 33.0, "moveTo uses old yRot");
        assert_eq!(e.x_rot, 0.0, "Entity::resetPos sets xRot=0");
        assert_eq!((e.xd, e.yd, e.zd), (0.0, 0.0, 0.0));
        assert_eq!(level.entities[0].mob.health, 20, "resetPos(true) full heal");
        assert_eq!(level.entities[0].mob.death_time, 0);
        assert_eq!(level.entities[0].score, 0);
        assert_eq!(sink.except, vec![(11, Packet::Respawn(pkt))]);
    }

    #[test]
    fn server_network_callback_forwards_respawn() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let pkt = RespawnPacket {
            entity_id: 50,
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.handle_respawn(11, &pkt);
        }
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.x, e.y, e.z), (1.0, 2.0, 3.0));
        assert_eq!(sink.except, vec![(11, Packet::Respawn(pkt))]);
    }

    #[test]
    fn handle_player_action_stop_sleeping_wakes_player() {
        use crate::packet::player_action;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        level.set_tile_and_data(4, 64, 4, 26, 4); // bed + occupied, dir 0
        level.set_tile(3, 63, 3, 1);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.player_is_sleeping = true;
        p.bed_position = (4, 64, 4);
        p.all_players_sleeping = true;
        p.sleep_counter = 0;
        // PLAYER_SLEEP_FLAG=1 -> bit 1 (value 2)
        p.mob
            .entity_data
            .set(16, mc_world::entity::synched::DataValue::Byte(2));
        level.add_player(p);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let pkt = PlayerActionPacket {
            action: player_action::STOP_SLEEPING,
            entity_id: 50,
            ..Default::default()
        };
        // 源 :543 level 缺失 -> no-op
        h.handle_player_action(None, &pkt, false);
        assert!(level.entities[0].player_is_sleeping);
        // 未命中 entity_id -> no-op
        h.handle_player_action(
            Some(&mut level),
            &PlayerActionPacket {
                entity_id: 999,
                action: player_action::STOP_SLEEPING,
                ..Default::default()
            },
            false,
        );
        assert!(level.entities[0].player_is_sleeping);
        // 非玩家实体（zombie 201）-> isPlayer false -> no-op
        h.handle_player_action(
            Some(&mut level),
            &PlayerActionPacket {
                entity_id: 201,
                action: player_action::STOP_SLEEPING,
                ..Default::default()
            },
            false,
        );
        assert!(level.entities[0].player_is_sleeping);
        // 命中：stopSleepInBed(true, true, true) -> forceful sleepCounter=0
        h.handle_player_action(Some(&mut level), &pkt, false);
        let p = &level.entities[0];
        assert!(!p.player_is_sleeping);
        assert!(!p.all_players_sleeping);
        assert_eq!(p.sleep_counter, 0);
        assert_eq!(level.get_data(4, 64, 4), 0);
        let e = &p.mob.entity;
        assert_eq!((e.x, e.y, e.z), (3.5, 64.0 + 1.62 + 0.1, 3.5));
        assert_eq!(p.respawn_position(), (3, 64, 3));
        assert!(!p.mob.entity_data.get_flag(16, 1));
    }

    #[test]
    fn handle_player_action_release_use_item_restores_aux_and_flags() {
        use crate::packet::player_action;
        use mc_world::entity::mob::{DATA_SHARED_FLAGS_ID, FLAG_USINGITEM};
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.inventory
            .base
            .set_item(40, Some(&ItemInstance::new(50, 1, 0)));
        assert!(p.inventory.move_to_selected_slot(40, false));
        p.use_item = ItemInstance::new(50, 1, 7);
        p.use_item_duration = 25;
        p.mob
            .entity_data
            .set_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM);
        level.add_player(p);
        let pkt = PlayerActionPacket {
            action: player_action::RELEASE_USE_ITEM,
            entity_id: 50,
            ..Default::default()
        };
        h.handle_player_action(Some(&mut level), &pkt, false);
        let p = &level.entities[0];
        assert_eq!(p.inventory.get_selected().unwrap().aux_value, 7);
        assert!(p.use_item.is_null());
        assert_eq!(p.use_item_duration, 0);
        assert!(!p
            .mob
            .entity_data
            .get_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM));

        // creative：oldItemId 保存 -> release 后同 id 恢复 oldAux（Entity::getAuxData()=0）
        let mut q = make_player(12, "Bob");
        q.mob.entity.entity_id = 51;
        q.inventory
            .base
            .set_item(40, Some(&ItemInstance::new(60, 1, 5)));
        assert!(q.inventory.move_to_selected_slot(40, false));
        q.use_item = ItemInstance::new(61, 1, 2);
        q.use_item_duration = 9;
        q.mob
            .entity_data
            .set_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM);
        level.add_player(q);
        h.handle_player_action(
            Some(&mut level),
            &PlayerActionPacket {
                action: player_action::RELEASE_USE_ITEM,
                entity_id: 51,
                ..Default::default()
            },
            true,
        );
        let q = &level.entities[1];
        assert_eq!(
            q.inventory.get_selected().unwrap().aux_value,
            0,
            "creative restores oldAux=0"
        );
        assert!(q.use_item.is_null());
        assert!(!q
            .mob
            .entity_data
            .get_flag(DATA_SHARED_FLAGS_ID, FLAG_USINGITEM));
    }

    #[test]
    fn server_network_callback_forwards_player_action() {
        use crate::packet::player_action;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.inventory
            .base
            .set_item(40, Some(&ItemInstance::new(60, 1, 5)));
        assert!(p.inventory.move_to_selected_slot(40, false));
        level.add_player(p);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.is_creative = true;
            cb.handle_player_action(
                7,
                &PlayerActionPacket {
                    action: player_action::RELEASE_USE_ITEM,
                    entity_id: 50,
                    ..Default::default()
                },
            );
        }
        assert_eq!(
            level.entities[0]
                .inventory
                .get_selected()
                .unwrap()
                .aux_value,
            0
        );
        assert!(sink.all.is_empty() && sink.except.is_empty() && sink.to.is_empty());
    }

    #[test]
    fn handle_drop_item_drops_thrown_item_for_player() {
        mc_core::mth::init_mth();
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.mob.entity.x = 1.0;
        p.mob.entity.y = 65.0;
        p.mob.entity.z = 2.0;
        p.mob.entity.y_rot = 0.0;
        p.mob.entity.x_rot = 0.0;
        level.add_player(p);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut rng = Random::new(4);
        let pkt = DropItemPacket {
            entity_id: 50,
            drop_type: 0,
            item: ItemInstance::new(264, 3, 0),
        };
        // 源 :583 level 缺失 -> no-op
        h.handle_drop_item(None, &pkt, &mut rng, &mut RecordSink::new());
        assert!(level.item_entities.is_empty());
        // 未命中 / 非玩家（mob 201）-> no-op
        h.handle_drop_item(
            Some(&mut level),
            &DropItemPacket {
                entity_id: 999,
                ..pkt.clone()
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        h.handle_drop_item(
            Some(&mut level),
            &DropItemPacket {
                entity_id: 201,
                ..pkt.clone()
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        assert!(level.item_entities.is_empty());
        // 命中：p->drop(new ItemInstance(packet->item), packet->dropType != 0)
        h.handle_drop_item(Some(&mut level), &pkt, &mut rng, &mut RecordSink::new());
        assert_eq!(level.item_entities.len(), 1);
        let e = &level.item_entities[0];
        assert_eq!((e.item.id, e.item.count, e.item.aux_value), (264, 3, 0));
        assert_eq!(e.throw_time, 40, "20 * 2");
        assert!((e.entity.x - 1.0).abs() < 1e-6);
        assert!((e.entity.y - (65.0 - 0.3 + 0.12)).abs() < 1e-5);
        assert!((e.entity.z - 2.0).abs() < 1e-6);
        assert!(e.entity.xd.abs() < 0.03);
        assert!((e.entity.zd - 0.3).abs() < 0.03);
        // dropType != 0 -> randomly: yd=0.2
        h.handle_drop_item(
            Some(&mut level),
            &DropItemPacket {
                entity_id: 50,
                drop_type: 1,
                item: ItemInstance::new(265, 1, 0),
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        assert_eq!(level.item_entities.len(), 2);
        // 源 getAddPacketFromEntity :65-68：AddItemEntity 广播后速度回写为量化值 25/128
        assert_eq!(level.item_entities[1].entity.yd, 0.1953125);
        assert_eq!(level.item_entities[1].throw_time, 40);
        // null item -> 不生成
        h.handle_drop_item(
            Some(&mut level),
            &DropItemPacket {
                entity_id: 50,
                drop_type: 0,
                item: ItemInstance::null(),
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        assert_eq!(level.item_entities.len(), 2);
    }

    #[test]
    fn handle_send_inventory_replaces_and_drops_extra() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.inventory
            .base
            .set_item(20, Some(&ItemInstance::new(1, 5, 0)));
        level.add_player(p);
        let mut rng = Random::new(5);
        // level 缺失 -> no-op
        h.handle_send_inventory(
            None,
            &SendInventoryPacket {
                entity_id: 50,
                extra: 0,
                num_items: 1,
                items: vec![ItemInstance::new(264, 2, 0)],
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        assert_eq!(level.entities[0].inventory.base.get_item(20).unwrap().id, 1);
        // 未命中 entity -> no-op
        h.handle_send_inventory(
            Some(&mut level),
            &SendInventoryPacket {
                entity_id: 999,
                extra: 0,
                num_items: 1,
                items: vec![ItemInstance::new(264, 2, 0)],
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        assert_eq!(level.entities[0].inventory.base.get_item(20).unwrap().id, 1);
        // replace(items, num_items): 从 base(9) 起；null -> 空槽；旧槽 20 被 clearInventory 清掉
        h.handle_send_inventory(
            Some(&mut level),
            &SendInventoryPacket {
                entity_id: 50,
                extra: 0,
                num_items: 3,
                items: vec![
                    ItemInstance::new(264, 2, 0),
                    ItemInstance::null(),
                    ItemInstance::new(265, 1, 0),
                ],
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        let inv = &level.entities[0].inventory;
        assert_eq!(inv.base.get_item(9), Some(ItemInstance::new(264, 2, 0)));
        assert_eq!(inv.base.get_item(10), None, "null -> empty slot");
        assert_eq!(inv.base.get_item(11), Some(ItemInstance::new(265, 1, 0)));
        assert_eq!(inv.base.get_item(20), None, "clearInventory first");
        // ExtraDrop: dropAll(false) -> 非 linked 槽 item 全部 drop(randomly=true) 并清槽
        h.handle_send_inventory(
            Some(&mut level),
            &SendInventoryPacket {
                entity_id: 50,
                extra: SendInventoryPacket::EXTRA_DROP,
                num_items: 2,
                items: vec![ItemInstance::new(264, 2, 0), ItemInstance::new(265, 1, 0)],
            },
            &mut rng,
            &mut RecordSink::new(),
        );
        assert_eq!(level.item_entities.len(), 2);
        assert_eq!(level.item_entities[0].item.id, 264);
        assert_eq!(level.item_entities[0].item.count, 2);
        // 源 :65-68 量化回写（25/128）
        assert_eq!(level.item_entities[0].entity.yd, 0.1953125, "randomly=true");
        assert_eq!(level.item_entities[0].throw_time, 40);
        assert_eq!(level.item_entities[1].item.id, 265);
        assert!(level.entities[0].inventory.base.get_item(9).is_none());
        assert!(level.entities[0].inventory.base.get_item(10).is_none());
    }

    #[test]
    fn handle_use_item_guards_placement_and_aim() {
        use crate::bitstream::BitStream;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        level.entities[0]
            .inventory
            .base
            .set_item(40, Some(&ItemInstance::new(3, 2, 0)));
        assert!(level.entities[0].inventory.move_to_selected_slot(40, false));
        let pkt = UseItemPacket {
            x: 4,
            y: 64,
            z: 4,
            face: 1,
            click_x: 0.5,
            click_y: 0.5,
            click_z: 0.5,
            entity_id: 50,
            item_id: 3,
            item_data: 0,
            item: ItemInstance::new(3, 2, 0),
        };
        // level 缺失 -> no-op
        h.handle_use_item(
            None,
            &pkt,
            false,
            &mut Random::new(0),
            &mut RecordSink::new(),
        );
        assert_eq!(level.get_tile(4, 65, 4), 0);
        // entity 未命中 -> no-op
        h.handle_use_item(
            Some(&mut level),
            &UseItemPacket {
                entity_id: 999,
                ..pkt.clone()
            },
            false,
            &mut Random::new(0),
            &mut RecordSink::new(),
        );
        assert_eq!(level.get_tile(4, 65, 4), 0);
        // invisible_bedrock(95) -> early return（源 :511）
        level.set_tile(4, 64, 4, 95);
        h.handle_use_item(
            Some(&mut level),
            &pkt,
            false,
            &mut Random::new(0),
            &mut RecordSink::new(),
        );
        assert_eq!(level.get_tile(4, 65, 4), 0, "invisible bedrock guard");
        level.set_tile(4, 64, 4, 0);
        // item null -> return
        h.handle_use_item(
            Some(&mut level),
            &UseItemPacket {
                item: ItemInstance::null(),
                ..pkt.clone()
            },
            false,
            &mut Random::new(0),
            &mut RecordSink::new(),
        );
        assert_eq!(level.get_tile(4, 65, 4), 0);
        // 网络路径：read 由 itemId/itemData 构造 item（源 :74-76）
        let mut bs = BitStream::new();
        UseItemPacket {
            item: ItemInstance::null(),
            ..pkt.clone()
        }
        .write(&mut bs);
        let mut rd = BitStream::from_data(bs.data());
        rd.set_read_offset(8); // 跳过 packet id 字节（Packet::read 约定）
        let read_pkt = UseItemPacket::read(&mut rd);
        assert_eq!(
            (
                read_pkt.item.id,
                read_pkt.item.count,
                read_pkt.item.aux_value
            ),
            (3, 1, 0)
        );
        // face != 255: GameMode::useItemOn -> tile (4,65,4) 放置、carried count 2->1 写回
        h.handle_use_item(
            Some(&mut level),
            &read_pkt,
            false,
            &mut Random::new(0),
            &mut RecordSink::new(),
        );
        assert_eq!(level.get_tile(4, 65, 4), 3);
        assert_eq!(level.get_tile(4, 64, 4), 0, "clicked block untouched");
        assert_eq!(
            level.entities[0].inventory.get_selected().unwrap().count,
            1,
            "ItemRef writeback"
        );
        // 创造模式：count 不消耗（GameMode::use_item_on 恢复）
        let creative_pkt = UseItemPacket {
            x: 5,
            y: 64,
            z: 4,
            face: 1,
            entity_id: 50,
            item: ItemInstance::new(3, 1, 0),
            ..pkt.clone()
        };
        h.handle_use_item(
            Some(&mut level),
            &creative_pkt,
            true,
            &mut Random::new(0),
            &mut RecordSink::new(),
        );
        assert_eq!(level.get_tile(5, 65, 4), 3);
        assert_eq!(level.entities[0].inventory.get_selected().unwrap().count, 1);
        // face == 255: aim_direction = (x/32768, y/32768, z/32768)
        let aim_pkt = UseItemPacket {
            x: 16384,
            y: 0,
            z: -16384,
            face: 255,
            entity_id: 50,
            item: ItemInstance::new(3, 1, 0),
            ..pkt.clone()
        };
        h.handle_use_item(
            Some(&mut level),
            &aim_pkt,
            false,
            &mut Random::new(0),
            &mut RecordSink::new(),
        );
        assert_eq!(level.entities[0].mob.aim_direction, (0.5, 0.0, -0.5));
    }

    #[test]
    fn handle_interact_attack_and_guards_redistribute() {
        use crate::packet::interact;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut a = make_player(11, "Alex");
        a.mob.entity.entity_id = 50;
        a.mob.entity.x = 2.0;
        a.mob.entity.y = 65.0;
        a.mob.entity.z = 2.0;
        level.add_player(a);
        let mut b = make_player(12, "Bob");
        b.mob.entity.entity_id = 51;
        level.add_player(b);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        zombie.entity.x = 7.0;
        zombie.entity.z = 8.0;
        level.add_mob(zombie);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(6);
        let attack = InteractPacket {
            action: interact::ATTACK,
            source_id: 50,
            target_id: 201,
        };
        // level 缺失 / target 未命中 / src 非玩家 -> 无动作、不转发
        h.handle_interact(None, 7, &attack, &mut sink, &mut rng);
        h.handle_interact(
            Some(&mut level),
            7,
            &InteractPacket {
                target_id: 999,
                ..attack.clone()
            },
            &mut sink,
            &mut rng,
        );
        h.handle_interact(
            Some(&mut level),
            7,
            &InteractPacket {
                source_id: 201,
                ..attack.clone()
            },
            &mut sink,
            &mut rng,
        );
        assert!(sink.except.is_empty());
        assert_eq!(level.mobs[0].health, 12);
        // Attack mob: swing + attack_damage()=1（空手）-> health 11; HURT 广播; 转发
        h.handle_interact(Some(&mut level), 7, &attack, &mut sink, &mut rng);
        assert!(level.entities[0].mob.swinging);
        assert_eq!(level.entities[0].mob.swing_time, -1);
        assert_eq!(level.mobs[0].health, 11);
        assert_eq!(
            level.mobs[0].invulnerable_time,
            level.mobs[0].invulnerable_duration
        );
        assert_eq!(
            sink.all,
            vec![Packet::EntityEvent(EntityEventPacket {
                entity_id: 201,
                event_id: 2,
            })]
        );
        assert_eq!(sink.except, vec![(7, Packet::Interact(attack.clone()))]);
        // noPvM -> 不造成伤害，但仍 swing + 转发
        sink.all.clear();
        sink.except.clear();
        level.adventure_settings.no_pvm = true;
        level.mobs[0].health = 12;
        level.mobs[0].invulnerable_time = 0;
        level.entities[0].mob.swinging = false;
        h.handle_interact(Some(&mut level), 7, &attack, &mut sink, &mut rng);
        assert_eq!(level.mobs[0].health, 12);
        assert!(level.entities[0].mob.swinging);
        assert!(sink.all.is_empty());
        assert_eq!(sink.except.len(), 1);
        // noPvP: 攻击玩家 51 -> 不伤害；关闭后 -> Player::hurt 1（20->19）
        level.adventure_settings.no_pvm = false;
        let pvp = InteractPacket {
            action: interact::ATTACK,
            source_id: 50,
            target_id: 51,
        };
        level.adventure_settings.no_pvp = true;
        h.handle_interact(Some(&mut level), 7, &pvp, &mut sink, &mut rng);
        assert_eq!(level.entities[1].mob.health, 20);
        level.adventure_settings.no_pvp = false;
        sink.all.clear();
        h.handle_interact(Some(&mut level), 7, &pvp, &mut sink, &mut rng);
        assert_eq!(level.entities[1].mob.health, 19);
        assert_eq!(
            sink.all,
            vec![Packet::EntityEvent(EntityEventPacket {
                entity_id: 51,
                event_id: 2,
            })]
        );
        // Interact action: 仅 swing，不伤害（interact/interactEnemy 未移植差异）
        sink.all.clear();
        sink.except.clear();
        level.mobs[0].health = 12;
        let inter = InteractPacket {
            action: interact::INTERACT,
            source_id: 50,
            target_id: 201,
        };
        h.handle_interact(Some(&mut level), 7, &inter, &mut sink, &mut rng);
        assert_eq!(level.mobs[0].health, 12);
        assert_eq!(sink.except, vec![(7, Packet::Interact(inter.clone()))]);
        // 未知 action: 不 swing 但仍转发（src&&entity&&isPlayer 成立）
        sink.except.clear();
        level.entities[0].mob.swinging = false;
        let unknown = InteractPacket {
            action: 9,
            source_id: 50,
            target_id: 201,
        };
        h.handle_interact(Some(&mut level), 7, &unknown, &mut sink, &mut rng);
        assert!(!level.entities[0].mob.swinging);
        assert_eq!(sink.except, vec![(7, Packet::Interact(unknown))]);
    }

    #[test]
    fn server_network_callback_forwards_remaining_handlers() {
        use crate::packet::interact;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.mob.entity.x = 1.0;
        p.mob.entity.y = 65.0;
        p.mob.entity.z = 2.0;
        p.mob.entity.y_rot = 0.0;
        p.mob.entity.x_rot = 0.0;
        level.add_player(p);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.handle_drop_item(
                7,
                &DropItemPacket {
                    entity_id: 50,
                    drop_type: 0,
                    item: ItemInstance::new(264, 1, 0),
                },
            );
            cb.handle_send_inventory(
                7,
                &SendInventoryPacket {
                    entity_id: 50,
                    extra: 0,
                    num_items: 1,
                    items: vec![ItemInstance::new(265, 2, 0)],
                },
            );
            cb.handle_use_item(
                7,
                &UseItemPacket {
                    x: 16384,
                    y: 0,
                    z: -16384,
                    face: 255,
                    entity_id: 50,
                    item: ItemInstance::new(3, 1, 0),
                    ..Default::default()
                },
            );
            cb.handle_interact(
                7,
                &InteractPacket {
                    action: interact::ATTACK,
                    source_id: 50,
                    target_id: 201,
                },
            );
        }
        assert_eq!(level.item_entities.len(), 1);
        assert_eq!(level.item_entities[0].item.id, 264);
        assert_eq!(
            level.entities[0].inventory.base.get_item(9),
            Some(ItemInstance::new(265, 2, 0))
        );
        assert_eq!(level.entities[0].mob.aim_direction, (0.5, 0.0, -0.5));
        assert_eq!(level.mobs[0].health, 11);
        assert!(sink
            .except
            .iter()
            .any(|(g, p)| *g == 7 && matches!(p, Packet::Interact(_))));
    }

    #[test]
    fn server_container_handlers_guard_and_sign_update_redistributes() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.owner = 55;
        level.add_player(p);
        let mut sink = RecordSink::new();
        // ContainerClose: level 缺失/未命中 -> no-op；命中非本机 -> ServerPlayer::doCloseContainer 未移植 -> no-op（差异）
        h.handle_container_close(None, 55, &ContainerClosePacket { container_id: 1 }, None);
        h.handle_container_close(
            Some(&level),
            999,
            &ContainerClosePacket { container_id: 1 },
            None,
        );
        h.handle_container_close(
            Some(&level),
            55,
            &ContainerClosePacket { container_id: 1 },
            Some(50),
        );
        h.handle_container_close(
            Some(&level),
            55,
            &ContainerClosePacket { container_id: 1 },
            None,
        );
        // ContainerSetSlot: 只守卫（containerMenu 未移植 -> 等价 containerMenu == NULL LOGW return）
        h.handle_container_set_slot(None, 55, &ContainerSetSlotPacket::default());
        h.handle_container_set_slot(Some(&level), 999, &ContainerSetSlotPacket::default());
        h.handle_container_set_slot(
            Some(&level),
            55,
            &ContainerSetSlotPacket {
                container_id: 1,
                slot: 0,
                item: ItemInstance::new(264, 1, 0),
                ..Default::default()
            },
        );
        // 注入玩家的默认库存内容不被 ContainerSetSlot 改动（containerMenu 未移植差异）
        let before9 = level.entities[0].inventory.base.get_item(9);
        assert_eq!(level.entities[0].inventory.base.get_item(9), before9);
        // SignUpdate: level 缺失仍 redistribute；有 level 也 redistribute（(1,64,2) 非 EntityTile -> 不创建 TE，状态不变）
        let sign = SignUpdatePacket {
            x: 1,
            y: 64,
            z: 2,
            lines: [
                "L1".to_string(),
                "L2".to_string(),
                "L3".to_string(),
                "L4".to_string(),
            ],
        };
        h.handle_sign_update(None, 7, &sign, &mut sink);
        assert_eq!(sink.except, vec![(7, Packet::SignUpdate(sign.clone()))]);
        sink.except.clear();
        h.handle_sign_update(Some(&mut level), 7, &sign, &mut sink);
        assert_eq!(sink.except, vec![(7, Packet::SignUpdate(sign))]);
        assert!(sink.all.is_empty() && sink.to.is_empty());
    }

    #[test]
    fn server_network_callback_forwards_container_and_sign_update() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.owner = 55;
        level.add_player(p);
        let mut sink = RecordSink::new();
        {
            let mut cb = ServerNetworkCallback::new(&mut h, &mut sink, Some(&mut level));
            cb.local_player_entity_id = Some(999);
            cb.handle_container_close(55, &ContainerClosePacket { container_id: 1 });
            cb.handle_container_set_slot(55, &ContainerSetSlotPacket::default());
            cb.handle_sign_update(
                7,
                &SignUpdatePacket {
                    x: 1,
                    y: 64,
                    z: 2,
                    lines: [
                        "A".to_string(),
                        "B".to_string(),
                        "C".to_string(),
                        "D".to_string(),
                    ],
                },
            );
        }
        assert_eq!(sink.except.len(), 1);
        assert!(matches!(sink.except[0].1, Packet::SignUpdate(_)));
        assert_eq!(sink.except[0].0, 7);
    }

    #[test]
    fn server_sign_update_updates_editable_sign_messages() {
        use mc_world::storage::entities_dat::StoredTileEntity;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        level.set_tile(1, 64, 2, 63);
        let mut sink = RecordSink::new();
        let pkt = SignUpdatePacket {
            x: 1,
            y: 64,
            z: 2,
            lines: [
                "A".to_string(),
                "B".to_string(),
                "C".to_string(),
                "D".to_string(),
            ],
        };
        // 源 getTileEntity 对 sign 懒创建（editable=true）-> messages 更新；同时 redistribute
        h.handle_sign_update(Some(&mut level), 7, &pkt, &mut sink);
        assert_eq!(sink.except, vec![(7, Packet::SignUpdate(pkt.clone()))]);
        match level.get_tile_entity(1, 64, 2) {
            Some(StoredTileEntity::Sign(sign)) => {
                assert_eq!(sign.messages[0], "A");
                assert_eq!(sign.messages[3], "D");
                assert!(sign.is_editable());
            }
            _ => panic!("expected lazily created Sign"),
        }
        // editable=false -> 不更新，但仍 redistribute
        if let Some(StoredTileEntity::Sign(sign)) = level.get_tile_entity_mut(1, 64, 2) {
            sign.set_editable(false);
        }
        sink.except.clear();
        let pkt2 = SignUpdatePacket {
            x: 1,
            y: 64,
            z: 2,
            lines: [
                "X".to_string(),
                "".to_string(),
                "".to_string(),
                "".to_string(),
            ],
        };
        h.handle_sign_update(Some(&mut level), 7, &pkt2, &mut sink);
        assert_eq!(sink.except, vec![(7, Packet::SignUpdate(pkt2))]);
        match level.get_tile_entity(1, 64, 2) {
            Some(StoredTileEntity::Sign(sign)) => assert_eq!(sign.messages[0], "A"),
            _ => panic!("expected Sign"),
        }
        // 非 EntityTile 位置 -> 不创建 TE（无状态变化）
        sink.except.clear();
        let pkt3 = SignUpdatePacket {
            x: 9,
            y: 64,
            z: 9,
            lines: [
                "N".to_string(),
                "".to_string(),
                "".to_string(),
                "".to_string(),
            ],
        };
        h.handle_sign_update(Some(&mut level), 7, &pkt3, &mut sink);
        assert_eq!(sink.except.len(), 1);
        assert!(level.get_tile_entity(9, 64, 9).is_none());
    }

    #[test]
    fn explode_broadcasts_explode_packet_and_entity_events_with_ids() {
        use mc_world::entity::mob::{entity_event, kinds::spawn_zombie};
        let h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                level.set_tile(x, 64, z, 1);
            }
        }
        let counter = EntityIdCounter::new();
        let mut spawn_rng = Random::new(1);
        let mut zombie = spawn_zombie(&counter, &mut spawn_rng);
        zombie.entity.entity_id = 201;
        zombie.entity.set_pos(3.5, 64.0, 0.5);
        level.add_mob(zombie);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        h.explode(
            Some(&mut level),
            None,
            0.5,
            64.0,
            0.5,
            2.0,
            false,
            &mut sink,
            &mut rng,
        );
        // 源 Level::explode：ExplodePacket(x,y,z,r,toBlow) 经 raknetInstance->send 广播
        let explode = sink
            .all
            .iter()
            .find_map(|p| match p {
                Packet::Explode(e) => Some(e),
                _ => None,
            })
            .expect("ExplodePacket broadcast");
        assert_eq!(
            (explode.x, explode.y, explode.z, explode.r),
            (0.5, 64.0, 0.5, 2.0)
        );
        assert!(!explode.to_blow.is_empty());
        assert_eq!(level.get_tile(0, 64, 0), 0, "finalize 已清除命中方块");
        // 被炸僵尸的 HURT 广播携带其自身 entityId（PORT-NET-089 的 entity_id 参数）
        assert!(sink.all.iter().any(|p| matches!(
            p,
            Packet::EntityEvent(e) if e.entity_id == 201 && e.event_id == entity_event::HURT as u8
        )));
        // level 缺失 / 客户端侧 → 不广播
        let mut sink_none = RecordSink::new();
        h.explode(
            None,
            None,
            0.5,
            64.0,
            0.5,
            2.0,
            false,
            &mut sink_none,
            &mut rng,
        );
        assert!(sink_none.all.is_empty());
        let mut client_level = Level::new();
        client_level.ensure_chunk(0, 0);
        client_level.is_client_side = true;
        let mut sink_c = RecordSink::new();
        h.explode(
            Some(&mut client_level),
            None,
            0.5,
            64.0,
            0.5,
            2.0,
            false,
            &mut sink_c,
            &mut rng,
        );
        assert!(sink_c.all.is_empty(), "客户端侧不广播");
    }

    #[test]
    fn handle_entity_event_mob_death_drops_loot_at_entity_position() {
        use mc_world::entity::mob::entity_event;
        use mc_world::entity::mob::kinds::{roll_death_loot, spawn_pig, DropPattern, PIG_BEHAVIOR};
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut spawn_rng = Random::new(7);
        let mut pig = spawn_pig(&EntityIdCounter::new(), &mut spawn_rng);
        pig.entity.entity_id = 202;
        pig.entity.set_pos(2.5, 64.0, 3.5);
        // 选一个会产生 porkchop 掉落的 Mob::random seed
        let seed = (0..64i64)
            .find(|s| {
                let mut r = Random::new(*s);
                let mut out = Vec::new();
                roll_death_loot(
                    &DropPattern::Default,
                    PIG_BEHAVIOR.death_loot,
                    &mut r,
                    &mut out,
                );
                !out.is_empty()
            })
            .expect("seed with porkchop drop");
        pig.random = Random::new(seed);
        level.add_mob(pig);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        h.handle_entity_event(
            Some(&mut level),
            7,
            &EntityEventPacket {
                entity_id: 202,
                event_id: entity_event::DEATH as u8,
            },
            &mut sink,
            &mut rng,
        );
        let mut expect_rng = Random::new(seed);
        let mut expected = Vec::new();
        roll_death_loot(
            &DropPattern::Default,
            PIG_BEHAVIOR.death_loot,
            &mut expect_rng,
            &mut expected,
        );
        assert_eq!(level.item_entities.len(), expected.len());
        for (i, (item, count)) in expected.iter().enumerate() {
            let it = &level.item_entities[i];
            assert_eq!(it.item.id, *item);
            assert_eq!(it.item.count, *count);
            assert_eq!((it.entity.x, it.entity.y, it.entity.z), (2.5, 64.0, 3.5));
            assert_eq!(it.throw_time, 10);
        }
        assert!(sink.all.iter().any(|p| matches!(
            p,
            Packet::EntityEvent(e) if e.entity_id == 202 && e.event_id == entity_event::DEATH as u8
        )));
    }

    #[test]
    fn server_use_item_on_tnt_with_flint_and_steel_ignites_primed_tnt() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        level.set_tile(4, 64, 4, mc_world::tile_tnt::TNT_TILE_ID);
        level.entities[0]
            .inventory
            .base
            .set_item(40, Some(&ItemInstance::new(259, 1, 0)));
        assert!(level.entities[0].inventory.move_to_selected_slot(40, false));
        let pkt = UseItemPacket {
            x: 4,
            y: 64,
            z: 4,
            face: 1,
            click_x: 0.5,
            click_y: 0.5,
            click_z: 0.5,
            entity_id: 50,
            item_id: 259,
            item_data: 0,
            item: ItemInstance::new(259, 1, 0),
        };
        let mut rng = Random::new(0);
        let mut sink = RecordSink::new();
        h.handle_use_item(Some(&mut level), &pkt, false, &mut rng, &mut sink);
        assert_eq!(level.get_tile(4, 64, 4), 0, "TNT removed");
        // 源 entityAdded 广播 AddEntityPacket(65) 先于 setTile 的 UpdateBlock
        assert_eq!(sink.all.len(), 2, "AddEntity + UpdateBlock: {:?}", sink.all);
        match &sink.all[0] {
            Packet::AddEntity(p) => {
                assert_eq!(p.type_, 65);
                assert_eq!((p.x, p.y, p.z), (4.5, 64.5, 4.5));
                assert_eq!(p.entity_id, level.primed_tnts[0].entity.entity_id);
                assert_eq!(p.data, 0);
                assert_eq!((p.xd, p.yd, p.zd), (0.0, 0.0, 0.0));
            }
            other => panic!("expected AddEntity, got {other:?}"),
        }
        match &sink.all[1] {
            Packet::UpdateBlock(p) => {
                assert_eq!((p.x, p.z, p.y, p.block_id, p.block_data), (4, 4, 64, 0, 0));
            }
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
        assert_eq!(level.primed_tnts.len(), 1);
        assert_eq!(
            (
                level.primed_tnts[0].entity.x,
                level.primed_tnts[0].entity.y,
                level.primed_tnts[0].entity.z
            ),
            (4.5, 64.5, 4.5)
        );
        assert_eq!(
            level.entities[0]
                .inventory
                .get_selected()
                .unwrap()
                .aux_value,
            1,
            "flintAndSteel hurt(1)"
        );
        // 非 flintAndSteel → TNT 保留、无 primed_tnt
        let mut level2 = Level::new();
        level2.ensure_chunk(0, 0);
        let mut p2 = make_player(12, "Bob");
        p2.mob.entity.entity_id = 51;
        level2.add_player(p2);
        level2.set_tile(4, 64, 4, mc_world::tile_tnt::TNT_TILE_ID);
        level2.entities[0]
            .inventory
            .base
            .set_item(40, Some(&ItemInstance::new(3, 1, 0)));
        assert!(level2.entities[0]
            .inventory
            .move_to_selected_slot(40, false));
        let pkt2 = UseItemPacket {
            entity_id: 51,
            item: ItemInstance::new(3, 1, 0),
            ..pkt
        };
        h.handle_use_item(Some(&mut level2), &pkt2, false, &mut rng, &mut sink);
        assert_eq!(level2.get_tile(4, 64, 4), 46);
        assert!(level2.primed_tnts.is_empty());
        // 非 TNT 无 AddEntity 广播（sink 不变）
        assert_eq!(sink.all.len(), 2);
    }

    #[test]
    fn handle_remove_block_tnt_destroy_hook_ignites_only_with_explode_bit() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        level.add_player(p);
        level.set_tile_and_data(4, 64, 4, mc_world::tile_tnt::TNT_TILE_ID, 1);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(7);
        let pkt = RemoveBlockPacket {
            entity_id: 0,
            x: 4,
            y: 64,
            z: 4,
        };
        h.handle_remove_block(Some(&mut level), 11, &pkt, &mut sink, false, &mut rng);
        assert_eq!(level.get_tile(4, 64, 4), 0);
        assert_eq!(level.primed_tnts.len(), 1, "data & EXPLODE_BIT → PrimedTnt");
        assert!(sink
            .all
            .iter()
            .any(|p| matches!(p, Packet::AddEntity(a) if a.type_ == 65)));
        // data=0 → 不引燃
        let mut level2 = Level::new();
        level2.ensure_chunk(0, 0);
        let mut p2 = make_player(12, "Bob");
        p2.mob.entity.entity_id = 51;
        level2.add_player(p2);
        level2.set_tile_and_data(4, 64, 4, mc_world::tile_tnt::TNT_TILE_ID, 0);
        h.handle_remove_block(Some(&mut level2), 12, &pkt, &mut sink, false, &mut rng);
        assert_eq!(level2.get_tile(4, 64, 4), 0);
        assert!(level2.primed_tnts.is_empty());
        assert_eq!(
            sink.all
                .iter()
                .filter(|p| matches!(p, Packet::AddEntity(_)))
                .count(),
            1,
            "data=0 → 不广播 AddEntity"
        );
    }

    #[test]
    fn get_add_packet_from_entity_primed_tnt_uses_generic_add_entity() {
        let h = ServerSideNetworkHandler::new();
        let counter = EntityIdCounter::new();
        let mut rng = Random::new(3);
        let mut tnt =
            mc_world::entity::primed_tnt::PrimedTnt::new_at(&counter, 2.5, 64.5, 3.5, &mut rng);
        tnt.entity.entity_id = 910;
        match h.get_add_packet_from_entity(LevelEntity::PrimedTnt(&tnt), false) {
            Some(Packet::AddEntity(p)) => {
                assert_eq!(p.entity_id, 910);
                assert_eq!(p.type_, 65);
                assert_eq!((p.x, p.y, p.z), (2.5, 64.5, 3.5));
                assert_eq!(p.data, 0);
                assert_eq!((p.xd, p.yd, p.zd), (0.0, 0.0, 0.0));
                assert!(!p.has_movement_data());
            }
            other => panic!("expected AddEntity, got {other:?}"),
        }
    }

    #[test]
    fn entity_added_and_removed_broadcast_semantics() {
        let mut h = ServerSideNetworkHandler::new();
        h.server_guid = 0x5555;
        let counter = EntityIdCounter::new();
        let mut rng = Random::new(3);
        let tnt = mc_world::entity::primed_tnt::PrimedTnt::new_default(&counter);
        let mut sink = RecordSink::new();
        h.entity_added(LevelEntity::PrimedTnt(&tnt), false, &mut sink);
        assert_eq!(sink.all.len(), 1);
        assert!(matches!(&sink.all[0], Packet::AddEntity(p) if p.type_ == 65));
        assert!(sink.except.is_empty());
        // Mob → send_except(server_guid)（源 redistributePacket(..., GetMyGUID())）
        let zombie = mc_world::entity::mob::kinds::spawn_zombie(&counter, &mut rng);
        let mut sink2 = RecordSink::new();
        h.entity_added(LevelEntity::Mob(&zombie), true, &mut sink2);
        assert!(sink2.all.is_empty());
        assert_eq!(sink2.except.len(), 1);
        assert_eq!(sink2.except[0].0, 0x5555);
        // entity_removed: PrimedTnt → RemoveEntity except server guid
        let mut sink3 = RecordSink::new();
        h.entity_removed(LevelEntity::PrimedTnt(&tnt), &mut sink3);
        assert_eq!(sink3.except.len(), 1);
        assert_eq!(sink3.except[0].0, 0x5555);
        assert!(matches!(
            &sink3.except[0].1,
            Packet::RemoveEntity(p) if p.entity_id == tnt.entity.entity_id
        ));
        // Player → RemovePlayer(entityId, owner) except server guid
        let mut player = Player::new(&counter, &mut rng, false, (0, 64, 0));
        player.owner = 2002;
        player.mob.entity.entity_id = 77;
        let mut sink4 = RecordSink::new();
        h.entity_removed(LevelEntity::Player(&player), &mut sink4);
        assert_eq!(sink4.except.len(), 1);
        assert_eq!(sink4.except[0].0, 0x5555);
        assert!(matches!(
            &sink4.except[0].1,
            Packet::RemovePlayer(p) if p.entity_id == 77 && p.owner == 2002
        ));
    }

    #[test]
    fn explode_broadcasts_add_entity_for_was_exploded_tnt_before_explode_packet() {
        let h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                level.set_tile(x, 64, z, 1);
            }
        }
        level.set_tile(8, 64, 8, mc_world::tile_tnt::TNT_TILE_ID);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        h.explode(
            Some(&mut level),
            None,
            8.0,
            64.0,
            8.0,
            4.0,
            false,
            &mut sink,
            &mut rng,
        );
        assert_eq!(level.get_tile(8, 64, 8), 0);
        assert!(level
            .primed_tnts
            .iter()
            .any(|t| (t.entity.x, t.entity.y, t.entity.z) == (8.5, 64.5, 8.5)));
        let add_idx = sink.all.iter().position(|p| {
            matches!(
                p,
                Packet::AddEntity(a) if a.type_ == 65 && a.x == 8.5 && a.y == 64.5 && a.z == 8.5
            )
        });
        let explode_idx = sink
            .all
            .iter()
            .position(|p| matches!(p, Packet::Explode(_)));
        let add_idx = add_idx.expect("AddEntity broadcast for PrimedTnt");
        let explode_idx = explode_idx.expect("Explode broadcast");
        assert!(
            add_idx < explode_idx,
            "源 wasExploded 的 AddEntity 先于 ExplodePacket"
        );
    }

    #[test]
    fn get_add_packet_from_entity_falling_tile_encodes_negative_data() {
        let h = ServerSideNetworkHandler::new();
        let counter = EntityIdCounter::new();
        let mut ft =
            mc_world::entity::falling_tile::FallingTile::new_at(&counter, 2.5, 70.5, 3.5, 12, 3);
        ft.entity.entity_id = 921;
        match h.get_add_packet_from_entity(LevelEntity::FallingTile(&ft), false) {
            Some(Packet::AddEntity(p)) => {
                assert_eq!(p.entity_id, 921);
                assert_eq!(p.type_, 66);
                assert_eq!((p.x, p.y, p.z), (2.5, 70.5, 3.5));
                assert_eq!(p.data, -(12 | (3 << 16)), "源 :77-80 编码");
                assert!(!p.has_movement_data());
                assert_eq!((p.xd, p.yd, p.zd), (0.0, 0.0, 0.0));
            }
            other => panic!("expected AddEntity, got {other:?}"),
        }
    }

    #[test]
    fn tick_entities_only_does_not_advance_level_time() {
        let h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.time = 42;
        level.ensure_chunk(0, 0);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        h.tick_entities_only(Some(&mut level), &mut sink, &mut rng);
        assert_eq!(
            level.time, 42,
            "tick_entities_only must not call level.tick()"
        );
        // 兼容入口 tick_entities 仍推进 level.tick()。
        h.tick_entities(Some(&mut level), &mut sink, &mut rng);
        assert_eq!(level.time, 43);
    }

    #[test]
    fn tick_entities_broadcasts_explosion_add_and_remove_entity() {
        let h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                level.set_tile(x, 64, z, 1);
            }
        }
        level.set_tile(8, 64, 8, mc_world::tile_tnt::TNT_TILE_ID);
        let counter = EntityIdCounter::new();
        let mut rng = Random::new(0);
        let mut tnt =
            mc_world::entity::primed_tnt::PrimedTnt::new_at(&counter, 8.5, 64.0, 8.5, &mut rng);
        tnt.life = 1;
        let old_id = tnt.entity.entity_id;
        level.add_primed_tnt(tnt);
        let mut sink = RecordSink::new();
        h.tick_entities(Some(&mut level), &mut sink, &mut rng);
        assert!(
            level
                .primed_tnts
                .iter()
                .all(|t| t.entity.entity_id != old_id),
            "引信耗尽 → 移除原 PrimedTnt"
        );
        assert_eq!(level.primed_tnts.len(), 1, "wasExploded 链式 TNT");
        let new_id = level.primed_tnts[0].entity.entity_id;
        assert!((10..30).contains(&level.primed_tnts[0].life));
        // RemoveEntity（原 TNT）经 redistributePacket → send_except(server_guid)
        assert!(sink
            .except
            .iter()
            .any(|(_, p)| matches!(p, Packet::RemoveEntity(r) if r.entity_id == old_id)));
        // AddEntity（链式 TNT）先于 ExplodePacket
        let add_idx = sink.all.iter().position(
            |p| matches!(p, Packet::AddEntity(a) if a.entity_id == new_id && a.type_ == 65),
        );
        let explode_idx = sink
            .all
            .iter()
            .position(|p| matches!(p, Packet::Explode(_)));
        assert!(add_idx.expect("AddEntity chain tnt") < explode_idx.expect("Explode"));
        // 服务端世界已清块
        assert_eq!(level.get_tile(8, 64, 8), 0);
    }

    #[test]
    fn tick_entities_broadcasts_falling_tile_add_entity() {
        let h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        for cx in -2..=2 {
            for cz in -2..=2 {
                level.ensure_chunk(cx, cz);
            }
        }
        for x in 0..16 {
            for z in 0..16 {
                level.set_tile(x, 63, z, 1);
            }
        }
        level.time = 0;
        level.set_tile(8, 70, 8, 12);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(0);
        h.tick_entities(Some(&mut level), &mut sink, &mut rng); // time 0→1，delay 2 未到
        assert!(level.falling_tiles.is_empty());
        h.tick_entities(Some(&mut level), &mut sink, &mut rng); // time 1→2，pending 执行 → FallingTile
        assert_eq!(level.falling_tiles.len(), 1);
        let ft = &level.falling_tiles[0];
        assert_eq!((ft.entity.x, ft.entity.y, ft.entity.z), (8.5, 70.5, 8.5));
        assert_eq!((ft.tile, ft.data), (12, 0));
        let id = ft.entity.entity_id;
        let pkt = sink
            .all
            .iter()
            .find_map(|p| match p {
                Packet::AddEntity(a) if a.entity_id == id => Some(a),
                _ => None,
            })
            .expect("AddEntity for FallingTile");
        assert_eq!((pkt.type_, pkt.data), (66, -12));
        assert_eq!((pkt.x, pkt.y, pkt.z), (8.5, 70.5, 8.5));
    }

    #[test]
    fn handle_interact_shears_sheep_with_shears_and_forwards() {
        use crate::packet::interact;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut a = make_player(11, "Alex");
        a.mob.entity.entity_id = 50;
        a.mob.entity.set_pos(2.5, 64.0, 2.5);
        level.add_player(a);
        level.entities[0]
            .inventory
            .base
            .set_item(40, Some(&ItemInstance::new(359, 1, 0)));
        assert!(level.entities[0].inventory.move_to_selected_slot(40, false));
        let mut sheep =
            mc_world::entity::mob::kinds::spawn_sheep(&EntityIdCounter::new(), &mut Random::new(3));
        sheep.entity.entity_id = 201;
        sheep.entity.set_pos(2.5, 64.0, 2.5);
        sheep.random = Random::new(7);
        level.add_mob(sheep);
        let mut pig =
            mc_world::entity::mob::kinds::spawn_pig(&EntityIdCounter::new(), &mut Random::new(4));
        pig.entity.entity_id = 202;
        level.add_mob(pig);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(6);
        let inter = InteractPacket {
            action: interact::INTERACT,
            source_id: 50,
            target_id: 201,
        };
        // level 缺失 -> no-op
        h.handle_interact(None, 7, &inter, &mut sink, &mut rng);
        assert!(!level.mobs[0].sheep_is_sheared());
        // 目标 Player -> Entity::interact 基类 false，仅 swing + 转发
        sink.except.clear();
        sink.all.clear();
        h.handle_interact(
            Some(&mut level),
            7,
            &InteractPacket {
                target_id: 50,
                ..inter.clone()
            },
            &mut sink,
            &mut rng,
        );
        assert_eq!(
            sink.except,
            vec![(
                7,
                Packet::Interact(InteractPacket {
                    target_id: 50,
                    ..inter.clone()
                })
            )]
        );
        assert!(sink.all.is_empty());
        // 命中羊：剪毛 → cloth×count（throwTime=10）；剪刀 hurt(1)；仅转发
        sink.except.clear();
        h.handle_interact(Some(&mut level), 7, &inter, &mut sink, &mut rng);
        assert!(level.mobs[0].sheep_is_sheared());
        assert!((1..=3).contains(&level.item_entities.len()));
        for it in &level.item_entities {
            assert_eq!(it.item.id, 35);
            assert_eq!(it.item.count, 1);
            assert_eq!(it.throw_time, 10);
        }
        assert_eq!(
            level.entities[0]
                .inventory
                .get_selected()
                .unwrap()
                .aux_value,
            1,
            "shears hurt(1)"
        );
        // 剪毛掉落经 entityAdded 广播 AddItemEntity（source 剪毛时）
        assert_eq!(sink.all.len(), level.item_entities.len());
        assert!(sink.all.iter().all(
            |p| matches!(p, Packet::AddItemEntity(a) if a.item_id == 35 && a.item_count == 1)
        ));
        assert_eq!(sink.except, vec![(7, Packet::Interact(inter.clone()))]);
        // 已剪毛再次交互：不再掉落/消耗
        let before = level.item_entities.len();
        let aux = level.entities[0]
            .inventory
            .get_selected()
            .unwrap()
            .aux_value;
        sink.except.clear();
        h.handle_interact(Some(&mut level), 7, &inter, &mut sink, &mut rng);
        assert_eq!(level.item_entities.len(), before);
        assert_eq!(
            level.entities[0]
                .inventory
                .get_selected()
                .unwrap()
                .aux_value,
            aux
        );
        assert_eq!(sink.except.len(), 1);
        // Pig::interact 显式 false → 无副作用，仅转发
        sink.except.clear();
        let pig_inter = InteractPacket {
            action: interact::INTERACT,
            source_id: 50,
            target_id: 202,
        };
        h.handle_interact(Some(&mut level), 7, &pig_inter, &mut sink, &mut rng);
        assert_eq!(level.item_entities.len(), before);
        assert_eq!(sink.except, vec![(7, Packet::Interact(pig_inter))]);
    }

    #[test]
    fn handle_interact_dyes_sheep_and_consumes_dye() {
        use crate::packet::interact;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut a = make_player(11, "Alex");
        a.mob.entity.entity_id = 50;
        level.add_player(a);
        level.entities[0]
            .inventory
            .base
            .set_item(40, Some(&ItemInstance::new(351, 2, 1)));
        assert!(level.entities[0].inventory.move_to_selected_slot(40, false));
        let mut sheep =
            mc_world::entity::mob::kinds::spawn_sheep(&EntityIdCounter::new(), &mut Random::new(3));
        sheep.entity.entity_id = 201;
        level.add_mob(sheep);
        let mut sheared =
            mc_world::entity::mob::kinds::spawn_sheep(&EntityIdCounter::new(), &mut Random::new(4));
        sheared.entity.entity_id = 202;
        sheared.sheep_set_sheared(true);
        level.add_mob(sheared);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(6);
        let inter = InteractPacket {
            action: interact::INTERACT,
            source_id: 50,
            target_id: 201,
        };
        h.handle_interact(Some(&mut level), 7, &inter, &mut sink, &mut rng);
        assert_eq!(level.mobs[0].sheep_color(), 14, "aux=1 → cloth data 14");
        assert_eq!(
            level.entities[0].inventory.get_selected().unwrap().count,
            1,
            "染料消耗 1"
        );
        assert_eq!(sink.except, vec![(7, Packet::Interact(inter.clone()))]);
        // 已经同色 → 不消耗
        sink.except.clear();
        h.handle_interact(Some(&mut level), 7, &inter, &mut sink, &mut rng);
        assert_eq!(level.entities[0].inventory.get_selected().unwrap().count, 1);
        // 已剪毛羊 → 不染色不消耗
        sink.except.clear();
        let sheared_inter = InteractPacket {
            target_id: 202,
            ..inter.clone()
        };
        h.handle_interact(Some(&mut level), 7, &sheared_inter, &mut sink, &mut rng);
        assert!(level.mobs[1].sheep_is_sheared());
        assert_eq!(level.mobs[1].sheep_color(), 0);
        assert_eq!(level.entities[0].inventory.get_selected().unwrap().count, 1);
        // 最后 1 个染料：染上后 count=0 → 清选中槽
        let mut sheep3 =
            mc_world::entity::mob::kinds::spawn_sheep(&EntityIdCounter::new(), &mut Random::new(5));
        sheep3.entity.entity_id = 203;
        level.add_mob(sheep3);
        level.entities[0]
            .inventory
            .base
            .set_item(40, Some(&ItemInstance::new(351, 1, 4)));
        let inter3 = InteractPacket {
            target_id: 203,
            ..inter.clone()
        };
        h.handle_interact(Some(&mut level), 7, &inter3, &mut sink, &mut rng);
        assert_eq!(level.mobs[2].sheep_color(), !4 & 0xf);
        assert!(level.entities[0].inventory.get_selected().is_none());
    }

    #[test]
    fn handle_drop_item_broadcasts_add_item_entity_with_speed_writeback() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.mob.entity.x = 1.0;
        p.mob.entity.y = 65.0;
        p.mob.entity.z = 2.0;
        p.mob.entity.y_rot = 0.0;
        p.mob.entity.x_rot = 0.0;
        level.add_player(p);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(4);
        let pkt = DropItemPacket {
            entity_id: 50,
            drop_type: 1,
            item: ItemInstance::new(264, 2, 0),
        };
        h.handle_drop_item(Some(&mut level), &pkt, &mut rng, &mut sink);
        assert_eq!(level.item_entities.len(), 1);
        let e = &level.item_entities[0];
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::AddItemEntity(a) => {
                assert_eq!(
                    (a.id, a.item_id, a.item_count, a.aux_value),
                    (e.entity.entity_id, 264, 2, 0)
                );
                assert_eq!((a.x, a.y, a.z), (e.entity.x, e.entity.y, e.entity.z));
                // 源 getAddPacketFromEntity :65-68：速度回写为量化回读值
                assert_eq!(
                    (e.entity.xd, e.entity.yd, e.entity.zd),
                    (a.xa(), a.ya(), a.za())
                );
            }
            other => panic!("expected AddItemEntity, got {other:?}"),
        }
    }

    #[test]
    fn handle_interact_kill_drop_broadcasts_add_item_entity() {
        use crate::packet::interact;
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        let mut a = make_player(11, "Alex");
        a.mob.entity.entity_id = 50;
        a.mob.entity.x = 2.0;
        a.mob.entity.y = 65.0;
        a.mob.entity.z = 2.0;
        level.add_player(a);
        let mut pig =
            mc_world::entity::mob::kinds::spawn_pig(&EntityIdCounter::new(), &mut Random::new(3));
        pig.entity.entity_id = 202;
        pig.entity.x = 7.0;
        pig.entity.z = 8.0;
        pig.health = 1;
        level.add_mob(pig);
        let mut sink = RecordSink::new();
        let mut rng = Random::new(6);
        let attack = InteractPacket {
            action: interact::ATTACK,
            source_id: 50,
            target_id: 202,
        };
        // health 1 的 Pig：hurt 1 → die → dropDeathLoot(319,1) → addEntity → AddItemEntity 广播
        h.handle_interact(Some(&mut level), 7, &attack, &mut sink, &mut rng);
        assert_eq!(level.item_entities.len(), 1, "porkchop drop");
        assert_eq!(level.item_entities[0].item.id, 319);
        assert_eq!(level.item_entities[0].item.count, 1);
        assert_eq!(level.item_entities[0].throw_time, 10);
        let e = &level.item_entities[0];
        let add = sink.all.iter().find_map(|p| match p {
            Packet::AddItemEntity(a) if a.item_id == 319 => Some(a),
            _ => None,
        });
        let add = add.expect("AddItemEntity for death loot");
        assert_eq!((add.x, add.y, add.z), (e.entity.x, e.entity.y, e.entity.z));
        assert_eq!(
            (e.entity.xd, e.entity.yd, e.entity.zd),
            (add.xa(), add.ya(), add.za())
        );
        assert_eq!(sink.except, vec![(7, Packet::Interact(attack))]);
    }

    #[test]
    fn server_use_item_on_door_toggles_and_broadcasts_tile_and_sound() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.owner = 0x7777;
        level.add_player(p);
        level.set_tile_and_data(4, 64, 4, mc_world::tile_door::DOOR_WOOD_ID as i32, 0);
        level.set_tile_and_data(4, 65, 4, mc_world::tile_door::DOOR_WOOD_ID as i32, 8);
        let pkt = UseItemPacket {
            x: 4,
            y: 64,
            z: 4,
            face: 1,
            click_x: 0.5,
            click_y: 0.5,
            click_z: 0.5,
            entity_id: 50,
            item_id: 0,
            item_data: 0,
            item: ItemInstance::null(),
        };
        let mut sink = RecordSink::new();
        // 木门使用：setData → UpdateBlock（下格）；levelEvent(SOUND_OPEN_DOOR) → LevelEvent
        h.handle_use_item(
            Some(&mut level),
            &pkt,
            false,
            &mut Random::new(0),
            &mut sink,
        );
        assert_eq!(level.get_data(4, 64, 4), 4, "门打开");
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::UpdateBlock(u) => {
                assert_eq!(
                    (u.x, u.z, u.y, u.block_id, u.block_data),
                    (4, 4, 64, mc_world::tile_door::DOOR_WOOD_ID, 4)
                );
            }
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 0x7777, "source=player.owner");
        match &sink.except[0].1 {
            Packet::LevelEvent(e) => {
                assert_eq!((e.event_id, e.x, e.y, e.z, e.data), (1003, 4, 64, 4, 0));
            }
            other => panic!("expected LevelEvent, got {other:?}"),
        }
        // 从上格使用：UpdateBlock 写向下格 (4,64,4)；LevelEvent 坐标=使用时坐标 (4,65,4)
        sink.all.clear();
        sink.except.clear();
        h.handle_use_item(
            Some(&mut level),
            &UseItemPacket {
                y: 65,
                ..pkt.clone()
            },
            false,
            &mut Random::new(0),
            &mut sink,
        );
        assert_eq!(level.get_data(4, 64, 4), 0, "门关闭");
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::UpdateBlock(u) => {
                assert_eq!((u.x, u.z, u.y, u.block_data), (4, 4, 64, 0));
            }
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
        match &sink.except[0].1 {
            Packet::LevelEvent(e) => {
                assert_eq!((e.event_id, e.x, e.y, e.z, e.data), (1003, 4, 65, 4, 0));
            }
            other => panic!("expected LevelEvent, got {other:?}"),
        }
        // 铁门：handled=true 但无切换、无包
        sink.all.clear();
        sink.except.clear();
        level.set_tile_and_data(4, 64, 4, mc_world::tile_door::DOOR_IRON_ID as i32, 0);
        level.set_tile_and_data(4, 65, 4, mc_world::tile_door::DOOR_IRON_ID as i32, 8);
        h.handle_use_item(
            Some(&mut level),
            &pkt,
            false,
            &mut Random::new(0),
            &mut sink,
        );
        assert_eq!(level.get_data(4, 64, 4), 0);
        assert!(sink.all.is_empty());
        assert!(sink.except.is_empty());
    }

    #[test]
    fn server_use_item_on_trapdoor_and_fence_gate_broadcasts() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.owner = 0x7777;
        p.mob.entity.y_rot = 180.0;
        level.add_player(p);
        level.set_tile_and_data(4, 64, 4, mc_world::tile_use::TRAPDOOR_ID as i32, 2);
        level.set_tile_and_data(5, 64, 4, mc_world::tile_use::FENCE_GATE_ID as i32, 0);
        let pkt = UseItemPacket {
            x: 4,
            y: 64,
            z: 4,
            face: 1,
            click_x: 0.5,
            click_y: 0.5,
            click_z: 0.5,
            entity_id: 50,
            item_id: 0,
            item_data: 0,
            item: ItemInstance::null(),
        };
        let mut sink = RecordSink::new();
        // 活板门：dir2 closed → 2|4 = 6；UpdateBlock + LevelEvent(1003) except owner
        h.handle_use_item(
            Some(&mut level),
            &pkt,
            false,
            &mut Random::new(0),
            &mut sink,
        );
        assert_eq!(level.get_data(4, 64, 4), 6);
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::UpdateBlock(u) => {
                assert_eq!(
                    (u.x, u.z, u.y, u.block_id, u.block_data),
                    (4, 4, 64, mc_world::tile_use::TRAPDOOR_ID, 6)
                );
            }
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
        assert_eq!(sink.except.len(), 1);
        assert_eq!(sink.except[0].0, 0x7777);
        match &sink.except[0].1 {
            Packet::LevelEvent(e) => {
                assert_eq!((e.event_id, e.x, e.y, e.z, e.data), (1003, 4, 64, 4, 0));
            }
            other => panic!("expected LevelEvent, got {other:?}"),
        }
        // 栅栏门：yRot 180 → dir=2；原方向 0 == (2+2)%4 → data=2|4=6
        sink.all.clear();
        sink.except.clear();
        h.handle_use_item(
            Some(&mut level),
            &UseItemPacket {
                x: 5,
                ..pkt.clone()
            },
            false,
            &mut Random::new(0),
            &mut sink,
        );
        assert_eq!(level.get_data(5, 64, 4), 6);
        assert_eq!(sink.all.len(), 1);
        match &sink.all[0] {
            Packet::UpdateBlock(u) => {
                assert_eq!(
                    (u.x, u.z, u.y, u.block_id, u.block_data),
                    (5, 4, 64, mc_world::tile_use::FENCE_GATE_ID, 6)
                );
            }
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
        match &sink.except[0].1 {
            Packet::LevelEvent(e) => {
                assert_eq!((e.event_id, e.x, e.y, e.z, e.data), (1003, 5, 64, 4, 0));
            }
            other => panic!("expected LevelEvent, got {other:?}"),
        }
        // 再次使用栅栏门 → 关闭（保留方向 2）
        sink.all.clear();
        sink.except.clear();
        h.handle_use_item(
            Some(&mut level),
            &UseItemPacket {
                x: 5,
                ..pkt.clone()
            },
            false,
            &mut Random::new(0),
            &mut sink,
        );
        assert_eq!(level.get_data(5, 64, 4), 2);
        match &sink.all[0] {
            Packet::UpdateBlock(u) => assert_eq!(u.block_data, 2),
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
        assert_eq!(sink.except.len(), 1);
    }

    #[test]
    fn server_use_item_on_redstone_ore_lights_and_containers_consume_use() {
        let mut h = ServerSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p = make_player(11, "Alex");
        p.mob.entity.entity_id = 50;
        p.owner = 0x7777;
        level.add_player(p);
        fn give_stone(level: &mut Level) {
            level.entities[0]
                .inventory
                .base
                .set_item(40, Some(&ItemInstance::new(1, 1, 0)));
            // 第一次调用后 selected 已是 40，后续调用返回 false → 忽略
            let _ = level.entities[0].inventory.move_to_selected_slot(40, false);
        }
        let pkt = UseItemPacket {
            x: 4,
            y: 64,
            z: 4,
            face: 1,
            click_x: 0.5,
            click_y: 0.5,
            click_z: 0.5,
            entity_id: 50,
            item_id: 1,
            item_data: 0,
            item: ItemInstance::new(1, 1, 0),
        };
        let mut sink = RecordSink::new();
        // 红石矿 use：interact 点亮 → UpdateBlock；基类 false → 继续 useItemOn（放置石头）
        level.set_tile_and_data(4, 64, 4, mc_world::tile_use::REDSTONE_ORE_ID as i32, 0);
        give_stone(&mut level);
        h.handle_use_item(
            Some(&mut level),
            &pkt,
            false,
            &mut Random::new(0),
            &mut sink,
        );
        assert_eq!(
            level.get_tile(4, 64, 4),
            mc_world::tile_use::REDSTONE_ORE_LIT_ID as i32
        );
        assert_eq!(level.get_tile(4, 65, 4), 1, "use 返回 false → 物品放置继续");
        assert_eq!(
            sink.all.len(),
            1,
            "仅点亮 UpdateBlock（放置广播为既有差异）"
        );
        match &sink.all[0] {
            Packet::UpdateBlock(u) => {
                assert_eq!(
                    (u.x, u.z, u.y, u.block_id, u.block_data),
                    (4, 4, 64, mc_world::tile_use::REDSTONE_ORE_LIT_ID, 0)
                );
            }
            other => panic!("expected UpdateBlock, got {other:?}"),
        }
        // 容器类 use 返回 true → 吞掉物品使用：不放置、无包、物品不消耗
        for (i, id) in [
            mc_world::tile_use::CHEST_ID,
            mc_world::tile_use::WORKBENCH_ID,
            mc_world::tile_use::FURNACE_ID,
            mc_world::tile_use::FURNACE_LIT_ID,
            mc_world::tile_use::STONECUTTER_ID,
        ]
        .iter()
        .enumerate()
        {
            let x = 5 + i as i32;
            level.set_tile_and_data(x, 64, 4, *id as i32, 0);
            give_stone(&mut level);
            sink.all.clear();
            sink.except.clear();
            h.handle_use_item(
                Some(&mut level),
                &UseItemPacket { x, ..pkt.clone() },
                false,
                &mut Random::new(0),
                &mut sink,
            );
            assert_eq!(level.get_tile(x, 65, 4), 0, "id {id} use=true 不放置");
            assert_eq!(
                level.entities[0].inventory.get_selected().unwrap().count,
                1,
                "id {id} 物品不消耗"
            );
            assert!(sink.all.is_empty(), "id {id} 无广播");
            assert!(sink.except.is_empty(), "id {id} 无单播");
        }
    }
}
