//! PORT-NET-117（ADR-002 阶段 4c）：「MultiplayerSession」真实 UDP loopback 集成测试。
//!
//! 测试内最小服务端（`UdpRakPeer` + `RakNetInstance::host` + 最小 `NetEventCallback`），
//! 不依赖 `mc-server`。

use std::collections::BTreeMap;
use std::time::Duration;

use mc_client::multiplayer::MultiplayerSession;
use mc_client::play::Game;
use mc_net::net_event_callback::NetEventCallback;
use mc_net::packet::*;
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::RakNetInstance;
use mc_world::level::Level;
use mc_world::level_data::GameType;

/// 测试内最小服务端的状态（回调）。
#[derive(Default)]
struct ServerState {
    logins: Vec<LoginPacket>,
    ready_types: Vec<i8>,
    requested: Vec<(i32, i32)>,
    outbox: Vec<(u64, Packet)>,
    /// 收到 Login 后回的 LoginStatus 状态码（None = 不回）。
    login_status: Option<i32>,
    /// 登录成功时是否附带 StartGame。
    send_start_game: bool,
    start_game: StartGamePacket,
    /// 收到 RequestChunk 时是否回 ChunkData。
    answer_chunks: bool,
    chunk_packets: BTreeMap<(i32, i32), ChunkDataPacket>,
    /// 收到第 N 个 RequestChunk 后额外注入的 UpdateBlock（用于缓冲回放用例）。
    inject_update_block: Option<(usize, UpdateBlockPacket)>,
    /// 登录成功时（StartGame 之前）附带发送的包。
    pre_start_packets: Vec<Packet>,
    // PORT-NET-123：客户端动作包记录。
    move_players: Vec<MovePlayerPacket>,
    equipment: Vec<PlayerEquipmentPacket>,
    removed: Vec<RemoveBlockPacket>,
    use_items: Vec<UseItemPacket>,
    animates: Vec<AnimatePacket>,
    // PORT-NET-135：LocalPlayer 动作包记录。
    drop_items: Vec<DropItemPacket>,
    set_healths: Vec<SetHealthPacket>,
    send_inventories: Vec<SendInventoryPacket>,
    player_actions: Vec<PlayerActionPacket>,
    container_closes: Vec<ContainerClosePacket>,
}

impl NetEventCallback for ServerState {
    fn handle_login(&mut self, source: u64, packet: &LoginPacket) {
        self.logins.push(packet.clone());
        if let Some(status) = self.login_status {
            self.outbox
                .push((source, Packet::LoginStatus(LoginStatusPacket { status })));
        }
        for packet in &self.pre_start_packets {
            self.outbox.push((source, packet.clone()));
        }
        if self.login_status == Some(login_status::SUCCESS) && self.send_start_game {
            self.outbox
                .push((source, Packet::StartGame(self.start_game.clone())));
        }
    }

    fn handle_ready(&mut self, _source: u64, packet: &ReadyPacket) {
        self.ready_types.push(packet.type_);
    }

    fn handle_request_chunk(&mut self, source: u64, packet: &RequestChunkPacket) {
        self.requested.push((packet.x, packet.z));
        if self.answer_chunks {
            if let Some(chunk) = self.chunk_packets.get(&(packet.x, packet.z)) {
                self.outbox.push((source, Packet::ChunkData(chunk.clone())));
            }
        }
        if let Some((at, block)) = &self.inject_update_block {
            if self.requested.len() == *at {
                self.outbox
                    .push((source, Packet::UpdateBlock(block.clone())));
            }
        }
    }

    fn handle_move_player(&mut self, _source: u64, packet: &MovePlayerPacket) {
        self.move_players.push(packet.clone());
    }

    fn handle_player_equipment(&mut self, _source: u64, packet: &PlayerEquipmentPacket) {
        self.equipment.push(packet.clone());
    }

    fn handle_remove_block(&mut self, _source: u64, packet: &RemoveBlockPacket) {
        self.removed.push(packet.clone());
    }

