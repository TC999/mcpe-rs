//! RakNetInstance Packet 级端到端（PORT-NET-050）：ReadyPacket 经 UdpRakPeer 双向收发并回调 `handle_ready`。

use mc_net::net_event_callback::NetEventCallback;
use mc_net::packet::{ready, Packet, ReadyPacket};
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::RakNetInstance;
use std::time::Duration;

#[derive(Default)]
struct PacketRecorder {
    readies: Vec<(u64, i8)>,
}

impl NetEventCallback for PacketRecorder {
    fn handle_ready(&mut self, source: u64, packet: &ReadyPacket) {
        self.readies.push((source, packet.type_));
    }
}

#[test]
fn ready_packet_roundtrip_between_instance_and_udp_peer() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(client_inst.connect("127.0.0.1", port as i32, &mut client_peer));

    let mut sc = PacketRecorder::default();
    let mut cc = PacketRecorder::default();
    let mut connected = false;
    for tick in 0..400u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        client_inst.run_events(Some(&mut cc), &mut client_peer, now);
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if client_inst.server_guid == 1001 {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(connected, "handshake not complete");
    assert!(sc.readies.is_empty() && cc.readies.is_empty());

    // client → server：RakNetInstance::send（非 server → SendTarget::Guid(server_guid)）
    let p1 = Packet::Ready(ReadyPacket {
        type_: ready::CLIENTGENERATION,
    });
    client_inst.send(&p1, &mut client_peer);
    let mut got = false;
    for tick in 400..800u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        client_inst.run_events(Some(&mut cc), &mut client_peer, now);
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if sc.readies.contains(&(2002, ready::CLIENTGENERATION)) {
            got = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        got,
        "server should receive ReadyPacket from client: {:?}",
        sc.readies
    );

    // server → client：RakNetInstance::send_to(guid)
    let p2 = Packet::Ready(ReadyPacket {
        type_: ready::REQUESTEDCHUNKS,
    });
    server_inst.send_to(2002, &p2, &mut server_peer);
    let mut got_back = false;
    for tick in 800..1200u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        client_inst.run_events(Some(&mut cc), &mut client_peer, now);
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if cc.readies.contains(&(1001, ready::REQUESTEDCHUNKS)) {
            got_back = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        got_back,
        "client should receive ReadyPacket from server: {:?}",
        cc.readies
    );
}
/// 服务器广播：`RakNetInstance::send`（is_server → SendTarget::Unassigned + broadcast=true）经
/// `UdpRakPeer` 广播到所有已连接 client。
#[test]
fn server_broadcast_send_reaches_all_clients() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(server_inst.host("srv", 0, 4, &mut server_peer));
    let port = server_peer.local_port().expect("server port");

    let mut a_peer = UdpRakPeer::new(2002);
    let mut a_inst = RakNetInstance::new();
    assert!(a_inst.connect("127.0.0.1", port as i32, &mut a_peer));
    let mut b_peer = UdpRakPeer::new(3003);
    let mut b_inst = RakNetInstance::new();
    assert!(b_inst.connect("127.0.0.1", port as i32, &mut b_peer));

    let mut sc = PacketRecorder::default();
    let mut ac = PacketRecorder::default();
    let mut bc = PacketRecorder::default();
    let mut connected = false;
    for tick in 0..500u32 {
        let now = 1000 + tick as u64 * 10;
        a_peer.update(now as u32);
        b_peer.update(now as u32);
        server_peer.update(now as u32);
        a_inst.run_events(Some(&mut ac), &mut a_peer, now);
        b_inst.run_events(Some(&mut bc), &mut b_peer, now);
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if a_inst.server_guid == 1001 && b_inst.server_guid == 1001 {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(connected, "both clients should connect");
    assert!(ac.readies.is_empty() && bc.readies.is_empty());

    let p = Packet::Ready(ReadyPacket {
        type_: ready::REQUESTEDCHUNKS,
    });
    server_inst.send(&p, &mut server_peer);
    let mut got_a = false;
    let mut got_b = false;
    for tick in 500..1000u32 {
        let now = 1000 + tick as u64 * 10;
        a_peer.update(now as u32);
        b_peer.update(now as u32);
        server_peer.update(now as u32);
        a_inst.run_events(Some(&mut ac), &mut a_peer, now);
        b_inst.run_events(Some(&mut bc), &mut b_peer, now);
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if ac.readies.contains(&(1001, ready::REQUESTEDCHUNKS)) {
            got_a = true;
        }
        if bc.readies.contains(&(1001, ready::REQUESTEDCHUNKS)) {
            got_b = true;
        }
        if got_a && got_b {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        got_a && got_b,
        "broadcast should reach both clients: a={:?} b={:?}",
        ac.readies,
        bc.readies
    );
}
