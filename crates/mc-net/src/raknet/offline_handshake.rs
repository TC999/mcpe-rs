//! 源 `raknet/RakPeer.cpp` offline 握手分支（PORT-NET-013，L0 golden）。
//!
//! 覆盖 `ProcessOfflineNetworkPacket`（RakPeer.cpp:4149-4961）中 `LIBCAT_SECURITY==0`、
//! `RAKNET_SUPPORT_IPV6==0` 构建下的离线握手线格式：
//! - 服务端 `ID_OPEN_CONNECTION_REQUEST_1` → `ID_OPEN_CONNECTION_REPLY_1` /
//!   `ID_INCOMPATIBLE_PROTOCOL_VERSION`（:4711-4765）；
//! - 客户端 `ID_OPEN_CONNECTION_REPLY_1` 解析与 `ID_OPEN_CONNECTION_REQUEST_2` 构造（:4327-4454）；
//! - 服务端 `ID_OPEN_CONNECTION_REQUEST_2` 解析与应答（:4766-4956）；
//! - 客户端 `ID_OPEN_CONNECTION_REPLY_2` 解析（:4455-4474）；
//! - 连接失败类包的 guid 读取（:4659-4709）。
//!
//! 源常量：
//! - `RAKNET_PROTOCOL_VERSION = 5`（RakNetVersion.h:8）；
//! - `UDP_HEADER_SIZE = 28`（CCRakNetSlidingWindow.h:41 / CCRakNetUDT.h:35）；
//! - `LIBCAT_SECURITY = 0`（NativeFeatureIncludes.h:42，未覆写）；
//! - `__GET_TIME_64BIT = 1` → `RakNet::Time = u64`、`TimeMS = u32`（RakNetDefines.h:13）。

use crate::bitstream::BitStream;
use crate::raknet::connection_state::{
    ConnectMode, PeerAddress, PeerConnectionState, PeerGuid, SYSTEM_INDEX_NONE,
};
use crate::raknet::offline::OFFLINE_MESSAGE_DATA_ID;
use crate::raknet_instance::message_id;
use crate::raknet_instance::SystemAddress;

/// 源 `RAKNET_PROTOCOL_VERSION`（RakNetVersion.h:8）。
pub const RAKNET_PROTOCOL_VERSION: u8 = 5;
/// 源 `UDP_HEADER_SIZE`（CCRakNetSlidingWindow.h:41）。
pub const UDP_HEADER_SIZE: usize = 28;

/// 源 `BitStream::Write(const SystemAddress&)`（BitStream.h:1128-1146，IPv4 路径）。
///
/// 写 `ipVersion`(4, u8)、`~sin_addr.s_addr` 的 4 字节原始内存序、
/// `sin_port`（网络序）的 2 字节原始内存序。
/// 本工程约定 `SystemAddress.binary_address` 是 `sin_addr.s_addr`（LE 主机上按小端整数读入的值，
/// 例如 127.0.0.1 = `0x0100_007F`），`port` 是主机序端口。
pub fn write_system_address(bs: &mut BitStream, addr: SystemAddress) {
    bs.write_u8(4); // GetIPVersion() == AF_INET → 4
    bs.write_bits(&(!addr.binary_address).to_le_bytes(), 32, true);
    bs.write_bits(&addr.port.to_be_bytes(), 16, true);
}

/// 源 `BitStream::Read(SystemAddress&)`（BitStream.h:1480-1503，IPv4 路径）。
/// `ipVersion != 4`（IPv6 未启用：`RAKNET_SUPPORT_IPV6 == 0`）→ `None`。
pub fn read_system_address(bs: &mut BitStream) -> Option<SystemAddress> {
    let ip_version = bs.read_u8()?;
    if ip_version != 4 {
        return None;
    }
    let mut raw = [0u8; 4];
    if !bs.read_bits(&mut raw, 32, true) {
        return None;
    }
    let mut port = [0u8; 2];
    if !bs.read_bits(&mut port, 16, true) {
        return None;
    }
    Some(SystemAddress {
        binary_address: !u32::from_le_bytes(raw),
        port: u16::from_be_bytes(port),
    })
}