    fn handle_use_item(&mut self, _source: u64, packet: &UseItemPacket) {
        self.use_items.push(packet.clone());
    }

    fn handle_animate(&mut self, _source: u64, packet: &AnimatePacket) {
        self.animates.push(packet.clone());
    }

    fn handle_drop_item(&mut self, _source: u64, packet: &DropItemPacket) {
        self.drop_items.push(packet.clone());
    }

    fn handle_set_health(&mut self, _source: u64, packet: &SetHealthPacket) {
        self.set_healths.push(packet.clone());
    }

    fn handle_send_inventory(&mut self, _source: u64, packet: &SendInventoryPacket) {
        self.send_inventories.push(packet.clone());
    }

    fn handle_player_action(&mut self, _source: u64, packet: &PlayerActionPacket) {
        self.player_actions.push(packet.clone());
    }

    fn handle_container_close(&mut self, _source: u64, packet: &ContainerClosePacket) {
        self.container_closes.push(packet.clone());
    }
}

struct TestServer {
    peer: UdpRakPeer,
    instance: RakNetInstance,
    state: ServerState,
}

impl TestServer {
    fn start(guid: u64) -> Self {
        let mut peer = UdpRakPeer::new(guid);
        let mut instance = RakNetInstance::new();
        assert!(
            instance.host("Test Server", 0, 4, &mut peer),
            "test server should bind a UDP port"
        );
        TestServer {
            peer,
            instance,
            state: ServerState::default(),
        }
    }

    fn port(&self) -> u16 {
        self.peer.local_port().expect("local port")
    }

    fn tick(&mut self, now_ms: u64) {
        let TestServer {
            peer,
            instance,
            state,
            ..
        } = self;
        peer.update(now_ms as u32);
        instance.run_events(Some(state as &mut dyn NetEventCallback), peer, now_ms);
        let out = std::mem::take(&mut state.outbox);
        for (guid, packet) in out {
            instance.send_to(guid, &packet, peer);
        }
    }

    fn send(&mut self, guid: u64, packet: Packet) {
        self.instance.send_to(guid, &packet, &mut self.peer);
    }
}

fn pump(server: &mut TestServer, client: &mut MultiplayerSession, now: &mut u64) {
    server.tick(*now);
    client.tick(*now);
    *now += 10;
    std::thread::sleep(Duration::from_millis(1));
}

fn pump_until(
    server: &mut TestServer,
    client: &mut MultiplayerSession,
    now: &mut u64,
    mut done: impl FnMut(&TestServer, &MultiplayerSession) -> bool,
    what: &str,
) {
    for _ in 0..2000 {
        pump(server, client, now);
        if done(server, client) {
            return;
        }
    }
    panic!("timeout waiting for {what}");
}

/// 预生成 256 块 ChunkData；(0,0) 含 (3,20,5) tile=1 data=2，其余为空区块。
fn build_chunk_packets() -> BTreeMap<(i32, i32), ChunkDataPacket> {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile_and_data(3, 20, 5, 1, 2));
    let mut map = BTreeMap::new();
    for x in 0..16 {
        for z in 0..16 {
            let chunk = level.ensure_chunk(x, z);
            map.insert(
                (x, z),
                ChunkDataPacket::from_chunk(x, z, &chunk.data, &chunk.update_map),
            );
        }
    }
    map
}

fn start_game_packet() -> StartGamePacket {
    StartGamePacket {
        level_seed: 1234,
        level_generator_version: 0,
        game_type: GameType::Creative.as_int(),
        entity_id: 50,
        x: 4.0,
        y: 66.0,
        z: 5.0,
    }
}

fn configured_server() -> TestServer {
    let mut server = TestServer::start(1001);
    server.state.login_status = Some(login_status::SUCCESS);
    server.state.send_start_game = true;
    server.state.start_game = start_game_packet();
    server.state.answer_chunks = true;
    server.state.chunk_packets = build_chunk_packets();
    server
}

