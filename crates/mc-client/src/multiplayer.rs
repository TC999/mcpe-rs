//! 客户端联机接入（ADR-002 阶段 4c，PORT-NET-117）。
//!
//! 源对应：
//! - `client/Minecraft.cpp`：`joinMultiplayer`（:1288-1295）、`update` 的 `runEvents`（:459-461）、
//!   `setLevel`（:269-312）、`_levelGenerated`（:1337-1384）；
//! - `network/ClientSideNetworkHandler.cpp`：`onConnect`（:82-90）、`handle(StartGamePacket*)`（:137-169）、
//!   `handle(ChunkDataPacket*)`（:459-603）、`levelGenerated`（:643-651）、`onDisconnect`（:97-114）；
//! - `client/multiplayer/MultiPlayerLevel.h`：`validateSpawn`（:89-91）。

use mc_core::random::Random;
use mc_net::client_handler::{ClientSideNetworkHandler, PacketSink};
use mc_net::net_event_callback::NetEventCallback;
use mc_net::packet::*;
use mc_net::raknet::udp_peer::UdpRakPeer;
use mc_net::raknet_instance::{RakNetInstance, RakPeer};
use mc_world::entity::mob::ClientSideMobLevel;
use mc_world::level::Level;
use mc_world::level_data::GameType;

/// 发送队列：`run_events` 期间收集包，tick 末尾统一发给真实 peer
/// （源 `IRakNetInstance::send(Packet&)` 的最小等价）。
#[derive(Debug, Default)]
pub struct SessionSink {
    pub packets: Vec<Packet>,
}

impl PacketSink for SessionSink {
    fn send(&mut self, packet: Packet) {
        self.packets.push(packet);
    }
}

/// 会话的客户端状态：源 `Minecraft` 的 level / local player / creative / netCallback 子集。
pub struct ClientState {
    pub handler: ClientSideNetworkHandler,
    pub level: Option<Level>,
    pub sink: SessionSink,
    pub user_name: String,
    pub my_guid: u64,
    pub local_player_entity_id: Option<i32>,
    pub is_creative: bool,
    pub event_random: Random,
    pub unable_to_connect: bool,
    pub disconnected: bool,
    /// 世界数据有变化（StartGame 等全量重建），窗口网格需重建（PORT-NET-122）。
    pub level_dirty: bool,
    /// 需重建网格的 16³ 子块 `(cx,cy,cz)`（源 `LevelRenderer` 的 tileChanged → RenderChunk 脏标记，PORT-NET-130/146）。
    pub dirty_chunks: Vec<(i32, i32, i32)>,
    /// 源 `handle(ContainerOpenPacket*)`（ClientSideNetworkHandler.cpp:820-839）的窗口屏请求
    /// （`player->openContainer/openFurnace` + `containerMenu->containerId = packet->containerId`；PORT-NET-137）。
    pub pending_container_open: Option<ContainerOpenPacket>,
    /// 源 `handle(ContainerClosePacket*)`（:841-846）→ `player->closeContainer()` 的窗口关闭请求。
    pub pending_container_close: bool,
}

impl ClientState {
    pub fn new(user_name: impl Into<String>, my_guid: u64) -> Self {
        ClientState {
            handler: ClientSideNetworkHandler::new(),
            level: None,
            sink: SessionSink::default(),
            user_name: user_name.into(),
            my_guid,
            local_player_entity_id: None,
            is_creative: false,
            event_random: Random::new(0),
            unable_to_connect: false,
            disconnected: false,
            level_dirty: false,
            dirty_chunks: Vec::new(),
            pending_container_open: None,
            pending_container_close: false,
        }
    }

    /// 标记 16³ 子块脏（去重）供窗口增量重建网格。
    fn mark_section_dirty(&mut self, s: (i32, i32, i32)) {
        if !self.dirty_chunks.contains(&s) {
            self.dirty_chunks.push(s);
        }
    }

    /// 标记整列区块脏（ChunkData：源 `setTilesDirty(x0..x1, y0..y1, z0..z1)` 覆盖整列高度 → 全 8 个 y 子块）。
    fn mark_column_dirty(&mut self, cx: i32, cz: i32) {
        for cy in 0..crate::play::CHUNK_SECTIONS {
            self.mark_section_dirty((cx, cy, cz));
        }
    }

