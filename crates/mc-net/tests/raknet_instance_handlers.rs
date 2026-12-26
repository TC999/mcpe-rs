//! ClientSideNetworkHandler 适配器（ClientNetworkCallback）与 RakNetInstance/UdpRakPeer 端到端（PORT-NET-053）。

use mc_core::consts::NETWORK_PROTOCOL_VERSION;
use mc_core::random::Random;
use mc_net::client_handler::{ClientNetworkCallback, ClientSideNetworkHandler, PacketSink};
use mc_net::net_event_callback::NetEventCallback;
use mc_net::packet::{
    adventure_flags, player_action, ready, AddEntityPacket, AddItemEntityPacket, AddMobPacket,
    AddPlayerPacket, AdventureSettingsPacket, AnimatePacket, ChatPacket, ChunkDataPacket,
    DropItemPacket, EntityEventPacket, ExplodePacket, HurtArmorPacket, LevelEventPacket,
    LoginPacket, LoginStatusPacket, MessagePacket, MoveEntityPacketPosRot, MovePlayerPacket,
    Packet, PlayerActionPacket, PlayerArmorEquipmentPacket, PlayerEquipmentPacket, ReadyPacket,
    RemoveBlockPacket, RemoveEntityPacket, RemovePlayerPacket, RequestChunkPacket, RespawnPacket,
    SendInventoryPacket, SetEntityDataPacket, SetEntityMotionPacket, SetHealthPacket,
    SetSpawnPositionPacket, SetTimePacket, SignUpdatePacket, StartGamePacket, TakeItemEntityPacket,
    TileEventPacket, TilePos,
};
use mc_net::raknet::connection_state::ConnectMode;
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::RakNetInstance;
use mc_net::server_handler::{ServerNetworkCallback, ServerPacketSink, ServerSideNetworkHandler};
use mc_world::entity::mob::player::Player;
use mc_world::entity::synched::{DataItem, DataValue};
use mc_world::entity::EntityIdCounter;
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use std::time::Duration;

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
struct ServerRecorder {
    logins: Vec<(u64, LoginPacket)>,
}

impl NetEventCallback for ServerRecorder {
    fn handle_login(&mut self, source: u64, packet: &LoginPacket) {
        self.logins.push((source, packet.clone()));
    }
}

#[test]
fn client_handler_login_flow_over_udp_peer() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut sc = ServerRecorder::default();

    let mut done = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Steve");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if !sc.logins.is_empty() {
            done = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        done,
        "server should receive LoginPacket from client handler: {:?}",
        sc.logins
    );
    assert_eq!(handler.server_guid, 1001);
    let (source, login) = &sc.logins[0];
    assert_eq!(*source, 2002);
    assert_eq!(login.client_name, "Steve");
    assert_eq!(login.client_network_version, NETWORK_PROTOCOL_VERSION);
    assert_eq!(
        login.client_network_lowest_supported_version,
        NETWORK_PROTOCOL_VERSION
    );
}

#[derive(Default)]
struct VecServerSink {
    to: Vec<(u64, Packet)>,
    all: Vec<Packet>,
    except: Vec<(u64, Packet)>,
}

impl ServerPacketSink for VecServerSink {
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

/// `ClientNetworkCallback` + 观察 `handle_set_time` 的测试包装。
struct ClientRecorder<'a> {
    inner: ClientNetworkCallback<'a>,
    set_times: &'a mut Vec<i32>,
}

impl NetEventCallback for ClientRecorder<'_> {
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
        self.inner.handle_login_status(source, packet);
    }
    fn handle_set_time(&mut self, _source: u64, packet: &SetTimePacket) {
        self.set_times.push(packet.time);
    }
}

#[test]
fn login_status_closes_loop_and_gates_user_packets() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut level = Level::new();
    let mut server_sink = VecServerSink::default();

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut set_times: Vec<i32> = Vec::new();

    // 阶段 1：只驱动握手（暂不消费 server_inst 事件，避免立即回复 LoginStatus）。
    let mut connected = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientRecorder {
                inner: ClientNetworkCallback::new(&mut handler, &mut sink, "Steve"),
                set_times: &mut set_times,
            };
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        if client_inst.server_guid == 1001 {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(connected, "handshake not complete");
    assert!(sink.sent.is_empty(), "LoginPacket 已在 on_connect 当轮发出");

    // 阶段 2：登录前 server 单播非状态包 SetTime → 未登录，应被门控丢弃。
    server_inst.send_to(
        2002,
        &Packet::SetTime(SetTimePacket { time: 777 }),
        &mut server_peer,
    );
    for tick in 0..50u32 {
        let now = 10_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        let mut cb = ClientRecorder {
            inner: ClientNetworkCallback::new(&mut handler, &mut sink, "Steve"),
            set_times: &mut set_times,
        };
        client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        set_times.is_empty(),
        "未登录时非状态包必须被门控丢弃: {set_times:?}"
    );
    assert!(!client_inst.is_logged_in);

    // 阶段 3：服务端 handle_login → LoginStatus(Success) → 客户端置 is_logged_in。
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientRecorder {
                inner: ClientNetworkCallback::new(&mut handler, &mut sink, "Steve"),
                set_times: &mut set_times,
            };
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            scb.minecraft_has_player = true;
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        logged_in,
        "client should become logged in after LoginStatus Success"
    );
    assert_eq!(handler.server_guid, 1001);
    assert_eq!(handler.disconnection_message, None);

    // 阶段 4：登录后同一 SetTime 应放行到 handle_set_time。
    server_inst.send_to(
        2002,
        &Packet::SetTime(SetTimePacket { time: 888 }),
        &mut server_peer,
    );
    let mut delivered = false;
    for tick in 0..200u32 {
        let now = 40_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientRecorder {
                inner: ClientNetworkCallback::new(&mut handler, &mut sink, "Steve"),
                set_times: &mut set_times,
            };
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if set_times.contains(&888) {
            delivered = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(delivered, "登录后非状态包应放行: {set_times:?}");
}

fn make_player(owner: u64, name: &str, pos: (f32, f32, f32)) -> Player {
    let mut rng = Random::new(3);
    let counter = EntityIdCounter::new();
    let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
    p.owner = owner;
    p.name = name.to_string();
    p.mob.entity.x = pos.0;
    p.mob.entity.y = pos.1;
    p.mob.entity.z = pos.2;
    p
}

/// `ClientNetworkCallback` + 观察 SetTime / AddPlayer / PlayerArmorEquipment / AddMob / AddItemEntity 的测试包装。
struct ReadyRecorder<'a> {
    inner: ClientNetworkCallback<'a>,
    set_times: &'a mut Vec<i32>,
    add_players: &'a mut Vec<AddPlayerPacket>,
    armor: &'a mut Vec<PlayerArmorEquipmentPacket>,
    mobs: &'a mut Vec<AddMobPacket>,
    items: &'a mut Vec<AddItemEntityPacket>,
}

impl NetEventCallback for ReadyRecorder<'_> {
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
        self.inner.handle_login_status(source, packet);
    }
    fn handle_set_time(&mut self, _source: u64, packet: &SetTimePacket) {
        self.set_times.push(packet.time);
    }
    fn handle_add_player(&mut self, _source: u64, packet: &AddPlayerPacket) {
        self.add_players.push(packet.clone());
    }
    fn handle_player_armor_equipment(&mut self, _source: u64, packet: &PlayerArmorEquipmentPacket) {
        self.armor.push(packet.clone());
    }
    fn handle_add_mob(&mut self, _source: u64, packet: &AddMobPacket) {
        self.mobs.push(packet.clone());
    }
    fn handle_add_item_entity(&mut self, _source: u64, packet: &AddItemEntityPacket) {
        self.items.push(packet.clone());
    }
}

