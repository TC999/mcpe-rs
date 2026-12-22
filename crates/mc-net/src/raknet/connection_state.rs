//! 源 `raknet/RakPeer.cpp` 的连接状态查询/取消子集（PORT-NET-031，L0 golden）：
//!
//! - `GetConnectionState`（RakPeer.cpp:1499-1553）；
//! - `GetIndexFromSystemAddress(systemAddress, calledFromNetworkThread)`（:2789-2817）；
//! - `GetIndexFromGuid`（:2819-2840）；
//! - `GetSystemAddressFromIndex` / `GetGUIDFromIndex`（:1581-1606）；
//! - `CancelConnectionAttempt`（:1471-1495）。
//!
//! 枚举：`ConnectionState`（RakNetTypes.h:57-75）、`RakPeer::RemoteSystemStruct::ConnectMode`（RakPeer.h:644）。
//! `SystemAddress::operator==` 只比较地址+端口（RakNetTypes.cpp:131）；`RakNetGUID::operator==` 只比较 `g`
//! （RakNetTypes.cpp:664 之后）；默认 `SystemAddress()` = {地址 0, 端口 0, systemIndex=0xFFFF}（RakNetTypes.cpp:347），
//! `UNASSIGNED_RAKNET_GUID = RakNetGUID((uint64_t)-1)`。

/// `(SystemIndex)-1`。
pub const SYSTEM_INDEX_NONE: u16 = 0xFFFF;

/// 源 `ConnectionState`（RakNetTypes.h:57-75）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Pending = 0,
    Connecting = 1,
    Connected = 2,
    Disconnecting = 3,
    SilentlyDisconnecting = 4,
    Disconnected = 5,
    NotConnected = 6,
}

/// 源 `RakPeer::RemoteSystemStruct::ConnectMode`（RakPeer.h:644）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectMode {
    NoAction = 0,
    DisconnectAsap = 1,
    DisconnectAsapSilently = 2,
    DisconnectOnNoAck = 3,
    RequestedConnection = 4,
    HandlingConnectionRequest = 5,
    UnverifiedSender = 6,
    Connected = 7,
}

impl ConnectMode {
    pub fn from_u8(value: u8) -> ConnectMode {
        match value {
            1 => ConnectMode::DisconnectAsap,
            2 => ConnectMode::DisconnectAsapSilently,
            3 => ConnectMode::DisconnectOnNoAck,
            4 => ConnectMode::RequestedConnection,
            5 => ConnectMode::HandlingConnectionRequest,
            6 => ConnectMode::UnverifiedSender,
            7 => ConnectMode::Connected,
            _ => ConnectMode::NoAction,
        }
    }
}

/// 源 `RakNet::SystemAddress` 的查询子集：相等性只看 `binaryAddress`+`port`；
/// `system_index` 仅供 `GetIndexFromSystemAddress` 快路径使用（不参与相等性）。
#[derive(Debug, Clone, Copy)]
pub struct PeerAddress {
    pub binary_address: u32,
    pub port: u16,
    pub system_index: u16,
}

impl PartialEq for PeerAddress {
    fn eq(&self, other: &Self) -> bool {
        self.binary_address == other.binary_address && self.port == other.port
    }
}

impl Eq for PeerAddress {}

impl PeerAddress {
    pub fn new(binary_address: u32, port: u16, system_index: u16) -> Self {
        PeerAddress {
            binary_address,
            port,
            system_index,
        }
    }

    /// 源默认 `SystemAddress()` = `UNASSIGNED_SYSTEM_ADDRESS`（RakNetTypes.cpp:347-354）。
    pub fn unassigned() -> Self {
        PeerAddress {
            binary_address: 0,
            port: 0,
            system_index: SYSTEM_INDEX_NONE,
        }
    }
}

/// 源 `RakNetGUID`（RakNetTypes.h:294-...）：相等性只比较 `g`。
#[derive(Debug, Clone, Copy)]
pub struct PeerGuid {
    pub g: u64,
    pub system_index: u16,
}

impl PartialEq for PeerGuid {
    fn eq(&self, other: &Self) -> bool {
        self.g == other.g
    }
}

impl Eq for PeerGuid {}

impl PeerGuid {
    pub fn new(g: u64, system_index: u16) -> Self {
        PeerGuid { g, system_index }
    }

    /// 源 `UNASSIGNED_RAKNET_GUID = RakNetGUID((uint64_t)-1)`（systemIndex=-1）。
    pub fn unassigned() -> Self {
        PeerGuid {
            g: u64::MAX,
            system_index: SYSTEM_INDEX_NONE,
        }
    }
}