#[test]
fn client_world_tick_advances_time_and_sky_darken_only() {
    let mut server = configured_server();
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.level().is_some(),
        "start game",
    );
    let time0 = client.level().expect("level").time;
    let tick0 = client.level().expect("level").entities[0]
        .mob
        .entity
        .tick_count;
    client.tick_level();
    {
        let level = client.level().expect("level");
        assert_eq!(
            level.time,
            time0 + 1,
            "MultiPlayerLevel::tick：doTickTime 时间 +1"
        );
        assert_eq!(level.sky_darken, level.get_sky_darken(1.0));
        assert!(
            level.entities[0].mob.entity.tick_count > tick0,
            "tickEntities 应驱动 Player::baseTick"
        );
    }
    // 源 `MultiPlayerLevel::tick`：`adventureSettings.doTickTime == false` → 不推进时间。
    client
        .level_mut()
        .expect("level")
        .adventure_settings
        .do_tick_time = false;
    let t = client.level().expect("level").time;
    client.tick_level();
    assert_eq!(client.level().expect("level").time, t);
    // 源 `MultiPlayerLevel` 覆写：addToTickNextTick 空 / tickPendingTicks false / tickTiles 空。
    {
        let level = client.level_mut().expect("level");
        level.tick_next_tick_set.clear();
        level.add_to_tick_next_tick(3, 20, 5, 1, 0);
        assert!(level.tick_next_tick_set.is_empty(), "addToTickNextTick 空");
        assert!(level.tick_tiles().is_empty(), "tickTiles 空");
        assert!(!level.tick_pending_ticks(true), "tickPendingTicks false");
    }
}

#[test]
fn connect_login_start_game_and_chunk_data_reach_level() {
    let mut server = configured_server();
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    assert!(!client.instance.is_server);
    assert!(!client.is_logged_in());
    assert!(client.is_active());
    assert!(client.level().is_none());
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |s, _| !s.state.logins.is_empty(),
        "client login",
    );
    assert_eq!(server.state.logins[0].client_name, "Steve");
    assert_eq!(
        server.state.logins[0].client_network_version,
        mc_core::consts::NETWORK_PROTOCOL_VERSION
    );
    assert_eq!(
        server.state.logins[0].client_network_lowest_supported_version,
        mc_core::consts::NETWORK_PROTOCOL_VERSION
    );
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.level().is_some(),
        "start game creates level",
    );
    assert!(client.is_logged_in());
    assert_eq!(client.server_guid(), 1001);
    assert_eq!(client.instance.server_guid, 1001);
    assert_eq!(client.client.handler.server_guid, 1001);
    {
        let level = client.level().expect("level");
        assert!(level.is_client_side);
        assert_eq!(level.seed, 1234);
        assert_eq!(level.shared_spawn_pos(), (8, 64, 8));
        assert_eq!(level.entities.len(), 1);
        let player = &level.entities[0];
        assert_eq!(player.owner, 2002);
        assert_eq!(player.mob.entity.entity_id, 50);
        assert_eq!(
            (
                player.mob.entity.x,
                player.mob.entity.y,
                player.mob.entity.z
            ),
            (4.0, 66.0, 5.0)
        );
        assert_eq!(player.mob.entity.x_rot, 0.0);
        assert!(player.abilities.mayfly && player.abilities.instabuild);
    }
    assert_eq!(client.client.local_player_entity_id, Some(50));
    assert!(client.client.is_creative);
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |s, _| {
            s.state.ready_types.contains(&ready::CLIENTGENERATION) && !s.state.requested.is_empty()
        },
        "ready clientgeneration and first request chunk",
    );
    assert_eq!(server.state.requested[0], (0, 0));
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |s, c| {
            c.client.handler.are_all_chunks_loaded()
                && s.state.ready_types.contains(&ready::REQUESTEDCHUNKS)
        },
        "all chunks loaded and ready requested chunks",
    );
    assert_eq!(server.state.requested.len(), 256);
    let level = client.level().expect("level");
    assert_eq!(level.chunks.len(), 256);
    assert_eq!(level.get_tile(3, 20, 5), 1);
    assert_eq!(level.get_data(3, 20, 5), 2);
    assert!(client.client.handler.is_chunk_loaded(0, 0));
}