#[test]
fn ready_client_generation_delivers_time_and_players_over_udp() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut a_peer = UdpRakPeer::new(3003);
    let mut a_inst = RakNetInstance::new();
    assert!(a_inst.connect("127.0.0.1", port as i32, &mut a_peer));
    let mut b_peer = UdpRakPeer::new(2002);
    let mut b_inst = RakNetInstance::new();
    assert!(b_inst.connect("127.0.0.1", port as i32, &mut b_peer));

    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut level = Level::new();
    level.time = 4321;
    let mut alex = make_player(3003, "Alex", (5.0, 70.0, 6.0));
    alex.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
    level.add_player(alex);
    // 源 :282-292：已有 Mob 与 ItemEntity 也要在 Ready 后发给新玩家。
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
    let mut server_sink = VecServerSink::default();

    let mut a_handler = ClientSideNetworkHandler::new();
    let mut a_sink = VecSink::default();
    let mut a_times: Vec<i32> = Vec::new();
    let mut a_players: Vec<AddPlayerPacket> = Vec::new();
    let mut a_armor: Vec<PlayerArmorEquipmentPacket> = Vec::new();
    let mut b_handler = ClientSideNetworkHandler::new();
    let mut b_sink = VecSink::default();
    let mut b_times: Vec<i32> = Vec::new();
    let mut b_players: Vec<AddPlayerPacket> = Vec::new();
    let mut b_armor: Vec<PlayerArmorEquipmentPacket> = Vec::new();
    let mut a_mobs: Vec<AddMobPacket> = Vec::new();
    let mut a_items: Vec<AddItemEntityPacket> = Vec::new();
    let mut b_mobs: Vec<AddMobPacket> = Vec::new();
    let mut b_items: Vec<AddItemEntityPacket> = Vec::new();

    // 阶段 1：两个客户端握手（LoginPacket 在 on_connect 发出）。
    let mut connected = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        a_peer.update(now as u32);
        b_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut ca = ReadyRecorder {
                inner: ClientNetworkCallback::new(&mut a_handler, &mut a_sink, "Alex"),
                set_times: &mut a_times,
                add_players: &mut a_players,
                armor: &mut a_armor,
                mobs: &mut a_mobs,
                items: &mut a_items,
            };
            a_inst.run_events(Some(&mut ca), &mut a_peer, now);
        }
        {
            let mut cb = ReadyRecorder {
                inner: ClientNetworkCallback::new(&mut b_handler, &mut b_sink, "Steve"),
                set_times: &mut b_times,
                add_players: &mut b_players,
                armor: &mut b_armor,
                mobs: &mut b_mobs,
                items: &mut b_items,
            };
            b_inst.run_events(Some(&mut cb), &mut b_peer, now);
        }
        for packet in a_sink.sent.drain(..) {
            a_inst.send(&packet, &mut a_peer);
        }
        for packet in b_sink.sent.drain(..) {
            b_inst.send(&packet, &mut b_peer);
        }
        if a_inst.server_guid == 1001 && b_inst.server_guid == 1001 {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(connected, "handshake not complete");

    // 阶段 2：服务端处理两个 LoginPacket → LoginStatus(Success) → 两端登录。
    let mut both_logged_in = false;
    for tick in 0..600u32 {
        let now = 10_000 + tick as u64 * 10;
        a_peer.update(now as u32);
        b_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut ca = ReadyRecorder {
                inner: ClientNetworkCallback::new(&mut a_handler, &mut a_sink, "Alex"),
                set_times: &mut a_times,
                add_players: &mut a_players,
                armor: &mut a_armor,
                mobs: &mut a_mobs,
                items: &mut a_items,
            };
            a_inst.run_events(Some(&mut ca), &mut a_peer, now);
        }
        {
            let mut cb = ReadyRecorder {
                inner: ClientNetworkCallback::new(&mut b_handler, &mut b_sink, "Steve"),
                set_times: &mut b_times,
                add_players: &mut b_players,
                armor: &mut b_armor,
                mobs: &mut b_mobs,
                items: &mut b_items,
            };
            b_inst.run_events(Some(&mut cb), &mut b_peer, now);
        }
        for packet in a_sink.sent.drain(..) {
            a_inst.send(&packet, &mut a_peer);
        }
        for packet in b_sink.sent.drain(..) {
            b_inst.send(&packet, &mut b_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            scb.minecraft_has_player = true;
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except, packet) in server_sink.except.drain(..) {
            for guid in [3003u64, 2002u64] {
                if guid != except {
                    server_inst.send_to(guid, &packet, &mut server_peer);
                }
            }
        }
        if a_inst.is_logged_in && b_inst.is_logged_in {
            both_logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(both_logged_in, "both clients should be logged in");

    // 阶段 3：B 已在登录 Success 时入 pending（PORT-NET-061）；Ready(CLIENTGENERATION) → onReady_ClientGeneration。
    assert!(
        server_handler
            .pending_players
            .iter()
            .any(|p| p.owner == 2002 && p.name == "Steve"),
        "handle_login Success 应已创建 B 的 pending player"
    );
    b_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut b_peer,
    );
    let mut delivered = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        a_peer.update(now as u32);
        b_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut ca = ReadyRecorder {
                inner: ClientNetworkCallback::new(&mut a_handler, &mut a_sink, "Alex"),
                set_times: &mut a_times,
                add_players: &mut a_players,
                armor: &mut a_armor,
                mobs: &mut a_mobs,
                items: &mut a_items,
            };
            a_inst.run_events(Some(&mut ca), &mut a_peer, now);
        }
        {
            let mut cb = ReadyRecorder {
                inner: ClientNetworkCallback::new(&mut b_handler, &mut b_sink, "Steve"),
                set_times: &mut b_times,
                add_players: &mut b_players,
                armor: &mut b_armor,
                mobs: &mut b_mobs,
                items: &mut b_items,
            };
            b_inst.run_events(Some(&mut cb), &mut b_peer, now);
        }
        for packet in a_sink.sent.drain(..) {
            a_inst.send(&packet, &mut a_peer);
        }
        for packet in b_sink.sent.drain(..) {
            b_inst.send(&packet, &mut b_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            scb.minecraft_has_player = true;
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except, packet) in server_sink.except.drain(..) {
            for guid in [3003u64, 2002u64] {
                if guid != except {
                    server_inst.send_to(guid, &packet, &mut server_peer);
                }
            }
        }
        if b_players.iter().any(|p| p.name == "Alex") && a_players.iter().any(|p| p.name == "Steve")
        {
            delivered = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        delivered,
        "B should get AddPlayer(Alex) and A should get AddPlayer(Steve): b={:?} a={:?}",
        b_players.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
        a_players.iter().map(|p| p.name.clone()).collect::<Vec<_>>()
    );
    assert!(
        b_times.contains(&4321),
        "B should receive SetTime(level.time)"
    );
    assert!(
        b_armor
            .iter()
            .any(|p| (p.head, p.torso, p.legs, p.feet) == ((310 - 256) as i8, -1, -1, -1)),
        "B should receive Alex's armor packet"
    );
    assert!(
        b_mobs.iter().any(
            |m| m.entity_id == 77 && m.type_ == mc_world::entity::mob::kinds::mob_types::ZOMBIE
        ),
        "B should receive Zombie AddMob"
    );
    assert!(
        b_items
            .iter()
            .any(|i| i.item_id == 264 && i.item_count == 2),
        "B should receive AddItemEntity"
    );
    // 源 :65-68：构造后实体速度被回写为量化值。
    assert_eq!(level.item_entities[item_idx].entity.xd, 64.0 / 128.0);
    assert_eq!(level.item_entities[item_idx].entity.yd, 25.0 / 128.0);
    assert_eq!(level.item_entities[item_idx].entity.zd, -12.0 / 128.0);
    assert!(
        a_mobs.is_empty(),
        "A 不应收到 Mob 加包（只发给新玩家 source）"
    );
    assert!(
        !b_players.iter().any(|p| p.name == "Steve"),
        "source 不收到自己的广播 AddPlayer"
    );
    assert_eq!(level.entities.len(), 2);
    assert!(level
        .entities
        .iter()
        .any(|p| p.name == "Steve" && p.owner == 2002));
    assert!(
        server_handler
            .pending_players
            .iter()
            .all(|p| p.owner != 2002),
        "B 的 pending 已在 Ready 时弹出"
    );
    assert!(
        server_handler
            .pending_players
            .iter()
            .any(|p| p.owner == 3003),
        "A 未发 Ready，pending 保留"
    );
}

#[test]
fn connection_lost_triggers_server_disconnect_cleanup() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut b_peer = UdpRakPeer::new(2002);
    let mut b_inst = RakNetInstance::new();
    assert!(b_inst.connect("127.0.0.1", port as i32, &mut b_peer));

    // 握手阶段：只驱动 peer 层；服务端事件暂不消费（稍后统一由 run_events 分发）。
    let mut connected = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        b_peer.update(now as u32);
        server_peer.update(now as u32);
        b_inst.run_events(None, &mut b_peer, now);
        if b_peer.peer.remote_systems[0].connect_mode == ConnectMode::Connected
            && server_peer.peer.remote_systems[0].connect_mode == ConnectMode::Connected
        {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(connected, "handshake not complete");

    let mut server_handler = ServerSideNetworkHandler::new();
    let mut level = Level::new();
    level.add_player(make_player(2002, "Steve", (1.5, 64.0, 2.5)));
    let mut server_sink = VecServerSink::default();

    // 服务端向 B 发可靠包；B 不再 update → 永不 ACK → AckTimeout → ID_CONNECTION_LOST(2002)。
    server_inst.send_to(
        2002,
        &Packet::SetTime(SetTimePacket { time: 999 }),
        &mut server_peer,
    );
    let mut hit = false;
    for tick in 0..200u32 {
        let now = 100_000 + tick as u64 * 100;
        server_peer.update(now as u32);
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        if server_sink.all.iter().any(
            |p| matches!(p, Packet::Message(m) if m.message == "Steve disconnected from the game"),
        ) {
            hit = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        hit,
        "connection lost should broadcast disconnect message: {:?}",
        server_sink.all
    );
    assert!(
        level.entities.is_empty(),
        "disconnected player should be removed"
    );
    let chunk = level.chunks.get(&(0, 0)).expect("chunk from add_player");
    assert_eq!(chunk.entities.count_entities(), 0);
}

#[test]
fn client_connection_lost_clears_remote_players_and_flags() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    // 握手：仅驱动 peer 层，客户端事件排空（不消费 server_inst 事件）。
    let mut connected = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        client_inst.run_events(None, &mut client_peer, now);
        if client_peer.peer.remote_systems[0].connect_mode == ConnectMode::Connected
            && server_peer.peer.remote_systems[0].connect_mode == ConnectMode::Connected
        {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(connected, "handshake not complete");

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    level.is_client_side = true;
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    level.add_player(me);
    let mut alex = make_player(0, "Alex", (1.5, 65.0, 1.5));
    alex.mob.entity.entity_id = 51;
    level.add_player(alex);
    let mut bob = make_player(0, "Bob", (2.5, 65.0, 2.5));
    bob.mob.entity.entity_id = 52;
    level.add_player(bob);
    assert_eq!(
        level.chunks.get(&(0, 0)).unwrap().entities.count_entities(),
        3
    );

    // 客户端向 server 发可靠包；服务端不再 update → 不 ACK → 客户端 AckTimeout → ID_CONNECTION_LOST(1001)。
    client_inst.send_to(
        1001,
        &Packet::SetTime(SetTimePacket { time: 5 }),
        &mut client_peer,
    );
    let mut dropped = false;
    for tick in 0..200u32 {
        let now = 100_000 + tick as u64 * 100;
        client_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
            dropped = cb.disconnected;
        }
        if dropped {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(dropped, "client should observe ID_CONNECTION_LOST");
    assert!(!level.is_client_side);
    assert_eq!(level.entities.len(), 1);
    assert_eq!(level.entities[0].mob.entity.entity_id, 50);
    assert_eq!(
        level.chunks.get(&(0, 0)).unwrap().entities.count_entities(),
        1
    );
}

#[test]
fn client_applies_time_armor_health_packets_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    me.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
    level.add_player(me);

    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 阶段 1：登录（on_connect → LoginPacket → handle_login → LoginStatus Success → is_logged_in）
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // 阶段 2：登录后 server 单播 SetTime / HurtArmor / SetHealth
    server_inst.send_to(
        2002,
        &Packet::SetTime(SetTimePacket { time: 4321 }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::HurtArmor(HurtArmorPacket { dmg: 8 }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::SetHealth(SetHealthPacket { health: 7 }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if level.time == 4321
            && level.entities[0].get_armor(0).aux_value == 2
            && level.entities[0].mob.health == 7
        {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply SetTime/HurtArmor/SetHealth: time={} armor_aux={} health={}",
        level.time,
        level.entities[0].get_armor(0).aux_value,
        level.entities[0].mob.health
    );
}

#[test]
fn client_set_spawn_position_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    level.add_player(me);
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录（on_connect → LoginPacket → handle_login → LoginStatus Success → is_logged_in）
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // 登录后：越界包不生效；合法包生效
    server_inst.send_to(
        2002,
        &Packet::SetSpawnPosition(SetSpawnPositionPacket {
            entity_id: 0,
            x: 300,
            z: 256,
            y: 70,
        }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::SetSpawnPosition(SetSpawnPositionPacket {
            entity_id: 0,
            x: 10,
            z: 20,
            y: 70,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if level.shared_spawn_pos() == (10, 70, 20)
            && level.entities[0].respawn_position() == (10, 70, 20)
        {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply SetSpawnPosition: spawn={:?} respawn={:?}",
        level.shared_spawn_pos(),
        level.entities[0].respawn_position()
    );
    assert!(level.entities[0].has_respawn_position());
}

/// `ClientNetworkCallback` + 观察 StartGamePacket 的测试包装。
struct LoginRecorder<'a> {
    inner: ClientNetworkCallback<'a>,
    start_games: &'a mut Vec<StartGamePacket>,
}

impl NetEventCallback for LoginRecorder<'_> {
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
        self.inner.handle_login_status(source, packet);
    }
    fn handle_start_game(&mut self, _source: u64, packet: &StartGamePacket) {
        self.start_games.push(packet.clone());
    }
}

#[test]
fn login_success_sends_start_game_and_pends_player() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut start_games: Vec<StartGamePacket> = Vec::new();

    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut level = Level::new();
    level.seed = 0x1357_2468;
    level.generator_version = 3;
    let mut server_sink = VecServerSink::default();

    let mut got_start_game = false;
    for tick in 0..800u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = LoginRecorder {
                inner: ClientNetworkCallback::new(&mut handler, &mut sink, "Steve"),
                start_games: &mut start_games,
            };
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if !start_games.is_empty() {
            got_start_game = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        got_start_game,
        "client should receive StartGame after LoginStatus Success"
    );
    assert!(client_inst.is_logged_in);
    // 服务端 pending player（源 :197-202）
    assert_eq!(server_handler.pending_players.len(), 1);
    let p = &server_handler.pending_players[0];
    assert_eq!(p.owner, 2002);
    assert_eq!(p.name, "Steve");
    assert!(!p.abilities.mayfly, "默认 survival abilities");
    // StartGame 字段与 pending 玩家一致（源 :212-230）
    let sg = &start_games[0];
    assert_eq!(sg.level_seed, 0x1357_2468);
    assert_eq!(sg.level_generator_version, 3);
    assert_eq!(sg.game_type, 1, "Survival=1");
    assert_eq!(sg.entity_id, p.mob.entity.entity_id);
    assert_eq!(sg.x, p.mob.entity.x);
    assert_eq!(sg.z, p.mob.entity.z);
    assert!(
        (sg.y - (p.mob.entity.y - 1.62)).abs() < 1e-4,
        "StartGame y = e.y - heightOffset: {} vs {}",
        sg.y,
        p.mob.entity.y
    );
}

#[test]
fn client_adventure_settings_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // 登录后 server 单播 AdventureSettings(NO_PVP | STATIC_TIME | SHOW_NAME_TAGS)
    let flags =
        adventure_flags::NO_PVP | adventure_flags::STATIC_TIME | adventure_flags::SHOW_NAME_TAGS;
    server_inst.send_to(
        2002,
        &Packet::AdventureSettings(AdventureSettingsPacket { flags }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if !level.adventure_settings.do_tick_time
            && level.adventure_settings.no_pvp
            && level.adventure_settings.show_name_tags
        {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply AdventureSettings: {:?}",
        level.adventure_settings
    );
    let s = level.adventure_settings;
    assert!(!s.do_tick_time, "STATIC_TIME → doTickTime=false");
    assert!(s.no_pvp);
    assert!(!s.no_pvm);
    assert!(!s.no_mvp);
    assert!(!s.immutable_world);
    assert!(s.show_name_tags);
}

/// `ClientNetworkCallback` + 观察 ChunkDataPacket 的测试包装。
struct ChunkRecorder<'a> {
    inner: ClientNetworkCallback<'a>,
    chunks: &'a mut Vec<ChunkDataPacket>,
}

impl NetEventCallback for ChunkRecorder<'_> {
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
        self.inner.handle_login_status(source, packet);
    }
    fn handle_chunk_data(&mut self, _source: u64, packet: &ChunkDataPacket) {
        self.chunks.push(packet.clone());
    }
}

#[test]
fn request_chunk_returns_chunk_data_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut chunks: Vec<ChunkDataPacket> = Vec::new();

    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile_and_data(3, 20, 5, 1, 2));
    let expected = {
        let chunk = level.chunks.get(&(0, 0)).unwrap();
        ChunkDataPacket::from_chunk(0, 0, &chunk.data, &chunk.update_map)
    };
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ChunkRecorder {
                inner: ClientNetworkCallback::new(&mut handler, &mut sink, "Me"),
                chunks: &mut chunks,
            };
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // 客户端请求 (0,0) 区块
    client_inst.send(
        &Packet::RequestChunk(RequestChunkPacket { x: 0, z: 0 }),
        &mut client_peer,
    );
    let mut got = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ChunkRecorder {
                inner: ClientNetworkCallback::new(&mut handler, &mut sink, "Me"),
                chunks: &mut chunks,
            };
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if !chunks.is_empty() {
            got = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(got, "client should receive ChunkData for requested chunk");
    assert_eq!(chunks[0], expected);
    assert_eq!((chunks[0].x, chunks[0].z), (0, 0));
}

#[test]
fn move_player_updates_entity_and_redispatches() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) → server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;
    level.entities[0].mob.entity.xd = 1.0;
    level.entities[0].mob.entity.yd = 2.0;
    level.entities[0].mob.entity.zd = 3.0;

    let move_pkt = MovePlayerPacket {
        entity_id: eid,
        x: 10.0,
        y: 70.0,
        z: 10.0,
        x_rot: 15.0,
        y_rot: 45.0,
    };
    client_inst.send(&Packet::MovePlayer(move_pkt.clone()), &mut client_peer);
    let mut moved = false;
    let mut saw_broadcast = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, packet) in server_sink.except.drain(..) {
            if except_guid == 2002 && packet == Packet::MovePlayer(move_pkt.clone()) {
                saw_broadcast = true;
            }
        }
        let e = &level.entities[0].mob.entity;
        if (e.x, e.y, e.z) == (10.0, 70.0, 10.0) {
            moved = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(moved, "server entity should move");
    let e = &level.entities[0].mob.entity;
    assert_eq!((e.xd, e.yd, e.zd), (0.0, 0.0, 0.0));
    assert_eq!((e.y_rot, e.x_rot), (45.0, 15.0));
    assert!(
        saw_broadcast,
        "MovePlayer should be redistributed to others except source"
    );
}

