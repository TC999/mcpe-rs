//! 服务器发现（源 `Minecraft::locateMultiplayer/cancelLocateMultiplayer/joinMultiplayer` +
//! `RakNetInstance::pingForHosts/stopPingForHosts/getServerList`，ADR-002 阶段 4c 后续-3，PORT-NET-120）。

use std::net::Ipv4Addr;

use mc_net::net_event_callback::NetEventCallback;
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::{PingedCompatibleServer, RakNetInstance, SystemAddress};

use crate::multiplayer::MultiplayerSession;

/// 源 `Minecraft::locateMultiplayer` 的 `pingForHosts(19132)`（Minecraft.cpp:1275）。
pub const LOCATE_BASE_PORT: i32 = 19132;

/// `run_events` 需要非空 callback 才处理 `ID_UNCONNECTED_PONG` 与服务器列表维护；
/// 发现阶段没有游戏包回调（源 `locateMultiplayer` 创建的 `ClientSideNetworkHandler` 此时未收到用户包）。
struct DiscoveryCallback;
impl NetEventCallback for DiscoveryCallback {}

/// 客户端服务器发现会话（源 `Minecraft::locateMultiplayer` / `cancelLocateMultiplayer` / `joinMultiplayer`）。
pub struct ServerDiscovery {
    /// 源 `raknetInstance`。
    pub instance: RakNetInstance,
    /// 源 `rakPeer`（监听/广播 ping 的 UDP 端点）。
    pub peer: UdpRakPeer,
    /// 源 `Minecraft::isLookingForMultiplayer`。
    pub is_looking: bool,
}

impl ServerDiscovery {
    /// 源 `Minecraft::locateMultiplayer()`（Minecraft.cpp:1272-1277）：`isLookingForMultiplayer = true`；
    /// `raknetInstance->pingForHosts(basePort)`。
    pub fn locate(guid: u64, base_port: i32, now_ms: u64) -> Self {
        let mut peer = UdpRakPeer::new(guid);
        let mut instance = RakNetInstance::new();
        instance.ping_for_hosts(base_port, &mut peer, now_ms);
        ServerDiscovery {
            instance,
            peer,
            is_looking: true,
        }
    }

    /// 每帧：`peer.update` + `instance.run_events`（处理 `UNCONNECTED_PONG` → 服务器列表；
    /// `run_events` 末尾的 1000ms 重 ping / 3000ms 过期维护）。
    pub fn tick(&mut self, now_ms: u64) {
        if !self.is_looking {
            return;
        }
        self.peer.update(now_ms as u32);
        let ServerDiscovery { instance, peer, .. } = self;
        instance.run_events(Some(&mut DiscoveryCallback), peer, now_ms);
    }

    /// 源 `Minecraft::cancelLocateMultiplayer()`（Minecraft.cpp:1279-1286）：
    /// `isLookingForMultiplayer=false`；`raknetInstance->stopPingForHosts()`。
    pub fn cancel(&mut self) {
        self.is_looking = false;
        self.instance.stop_ping_for_hosts(&mut self.peer);
    }

    /// 源 `RakNetInstance::getServerList()`。
    pub fn servers(&self) -> &[PingedCompatibleServer] {
        self.instance.get_server_list()
    }

    /// 源 `JoinGameScreen::tick()` 的过滤：仅 `name.GetLength() > 0` 的服务器。
    pub fn visible_servers(&self) -> Vec<PingedCompatibleServer> {
        self.servers()
            .iter()
            .filter(|s| !s.name.is_empty())
            .cloned()
            .collect()
    }

    /// 源 `Minecraft::joinMultiplayer(const PingedCompatibleServer&)`（Minecraft.cpp:1288-1295）：
    /// `if (isLookingForMultiplayer && netCallback) { isLookingForMultiplayer = false;
    ///  return raknetInstance->connect(server.address.ToString(false), server.address.GetPort()); } return false;`
    /// 差异：源复用 `raknetInstance`/`netCallback`；Rust 建立新 `MultiplayerSession`（新 peer/handler，
    /// 网络连接行为等价）。
    pub fn join(
        &mut self,
        server: &PingedCompatibleServer,
        guid: u64,
        user_name: &str,
    ) -> Option<MultiplayerSession> {
        if !self.is_looking {
            return None;
        }
        self.is_looking = false;
        let host = address_host(server.address);
        MultiplayerSession::connect(&host, server.address.port, guid, user_name)
    }

    /// 源 `JoinGameScreen::init()` 的 `minecraft->raknetInstance->clearServerList()`。
    pub fn clear_server_list(&mut self) {
        self.instance.clear_server_list();
    }
}

/// 源 `SystemAddress::ToString(false)`：IPv4 地址文本（不含端口）。
pub fn address_host(address: SystemAddress) -> String {
    Ipv4Addr::from(address.binary_address.to_le_bytes()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc_net::raknet_instance::{RakPeer, APP_IDENTIFIER};

    #[test]
    fn locate_starts_pinging_and_visible_filters_empty_names() {
        let mut d = ServerDiscovery::locate(2002, LOCATE_BASE_PORT, 100);
        assert!(d.is_looking);
        assert!(d.instance.is_pinging_for_servers);
        assert_eq!(d.instance.ping_port, LOCATE_BASE_PORT);
        assert_eq!(d.instance.last_ping_time, 100);
        let addr = SystemAddress {
            binary_address: u32::from_le_bytes([192, 168, 1, 5]),
            port: 19132,
        };
        // 空名服务器（appid 后无名字）存在但被 JoinGameScreen 过滤。
        d.instance
            .handle_unconnected_pong(APP_IDENTIFIER, addr, 200, APP_IDENTIFIER, false);
        let named = SystemAddress {
            binary_address: u32::from_le_bytes([192, 168, 1, 6]),
            port: 19133,
        };
        d.instance.handle_unconnected_pong(
            "MCCPP;Demo;My Server",
            named,
            201,
            APP_IDENTIFIER,
            false,
        );
        assert_eq!(d.servers().len(), 2);
        let visible = d.visible_servers();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "My Server");
        assert_eq!(visible[0].address, named);
        assert_eq!(address_host(named), "192.168.1.6");
    }

    #[test]
    fn cancel_stops_pinging_and_stops_peer() {
        let mut d = ServerDiscovery::locate(2002, LOCATE_BASE_PORT, 100);
        assert!(d.peer.is_active());
        d.cancel();
        assert!(!d.is_looking);
        assert!(!d.instance.is_pinging_for_servers);
        assert!(!d.peer.is_active());
        // 取消后 join 返回 None（源 isLookingForMultiplayer 检查）。
        let addr = SystemAddress {
            binary_address: u32::from_le_bytes([127, 0, 0, 1]),
            port: 1,
        };
        let server = PingedCompatibleServer {
            name: "S".to_string(),
            address: addr,
            ping_time: 1,
            is_special: false,
        };
        assert!(d.join(&server, 2002, "Steve").is_none());
    }

    #[test]
    fn clear_server_list_empties_servers() {
        let mut d = ServerDiscovery::locate(2002, LOCATE_BASE_PORT, 100);
        let addr = SystemAddress {
            binary_address: 1,
            port: 2,
        };
        d.instance
            .handle_unconnected_pong("MCCPP;Demo;S", addr, 100, APP_IDENTIFIER, false);
        assert_eq!(d.servers().len(), 1);
        d.clear_server_list();
        assert!(d.servers().is_empty());
    }
}
