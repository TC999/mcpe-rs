//! 阶段 3 起点：UDP 传输层最小封装（PORT-NET-038）。
//!
//! 对应源 `raknet/SocketLayer.{h,cpp}` 中本工程用到的 IPv4 socket 操作：
//! - `SocketLayer::CreateBoundSocket`（绑定本地端口，非阻塞）→ `std::net::UdpSocket::bind` + `set_nonblocking(true)`；
//! - `SocketLayer::SendTo` → `UdpSocket::send_to`；
//! - `RecvFromLoop`/`RakNetRecvFrom` 的读取 → 非阻塞 `recv_from`（无数据返回 `Ok(None)`）。
//!
//! 地址字节序约定见 `offline_handshake::write_system_address`：
//! `SystemAddress.binary_address` 是 `sin_addr.s_addr` 在 LE 主机上的 u32 值
//! （例：127.0.0.1 → `0x0100_007F`）；`port` 为主机序。
//! IPv6 未启用（`RAKNET_SUPPORT_IPV6 == 0`）→ `SocketAddr::V6` 映射为 0.0.0.0:0（差异登记）。

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};

use crate::raknet_instance::SystemAddress;

/// 源 `SocketLayer` 的最小 UDP 传输封装。
pub struct UdpTransport {
    socket: UdpSocket,
}

impl UdpTransport {
    /// 绑定 `0.0.0.0:port`（`port=0` 由系统分配）并设为非阻塞（源 `SetNonBlocking`）。
    pub fn bind(port: u16) -> io::Result<Self> {
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_nonblocking(true)?;
        Ok(UdpTransport { socket })
    }

    /// 本地绑定端口。
    pub fn local_port(&self) -> io::Result<u16> {
        Ok(self.socket.local_addr()?.port())
    }

    /// 源 `SocketLayer::SendTo`：发送一个 UDP 数据报，返回发送字节数。
    pub fn send_to(&self, data: &[u8], target: SystemAddress) -> io::Result<usize> {
        self.socket
            .send_to(data, system_address_to_socket_addr(target))
    }

    /// 源 `RecvFromLoop` / `RakNetRecvFrom` 的最小读取：
    /// 非阻塞；有数据返回 `Ok(Some((len, sender)))`，`WouldBlock` 返回 `Ok(None)`。
    pub fn recv_from(&self, buf: &mut [u8]) -> io::Result<Option<(usize, SystemAddress)>> {
        match self.socket.recv_from(buf) {
            Ok((len, addr)) => Ok(Some((len, socket_addr_to_system_address(addr)))),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// `SocketAddr` → `SystemAddress`：IPv4 取 `octets` 按小端成 `binary_address`（`sin_addr.s_addr` 主机值），
/// 端口主机序。IPv6 → `0.0.0.0:0`（IPv6 未启用；差异登记）。
pub fn socket_addr_to_system_address(addr: SocketAddr) -> SystemAddress {
    match addr {
        SocketAddr::V4(v4) => SystemAddress {
            binary_address: u32::from_le_bytes(v4.ip().octets()),
            port: v4.port(),
        },
        SocketAddr::V6(_) => SystemAddress {
            binary_address: 0,
            port: 0,
        },
    }
}

/// `SystemAddress` → `SocketAddr`（`socket_addr_to_system_address` 的逆）。
pub fn system_address_to_socket_addr(addr: SystemAddress) -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::from(addr.binary_address.to_le_bytes()),
        addr.port,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn address_conversion_roundtrip_and_loopback_value() {
        let sys = socket_addr_to_system_address(SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::new(127, 0, 0, 1),
            9000,
        )));
        // 约定：127.0.0.1 → sin_addr.s_addr == 0x0100_007F（LE 主机值）
        assert_eq!(sys.binary_address, 0x0100_007F);
        assert_eq!(sys.port, 9000);
        let back = system_address_to_socket_addr(sys);
        assert_eq!(
            back,
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 9000))
        );
        // 0.0.0.0 往返
        let zero = socket_addr_to_system_address(SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::UNSPECIFIED,
            0,
        )));
        assert_eq!(
            system_address_to_socket_addr(zero),
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))
        );
    }

    #[test]
    fn loopback_send_and_recv() {
        let a = UdpTransport::bind(0).expect("bind a");
        let b = UdpTransport::bind(0).expect("bind b");
        let port_a = a.local_port().expect("port a");
        let port_b = b.local_port().expect("port b");
        assert_ne!(port_a, 0);
        let target = SystemAddress {
            binary_address: 0x0100_007F, // 127.0.0.1
            port: port_b,
        };
        // 空读取 → Ok(None)（非阻塞）
        let mut buf = [0u8; 64];
        assert_eq!(b.recv_from(&mut buf).expect("recv empty"), None);
        let sent = a.send_to(b"hello-raknet", target).expect("send");
        assert_eq!(sent, 12);
        let mut received = None;
        for _ in 0..200 {
            if let Some(v) = b.recv_from(&mut buf).expect("recv") {
                received = Some(v);
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let (len, sender) = received.expect("recv data");
        assert_eq!(&buf[..len], b"hello-raknet");
        assert_eq!(
            sender,
            SystemAddress {
                binary_address: 0x0100_007F,
                port: port_a,
            }
        );
    }
}