#[test]
fn start_game_required_before_level_packets() {
    let mut server = TestServer::start(1001);
    server.state.login_status = Some(login_status::SUCCESS);
    server.state.send_start_game = false;
    let mut packets = build_chunk_packets();
    let chunk = packets.remove(&(0, 0)).expect("chunk (0,0)");
    server.state.pre_start_packets = vec![
        Packet::SetTime(SetTimePacket { time: 6000 }),
        Packet::ChunkData(chunk),
        Packet::UpdateBlock(UpdateBlockPacket {
            x: 1,
            z: 1,
            y: 20,
            block_id: 3,
            block_data: 0,
        }),
    ];
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.is_logged_in(),
        "login success",
    );
    for _ in 0..10 {
        pump(&mut server, &mut client, &mut now);
    }
    assert!(client.level().is_none(), "StartGame 前没有 Level");
    assert!(!client.client.handler.is_chunk_loaded(0, 0));
    assert!(client.client.handler.buffered_block_updates.is_empty());
    assert_eq!(server.state.logins.len(), 1);
}

#[test]
fn set_time_applies_after_start_game() {
    let mut server = configured_server();
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.level().is_some(),
        "start game",
    );
    server.send(2002, Packet::SetTime(SetTimePacket { time: 6000 }));
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.level().map(|l| l.time) == Some(6000),
        "set time applied",
    );
}

#[test]
fn buffered_update_block_replayed_when_all_chunks_loaded() {
    let mut server = configured_server();
    server.state.inject_update_block = Some((
        2,
        UpdateBlockPacket {
            x: 15 * 16 + 3,
            z: 15 * 16 + 5,
            y: 20,
            block_id: 7,
            block_data: 1,
        },
    ));
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |s, c| {
            c.client.handler.are_all_chunks_loaded()
                && s.state.ready_types.contains(&ready::REQUESTEDCHUNKS)
        },
        "all chunks loaded",
    );
    for _ in 0..5 {
        pump(&mut server, &mut client, &mut now);
    }
    assert_eq!(server.state.requested.len(), 256);
    let level = client.level().expect("level");
    assert_eq!(level.get_tile(15 * 16 + 3, 20, 15 * 16 + 5), 7);
    assert_eq!(level.get_data(15 * 16 + 3, 20, 15 * 16 + 5), 1);
    assert!(client.client.handler.buffered_block_updates.is_empty());
}

#[test]
fn update_block_applies_directly_to_loaded_chunk() {
    let mut server = configured_server();
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |s, c| {
            c.client.handler.are_all_chunks_loaded()
                && s.state.ready_types.contains(&ready::REQUESTEDCHUNKS)
        },
        "all chunks loaded",
    );
    server.send(
        2002,
        Packet::UpdateBlock(UpdateBlockPacket {
            x: 10,
            z: 10,
            y: 20,
            block_id: 3,
            block_data: 0,
        }),
    );
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.level().map(|l| l.get_tile(10, 20, 10)) == Some(3),
        "update block applied",
    );
}

#[test]
fn login_failures_set_disconnection_message() {
    for (status, expected) in [
        (
            login_status::FAILED_CLIENT_OLD,
            "Could not connect: Outdated client!",
        ),
        (
            login_status::FAILED_SERVER_OLD,
            "Could not connect: Outdated server!",
        ),
    ] {
        let mut server = TestServer::start(1001);
        server.state.login_status = Some(status);
        server.state.send_start_game = false;
        let port = server.port();
        let mut client =
            MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
        let mut now = 1000u64;
        pump_until(
            &mut server,
            &mut client,
            &mut now,
            |_, c| c.client.handler.disconnection_message.is_some(),
            "login failure message",
        );
        assert_eq!(
            client.client.handler.disconnection_message.as_deref(),
            Some(expected)
        );
        assert!(!client.is_logged_in());
        assert!(client.level().is_none());
    }
}

