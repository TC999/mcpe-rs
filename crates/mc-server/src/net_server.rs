//! dedicated server 网络主循环（PORT-NET-103 · ADR-002 阶段 4a）。
//!
//! 把 mc-net 已验证的闭环（`UdpRakPeer` + `RakNetInstance` + `ServerSideNetworkHandler` +
//! `ServerNetworkCallback`）包成可周期驱动的 `NetServer`：
//!
//! 1. `UdpRakPeer::update(now_ms)`：UDP 收包、可靠性层、握手/重试（源 `RunUpdateCycle` 子集）；
//! 2. `RakNetInstance::run_events`：`Receive()` 循环、登录门控、`createPacket` → `read` → `handle`；
//! 3. `flush_outgoing`：把回调期间 `ServerPacketSink` 记录的包按语义发出
//!    （`send_all` → `send`、`send_to` → `send_to`、`send_except` → `send_except`）。
//!
//! 源对应：`main_dedicated.cpp` 的 dedicated 入口 + `Minecraft::run` 主循环的网络段。
//! 世界 tick / 区块生成 / ServerPlayer 生命周期不在本卡（阶段 4b 起）。

use std::collections::HashMap;

use mc_core::random::Random;
use mc_net::packet::Packet;
use mc_net::raknet::connection_state::ConnectMode;
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::{RakNetInstance, RakPeer};
use mc_net::server_handler::{ServerNetworkCallback, ServerPacketSink, ServerSideNetworkHandler};
use mc_net::server_level::ServerLevel;
use mc_net::server_player::ServerPlayer;
use mc_world::level::Level;

/// 源 MCPE 默认监听端口（`SOCKET_PORT` = 19132）。
pub const DEFAULT_SERVER_PORT: u16 = 19132;
/// 源 dedicated `Minecraft::hostMultiplayer` 的 `STANDALONE_SERVER` 分支：
/// `host(user->name, port, 16)`（Minecraft.cpp:1306）；非 standalone 的默认 4 不用于 dedicated。
pub const DEFAULT_MAX_CONNECTIONS: u16 = 16;
/// 源 dedicated 默认服务器名（`main_dedicated.cpp` 的本地名参数缺省）。
pub const DEFAULT_SERVER_NAME: &str = "MCPE Server";

/// `NetServer` 启动参数。
#[derive(Debug, Clone)]
pub struct NetServerConfig {
    /// 源 `RakPeer::myGuid`；同时作为 `handler.server_guid`（源 `GetMyGUID()`）。
    pub guid: u64,
    /// 监听端口；`0` = 由系统分配（测试用）。
    pub port: u16,
    /// 源 `Startup(maxConnections, ...)` / `SetMaximumIncomingConnections(max)`。
    pub max_connections: u16,
    /// 源 `announceServer(localName)` 的服务器名。
    pub server_name: String,
    /// 源 `minecraft->isCreativeMode()`（Login Success 的 StartGame.gameType）。
    /// dedicated 默认 true：源 `main_dedicated.cpp:55` `LevelSettings(getEpochTimeS(), GameType::Creative)`。
    pub is_creative: bool,
    /// 世界 seed（源 `main_dedicated.cpp` 用 `getEpochTimeS()`；headless 默认 0 可复现，差异登记）。
    pub seed: i64,
    /// 启动时生成 16×16 世界（源 `Minecraft::selectLevel` → `prepareLevel`）。测试可关闭以保持快测。
    pub generate_world: bool,
}

impl Default for NetServerConfig {
    fn default() -> Self {
        NetServerConfig {
            guid: 1,
            port: DEFAULT_SERVER_PORT,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            server_name: DEFAULT_SERVER_NAME.to_string(),
            is_creative: true,
            seed: 0,
            generate_world: true,
        }
    }
}

impl NetServerConfig {
    /// 以 guid 构造默认配置（默认端口 19132 / 4 连接 / `MCPE Server`）。
    pub fn new(guid: u64) -> Self {
        NetServerConfig {
            guid,
            ..NetServerConfig::default()
        }
    }
}

/// 回调期间记录的一次服务端发送（`ServerPacketSink` 三种语义）。
#[derive(Debug, Clone)]
pub enum OutgoingPacket {
    /// 源 `rakPeer->Send(..., UNASSIGNED_SYSTEM_ADDRESS, true)`（全广播）。
    All(Packet),
    /// 源 `rakPeer->Send(..., excludeGuid, true)`（广播排除）。
    Except(u64, Packet),
    /// 源 `rakPeer->Send(..., guid, false)`（单播）。
    To(u64, Packet),
}

/// `ServerPacketSink` 的队列实现：回调只入队，`tick` 末尾统一 flush。
///
/// 之所以不直接发：`run_events` 需要 `&mut dyn RakPeer`，回调内同时持有 `&mut` 会冲突；
/// 源 C++ 在回调里直接 `Send`，Rust 以「先记录、后 flush」实现同一时序（同 tick 内发出）。
#[derive(Debug, Default)]
pub struct QueuedServerSink {
    pub outgoing: Vec<OutgoingPacket>,
}

