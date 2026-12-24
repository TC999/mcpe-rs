//! 源 `network/ServerSideNetworkHandler.{h,cpp}`（PORT-NET-010）—— 广播/监听器子集部分移植。
//!
//! 本卡覆盖不依赖 `Minecraft` / `ServerPlayer` / 实体工厂 / 容器菜单的部分：
//! - `redistributePacket`（`rakPeer->Send(..., fromPlayer, true)`）、`displayGameMessage`；
//! - `tileChanged` / `tileEvent` / `levelEvent`（LevelListener 广播）；
//! - `getPlayer`、`popPendingPlayer`、`onNewClient`（仅日志）、`allowIncomingConnections` 标志。
//!
//! 其余处理（`handle(Login/Ready/...)`、`getAddPacketFromEntity`、`entityAdded/Removed`、
//! `onDisconnect` 的等级移除流程）依赖尚未移植的服务端实体与菜单系统，留到后续卡。

use crate::net_event_callback::NetEventCallback;
use crate::packet::*;
use mc_core::consts::{NETWORK_PROTOCOL_LOWEST_SUPPORTED_VERSION, NETWORK_PROTOCOL_VERSION};
use mc_world::entity::mob::player::Player;
use mc_world::level::Level;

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

    /// 源 `handle(const RakNetGUID& source, LoginPacket* packet)`（:171-192）的前置检查、
    /// 版本判定与 `LoginStatusPacket` 单播回应子集。
    ///
    /// 源在 `Success` 之后继续：`new ServerPlayer`、`gameMode->initAbilities`、设置 `owner/name`、
    /// 入 `_pendingPlayers`、`getCubes` 抬升与 `moveTo`、单播 `StartGamePacket`；这些依赖尚未移植的
    /// ServerPlayer / Level 碰撞接口，留到后续卡（差异登记）。
    ///
    /// `level` 对应源成员 `Level* level`（`None` = NULL）。返回 `None` 表示前置检查拦截未回应；
    /// `Some(status)` 表示已向 `source` 单播回应该状态。
    pub fn handle_login(
        &mut self,
        level: Option<&Level>,
        source: u64,
        packet: &LoginPacket,
        sink: &mut dyn ServerPacketSink,
    ) -> Option<i32> {
        level?;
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
    ) {
        let Some(level) = level else {
            return;
        };
        if packet.type_ == ready::CLIENTGENERATION {
            self.on_ready_client_generation(&mut *level, source, sink);
        }
        if packet.type_ == ready::REQUESTEDCHUNKS {
            self.on_ready_requested_chunks(&mut *level, source, sink);
        }
    }

    /// 源 `onReady_ClientGeneration(const RakNetGUID& source)`（:244-307）的 Player 子集。
    ///
    /// `popPendingPlayer` → 单播 `SetTimePacket(level->getTime())` → 对已存在玩家逐个单播
    /// `AddPlayerPacket(player)`（`getArmorTypeHash() != 0` 时追加 `PlayerArmorEquipmentPacket`）→
    /// `level->addEntity(newPlayer)` → 广播 `AddPlayerPacket(newPlayer)` 给其余客户端。
    ///
    /// 差异：`getAddPacketFromEntity`（遍历 `level->entities` 发非 Player 的加包）与 GUI
    /// "joined the game" 消息未移植（后续卡）。
    pub fn on_ready_client_generation(
        &mut self,
        level: &mut Level,
        source: u64,
        sink: &mut dyn ServerPacketSink,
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
}

/// 把 `ServerSideNetworkHandler` 接到 `NetEventCallback` 回调面的适配器（PORT-NET-054）。
///
/// 源 `ServerSideNetworkHandler` 直接继承 `NetEventCallback`；Rust 版以参数注入 `ServerPacketSink`
/// 与关卡引用（`level` 对应源成员 `Level* level`，`None` 对应 NULL）。
pub struct ServerNetworkCallback<'a> {
    pub handler: &'a mut ServerSideNetworkHandler,
    pub sink: &'a mut dyn ServerPacketSink,
    pub level: Option<&'a mut Level>,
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
        }
    }
}

impl NetEventCallback for ServerNetworkCallback<'_> {
    fn handle_login(&mut self, source: u64, packet: &LoginPacket) {
        let level = self.level.as_deref();
        self.handler
            .handle_login(level, source, packet, &mut *self.sink);
    }

    fn handle_ready(&mut self, source: u64, packet: &ReadyPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_ready(level, source, packet, &mut *self.sink);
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
        let level = Level::new();
        let login = LoginPacket {
            client_name: "Steve".to_string(),
            client_network_version: NETWORK_PROTOCOL_VERSION,
            client_network_lowest_supported_version: NETWORK_PROTOCOL_VERSION,
        };
        // 源 :173 `if (!level) return;`
        assert_eq!(h.handle_login(None, 22, &login, &mut sink), None);
        assert!(sink.to.is_empty());
        // 源 :174 `if (!_allowIncoming) return;`
        assert_eq!(h.handle_login(Some(&level), 22, &login, &mut sink), None);
        assert!(sink.to.is_empty());
        h.allow_incoming_connections(true);
        assert_eq!(
            h.handle_login(Some(&level), 22, &login, &mut sink),
            Some(login_status::SUCCESS)
        );
        assert_eq!(sink.to.len(), 1);
        let (guid, packet) = &sink.to[0];
        assert_eq!(*guid, 22, "回应必须单播给 source");
        match packet {
            Packet::LoginStatus(p) => assert_eq!(p.status, login_status::SUCCESS),
            other => panic!("expected LoginStatus, got {other:?}"),
        }
    }

    #[test]
    fn handle_login_version_decision_matrix() {
        let mut h = ServerSideNetworkHandler::new();
        h.allow_incoming_connections(true);
        let level = Level::new();
        let mut sink = RecordSink::new();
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
                h.handle_login(Some(&level), source, &login(*version, *lowest), &mut sink),
                Some(*expected),
                "case {i}: version={version} lowest={lowest}"
            );
        }
        assert_eq!(sink.to.len(), cases.len());
        for (i, (guid, packet)) in sink.to.iter().enumerate() {
            assert_eq!(*guid, 100 + i as u64);
            match packet {
                Packet::LoginStatus(p) => assert_eq!(p.status, cases[i].2),
                other => panic!("expected LoginStatus, got {other:?}"),
            }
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
        h.handle_ready(None, 22, &gen, &mut sink);
        assert!(sink.to.is_empty() && sink.except.is_empty());
        assert_eq!(h.pending_players.len(), 1);
        // UNDEFINED：两个 if 都不命中
        let undef = ReadyPacket {
            type_: ready::UNDEFINED,
        };
        h.handle_ready(Some(&mut level), 22, &undef, &mut sink);
        assert!(sink.to.is_empty() && sink.except.is_empty());
        // REQUESTEDCHUNKS：tileEntities 未移植 → 无包、不消费 pending
        let req = ReadyPacket {
            type_: ready::REQUESTEDCHUNKS,
        };
        h.handle_ready(Some(&mut level), 22, &req, &mut sink);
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
        );
        // to：SetTime + AddPlayer(Alex) + PlayerArmorEquipment(Alex)
        assert_eq!(sink.to.len(), 3);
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
        );
        assert!(sink.to.is_empty() && sink.except.is_empty());
        assert!(level.entities.is_empty());
    }
}