#[test]
fn connection_attempt_failure_sets_unable_to_connect() {
    let probe = std::net::UdpSocket::bind("127.0.0.1:0").expect("probe socket");
    let port = probe.local_addr().expect("probe addr").port();
    drop(probe);
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("attempt starts");
    assert!(!client.client.unable_to_connect);
    let mut now = 0u64;
    for _ in 0..20 {
        client.tick(now);
        now += 1000;
    }
    assert!(client.client.unable_to_connect);
}

#[test]
fn disconnect_clears_client_side_and_keeps_local_player() {
    let mut server = configured_server();
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.level().is_some(),
        "start game",
    );
    server.send(
        2002,
        Packet::AddPlayer(AddPlayerPacket {
            owner: 3003,
            name: "Bob".to_string(),
            entity_id: 60,
            x: 1.0,
            y: 66.0,
            z: 1.0,
            ..Default::default()
        }),
    );
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.level().map(|l| l.entities.len()) == Some(2),
        "remote player added",
    );
    client.client.on_disconnect(0);
    assert!(client.client.disconnected);
    let level = client.level().expect("level");
    assert!(!level.is_client_side);
    assert_eq!(level.entities.len(), 1);
    assert_eq!(level.entities[0].mob.entity.entity_id, 50);
}

#[test]
fn session_disconnect_clears_login_and_peer() {
    let mut server = configured_server();
    let port = server.port();
    let mut client =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |_, c| c.is_logged_in(),
        "login success",
    );
    client.disconnect();
    assert!(!client.is_logged_in());
    assert!(!client.instance.is_server);
    assert!(!client.is_active());
}

#[test]
fn discovery_join_connects_to_selected_server() {
    use mc_client::server_list::ServerDiscovery;
    use mc_net::raknet_instance::{SystemAddress, APP_IDENTIFIER};

    let mut server = configured_server();
    let port = server.port();
    // 源 `Minecraft::locateMultiplayer`：pingForHosts + isLookingForMultiplayer。
    let mut discovery = ServerDiscovery::locate(2002, 19132, 0);
    assert!(discovery.is_looking);
    // 模拟收到 offline pong（`runEvents` 会把 pong 写入 availableServers）。
    let addr = SystemAddress {
        binary_address: u32::from_le_bytes([127, 0, 0, 1]),
        port,
    };
    let idx = discovery.instance.handle_unconnected_pong(
        "MCCPP;Demo;Test Server",
        addr,
        100,
        APP_IDENTIFIER,
        false,
    );
    assert!(idx >= 0);
    let servers = discovery.visible_servers();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].name, "Test Server");
    // 源 `Minecraft::joinMultiplayer(selectedServer)` → raknetInstance->connect。
    let selected = servers[0].clone();
    let mut client = discovery
        .join(&selected, 2002, "Steve")
        .expect("join starts connection");
    assert!(
        !discovery.is_looking,
        "joinMultiplayer 清 isLookingForMultiplayer"
    );
    // 选中服务器实际收发：真实 UDP 登录成功。
    let mut now = 1000u64;
    pump_until(
        &mut server,
        &mut client,
        &mut now,
        |s, c| !s.state.logins.is_empty() && c.is_logged_in(),
        "discovery join login",
    );
    assert_eq!(server.state.logins[0].client_name, "Steve");
}

fn pump_game(server: &mut TestServer, game: &mut Game, now: &mut u64) {
    server.tick(*now);
    game.tick_network();
    game.tick();
    *now += 10;
    std::thread::sleep(Duration::from_millis(1));
}

