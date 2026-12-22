//! 源 `network/ServerSideNetworkHandler.{h,cpp}`（PORT-NET-010）—— 广播/监听器子集部分移植。
//!
//! 本卡覆盖不依赖 `Minecraft` / `ServerPlayer` / 实体工厂 / 容器菜单的部分：
//! - `redistributePacket`（`rakPeer->Send(..., fromPlayer, true)`）、`displayGameMessage`；
//! - `tileChanged` / `tileEvent` / `levelEvent`（LevelListener 广播）；
//! - `getPlayer`、`popPendingPlayer`、`onNewClient`（仅日志）、`allowIncomingConnections` 标志。
//!
//! 其余处理（`handle(Login/Ready/...)`、`getAddPacketFromEntity`、`entityAdded/Removed`、
//! `onDisconnect` 的等级移除流程）依赖尚未移植的服务端实体与菜单系统，留到后续卡。

use crate::packet::*;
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc_core::random::Random;
    use mc_world::entity::EntityIdCounter;

    struct RecordSink {
        all: Vec<Packet>,
        except: Vec<(u64, Packet)>,
    }
    impl RecordSink {
        fn new() -> Self {
            RecordSink {
                all: Vec::new(),
                except: Vec::new(),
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
}