/// 源 `ProcessOfflineNetworkPacket` 的 `ID_OPEN_CONNECTION_REQUEST_1` 分支（RakPeer.cpp:4711-4765）。
///
/// 条件：`data[0] == ID_OPEN_CONNECTION_REQUEST_1 && length > 1 + 16`（严格大于）。
/// `remoteProtocol = data[1 + 16]`；不等 `RAKNET_PROTOCOL_VERSION` 时回
/// `ID_INCOMPATIBLE_PROTOCOL_VERSION + RAKNET_PROTOCOL_VERSION + OFFLINE_ID + serverGuid`；
/// 否则回 `ID_OPEN_CONNECTION_REPLY_1 + OFFLINE_ID + serverGuid + hasSecurity(0) +
/// (uint16)(length + UDP_HEADER_SIZE)`。
pub fn handle_open_connection_request_1(data: &[u8], server_guid: u64) -> Option<Vec<u8>> {
    if data.first() != Some(&message_id::ID_OPEN_CONNECTION_REQUEST_1)
        || data.len() <= 1 + OFFLINE_MESSAGE_DATA_ID.len()
    {
        return None;
    }
    let remote_protocol = data[1 + OFFLINE_MESSAGE_DATA_ID.len()];
    if remote_protocol != RAKNET_PROTOCOL_VERSION {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION);
        bs.write_u8(RAKNET_PROTOCOL_VERSION);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_u64(server_guid);
        return Some(bs.data().to_vec());
    }
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_OPEN_CONNECTION_REPLY_1);
    bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
    bs.write_u64(server_guid);
    bs.write_u8(0); // hasSecurity: 源路径无 _using_security（LIBCAT_SECURITY==0）
    bs.write_u16((data.len() + UDP_HEADER_SIZE) as u16);
    Some(bs.data().to_vec())
}

/// 源 `ID_OPEN_CONNECTION_REPLY_1` 的客户端解析（RakPeer.cpp:4332-4346、4434-4435）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply1 {
    pub server_guid: u64,
    pub server_has_security: bool,
    /// 仅 `server_has_security` 时读取（源 `bsIn.Read(cookie)`）。
    pub cookie: Option<u32>,
    pub mtu: u16,
}

/// 解析 `ID_OPEN_CONNECTION_REPLY_1`：`id + OFFLINE_ID + serverGuid(u64) +
/// hasSecurity(u8) + [cookie(u32)] + mtu(u16)`。
pub fn parse_reply_1(data: &[u8]) -> Option<Reply1> {
    if data.first() != Some(&message_id::ID_OPEN_CONNECTION_REPLY_1) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    bs.read_aligned_bytes(OFFLINE_MESSAGE_DATA_ID.len())?;
    let server_guid = bs.read_u64()?;
    let server_has_security = bs.read_u8()? != 0;
    let cookie = if server_has_security {
        Some(bs.read_u32()?)
    } else {
        None
    };
    let mtu = bs.read_u16()?;
    Some(Reply1 {
        server_guid,
        server_has_security,
        cookie,
        mtu,
    })
}

/// 源 `ID_OPEN_CONNECTION_REPLY_1` 处理里的 `ID_OPEN_CONNECTION_REQUEST_2` 构造
/// （RakPeer.cpp:4347-4443）：`id + OFFLINE_ID + [cookie(u32) + 0u8（无 challenge）] +
/// serverAddress(SystemAddress) + mtu(u16) + clientGuid(u64)`。
///
/// 源写的是 `rcs->systemAddress`（请求队列中目标地址），这里由参数 `server_address` 传入。
pub fn build_request_2(
    reply1: &Reply1,
    server_address: SystemAddress,
    client_guid: u64,
) -> Vec<u8> {
    let mut bs = BitStream::new();
    bs.write_u8(message_id::ID_OPEN_CONNECTION_REQUEST_2);
    bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
    if reply1.server_has_security {
        if let Some(cookie) = reply1.cookie {
            bs.write_u32(cookie);
        }
        // 源 LIBCAT_SECURITY==0 分支：不发送 challenge，写 0
        bs.write_u8(0);
    }
    write_system_address(&mut bs, server_address);
    bs.write_u16(reply1.mtu);
    bs.write_u64(client_guid);
    bs.data().to_vec()
}