    /// 源 `LevelRenderer::tileChanged(x,y,z)`（LevelRenderer.cpp:871-874）：`setDirty(x-1, y-1, z-1, x+1, y+1, z+1)`，
    /// 换算 16³ 子块范围（y 子块按源 yChunks 环绕；PORT-NET-145/146）。
    fn mark_block_dirty(&mut self, x: i32, y: i32, z: i32) {
        for s in crate::play::dirty_sections_for_tile_change(x, y, z) {
            self.mark_section_dirty(s);
        }
    }
}

impl NetEventCallback for ClientState {
    /// 源 `ClientSideNetworkHandler::onConnect`（ClientSideNetworkHandler.cpp:82-90）。
    fn on_connect(&mut self, host_guid: u64) {
        self.handler
            .on_connect(host_guid, &self.user_name, &mut self.sink);
    }

    /// 源 `ClientSideNetworkHandler::onUnableToConnect`（:92-95，仅日志）。
    fn on_unable_to_connect(&mut self) {
        self.unable_to_connect = true;
    }

    /// 源 `ClientSideNetworkHandler::onDisconnect`（:97-114）。
    fn on_disconnect(&mut self, _guid: u64) {
        self.disconnected = true;
        self.handler
            .on_disconnect(self.level.as_mut(), self.local_player_entity_id);
    }

    /// 源 `handle(LoginStatusPacket*)`（:116-134）；Success 的 `setIsLoggedIn(true)` 由
    /// `RakNetInstance::run_events` 在派发后完成（PORT-NET-054）。
    fn handle_login_status(&mut self, _source: u64, packet: &LoginStatusPacket) {
        self.handler.handle_login_status(packet);
    }

    /// 源 `handle(StartGamePacket*)`（:137-169）：新建客户端 Level（`MultiPlayerLevel` 语义）+
    /// LocalPlayer + `levelGenerated`（Ready CLIENTGENERATION + arrange + 首个 RequestChunk）。
    fn handle_start_game(&mut self, _source: u64, packet: &StartGamePacket) {
        let mut level = Level::new();
        // 源 `MultiPlayerLevel` 子类（PORT-NET-118/119）：客户端联机语义（tick/方块写入/计划刻覆写）。
        level.multiplayer_client = true;
        self.handler.handle_start_game(
            Some(&mut level),
            packet,
            self.my_guid,
            &mut self.event_random,
        );
        // 源 `MultiPlayerLevel::validateSpawn`（MultiPlayerLevel.h:89-91）：setSpawnPos(Pos(8,64,8))。
        level.set_spawn_pos(8, 64, 8);
        self.local_player_entity_id = Some(packet.entity_id);
        // 源 `minecraft->setIsCreativeMode(isCreative)`（handle(StartGamePacket*) :159-168）。
        self.is_creative = packet.game_type == GameType::Creative.as_int();
        // 源 `_levelGenerated` → `netCallback->levelGenerated(level)`（Minecraft.cpp:1368-1370）：
        // `levelGenerated` / `arrangeRequestChunkOrder` 以 `minecraft->player` 的位置排序（:633-637）。
        let player_pos = level
            .entities
            .last()
            .map(|p| (p.mob.entity.x, p.mob.entity.z));
        self.handler.level_generated(player_pos, &mut self.sink);
        self.level = Some(level);
        self.level_dirty = true;
    }

    /// 源 `handle(ChunkDataPacket*)`（:459-603）：写方块/元数据；256 块后 Ready(REQUESTEDCHUNKS) + 回放缓冲。
    fn handle_chunk_data(&mut self, _source: u64, packet: &ChunkDataPacket) {
        let Some(level) = self.level.as_mut() else {
            return;
        };
        self.handler
            .handle_chunk_data(packet, level, &mut self.sink);
        // 源 `handle(ChunkDataPacket*)` 末尾 `level->setTilesDirty(x0..x1, y0..y1, z0..z1)`（ClientSideNetworkHandler.cpp:557-561）
        // → `LevelRenderer::setDirty(x0-1..x1+1)`（LevelRenderer.cpp:877-880）：用 3×3 邻域覆盖（边界列更新会脏到相邻区块）。
        for dx in -1..=1 {
            for dz in -1..=1 {
                self.mark_column_dirty(packet.x + dx, packet.z + dz);
            }
        }
    }

    /// 源 `handle(UpdateBlockPacket*)`（:403-428）：已加载直接 setTileAndData，否则缓冲。
    fn handle_update_block(&mut self, _source: u64, packet: &UpdateBlockPacket) {
        let Some(level) = self.level.as_mut() else {
            return;
        };
        let loaded = self.handler.is_chunk_loaded(packet.x >> 4, packet.z >> 4);
        self.handler.handle_update_block(packet, level);
        if loaded {
            self.mark_block_dirty(packet.x, packet.y as i32, packet.z);
        } else {
            // 未加载区块的更新进入 bufferedBlockUpdates，全部加载后回放（可能跨区块）→ 全量重建。
            self.level_dirty = true;
        }
    }

