//! RakNetInstance 端到端接线集成测试（PORT-NET-049）：
//! `RakNetInstance`（阶段 1 协议无关层）与真实 `UdpRakPeer`（阶段 3）在本地回环上完成
//! host/connect/announce_server/run_events。

use mc_net::net_event_callback::NetEventCallback;
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::{RakNetInstance, RakPeer};
use std::time::Duration;

#[derive(Default)]
struct Recorder {
    connects: Vec<u64>,
    new_clients: Vec<u64>,
    unable: u32,
    disconnects: Vec<u64>,
}

impl NetEventCallback for Recorder {
    fn on_connect(&mut self, host_guid: u64) {
        self.connects.push(host_guid);
    }
    fn on_new_client(&mut self, client_guid: u64) {
        self.new_clients.push(client_guid);
    }
    fn on_unable_to_connect(&mut self) {
        self.unable += 1;
    }
    fn on_disconnect(&mut self, guid: u64) {
        self.disconnects.push(guid);
    }
}

#[test]
fn host_connect_announce_and_run_events_over_loopback() {
    let mut server_peer = UdpRakPeer::new(1001);
    let mut server_inst = RakNetInstance::new();
    assert!(
        server_inst.host("Test Server", 0, 4, &mut server_peer),
        "host should start"
    );
    let port = server_peer.local_port().expect("server port");
    assert_ne!(port, 0);
    server_inst.announce_server("Test Server", &mut server_peer);

    let mut client_peer = UdpRakPeer::new(2002);
    let mut client_inst = RakNetInstance::new();
    assert!(
        client_inst.connect("127.0.0.1", port as i32, &mut client_peer),
        "connect should start"
    );

    let mut sc = Recorder::default();
    let mut cc = Recorder::default();
    let mut connected = false;
    for tick in 0..400u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        client_inst.run_events(Some(&mut cc), &mut client_peer, now);
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if cc.connects.contains(&1001) && sc.new_clients.contains(&2002) {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        connected,
        "connect/new_client callbacks expected: client_connects={:?} server_new={:?}",
        cc.connects, sc.new_clients
    );
    assert_eq!(
        client_inst.server_guid, 1001,
        "server guid recorded on connect"
    );
    assert_eq!(cc.unable, 0, "no unable_to_connect callbacks");

    // announce_server 设置的 offline ping response：client Ping → UNCONNECTED_PONG → run_events 更新 available_servers
    client_peer.ping("127.0.0.1", port, true);
    let mut got_server = false;
    for tick in 400..900u32 {
        let now = 1000 + tick as u64 * 10;
        client_peer.update(now as u32);
        server_peer.update(now as u32);
        client_inst.run_events(Some(&mut cc), &mut client_peer, now);
        server_inst.run_events(Some(&mut sc), &mut server_peer, now);
        if !client_inst.get_server_list().is_empty() {
            got_server = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        got_server,
        "server list should be populated from announce_server ping response"
    );
    let srv = &client_inst.get_server_list()[0];
    assert_eq!(srv.name, "Test Server");
    assert_eq!(srv.address.port, port);
}