#[test]
fn remote_game_sends_move_equipment_remove_and_use_item_packets() {
    use mc_world::item_instance::ItemInstance;

    let mut server = configured_server();
    let port = server.port();
    let session =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut game = Game::new_remote(session);
    let mut now = 1000u64;
    for _ in 0..2000 {
        pump_game(&mut server, &mut game, &mut now);
        let all_chunks = game
            .remote
            .as_ref()
            .map(|s| s.client.handler.are_all_chunks_loaded())
            .unwrap_or(false);
        if game.level.seed == 1234 && game.level.chunks.len() == 256 && all_chunks {
            break;
        }
    }
    assert_eq!(game.level.seed, 1234);
    assert_eq!(game.level.chunks.len(), 256);
    // ChunkData 逐块标记脏区块（源 LevelRenderer tileChanged → RenderChunk，PORT-NET-130）。
    let dirty = game.take_dirty_chunks();
    // 网络层按列标脏 → 展开为该列 8 个 16³ 子块（PORT-NET-145）
    assert!(
        dirty.contains(&(0, 0, 0)),
        "ChunkData 标记 chunk (0,0) 的 cy=0 子块脏"
    );
    assert!(
        dirty.contains(&(15, 0, 15)),
        "ChunkData 标记 chunk (15,15) 的 cy=0 子块脏"
    );
    assert!(!server.state.move_players.is_empty(), "MovePlayer sent");
    // 位置/旋转变化 → MovePlayer（y - heightOffset；实体 id=50）
    for _ in 0..10 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let e = game.level.entities[game.player_index].mob.entity.clone();
    let mp = server
        .state
        .move_players
        .last()
        .expect("move player")
        .clone();
    assert_eq!(mp.entity_id, 50);
    assert_eq!(mp.x, e.x);
    assert_eq!(mp.y, e.y - e.height_offset);
    assert_eq!(mp.z, e.z);
    assert_eq!(mp.x_rot, e.x_rot);
    assert_eq!(mp.y_rot, e.y_rot);
    // 装备变化 → PlayerEquipmentPacket
    let item = ItemInstance::new(1, 1, 0);
    {
        let p = game.player_mut();
        p.inventory.base.set_item(0, Some(&item));
        p.inventory.select_slot(0);
    }
    for _ in 0..10 {
        pump_game(&mut server, &mut game, &mut now);
    }
    assert!(
        server
            .state
            .equipment
            .iter()
            .any(|p| p.entity_id == 50 && p.item_id == 1),
        "PlayerEquipment sent: {:?}",
        server.state.equipment
    );
    // UseItem：右键（命中方块）→ UseItemPacket
    game.selected_slot = 0;
    game.player_mut().inventory.select_slot(0);
    game.hit = Some((1, 20, 1, 1));
    game.use_item_on();
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let ui = server.state.use_items.last().expect("use item");
    assert_eq!((ui.x, ui.y, ui.z, ui.face), (1, 20, 1, 1));
    assert_eq!(ui.entity_id, 50);
    assert_eq!(ui.item_id, 1);
    assert_eq!((ui.click_x, ui.click_y, ui.click_z), (0.5, 0.5, 0.5));
    // 破坏方块（创造）→ RemoveBlockPacket
    game.hit = Some((3, 20, 5, 1));
    game.start_destroy();
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let rb = server.state.removed.last().expect("remove block");
    assert_eq!((rb.x, rb.y, rb.z), (3, 20, 5));
    assert_eq!(rb.entity_id, 50);
    // Animate(Swing)：源 `LocalPlayer::swing`（左键命中方块，Minecraft.cpp:931-937）→ AnimatePacket
    game.hit = Some((1, 20, 1, 1));
    game.handle_input(&mc_platform::window::InputEvent::MouseButton {
        button: 0,
        pressed: true,
    });
    game.handle_input(&mc_platform::window::InputEvent::MouseButton {
        button: 0,
        pressed: false,
    });
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    assert!(
        server
            .state
            .animates
            .iter()
            .any(|a| a.entity_id == 50 && a.action == AnimatePacket::SWING),
        "Animate(Swing) sent: {:?}",
        server.state.animates
    );
}

