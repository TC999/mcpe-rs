//! PORT-NET-103（ADR-002 阶段 4a）：`NetServer` 网络主循环的真实 UDP 端到端测试。
//!
//! 覆盖：启动/登录/StartGame、Ready 转正、区块请求、广播排除（MovePlayer）、
//! 连接超时清理、双客户端互见、端口占用失败。

use std::time::Duration;

use mc_net::client_handler::{ClientNetworkCallback, ClientSideNetworkHandler, PacketSink};
use mc_net::net_event_callback::NetEventCallback;
use mc_net::packet::login_status::SUCCESS;
use mc_net::packet::{
    ready, AddPlayerPacket, AnimatePacket, ChunkDataPacket, LevelEventPacket, LoginStatusPacket,
    MessagePacket, MovePlayerPacket, Packet, ReadyPacket, RequestChunkPacket, SetEntityDataPacket,
    SetHealthPacket, SetTimePacket, StartGamePacket,
};
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::RakNetInstance;
use mc_server::net_server::{NetServer, NetServerConfig};
use mc_world::entity::mob::player::{
    DATA_PLAYER_FLAGS_ID, MAX_HEALTH, PLAYER_SLEEP_FLAG, SLEEP_DURATION,
};
use mc_world::level::TICKS_PER_DAY;
use mc_world::level_data::GameType;

#[derive(Default)]
struct VecSink {
    sent: Vec<Packet>,
}

impl PacketSink for VecSink {
    fn send(&mut self, packet: Packet) {
        self.sent.push(packet);
    }
}

#[derive(Default)]
struct Recorder {
    login_statuses: Vec<i32>,
    start_games: Vec<StartGamePacket>,
    set_times: Vec<i32>,
    add_players: Vec<AddPlayerPacket>,
    chunks: Vec<ChunkDataPacket>,
    move_players: Vec<MovePlayerPacket>,
    set_healths: Vec<i32>,
    level_events: Vec<i16>,
    animates: Vec<(i32, i8)>,
    set_entity_datas: Vec<(i32, Vec<i32>)>,
    #[allow(dead_code)]
    messages: Vec<String>,
}

struct RecordingCallback<'a> {
    inner: ClientNetworkCallback<'a>,
    rec: &'a mut Recorder,
}

impl NetEventCallback for RecordingCallback<'_> {
    fn on_connect(&mut self, host_guid: u64) {
        self.inner.on_connect(host_guid);
    }

    fn on_unable_to_connect(&mut self) {
        self.inner.on_unable_to_connect();
    }

    fn on_disconnect(&mut self, guid: u64) {
        self.inner.on_disconnect(guid);
    }

    fn handle_login_status(&mut self, source: u64, packet: &LoginStatusPacket) {
        self.rec.login_statuses.push(packet.status);
        self.inner.handle_login_status(source, packet);
    }

    fn handle_start_game(&mut self, _source: u64, packet: &StartGamePacket) {
        self.rec.start_games.push(packet.clone());
    }

    fn handle_set_time(&mut self, source: u64, packet: &SetTimePacket) {
        self.rec.set_times.push(packet.time);
        self.inner.handle_set_time(source, packet);
    }

    fn handle_add_player(&mut self, _source: u64, packet: &AddPlayerPacket) {
        self.rec.add_players.push(packet.clone());
    }

    fn handle_chunk_data(&mut self, _source: u64, packet: &ChunkDataPacket) {
        self.rec.chunks.push(packet.clone());
    }

    fn handle_message(&mut self, source: u64, packet: &MessagePacket) {
        self.rec.messages.push(packet.message.clone());
        self.inner.handle_message(source, packet);
    }

    fn handle_move_player(&mut self, _source: u64, packet: &MovePlayerPacket) {
        self.rec.move_players.push(packet.clone());
    }

    fn handle_set_health(&mut self, _source: u64, packet: &SetHealthPacket) {
        self.rec.set_healths.push(packet.health);
    }

    fn handle_level_event(&mut self, _source: u64, packet: &LevelEventPacket) {
        self.rec.level_events.push(packet.event_id);
    }

    fn handle_set_entity_data(&mut self, _source: u64, packet: &SetEntityDataPacket) {
        self.rec.set_entity_datas.push((
            packet.id,
            packet
                .packed_items
                .iter()
                .map(|item| item.get_id())
                .collect(),
        ));
    }

    fn handle_animate(&mut self, _source: u64, packet: &AnimatePacket) {
        self.rec.animates.push((packet.entity_id, packet.action));
    }
}

