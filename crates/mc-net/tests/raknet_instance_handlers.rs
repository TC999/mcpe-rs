//! ClientSideNetworkHandler 适配器（ClientNetworkCallback）与 RakNetInstance/UdpRakPeer 端到端（PORT-NET-053）。

use mc_core::consts::NETWORK_PROTOCOL_VERSION;
use mc_net::client_handler::{ClientNetworkCallback, ClientSideNetworkHandler, PacketSink};
use mc_net::net_event_callback::NetEventCallback;
use mc_net::packet::{LoginPacket, LoginStatusPacket, Packet, SetTimePacket};
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::RakNetInstance;
use mc_net::server_handler::{ServerNetworkCallback, ServerPacketSink, ServerSideNetworkHandler};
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
    let level = Level::new();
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
                ServerNetworkCallback::new(&mut server_handler, &mut server_sink, Some(&level));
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
