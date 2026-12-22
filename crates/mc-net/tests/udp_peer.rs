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

    // 用户数据发送尚未接入可靠性层 → false
    assert!(!client.send(
        b"hello",
        PacketPriority::High,
        PacketReliability::Reliable,
        0,
        SendTarget::Unassigned,
        false
    ));
}