/// 源 `ID_OPEN_CONNECTION_REQUEST_2` 的字段（RakPeer.cpp:4771-4821，无安全层）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request2 {
    pub binding_address: SystemAddress,
    pub mtu: u16,
    pub guid: u64,
}

/// 解析 `ID_OPEN_CONNECTION_REQUEST_2`：`id + OFFLINE_ID + bindingAddress(SystemAddress) +
/// mtu(u16) + guid(u64)`。
pub fn parse_request_2(data: &[u8]) -> Option<Request2> {
    if data.first() != Some(&message_id::ID_OPEN_CONNECTION_REQUEST_2) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    bs.read_aligned_bytes(OFFLINE_MESSAGE_DATA_ID.len())?;
    let binding_address = read_system_address(&mut bs)?;
    let mtu = bs.read_u16()?;
    let guid = bs.read_u64()?;
    Some(Request2 {
        binding_address,
        mtu,
        guid,
    })
}

/// 源 `REQUEST_2` 分支的连接判定（RakPeer.cpp:4823-4862）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request2Outcome {
    /// outcome == 0：接受连接。
    Allow,
    /// outcome == 1：同 IP + 同 GUID 且同一未验证条目 → 重发同一应答（`REPLY_2`）。
    DuplicateRequest,
    /// outcome ∈ {2,3,4}：→ `ID_ALREADY_CONNECTED + OFFLINE_ID + guid`。
    AlreadyConnected,
}

/// 源 `REQUEST_2` 的 outcome 判定：`ip_addr_in_use && guid_in_use` 时看是否同一未验证条目
/// （`rssFromSA == rssFromGuid && connectMode == UNVERIFIED_SENDER`，由 `same_unverified_entry` 传入）。
pub fn request_2_outcome(
    ip_addr_in_use: bool,
    guid_in_use: bool,
    same_unverified_entry: bool,
) -> Request2Outcome {
    if ip_addr_in_use && guid_in_use {
        if same_unverified_entry {
            Request2Outcome::DuplicateRequest
        } else {
            Request2Outcome::AlreadyConnected
        }
    } else if ip_addr_in_use || guid_in_use {
        // outcome 3（仅 GUID 冲突）与 outcome 4（仅 IP 冲突）都映射为 ALREADY_CONNECTED
        Request2Outcome::AlreadyConnected
    } else {
        Request2Outcome::Allow
    }
}

/// 源 `ProcessOfflineNetworkPacket` 的 `ID_OPEN_CONNECTION_REQUEST_2` 分支（RakPeer.cpp:4766-4956），
/// 按 outcome / allow / recently 决定应答：
/// - 先构造 `REPLY_2 + OFFLINE_ID + serverGuid + sender(systemAddress) + mtu +
///   requiresSecurityOfThisClient(1 bit, false)`；
/// - `DuplicateRequest` → 直接返回该应答；
/// - `AlreadyConnected` → `ID_ALREADY_CONNECTED + OFFLINE_ID + request.guid`；
/// - `!allow_incoming_connections` → `ID_NO_FREE_INCOMING_CONNECTIONS + OFFLINE_ID + request.guid`；
/// - `this_ip_connected_recently` → `ID_IP_RECENTLY_CONNECTED + OFFLINE_ID + request.guid`；
/// - 否则返回该应答。
pub fn handle_open_connection_request_2(
    request: &Request2,
    sender: SystemAddress,
    server_guid: u64,
    allow_incoming_connections: bool,
    outcome: Request2Outcome,
    this_ip_connected_recently: bool,
) -> Vec<u8> {
    let mut answer = BitStream::new();
    answer.write_u8(message_id::ID_OPEN_CONNECTION_REPLY_2);
    answer.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
    answer.write_u64(server_guid);
    write_system_address(&mut answer, sender);
    answer.write_u16(request.mtu);
    answer.write_bool(false); // requiresSecurityOfThisClient（LIBCAT_SECURITY==0）

    match outcome {
        Request2Outcome::DuplicateRequest => return answer.data().to_vec(),
        Request2Outcome::AlreadyConnected => {
            let mut bs = BitStream::new();
            bs.write_u8(message_id::ID_ALREADY_CONNECTED);
            bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
            bs.write_u64(request.guid);
            return bs.data().to_vec();
        }
        Request2Outcome::Allow => {}
    }
    if !allow_incoming_connections {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_NO_FREE_INCOMING_CONNECTIONS);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_u64(request.guid);
        return bs.data().to_vec();
    }
    if this_ip_connected_recently {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_IP_RECENTLY_CONNECTED);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_u64(request.guid);
        return bs.data().to_vec();
    }
    answer.data().to_vec()
}