/// PORT-NET-135：LocalPlayer 动作包触发（UseItem face=255 / RELEASE_USE_ITEM / DropItem /
/// SetHealth(fall) / SendInventory(die) / STOP_SLEEPING / ContainerClose）。
#[test]
fn remote_game_sends_local_player_action_packets() {
    use mc_world::item_instance::ItemInstance;

    let mut server = configured_server();
    let port = server.port();
    let session =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut game = Game::new_remote(session);
    let mut now = 5000u64;
    for _ in 0..2000 {
        pump_game(&mut server, &mut game, &mut now);
        let all_chunks = game
            .remote
            .as_ref()
            .map(|s| s.client.handler.are_all_chunks_loaded())
            .unwrap_or(false);
        if game.level.seed == 1234 && game.level.chunks.len() == 256 && all_chunks {
            break;
        }
    }
    assert!(game.is_remote_synced());
    assert!(game.level.is_client_side, "联机客户端 Level::isClientSide");

    // ---- UseItem(face=255)：源 GameMode::useItem（GameMode.cpp:114-130）----
    {
        let p = game.player_mut();
        p.abilities.instabuild = true;
        // 选槽 0 链接到背包真实槽 9（源 getSelected 经 linkedSlots 链；空 selected 不直接指向 items 0..8）
        p.inventory
            .base
            .set_item(9, Some(&ItemInstance::new(261, 1, 0))); // 源 Item::bow id=261
        assert!(p.inventory.base.link_slot(0, 9, false));
        p.inventory.select_slot(0);
        p.mob.aim_direction = (0.0, 0.0, 1.0);
    }
    game.use_item();
    // 源 ItemInstance::use → BowItem::use → startUsingItem(20*60*60)（BowItem.h:44-51）
    assert_eq!(game.player().use_item.id, 261);
    assert_eq!(game.player().use_item_duration, 20 * 60 * 60);
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let ui = server.state.use_items.last().expect("UseItem(face=255)");
    assert_eq!(ui.face, 255);
    assert_eq!(ui.entity_id, 50);
    assert_eq!(ui.item_id, 261);
    assert_eq!((ui.x, ui.y, ui.z), (0, 0, 32768));

    // ---- PlayerAction(RELEASE_USE_ITEM)：源 Minecraft::handleMouseDown（:920-924）----
    game.tick();
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    assert!(
        server
            .state
            .player_actions
            .iter()
            .any(|p| p.action == player_action::RELEASE_USE_ITEM
                && p.entity_id == 50
                && (p.x, p.y, p.z, p.face) == (0, 0, 0, 0)),
        "PlayerAction(RELEASE_USE_ITEM) sent"
    );
    assert!(
        game.player().use_item.is_null(),
        "releaseUsingItem → stopUsingItem"
    );

    // ---- DropItem：源 WIN32 调试键 O 丢弃主背包（Minecraft.cpp:813-817）----
    game.player_mut()
        .inventory
        .base
        .set_item(9, Some(&ItemInstance::new(1, 2, 0)));
    game.handle_key_pressed(b'O' as i32);
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    // O 键会遍历槽 9..36（含默认背包物品）；断言目标槽物品已发出且槽已清空
    let drop = server
        .state
        .drop_items
        .iter()
        .find(|d| d.entity_id == 50 && d.item.id == 1)
        .expect("DropItem(1,2)");
    assert_eq!((drop.item.id, drop.item.count), (1, 2));
    assert_eq!(drop.drop_type, 0);
    assert!(game.player().inventory.base.get_item(9).is_none());

    // ---- SetHealth（fall damage）：LocalPlayer::causeFallDamage + Entity::checkFallDamage ----
    game.player_mut().mob.entity.on_ground = true;
    game.player_mut().mob.entity.fall_distance = 6.0;
    game.check_local_fall_damage(0.0);
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let hp = server.state.set_healths.last().expect("SetHealth(fall)");
    assert_eq!(hp.health, SetHealthPacket::HEALTH_MODIFY_OFFSET + 3); // ceil(6 - 3) = 3
    assert_eq!(game.player().mob.entity.fall_distance, 0.0);

    // ---- SendInventory（die）：LocalPlayer::die（LocalPlayer.cpp:368-386）----
    game.player_mut().mob.health = 0;
    game.tick();
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let inv = server
        .state
        .send_inventories
        .last()
        .expect("SendInventory(die)");
    let expected_items = game.player().inventory.base.container_size() as i16
        - mc_world::inventory::MAX_SELECTION_SIZE as i16;
    assert_eq!(inv.entity_id, 50);
    assert_eq!(inv.extra, SendInventoryPacket::EXTRA_DROP);
    // 源 SendInventoryPacket：`Inventory::MAX_SELECTION_SIZE..getContainerSize()` 的槽数
    assert_eq!(inv.num_items, expected_items);
    assert_eq!(inv.items.len(), inv.num_items as usize + 4);
    assert!(game.player().inventory.base.get_item(9).is_none());

    // ---- PlayerAction(STOP_SLEEPING)：LocalPlayer::stopSleepInBed（客户端动作）----
    // 触发点（InBedScreen / 床交互）窗口 UI 未移植 → 直接调用客户端层动作（差异登记 PORT-NET-135）。
    game.stop_sleeping(true, true, true);
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    assert!(server
        .state
        .player_actions
        .iter()
        .any(|p| p.action == player_action::STOP_SLEEPING && p.entity_id == 50));

    // ---- ContainerClose：LocalPlayer::closeContainer（客户端动作）----
    // 触发点（容器界面 ESC/关闭）窗口 UI 未移植 → 直接调用客户端层动作（差异登记 PORT-NET-135）。
    game.close_container(7);
    for _ in 0..5 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let cc = server
        .state
        .container_closes
        .last()
        .expect("ContainerClose");
    assert_eq!(cc.container_id, 7);
}