    /// 源 `handle(SetTimePacket*)`（:179-186）。
    fn handle_set_time(&mut self, _source: u64, packet: &SetTimePacket) {
        self.handler.handle_set_time(self.level.as_mut(), packet);
    }

    /// 源 `handle(HurtArmorPacket*)`（:804-810）。
    fn handle_hurt_armor(&mut self, _source: u64, packet: &HurtArmorPacket) {
        self.handler
            .handle_hurt_armor(self.level.as_mut(), self.local_player_entity_id, packet);
    }

    /// 源 `handle(SetHealthPacket*)`（:788-794）。
    fn handle_set_health(&mut self, _source: u64, packet: &SetHealthPacket) {
        self.handler
            .handle_set_health(self.level.as_mut(), self.local_player_entity_id, packet);
    }

    /// 源 `handle(SetSpawnPositionPacket*)`（:796-802）。
    fn handle_set_spawn_position(&mut self, _source: u64, packet: &SetSpawnPositionPacket) {
        self.handler.handle_set_spawn_position(
            self.level.as_mut(),
            self.local_player_entity_id,
            packet,
        );
    }

    /// 源 `handle(AdventureSettingsPacket*)`（:909-915）。
    fn handle_adventure_settings(&mut self, _source: u64, packet: &AdventureSettingsPacket) {
        self.handler
            .handle_adventure_settings(self.level.as_mut(), packet);
    }

    /// 源 `handle(SetEntityDataPacket*)`（:725-738）。
    fn handle_set_entity_data(&mut self, _source: u64, packet: &SetEntityDataPacket) {
        self.handler
            .handle_set_entity_data(self.level.as_mut(), packet);
    }

    /// 源 `handle(SetEntityMotionPacket*)`（:740-753）。
    fn handle_set_entity_motion(&mut self, _source: u64, packet: &SetEntityMotionPacket) {
        self.handler
            .handle_set_entity_motion(self.level.as_mut(), packet);
    }

    /// 源 `handle(MovePlayerPacket*)`（:375-386）。
    fn handle_move_player(&mut self, _source: u64, packet: &MovePlayerPacket) {
        self.handler.handle_move_player(self.level.as_mut(), packet);
    }

    /// 源 `handle(MoveEntityPacket*)`（:388-401）。
    fn handle_move_entity(&mut self, _source: u64, packet: &MoveEntityPacket) {
        self.handler.handle_move_entity(self.level.as_mut(), packet);
    }

    /// 源 `handle(RespawnPacket*)`（:812-818）。
    fn handle_respawn(&mut self, source: u64, packet: &RespawnPacket) {
        self.handler
            .handle_respawn(self.level.as_mut(), source, packet);
    }

    /// 源 `handle(AnimatePacket*)`（:755-782）。
    fn handle_animate(&mut self, _source: u64, packet: &AnimatePacket) {
        self.handler
            .handle_animate(self.level.as_mut(), packet, self.local_player_entity_id);
    }

    /// 源 `handle(PlayerEquipmentPacket*)`（:653-688）。
    fn handle_player_equipment(&mut self, _source: u64, packet: &PlayerEquipmentPacket) {
        self.handler.handle_player_equipment(
            self.level.as_mut(),
            self.local_player_entity_id,
            packet,
        );
    }

    /// 源 `handle(PlayerArmorEquipmentPacket*)`（:690-706）。
    fn handle_player_armor_equipment(&mut self, _source: u64, packet: &PlayerArmorEquipmentPacket) {
        self.handler.handle_player_armor_equipment(
            self.level.as_mut(),
            self.local_player_entity_id,
            packet,
        );
    }

    /// 源 `handle(AddMobPacket*)`（:238-262）。
    fn handle_add_mob(&mut self, _source: u64, packet: &AddMobPacket) {
        self.handler
            .handle_add_mob(self.level.as_mut(), packet, &mut self.event_random);
    }

    /// 源 `handle(AddPlayerPacket*)`（:264-296）。
    fn handle_add_player(&mut self, _source: u64, packet: &AddPlayerPacket) {
        self.handler.handle_add_player(
            self.level.as_mut(),
            packet,
            self.is_creative,
            &mut self.event_random,
        );
    }