/// `REQUEST_2` 服务端路由结果：源 `outcome`（0 允许；1 重复请求；2/3/4 ALREADY_CONNECTED）+ 应答字节。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request2Resolution {
    /// 源 `outcome`（:4834-4862）。
    pub outcome: u8,
    /// 应答报文（`ID_OPEN_CONNECTION_REPLY_2` / `ID_ALREADY_CONNECTED` /
    /// `ID_NO_FREE_INCOMING_CONNECTIONS` / `ID_IP_RECENTLY_CONNECTED` 之一）。
    pub reply: Vec<u8>,
}

/// 源 `ProcessOfflineNetworkPacket` 的 `ID_OPEN_CONNECTION_REQUEST_2` 分支（RakPeer.cpp:4766-4956）的状态接线：
///
/// 解析报文 → 用 `PeerConnectionState` 计算
/// `IPAddrInUse = GetRemoteSystemFromSystemAddress(systemAddress, true, true) != 0`（nwt=true, onlyActive=true）、
/// `GUIDInUse = GetRemoteSystemFromGUID(guid, true) != 0`（onlyActive=true）→
/// `same_unverified_entry = rssFromSA == rssFromGuid && connectMode == UNVERIFIED_SENDER` →
/// `request_2_outcome` → `handle_open_connection_request_2` 产出应答。
///
/// `sender` 对应源 `systemAddress` 参数；以 `SYSTEM_INDEX_NONE` 建模（nwt 查找不依赖 systemIndex）。
pub fn resolve_request_2(
    data: &[u8],
    peer: &PeerConnectionState,
    sender: SystemAddress,
    allow_incoming_connections: bool,
    this_ip_connected_recently: bool,
) -> Option<Request2Resolution> {
    let request = parse_request_2(data)?;
    let sender_addr = PeerAddress::new(sender.binary_address, sender.port, SYSTEM_INDEX_NONE);
    let rss_from_sa = peer.get_remote_system_from_system_address(sender_addr, true, true);
    let guid = PeerGuid::new(request.guid, SYSTEM_INDEX_NONE);
    let rss_from_guid = peer.get_remote_system_from_guid(guid, true);
    let ip_addr_in_use = rss_from_sa.is_some();
    let guid_in_use = rss_from_guid.is_some();
    let same_unverified_entry = match rss_from_sa {
        Some(index) => {
            rss_from_guid == Some(index)
                && peer.remote_systems[index].connect_mode == ConnectMode::UnverifiedSender
        }
        None => false,
    };
    let outcome_code: u8 = if ip_addr_in_use && guid_in_use {
        if same_unverified_entry {
            1
        } else {
            2
        }
    } else if !ip_addr_in_use && guid_in_use {
        3
    } else if ip_addr_in_use && !guid_in_use {
        4
    } else {
        0
    };
    let outcome = request_2_outcome(ip_addr_in_use, guid_in_use, same_unverified_entry);
    let reply = handle_open_connection_request_2(
        &request,
        sender,
        peer.my_guid.g,
        allow_incoming_connections,
        outcome,
        this_ip_connected_recently,
    );
    Some(Request2Resolution {
        outcome: outcome_code,
        reply,
    })
}