/// 源 `RakPeer::RemoteSystemStruct` 的最小模型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteSystem {
    pub system_address: PeerAddress,
    pub guid: PeerGuid,
    pub is_active: bool,
    pub connect_mode: ConnectMode,
}

impl Default for RemoteSystem {
    fn default() -> Self {
        RemoteSystem {
            system_address: PeerAddress::unassigned(),
            guid: PeerGuid::unassigned(),
            is_active: false,
            connect_mode: ConnectMode::NoAction,
        }
    }
}

/// 源 `AddressOrGUID`（RakNetTypes.h:341-...）的查询子集。
#[derive(Debug, Clone, Copy)]
pub struct AddressOrGuid {
    pub system_address: PeerAddress,
    pub rak_net_guid: PeerGuid,
}

impl AddressOrGuid {
    pub fn from_address(address: PeerAddress) -> Self {
        AddressOrGuid {
            system_address: address,
            rak_net_guid: PeerGuid::unassigned(),
        }
    }

    pub fn from_guid(guid: PeerGuid) -> Self {
        AddressOrGuid {
            system_address: PeerAddress::unassigned(),
            rak_net_guid: guid,
        }
    }
}

/// 源 `RakPeer` 的连接相关状态子集（`remoteSystemList` 与 `requestedConnectionQueue`）。
#[derive(Debug, Clone)]
pub struct PeerConnectionState {
    /// 源 `remoteSystemList[0..maximumNumberOfPeers]`。
    pub remote_systems: Vec<RemoteSystem>,
    /// 源 `requestedConnectionQueue`（本卡仅用 `systemAddress` 参与判定）。
    pub requested_connection_queue: Vec<PeerAddress>,
}

impl Default for PeerConnectionState {
    fn default() -> Self {
        Self::new(0)
    }
}

impl PeerConnectionState {
    /// `maximum_number_of_peers` 即源 `maximumNumberOfPeers` / `remoteSystemList` 长度。
    pub fn new(maximum_number_of_peers: usize) -> Self {
        PeerConnectionState {
            remote_systems: vec![RemoteSystem::default(); maximum_number_of_peers],
            requested_connection_queue: Vec::new(),
        }
    }

    /// 源 `GetIndexFromSystemAddress(systemAddress, calledFromNetworkThread)`（:2789-2817）。
    ///
    /// - `UNASSIGNED_SYSTEM_ADDRESS` → None；
    /// - 快路径：`systemIndex` 合法且该槽位 active 且地址相等 → 直接返回；
    /// - `calledFromNetworkThread` → `GetRemoteSystemIndex`（哈希查找；等价于查找首个地址相等的
    ///   remoteSystemList 条目，不检查 active（源 :3597-3606））；
    /// - 否则先扫 active 条目，再扫全部条目。
    pub fn get_index_from_system_address(
        &self,
        system_address: PeerAddress,
        called_from_network_thread: bool,
    ) -> Option<usize> {
        if system_address == PeerAddress::unassigned() {
            return None;
        }
        let idx = system_address.system_index as usize;
        if system_address.system_index != SYSTEM_INDEX_NONE
            && idx < self.remote_systems.len()
            && self.remote_systems[idx].system_address == system_address
            && self.remote_systems[idx].is_active
        {
            return Some(idx);
        }
        if called_from_network_thread {
            return self
                .remote_systems
                .iter()
                .position(|rs| rs.system_address == system_address);
        }
        self.remote_systems
            .iter()
            .position(|rs| rs.is_active && rs.system_address == system_address)
            .or_else(|| {
                self.remote_systems
                    .iter()
                    .position(|rs| rs.system_address == system_address)
            })
    }

    /// 源 `GetIndexFromGuid(guid)`（:2819-2840）：`UNASSIGNED_RAKNET_GUID` → None；
    /// 快路径同地址版；随后先扫 active 再扫全部。
    pub fn get_index_from_guid(&self, guid: PeerGuid) -> Option<usize> {
        if guid == PeerGuid::unassigned() {
            return None;
        }
        let idx = guid.system_index as usize;
        if guid.system_index != SYSTEM_INDEX_NONE
            && idx < self.remote_systems.len()
            && self.remote_systems[idx].guid == guid
            && self.remote_systems[idx].is_active
        {
            return Some(idx);
        }
        self.remote_systems
            .iter()
            .position(|rs| rs.is_active && rs.guid == guid)
            .or_else(|| self.remote_systems.iter().position(|rs| rs.guid == guid))
    }