struct TestClient {
    guid: u64,
    name: String,
    peer: UdpRakPeer,
    inst: RakNetInstance,
    handler: ClientSideNetworkHandler,
    sink: VecSink,
    rec: Recorder,
}

impl TestClient {
    fn connect(guid: u64, name: &str, port: u16) -> Self {
        let mut peer = UdpRakPeer::new(guid);
        let mut inst = RakNetInstance::new();
        assert!(
            inst.connect("127.0.0.1", port as i32, &mut peer),
            "client should start connection attempt"
        );
        TestClient {
            guid,
            name: name.to_string(),
            peer,
            inst,
            handler: ClientSideNetworkHandler::new(),
            sink: VecSink::default(),
            rec: Recorder::default(),
        }
    }

    fn send(&mut self, packet: Packet) {
        self.inst.send(&packet, &mut self.peer);
    }

    fn pump(&mut self, now_ms: u64) {
        self.peer.update(now_ms as u32);
        let name = self.name.clone();
        {
            let mut cb = RecordingCallback {
                inner: ClientNetworkCallback::new(&mut self.handler, &mut self.sink, name),
                rec: &mut self.rec,
            };
            cb.inner.my_guid = self.guid;
            self.inst.run_events(Some(&mut cb), &mut self.peer, now_ms);
        }
        for packet in self.sink.sent.drain(..) {
            self.inst.send(&packet, &mut self.peer);
        }
    }

    fn send_ready(&mut self) {
        self.send(Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }));
    }
}

fn start_server(guid: u64) -> NetServer {
    let mut config = NetServerConfig::new(guid);
    config.port = 0;
    config.server_name = "Test Server".to_string();
    // 这些用例只验证网络闭环；世界生成由 `world_generation_on_start_serves_chunks` 单独覆盖。
    config.generate_world = false;
    NetServer::start(config).expect("server should bind a UDP port")
}

fn pump_pair(server: &mut NetServer, client: &mut TestClient, now: &mut u64) {
    server.tick(*now);
    client.pump(*now);
    *now += 10;
    std::thread::sleep(Duration::from_millis(1));
}

fn pump_until_logged_in(server: &mut NetServer, client: &mut TestClient, now: &mut u64) {
    for _ in 0..800 {
        pump_pair(server, client, now);
        if client.inst.is_logged_in {
            return;
        }
    }
    panic!("client should log in over real UDP");
}

fn pump_until_player_ready(server: &mut NetServer, client: &mut TestClient, now: &mut u64) {
    for _ in 0..800 {
        pump_pair(server, client, now);
        if !client.rec.set_times.is_empty() && server.player_count() == 1 {
            return;
        }
    }
    panic!("client should be promoted after Ready(CLIENTGENERATION)");
}

#[test]
fn login_delivers_start_game_and_pends_player() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    assert_eq!(server.handler.server_guid, 1001);
    assert!(server.handler.allow_incoming);
    assert_eq!(server.connection_count(), 0);

    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);

    assert_eq!(client.inst.server_guid, 1001);
    assert!(client.rec.login_statuses.contains(&SUCCESS));
    assert_eq!(client.rec.start_games.len(), 1);
    let start = &client.rec.start_games[0];
    assert_eq!(start.game_type, GameType::Creative.as_int());
    assert_eq!(server.handler.pending_players.len(), 1);
    assert_eq!(server.handler.pending_players[0].owner, 2002);
    assert_eq!(server.handler.pending_players[0].name, "Steve");
    assert_eq!(
        start.entity_id,
        server.handler.pending_players[0].mob.entity.entity_id
    );
    assert_eq!(server.connection_count(), 1);
    assert_eq!(server.player_count(), 0);
}