/// 源 `ID_OPEN_CONNECTION_REPLY_2` 的客户端解析（RakPeer.cpp:4460-4473）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply2 {
    pub guid: u64,
    pub binding_address: SystemAddress,
    pub mtu: u16,
    pub do_security: bool,
}

/// 解析 `ID_OPEN_CONNECTION_REPLY_2`：`id + OFFLINE_ID + guid(u64) + bindingAddress(SystemAddress) +
/// mtu(u16) + doSecurity(1 bit)`。
pub fn parse_reply_2(data: &[u8]) -> Option<Reply2> {
    if data.first() != Some(&message_id::ID_OPEN_CONNECTION_REPLY_2) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    bs.read_aligned_bytes(OFFLINE_MESSAGE_DATA_ID.len())?;
    let guid = bs.read_u64()?;
    let binding_address = read_system_address(&mut bs)?;
    let mtu = bs.read_u16()?;
    let do_security = bs.read_bool()?;
    Some(Reply2 {
        guid,
        binding_address,
        mtu,
        do_security,
    })
}

/// 源 `ProcessOfflineNetworkPacket` 的失败类包分支（RakPeer.cpp:4659-4709）：
/// `ID_CONNECTION_ATTEMPT_FAILED / ID_NO_FREE_INCOMING_CONNECTIONS / ID_CONNECTION_BANNED /
/// ID_ALREADY_CONNECTED / ID_INVALID_PASSWORD / ID_IP_RECONNECTED / ID_INCOMPATIBLE_PROTOCOL_VERSION`
/// → 跳过 1 字节 id、16 字节 OFFLINE_ID、`INCOMPATIBLE_PROTOCOL_VERSION` 额外 1 字节后读 `guid`。
pub fn error_packet_guid(data: &[u8]) -> Option<u64> {
    let id = *data.first()?;
    if !matches!(
        id,
        message_id::ID_CONNECTION_ATTEMPT_FAILED
            | message_id::ID_NO_FREE_INCOMING_CONNECTIONS
            | message_id::ID_CONNECTION_BANNED
            | message_id::ID_ALREADY_CONNECTED
            | message_id::ID_INVALID_PASSWORD
            | message_id::ID_IP_RECENTLY_CONNECTED
            | message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION
    ) {
        return None;
    }
    let mut bs = BitStream::from_data(&data[1..]);
    bs.read_aligned_bytes(OFFLINE_MESSAGE_DATA_ID.len())?;
    if id == message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION {
        bs.read_u8()?;
    }
    bs.read_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request1(proto: u8, total_len: usize) -> Vec<u8> {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_OPEN_CONNECTION_REQUEST_1);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_u8(proto);
        let mut bytes = bs.data().to_vec();
        while bytes.len() < total_len {
            bytes.push(0);
        }
        bytes
    }

    fn sysaddr(ip: u32, port: u16) -> SystemAddress {
        SystemAddress {
            binary_address: ip,
            port,
        }
    }

    #[test]
    fn system_address_roundtrip_and_wire_shape() {
        let addr = sysaddr(0x0100_007F, 19132);
        let mut bs = BitStream::new();
        write_system_address(&mut bs, addr);
        // ipVersion(4) + ~127.0.0.1 = 128,255,255,254 + port 19132 = 0x4ABC 网络序
        assert_eq!(bs.data(), &[4, 0x80, 0xFF, 0xFF, 0xFE, 0x4A, 0xBC]);
        let mut rd = BitStream::from_data(bs.data());
        assert_eq!(read_system_address(&mut rd), Some(addr));
        // 非 4 的 ipVersion → None
        let mut bad = BitStream::from_data(&[6, 0, 0, 0, 0, 0, 0]);
        assert_eq!(read_system_address(&mut bad), None);
    }

    #[test]
    fn request_1_replies() {
        let data = request1(5, 46);
        let reply = handle_open_connection_request_1(&data, 0x1122_3344_5566_7788).expect("reply");
        let mut exp = BitStream::new();
        exp.write_u8(message_id::ID_OPEN_CONNECTION_REPLY_1);
        exp.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        exp.write_u64(0x1122_3344_5566_7788);
        exp.write_u8(0);
        exp.write_u16((46 + 28) as u16);
        assert_eq!(reply, exp.data().to_vec());

        // 协议版本不符 → INCOMPATIBLE
        let bad = request1(4, 46);
        let reply = handle_open_connection_request_1(&bad, 7).expect("reply");
        let mut exp = BitStream::new();
        exp.write_u8(message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION);
        exp.write_u8(RAKNET_PROTOCOL_VERSION);
        exp.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        exp.write_u64(7);
        assert_eq!(reply, exp.data().to_vec());

        // 长度恰为 1+16 → 不处理（严格大于 17 才处理）
        let mut short = request1(5, 18);
        short.truncate(17);
        assert!(handle_open_connection_request_1(&short, 7).is_none());
        // 非该 id → None
        let mut other = request1(5, 46);
        other[0] = message_id::ID_OPEN_CONNECTION_REQUEST_2;
        assert!(handle_open_connection_request_1(&other, 7).is_none());
    }

    #[test]
    fn reply1_parse_and_request2_build() {
        let reply = Reply1 {
            server_guid: 0xAB,
            server_has_security: false,
            cookie: None,
            mtu: 1400,
        };
        let srv = sysaddr(0x0100_007F, 19132);
        let req = build_request_2(&reply, srv, 0xCAFE);
        let parsed = parse_request_2(&req).expect("parse req2");
        assert_eq!(parsed.binding_address, srv);
        assert_eq!(parsed.mtu, 1400);
        assert_eq!(parsed.guid, 0xCAFE);
        let parsed_reply = parse_reply_1(&reply1_bytes(&reply)).expect("parse reply1");
        assert_eq!(parsed_reply, reply);

        // 带 security：cookie + 0 字节
        let reply_sec = Reply1 {
            server_guid: 0xAB,
            server_has_security: true,
            cookie: Some(0xDEADBEEF),
            mtu: 1200,
        };
        let req2 = build_request_2(&reply_sec, srv, 0x1);
        // 源 LIBCAT_SECURITY==0 构建下服务端 REQUEST_2 解析不读 security 字段（:4771-4821），
        // 因此带 security 前置字段的请求只会被无安全层 parse_request_2 正确解出（此处验证字节布局）：
        // id + offline + cookie + 0 + addr + mtu + guid
        let mut bs = BitStream::from_data(&req2);
        assert_eq!(bs.read_u8(), Some(message_id::ID_OPEN_CONNECTION_REQUEST_2));
        assert_eq!(
            bs.read_aligned_bytes(16).unwrap(),
            OFFLINE_MESSAGE_DATA_ID.to_vec()
        );
        assert_eq!(bs.read_u32(), Some(0xDEADBEEF));
        assert_eq!(bs.read_u8(), Some(0));
        assert_eq!(parse_reply_1(&reply1_bytes(&reply_sec)), Some(reply_sec));
    }

    fn reply1_bytes(r: &Reply1) -> Vec<u8> {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_OPEN_CONNECTION_REPLY_1);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_u64(r.server_guid);
        bs.write_u8(u8::from(r.server_has_security));
        if let Some(c) = r.cookie {
            bs.write_u32(c);
        }
        bs.write_u16(r.mtu);
        bs.data().to_vec()
    }

    #[test]
    fn request2_handler_outcomes_and_replies() {
        let srv = sysaddr(0x0100_007F, 19132);
        let sender = sysaddr(0x0A00_0001, 5555);
        let request = Request2 {
            binding_address: srv,
            mtu: 1400,
            guid: 0xBEEF,
        };
        // Allow → REPLY_2
        let reply = handle_open_connection_request_2(
            &request,
            sender,
            0x99,
            true,
            Request2Outcome::Allow,
            false,
        );
        let parsed = parse_reply_2(&reply).expect("parse reply2");
        assert_eq!(parsed.guid, 0x99);
        assert_eq!(parsed.binding_address, sender);
        assert_eq!(parsed.mtu, 1400);
        assert!(!parsed.do_security);

        // Duplicate → REPLY_2（同一应答）
        let dup = handle_open_connection_request_2(
            &request,
            sender,
            0x99,
            true,
            Request2Outcome::DuplicateRequest,
            false,
        );
        assert_eq!(dup, reply);
        // AlreadyConnected → ID_ALREADY_CONNECTED + offline + guid
        let already = handle_open_connection_request_2(
            &request,
            sender,
            0x99,
            true,
            Request2Outcome::AlreadyConnected,
            false,
        );
        assert_eq!(already[0], message_id::ID_ALREADY_CONNECTED);
        assert_eq!(error_packet_guid(&already), Some(0xBEEF));
        // allow=false → NO_FREE
        let no_free = handle_open_connection_request_2(
            &request,
            sender,
            0x99,
            false,
            Request2Outcome::Allow,
            false,
        );
        assert_eq!(no_free[0], message_id::ID_NO_FREE_INCOMING_CONNECTIONS);
        assert_eq!(error_packet_guid(&no_free), Some(0xBEEF));
        // recently → IP_RECENTLY_CONNECTED
        let recent = handle_open_connection_request_2(
            &request,
            sender,
            0x99,
            true,
            Request2Outcome::Allow,
            true,
        );
        assert_eq!(recent[0], message_id::ID_IP_RECENTLY_CONNECTED);
        assert_eq!(error_packet_guid(&recent), Some(0xBEEF));

        // outcome 判定表
        assert_eq!(
            request_2_outcome(false, false, false),
            Request2Outcome::Allow
        );
        assert_eq!(
            request_2_outcome(true, true, true),
            Request2Outcome::DuplicateRequest
        );
        assert_eq!(
            request_2_outcome(true, true, false),
            Request2Outcome::AlreadyConnected
        );
        assert_eq!(
            request_2_outcome(false, true, false),
            Request2Outcome::AlreadyConnected
        );
        assert_eq!(
            request_2_outcome(true, false, false),
            Request2Outcome::AlreadyConnected
        );
    }

    #[test]
    fn error_packet_guid_handles_incompatible_version() {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_INCOMPATIBLE_PROTOCOL_VERSION);
        bs.write_u8(5);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_u64(0x1234_5678);
        assert_eq!(error_packet_guid(bs.data()), Some(0x1234_5678));

        // 非错误类 id → None
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_UNCONNECTED_PONG);
        bs.write_u8(0);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        bs.write_u64(5);
        assert_eq!(error_packet_guid(bs.data()), None);
    }
}