    /// 源 `handle(AddEntityPacket*)`（:188-230）。
    fn handle_add_entity(&mut self, _source: u64, packet: &AddEntityPacket) {
        self.handler
            .handle_add_entity(self.level.as_mut(), packet, &mut self.event_random);
    }

    /// 源 `handle(AddPaintingPacket*)`（:231-237）。
    fn handle_add_painting(&mut self, _source: u64, packet: &AddPaintingPacket) {
        self.handler
            .handle_add_painting(self.level.as_mut(), packet);
    }

    /// 源 `handle(RemovePlayerPacket*)`（:298-319）。
    fn handle_remove_player(&mut self, source: u64, packet: &RemovePlayerPacket) {
        self.handler.handle_remove_player(
            self.level.as_mut(),
            source,
            self.local_player_entity_id,
            packet,
        );
    }

    /// 源 `handle(ExplodePacket*)`（:430-435）。
    fn handle_explode(&mut self, _source: u64, packet: &ExplodePacket) {
        let Some(level) = self.level.as_mut() else {
            return;
        };
        self.handler.handle_explode(Some(level), packet);
        self.mark_block_dirty(packet.x as i32, packet.y as i32, packet.z as i32);
        for tp in &packet.to_blow {
            self.mark_block_dirty(tp.x, tp.y, tp.z);
        }
    }

    /// 源 `handle(TileEventPacket*)`（:447-450）。
    fn handle_tile_event(&mut self, _source: u64, packet: &TileEventPacket) {
        self.handler.handle_tile_event(self.level.as_mut(), packet);
    }

    /// 源 `handle(InteractPacket*)`（:708-723）。
    fn handle_interact(&mut self, _source: u64, packet: &InteractPacket) {
        self.handler
            .handle_interact(self.level.as_mut(), packet, &mut self.event_random);
    }

    /// 源 `handle(UseItemPacket*)`（:784-786，空函数）。
    fn handle_use_item(&mut self, _source: u64, packet: &UseItemPacket) {
        self.handler.handle_use_item(packet);
    }

    /// 源 `handle(ContainerOpenPacket*)`（:820-839）。
    fn handle_container_open(&mut self, _source: u64, packet: &ContainerOpenPacket) {
        // 源：FURNACE → player->openFurnace(te)；CONTAINER → player->openContainer(te)；
        // 随后 `containerMenu->containerId = packet->containerId`。窗口层消费本请求打开容器屏。
        self.pending_container_open = Some(packet.clone());
        self.handler.handle_container_open(
            self.level.as_mut(),
            self.local_player_entity_id,
            packet,
        );
    }

    /// 源 `handle(ContainerClosePacket*)`（:841-846）。
    fn handle_container_close(&mut self, _source: u64, packet: &ContainerClosePacket) {
        self.pending_container_close = true;
        self.handler.handle_container_close(packet);
    }

    /// 源 `handle(ContainerSetContentPacket*)`（:847-861）。
    fn handle_container_set_content(&mut self, _source: u64, packet: &ContainerSetContentPacket) {
        self.handler.handle_container_set_content(
            self.level.as_mut(),
            self.local_player_entity_id,
            packet,
        );
    }

    /// 源 `handle(ContainerSetSlotPacket*)`（:863-874）。
    fn handle_container_set_slot(&mut self, _source: u64, packet: &ContainerSetSlotPacket) {
        self.handler
            .handle_container_set_slot(self.local_player_entity_id, packet);
    }

    /// 源 `handle(ContainerSetDataPacket*)`（:876-883）。
    fn handle_container_set_data(&mut self, _source: u64, packet: &ContainerSetDataPacket) {
        self.handler
            .handle_container_set_data(self.local_player_entity_id, packet);
    }

    /// 源 `handle(SignUpdatePacket*)`（:892-907）。
    fn handle_sign_update(&mut self, _source: u64, packet: &SignUpdatePacket) {
        self.handler.handle_sign_update(self.level.as_mut(), packet);
    }

    /// 源 `handle(RemoveEntityPacket*)`（:321-330）。
    fn handle_remove_entity(&mut self, _source: u64, packet: &RemoveEntityPacket) {
        self.handler
            .handle_remove_entity(self.level.as_mut(), packet);
    }

    /// 源 `handle(AddItemEntityPacket*)`（:332-343）。
    fn handle_add_item_entity(&mut self, _source: u64, packet: &AddItemEntityPacket) {
        self.handler
            .handle_add_item_entity(self.level.as_mut(), packet, &mut self.event_random);
    }