#[test]
fn equipment_packets_update_player_and_redispatches() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录 + Ready（与 move_player_updates_entity_and_redispatches 同流程）
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;

    // client 发 PlayerEquipment + PlayerArmorEquipment
    let eq = PlayerEquipmentPacket {
        entity_id: eid,
        item_id: 264,
        item_aux_value: 3,
    };
    let armor = PlayerArmorEquipmentPacket {
        entity_id: eid,
        head: 54,
        torso: -1,
        legs: -1,
        feet: 53,
    };
    client_inst.send(&Packet::PlayerEquipment(eq.clone()), &mut client_peer);
    client_inst.send(
        &Packet::PlayerArmorEquipment(armor.clone()),
        &mut client_peer,
    );
    let mut applied = false;
    let mut saw_eq = false;
    let mut saw_armor = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, packet) in server_sink.except.drain(..) {
            if except_guid == 2002 && packet == Packet::PlayerEquipment(eq.clone()) {
                saw_eq = true;
            }
            if except_guid == 2002 && packet == Packet::PlayerArmorEquipment(armor.clone()) {
                saw_armor = true;
            }
        }
        let p = &level.entities[0];
        if p.inventory.base.get_item(9) == Some(ItemInstance::new(264, 128, 3))
            && p.get_armor(0) == ItemInstance::new(310, 1, 0)
            && p.get_armor(3) == ItemInstance::new(309, 1, 0)
        {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(applied, "server player inventory/armor should be updated");
    let p = &level.entities[0];
    assert_eq!(
        p.inventory.get_selected(),
        Some(ItemInstance::new(264, 128, 3))
    );
    assert_eq!(p.get_armor(0), ItemInstance::new(310, 1, 0));
    assert!(p.get_armor(1).is_null());
    assert!(p.get_armor(2).is_null());
    assert_eq!(p.get_armor(3), ItemInstance::new(309, 1, 0));
    assert!(saw_eq, "PlayerEquipment should be redistributed");
    assert!(saw_armor, "PlayerArmorEquipment should be redistributed");
}