#[cfg(test)]
mod request2_resolve_tests {
    use super::*;
    use crate::raknet::connection_state::{PeerGuid, RemoteSystem, SYSTEM_INDEX_NONE};
    use crate::raknet_instance::message_id;

    fn sender(ip: u32, port: u16) -> SystemAddress {
        SystemAddress {
            binary_address: ip,
            port,
        }
    }

    fn request2(guid: u64, mtu: u16, bind_ip: u32, bind_port: u16) -> Vec<u8> {
        let mut bs = BitStream::new();
        bs.write_u8(message_id::ID_OPEN_CONNECTION_REQUEST_2);
        bs.write_aligned_bytes(&OFFLINE_MESSAGE_DATA_ID);
        write_system_address(&mut bs, sender(bind_ip, bind_port));
        bs.write_u16(mtu);
        bs.write_u64(guid);
        bs.data().to_vec()
    }

    #[test]
    fn allow_path_replies_reply2_and_other_paths() {
        let mut peer = PeerConnectionState::new(2);
        peer.my_guid = PeerGuid::new(777, SYSTEM_INDEX_NONE);
        let data = request2(2748, 1400, 9, 9);
        let r = resolve_request_2(&data, &peer, sender(100, 5000), true, false).expect("resolve");
        assert_eq!(r.outcome, 0);
        assert_eq!(r.reply[0], message_id::ID_OPEN_CONNECTION_REPLY_2);
        let parsed = parse_reply_2(&r.reply).expect("reply2");
        assert_eq!(parsed.guid, 777);
        assert_eq!(parsed.mtu, 1400);
        assert!(!parsed.do_security);
        // allow=false → NO_FREE
        let r2 = resolve_request_2(&data, &peer, sender(100, 5000), false, false).expect("r2");
        assert_eq!(r2.outcome, 0);
        assert_eq!(r2.reply[0], message_id::ID_NO_FREE_INCOMING_CONNECTIONS);
        // recent=true → IP_RECENTLY_CONNECTED
        let r3 = resolve_request_2(&data, &peer, sender(100, 5000), true, true).expect("r3");
        assert_eq!(r3.reply[0], message_id::ID_IP_RECENTLY_CONNECTED);
    }