    /// 源 `GetConnectionState(systemIdentifier)`（:1499-1553）。
    pub fn get_connection_state(&self, system_identifier: AddressOrGuid) -> ConnectionState {
        if system_identifier.system_address != PeerAddress::unassigned() {
            for address in &self.requested_connection_queue {
                if *address == system_identifier.system_address {
                    return ConnectionState::Pending;
                }
            }
        }
        let index = if system_identifier.system_address != PeerAddress::unassigned() {
            self.get_index_from_system_address(system_identifier.system_address, false)
        } else {
            self.get_index_from_guid(system_identifier.rak_net_guid)
        };
        let Some(index) = index else {
            return ConnectionState::NotConnected;
        };
        let rs = &self.remote_systems[index];
        if !rs.is_active {
            return ConnectionState::Disconnected;
        }
        match rs.connect_mode {
            ConnectMode::DisconnectAsap => ConnectionState::Disconnecting,
            ConnectMode::DisconnectAsapSilently => ConnectionState::SilentlyDisconnecting,
            ConnectMode::DisconnectOnNoAck => ConnectionState::Disconnecting,
            ConnectMode::RequestedConnection
            | ConnectMode::HandlingConnectionRequest
            | ConnectMode::UnverifiedSender => ConnectionState::Connecting,
            ConnectMode::Connected => ConnectionState::Connected,
            ConnectMode::NoAction => ConnectionState::NotConnected,
        }
    }

    /// 源 `GetSystemAddressFromIndex(index)`（:1581-1590）：越界/非 active/非 CONNECTED → `UNASSIGNED_SYSTEM_ADDRESS`。
    pub fn get_system_address_from_index(&self, index: i32) -> PeerAddress {
        if index >= 0 {
            let i = index as usize;
            if i < self.remote_systems.len()
                && self.remote_systems[i].is_active
                && self.remote_systems[i].connect_mode == ConnectMode::Connected
            {
                return self.remote_systems[i].system_address;
            }
        }
        PeerAddress::unassigned()
    }

    /// 源 `GetGUIDFromIndex(index)`（:1597-1606）：条件同上，否则 `UNASSIGNED_RAKNET_GUID`。
    pub fn get_guid_from_index(&self, index: i32) -> PeerGuid {
        if index >= 0 {
            let i = index as usize;
            if i < self.remote_systems.len()
                && self.remote_systems[i].is_active
                && self.remote_systems[i].connect_mode == ConnectMode::Connected
            {
                return self.remote_systems[i].guid;
            }
        }
        PeerGuid::unassigned()
    }