/// PORT-NET-137：联机 ContainerOpenPacket → 容器屏请求；ContainerClosePacket → 关闭容器屏请求。
#[test]
fn remote_game_surfaces_container_open_and_close() {
    let mut server = configured_server();
    let port = server.port();
    let session =
        MultiplayerSession::connect("127.0.0.1", port, 2002, "Steve").expect("client connects");
    let mut game = Game::new_remote(session);
    let mut now = 9000u64;
    for _ in 0..2000 {
        pump_game(&mut server, &mut game, &mut now);
        let all_chunks = game
            .remote
            .as_ref()
            .map(|s| s.client.handler.are_all_chunks_loaded())
            .unwrap_or(false);
        if game.level.seed == 1234 && all_chunks {
            break;
        }
    }
    assert!(game.is_remote_synced());
    server.send(
        2002,
        Packet::ContainerOpen(ContainerOpenPacket {
            container_id: 7,
            type_: 0,
            size: 27,
            title: "Chest".to_string(),
        }),
    );
    for _ in 0..20 {
        pump_game(&mut server, &mut game, &mut now);
    }
    let req = game
        .take_container_screen()
        .expect("ContainerOpen surfaces container screen request");
    assert_eq!(req.container_id, 7);
    assert_eq!(req.type_, 0);
    assert_eq!(req.size, 27);
    assert_eq!(req.title, "Chest");
    server.send(
        2002,
        Packet::ContainerClose(ContainerClosePacket { container_id: 7 }),
    );
    for _ in 0..20 {
        pump_game(&mut server, &mut game, &mut now);
    }
    assert!(
        game.take_server_container_close(),
        "ContainerClose surfaces close request"
    );
}