    #[test]
    fn outcomes_from_peer_state() {
        // 仅 IP 占用（active 槽位地址匹配，guid 不匹配）→ outcome 4
        let mut peer = PeerConnectionState::new(2);
        peer.my_guid = PeerGuid::new(777, SYSTEM_INDEX_NONE);
        peer.remote_systems[0] = RemoteSystem {
            system_address: PeerAddress::new(100, 5000, SYSTEM_INDEX_NONE),
            guid: PeerGuid::new(11, SYSTEM_INDEX_NONE),
            is_active: true,
            connect_mode: ConnectMode::Connected,
            ..Default::default()
        };
        let data = request2(2748, 1400, 9, 9);
        let r = resolve_request_2(&data, &peer, sender(100, 5000), true, false).unwrap();
        assert_eq!(r.outcome, 4);
        assert_eq!(r.reply[0], message_id::ID_ALREADY_CONNECTED);
        // 仅 GUID 占用 → outcome 3
        let r = resolve_request_2(&data, &peer, sender(200, 6000), true, false).unwrap();
        // guid 2748 不在 peer 中；地址 200:6000 也不在 → outcome 0
        assert_eq!(r.outcome, 0);
        let mut peer2 = PeerConnectionState::new(2);
        peer2.my_guid = PeerGuid::new(777, SYSTEM_INDEX_NONE);
        peer2.remote_systems[0] = RemoteSystem {
            system_address: PeerAddress::new(150, 7000, SYSTEM_INDEX_NONE),
            guid: PeerGuid::new(2748, SYSTEM_INDEX_NONE),
            is_active: true,
            connect_mode: ConnectMode::Connected,
            ..Default::default()
        };
        let r = resolve_request_2(&data, &peer2, sender(100, 5000), true, false).unwrap();
        assert_eq!(r.outcome, 3);
        assert_eq!(r.reply[0], message_id::ID_ALREADY_CONNECTED);
        // 同槽位 + UNVERIFIED_SENDER → outcome 1（reply2），CONNECTED → outcome 2
        let mut same = peer2.clone();
        same.remote_systems[0].system_address = PeerAddress::new(100, 5000, SYSTEM_INDEX_NONE);
        same.remote_systems[0].connect_mode = ConnectMode::UnverifiedSender;
        let r = resolve_request_2(&data, &same, sender(100, 5000), true, false).unwrap();
        assert_eq!(r.outcome, 1);
        assert_eq!(r.reply[0], message_id::ID_OPEN_CONNECTION_REPLY_2);
        same.remote_systems[0].connect_mode = ConnectMode::Connected;
        let r = resolve_request_2(&data, &same, sender(100, 5000), true, false).unwrap();
        assert_eq!(r.outcome, 2);
        assert_eq!(r.reply[0], message_id::ID_ALREADY_CONNECTED);
        // inactive 槽位不算 in-use → outcome 0
        same.remote_systems[0].is_active = false;
        let r = resolve_request_2(&data, &same, sender(100, 5000), true, false).unwrap();
        assert_eq!(r.outcome, 0);
        // 非法数据 → None
        assert!(resolve_request_2(&[1, 2, 3], &peer, sender(100, 5000), true, false).is_none());
    }
}