    /// 源 `CancelConnectionAttempt(target)`（:1471-1495）：移除首个地址相等的队列项。
    pub fn cancel_connection_attempt(&mut self, target: PeerAddress) {
        let mut i = 0;
        while i < self.requested_connection_queue.len() {
            if self.requested_connection_queue[i] == target {
                self.requested_connection_queue.remove(i);
                break;
            }
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(ip: u32, port: u16) -> PeerAddress {
        PeerAddress::new(ip, port, SYSTEM_INDEX_NONE)
    }

    fn connected_slot(ip: u32, port: u16, guid: u64, sys_idx: u16) -> RemoteSystem {
        RemoteSystem {
            system_address: PeerAddress::new(ip, port, sys_idx),
            guid: PeerGuid::new(guid, sys_idx),
            is_active: true,
            connect_mode: ConnectMode::Connected,
        }
    }

    #[test]
    fn connection_state_via_address_and_guid() {
        let mut st = PeerConnectionState::new(4);
        st.remote_systems[1] = connected_slot(100, 5000, 0xAAA, 1);
        assert_eq!(
            st.get_connection_state(AddressOrGuid::from_address(addr(100, 5000))),
            ConnectionState::Connected
        );
        assert_eq!(
            st.get_connection_state(AddressOrGuid::from_guid(PeerGuid::new(
                0xAAA,
                SYSTEM_INDEX_NONE
            ))),
            ConnectionState::Connected
        );
        assert_eq!(
            st.get_connection_state(AddressOrGuid::from_address(addr(999, 1))),
            ConnectionState::NotConnected
        );
        // inactive → IS_DISCONNECTED
        st.remote_systems[2].system_address = addr(200, 6000);
        st.remote_systems[2].is_active = false;
        assert_eq!(
            st.get_connection_state(AddressOrGuid::from_address(addr(200, 6000))),
            ConnectionState::Disconnected
        );
        // 各 connectMode 映射
        for (mode, expect) in [
            (ConnectMode::DisconnectAsap, ConnectionState::Disconnecting),
            (
                ConnectMode::DisconnectAsapSilently,
                ConnectionState::SilentlyDisconnecting,
            ),
            (
                ConnectMode::DisconnectOnNoAck,
                ConnectionState::Disconnecting,
            ),
            (
                ConnectMode::RequestedConnection,
                ConnectionState::Connecting,
            ),
            (
                ConnectMode::HandlingConnectionRequest,
                ConnectionState::Connecting,
            ),
            (ConnectMode::UnverifiedSender, ConnectionState::Connecting),
            (ConnectMode::NoAction, ConnectionState::NotConnected),
        ] {
            st.remote_systems[3].system_address = addr(300, 7000);
            st.remote_systems[3].is_active = true;
            st.remote_systems[3].connect_mode = mode;
            assert_eq!(
                st.get_connection_state(AddressOrGuid::from_address(addr(300, 7000))),
                expect,
                "{mode:?}"
            );
        }
        // IS_PENDING：requestedConnectionQueue 命中优先
        st.requested_connection_queue.push(addr(999, 1));
        assert_eq!(
            st.get_connection_state(AddressOrGuid::from_address(addr(999, 1))),
            ConnectionState::Pending
        );
    }

    #[test]
    fn index_lookup_paths() {
        let mut st = PeerConnectionState::new(3);
        st.remote_systems[0].system_address = addr(1, 10);
        st.remote_systems[0].guid = PeerGuid::new(11, SYSTEM_INDEX_NONE);
        st.remote_systems[0].is_active = false;
        st.remote_systems[1].system_address = addr(2, 20);
        st.remote_systems[1].guid = PeerGuid::new(22, SYSTEM_INDEX_NONE);
        st.remote_systems[1].is_active = true;
        // 用户路径优先 active
        assert_eq!(
            st.get_index_from_system_address(addr(1, 10), false),
            Some(0)
        );
        // 网络线程路径不检查 active，取首个
        assert_eq!(st.get_index_from_system_address(addr(1, 10), true), Some(0));
        // 未分配 → None
        assert_eq!(
            st.get_index_from_system_address(PeerAddress::unassigned(), false),
            None
        );
        assert_eq!(st.get_index_from_guid(PeerGuid::unassigned()), None);
        // 快路径：systemIndex 正确且 active 时直接命中
        let fast = PeerAddress::new(2, 20, 1);
        assert_eq!(st.get_index_from_system_address(fast, false), Some(1));
        // 快路径要求 isActive（槽 0 inactive → 回退扫描）
        let fast0 = PeerAddress::new(1, 10, 0);
        assert_eq!(st.get_index_from_system_address(fast0, false), Some(0));
        assert_eq!(st.get_index_from_guid(PeerGuid::new(22, 1)), Some(1));
    }

    #[test]
    fn index_queries_and_cancel() {
        let mut st = PeerConnectionState::new(2);
        st.remote_systems[0] = connected_slot(1, 2, 3, 0);
        assert_eq!(
            st.get_system_address_from_index(0),
            PeerAddress::new(1, 2, 0)
        );
        assert_eq!(st.get_guid_from_index(0).g, 3);
        // 非 CONNECTED / 越界 → UNASSIGNED
        st.remote_systems[1].is_active = true;
        st.remote_systems[1].connect_mode = ConnectMode::RequestedConnection;
        assert_eq!(
            st.get_system_address_from_index(1),
            PeerAddress::unassigned()
        );
        assert_eq!(st.get_guid_from_index(1), PeerGuid::unassigned());
        assert_eq!(
            st.get_system_address_from_index(2),
            PeerAddress::unassigned()
        );
        assert_eq!(
            st.get_system_address_from_index(-1),
            PeerAddress::unassigned()
        );
        // cancel：移除首个匹配
        st.requested_connection_queue.push(addr(5, 50));
        st.requested_connection_queue.push(addr(6, 60));
        st.requested_connection_queue.push(addr(5, 50));
        st.cancel_connection_attempt(addr(5, 50));
        assert_eq!(
            st.requested_connection_queue,
            vec![addr(6, 60), addr(5, 50)]
        );
        st.cancel_connection_attempt(addr(9, 90));
        assert_eq!(st.requested_connection_queue.len(), 2);
    }
}