#[test]
fn ready_promotes_pending_player_into_level() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    let entity_id = client.rec.start_games[0].entity_id;

    // Ready 处理时服务端单播 SetTime(level.time)；世界 tick 已推进（PORT-NET-106），时间不再为 0。
    let expected_time = server.level.time as i32;
    client.send_ready();
    pump_until_player_ready(&mut server, &mut client, &mut now);

    assert!(server.handler.pending_players.is_empty());
    assert_eq!(server.player_count(), 1);
    assert_eq!(server.level.entities[0].mob.entity.entity_id, entity_id);
    assert_eq!(server.level.entities[0].name, "Steve");
    assert_eq!(server.level.entities[0].owner, 2002);
    let sent_time = *client
        .rec
        .set_times
        .first()
        .expect("Ready must unicast SetTime");
    assert!(
        sent_time >= expected_time && sent_time <= server.level.time as i32,
        "Ready SetTime must be the level time at handling ({expected_time}..={}): {sent_time}",
        server.level.time
    );
    // 源 `onReady_ClientGeneration` 的 AddPlayer(newPlayer) 是 `Send(..., source, true)`（排除自己），
    // 新玩家自身由 StartGamePacket 得知 entityId，因此不应收到自己的 AddPlayer。
    assert!(client.rec.add_players.is_empty());
}

#[test]
fn request_chunk_returns_chunk_data() {
    let mut server = start_server(1001);
    server.level.ensure_chunk(0, 0);
    assert!(server.level.set_tile_and_data(3, 20, 5, 1, 2));
    let expected = {
        let chunk = server.level.chunks.get(&(0, 0)).expect("chunk");
        ChunkDataPacket::from_chunk(0, 0, &chunk.data, &chunk.update_map)
    };
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);

    client.send(Packet::RequestChunk(RequestChunkPacket { x: 0, z: 0 }));
    let mut got = false;
    for _ in 0..800 {
        pump_pair(&mut server, &mut client, &mut now);
        if !client.rec.chunks.is_empty() {
            got = true;
            break;
        }
    }
    assert!(
        got,
        "client should receive ChunkData for the requested chunk"
    );
    assert_eq!(client.rec.chunks[0], expected);
    assert_eq!((client.rec.chunks[0].x, client.rec.chunks[0].z), (0, 0));
}

#[test]
fn move_player_updates_server_entity_and_excludes_sender() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    let entity_id = client.rec.start_games[0].entity_id;
    client.send_ready();
    pump_until_player_ready(&mut server, &mut client, &mut now);

    client.send(Packet::MovePlayer(MovePlayerPacket {
        entity_id,
        x: 1.5,
        y: 70.0,
        z: 2.5,
        x_rot: 10.0,
        y_rot: 20.0,
    }));
    let mut moved = false;
    for _ in 0..400 {
        pump_pair(&mut server, &mut client, &mut now);
        if server.level.entities[0].mob.entity.x == 1.5 {
            moved = true;
            break;
        }
    }
    assert!(moved, "server should apply MovePlayer to the player entity");
    assert_eq!(server.level.entities[0].mob.entity.y, 70.0);
    assert_eq!(server.level.entities[0].mob.entity.z, 2.5);
    // 再跑若干 tick，确保被排除的发送方始终收不到自己的 MovePlayer。
    for _ in 0..50 {
        pump_pair(&mut server, &mut client, &mut now);
    }
    assert!(
        client.rec.move_players.is_empty(),
        "broadcast exclusion must skip the sender: {:?}",
        client.rec.move_players
    );
}

#[test]
fn connection_timeout_clears_player_and_connection() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    client.send_ready();
    pump_until_player_ready(&mut server, &mut client, &mut now);
    assert_eq!(server.player_count(), 1);

    // 客户端停止响应（不再 update → 不 ACK），服务端 AckTimeout → ID_CONNECTION_LOST → on_disconnect。
    let mut cleared = false;
    for step in 0..200u64 {
        let t = 100_000 + step * 100;
        server.tick(t);
        if server.connection_count() == 0 && server.player_count() == 0 {
            cleared = true;
            break;
        }
    }
    assert!(
        cleared,
        "server should drop the dead connection and its player"
    );
    assert!(server.handler.pending_players.is_empty());
    assert!(
        server.server_players.is_empty(),
        "ServerPlayer state must be dropped with the entity"
    );
}