impl ServerPacketSink for QueuedServerSink {
    fn send_all(&mut self, packet: Packet) {
        self.outgoing.push(OutgoingPacket::All(packet));
    }

    fn send_except(&mut self, packet: Packet, except: u64) {
        self.outgoing.push(OutgoingPacket::Except(except, packet));
    }

    fn send_to(&mut self, guid: u64, packet: Packet) {
        self.outgoing.push(OutgoingPacket::To(guid, packet));
    }
}

/// dedicated server 网络主循环（单线程，调用方驱动 `tick`）。
pub struct NetServer {
    /// 源 `RakNetInstance* raknetInstance`。
    pub instance: RakNetInstance,
    /// 源 `RakPeerInterface* rakPeer`（真实 UDP 实现）。
    pub peer: UdpRakPeer,
    /// 源 `ServerSideNetworkHandler`。
    pub handler: ServerSideNetworkHandler,
    /// 回调期间的发送队列。
    pub sink: QueuedServerSink,
    /// 源 `Level`（headless；阶段 4b 接世界生成）。
    pub level: Level,
    /// 启动参数。
    pub config: NetServerConfig,
    /// 源 `Mth::random()`（ServerPlayer 构造随机源；按字段播种，差异登记）。
    pub login_random: Random,
    /// 源 `Mth::random()`（服务端实体事件随机源；按字段播种，差异登记）。
    pub event_random: Random,
    /// 已完成 tick 数（诊断用）。
    pub ticks: u64,
    /// 源每玩家 `ServerPlayer` 状态（`_sentHealth` / `_containerCounter`），key = owner guid。
    /// 玩家 Ready 进世界后由 `tick_server_players` 创建，断开时清理。
    pub server_players: HashMap<u64, ServerPlayer>,
    /// 源 `ServerLevel` 的世界时间/睡眠状态（PORT-NET-106）。
    pub server_level: ServerLevel,
}

impl NetServer {
    /// 启动服务器：绑定 UDP → `RakNetInstance::host` → 允许入站连接 → announce。
    ///
    /// 返回 `None` 表示 UDP 绑定/启动失败（源 `RakPeer::Startup` 失败）。
    pub fn start(config: NetServerConfig) -> Option<NetServer> {
        let mut peer = UdpRakPeer::new(config.guid);
        let mut instance = RakNetInstance::new();
        if !instance.host(
            &config.server_name,
            config.port as i32,
            config.max_connections as i32,
            &mut peer,
        ) {
            return None;
        }
        let mut handler = ServerSideNetworkHandler::new();
        // 源 `ServerSideNetworkHandler` 构造后 `serverGuid = rakPeer->GetMyGUID()`。
        handler.server_guid = peer.my_guid();
        // 源 `allowIncomingConnections(bool)`：置标志并 `announceServer`。
        handler.allow_incoming_connections(true);
        instance.announce_server(&config.server_name, &mut peer);
        let mut level = Level::new();
        level.seed = config.seed;
        // 源 `Level::Level` 的 `random(1)`（Level.cpp:39）；`Level::new` 默认 0（既有差异）。
        level.random = Random::new(1);
        if config.generate_world {
            // 源 `Minecraft::prepareLevel`（Minecraft.cpp:359-432）：16×16 区块生成 → `setInitialSpawn`。
            mc_world::worldgen::generate_world(&mut level, config.seed);
            level.set_initial_spawn();
        }
        Some(NetServer {
            instance,
            peer,
            handler,
            sink: QueuedServerSink::default(),
            level,
            config,
            login_random: Random::new(0),
            event_random: Random::new(0),
            ticks: 0,
            server_players: HashMap::new(),
            server_level: ServerLevel::new(),
        })
    }

    /// 本地监听端口（`start` 之后可用；`port=0` 时为系统分配值）。
    pub fn local_port(&self) -> Option<u16> {
        self.peer.local_port()
    }