#[test]
fn client_message_and_chat_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // 登录后 server 单播 Message + Chat
    server_inst.send_to(
        2002,
        &Packet::Message(MessagePacket {
            message: "Hello".to_string(),
        }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::Chat(ChatPacket {
            message: "world".to_string(),
            is_system: false,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if handler.messages.len() == 2 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should receive Message and Chat: {:?}",
        handler.messages
    );
    assert_eq!(
        handler.messages,
        vec!["Client message: world".to_string(), "Hello".to_string()]
    );
}

#[test]
fn client_set_entity_data_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧实体（id 50）
    let mut client_level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    client_level.add_player(me);

    // 登录后 server 单播 SetEntityData(id=50)
    server_inst.send_to(
        2002,
        &Packet::SetEntityData(SetEntityDataPacket {
            id: 50,
            packed_items: vec![
                DataItem::new(1, DataValue::Short(77)),
                DataItem::new(16, DataValue::Byte(5)),
                DataItem::new(99, DataValue::Byte(9)),
            ],
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.entities[0].mob.entity_data.get_short(1) == 77 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply SetEntityData: short1={}",
        client_level.entities[0].mob.entity_data.get_short(1)
    );
    let data = &client_level.entities[0].mob.entity_data;
    assert_eq!(data.get_short(1), 77);
    assert_eq!(data.get_byte(16), 5);
    assert_eq!(data.get_byte(99), 0, "未定义 id 被忽略");
}

#[test]
fn client_set_entity_motion_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧实体（id 50）
    let mut client_level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    client_level.add_player(me);

    // 登录后 server 单播 SetEntityMotion(id=50)
    server_inst.send_to(
        2002,
        &Packet::SetEntityMotion(SetEntityMotionPacket {
            id: 50,
            xd: 0.5,
            yd: -0.25,
            zd: 1.25,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        let e = &client_level.entities[0].mob.entity;
        if (e.xd - 0.5).abs() < 1e-6 && (e.zd - 1.25).abs() < 1e-6 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply SetEntityMotion: xd={} yd={} zd={}",
        client_level.entities[0].mob.entity.xd,
        client_level.entities[0].mob.entity.yd,
        client_level.entities[0].mob.entity.zd
    );
    let e = &client_level.entities[0].mob.entity;
    assert!((e.xd - 0.5).abs() < 1e-6);
    assert!((e.yd - -0.25).abs() < 1e-6);
    assert!((e.zd - 1.25).abs() < 1e-6);
}

#[test]
fn client_level_event_all_players_sleeping_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧本机玩家（实体 id 50）
    let mut client_level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    me.sleep_counter = 7;
    client_level.add_player(me);

    // 登录后 server 单播 LevelEvent(ALL_PLAYERS_SLEEPING=9800)
    server_inst.send_to(
        2002,
        &Packet::LevelEvent(LevelEventPacket {
            event_id: 9800,
            x: 0,
            y: 0,
            z: 0,
            data: 0,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            cb.local_player_entity_id = Some(50);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.entities[0].all_players_sleeping {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply ALL_PLAYERS_SLEEPING: {:?} {}",
        client_level.entities[0].all_players_sleeping, client_level.entities[0].sleep_counter
    );
    assert_eq!(client_level.entities[0].sleep_counter, 0);
    assert!(client_level.entities[0].all_players_sleeping);
}
#[test]
fn client_entity_event_hurt_updates_player_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧玩家（实体 id 50）
    let mut client_level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    me.mob.walk_anim_speed = 0.0;
    me.mob.hurt_time = 0;
    client_level.add_player(me);

    // 登录后 server 单播 EntityEvent(id=50, HURT=2)
    server_inst.send_to(
        2002,
        &Packet::EntityEvent(EntityEventPacket {
            entity_id: 50,
            event_id: 2,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if (client_level.entities[0].mob.walk_anim_speed - 1.5).abs() < 1e-6
            && client_level.entities[0].mob.hurt_time == 10
        {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply EntityEvent(HURT): walk_anim_speed={} hurt_time={}",
        client_level.entities[0].mob.walk_anim_speed, client_level.entities[0].mob.hurt_time
    );
    assert_eq!(client_level.entities[0].mob.health, 20);
}
#[test]
fn server_entity_event_updates_player_and_broadcasts_death() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) → server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;
    level.entities[0].mob.walk_anim_speed = 0.0;
    level.entities[0].mob.hurt_time = 0;
    server_sink.all.clear();

    // client 发 EntityEvent(HURT=2)
    client_inst.send(
        &Packet::EntityEvent(EntityEventPacket {
            entity_id: eid,
            event_id: 2,
        }),
        &mut client_peer,
    );
    let mut hurt_applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        let p = &level.entities[0].mob;
        if (p.walk_anim_speed - 1.5).abs() < 1e-6 && p.hurt_time == 10 {
            hurt_applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        hurt_applied,
        "server player should apply EntityEvent(HURT): walk_anim_speed={} hurt_time={}",
        level.entities[0].mob.walk_anim_speed, level.entities[0].mob.hurt_time
    );
    assert_eq!(level.entities[0].mob.health, 20);
    assert!(
        server_sink.all.is_empty(),
        "HURT early-returns without broadcast"
    );

    // client 发 EntityEvent(DEATH=3)
    client_inst.send(
        &Packet::EntityEvent(EntityEventPacket {
            entity_id: eid,
            event_id: 3,
        }),
        &mut client_peer,
    );
    let mut dead = false;
    let mut broadcast = false;
    for tick in 0..400u32 {
        let now = 40_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, _) in server_sink.except.drain(..) {
            let _ = except_guid;
        }
        for packet in server_sink.all.drain(..) {
            if packet
                == Packet::EntityEvent(EntityEventPacket {
                    entity_id: eid,
                    event_id: 3,
                })
            {
                broadcast = true;
            }
        }
        if level.entities[0].mob.health == 0 && broadcast {
            dead = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        dead,
        "server should apply DEATH and broadcast EntityEventPacket: health={} broadcast={}",
        level.entities[0].mob.health, broadcast
    );
}
#[test]
fn server_remove_block_clears_tile_drops_and_broadcasts_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) → server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");

    // 服务端世界放 dirt(3) @ (4,64,4)；玩家空手 + DIRT always_destroyable → 会掉落
    level.ensure_chunk(0, 0);
    level.set_tile_and_data(4, 64, 4, 3, 0);
    server_sink.all.clear();

    client_inst.send(
        &Packet::RemoveBlock(RemoveBlockPacket {
            entity_id: 0,
            x: 4,
            y: 64,
            z: 4,
        }),
        &mut client_peer,
    );
    let mut removed = false;
    let mut saw_update = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        for packet in server_sink.all.drain(..) {
            if let Packet::UpdateBlock(u) = packet {
                if u.x == 4 && u.y == 64 && u.z == 4 && u.block_id == 0 {
                    saw_update = true;
                }
            }
        }
        if level.get_tile(4, 64, 4) == 0 && level.item_entities.len() == 1 && saw_update {
            removed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        removed,
        "server should remove block, drop item and broadcast UpdateBlock: tile={} items={} update={}",
        level.get_tile(4, 64, 4),
        level.item_entities.len(),
        saw_update
    );
    assert_eq!(
        (
            level.item_entities[0].item.id,
            level.item_entities[0].item.count,
            level.item_entities[0].throw_time
        ),
        (3, 1, 10)
    );
    assert_eq!(level.entities[0].mob.swing_time, -1);
    assert!(level.entities[0].mob.swinging);
}
#[test]
fn server_set_health_applies_hurt_and_heal_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) → server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;
    server_sink.all.clear();

    // client 发 SetHealth(-59) → diff = -59 - (-64) = 5 → p->hurt(NULL, 5)
    client_inst.send(
        &Packet::SetHealth(SetHealthPacket { health: -59 }),
        &mut client_peer,
    );
    let mut hurt_applied = false;
    let mut saw_hurt_event = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, _) in server_sink.except.drain(..) {
            let _ = except_guid;
        }
        for packet in server_sink.all.drain(..) {
            if packet
                == Packet::EntityEvent(EntityEventPacket {
                    entity_id: eid,
                    event_id: 2,
                })
            {
                saw_hurt_event = true;
            }
        }
        if level.entities[0].mob.health == 15 && saw_hurt_event {
            hurt_applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        hurt_applied,
        "server should hurt player by 5 and broadcast HURT: health={} event={}",
        level.entities[0].mob.health, saw_hurt_event
    );

    // client 发 SetHealth(-70) → diff = -6 → p->heal(6) → 15+6 = 21 → clamp 20
    client_inst.send(
        &Packet::SetHealth(SetHealthPacket { health: -70 }),
        &mut client_peer,
    );
    let mut healed = false;
    for tick in 0..400u32 {
        let now = 40_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, _) in server_sink.except.drain(..) {
            let _ = except_guid;
        }
        server_sink.all.clear();
        if level.entities[0].mob.health == 20 {
            healed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        healed,
        "server should heal player to 20: health={}",
        level.entities[0].mob.health
    );
    assert_eq!(
        level.entities[0].mob.invulnerable_time,
        level.entities[0].mob.invulnerable_duration / 2
    );
}
#[test]
fn server_animate_swings_player_and_redispatches_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) → server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;
    server_sink.except.clear();

    // client 发 Animate(Swing, eid)；server 无本地 minecraft->player（None）→ 不忽略
    let pkt = AnimatePacket {
        entity_id: eid,
        action: AnimatePacket::SWING,
    };
    client_inst.send(&Packet::Animate(pkt.clone()), &mut client_peer);
    let mut applied = false;
    let mut saw_except = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, packet) in server_sink.except.drain(..) {
            if except_guid == 2002 && packet == Packet::Animate(pkt.clone()) {
                saw_except = true;
            }
        }
        if level.entities[0].mob.swing_time == -1 && level.entities[0].mob.swinging && saw_except {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "server should swing player and redistribute Animate: swing_time={} swinging={} except={}",
        level.entities[0].mob.swing_time, level.entities[0].mob.swinging, saw_except
    );
}
#[test]
fn client_move_packets_update_entities_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧实体（玩家 id 50）
    let mut client_level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    client_level.add_player(me);

    // 登录后 server 单播 MovePlayer(id=50)
    server_inst.send_to(
        2002,
        &Packet::MovePlayer(MovePlayerPacket {
            entity_id: 50,
            x: 10.0,
            y: 70.0,
            z: -4.0,
            x_rot: 15.0,
            y_rot: 45.0,
        }),
        &mut server_peer,
    );
    let mut moved = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        let e = &client_level.entities[0].mob.entity;
        if (e.x, e.y, e.z) == (10.0, 70.0, -4.0) {
            moved = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(moved, "client should apply MovePlayer");
    let e = &client_level.entities[0].mob.entity;
    assert_eq!((e.y_rot, e.x_rot), (45.0, 15.0));

    // 登录后 server 单播 MoveEntity_PosRot(id=50)
    server_inst.send_to(
        2002,
        &Packet::MoveEntityPosRot(MoveEntityPacketPosRot {
            entity_id: 50,
            x: 12.0,
            y: 71.0,
            z: 12.0,
            x_rot: 30.0,
            y_rot: 60.0,
            has_rot: true,
        }),
        &mut server_peer,
    );
    let mut moved2 = false;
    for tick in 0..400u32 {
        let now = 40_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        let e = &client_level.entities[0].mob.entity;
        if (e.x, e.y, e.z) == (12.0, 71.0, 12.0) {
            moved2 = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(moved2, "client should apply MoveEntity_PosRot");
    let e = &client_level.entities[0].mob.entity;
    assert_eq!((e.y_rot, e.x_rot), (60.0, 30.0));
}
#[test]
fn server_respawn_moves_player_and_redispatches_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) → server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;
    level.entities[0].mob.health = 5;
    server_sink.except.clear();

    // client 发 Respawn(eid) → server 公共重生逻辑 + 转发
    let pkt = RespawnPacket {
        entity_id: eid,
        x: 10.0,
        y: 70.0,
        z: 20.0,
    };
    client_inst.send(&Packet::Respawn(pkt.clone()), &mut client_peer);
    let mut applied = false;
    let mut saw_except = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, packet) in server_sink.except.drain(..) {
            if except_guid == 2002 && packet == Packet::Respawn(pkt.clone()) {
                saw_except = true;
            }
        }
        let e = &level.entities[0].mob.entity;
        if (e.x, e.y, e.z) == (10.0, 70.0, 20.0) && level.entities[0].mob.health == 20 && saw_except
        {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "server should respawn player and redistribute: pos=({},{},{}) health={} except={}",
        level.entities[0].mob.entity.x,
        level.entities[0].mob.entity.y,
        level.entities[0].mob.entity.z,
        level.entities[0].mob.health,
        saw_except
    );
}

