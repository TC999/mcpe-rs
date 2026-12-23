//! ClientSideNetworkHandler 适配器（ClientNetworkCallback）与 RakNetInstance/UdpRakPeer 端到端（PORT-NET-053）。

use mc_core::consts::NETWORK_PROTOCOL_VERSION;
use mc_net::client_handler::{ClientNetworkCallback, ClientSideNetworkHandler, PacketSink};
use mc_net::net_event_callback::NetEventCallback;
use mc_net::packet::{LoginPacket, Packet};
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::RakNetInstance;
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