#[test]
fn two_clients_see_each_other_after_ready() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut a = TestClient::connect(2002, "Alice", port);
    let mut b = TestClient::connect(2003, "Bob", port);
    let mut now = 1000u64;

    let mut logged = false;
    for _ in 0..1200 {
        server.tick(now);
        a.pump(now);
        b.pump(now);
        now += 10;
        if a.inst.is_logged_in && b.inst.is_logged_in {
            logged = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(logged, "both clients should log in");

    a.send_ready();
    for _ in 0..800 {
        server.tick(now);
        a.pump(now);
        b.pump(now);
        now += 10;
        if server.player_count() == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(server.player_count(), 1, "A should be promoted first");

    b.send_ready();
    let mut b_got_a = false;
    let mut a_got_b = false;
    for _ in 0..800 {
        server.tick(now);
        a.pump(now);
        b.pump(now);
        now += 10;
        b_got_a = b.rec.add_players.iter().any(|p| p.name == "Alice");
        a_got_b = a.rec.add_players.iter().any(|p| p.name == "Bob");
        if b_got_a && a_got_b && server.player_count() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        b_got_a,
        "B should receive AddPlayer for Alice: {:?}",
        b.rec
            .add_players
            .iter()
            .map(|p| p.name.clone())
            .collect::<Vec<_>>()
    );
    assert!(
        a_got_b,
        "A should receive AddPlayer for Bob: {:?}",
        a.rec
            .add_players
            .iter()
            .map(|p| p.name.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(server.player_count(), 2);
}

#[test]
fn start_fails_when_port_is_taken() {
    let _first = start_server(1001);
    let port = _first.local_port().expect("server port");
    let mut config = NetServerConfig::new(1002);
    config.port = port;
    assert!(
        NetServer::start(config).is_none(),
        "binding an occupied UDP port must fail like RakPeer::Startup"
    );
}

#[test]
fn world_generation_on_start_serves_chunks() {
    let mut config = NetServerConfig::new(4242);
    config.port = 0;
    config.server_name = "World Test".to_string();
    // dedicated 默认值（源 main_dedicated / hostMultiplayer STANDALONE_SERVER）。
    assert!(config.generate_world);
    assert!(config.is_creative);
    assert_eq!(config.max_connections, 16);
    assert_eq!(config.seed, 0);

    let mut server = NetServer::start(config).expect("server should bind");
    assert_eq!(server.level.chunks.len(), 256, "16x16 chunk world");
    assert_eq!(server.level.seed, 0);
    let (sx, sy, sz) = server.level.shared_spawn_pos();
    assert_eq!(sy, 64);
    assert!(
        (0..256).contains(&sx) && (0..256).contains(&sz),
        "spawn ({sx},{sz}) inside world"
    );
    assert!(server.level.is_valid_spawn(sx, sz), "spawn must be valid");

    let expected = {
        let chunk = server.level.chunks.get(&(8, 8)).expect("generated chunk");
        ChunkDataPacket::from_chunk(8, 8, &chunk.data, &chunk.update_map)
    };
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    client.send(Packet::RequestChunk(RequestChunkPacket { x: 8, z: 8 }));
    let mut got = false;
    for _ in 0..800 {
        pump_pair(&mut server, &mut client, &mut now);
        if !client.rec.chunks.is_empty() {
            got = true;
            break;
        }
    }
    assert!(got, "client should receive the generated chunk data");
    assert_eq!(client.rec.chunks[0], expected);
    assert_eq!((client.rec.chunks[0].x, client.rec.chunks[0].z), (8, 8));
}

#[test]
fn server_player_sent_health_tracks_health() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    // 源 `_sentHealth` 只在 ServerPlayer 进入 level.entities（Ready 后）才被 tick。
    assert!(server.server_players.is_empty());
    client.send_ready();
    pump_until_player_ready(&mut server, &mut client, &mut now);

    assert_eq!(server.server_players.len(), 1);
    assert_eq!(server.server_players[&2002].sent_health, 20);
    assert!(
        client.rec.set_healths.contains(&20),
        "client should receive SetHealth(20) after Ready: {:?}",
        client.rec.set_healths
    );

    // 服务端 health 变化 → 下一 tick SetHealth 差分再次发送。
    server.level.entities[0].mob.health = 12;
    let mut got = false;
    for _ in 0..400 {
        pump_pair(&mut server, &mut client, &mut now);
        if client.rec.set_healths.contains(&12) {
            got = true;
            break;
        }
    }
    assert!(
        got,
        "client should receive SetHealth(12) after health changes"
    );
    assert_eq!(server.server_players[&2002].sent_health, 12);
}

#[test]
fn server_level_time_and_sleep_flow() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    client.send_ready();
    pump_until_player_ready(&mut server, &mut client, &mut now);

    // 源 `Player::startSleepInBed`/`checkBed` 要求床方块存在；夜晚入睡才能过夜。
    server.level.ensure_chunk(0, 0);
    assert!(server
        .level
        .set_tile_and_data(1, 63, 1, mc_world::bed::BED_TILE_ID as i32, 0));
    server.level.time = mc_world::level::MIDDLE_OF_NIGHT_TIME;
    let player_entity_id = server.level.entities[0].mob.entity.entity_id;
    let player = &mut server.level.entities[0];
    player.bed_position = (1, 63, 1);
    player.player_is_sleeping = true;
    player.sleep_counter = SLEEP_DURATION as i16;

    let mut saw_all_sleeping = false;
    let mut saw_time_jump = false;
    let mut saw_wake_up = false;
    for _ in 0..400 {
        pump_pair(&mut server, &mut client, &mut now);
        saw_all_sleeping |= client.rec.level_events.contains(&9800);
        saw_time_jump |= client.rec.set_times.contains(&(TICKS_PER_DAY as i32));
        saw_wake_up |= client
            .rec
            .animates
            .iter()
            .any(|(id, action)| *id == player_entity_id && *action == AnimatePacket::WAKE_UP);
        if saw_all_sleeping && saw_time_jump && saw_wake_up {
            break;
        }
    }
    assert!(
        saw_all_sleeping,
        "LevelEvent(ALL_PLAYERS_SLEEPING) expected: {:?}",
        client.rec.level_events
    );
    assert!(
        saw_time_jump,
        "time must jump to the beginning of the day: {:?}",
        client.rec.set_times
    );
    assert!(saw_wake_up, "sleeping player gets Animate(WAKE_UP)");
    assert!(!server.level.entities[0].is_sleeping());
    assert!(
        server.level.time >= TICKS_PER_DAY,
        "time must jump into the next day: {}",
        server.level.time
    );
    assert!(!server.server_level.all_players_are_sleeping);
    assert_eq!(server.level.entities[0].mob.health, MAX_HEALTH);
}

#[test]
fn server_entity_data_sync_reaches_client() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    client.send_ready();
    pump_until_player_ready(&mut server, &mut client, &mut now);
    // 初始 define 的 dirty 项由首个 tick 广播并清除；跑若干 tick 后只观察后续变更。
    for _ in 0..20 {
        pump_pair(&mut server, &mut client, &mut now);
    }
    assert!(!server.level.entities[0].mob.entity_data.is_dirty());
    let before = client.rec.set_entity_datas.len();

    let entity_id = server.level.entities[0].mob.entity.entity_id;
    server.level.entities[0]
        .mob
        .entity_data
        .set_flag(DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG);

    let mut got = false;
    for _ in 0..400 {
        pump_pair(&mut server, &mut client, &mut now);
        got = client.rec.set_entity_datas[before..]
            .iter()
            .any(|(id, items)| *id == entity_id && items.contains(&DATA_PLAYER_FLAGS_ID));
        if got {
            break;
        }
    }
    assert!(
        got,
        "client should receive SetEntityData with the changed flag item"
    );
    assert!(!server.level.entities[0].mob.entity_data.is_dirty());
}

#[test]
fn server_level_runs_mob_spawner_every_two_ticks() {
    let mut server = start_server(1001);
    assert_eq!(server.level.mob_spawn_tick, 0);
    server.tick(1000);
    assert_eq!(server.level.mob_spawn_tick, 1);
    server.tick(1010);
    assert_eq!(server.level.mob_spawn_tick, 0);
    server.tick(1020);
    assert_eq!(server.level.mob_spawn_tick, 1);
    server.tick(1030);
    assert_eq!(server.level.mob_spawn_tick, 0);
}

#[test]
fn server_level_runs_tick_tiles() {
    let mut server = start_server(1001);
    let port = server.local_port().expect("server port");
    let mut client = TestClient::connect(2002, "Steve", port);
    let mut now = 1000u64;
    pump_until_logged_in(&mut server, &mut client, &mut now);
    client.send_ready();
    pump_until_player_ready(&mut server, &mut client, &mut now);
    let before = server.level.rand_value;
    for _ in 0..3 {
        pump_pair(&mut server, &mut client, &mut now);
    }
    assert_ne!(
        server.level.rand_value, before,
        "tickTiles must run in NetServer::tick"
    );
}