    /// 驱动一次服务器主循环（调用方按帧/固定间隔调用 `now_ms` 递增）。
    ///
    /// 顺序：`peer.update`（收包/可靠性/握手）→ `run_events`（派发）→ `tick_player_sleep` →
    /// `handler.tick_entities_only`（实体 tick/广播）→ `tick_server_players` → `update_sleeping_player_list` →
    /// `server_level.tick`（Level::tick + SetTime + sendEntityData + 睡眠）→ `flush_outgoing`（发送）。
    pub fn tick(&mut self, now_ms: u64) {
        self.peer.update(now_ms as u32);
        let (login_random, event_random) = {
            let mut cb = ServerNetworkCallback::new(
                &mut self.handler,
                &mut self.sink,
                Some(&mut self.level),
            );
            cb.is_creative = self.config.is_creative;
            // 源 `Mth::random()` 是全局随机：把字段值搬进回调，结束后回写，使连续登录/事件推进同一序列。
            cb.login_random = std::mem::replace(&mut self.login_random, Random::new(0));
            cb.event_random = std::mem::replace(&mut self.event_random, Random::new(0));
            self.instance
                .run_events(Some(&mut cb), &mut self.peer, now_ms);
            (
                std::mem::replace(&mut cb.login_random, Random::new(0)),
                std::mem::replace(&mut cb.event_random, Random::new(0)),
            )
        };
        self.login_random = login_random;
        self.event_random = event_random;
        // 源 `Minecraft::tick`：`runEvents` → `level->tickEntities()` → `level->tick()`。
        // 1) 玩家 `Player::tick` 的睡眠子集（`super::tick()` 先于 `ServerPlayer::tick` 追加逻辑）。
        self.tick_player_sleep();
        // 2) 源 `tickEntities` 实体部分（玩家 baseTick / items / mobs / PrimedTnt / FallingTile）+ 增删/爆炸/掉落广播。
        let mut random = std::mem::replace(&mut self.level.random, Random::new(0));
        self.handler
            .tick_entities_only(Some(&mut self.level), &mut self.sink, &mut random);
        self.level.random = random;
        // 3) 源 `ServerPlayer::tick`（`_sentHealth` 差分 / `useItemDuration--`）。
        self.tick_server_players();
        // 4) 源 `Player::startSleepInBed`/`stopSleepInBed` 内调用 `level->updateSleepingPlayerList()`；
        //    Rust 入睡路径未移植 → 每 tick 收敛（差异登记，PORT-NET-106）。
        self.server_level
            .update_sleeping_player_list(&mut self.level, &mut self.sink);
        // 5) 源 `ServerLevel::tick`（`super::tick()` = Level::tick + SetTime 广播 + sendEntityData + 睡眠跳夜/唤醒）。
        self.server_level
            .tick(&mut self.level, &mut self.server_players, &mut self.sink);
        self.flush_outgoing();
        self.ticks += 1;
    }

    /// 源 `Player::tick`（Player.cpp:219-247）的睡眠子集（PORT-NET-106）：在实体 tick 之前驱动。
    fn tick_player_sleep(&mut self) {
        let mut players = std::mem::take(&mut self.level.entities);
        for player in players.iter_mut() {
            if player.owner == 0 {
                continue;
            }
            player.tick_sleep(&mut self.level);
        }
        self.level.entities = players;
    }

    /// 源 `Level::tickEntities` 的 `ServerPlayer::tick` 子集（PORT-NET-105）：
    /// 对 `level.entities` 中 `owner != 0` 的玩家驱动 `ServerPlayer::tick`（`_sentHealth` 差分 + useItemDuration）。
    ///
    /// 源 `ServerPlayer` 随实体销毁：owner 不再存在于 `level.entities` 时清理其状态。
    fn tick_server_players(&mut self) {
        let live_owners: Vec<u64> = self
            .level
            .entities
            .iter()
            .filter(|p| p.owner != 0)
            .map(|p| p.owner)
            .collect();
        self.server_players
            .retain(|owner, _| live_owners.contains(owner));

        let mut players = std::mem::take(&mut self.level.entities);
        for player in players.iter_mut() {
            if player.owner == 0 {
                continue;
            }
            // 源 `ServerPlayer::tick` 的追加部分（`_sentHealth` / useItemDuration）；`Player::tick` 睡眠子集在
            // `tick_player_sleep`（实体 tick 前，PORT-NET-106/107）。
            let state = self.server_players.entry(player.owner).or_default();
            state.tick(player, &mut self.sink);
        }
        self.level.entities = players;
    }

    /// 把队列里的发送按 `OutgoingPacket` 语义发出。
    fn flush_outgoing(&mut self) {
        let outgoing = std::mem::take(&mut self.sink.outgoing);
        for item in outgoing {
            match item {
                OutgoingPacket::All(packet) => {
                    self.instance.send(&packet, &mut self.peer);
                }
                OutgoingPacket::To(guid, packet) => {
                    self.instance.send_to(guid, &packet, &mut self.peer);
                }
                OutgoingPacket::Except(guid, packet) => {
                    self.instance.send_except(guid, &packet, &mut self.peer);
                }
            }
        }
    }

    /// 已连接（RakNet connected）的 remote 数。
    pub fn connection_count(&self) -> usize {
        self.peer
            .peer
            .remote_systems
            .iter()
            .filter(|rs| rs.is_active && rs.connect_mode == ConnectMode::Connected)
            .count()
    }

    /// 世界中玩家实体数（源 `level->players` 的长度）。
    pub fn player_count(&self) -> usize {
        self.level.entities.len()
    }

    /// 停止服务器（源 `disconnect` → `RakPeer::Shutdown(500)` 的最小映射）。
    pub fn shutdown(&mut self) {
        self.instance.disconnect(&mut self.peer);
    }
}