#[test]
fn client_respawn_moves_and_heals_player_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧玩家（id 50，受伤）
    let mut client_level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    me.mob.health = 5;
    client_level.add_player(me);

    // 登录后 server 单播 Respawn(id=50)
    server_inst.send_to(
        2002,
        &Packet::Respawn(RespawnPacket {
            entity_id: 50,
            x: 8.0,
            y: 66.0,
            z: 9.0,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        let e = &client_level.entities[0].mob.entity;
        if (e.x, e.y, e.z) == (8.0, 66.0, 9.0) && client_level.entities[0].mob.health == 20 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply Respawn: pos=({},{},{}) health={}",
        client_level.entities[0].mob.entity.x,
        client_level.entities[0].mob.entity.y,
        client_level.entities[0].mob.entity.z,
        client_level.entities[0].mob.health
    );
}
#[test]
fn client_animate_swing_and_wake_up_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧睡眠玩家（id 50）+ 床（4,64,4）与石头地面
    let mut client_level = Level::new();
    client_level.ensure_chunk(0, 0);
    client_level.set_tile_and_data(4, 64, 4, 26, 4);
    client_level.set_tile(3, 63, 3, 1);
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    me.player_is_sleeping = true;
    me.bed_position = (4, 64, 4);
    me.all_players_sleeping = true;
    // PLAYER_SLEEP_FLAG=1 → bit 1（值 2）
    me.mob
        .entity_data
        .set(16, mc_world::entity::synched::DataValue::Byte(2));
    client_level.add_player(me);

    // server 单播 Animate(id=50, Swing=1)
    server_inst.send_to(
        2002,
        &Packet::Animate(AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::SWING,
        }),
        &mut server_peer,
    );
    let mut swung = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.entities[0].mob.swinging && client_level.entities[0].mob.swing_time == -1 {
            swung = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(swung, "client should apply Animate(Swing)");
    assert!(client_level.entities[0].player_is_sleeping);

    // server 单播 Animate(id=50, WAKE_UP=3) → stopSleepInBed(false,false,false)
    server_inst.send_to(
        2002,
        &Packet::Animate(AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::WAKE_UP,
        }),
        &mut server_peer,
    );
    let mut woke = false;
    for tick in 0..400u32 {
        let now = 40_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if !client_level.entities[0].player_is_sleeping
            && client_level.entities[0].sleep_counter == 100
            && client_level.get_data(4, 64, 4) == 0
        {
            woke = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        woke,
        "client should wake via Animate(WAKE_UP): sleeping={} counter={} bed_data={}",
        client_level.entities[0].player_is_sleeping,
        client_level.entities[0].sleep_counter,
        client_level.get_data(4, 64, 4)
    );
    let e = &client_level.entities[0].mob.entity;
    assert_eq!((e.x, e.y, e.z), (3.5, 64.0 + 1.62 + 0.1, 3.5));
    assert!(!client_level.entities[0].all_players_sleeping);
}
#[test]
fn server_player_action_stop_sleeping_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) -> server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;

    // 服务端世界：床 (4,64,4) data=4，石头地面 (3,63,3)；玩家睡眠中
    level.ensure_chunk(0, 0);
    level.set_tile_and_data(4, 64, 4, 26, 4);
    level.set_tile(3, 63, 3, 1);
    level.entities[0].player_is_sleeping = true;
    level.entities[0].bed_position = (4, 64, 4);
    level.entities[0].all_players_sleeping = true;
    level.entities[0].sleep_counter = 0;
    level.entities[0]
        .mob
        .entity_data
        .set(16, DataValue::Byte(2));
    server_sink.all.clear();

    // client 发 PlayerAction(STOP_SLEEPING=6, entity_id=eid)
    client_inst.send(
        &Packet::PlayerAction(PlayerActionPacket {
            action: player_action::STOP_SLEEPING,
            entity_id: eid,
            ..Default::default()
        }),
        &mut client_peer,
    );
    let mut woke = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        server_sink.all.clear();
        if !level.entities[0].player_is_sleeping
            && level.entities[0].sleep_counter == 0
            && level.get_data(4, 64, 4) == 0
        {
            woke = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        woke,
        "server should apply PlayerAction(STOP_SLEEPING): sleeping={} counter={} bed_data={}",
        level.entities[0].player_is_sleeping,
        level.entities[0].sleep_counter,
        level.get_data(4, 64, 4)
    );
    let e = &level.entities[0].mob.entity;
    assert_eq!((e.x, e.y, e.z), (3.5, 64.0 + 1.62 + 0.1, 3.5));
    assert_eq!(level.entities[0].respawn_position(), (3, 64, 3));
}
#[test]
fn server_drop_item_and_send_inventory_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // Ready(CLIENTGENERATION) -> server 将 pending player 加入 level
    client_inst.send(
        &Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }),
        &mut client_peer,
    );
    let mut joined = false;
    for tick in 0..600u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for _ in server_sink.except.drain(..) {}
        if !level.entities.is_empty() {
            joined = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(joined, "player entity should be added after Ready");
    let eid = level.entities[0].mob.entity.entity_id;
    server_sink.all.clear();

    // client 发 DropItem(entity_id=eid, drop_type=1, item=264×2) -> p->drop(item, true)
    client_inst.send(
        &Packet::DropItem(DropItemPacket {
            entity_id: eid,
            drop_type: 1,
            item: ItemInstance::new(264, 2, 0),
        }),
        &mut client_peer,
    );
    let mut dropped = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, _) in server_sink.except.drain(..) {
            let _ = except_guid;
        }
        server_sink.all.clear();
        if level.item_entities.len() == 1 {
            dropped = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(dropped, "server should drop item entity");
    let e = &level.item_entities[0];
    assert_eq!((e.item.id, e.item.count, e.item.aux_value), (264, 2, 0));
    assert_eq!(e.throw_time, 40);
    // 源 getAddPacketFromEntity :65-68：AddItemEntity 广播后速度回写为量化值 25/128
    assert_eq!(
        e.entity.yd, 0.1953125,
        "dropType != 0 -> randomly (quantized writeback)"
    );

    // client 发 SendInventory(entity_id=eid, num_items=1, items=[265×3]) -> replace
    client_inst.send(
        &Packet::SendInventory(SendInventoryPacket {
            entity_id: eid,
            extra: 0,
            num_items: 1,
            items: vec![ItemInstance::new(265, 3, 0)],
        }),
        &mut client_peer,
    );
    let mut replaced = false;
    for tick in 0..400u32 {
        let now = 40_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb =
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&mut level));
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        for (except_guid, _) in server_sink.except.drain(..) {
            let _ = except_guid;
        }
        server_sink.all.clear();
        if level.entities[0].inventory.base.get_item(9) == Some(ItemInstance::new(265, 3, 0)) {
            replaced = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        replaced,
        "server should replace inventory: {:?}",
        level.entities[0].inventory.base.get_item(9)
    );
}
#[test]
fn client_equipment_and_remove_entity_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧远端玩家（id 51）与 mob（id 201）
    let mut client_level = Level::new();
    let mut alex = make_player(0, "Alex", (0.5, 65.0, 0.5));
    alex.mob.entity.entity_id = 51;
    client_level.add_player(alex);
    let mut zombie =
        mc_world::entity::mob::kinds::spawn_zombie(&EntityIdCounter::new(), &mut Random::new(3));
    zombie.entity.entity_id = 201;
    client_level.add_mob(zombie);

    // server 单播 PlayerEquipment / PlayerArmorEquipment / RemoveEntity
    server_inst.send_to(
        2002,
        &Packet::PlayerEquipment(PlayerEquipmentPacket {
            entity_id: 51,
            item_id: 264,
            item_aux_value: 2,
        }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::PlayerArmorEquipment(PlayerArmorEquipmentPacket {
            entity_id: 51,
            head: 54,
            torso: -1,
            legs: -1,
            feet: -1,
        }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::RemoveEntity(RemoveEntityPacket { entity_id: 201 }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        let eq_ok = client_level.entities[0].inventory.get_selected()
            == Some(ItemInstance::new(264, 63, 2));
        let armor_ok = client_level.entities[0].get_armor(0) == ItemInstance::new(310, 1, 0);
        let removed_ok = client_level.mobs[0].entity.removed;
        if eq_ok && armor_ok && removed_ok {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should apply PlayerEquipment/ArmorEquipment/RemoveEntity: eq={:?} armor={:?} removed={}",
        client_level.entities[0].inventory.get_selected(),
        client_level.entities[0].get_armor(0),
        client_level.mobs[0].entity.removed
    );
}
#[test]
fn client_item_entity_add_and_take_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧本机玩家（id 50），清空背包
    let mut client_level = Level::new();
    let mut me = make_player(0, "Me", (0.5, 65.0, 0.5));
    me.mob.entity.entity_id = 50;
    client_level.add_player(me);
    client_level.entities[0].inventory.base.clear_inventory();

    // server 单播 AddItemEntity(301) + TakeItemEntity(301, player 50)
    server_inst.send_to(
        2002,
        &Packet::AddItemEntity(AddItemEntityPacket {
            id: 301,
            item_id: 264,
            item_count: 2,
            aux_value: 1,
            x: 2.0,
            y: 65.0,
            z: 3.0,
            xa: 64,
            ya: 0,
            za: -32,
        }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::TakeItemEntity(TakeItemEntityPacket {
            item_id: 301,
            player_id: 50,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            cb.local_player_entity_id = Some(50);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.item_entities.len() == 1 {
            let e = &client_level.item_entities[0];
            let in_inv = client_level.entities[0]
                .inventory
                .base
                .items
                .iter()
                .flatten()
                .any(|it| it.id == 264 && it.count == 2 && it.aux_value == 1);
            if e.entity.entity_id == 301 && in_inv {
                assert_eq!((e.entity.xd, e.entity.yd, e.entity.zd), (0.5, 0.0, -0.25));
                applied = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should add item entity and take it into inventory: items={} inv_has={}",
        client_level.item_entities.len(),
        client_level.entities[0]
            .inventory
            .base
            .items
            .iter()
            .flatten()
            .any(|it| it.id == 264)
    );
}
#[test]
fn client_add_mob_and_player_after_login() {
    use mc_world::entity::mob::kinds::mob_types;
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧初始为空 level
    let mut client_level = Level::new();
    // server 单播 AddMob(zombie 201) + AddPlayer(Alex 51)
    server_inst.send_to(
        2002,
        &Packet::AddMob(AddMobPacket {
            entity_id: 201,
            type_: mob_types::ZOMBIE,
            x: 7.0,
            y: 65.0,
            z: 8.0,
            x_rot: 0.0,
            y_rot: 0.0,
            entity_data: Default::default(),
            unpack: Vec::new(),
        }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::AddPlayer(AddPlayerPacket {
            owner: 77,
            name: "Alex".to_string(),
            entity_id: 51,
            x: 4.0,
            y: 66.0,
            z: 5.0,
            x_rot: 0.0,
            y_rot: 0.0,
            carried_item_id: 264,
            carried_item_aux_value: 3,
            entity_data: Default::default(),
            unpack: Vec::new(),
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.mobs.len() == 1 && client_level.entities.len() == 1 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should add mob and player: mobs={} players={}",
        client_level.mobs.len(),
        client_level.entities.len()
    );
    let m = &client_level.mobs[0];
    assert_eq!(m.entity.entity_id, 201);
    assert_eq!(m.entity.entity_type, mob_types::ZOMBIE);
    assert_eq!((m.entity.x, m.entity.y, m.entity.z), (7.0, 65.0, 8.0));
    assert_eq!(m.health, 12);
    let p = &client_level.entities[0];
    assert_eq!(p.name, "Alex");
    assert_eq!(p.owner, 77);
    assert_eq!(p.mob.entity.entity_id, 51);
    assert_eq!(
        (p.mob.entity.x, p.mob.entity.y, p.mob.entity.z),
        (4.0, 66.0, 5.0)
    );
    assert_eq!(
        p.inventory.get_selected(),
        Some(ItemInstance::new(264, 1, 3))
    );
    assert_eq!(handler.messages[0], "Alex joined the game");
}
#[test]
fn client_start_game_and_remove_player_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧空 level；server 单播 StartGame（Survival, entityId 50）
    let mut client_level = Level::new();
    server_inst.send_to(
        2002,
        &Packet::StartGame(StartGamePacket {
            level_seed: 42,
            level_generator_version: 0,
            game_type: 1,
            entity_id: 50,
            x: 4.0,
            y: 66.0,
            z: 5.0,
        }),
        &mut server_peer,
    );
    let mut started = false;
    for tick in 0..400u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            cb.my_guid = 2002;
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.entities.len() == 1 {
            started = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(started, "StartGame should create local player");
    assert!(client_level.is_client_side);
    assert_eq!(client_level.seed, 42);
    let p = &client_level.entities[0];
    assert_eq!(p.owner, 2002, "player.owner = GetMyGUID()");
    assert_eq!(p.mob.entity.entity_id, 50);
    assert_eq!(
        (p.mob.entity.x, p.mob.entity.y, p.mob.entity.z),
        (4.0, 66.0, 5.0)
    );

    // server 单播 RemovePlayer(entityId 50, owner 2002) -> 从 players 移除
    server_inst.send_to(
        2002,
        &Packet::RemovePlayer(RemovePlayerPacket {
            entity_id: 50,
            owner: 2002,
        }),
        &mut server_peer,
    );
    let mut removed = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            cb.local_player_entity_id = Some(50);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.entities.is_empty() {
            removed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        removed,
        "RemovePlayer should remove entity from players: {:?}",
        client_level
            .entities
            .iter()
            .map(|p| p.mob.entity.entity_id)
            .collect::<Vec<_>>()
    );
}
#[test]
fn sign_update_and_tile_event_after_login() {
    use mc_world::storage::entities_dat::StoredTileEntity;
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // 两端放 sign(63) 与 chest(54) 方块
    let mut client_level = Level::new();
    for lvl in [&mut server_level, &mut client_level] {
        lvl.ensure_chunk(0, 0);
        lvl.set_tile(1, 64, 2, 63);
        lvl.set_tile(5, 64, 2, 54);
    }

    // server -> client: SignUpdate + TileEvent(chest open count)
    server_inst.send_to(
        2002,
        &Packet::SignUpdate(SignUpdatePacket {
            x: 1,
            y: 64,
            z: 2,
            lines: [
                "A".to_string(),
                "B".to_string(),
                "C".to_string(),
                "D".to_string(),
            ],
        }),
        &mut server_peer,
    );
    server_inst.send_to(
        2002,
        &Packet::TileEvent(TileEventPacket {
            x: 5,
            y: 64,
            z: 2,
            b0: 1,
            b1: 2,
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 20_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        let sign_ok = match client_level.get_tile_entity(1, 64, 2) {
            Some(StoredTileEntity::Sign(sign)) => sign.messages[0] == "A",
            _ => false,
        };
        let chest_ok = match client_level.get_tile_entity(5, 64, 2) {
            Some(StoredTileEntity::Chest(chest)) => chest.open_count == 2,
            _ => false,
        };
        if sign_ok && chest_ok {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(applied, "client should apply SignUpdate and TileEvent");

    // client -> server: SignUpdate -> server 更新 TE 并 redistribute（仅 1 客户端，无其它接收者）
    client_inst.send(
        &Packet::SignUpdate(SignUpdatePacket {
            x: 1,
            y: 64,
            z: 2,
            lines: [
                "W".to_string(),
                "X".to_string(),
                "Y".to_string(),
                "Z".to_string(),
            ],
        }),
        &mut client_peer,
    );
    let mut server_applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        server_sink.to.clear();
        server_sink.except.clear();
        server_sink.all.clear();
        let ok = match server_level.get_tile_entity(1, 64, 2) {
            Some(StoredTileEntity::Sign(sign)) => sign.messages[0] == "W",
            _ => false,
        };
        if ok {
            server_applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        server_applied,
        "server should apply SignUpdate to its tile entity"
    );
}

#[test]
fn client_explode_removes_blocks_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // client 侧：客户端世界 + sign(63) 方块（爆炸后被清除）
    let mut client_level = Level::new();
    client_level.ensure_chunk(0, 0);
    client_level.is_client_side = true;
    client_level.set_tile(1, 64, 2, 63);
    client_level.set_tile(2, 64, 2, 1);

    server_inst.send_to(
        2002,
        &Packet::Explode(ExplodePacket {
            x: 1.5,
            y: 64.5,
            z: 2.5,
            r: 4.0,
            to_blow: vec![TilePos { x: 1, y: 64, z: 2 }, TilePos { x: 2, y: 64, z: 2 }],
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.get_tile(1, 64, 2) == 0 && client_level.get_tile(2, 64, 2) == 0 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        applied,
        "client should clear exploded blocks: t1={} t2={}",
        client_level.get_tile(1, 64, 2),
        client_level.get_tile(2, 64, 2)
    );
    assert!(client_level.item_entities.is_empty(), "客户端不落物");
}

#[test]
fn server_explode_broadcast_clears_client_blocks_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    // 服务端：stone(1) @ (1,64,2),(2,64,2)，调用 ServerSideNetworkHandler::explode（源 Level::explode 接线）
    server_level.ensure_chunk(0, 0);
    assert!(server_level.set_tile(1, 64, 2, 1));
    assert!(server_level.set_tile(2, 64, 2, 1));
    let mut rng = Random::new(0);
    server_handler.explode(
        Some(&mut server_level),
        None,
        1.5,
        64.5,
        2.5,
        4.0,
        false,
        &mut server_sink,
        &mut rng,
    );
    // 从广播中取出 ExplodePacket 发给 client
    let mut sent_explode = false;
    for packet in server_sink.all.drain(..) {
        if matches!(packet, Packet::Explode(_)) {
            server_inst.send_to(2002, &packet, &mut server_peer);
            sent_explode = true;
        }
    }
    assert!(sent_explode, "server should broadcast ExplodePacket");
    assert_eq!(server_level.get_tile(1, 64, 2), 0, "服务端 finalize 已清除");

    // client 侧：同样的方块，收到 ExplodePacket 后清除
    let mut client_level = Level::new();
    client_level.ensure_chunk(0, 0);
    client_level.is_client_side = true;
    client_level.set_tile(1, 64, 2, 1);
    client_level.set_tile(2, 64, 2, 1);
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.get_tile(1, 64, 2) == 0 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(applied, "client should clear server-exploded center block");
    // 客户端按 ExplodePacket 的 toBlow 列表清除，与服务器 finalize 结果一致
    assert_eq!(
        client_level.get_tile(1, 64, 2),
        server_level.get_tile(1, 64, 2)
    );
    assert_eq!(
        client_level.get_tile(2, 64, 2),
        server_level.get_tile(2, 64, 2)
    );
    assert!(client_level.item_entities.is_empty(), "客户端不落物");
}

#[test]
fn server_primed_tnt_add_entity_and_remove_entity_reach_client_after_login() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut handler = ClientSideNetworkHandler::new();
    let mut sink = VecSink::default();
    let mut server_level = Level::new();
    let mut server_handler = ServerSideNetworkHandler::new();
    server_handler.allow_incoming_connections(true);
    let mut server_sink = VecServerSink::default();

    // 登录
    let mut logged_in = false;
    for tick in 0..600u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        for packet in sink.sent.drain(..) {
            client_inst.send(&packet, &mut client_peer);
        }
        {
            let mut scb = ServerNetworkCallback::new(
                &mut server_handler,
                &mut server_sink,
                Some(&mut server_level),
            );
            server_inst.run_events(Some(&mut scb), &mut server_peer, now);
        }
        for (guid, packet) in server_sink.to.drain(..) {
            server_inst.send_to(guid, &packet, &mut server_peer);
        }
        if client_inst.is_logged_in {
            logged_in = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(logged_in, "client should log in");

    let mut client_level = Level::new();
    client_level.ensure_chunk(0, 0);
    client_level.is_client_side = true;
    // 服务端 entityAdded → AddEntityPacket(type 65)
    server_inst.send_to(
        2002,
        &Packet::AddEntity(AddEntityPacket {
            entity_id: 9001,
            type_: 65,
            x: 8.5,
            y: 64.5,
            z: 8.5,
            ..Default::default()
        }),
        &mut server_peer,
    );
    let mut applied = false;
    for tick in 0..400u32 {
        let now = 30_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level.primed_tnts.len() == 1 {
            applied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(applied, "client should add PrimedTnt from AddEntityPacket");
    let t = &client_level.primed_tnts[0];
    assert_eq!(t.entity.entity_id, 9001);
    assert_eq!(t.entity.entity_type, 65);
    assert_eq!(t.life, 80);
    assert_eq!((t.entity.x, t.entity.y, t.entity.z), (8.5, 64.5, 8.5));

    // 服务端 entityRemoved → RemoveEntityPacket
    server_inst.send_to(
        2002,
        &Packet::RemoveEntity(RemoveEntityPacket { entity_id: 9001 }),
        &mut server_peer,
    );
    let mut removed = false;
    for tick in 0..400u32 {
        let now = 50_000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut client_level);
            client_inst.run_events(Some(&mut cb), &mut client_peer, now);
        }
        if client_level
            .primed_tnts
            .first()
            .is_some_and(|t| t.entity.removed)
        {
            removed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        removed,
        "client should remove PrimedTnt on RemoveEntityPacket"
    );
}