    /// 源 `handle(TakeItemEntityPacket*)`（:345-373）。
    fn handle_take_item_entity(&mut self, _source: u64, packet: &TakeItemEntityPacket) {
        self.handler.handle_take_item_entity(
            self.level.as_mut(),
            self.local_player_entity_id,
            packet,
            &mut self.sink,
        );
    }

    /// 源 `handle(LevelEventPacket*)`（:437-445）。
    fn handle_level_event(&mut self, _source: u64, packet: &LevelEventPacket) {
        self.handler
            .handle_level_event(self.level.as_mut(), self.local_player_entity_id, packet);
    }

    /// 源 `handle(EntityEventPacket*)`（:452-457）。
    fn handle_entity_event(&mut self, _source: u64, packet: &EntityEventPacket) {
        self.handler
            .handle_entity_event(self.level.as_mut(), packet, &mut self.event_random);
    }

    /// 源 `handle(MessagePacket*)`（:171-177）。
    fn handle_message(&mut self, _source: u64, packet: &MessagePacket) {
        self.handler.handle_message(packet);
    }

    /// 源 `handle(ChatPacket*)`（:885-890）。
    fn handle_chat(&mut self, _source: u64, packet: &ChatPacket) {
        self.handler.handle_chat(packet);
    }
}

/// 客户端联机会话：网络栈 + 客户端状态（源 `Minecraft` 的 raknetInstance / netCallback / level / player 子集）。
pub struct MultiplayerSession {
    pub instance: RakNetInstance,
    pub peer: UdpRakPeer,
    pub client: ClientState,
}

impl MultiplayerSession {
    /// 源 `Minecraft::joinMultiplayer`（Minecraft.cpp:1288-1295）→ `RakNetInstance::connect`
    /// （RakNetInstance.cpp:73-99）；返回连接尝试是否已启动。
    pub fn connect(host: &str, port: u16, guid: u64, user_name: &str) -> Option<Self> {
        let mut peer = UdpRakPeer::new(guid);
        let mut instance = RakNetInstance::new();
        if !instance.connect(host, port as i32, &mut peer) {
            return None;
        }
        Some(MultiplayerSession {
            instance,
            peer,
            client: ClientState::new(user_name, guid),
        })
    }

    /// 一帧：源 `Minecraft::update` 的 `raknetInstance->runEvents(netCallback)` + 发包 flush。
    /// Rust `UdpRakPeer` 先用 `update` 泵收件箱（源 `rakPeer->Receive()` 在 `runEvents` 内）。
    pub fn tick(&mut self, now_ms: u64) {
        let MultiplayerSession {
            instance,
            peer,
            client,
        } = self;
        peer.update(now_ms as u32);
        instance.run_events(Some(client as &mut dyn NetEventCallback), peer, now_ms);
        for packet in client.sink.packets.drain(..) {
            instance.send(&packet, peer);
        }
    }

    /// 客户端世界的一个 1/20 秒 tick（源 `Minecraft::tick` 的 `level->tickEntities()` + `level->tick()`，
    /// Minecraft.cpp:563-565；`MultiPlayerLevel::tick` 语义，PORT-NET-118）。
    /// `Minecraft::update` 的 `level->updateLights()`（:469-470）是每帧调用，由窗口 `PlayApp::update` 在 tick 循环后
    /// 以 `while level.update_lights() {}` 执行（PORT-NET-125 帧/刻分离）。
    pub fn tick_level(&mut self) {
        let ClientState {
            level,
            event_random,
            ..
        } = &mut self.client;
        let Some(level) = level.as_mut() else {
            return;
        };
        level.tick_entities(event_random, &mut ClientSideMobLevel);
        level.tick();
    }

    /// 源 `minecraft->raknetInstance->send(packet)`（RakNetInstance.cpp:265-278）：客户端单播给 serverGuid。
    pub fn send_packet(&mut self, packet: Packet) {
        self.instance.send(&packet, &mut self.peer);
    }

    /// 源 `RakNetInstance::disconnect`（RakNetInstance.cpp:101-110）。
    pub fn disconnect(&mut self) {
        self.instance.disconnect(&mut self.peer);
    }

    pub fn is_logged_in(&self) -> bool {
        self.instance.is_logged_in
    }

    pub fn is_active(&self) -> bool {
        self.peer.is_active()
    }

    pub fn server_guid(&self) -> u64 {
        self.instance.server_guid
    }

    pub fn level(&self) -> Option<&Level> {
        self.client.level.as_ref()
    }

    pub fn level_mut(&mut self) -> Option<&mut Level> {
        self.client.level.as_mut()
    }
}
