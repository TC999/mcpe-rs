//! 阶段 3 接线集成测试：两个 `UdpRakPeer` 在本地回环上完成 RakNet 握手 + ping/pong（PORT-NET-039）。

use mc_net::raknet::connection_state::ConnectMode;
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::message_id;
use mc_net::raknet_instance::{PacketPriority, PacketReliability, RakPeer, SendTarget};
use std::time::Duration;

#[test]
fn two_peers_complete_handshake_and_ping_over_loopback() {
    let mut server = UdpRakPeer::new(1001);
    assert!(server.startup(8, 0));
    server.set_maximum_incoming_connections(8);
    let server_port = server.local_port().expect("server port");
    assert_ne!(server_port, 0);

    let mut client = UdpRakPeer::new(2002);
    assert!(client.startup(4, 0));
    assert!(client.connect("127.0.0.1", server_port));
    // 不支持 IPv6/域名解析 → false
    assert!(!client.connect("::1", server_port));

    // 完整握手：REQUEST_1 → REPLY_1 → REQUEST_2 → REPLY_2（离线消息），随后
    // CONNECTION_REQUEST → ACCEPTED → NEW_INCOMING_CONNECTION 走可靠性层数据报（本卡接线）。
    let mut client_events: Vec<Vec<u8>> = Vec::new();
    let mut server_events: Vec<Vec<u8>> = Vec::new();
    let mut connected = false;
    for tick in 0..200u32 {
        let now = 1000 + tick * 10;
        client.update(now);
        server.update(now);
        while let Some(ev) = client.receive() {
            client_events.push(ev.data);
        }
        while let Some(ev) = server.receive() {
            server_events.push(ev.data);
        }
        if client.peer.remote_systems[0].connect_mode == ConnectMode::Connected
            && server.peer.remote_systems[0].connect_mode == ConnectMode::Connected
        {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        connected,
        "handshake did not complete: client_remote={:?} server_remote={:?} client_ev={:?} server_ev={:?}",
        client.peer.remote_systems[0],
        server.peer.remote_systems[0],
        client_events.iter().map(|d| d.first().copied()).collect::<Vec<_>>(),
        server_events.iter().map(|d| d.first().copied()).collect::<Vec<_>>()
    );
    // 客户端收到 ID_CONNECTION_REQUEST_ACCEPTED 事件；服务端收到 ID_NEW_INCOMING_CONNECTION 事件
    assert!(
        client_events
            .iter()
            .any(|d| d.first() == Some(&message_id::ID_CONNECTION_REQUEST_ACCEPTED)),
        "client did not receive ID_CONNECTION_REQUEST_ACCEPTED"
    );
    assert!(
        server_events
            .iter()
            .any(|d| d.first() == Some(&message_id::ID_NEW_INCOMING_CONNECTION)),
        "server did not receive ID_NEW_INCOMING_CONNECTION"
    );
    assert_eq!(client.peer.remote_systems[0].guid.g, 1001);
    assert_eq!(server.peer.remote_systems[0].guid.g, 2002);

    // ping（离线消息）→ server 收到 ping 事件；client 收到 pong 事件
    client.ping("127.0.0.1", server_port, false);
    let mut got_ping = false;
    let mut got_pong = false;
    for tick in 200..400u32 {
        let now = 1000 + tick * 10;
        server.update(now);
        client.update(now);
        while let Some(ev) = server.receive() {
            if ev.data == vec![message_id::ID_UNCONNECTED_PING] {
                got_ping = true;
            }
        }
        while let Some(ev) = client.receive() {
            if ev.data.first() == Some(&message_id::ID_UNCONNECTED_PONG) {
                got_pong = true;
            }
        }
        if got_ping && got_pong {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(got_ping, "server did not receive ping event");
    assert!(got_pong, "client did not receive pong event");

    // 用户数据：ReliableOrdered 两条（顺序）+ Reliable 一条 → server 收到事件；
    // server 回发给 client；另验广播与未知目标的返回值。
    let p1 = [129u8, 1, 2, 3];
    let p2 = [129u8, 4, 5, 6];
    let p3 = [129u8, 7];
    assert!(client.send(
        &p1,
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(1001),
        false
    ));
    assert!(client.send(
        &p2,
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(1001),
        false
    ));
    assert!(client.send(
        &p3,
        PacketPriority::High,
        PacketReliability::Reliable,
        0,
        SendTarget::Guid(1001),
        false
    ));
    // 未知 guid → false；Unassigned 非广播 → false
    assert!(!client.send(
        &p1,
        PacketPriority::High,
        PacketReliability::Reliable,
        0,
        SendTarget::Guid(9999),
        false
    ));
    assert!(!client.send(
        &p1,
        PacketPriority::High,
        PacketReliability::Reliable,
        0,
        SendTarget::Unassigned,
        false
    ));
    let mut server_payloads: Vec<Vec<u8>> = Vec::new();
    for tick in 400..700u32 {
        let now = 1000 + tick * 10;
        client.update(now);
        server.update(now);
        while let Some(ev) = server.receive() {
            if ev.data.first() == Some(&129) {
                server_payloads.push(ev.data);
            }
        }
        if server_payloads.len() == 3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        server_payloads,
        vec![p1.to_vec(), p2.to_vec(), p3.to_vec()],
        "server payloads in order"
    );
    // server → client 回发 + 广播
    assert!(server.send(
        &[129u8, 9],
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(2002),
        false
    ));
    assert!(server.send(
        &[129u8, 10],
        PacketPriority::High,
        PacketReliability::Unreliable,
        0,
        SendTarget::Unassigned,
        true
    ));
    let mut client_payloads: Vec<Vec<u8>> = Vec::new();
    for tick in 700..1000u32 {
        let now = 1000 + tick * 10;
        server.update(now);
        client.update(now);
        while let Some(ev) = client.receive() {
            if ev.data.first() == Some(&129) {
                client_payloads.push(ev.data);
            }
        }
        if client_payloads.len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        client_payloads.contains(&vec![129u8, 9]),
        "client got reply"
    );
    assert!(
        client_payloads.contains(&vec![129u8, 10]),
        "client got broadcast"
    );

    // 分片与重组：600 字节（> maxDataSize 516）→ SendLayerState 分片（默认 MTU 576 - 28 - 9 - 23）；
    // 接收端 SplitPacketReassembler 重组出完整 600 字节并投递；紧接 500 字节（不分片）保持顺序。
    let big: Vec<u8> = (0..600u16)
        .map(|i| if i == 0 { 129 } else { (i % 251) as u8 })
        .collect();
    assert!(client.send(
        &big,
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(1001),
        false
    ));
    let small: Vec<u8> = (0..500u16)
        .map(|i| if i == 0 { 129 } else { (i % 251) as u8 })
        .collect();
    assert!(client.send(
        &small,
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(1001),
        false
    ));
    let mut big_payloads: Vec<Vec<u8>> = Vec::new();
    for tick in 1000..1400u32 {
        let now = 1000 + tick * 10;
        client.update(now);
        server.update(now);
        while let Some(ev) = server.receive() {
            if ev.data.first() == Some(&129) {
                big_payloads.push(ev.data);
            }
        }
        if big_payloads.len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        big_payloads.len(),
        2,
        "expected reassembled big + small payloads"
    );
    assert_eq!(
        big_payloads[0], big,
        "600-byte payload should be reassembled intact"
    );
    assert_eq!(
        big_payloads[1], small,
        "500-byte payload should follow in order"
    );
}

/// 多连接：一个 server + 两个 client 各自独立握手，服务器的 per-remote 可靠性状态互不干扰。
#[test]
fn two_clients_share_one_server_with_isolated_reliability_state() {
    let mut server = UdpRakPeer::new(1001);
    assert!(server.startup(8, 0));
    server.set_maximum_incoming_connections(8);
    let server_port = server.local_port().expect("server port");

    let mut a = UdpRakPeer::new(2002);
    assert!(a.startup(4, 0));
    assert!(a.connect("127.0.0.1", server_port));
    let mut b = UdpRakPeer::new(3003);
    assert!(b.startup(4, 0));
    assert!(b.connect("127.0.0.1", server_port));

    let mut connected = false;
    for tick in 0..400u32 {
        let now = 1000 + tick * 10;
        a.update(now);
        b.update(now);
        server.update(now);
        let a_ok = a.peer.remote_systems[0].connect_mode == ConnectMode::Connected;
        let b_ok = b.peer.remote_systems[0].connect_mode == ConnectMode::Connected;
        let server_ok = server
            .peer
            .remote_systems
            .iter()
            .filter(|rs| rs.is_active && rs.connect_mode == ConnectMode::Connected)
            .count()
            == 2;
        if a_ok && b_ok && server_ok {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        connected,
        "both clients should connect: server_remotes={:?} a={:?} b={:?}",
        server.peer.remote_systems, a.peer.remote_systems[0], b.peer.remote_systems[0]
    );

    // 握手事件：server 收到两个 NEW_INCOMING_CONNECTION（guid 2002 / 3003）
    let mut incoming_guids: Vec<u64> = Vec::new();
    while let Some(ev) = server.receive() {
        if ev.data.first() == Some(&message_id::ID_NEW_INCOMING_CONNECTION) {
            incoming_guids.push(ev.guid);
        }
    }
    assert!(
        incoming_guids.contains(&2002),
        "server saw client A guid: {incoming_guids:?}"
    );
    assert!(
        incoming_guids.contains(&3003),
        "server saw client B guid: {incoming_guids:?}"
    );
    while a.receive().is_some() {}
    while b.receive().is_some() {}

    // client A、B 各发一条 ReliableOrdered 给 server
    assert!(a.send(
        &[129u8, 1],
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(1001),
        false
    ));
    assert!(b.send(
        &[129u8, 2],
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(1001),
        false
    ));
    let mut server_msgs: Vec<(u64, Vec<u8>)> = Vec::new();
    for tick in 400..800u32 {
        let now = 1000 + tick * 10;
        a.update(now);
        b.update(now);
        server.update(now);
        while let Some(ev) = server.receive() {
            if ev.data.first() == Some(&129) {
                server_msgs.push((ev.guid, ev.data));
            }
        }
        if server_msgs.len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(server_msgs.len(), 2, "server got both client payloads");
    assert!(
        server_msgs.contains(&(2002, vec![129u8, 1])),
        "A payload+guid: {server_msgs:?}"
    );
    assert!(
        server_msgs.contains(&(3003, vec![129u8, 2])),
        "B payload+guid: {server_msgs:?}"
    );

    // server 分别单播回发 → 各自只有目标 client 收到
    assert!(server.send(
        &[129u8, 11],
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(2002),
        false
    ));
    assert!(server.send(
        &[129u8, 12],
        PacketPriority::High,
        PacketReliability::ReliableOrdered,
        0,
        SendTarget::Guid(3003),
        false
    ));
    let mut a_msgs: Vec<Vec<u8>> = Vec::new();
    let mut b_msgs: Vec<Vec<u8>> = Vec::new();
    for tick in 800..1200u32 {
        let now = 1000 + tick * 10;
        a.update(now);
        b.update(now);
        server.update(now);
        while let Some(ev) = a.receive() {
            if ev.data.first() == Some(&129) {
                a_msgs.push(ev.data);
            }
        }
        while let Some(ev) = b.receive() {
            if ev.data.first() == Some(&129) {
                b_msgs.push(ev.data);
            }
        }
        if !a_msgs.is_empty() && !b_msgs.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        a_msgs,
        vec![vec![129u8, 11]],
        "A got only its unicast reply"
    );
    assert_eq!(
        b_msgs,
        vec![vec![129u8, 12]],
        "B got only its unicast reply"
    );
}
