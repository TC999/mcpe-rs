//! 源 `network/ClientSideNetworkHandler.{h,cpp}`（PORT-NET-009）—— 区块请求状态机与
//! `ChunkDataPacket` / `UpdateBlockPacket` 应用（部分移植）。
//!
//! 本卡只移植不依赖 `Minecraft` / `MultiPlayerLevel` / 实体工厂的部分：
//! - `clearChunksLoaded` / `isChunkLoaded` / `areAllChunksLoaded` / `requestNextChunk` /
//!   `arrangeRequestChunkOrder`（含 `_ChunkSorter`）；
//! - `onConnect`（记录 serverGuid、清表、发 LoginPacket）；
//! - `levelGenerated`（发 ReadyPacket(READY_CLIENTGENERATION)、排顺序、请求首个区块）；
//! - `handle(UpdateBlockPacket*)`（已加载区块直接 setTileAndData，否则缓冲）；
//! - `handle(ChunkDataPacket*)`（解码 updateMap 位图、写方块/元数据、chunksLoaded 更新、
//!   全部加载后发 ReadyPacket(READY_REQUESTEDCHUNKS) 并回放缓冲的方块更新，否则请求下一块）。
//!
//! 其余包处理（实体/容器/聊天/脚本等）依赖尚待移植的客户端 `Minecraft` 状态，留到后续卡。

use crate::net_event_callback::{handle_respawn_common, NetEventCallback};
use crate::packet::*;
use mc_core::consts::NETWORK_PROTOCOL_VERSION;
use mc_core::random::Random;
use mc_world::data_layer::{CHUNK_COLUMNS, CHUNK_WIDTH, LEVEL_HEIGHT};
use mc_world::entity::mob::kinds::{self, mob_types};
use mc_world::entity::mob::player::{Difficulty, Player};
use mc_world::entity::mob::ClientSideMobLevel;
use mc_world::game_mode::GameMode;
use mc_world::item_instance::ItemInstance;
use mc_world::level::Level;
use mc_world::storage::entities_dat::StoredTileEntity;
use mc_world::tile_table::transform_to_valid_block_id;

/// 源 `CHUNK_CACHE_WIDTH`（LevelConstants.h:6）= 16。
pub const CHUNK_CACHE_WIDTH: i32 = 16;
/// 源 `NumRequestChunks = CHUNK_CACHE_WIDTH * CHUNK_CACHE_WIDTH`（ClientSideNetworkHandler.h:100）。
pub const NUM_REQUEST_CHUNKS: i32 = CHUNK_CACHE_WIDTH * CHUNK_CACHE_WIDTH;
/// 源 `LevelEvent::ALL_PLAYERS_SLEEPING`（LevelEvent.h:24）。
pub const ALL_PLAYERS_SLEEPING: i32 = 9800;

/// 源 `IRakNetInstance::send(Packet&)` 的最小等价（本卡只需发包）。
pub trait PacketSink {
    fn send(&mut self, packet: Packet);
}

/// 把 `ClientSideNetworkHandler` 接到 `NetEventCallback` 回调面的最小适配器（PORT-NET-053）。
///
/// 源 `ClientSideNetworkHandler` 直接继承 `NetEventCallback`，并在 `onConnect` / `onUnableToConnect` /
/// `onDisconnect` 中通过全局 `minecraft->user->name` / `raknetInstance->send` 访问对象；Rust 版以参数
/// 注入（`user_name` / `PacketSink`），因此提供本适配器，可直接传给
/// `RakNetInstance::run_events(Some(&mut cb), peer, now)`：
/// - `on_connect(host_guid)` → `ClientSideNetworkHandler::on_connect(host_guid, user_name, sink)`
///   （源 :82-90：记录 serverGuid、clearChunksLoaded、发送 LoginPacket）；
/// - `on_unable_to_connect()` → 置 `unable_to_connect`（源 :92-95 仅日志）；
/// - `on_disconnect(guid)` → 置 `disconnected`，并调 `ClientSideNetworkHandler::on_disconnect(level, local_player_entity_id)`
///   （源 :97-114；`level`/本地玩家以字段注入，PORT-NET-058）。
pub struct ClientNetworkCallback<'a> {
    pub handler: &'a mut ClientSideNetworkHandler,
    pub sink: &'a mut dyn PacketSink,
    pub user_name: String,
    pub unable_to_connect: bool,
    pub disconnected: bool,
    /// 源 `level`（on_disconnect 清理用；`None` = NULL）。
    pub level: Option<&'a mut Level>,
    /// 源 `minecraft->player` 的实体 ID（`None` = NULL，源 onDisconnect 会移除所有玩家）。
    pub local_player_entity_id: Option<i32>,
    /// 客户端实体事件处理随机源（源 `Mth::random()` 注入，PORT-NET-070）。
    pub event_random: Random,
    /// 源 `minecraft->isCreativeMode()`（AddPlayer 的 RemotePlayer 构造与 initAbilities，PORT-NET-082）。
    pub is_creative: bool,
    /// 源 `rakPeer->GetMyGUID()`（StartGame 的 player->owner，PORT-NET-083）。
    pub my_guid: u64,
}

impl<'a> ClientNetworkCallback<'a> {
    pub fn new(
        handler: &'a mut ClientSideNetworkHandler,
        sink: &'a mut dyn PacketSink,
        user_name: impl Into<String>,
    ) -> Self {
        ClientNetworkCallback {
            handler,
            sink,
            user_name: user_name.into(),
            unable_to_connect: false,
            disconnected: false,
            level: None,
            local_player_entity_id: None,
            event_random: Random::new(0),
            is_creative: false,
            my_guid: 0,
        }
    }
}

impl NetEventCallback for ClientNetworkCallback<'_> {
    fn on_connect(&mut self, host_guid: u64) {
        self.handler
            .on_connect(host_guid, &self.user_name, &mut *self.sink);
    }

    fn on_unable_to_connect(&mut self) {
        self.unable_to_connect = true;
    }

    fn on_disconnect(&mut self, _guid: u64) {
        self.disconnected = true;
        let level = self.level.as_deref_mut();
        self.handler
            .on_disconnect(level, self.local_player_entity_id);
    }

    /// 源 `ClientSideNetworkHandler::handle(LoginStatusPacket*)`（:116-134）：
    /// Success → `raknetInstance->setIsLoggedIn(true)`（由 `RakNetInstance::run_events` 置位，差异登记）；
    /// ClientOld/ServerOld → 记录断开屏幕文本（UI 未移植，差异登记）。
    fn handle_login_status(&mut self, _source: u64, packet: &LoginStatusPacket) {
        self.handler.handle_login_status(packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(SetTimePacket*)`（:179-186）。
    fn handle_set_time(&mut self, _source: u64, packet: &SetTimePacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_set_time(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(HurtArmorPacket*)`（:804-810）。
    fn handle_hurt_armor(&mut self, _source: u64, packet: &HurtArmorPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_hurt_armor(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(SetHealthPacket*)`（:788-794）。
    fn handle_set_health(&mut self, _source: u64, packet: &SetHealthPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_set_health(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(SetSpawnPositionPacket*)`（:796-802）。
    fn handle_set_spawn_position(&mut self, _source: u64, packet: &SetSpawnPositionPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_set_spawn_position(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(AdventureSettingsPacket*)`（:909-915）。
    fn handle_adventure_settings(&mut self, _source: u64, packet: &AdventureSettingsPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_adventure_settings(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(MessagePacket*)`（:171-177）。
    fn handle_message(&mut self, _source: u64, packet: &MessagePacket) {
        self.handler.handle_message(packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(ChatPacket*)`（:885-890）。
    fn handle_chat(&mut self, _source: u64, packet: &ChatPacket) {
        self.handler.handle_chat(packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(SetEntityDataPacket*)`（:725-738）。
    fn handle_set_entity_data(&mut self, _source: u64, packet: &SetEntityDataPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_set_entity_data(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(SetEntityMotionPacket*)`（:740-753）。
    fn handle_set_entity_motion(&mut self, _source: u64, packet: &SetEntityMotionPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_set_entity_motion(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(MovePlayerPacket*)`（:375-386）。
    fn handle_move_player(&mut self, _source: u64, packet: &MovePlayerPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_move_player(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(MoveEntityPacket*)`（:388-401）。
    fn handle_move_entity(&mut self, _source: u64, packet: &MoveEntityPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_move_entity(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(RespawnPacket*)`（:812-818）。
    fn handle_respawn(&mut self, source: u64, packet: &RespawnPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_respawn(level, source, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(AnimatePacket*)`（:755-782）。
    fn handle_animate(&mut self, _source: u64, packet: &AnimatePacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_animate(level, packet, self.local_player_entity_id);
    }

    /// 源 `ClientSideNetworkHandler::handle(StartGamePacket*)`（:137-169）。
    fn handle_start_game(&mut self, _source: u64, packet: &StartGamePacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_start_game(level, packet, self.my_guid, &mut self.event_random);
    }

    /// 源 `ClientSideNetworkHandler::handle(AddEntityPacket*)`（:188-230）。
    fn handle_add_entity(&mut self, _source: u64, packet: &AddEntityPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_add_entity(level, packet, &mut self.event_random);
    }

    /// 源 `ClientSideNetworkHandler::handle(AddPaintingPacket*)`（:231-237）。
    fn handle_add_painting(&mut self, _source: u64, packet: &AddPaintingPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_add_painting(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(RemovePlayerPacket*)`（:298-319）。
    fn handle_remove_player(&mut self, source: u64, packet: &RemovePlayerPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_remove_player(level, source, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(ExplodePacket*)`（:430-435）。
    fn handle_explode(&mut self, _source: u64, packet: &ExplodePacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_explode(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(TileEventPacket*)`（:447-450）。
    fn handle_tile_event(&mut self, _source: u64, packet: &TileEventPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_tile_event(level, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(InteractPacket*)`（:708-723）。
    fn handle_interact(&mut self, _source: u64, packet: &InteractPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_interact(level, packet, &mut self.event_random);
    }

    /// 源 `ClientSideNetworkHandler::handle(UseItemPacket*)`（:784-786，空函数）。
    fn handle_use_item(&mut self, _source: u64, packet: &UseItemPacket) {
        self.handler.handle_use_item(packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(ContainerOpenPacket*)`（:820-839）。
    fn handle_container_open(&mut self, _source: u64, packet: &ContainerOpenPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_container_open(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(ContainerClosePacket*)`（:841-846）。
    fn handle_container_close(&mut self, _source: u64, packet: &ContainerClosePacket) {
        self.handler.handle_container_close(packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(ContainerSetContentPacket*)`（:847-861）。
    fn handle_container_set_content(&mut self, _source: u64, packet: &ContainerSetContentPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_container_set_content(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(ContainerSetSlotPacket*)`（:863-874）。
    fn handle_container_set_slot(&mut self, _source: u64, packet: &ContainerSetSlotPacket) {
        self.handler
            .handle_container_set_slot(self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(ContainerSetDataPacket*)`（:876-883）。
    fn handle_container_set_data(&mut self, _source: u64, packet: &ContainerSetDataPacket) {
        self.handler
            .handle_container_set_data(self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(SignUpdatePacket*)`（:892-907）。
    fn handle_sign_update(&mut self, _source: u64, packet: &SignUpdatePacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_sign_update(level, packet);
    }
    /// 源 `ClientSideNetworkHandler::handle(AddMobPacket*)`（:238-262）。
    fn handle_add_mob(&mut self, _source: u64, packet: &AddMobPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_add_mob(level, packet, &mut self.event_random);
    }

    /// 源 `ClientSideNetworkHandler::handle(AddPlayerPacket*)`（:264-296）。
    fn handle_add_player(&mut self, _source: u64, packet: &AddPlayerPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_add_player(level, packet, self.is_creative, &mut self.event_random);
    }
    /// 源 `ClientSideNetworkHandler::handle(PlayerEquipmentPacket*)`（:653-688）。
    fn handle_player_equipment(&mut self, _source: u64, packet: &PlayerEquipmentPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_player_equipment(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(PlayerArmorEquipmentPacket*)`（:690-706）。
    fn handle_player_armor_equipment(&mut self, _source: u64, packet: &PlayerArmorEquipmentPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_player_armor_equipment(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(RemoveEntityPacket*)`（:321-330）。
    fn handle_remove_entity(&mut self, _source: u64, packet: &RemoveEntityPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_remove_entity(level, packet);
    }
    /// 源 `ClientSideNetworkHandler::handle(AddItemEntityPacket*)`（:332-343）。
    fn handle_add_item_entity(&mut self, _source: u64, packet: &AddItemEntityPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_add_item_entity(level, packet, &mut self.event_random);
    }

    /// 源 `ClientSideNetworkHandler::handle(TakeItemEntityPacket*)`（:345-373）。
    fn handle_take_item_entity(&mut self, _source: u64, packet: &TakeItemEntityPacket) {
        let level = self.level.as_deref_mut();
        self.handler.handle_take_item_entity(
            level,
            self.local_player_entity_id,
            packet,
            &mut *self.sink,
        );
    }

    /// 源 `ClientSideNetworkHandler::handle(LevelEventPacket*)`（:437-445）。
    fn handle_level_event(&mut self, _source: u64, packet: &LevelEventPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_level_event(level, self.local_player_entity_id, packet);
    }

    /// 源 `ClientSideNetworkHandler::handle(EntityEventPacket*)`（:452-457）。
    fn handle_entity_event(&mut self, _source: u64, packet: &EntityEventPacket) {
        let level = self.level.as_deref_mut();
        self.handler
            .handle_entity_event(level, packet, &mut self.event_random);
    }
}

/// 源 `IntPair`（ClientSideNetworkHandler.h:27-30）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IntPair {
    pub x: i32,
    pub y: i32,
}

/// 源 `SBufferedBlockUpdate`（ClientSideNetworkHandler.h:15-22）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BufferedBlockUpdate {
    pub x: i32,
    pub z: i32,
    pub y: u8,
    pub block_id: u8,
    pub block_data: u8,
    pub set_data: bool,
}

/// 源 `ClientSideNetworkHandler`（ClientSideNetworkHandler.h:32-108）的区块请求侧子集。
#[derive(Debug, Clone)]
pub struct ClientSideNetworkHandler {
    /// 源 `RakNet::RakNetGUID serverGuid`。
    pub server_guid: u64,
    /// 源 `bufferedBlockUpdates`。
    pub buffered_block_updates: Vec<BufferedBlockUpdate>,
    /// 源 `requestNextChunkPosition`。
    pub request_next_chunk_position: i32,
    /// 源 `requestNextChunkIndex`。
    pub request_next_chunk_index: i32,
    /// 源 `requestNextChunkIndexList[NumRequestChunks]`。
    request_next_chunk_index_list: Vec<IntPair>,
    /// 源 `chunksLoaded[NumRequestChunks]`。
    chunks_loaded: Vec<bool>,
    /// 源 `minecraft->setScreen(new DisconnectionScreen(text))`（:122-133）的文本侧记录：
    /// 仅 LoginStatus 失败时写入；UI 未移植（差异登记）。
    pub disconnection_message: Option<String>,
    /// 源 `Gui::guiMessages`（Gui.cpp:234-254）：新消息在索引 0，最多 30 条。
    /// MessagePacket（`gui.addMessage`）与 ChatPacket（`gui.displayClientMessage` → `"Client message: "` 前缀）共用。
    pub messages: Vec<String>,
}

impl Default for ClientSideNetworkHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientSideNetworkHandler {
    /// 创建处理器。源构造未初始化两张表（直到 `clearChunksLoaded` 才填）；
    /// Rust 直接按 `clearChunksLoaded` 初始化（差异登记：安全确定）。
    pub fn new() -> Self {
        let mut h = ClientSideNetworkHandler {
            server_guid: 0,
            buffered_block_updates: Vec::new(),
            request_next_chunk_position: 0,
            request_next_chunk_index: 0,
            request_next_chunk_index_list: Vec::new(),
            chunks_loaded: Vec::new(),
            disconnection_message: None,
            messages: Vec::new(),
        };
        h.clear_chunks_loaded();
        h
    }

    /// 源 `clearChunksLoaded()`（ClientSideNetworkHandler.cpp:917-924）：
    /// `indexList[i] = {i/CHUNK_WIDTH, i%CHUNK_WIDTH}`、`chunksLoaded[i] = false`。
    pub fn clear_chunks_loaded(&mut self) {
        self.request_next_chunk_index_list.clear();
        self.chunks_loaded.clear();
        for i in 0..NUM_REQUEST_CHUNKS {
            self.request_next_chunk_index_list.push(IntPair {
                x: i / CHUNK_WIDTH,
                y: i % CHUNK_WIDTH,
            });
            self.chunks_loaded.push(false);
        }
    }

    /// 源 `isChunkLoaded(int x, int z)`（:72-80）：越界 LOGE 并**返回 true**。
    pub fn is_chunk_loaded(&self, x: i32, z: i32) -> bool {
        if !(0..CHUNK_CACHE_WIDTH).contains(&x) || !(0..CHUNK_CACHE_WIDTH).contains(&z) {
            return true;
        }
        self.chunks_loaded[(x * CHUNK_CACHE_WIDTH + z) as usize]
    }

    /// 源 `areAllChunksLoaded()`（:67-70）：`requestNextChunkPosition >= 256`。
    pub fn are_all_chunks_loaded(&self) -> bool {
        self.request_next_chunk_position >= CHUNK_CACHE_WIDTH * CHUNK_CACHE_WIDTH
    }

    /// 源 `requestNextChunk()`（:51-65）：发 `RequestChunkPacket(chunk.x, chunk.y)`；
    /// 位置/下标各 +1。
    pub fn request_next_chunk(&mut self, sink: &mut dyn PacketSink) {
        if self.request_next_chunk_index < NUM_REQUEST_CHUNKS {
            let chunk = self.request_next_chunk_index_list[self.request_next_chunk_index as usize];
            sink.send(Packet::RequestChunk(RequestChunkPacket {
                x: chunk.x,
                z: chunk.y,
            }));
            self.request_next_chunk_index += 1;
            self.request_next_chunk_position += 1;
        }
    }

    /// 源 `arrangeRequestChunkOrder()`（:625-641）：`clearChunksLoaded` 后，
    /// 以玩家所在区块（无玩家时世界中心 `CHUNK_CACHE_WIDTH/2`）为原点按距离平方排序。
    ///
    /// `player_pos` 对应源 `minecraft? minecraft->player : NULL`（`Some((x, z))` 为玩家位置）。
    pub fn arrange_request_chunk_order(&mut self, player_pos: Option<(f32, f32)>) {
        self.clear_chunks_loaded();
        let mut cx = CHUNK_CACHE_WIDTH / 2;
        let mut cz = CHUNK_CACHE_WIDTH / 2;
        if let Some((px, pz)) = player_pos {
            cx = (px / CHUNK_WIDTH as f32).floor() as i32;
            cz = (pz / CHUNK_WIDTH as f32).floor() as i32;
        }
        // 源 std::sort 不稳定；Rust 稳定排序（同距离平局的顺序可能与 MSVC std::sort 不同，
        // 差异登记）。
        self.request_next_chunk_index_list.sort_by_key(|p| {
            let dx = p.x - cx;
            let dy = p.y - cz;
            dx * dx + dy * dy
        });
    }

    /// 源 `onConnect(hostGuid)`（:82-92）：记录 `serverGuid`、`clearChunksLoaded()`、
    /// 发送 `LoginPacket(user->name, SharedConstants::NetworkProtocolVersion)`。
    pub fn on_connect(&mut self, host_guid: u64, user_name: &str, sink: &mut dyn PacketSink) {
        self.server_guid = host_guid;
        self.clear_chunks_loaded();
        sink.send(Packet::Login(LoginPacket {
            client_name: user_name.to_string(),
            client_network_version: NETWORK_PROTOCOL_VERSION,
            client_network_lowest_supported_version: NETWORK_PROTOCOL_VERSION,
        }));
    }

    /// 源 `levelGenerated(Level*)`（:643-651）：发送 `ReadyPacket(READY_CLIENTGENERATION)`、
    /// `arrangeRequestChunkOrder()`、`requestNextChunk()`。
    pub fn level_generated(&mut self, player_pos: Option<(f32, f32)>, sink: &mut dyn PacketSink) {
        sink.send(Packet::Ready(ReadyPacket {
            type_: ready::CLIENTGENERATION,
        }));
        self.arrange_request_chunk_order(player_pos);
        self.request_next_chunk(sink);
    }

    /// 源 `handle(LoginStatusPacket*)`（ClientSideNetworkHandler.cpp:116-134）。
    ///
    /// `Success` → `raknetInstance->setIsLoggedIn(true)`（本函数返回 true；实际置位由
    /// `RakNetInstance::run_events` 在派发后完成）；`Failed_ClientOld` / `Failed_ServerOld` →
    /// 记录断开屏幕文本；其它状态无动作。
    pub fn handle_login_status(&mut self, packet: &LoginStatusPacket) -> bool {
        if packet.status == login_status::SUCCESS {
            return true;
        }
        if packet.status == login_status::FAILED_CLIENT_OLD {
            self.disconnection_message = Some("Could not connect: Outdated client!".to_string());
        }
        if packet.status == login_status::FAILED_SERVER_OLD {
            self.disconnection_message = Some("Could not connect: Outdated server!".to_string());
        }
        false
    }

    /// 源 `onDisconnect(const RakNetGUID& guid)`（ClientSideNetworkHandler.cpp:97-114）：
    /// 若 level 存在 → `level->isClientSide = false`；逆序遍历 `level->players`，
    /// `p != minecraft->player`（以 `local_player_entity_id` 表达；`None` = NULL）→
    /// `reallyRemoveIfPlayer = true; level->removeEntity(p)`。
    ///
    /// 差异：GUI `addMessage("Disconnected from server")` 未移植；源 chunk 实体段移除在下一
    /// `tickEntities`（Level.cpp:1367-1377），Rust Level 无该清理分支，本函数内即时移除（同 PORT-NET-057）。
    pub fn on_disconnect(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
    ) {
        let Some(level) = level else {
            return;
        };
        // 源 :102 `level->isClientSide = false;`
        level.is_client_side = false;
        // 源 :103-109 逆序遍历 players，p != minecraft->player → reallyRemoveIfPlayer + removeEntity
        for i in (0..level.entities.len()).rev() {
            let entity = &mut level.entities[i].mob.entity;
            if Some(entity.entity_id) == local_player_entity_id {
                continue;
            }
            let entity_id = entity.entity_id;
            let (x, y, z) = (entity.x, entity.y, entity.z);
            entity.really_remove_if_player = true;
            entity.removed = true;
            // 源 Level::removeEntity（Level.cpp:1067-1072）：reallyRemoveIfPlayer → Util::remove(players, p)。
            level.entities.remove(i);
            // chunk 实体段（源下一 tickEntities；Rust 即时移除，差异登记）。
            let chunk_key = ((x as i32) >> 4, (z as i32) >> 4);
            if let Some(chunk) = level.chunks.get_mut(&chunk_key) {
                let yc = chunk.entities.y_block(y);
                chunk.entities.remove_entity(entity_id, yc);
            }
        }
    }

    /// 在 `level.entities` 中按实体 ID 查找本机玩家（等价源 `minecraft->player` 指针）。
    fn local_player_mut(
        level: &mut Level,
        local_player_entity_id: Option<i32>,
    ) -> Option<&mut Player> {
        let id = local_player_entity_id?;
        level
            .entities
            .iter_mut()
            .find(|p| p.mob.entity.entity_id == id)
    }

    /// 源 `handle(SetTimePacket*)`（ClientSideNetworkHandler.cpp:179-186）：
    /// `if (!level) return; level->setTime(packet->time);`（LevelData::setTime 直赋）。
    pub fn handle_set_time(&mut self, level: Option<&mut Level>, packet: &SetTimePacket) {
        let Some(level) = level else {
            return;
        };
        level.time = packet.time as i64;
    }

    /// 源 `handle(HurtArmorPacket*)`（:804-810）：`if (!level || !minecraft->player) return;`
    /// `minecraft->player->hurtArmor(packet->dmg);`
    pub fn handle_hurt_armor(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &HurtArmorPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(player) = Self::local_player_mut(level, local_player_entity_id) else {
            return;
        };
        player.hurt_armor(packet.dmg as i32);
    }

    /// 源 `handle(SetHealthPacket*)`（:788-794）：`if (!level || !minecraft->player) return;`
    /// `minecraft->player->hurtTo(packet->health);`
    pub fn handle_set_health(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &SetHealthPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(player) = Self::local_player_mut(level, local_player_entity_id) else {
            return;
        };
        player.hurt_to(packet.health);
    }

    /// 源 `handle(SetSpawnPositionPacket*)`（ClientSideNetworkHandler.cpp:796-802）：
    /// `if (!level || !minecraft || !minecraft->player) return;`
    /// `if (!level->inRange(packet->x, packet->y, packet->z)) return;`
    /// `minecraft->player->setRespawnPosition(Pos(x, y, z));`
    /// `level->getLevelData()->setSpawn(x, y, z);`
    pub fn handle_set_spawn_position(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &SetSpawnPositionPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(local_id) = local_player_entity_id else {
            return;
        };
        // 源 `packet->y` 为 `unsigned char`（SetSpawnPositionPacket.h:11）。
        let y = packet.y as i32;
        if !level.in_range(packet.x, y, packet.z) {
            return;
        }
        let Some(player) = Self::local_player_mut(level, Some(local_id)) else {
            return;
        };
        player.set_respawn_position((packet.x, y, packet.z));
        level.set_spawn_pos(packet.x, y, packet.z);
    }

    /// 源 `handle(AdventureSettingsPacket*)`（ClientSideNetworkHandler.cpp:909-915）：
    /// `if (!level) return; packet->fillIn(level->adventureSettings);`
    pub fn handle_adventure_settings(
        &mut self,
        level: Option<&mut Level>,
        packet: &AdventureSettingsPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        packet.fill_in(&mut level.adventure_settings);
    }

    /// 源 `handle(SetEntityDataPacket*)`（ClientSideNetworkHandler.cpp:725-738）：
    /// `if (!level) return;` → `e = level->getEntity(packet->id)` →
    /// `if (SynchedEntityData* data = e->getEntityData()) data->assignValues(packet->getUnpackedData())`。
    pub fn handle_set_entity_data(
        &mut self,
        level: Option<&mut Level>,
        packet: &SetEntityDataPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(data) = level.get_entity_data_mut(packet.id) else {
            return;
        };
        data.assign_values(&packet.packed_items);
    }

    /// 源 `handle(SetEntityMotionPacket*)`（ClientSideNetworkHandler.cpp:740-753）：
    /// `if (!level) return;` → `if (Entity* e = level->getEntity(packet->id)) e->lerpMotion(xd, yd, zd);`
    pub fn handle_set_entity_motion(
        &mut self,
        level: Option<&mut Level>,
        packet: &SetEntityMotionPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(entity) = level.get_entity_mut(packet.id) else {
            return;
        };
        // 源 Entity.cpp:775-780：xd/yd/zd 直接赋值
        entity.lerp_motion(packet.xd, packet.yd, packet.zd);
    }

    /// 源 `handle(MovePlayerPacket*)`（ClientSideNetworkHandler.cpp:375-386）：
    /// `if (!level) return; Entity* e = level->getEntity(packet->entityId);
    /// if (e) e->lerpTo(x, y, z, yRot, xRot, 3);`
    ///
    /// 差异：源 `lerpTo` 的 steps 参数实现中未使用（PORT-NET-064 已登记）。
    pub fn handle_move_player(&mut self, level: Option<&mut Level>, packet: &MovePlayerPacket) {
        let Some(level) = level else {
            return;
        };
        let Some(entity) = level.get_entity_mut(packet.entity_id) else {
            return;
        };
        entity.lerp_to(packet.x, packet.y, packet.z, packet.y_rot, packet.x_rot);
    }

    /// 源 `handle(MoveEntityPacket*)`（ClientSideNetworkHandler.cpp:388-401）：
    /// `if (!level) return; Entity* e = level->getEntity(packet->entityId); if (e) {
    /// xRot = hasRot ? packet->xRot : e->xRot; yRot = hasRot ? packet->yRot : e->yRot;
    /// e->lerpTo(x, y, z, yRot, xRot, 3); }`
    ///
    /// 差异：源 `lerpTo` 的 steps 参数未使用（PORT-NET-064）；`MoveEntityPacket_PosRot` 经
    /// registry 转为基类 `MoveEntityPacket`（has_rot=true）后进入本方法（PORT-NET-007 已接线）。
    pub fn handle_move_entity(&mut self, level: Option<&mut Level>, packet: &MoveEntityPacket) {
        let Some(level) = level else {
            return;
        };
        let Some(entity) = level.get_entity_mut(packet.entity_id) else {
            return;
        };
        let x_rot = if packet.has_rot {
            packet.x_rot
        } else {
            entity.x_rot
        };
        let y_rot = if packet.has_rot {
            packet.y_rot
        } else {
            entity.y_rot
        };
        entity.lerp_to(packet.x, packet.y, packet.z, y_rot, x_rot);
    }

    /// 源 `handle(RespawnPacket*)`（ClientSideNetworkHandler.cpp:812-818）：
    /// `if (level) { NetEventCallback::handle(level, source, packet); }`（客户端不转发）。
    ///
    /// 与 `net_event_callback::handle_respawn_common` 共享：按 `packet->entityId` 找玩家 →
    /// `moveTo(x, y, z, p->yRot, p->xRot); reset(); resetPos(true);`。
    /// 差异：统一 entityIdLookup → players 表查找（PORT-NET-053 既有）。
    pub fn handle_respawn(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        packet: &RespawnPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        handle_respawn_common(level, source, packet);
    }

    /// 源 `handle(AnimatePacket*)`（ClientSideNetworkHandler.cpp:755-782）：
    /// `if (!level) return;` → `if (minecraft->player->entityId == packet->entityId) { if (action == Swing) return; }`
    /// → `Entity* entity = level->getEntity(packet->entityId); if (!entity || !entity->isPlayer()) return;`
    /// → switch：`Swing` → `player->swing()`；`WAKE_UP` → `player->stopSleepInBed(false, false, false)`；
    /// else → LOGW（无行为）。
    ///
    /// 差异登记：
    /// - 源 `minecraft->player` 直接解引用（NULL 为 UB）；Rust 以 `local_player_entity_id: Option<i32>`
    ///   注入，缺失时跳过自身玩家过滤；
    /// - `getEntity && isPlayer`：Rust 只在 `level.entities`（players）查找（未命中/非玩家 → return）；
    /// - default 分支 LOGW 为日志（非可观测行为）→ 无动作；
    /// - `stopSleepInBed(false,false,false)`：`updateLevelList=false`，Rust 未建模 sleeping list（见
    ///   `Player::stop_sleep_in_bed` 差异）。
    pub fn handle_animate(
        &mut self,
        level: Option<&mut Level>,
        packet: &AnimatePacket,
        local_player_entity_id: Option<i32>,
    ) {
        let Some(level) = level else {
            return;
        };
        // 源 :761-763 自身玩家 + Swing → return（WAKE_UP 不在此过滤）
        if local_player_entity_id == Some(packet.entity_id) && packet.action == AnimatePacket::SWING
        {
            return;
        }
        let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        match packet.action {
            // 源 :772-774 `case Swing: player->swing();`
            AnimatePacket::SWING => level.entities[idx].mob.swing(),
            // 源 :775-777 `case WAKE_UP: player->stopSleepInBed(false, false, false);`
            AnimatePacket::WAKE_UP => {
                let mut player = level.entities[idx].clone();
                player.stop_sleep_in_bed(level, false, false, false);
                level.entities[idx] = player;
            }
            // 源 default: LOGW("Unknown Animate action: %d\n", ...) → 无行为。
            _ => {}
        }
    }

    /// 源 `handle(PlayerEquipmentPacket*)`（ClientSideNetworkHandler.cpp:653-688）：
    /// `if (!level) return; Entity* e = level->getEntity(packet->entityId); if (!e || !e->isPlayer()) return;
    ///  Player* player = (Player*)e; if (player->owner == rakPeer->GetMyGUID()) { printf; return; }
    ///  int slot = Inventory::MAX_SELECTION_SIZE(9); if (packet->itemId == 0) player->inventory->clearSlot(slot);
    ///  else { ItemInstance newItem(packet->itemId, 63, packet->itemAuxValue); player->inventory->replaceSlot(slot, &newItem); }
    ///  player->inventory->moveToSelectedSlot(slot, true);`
    ///
    /// 差异：源 `player->owner == rakPeer->GetMyGUID()`（本机玩家）→ Rust 以
    /// `Some(packet.entity_id) == local_player_entity_id`（本机玩家实体 id）表达；`getEntity && isPlayer`
    /// 统一表 → 仅 players 表；printf 日志不建模。
    pub fn handle_player_equipment(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &PlayerEquipmentPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        if Some(packet.entity_id) == local_player_entity_id {
            return;
        }
        let player = &mut level.entities[idx];
        // 源 `int slot = Inventory::MAX_SELECTION_SIZE;`（9）
        let slot = mc_world::inventory::MAX_SELECTION_SIZE as i32;
        if packet.item_id == 0 {
            player.inventory.base.clear_slot(slot);
        } else {
            let new_item =
                ItemInstance::new(packet.item_id as i32, 63, packet.item_aux_value as i32);
            player.inventory.base.replace_slot(slot, Some(new_item));
        }
        player.inventory.move_to_selected_slot(slot, true);
    }

    /// 源 `handle(PlayerArmorEquipmentPacket*)`（ClientSideNetworkHandler.cpp:690-706）：
    /// `if (!level) return; Entity* e = level->getEntity(packet->entityId); if (!e || !e->isPlayer()) return;
    ///  Player* player = (Player*)e; if (player->owner == rakPeer->GetMyGUID()) { printf; return; }
    ///  packet->fillIn(player);`
    ///
    /// 差异同 PlayerEquipment：本机玩家以 `local_player_entity_id` 表达；仅 players 表。
    pub fn handle_player_armor_equipment(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &PlayerArmorEquipmentPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        else {
            return;
        };
        if Some(packet.entity_id) == local_player_entity_id {
            return;
        }
        packet.fill_in(&mut level.entities[idx]);
    }

    /// 源 `handle(AddMobPacket*)`（ClientSideNetworkHandler.cpp:238-262）：
    /// `if (!level) { LOGW; return; } if (!packet->type) { LOGE; return; }
    ///  Mob* mob = MobFactory::CreateMob(packet->type, level); if (!mob) { LOGE unknown; return; }
    ///  mob->entityId = packet->entityId; mob->moveTo(packet->x, packet->y, packet->z, packet->yRot, packet->xRot);
    ///  mob->getEntityData()->assignValues(&packet->unpack); level->addEntity(mob);`
    ///
    /// 映射/差异：
    /// - `MobFactory::CreateMob`：Rust 按 `packet.type_` 匹配已移植子类 spawn 函数（zombie/pig/skeleton/
    ///   spider/pig_zombie/cow/chicken/sheep，见 kinds.rs）；type==0 或未知/未移植类型 → return（源对未知 LOGE return）；
    /// - `moveTo` → `mob.entity.move_to`；`getEntityData()->assignValues` → `entity_data.assign_values`
    ///   （Rust Mob 仅 define DATA_SHARED_FLAGS_ID/DATA_AIR_SUPPLY_ID；未 define 的 id 经 set 忽略——差异）；
    /// - `level->addEntity(mob)` → `level.add_mob(mob)`（chunk 实体段未登记，差异同 PORT-NET-081）；
    /// - 日志 LOGI/LOGW/LOGE 不建模；spawn 的 Mob 构造随机经 `random` 注入（源 Mth::random）。
    pub fn handle_add_mob(
        &mut self,
        level: Option<&mut Level>,
        packet: &AddMobPacket,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        if packet.type_ == 0 {
            return;
        }
        let mut mob = match packet.type_ {
            mob_types::ZOMBIE => kinds::spawn_zombie(&level.counter, random),
            mob_types::PIG => kinds::spawn_pig(&level.counter, random),
            mob_types::SKELETON => kinds::spawn_skeleton(&level.counter, random),
            mob_types::SPIDER => kinds::spawn_spider(&level.counter, random),
            mob_types::PIG_ZOMBIE => kinds::spawn_pig_zombie(&level.counter, random),
            mob_types::COW => kinds::spawn_cow(&level.counter, random),
            mob_types::CHICKEN => kinds::spawn_chicken(&level.counter, random),
            mob_types::SHEEP => kinds::spawn_sheep(&level.counter, random),
            _ => return,
        };
        mob.entity.entity_id = packet.entity_id;
        mob.entity
            .move_to(packet.x, packet.y, packet.z, packet.y_rot, packet.x_rot);
        mob.entity_data.assign_values(&packet.unpack);
        level.add_mob(mob);
    }

    /// 源 `handle(AddPlayerPacket*)`（ClientSideNetworkHandler.cpp:264-296）：
    /// `if (!level) return; Player* player = new RemotePlayer(level, minecraft->isCreativeMode());
    ///  minecraft->gameMode->initAbilities(player->abilities); player->entityId = packet->entityId;
    ///  level->addEntity(player); player->moveTo(packet->x, packet->y, packet->z, packet->yRot, packet->xRot);
    ///  player->name = packet->name; player->owner = packet->owner;
    ///  player->getEntityData()->assignValues(&packet->unpack); int slot = MAX_SELECTION_SIZE;
    ///  if (packet->carriedItemId == 0) clearSlot(slot);
    ///  else replaceSlot(slot, ItemInstance(carriedItemId, 1, carriedItemAuxValue));
    ///  player->inventory->moveToSelectedSlot(slot, true);
    ///  gui.addMessage(name + " joined the game");`
    ///
    /// 映射/差异：
    /// - `RemotePlayer(level, isCreative)`：Rust `Player::new(&level.counter, random, is_creative,
    ///   level.shared_spawn_pos())`（统一 Player 类型，无 RemotePlayer 子类，沿用既有差异）；随后
    ///   `GameMode::init_abilities`（is_creative 经参数注入）；
    /// - `level->addEntity(player)` → `level.add_player(player)`（chunk 实体段按 spawn 坐标登记，随后 moveTo）；
    /// - `getEntityData()->assignValues` → `entity_data.assign_values`；槽 9（MAX_SELECTION_SIZE）：
    ///   `clear_slot(9)` / `replace_slot(9, ItemInstance(carriedItemId, 1, carriedItemAuxValue))` →
    ///   `move_to_selected_slot(9, true)`；
    /// - `gui.addMessage(name + " joined the game")` → `self.push_gui_message(...)`（Gui 队列，PORT-NET-066）；
    /// - 日志 LOGI 不建模。
    pub fn handle_add_player(
        &mut self,
        level: Option<&mut Level>,
        packet: &AddPlayerPacket,
        is_creative: bool,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let mut player = Player::new(
            &level.counter,
            random,
            is_creative,
            level.shared_spawn_pos(),
        );
        let game_mode = GameMode {
            creative: is_creative,
            immutable_world: false,
        };
        game_mode.init_abilities(&mut player.abilities);
        player.mob.entity.entity_id = packet.entity_id;
        // 源 level->addEntity(player) 先于 moveTo
        level.add_player(player);
        let idx = level.entities.len() - 1;
        level.entities[idx].mob.entity.move_to(
            packet.x,
            packet.y,
            packet.z,
            packet.y_rot,
            packet.x_rot,
        );
        level.entities[idx].name = packet.name.clone();
        level.entities[idx].owner = packet.owner;
        level.entities[idx]
            .mob
            .entity_data
            .assign_values(&packet.unpack);
        let slot = mc_world::inventory::MAX_SELECTION_SIZE as i32;
        let carried_id = packet.carried_item_id as i32;
        if carried_id == 0 {
            level.entities[idx].inventory.base.clear_slot(slot);
        } else {
            level.entities[idx].inventory.base.replace_slot(
                slot,
                Some(ItemInstance::new(
                    carried_id,
                    1,
                    packet.carried_item_aux_value as i32,
                )),
            );
        }
        level.entities[idx]
            .inventory
            .move_to_selected_slot(slot, true);
        self.push_gui_message(format!("{} joined the game", packet.name));
    }
    /// 源 `handle(StartGamePacket*)`（ClientSideNetworkHandler.cpp:137-169）：
    /// `LOGI; [RPI Creative 检查]; levelId=TempLevelId; storageSource->deleteLevel(levelId);
    ///  MultiPlayerLevel* level = new MultiPlayerLevel(selectLevel(levelId,true), "temp",
    ///    LevelSettings(packet->levelSeed, validateGameType(packet->gameType)), SharedConstants::StorageVersion);
    ///  level->isClientSide = true; bool isCreative=(gameType==Creative);
    ///  LocalPlayer* player = new LocalPlayer(minecraft, level, minecraft->user, level->dimension->id, isCreative);
    ///  player->owner = rakPeer->GetMyGUID(); player->entityId = packet->entityId;
    ///  player->moveTo(packet->x, packet->y, packet->z, player->yRot, player->xRot);
    ///  minecraft->setLevel(level, "ClientSideNetworkHandler -> setLevel", player);
    ///  minecraft->setIsCreativeMode(isCreative);`
    ///
    /// 映射/差异登记：
    /// - LevelStorageSource/deleteLevel/selectLevel/MultiPlayerLevel 新建：Rust Level 由调用方注入（headless），
    ///   `level.is_client_side=true`；`LevelSettings(levelSeed, ...)` → `level.seed = packet.level_seed`；
    ///   源以 SharedConstants::StorageVersion 作 generatorVersion → 不覆盖注入 Level 现值；
    /// - LocalPlayer：统一 `Player::new(&level.counter, random, is_creative, level.shared_spawn_pos())`；
    ///   `owner = my_guid`（源 rakPeer->GetMyGUID()，回调注入）；`entityId`；`moveTo(x,y,z, 构造时 yRot/xRot)`；
    /// - `minecraft->setLevel(..., forceInsertPlayer)`：源 forceInsertPlayer 分支 `player->resetPos(false)` 且
    ///   不显式 `level->addEntity`（:281 注释）；Rust 以 `level.add_player` 承载本机玩家（PORT-NET-053 既有模式），
    ///   并调用 `player.reset_pos(level, false)`（源 setLevel 的 resetPos(false)）；
    /// - `minecraft->setIsCreativeMode(isCreative)`：按 isCreative 调 `GameMode::init_abilities`（源该函数对
    ///   player 调 initAbilities）；`_isCreativeMode` 状态未建模（回调 is_creative 由调用方注入）；
    /// - `#ifdef RPI` 的 Creative 检查不适用于当前平台；`setLevel` 的渲染/线程/levelGenerated 属平台层（差异）。
    pub fn handle_start_game(
        &mut self,
        level: Option<&mut Level>,
        packet: &StartGamePacket,
        my_guid: u64,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let is_creative = packet.game_type == mc_world::level_data::GameType::Creative.as_int();
        level.is_client_side = true;
        level.seed = packet.level_seed as i64;
        let mut player = Player::new(
            &level.counter,
            random,
            is_creative,
            level.shared_spawn_pos(),
        );
        let game_mode = GameMode {
            creative: is_creative,
            immutable_world: false,
        };
        game_mode.init_abilities(&mut player.abilities);
        player.owner = my_guid;
        player.mob.entity.entity_id = packet.entity_id;
        let (y_rot, x_rot) = (player.mob.entity.y_rot, player.mob.entity.x_rot);
        player
            .mob
            .entity
            .move_to(packet.x, packet.y, packet.z, y_rot, x_rot);
        // 源 setLevel -> player->resetPos(false)
        player.reset_pos(level, false);
        level.add_player(player);
    }

    /// 源 `handle(AddEntityPacket*)`（ClientSideNetworkHandler.cpp:188-230）：
    /// `if (!level) return; Entity* e = EntityFactory::CreateEntity(packet->type, level); if (!e) return;
    ///  e->entityId = packet->entityId; e->setPos(x,y,z);
    ///  switch (type) { IdFallingTile: tile=data&0xff, data=data>>16; IdArrow: ownerId=...; default: break; }
    ///  if (packet->hasMovementData()) e->lerpMotion(xd,yd,zd); mpcast(level)->putEntity(entityId, e);`
    ///
    /// 映射/差异登记：
    /// - EntityFactory（EntityFactory.cpp:12-24）7 种中 `IdItemEntity(64)` 与 `IdPrimedTnt(65)` 有 Rust 实体模型；
    ///   IdFallingTile(66)/IdArrow(80)/IdSnowball(81)/IdThrownEgg(82)/IdPainting(83) 未移植 → return；
    /// - IdItemEntity：`ItemEntity::new_at`（默认构造子集差异：new_at 带随机 yRot/速度；无 movementData 时按源
    ///   默认构造语义清零速度）→ entity_id/set_pos → hasMovementData → lerp_motion；
    /// - IdPrimedTnt：`PrimedTnt::new_default`（默认构造：life=80 / type 65 / 速度 0）→ entity_id/set_pos →
    ///   hasMovementData → lerp_motion（源 EntityFactory `new PrimedTnt(level)` 同）；
    /// - IdFallingTile/IdArrow 的 type-specific data 分支未覆盖（对应实体未移植）；
    /// - `putEntity` → `level.item_entities.push` / `level.primed_tnts.push`（同 PORT-NET-081）。
    pub fn handle_add_entity(
        &mut self,
        level: Option<&mut Level>,
        packet: &AddEntityPacket,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        const ID_ITEM_ENTITY: i32 = 64;
        const ID_PRIMED_TNT: i32 = 65;
        const ID_FALLING_TILE: i32 = 66;
        if packet.type_ == ID_PRIMED_TNT {
            // 源 EntityFactory::CreateEntity(IdPrimedTnt) → `new PrimedTnt(level)`（默认构造）
            let mut tnt = mc_world::entity::primed_tnt::PrimedTnt::new_default(&level.counter);
            tnt.entity.entity_id = packet.entity_id;
            tnt.entity.set_pos(packet.x, packet.y, packet.z);
            if packet.has_movement_data() {
                tnt.entity.lerp_motion(packet.xd, packet.yd, packet.zd);
            }
            level.put_entity_remove_existing(packet.entity_id);
            level.primed_tnts.push(tnt);
            return;
        }
        if packet.type_ == ID_FALLING_TILE {
            // 源 ClientSideNetworkHandler.cpp:206-211：`data = -packet->data();
            //   ft->tile = data & 0xff; ft->data = data >> 16;`
            // （源 case 后缺 break，会继续执行 IdArrow 分支：以 packet->data() 查 owner，
            //   falling tile 的 data 为负 → 通常查不到实体，等价无动作；此处不建模该 fallthrough）
            let data = -packet.data;
            let mut ft = mc_world::entity::falling_tile::FallingTile::new_default(&level.counter);
            ft.tile = data & 0xff;
            ft.data = data >> 16;
            ft.entity.entity_id = packet.entity_id;
            ft.entity.set_pos(packet.x, packet.y, packet.z);
            if packet.has_movement_data() {
                ft.entity.lerp_motion(packet.xd, packet.yd, packet.zd);
            }
            level.put_entity_remove_existing(packet.entity_id);
            level.falling_tiles.push(ft);
            return;
        }
        if packet.type_ != ID_ITEM_ENTITY {
            return;
        }
        let entity = mc_world::entity::Entity::new(&level.counter);
        let mut item_entity = mc_world::entity::item::ItemEntity::new_at(
            entity,
            packet.x,
            packet.y,
            packet.z,
            ItemInstance::null(),
            random,
        );
        item_entity.entity.entity_id = packet.entity_id;
        item_entity.entity.set_pos(packet.x, packet.y, packet.z);
        if packet.has_movement_data() {
            item_entity
                .entity
                .lerp_motion(packet.xd, packet.yd, packet.zd);
        } else {
            item_entity.entity.xd = 0.0;
            item_entity.entity.yd = 0.0;
            item_entity.entity.zd = 0.0;
        }
        level.put_entity_remove_existing(packet.entity_id);
        level.item_entities.push(item_entity);
    }

    /// 源 `handle(AddPaintingPacket*)`（ClientSideNetworkHandler.cpp:231-237）：
    /// `if (!level) return; Painting* painting = new Painting(level, xTile, yTile, zTile, dir, motive);
    ///  mpcast(level)->putEntity(packet->entityId, painting);`
    ///
    /// 差异登记：Painting 实体未移植 → 仅保留 level 判空，不创建/不 putEntity。
    pub fn handle_add_painting(&mut self, level: Option<&mut Level>, _packet: &AddPaintingPacket) {
        let Some(_level) = level else {
            return;
        };
    }

    /// 源 `handle(RemovePlayerPacket*)`（ClientSideNetworkHandler.cpp:298-319）：
    /// `if (!level || source == minecraft->player->owner) return;
    ///  if (Player* player = findPlayer(level, packet->entityId, &packet->owner)) {
    ///    player->reallyRemoveIfPlayer = true; level->removeEntity(player); }`
    ///
    /// 映射/差异登记：
    /// - `source == minecraft->player->owner`：以 local_player_entity_id 找本机玩家后比较其 owner；
    ///   本机玩家缺失（None/不在 level）→ 跳过过滤（源无判空守卫）；
    /// - `findPlayer(level, entityId, &owner)`：entityId != -1 先按 id 找，未命中再按 owner（PORT-NET 既有 helper 规则）；
    ///   Rust 在 level.entities（players 表）按同规则查找；
    /// - `reallyRemoveIfPlayer=true` + `level->removeEntity(player)` → `level.remove_entity(id)`（PORT-NET-080）；
    /// - 源被注释的调试消息循环不移植。
    pub fn handle_remove_player(
        &mut self,
        level: Option<&mut Level>,
        source: u64,
        local_player_entity_id: Option<i32>,
        packet: &RemovePlayerPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        if let Some(lid) = local_player_entity_id {
            if let Some(local) = level
                .entities
                .iter()
                .find(|p| p.mob.entity.entity_id == lid)
            {
                if source == local.owner {
                    return;
                }
            }
        }
        let mut idx = None;
        if packet.entity_id != -1 {
            idx = level
                .entities
                .iter()
                .position(|p| p.mob.entity.entity_id == packet.entity_id);
        }
        if idx.is_none() {
            idx = level.entities.iter().position(|p| p.owner == packet.owner);
        }
        if let Some(i) = idx {
            let eid = level.entities[i].mob.entity.entity_id;
            level.entities[i].mob.entity.really_remove_if_player = true;
            level.remove_entity(eid);
        }
    }

    /// 源 `handle(ExplodePacket*)`（ClientSideNetworkHandler.cpp:430-435）：
    /// `if (!level) return; Explosion explosion(level, NULL, x, y, z, r);
    ///  explosion.toBlow.insert(packet->toBlow.begin(), packet->toBlow.end()); explosion.finalizeExplosion();`
    ///
    /// 映射：`Explosion::new` + `toBlow.insert(packet->toBlow...)` + `finalizeExplosion`
    /// → `mc_world::explosion::Explosion::new(x, y, z, r)` + 逐点 `insert_to_blow` +
    /// `finalize_explosion(level)`（PORT-NET-087）。
    ///
    /// 差异登记：客户端 `finalizeExplosion` 不调用 `spawnResources`（源 `!level->isClientSide` 守卫），
    /// 但粒子随机消耗照常执行（保持 RNG 序列）；粒子/音效无 headless 后端，不建模。
    pub fn handle_explode(&mut self, level: Option<&mut Level>, packet: &ExplodePacket) {
        let Some(level) = level else {
            return;
        };
        let mut explosion =
            mc_world::explosion::Explosion::new(packet.x, packet.y, packet.z, packet.r);
        for tp in &packet.to_blow {
            explosion.insert_to_blow(tp.x, tp.y, tp.z);
        }
        // 客户端 `isClientSide=true`：`wasExploded` 分支不执行（无需 Mth::random 消费）
        let mut rng = Random::new(0);
        explosion.finalize_explosion(level, &mut rng);
    }

    /// 源 `handle(TileEventPacket*)`（ClientSideNetworkHandler.cpp:447-450）：
    /// `if (!level) return; minecraft->level->tileEvent(packet->x, packet->y, packet->z, packet->b0, packet->b1);`
    ///
    /// 映射：`Level::tileEvent`（Level.cpp:974-981）：`t = getTile; if (t > 0) Tile::tiles[t]->triggerEvent(...)`；
    /// 仅 EntityTile 覆写 `triggerEvent`（EntityTile.cpp:18-25）：`super::triggerEvent`（Tile 基类空）→
    /// `te = level->getTileEntity(x,y,z)`（EntityTile 懒创建，LevelChunk.cpp:546-565）→ `te->triggerEvent(b0,b1)`；
    /// 仅 ChestTileEntity 覆写 `triggerEvent`（ChestTileEntity.cpp:215-220：b0 == EVENT_SET_OPEN_COUNT(1) → openCount=b1；
    /// Furnace/Sign/NetherReactor 未覆写）。Rust 经 `Level::get_tile_entity_mut` 复刻懒创建。
    /// 差异：Rust Level 无 LevelListener 注册（headless 无监听者）→ 源末尾 listeners 循环不建模。
    pub fn handle_tile_event(&mut self, level: Option<&mut Level>, packet: &TileEventPacket) {
        let Some(level) = level else {
            return;
        };
        let tile = level.get_tile(packet.x, packet.y, packet.z);
        if tile > 0 && mc_world::tile_entity::is_entity_tile(tile) {
            if let Some(StoredTileEntity::Chest(chest)) =
                level.get_tile_entity_mut(packet.x, packet.y, packet.z)
            {
                chest.trigger_event(packet.b0, packet.b1);
            }
        }
    }

    /// 源 `handle(InteractPacket*)`（ClientSideNetworkHandler.cpp:708-723）：
    /// `if (!level) return; Entity* src = level->getEntity(packet->sourceId); Entity* entity = level->getEntity(packet->targetId);
    ///  if (src && entity && src->isPlayer()) { Player* player = (Player*)src;
    ///    if (Attack == action) minecraft->gameMode->attack(player, entity);
    ///    if (Interact == action) minecraft->gameMode->interact(player, entity); }`
    ///
    /// 映射/差异登记（客户端无 swing、无 redistribute）：
    /// - `GameMode::attack`（GameMode.cpp:39-45）：noPvP/noPvM 守卫后 `player->attack(entity)`：
    ///   `dmg = inventory.attack_damage()`；`entity->hurt(this,dmg)` 在客户端：Mob/Player hurt 因 isClientSide 直接
    ///   false（Rust 经 ClientSideMobLevel is_client_side=true 调 hurt 得同样早退）；ItemEntity 基类 `Entity::hurt`
    ///   仅 markHurt；`item != NULL && entity->isMob() && abilities.instabuild != true` → `item.hurt_enemy()` 写回 aux，
    ///   count<=0 清选中槽；
    /// - `GameMode::interact` → `player->interact(entity)`：`entity->interact(this)` 与 `item->interactEnemy(mob)` 未移植 → 无动作（差异）；
    /// - `getEntity` 统一表 → src 在 players 表、target 按 players→mobs→item_entities；
    /// - 客户端 gameMode 无额外 isCreative 分支（attack/interact 基类逻辑相同）。
    pub fn handle_interact(
        &mut self,
        level: Option<&mut Level>,
        packet: &InteractPacket,
        random: &mut Random,
    ) {
        enum Target {
            Player(usize),
            Mob(usize),
            Item(usize),
        }
        let Some(level) = level else {
            return;
        };
        let Some(src_idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.source_id)
        else {
            return;
        };
        let target = if let Some(i) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.target_id)
        {
            Target::Player(i)
        } else if let Some(i) = level
            .mobs
            .iter()
            .position(|m| m.entity.entity_id == packet.target_id)
        {
            Target::Mob(i)
        } else if let Some(i) = level
            .item_entities
            .iter()
            .position(|e| e.entity.entity_id == packet.target_id)
        {
            Target::Item(i)
        } else {
            return;
        };
        if packet.action == crate::packet::interact::ATTACK {
            let target_is_player = matches!(target, Target::Player(_));
            let target_is_mob = matches!(target, Target::Mob(_));
            let blocked = (level.adventure_settings.no_pvp && target_is_player)
                || (level.adventure_settings.no_pvm && target_is_mob);
            if !blocked {
                let dmg = level.entities[src_idx].inventory.attack_damage();
                if dmg > 0 {
                    let ax = level.entities[src_idx].mob.entity.x;
                    let az = level.entities[src_idx].mob.entity.z;
                    match target {
                        Target::Player(ti) => {
                            let mut p = level.entities[ti].clone();
                            p.hurt(
                                dmg,
                                false,
                                Difficulty::Normal,
                                &mut ClientSideMobLevel,
                                random,
                            );
                            level.entities[ti] = p;
                        }
                        Target::Mob(mi) => {
                            let mut m = level.mobs[mi].clone();
                            m.hurt_base(dmg, Some((ax, az)), &mut ClientSideMobLevel, random);
                            level.mobs[mi] = m;
                        }
                        Target::Item(ii) => {
                            level.item_entities[ii].entity.hurt(dmg);
                        }
                    }
                    if target_is_mob && !level.entities[src_idx].abilities.instabuild {
                        if let Some(mut item) = level.entities[src_idx].inventory.get_selected() {
                            item.hurt_enemy();
                            let aux = item.aux_value;
                            let count = item.count;
                            level.entities[src_idx].set_carried_aux_value(aux);
                            if count <= 0 {
                                let sel = level.entities[src_idx].inventory.selected;
                                level.entities[src_idx].inventory.base.clear_slot(sel);
                            }
                        }
                    }
                }
            }
        }
        // Interact action：player->interact(entity) 的 entity->interact / item->interactEnemy 未移植 → 无动作（差异）。
    }

    /// 源 `handle(UseItemPacket*)`（ClientSideNetworkHandler.cpp:784-786）：空函数体（客户端本地预测的
    /// 物品使用由服务端回包驱动，client handler 无动作）→ no-op。
    pub fn handle_use_item(&mut self, _packet: &UseItemPacket) {}

    /// 源 `handle(ContainerOpenPacket*)`（ClientSideNetworkHandler.cpp:820-839）：
    /// `if (!level || !minecraft || !minecraft->player) return;
    ///  if (type == FURNACE) { FurnaceTileEntity te; te->clientSideOnly=true; player->openFurnace(te);
    ///    if (containerMenu) containerMenu->containerId = packet->containerId; }
    ///  if (type == CONTAINER) { ChestTileEntity te; te->clientSideOnly=true; player->openContainer(te);
    ///    if (containerMenu) containerMenu->containerId = packet->containerId; }`
    ///
    /// 差异登记：containerMenu / FurnaceTileEntity / ChestTileEntity 与客户端 GUI 屏幕未接入 mc-net 回调
    /// → 仅保留守卫，不创建界面/容器状态。
    pub fn handle_container_open(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        _packet: &ContainerOpenPacket,
    ) {
        if level.is_some() && local_player_entity_id.is_some() {
            // 差异登记：containerMenu / FurnaceTileEntity / ChestTileEntity / GUI 未接入 → no-op。
        }
    }

    /// 源 `handle(ContainerClosePacket*)`（ClientSideNetworkHandler.cpp:841-846）：
    /// `if (minecraft && minecraft->player && minecraft->player->containerMenu) minecraft->player->closeContainer();`
    /// 差异登记：containerMenu 未移植 → no-op。
    pub fn handle_container_close(&mut self, _packet: &ContainerClosePacket) {}

    /// 源 `handle(ContainerSetContentPacket*)`（ClientSideNetworkHandler.cpp:847-861）：
    /// `if (!minecraft || !minecraft->player) return;
    ///  if (packet->containerId == 0) { for i: minecraft->player->inventory->setItem(MAX_SELECTION_SIZE + i, &packet->items[i]); }
    ///  else if (containerMenu && containerMenu->containerId == packet->containerId) { for i: containerMenu->setSlot(i, &items[i]); }`
    ///
    /// 映射/差异登记：
    /// - `minecraft->player` → local_player_entity_id（None → return）；level 用于在 entities 定位本机玩家
    ///   （源直接指针；level 缺失/未命中 → no-op 差异）；
    /// - containerId==0 分支：`inventory.base.set_item(MAX_SELECTION_SIZE(9)+i, Some(&item))`（源 setItem（:178-188））；
    /// - else 分支：containerMenu 未移植 → no-op（差异）。
    pub fn handle_container_set_content(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &ContainerSetContentPacket,
    ) {
        let Some(local_id) = local_player_entity_id else {
            return;
        };
        let Some(level) = level else {
            return;
        };
        let Some(player) = level
            .entities
            .iter_mut()
            .find(|p| p.mob.entity.entity_id == local_id)
        else {
            return;
        };
        if packet.container_id == 0 {
            let base = mc_world::inventory::MAX_SELECTION_SIZE as i32;
            for (i, item) in packet.items.iter().enumerate() {
                player.inventory.base.set_item(base + i as i32, Some(item));
            }
        }
        // else: containerMenu 未移植 → 差异 no-op。
    }

    /// 源 `handle(ContainerSetSlotPacket*)`（ClientSideNetworkHandler.cpp:863-874）：
    /// `if (!minecraft->player || !minecraft->player->containerMenu || containerMenu->containerId != packet->containerId) return;
    ///  containerMenu->setSlot(packet->slot, &packet->item);`
    /// 差异登记：containerMenu 未移植 → no-op（仅保留 minecraft->player 守卫语义）。
    pub fn handle_container_set_slot(
        &mut self,
        local_player_entity_id: Option<i32>,
        _packet: &ContainerSetSlotPacket,
    ) {
        if local_player_entity_id.is_some() {
            // 差异登记：containerMenu 未移植 → no-op。
        }
    }

    /// 源 `handle(ContainerSetDataPacket*)`（ClientSideNetworkHandler.cpp:876-883）：
    /// `if (minecraft->player && minecraft->player->containerMenu && containerMenu->containerId == packet->containerId) containerMenu->setData(id, value);`
    /// 差异登记：containerMenu 未移植 → no-op。
    pub fn handle_container_set_data(
        &mut self,
        local_player_entity_id: Option<i32>,
        _packet: &ContainerSetDataPacket,
    ) {
        if local_player_entity_id.is_some() {
            // 差异登记：containerMenu 未移植 → no-op。
        }
    }

    /// 源 `handle(SignUpdatePacket*)`（ClientSideNetworkHandler.cpp:892-907）：
    /// `if (!level) return; TileEntity* te = level->getTileEntity(x,y,z);
    ///  if (TileEntity::isType(te, Sign)) { SignTileEntity* ste = ...; if (ste->isEditable()) for i: ste->messages[i] = packet->lines[i]; }`
    ///
    /// 映射：`getTileEntity` → `Level::get_tile_entity_mut`（含 EntityTile 懒创建：sign=63/68 无 TE 时创建
    /// editable=true 的 SignTileEntity）；`isType` → 匹配 `StoredTileEntity::Sign`；editable → 直接写 messages
    /// （不截断，源同）。差异：`pendingTileEntities`/全局 `tileEntities` 列表未建模（见 Level API 文档）。
    pub fn handle_sign_update(&mut self, level: Option<&mut Level>, packet: &SignUpdatePacket) {
        let Some(level) = level else {
            return;
        };
        if let Some(StoredTileEntity::Sign(sign)) =
            level.get_tile_entity_mut(packet.x, packet.y, packet.z)
        {
            if sign.is_editable() {
                for i in 0..4 {
                    sign.messages[i] = packet.lines[i].clone();
                }
            }
        }
    }
    /// 源 `handle(RemoveEntityPacket*)`（ClientSideNetworkHandler.cpp:321-330）：
    /// `if (!level) return; Entity* entity = level->getEntity(packet->entityId);
    ///  LOGI(...); if (!entity) return; level->removeEntity(entity);`
    ///
    /// `Level::removeEntity`（Level.cpp:1067-1072）：`e->remove()`；玩家且 `reallyRemoveIfPlayer` →
    /// 从 players 移除（Rust `Level::remove_entity` 同步清 chunk 实体段，差异同 PORT-NET-058）。
    pub fn handle_remove_entity(&mut self, level: Option<&mut Level>, packet: &RemoveEntityPacket) {
        let Some(level) = level else {
            return;
        };
        level.remove_entity(packet.entity_id);
    }

    /// 源 `handle(AddItemEntityPacket*)`（ClientSideNetworkHandler.cpp:332-343）：
    /// `if (!level) return; ItemEntity* entity = new ItemEntity(level, packet->x, packet->y, packet->z,
    ///  ItemInstance(packet->itemId, packet->itemCount, packet->auxValue));
    ///  entity->xd = packet->xa(); entity->yd = packet->ya(); entity->zd = packet->za();
    ///  mpcast(level)->putEntity(packet->id, entity);`
    ///
    /// 差异：
    /// - 源 `ItemEntity` 构造用 `Mth::random()` → Rust `ItemEntity::new_at` 经 `random` 注入；
    /// - `putEntity`（chunk 实体段 + id 查找）→ Rust 仅 push 到 `level.item_entities`（`get_entity_mut` 已覆盖查找；
    ///   `Level::spawn_item` 同惯例，差异登记）；
    /// - 速度先由 `new_at` 随机化后被包内量化值覆盖（源 ctor 初始速度同样被覆盖）。
    pub fn handle_add_item_entity(
        &mut self,
        level: Option<&mut Level>,
        packet: &AddItemEntityPacket,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let entity = mc_world::entity::Entity::new(&level.counter);
        let mut item_entity = mc_world::entity::item::ItemEntity::new_at(
            entity,
            packet.x,
            packet.y,
            packet.z,
            ItemInstance::new(
                packet.item_id as i32,
                packet.item_count as i32,
                packet.aux_value as i32,
            ),
            random,
        );
        item_entity.entity.entity_id = packet.id;
        item_entity.entity.xd = packet.xa();
        item_entity.entity.yd = packet.ya();
        item_entity.entity.zd = packet.za();
        level.put_entity_remove_existing(packet.id);
        level.item_entities.push(item_entity);
    }

    /// 源 `handle(TakeItemEntityPacket*)`（ClientSideNetworkHandler.cpp:345-373）：
    /// `if (!level) return; Entity* e = level->getEntity(packet->itemId); if (!e) return;
    ///  ItemInstance item;
    ///  if (e->isItemEntity()) { item = ((ItemEntity*)e)->item;
    ///    if (Entity* to = level->getEntity(packet->playerId)) particleEngine->add(TakeAnimationParticle(...)); }
    ///  else if (e->getEntityTypeId() == EntityTypes::IdArrow) item = ItemInstance(Item::arrow);
    ///  if (item.isNull()) return;
    ///  if (minecraft->player->entityId == packet->playerId && !minecraft->player->inventory->add(&item)) {
    ///    DropItemPacket dropPacket(packet->playerId, item); minecraft->raknetInstance->send(dropPacket); }
    ///  level->playSound(e, "random.pop", 0.2f, 1.0f * 2.f);`
    ///
    /// 差异登记：
    /// - 粒子 `TakeAnimationParticle` 与客户端 `playSound`（headless 无音频后端）不建模；
    /// - `EntityTypes::IdArrow` 分支：Rust Level 无 Arrow 实体（实体查找仅 item_entities）→ 不覆盖；
    /// - `minecraft->player` 以 `local_player_entity_id` 表达；缺失时不执行物品入包/重掷（源无空指针守卫）；
    /// - `e` 命中后不删除 ItemEntity（源同；由服务端另行 RemoveEntity）。
    pub fn handle_take_item_entity(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &TakeItemEntityPacket,
        sink: &mut dyn PacketSink,
    ) {
        let Some(level) = level else {
            return;
        };
        let Some(idx) = level
            .item_entities
            .iter()
            .position(|it| it.entity.entity_id == packet.item_id)
        else {
            return;
        };
        let item = level.item_entities[idx].item;
        if item.is_null() {
            return;
        }
        if local_player_entity_id == Some(packet.player_id) {
            if let Some(pidx) = level
                .entities
                .iter()
                .position(|p| p.mob.entity.entity_id == packet.player_id)
            {
                let mut item_for_add = item;
                if !level.entities[pidx].inventory.add(&mut item_for_add) {
                    // 源 `DropItemPacket dropPacket(packet->playerId, item);`
                    sink.send(Packet::DropItem(DropItemPacket {
                        entity_id: packet.player_id,
                        drop_type: 0,
                        item,
                    }));
                }
            }
        }
    }

    /// 源 `handle(LevelEventPacket*)`（ClientSideNetworkHandler.cpp:437-445）：
    /// `if (!level) return;` → `eventId == LevelEvent::ALL_PLAYERS_SLEEPING` →
    /// `minecraft->player->setAllPlayersSleeping()`；否则 `minecraft->level->levelEvent(NULL, eventId, x, y, z, data)`。
    ///
    /// 差异：Rust Level 无 `LevelListener` 注册机制（headless 无监听者），else 分支等价空操作；
    /// `minecraft->player` 以 `local_player_entity_id` 查找，缺失时不动作（源无空指针守卫）。
    pub fn handle_level_event(
        &mut self,
        level: Option<&mut Level>,
        local_player_entity_id: Option<i32>,
        packet: &LevelEventPacket,
    ) {
        let Some(level) = level else {
            return;
        };
        if packet.event_id as i32 != ALL_PLAYERS_SLEEPING {
            // 源 `minecraft->level->levelEvent(NULL, ...)`：遍历 `_listeners` 回调；
            // Rust Level 无 listener 注册机制（headless 无监听者）→ 空操作（差异登记）。
            return;
        }
        if let Some(player) = Self::local_player_mut(level, local_player_entity_id) {
            // 源 Player.cpp:171-174：sleepCounter = 0; allPlayersSleeping = true;
            player.set_all_players_sleeping();
        }
    }

    /// 源 `handle(EntityEventPacket*)`（ClientSideNetworkHandler.cpp:452-457）：
    /// `if (!level) return; Entity* e = level->getEntity(packet->entityId); if (e) e->handleEntityEvent(packet->eventId);`
    ///
    /// 虚分派映射：Rust Level 按 players → mobs 分表查找（与 `get_entity_mut` 同序），
    /// 命中 Player/Mob 时分别调用对应 `handle_entity_event`；命中 item_entities 时
    /// 源 `Entity::handleEntityEvent` 基类为空（Entity.h:101）→ 无动作。
    /// 源客户端 `level->isClientSide == true` → 以 `ClientSideMobLevel` 承接（空副作用，差异登记）。
    pub fn handle_entity_event(
        &mut self,
        level: Option<&mut Level>,
        packet: &EntityEventPacket,
        random: &mut Random,
    ) {
        let Some(level) = level else {
            return;
        };
        let event_id = packet.event_id as i32;
        if let Some(idx) = level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == packet.entity_id)
        {
            let mut player = level.entities[idx].clone();
            player.handle_entity_event(event_id, &mut ClientSideMobLevel, random);
            level.entities[idx] = player;
            return;
        }
        if let Some(idx) = level
            .mobs
            .iter()
            .position(|m| m.entity.entity_id == packet.entity_id)
        {
            let mut mob = level.mobs[idx].clone();
            mob.handle_entity_event(event_id, &mut ClientSideMobLevel, random);
            level.mobs[idx] = mob;
        }
    }

    /// 源 `Gui::addMessage`（Gui.cpp:234-254）的队列部分：新消息插入最前，超过 30 条丢弃最旧（`pop_back`）。
    /// 差异：字体宽度折行、`if (!minecraft->font) return;` 守卫、`GuiMessage.ticks` 未建模（GUI 层职责）。
    fn push_gui_message(&mut self, message: String) {
        self.messages.insert(0, message);
        while self.messages.len() > 30 {
            self.messages.pop();
        }
    }

    /// 源 `handle(MessagePacket*)`（ClientSideNetworkHandler.cpp:171-177）：`minecraft->gui.addMessage(packet->message)`。
    pub fn handle_message(&mut self, packet: &MessagePacket) {
        self.push_gui_message(packet.message.clone());
    }

    /// 源 `handle(ChatPacket*)`（:885-890）：`minecraft->gui.displayClientMessage(packet->message)` →
    /// `addMessage("Client message: " + message)`（Gui.cpp:262-266）。
    pub fn handle_chat(&mut self, packet: &ChatPacket) {
        self.push_gui_message(format!("Client message: {}", packet.message));
    }

    /// 源 `handle(UpdateBlockPacket*)`（:403-428）：已加载区块直接
    /// `setTileAndData(transformToValidBlockId(blockId, x, y, z), blockData)`；
    /// 否则压入 `bufferedBlockUpdates`（`setData = true`）。
    pub fn handle_update_block(&mut self, packet: &UpdateBlockPacket, level: &mut Level) {
        let x = packet.x;
        let z = packet.z;
        if self.is_chunk_loaded(x >> 4, z >> 4) {
            let y = packet.y as i32;
            let tile_id = transform_to_valid_block_id(packet.block_id as i32, x, y, z);
            level.set_tile_and_data(x, y, z, tile_id, packet.block_data as i32);
        } else {
            self.buffered_block_updates.push(BufferedBlockUpdate {
                x,
                z,
                y: packet.y,
                block_id: packet.block_id,
                block_data: packet.block_data,
                set_data: true,
            });
        }
    }

    /// 源 `handle(ChunkDataPacket*)`（:459-603）。
    ///
    /// 逐列读 `updateBits`；置位段读 16 字节方块 + 8 字节 4-bit 元数据。方块经
    /// `Tile::transformToValidBlockId` 后写入（`setTileNoUpdate`，同时清该位元数据）；
    /// 全部列处理完后按源顺序写回元数据缓冲并把 `chunk.unsaved = false`。
    /// 标记 `chunksLoaded[x*16+z] = true`；若全部加载则发 `ReadyPacket(READY_REQUESTEDCHUNKS)`
    /// 并回放缓冲的方块更新，否则请求下一块。
    ///
    /// 差异登记：
    /// - 源 `chunk->isEmpty()` 恒 false（LevelChunk.cpp:706），Rust 无对应早退；
    /// - 源 `level->setTilesDirty(...)` 只通知监听者（headless Level 无监听者），省略；
    /// - 源对 `chunksLoaded` 越界下标是 UB，Rust 越界时不标记；
    /// - 源 `chunkData.Read` 失败时读入未初始化字节（UB），Rust 用 0 填充。
    pub fn handle_chunk_data(
        &mut self,
        packet: &ChunkDataPacket,
        level: &mut Level,
        sink: &mut dyn PacketSink,
    ) {
        let mut cd = packet.chunk_data.clone();
        const SET_SHIFT: usize = 4;
        let set_size = (LEVEL_HEIGHT / 8) as usize;
        let rx = packet.x << 4;
        let rz = packet.z << 4;
        let mut block_writes: Vec<(i32, i32, i32, i32)> = Vec::new();
        let mut data_writes: Vec<(usize, Vec<u8>)> = Vec::new();

        for i in 0..CHUNK_COLUMNS {
            let update_bits = cd.read_u8().unwrap_or(0);
            if update_bits > 0 {
                let col_x = i % CHUNK_WIDTH;
                let col_z = i / CHUNK_WIDTH;
                let col_data_position = (col_x << 11) | (col_z << 7);
                for set in 0..8usize {
                    if (update_bits & (1 << set)) != 0 {
                        let block_buf = cd
                            .read_aligned_bytes(set_size)
                            .unwrap_or_else(|| vec![0u8; set_size]);
                        let data_buf = cd
                            .read_aligned_bytes(set_size / 2)
                            .unwrap_or_else(|| vec![0u8; set_size / 2]);
                        for (part, &block) in block_buf.iter().enumerate() {
                            let x = rx + col_x;
                            let y = ((set << SET_SHIFT) + part) as i32;
                            let z = rz + col_z;
                            let tile_id = transform_to_valid_block_id(block as i32, x, y, z);
                            block_writes.push((x, y, z, tile_id));
                        }
                        let pos = ((col_data_position + ((set << SET_SHIFT) as i32)) >> 1) as usize;
                        data_writes.push((pos, data_buf));
                    }
                }
            }
        }

        // 源先 `getChunkSource()->create(x, z)` 取得可写 chunk（LevelChunk::isEmpty 恒 false），
        // 再执行 setTileNoUpdate；Rust 这里先 ensure_chunk 建出该区块。
        level.ensure_chunk(packet.x, packet.z);
        // 源在每个 set 内先 setTileNoUpdate（清元数据）再 memcpy 元数据；各 set 的 y 区间
        // 互不重叠，因此「全部方块写入 → 全部元数据 memcpy」等价。
        for (x, y, z, tile_id) in block_writes {
            level.set_tile_no_update(x, y, z, tile_id);
        }
        {
            let chunk = level.ensure_chunk(packet.x, packet.z);
            for (pos, buf) in &data_writes {
                let end = pos + buf.len();
                if end <= chunk.data.data.data.len() {
                    chunk.data.data.data[*pos..end].copy_from_slice(buf);
                }
            }
            chunk.unsaved = false;
        }

        if (0..CHUNK_CACHE_WIDTH).contains(&packet.x) && (0..CHUNK_CACHE_WIDTH).contains(&packet.z)
        {
            self.chunks_loaded[(packet.x * CHUNK_CACHE_WIDTH + packet.z) as usize] = true;
        }

        if self.are_all_chunks_loaded() {
            sink.send(Packet::Ready(ReadyPacket {
                type_: ready::REQUESTEDCHUNKS,
            }));
            let buffered = std::mem::take(&mut self.buffered_block_updates);
            for update in buffered {
                let tile_id = transform_to_valid_block_id(
                    update.block_id as i32,
                    update.x,
                    update.y as i32,
                    update.z,
                );
                if update.set_data {
                    level.set_tile_and_data(
                        update.x,
                        update.y as i32,
                        update.z,
                        tile_id,
                        update.block_data as i32,
                    );
                } else {
                    level.set_tile(update.x, update.y as i32, update.z, tile_id);
                }
            }
        } else {
            self.request_next_chunk(sink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitstream::BitStream;
    use crate::packet::encode_chunk_data;
    use mc_core::random::Random;
    use mc_world::entity::mob::player::Player;
    use mc_world::entity::EntityIdCounter;
    use mc_world::item_instance::ItemInstance;

    struct RecordSink {
        sent: Vec<Packet>,
    }
    impl PacketSink for RecordSink {
        fn send(&mut self, packet: Packet) {
            self.sent.push(packet);
        }
    }

    #[test]
    fn arrange_orders_by_distance_from_center_or_player() {
        let mut h = ClientSideNetworkHandler::new();
        h.arrange_request_chunk_order(None);
        let list = &h.request_next_chunk_index_list;
        assert_eq!(list.len(), 256);
        assert_eq!(list[0], IntPair { x: 8, y: 8 });
        let dist = |p: &IntPair| (p.x - 8) * (p.x - 8) + (p.y - 8) * (p.y - 8);
        for w in list.windows(2) {
            assert!(dist(&w[0]) <= dist(&w[1]));
        }
        let mut seen = vec![false; 256];
        for p in list {
            seen[(p.x * 16 + p.y) as usize] = true;
        }
        assert!(seen.iter().all(|&b| b));

        // 以玩家所在区块 (2,2) 为原点：33/16=2.06 → floor 2；47/16=2.9 → 2
        h.arrange_request_chunk_order(Some((33.0, 47.0)));
        assert_eq!(h.request_next_chunk_index_list[0], IntPair { x: 2, y: 2 });
        // 负坐标 floor 语义；平局按稳定排序保持原始 i 顺序：(0,0) 最近，
        // 距离 5 的 (0,1)（i=1）排在 (1,0)（i=16）之前
        h.arrange_request_chunk_order(Some((-1.0, -1.0)));
        assert_eq!(h.request_next_chunk_index_list[0], IntPair { x: 0, y: 0 });
        assert_eq!(h.request_next_chunk_index_list[1], IntPair { x: 0, y: 1 });
    }

    #[test]
    fn request_next_chunk_sends_in_order_and_stops() {
        let mut h = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        h.request_next_chunk(&mut sink);
        assert_eq!(h.request_next_chunk_index, 1);
        assert_eq!(h.request_next_chunk_position, 1);
        assert_eq!(
            sink.sent,
            vec![Packet::RequestChunk(RequestChunkPacket { x: 0, z: 0 })]
        );
        // 请求完 256 个后不再发送
        for _ in 0..300 {
            h.request_next_chunk(&mut sink);
        }
        assert_eq!(sink.sent.len(), 256);
        assert_eq!(h.request_next_chunk_index, 256);
        assert!(h.are_all_chunks_loaded());
    }

    #[test]
    fn is_chunk_loaded_bounds_and_state() {
        let mut h = ClientSideNetworkHandler::new();
        assert!(!h.is_chunk_loaded(0, 0));
        assert!(h.is_chunk_loaded(-1, 0), "越界返回 true");
        assert!(h.is_chunk_loaded(16, 0));
        assert!(h.is_chunk_loaded(0, 16));
        h.chunks_loaded[(3 * 16 + 4) as usize] = true;
        assert!(h.is_chunk_loaded(3, 4));
        assert!(!h.is_chunk_loaded(4, 3));
    }

    #[test]
    fn on_connect_sends_login_and_clears() {
        let mut h = ClientSideNetworkHandler::new();
        h.chunks_loaded[0] = true;
        let mut sink = RecordSink { sent: Vec::new() };
        h.on_connect(0x1234, "Steve", &mut sink);
        assert_eq!(h.server_guid, 0x1234);
        assert!(!h.is_chunk_loaded(0, 0), "onConnect 会 clearChunksLoaded");
        assert_eq!(sink.sent.len(), 1);
        match &sink.sent[0] {
            Packet::Login(p) => {
                assert_eq!(p.client_name, "Steve");
                assert_eq!(p.client_network_version, 9);
                assert_eq!(p.client_network_lowest_supported_version, 9);
            }
            other => panic!("expected Login, got {other:?}"),
        }
    }

    #[test]
    fn level_generated_sends_ready_and_first_request() {
        let mut h = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        h.level_generated(Some((8.0, 8.0)), &mut sink);
        assert_eq!(sink.sent.len(), 2);
        match &sink.sent[0] {
            Packet::Ready(p) => assert_eq!(p.type_, ready::CLIENTGENERATION),
            other => panic!("expected Ready, got {other:?}"),
        }
        match &sink.sent[1] {
            Packet::RequestChunk(p) => assert_eq!((p.x, p.z), (0, 0)),
            other => panic!("expected RequestChunk, got {other:?}"),
        }
        assert_eq!(h.request_next_chunk_index, 1);
    }

    #[test]
    fn update_block_loaded_vs_buffered() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let pkt = UpdateBlockPacket {
            x: 1,
            z: 2,
            y: 3,
            block_id: 4,
            block_data: 1,
        };
        h.handle_update_block(&pkt, &mut level);
        assert_eq!(h.buffered_block_updates.len(), 1);
        assert_eq!(
            h.buffered_block_updates[0],
            BufferedBlockUpdate {
                x: 1,
                z: 2,
                y: 3,
                block_id: 4,
                block_data: 1,
                set_data: true
            }
        );
        assert_eq!(level.get_tile(1, 3, 2), 0, "缓冲期不写 level");

        // 标记 (0,0) 已加载 → 直接写（block 4 是合法 tile → 原样）
        h.chunks_loaded[0] = true;
        h.handle_update_block(&pkt, &mut level);
        assert_eq!(level.get_tile(1, 3, 2), 4);
        assert_eq!(level.get_data(1, 3, 2), 1);
        assert_eq!(h.buffered_block_updates.len(), 1, "未新增缓冲");

        // 非法 id → transformToValidBlockId 按奇偶换成 248/249
        let pkt_bad = UpdateBlockPacket {
            x: 1,
            z: 2,
            y: 3,
            block_id: 200,
            block_data: 0,
        };
        h.handle_update_block(&pkt_bad, &mut level);
        // (1+3+2)&1 == 0 → info_updateGame2 = 249
        assert_eq!(level.get_tile(1, 3, 2), 249);
    }

    #[test]
    fn chunk_data_applies_blocks_data_and_advances_request() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut sink = RecordSink { sent: Vec::new() };
        // 单列更新：列 (x=1, z=2) set 0（y 0..15）；block 200（非法 id）放在 (1,5,2)
        let mut sample = mc_world::chunk::ChunkData::new();
        for b in sample.blocks.iter_mut() {
            *b = 1;
        }
        let pos = ((1 << 11) | (2 << 7) | 5) as usize;
        sample.blocks[pos] = 200;
        for (i, b) in sample.data.data.iter_mut().enumerate() {
            *b = (i * 3 + 1) as u8;
        }
        let mut update = [0u8; 256];
        update[(1 | (2 << 4)) as usize] = 1; // set 0 only
        let chunk_data = encode_chunk_data(&sample, &update);
        let packet = ChunkDataPacket {
            x: 0,
            z: 0,
            chunk_data,
        };
        h.handle_chunk_data(&packet, &mut level, &mut sink);
        // (1,5,2) 经 transform： (1+5+2)&1 == 0 → 249
        assert_eq!(level.get_tile(1, 5, 2), 249);
        // 只写 updateMap 置位的列；未置位列保持 0，置位列的普通方块为 stone(1)
        assert_eq!(level.get_tile(0, 0, 0), 0);
        assert_eq!(level.get_tile(1, 0, 2), 1);
        // 元数据 memcpy：data 起始位置 ((1<<11)|(2<<7))>>1 = 1152
        let dpos = (((1 << 11) | (2 << 7)) >> 1) as usize;
        for i in 0..8 {
            assert_eq!(
                level.chunks.get(&(0, 0)).unwrap().data.data.data[dpos + i],
                sample.data.data[dpos + i]
            );
        }
        assert!(!level.chunks.get(&(0, 0)).unwrap().unsaved);
        assert!(h.is_chunk_loaded(0, 0));
        // 未全部加载 → 请求下一块（new() 后 index=0 → list[0]=(0,0)）
        assert_eq!(sink.sent.len(), 1);
        assert_eq!(
            sink.sent[0],
            Packet::RequestChunk(RequestChunkPacket { x: 0, z: 0 })
        );
    }

    #[test]
    fn all_chunks_loaded_sends_ready_and_flushes_buffered_updates() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let pkt = UpdateBlockPacket {
            x: 2,
            z: 3,
            y: 4,
            block_id: 7,
            block_data: 1,
        };
        h.handle_update_block(&pkt, &mut level);
        assert_eq!(h.buffered_block_updates.len(), 1);
        for i in 0..256 {
            h.chunks_loaded[i] = true;
        }
        h.request_next_chunk_position = 256;
        let mut empty_data = BitStream::new();
        for _ in 0..256 {
            empty_data.write_u8(0);
        }
        let packet = ChunkDataPacket {
            x: 0,
            z: 0,
            chunk_data: empty_data,
        };
        h.handle_chunk_data(&packet, &mut level, &mut sink);
        assert_eq!(sink.sent.len(), 1);
        match &sink.sent[0] {
            Packet::Ready(p) => assert_eq!(p.type_, ready::REQUESTEDCHUNKS),
            other => panic!("expected Ready, got {other:?}"),
        }
        assert!(h.buffered_block_updates.is_empty(), "缓冲已清空");
        assert_eq!(level.get_tile(2, 4, 3), 7);
        assert_eq!(level.get_data(2, 4, 3), 1);
    }

    #[test]
    fn client_network_callback_wires_on_connect_and_flags() {
        struct VecSink {
            sent: Vec<Packet>,
        }
        impl PacketSink for VecSink {
            fn send(&mut self, packet: Packet) {
                self.sent.push(packet);
            }
        }
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = VecSink { sent: Vec::new() };
        let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Steve");
        cb.on_connect(1001);
        cb.on_unable_to_connect();
        cb.on_disconnect(1001);
        assert!(cb.unable_to_connect);
        assert!(cb.disconnected);
        drop(cb);
        assert_eq!(handler.server_guid, 1001);
        assert_eq!(sink.sent.len(), 1);
        match &sink.sent[0] {
            Packet::Login(l) => {
                assert_eq!(l.client_name, "Steve");
                assert_eq!(l.client_network_version, NETWORK_PROTOCOL_VERSION);
                assert_eq!(
                    l.client_network_lowest_supported_version,
                    NETWORK_PROTOCOL_VERSION
                );
            }
            other => panic!("expected LoginPacket, got {other:?}"),
        }
    }

    #[test]
    fn handle_login_status_success_and_failure_screens() {
        let mut h = ClientSideNetworkHandler::new();
        // 源 :117-120：Success → setIsLoggedIn(true) 并返回，不设屏幕
        assert!(h.handle_login_status(&LoginStatusPacket {
            status: login_status::SUCCESS
        }));
        assert_eq!(h.disconnection_message, None);

        // 源 :122-127：ClientOld → Outdated client!
        assert!(!h.handle_login_status(&LoginStatusPacket {
            status: login_status::FAILED_CLIENT_OLD
        }));
        assert_eq!(
            h.disconnection_message.as_deref(),
            Some("Could not connect: Outdated client!")
        );

        // 源 :128-133：ServerOld → Outdated server!
        assert!(!h.handle_login_status(&LoginStatusPacket {
            status: login_status::FAILED_SERVER_OLD
        }));
        assert_eq!(
            h.disconnection_message.as_deref(),
            Some("Could not connect: Outdated server!")
        );

        // 未知状态：源无处理，保持原屏幕文本
        assert!(!h.handle_login_status(&LoginStatusPacket { status: 99 }));
        assert_eq!(
            h.disconnection_message.as_deref(),
            Some("Could not connect: Outdated server!")
        );
    }

    #[test]
    fn client_network_callback_forwards_login_status() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Steve");
        cb.handle_login_status(
            1001,
            &LoginStatusPacket {
                status: login_status::FAILED_CLIENT_OLD,
            },
        );
        assert_eq!(
            cb.handler.disconnection_message.as_deref(),
            Some("Could not connect: Outdated client!")
        );
    }

    fn make_client_test_player(entity_id: i32, name: &str) -> Player {
        let mut rng = Random::new(3);
        let counter = EntityIdCounter::new();
        let mut p = Player::new(&counter, &mut rng, false, (0, 64, 0));
        p.mob.entity.entity_id = entity_id;
        p.name = name.to_string();
        p
    }

    #[test]
    fn client_on_disconnect_requires_level_and_keeps_local_player() {
        let mut h = ClientSideNetworkHandler::new();
        // 源 :100 `if (level)`：level 缺失时无副作用
        h.on_disconnect(None, Some(50));

        let mut level = Level::new();
        level.is_client_side = true;
        level.add_player(make_client_test_player(50, "Me"));
        level.add_player(make_client_test_player(51, "Alex"));
        level.add_player(make_client_test_player(52, "Bob"));
        assert_eq!(
            level.chunks.get(&(0, 0)).unwrap().entities.count_entities(),
            3
        );
        h.on_disconnect(Some(&mut level), Some(50));
        // 源 :102 `level->isClientSide = false;`
        assert!(!level.is_client_side);
        // 源 :103-109：p != minecraft->player → 移除；本机保留
        assert_eq!(level.entities.len(), 1);
        assert_eq!(level.entities[0].mob.entity.entity_id, 50);
        let chunk = level.chunks.get(&(0, 0)).unwrap();
        assert_eq!(chunk.entities.count_entities(), 1);
        assert!(chunk
            .entities
            .entity_blocks
            .iter()
            .flatten()
            .any(|&id| id == 50));

        // 源 minecraft->player == NULL（local None）→ 移除所有玩家
        let mut level2 = Level::new();
        level2.is_client_side = true;
        level2.add_player(make_client_test_player(51, "Alex"));
        level2.add_player(make_client_test_player(52, "Bob"));
        h.on_disconnect(Some(&mut level2), None);
        assert!(!level2.is_client_side);
        assert!(level2.entities.is_empty());
        assert_eq!(
            level2
                .chunks
                .get(&(0, 0))
                .unwrap()
                .entities
                .count_entities(),
            0
        );
    }

    #[test]
    fn client_network_callback_forwards_on_disconnect_and_clears_players() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.is_client_side = true;
        level.add_player(make_client_test_player(50, "Me"));
        level.add_player(make_client_test_player(51, "Alex"));
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            cb.on_disconnect(1001);
            assert!(cb.disconnected);
        }
        assert!(!level.is_client_side);
        assert_eq!(level.entities.len(), 1);
        assert_eq!(level.entities[0].mob.entity.entity_id, 50);
        assert!(sink.sent.is_empty(), "on_disconnect 不发送包");
    }

    #[test]
    fn set_time_packet_sets_level_time() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.time = 123;
        // 源 :181 `if (!level) return;`
        h.handle_set_time(None, &SetTimePacket { time: 4321 });
        assert_eq!(level.time, 123);
        h.handle_set_time(Some(&mut level), &SetTimePacket { time: 4321 });
        assert_eq!(level.time, 4321);
        // i32 → i64 符号扩展
        h.handle_set_time(Some(&mut level), &SetTimePacket { time: -1 });
        assert_eq!(level.time, -1);
    }

    #[test]
    fn hurt_armor_requires_level_and_local_player() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
        level.add_player(me);
        let pkt = HurtArmorPacket { dmg: 8 };
        // 源 :805-807 `if (!level || !minecraft->player) return;`
        h.handle_hurt_armor(None, Some(50), &pkt);
        assert_eq!(level.entities[0].get_armor(0).aux_value, 0);
        h.handle_hurt_armor(Some(&mut level), None, &pkt);
        assert_eq!(level.entities[0].get_armor(0).aux_value, 0);
        h.handle_hurt_armor(Some(&mut level), Some(99), &pkt);
        assert_eq!(level.entities[0].get_armor(0).aux_value, 0);
        // 命中：Player::hurt_armor → hurt(max(1, dmg/4)) = 2
        h.handle_hurt_armor(Some(&mut level), Some(50), &pkt);
        assert_eq!(level.entities[0].get_armor(0).aux_value, 2);
        // dmg=1 → max(1, 0) = 1
        h.handle_hurt_armor(Some(&mut level), Some(50), &HurtArmorPacket { dmg: 1 });
        assert_eq!(level.entities[0].get_armor(0).aux_value, 3);
    }

    #[test]
    fn set_health_requires_level_and_local_player_and_calls_hurt_to() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        let pkt = SetHealthPacket { health: 7 };
        // 源 :790-792 前置
        h.handle_set_health(None, Some(50), &pkt);
        assert_eq!(level.entities[0].mob.health, 20);
        h.handle_set_health(Some(&mut level), None, &pkt);
        assert_eq!(level.entities[0].mob.health, 20);
        h.handle_set_health(Some(&mut level), Some(99), &pkt);
        assert_eq!(level.entities[0].mob.health, 20);
        // 受伤分支（LocalPlayer::hurtTo dmg = 20 - 7 = 13）
        h.handle_set_health(Some(&mut level), Some(50), &pkt);
        let p = &level.entities[0];
        assert_eq!(p.mob.health, 7);
        assert_eq!(p.mob.last_hurt, 13);
        assert_eq!(p.mob.last_health, 20);
        assert_eq!(p.mob.invulnerable_time, p.mob.invulnerable_duration);
        assert!(!p.mob.bypass_armor);
        assert_eq!((p.mob.hurt_time, p.mob.hurt_duration), (10, 10));
        // 回血分支
        h.handle_set_health(Some(&mut level), Some(50), &SetHealthPacket { health: 14 });
        assert_eq!(level.entities[0].mob.health, 14);
        assert_eq!(level.entities[0].mob.last_hurt, 13);
    }

    #[test]
    fn client_network_callback_forwards_time_armor_and_health() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.set_armor(0, Some(&ItemInstance::new(310, 1, 0)));
        level.add_player(me);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            cb.handle_set_time(7, &SetTimePacket { time: 4321 });
            cb.handle_hurt_armor(7, &HurtArmorPacket { dmg: 8 });
            cb.handle_set_health(7, &SetHealthPacket { health: 9 });
        }
        assert_eq!(level.time, 4321);
        assert_eq!(level.entities[0].get_armor(0).aux_value, 2);
        assert_eq!(level.entities[0].mob.health, 9);
        assert!(sink.sent.is_empty(), "三包处理不发送回包");
    }

    #[test]
    fn set_spawn_position_requires_level_local_and_in_range() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        let pkt = SetSpawnPositionPacket {
            entity_id: 0,
            x: 10,
            z: 20,
            y: 70,
        };
        // 源 :797 前置 `if (!level || !minecraft || !minecraft->player) return;`
        h.handle_set_spawn_position(None, Some(50), &pkt);
        assert_eq!(level.shared_spawn_pos(), (128, 64, 128));
        assert_eq!(level.entities[0].respawn_position(), (0, -1, 0));
        h.handle_set_spawn_position(Some(&mut level), None, &pkt);
        assert_eq!(level.shared_spawn_pos(), (128, 64, 128));
        assert_eq!(level.entities[0].respawn_position(), (0, -1, 0));
        // 本机未在 level.entities 中找到 → 无动作
        h.handle_set_spawn_position(Some(&mut level), Some(99), &pkt);
        assert_eq!(level.shared_spawn_pos(), (128, 64, 128));
        // 源 :798 `if (!level->inRange(x, y, z)) return;`
        for bad in [
            SetSpawnPositionPacket {
                entity_id: 0,
                x: -1,
                z: 20,
                y: 70,
            },
            SetSpawnPositionPacket {
                entity_id: 0,
                x: 10,
                z: 20,
                y: 200,
            },
            SetSpawnPositionPacket {
                entity_id: 0,
                x: 10,
                z: 256,
                y: 70,
            },
        ] {
            h.handle_set_spawn_position(Some(&mut level), Some(50), &bad);
            assert_eq!(level.shared_spawn_pos(), (128, 64, 128));
            assert_eq!(level.entities[0].respawn_position(), (0, -1, 0));
        }
        // 命中：setRespawnPosition + levelData.setSpawn
        h.handle_set_spawn_position(Some(&mut level), Some(50), &pkt);
        assert_eq!(level.shared_spawn_pos(), (10, 70, 20));
        assert_eq!(level.entities[0].respawn_position(), (10, 70, 20));
        assert!(level.entities[0].has_respawn_position());
        // 边界 y=0（合法）：has_respawn_position = y >= 0 → true
        h.handle_set_spawn_position(
            Some(&mut level),
            Some(50),
            &SetSpawnPositionPacket {
                entity_id: 0,
                x: 0,
                z: 0,
                y: 0,
            },
        );
        assert_eq!(level.shared_spawn_pos(), (0, 0, 0));
        assert_eq!(level.entities[0].respawn_position(), (0, 0, 0));
        assert!(level.entities[0].has_respawn_position());
    }

    #[test]
    fn client_network_callback_forwards_set_spawn_position() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            cb.handle_set_spawn_position(
                7,
                &SetSpawnPositionPacket {
                    entity_id: 0,
                    x: 10,
                    z: 20,
                    y: 70,
                },
            );
        }
        assert_eq!(level.shared_spawn_pos(), (10, 70, 20));
        assert_eq!(level.entities[0].respawn_position(), (10, 70, 20));
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn handle_adventure_settings_fills_level_settings_by_flags() {
        use crate::packet::adventure_flags;
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        // 源 :910 `if (!level) return;`
        h.handle_adventure_settings(None, &AdventureSettingsPacket { flags: 63 });
        assert!(level.adventure_settings.do_tick_time);
        assert!(!level.adventure_settings.immutable_world);

        // flags=0：全部 false，doTickTime = !isSet(StaticTime) = true
        h.handle_adventure_settings(Some(&mut level), &AdventureSettingsPacket { flags: 0 });
        assert!(level.adventure_settings.do_tick_time);
        assert!(!level.adventure_settings.no_pvp);
        assert!(!level.adventure_settings.immutable_world);
        assert!(!level.adventure_settings.show_name_tags);

        // 单标志逐位（AdventureSettingsPacket.h:48-56）
        h.handle_adventure_settings(
            Some(&mut level),
            &AdventureSettingsPacket {
                flags: adventure_flags::WORLD_IMMUTABLE,
            },
        );
        assert!(level.adventure_settings.immutable_world);
        assert!(!level.adventure_settings.no_pvp);
        assert!(!level.adventure_settings.no_pvm);
        assert!(!level.adventure_settings.no_mvp);
        assert!(level.adventure_settings.do_tick_time);
        assert!(!level.adventure_settings.show_name_tags);

        h.handle_adventure_settings(
            Some(&mut level),
            &AdventureSettingsPacket {
                flags: adventure_flags::NO_PVP,
            },
        );
        assert!(level.adventure_settings.no_pvp);
        assert!(!level.adventure_settings.immutable_world);
        assert!(level.adventure_settings.do_tick_time);

        h.handle_adventure_settings(
            Some(&mut level),
            &AdventureSettingsPacket {
                flags: adventure_flags::NO_PVM,
            },
        );
        assert!(level.adventure_settings.no_pvm);
        assert!(!level.adventure_settings.no_pvp);

        h.handle_adventure_settings(
            Some(&mut level),
            &AdventureSettingsPacket {
                flags: adventure_flags::NO_MVP,
            },
        );
        assert!(level.adventure_settings.no_mvp);
        assert!(!level.adventure_settings.no_pvm);

        h.handle_adventure_settings(
            Some(&mut level),
            &AdventureSettingsPacket {
                flags: adventure_flags::STATIC_TIME,
            },
        );
        assert!(!level.adventure_settings.do_tick_time);
        assert!(!level.adventure_settings.no_mvp);

        h.handle_adventure_settings(
            Some(&mut level),
            &AdventureSettingsPacket {
                flags: adventure_flags::SHOW_NAME_TAGS,
            },
        );
        assert!(level.adventure_settings.show_name_tags);
        assert!(level.adventure_settings.do_tick_time);

        // flags=63：全部置位，StaticTime → doTickTime=false
        h.handle_adventure_settings(Some(&mut level), &AdventureSettingsPacket { flags: 63 });
        assert!(level.adventure_settings.immutable_world);
        assert!(level.adventure_settings.no_pvp);
        assert!(level.adventure_settings.no_pvm);
        assert!(level.adventure_settings.no_mvp);
        assert!(!level.adventure_settings.do_tick_time);
        assert!(level.adventure_settings.show_name_tags);
    }

    #[test]
    fn client_network_callback_forwards_adventure_settings() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.handle_adventure_settings(7, &AdventureSettingsPacket { flags: 63 });
        }
        assert!(level.adventure_settings.immutable_world);
        assert!(!level.adventure_settings.do_tick_time);
        assert!(level.adventure_settings.show_name_tags);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn message_and_chat_append_to_gui_queue_newest_first() {
        let mut h = ClientSideNetworkHandler::new();
        h.handle_message(&MessagePacket {
            message: "Hello".to_string(),
        });
        assert_eq!(h.messages, vec!["Hello".to_string()]);
        h.handle_message(&MessagePacket {
            message: "joined".to_string(),
        });
        h.handle_chat(&ChatPacket {
            message: "world".to_string(),
            is_system: false,
        });
        // 新消息在索引 0；Chat 带 "Client message: " 前缀
        assert_eq!(
            h.messages,
            vec![
                "Client message: world".to_string(),
                "joined".to_string(),
                "Hello".to_string()
            ]
        );
    }

    #[test]
    fn message_queue_caps_at_thirty_dropping_oldest() {
        let mut h = ClientSideNetworkHandler::new();
        for i in 0..31 {
            h.handle_message(&MessagePacket {
                message: format!("m{i}"),
            });
        }
        assert_eq!(h.messages.len(), 30);
        assert_eq!(h.messages[0], "m30");
        assert_eq!(h.messages[29], "m1");
        assert!(!h.messages.iter().any(|s| s == "m0"), "最旧的 m0 被丢弃");
    }

    #[test]
    fn client_network_callback_forwards_message_and_chat() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.handle_message(
                7,
                &MessagePacket {
                    message: "Hi".to_string(),
                },
            );
            cb.handle_chat(
                7,
                &ChatPacket {
                    message: "yo".to_string(),
                    is_system: false,
                },
            );
        }
        assert_eq!(
            handler.messages,
            vec!["Client message: yo".to_string(), "Hi".to_string()]
        );
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn handle_set_entity_data_updates_player_and_mob_only() {
        use mc_world::entity::synched::{DataItem, DataValue};
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.mob.entity_data.set(1, DataValue::Short(300));
        level.add_player(me);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            0.5,
            65.0,
            0.5,
            ItemInstance::new(1, 1, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        let items = vec![
            DataItem::new(1, DataValue::Short(77)),
            DataItem::new(16, DataValue::Byte(5)),
            DataItem::new(99, DataValue::Byte(9)),
        ];
        // 源 :727 `if (!level) return;`
        h.handle_set_entity_data(
            None,
            &SetEntityDataPacket {
                id: 50,
                packed_items: items.clone(),
            },
        );
        assert_eq!(level.entities[0].mob.entity_data.get_short(1), 300);
        // 源 :732-733 未命中
        h.handle_set_entity_data(
            Some(&mut level),
            &SetEntityDataPacket {
                id: 999,
                packed_items: items.clone(),
            },
        );
        assert_eq!(level.entities[0].mob.entity_data.get_short(1), 300);
        // 源 :734-736 ItemEntity getEntityData NULL → 无动作
        h.handle_set_entity_data(
            Some(&mut level),
            &SetEntityDataPacket {
                id: 301,
                packed_items: items.clone(),
            },
        );
        // 命中 Player：已定义 id 更新，未定义 99 忽略
        h.handle_set_entity_data(
            Some(&mut level),
            &SetEntityDataPacket {
                id: 50,
                packed_items: items.clone(),
            },
        );
        assert_eq!(level.entities[0].mob.entity_data.get_short(1), 77);
        assert_eq!(level.entities[0].mob.entity_data.get_byte(16), 5);
        assert_eq!(level.entities[0].mob.entity_data.get_byte(99), 0);
        // 命中 Mob
        h.handle_set_entity_data(
            Some(&mut level),
            &SetEntityDataPacket {
                id: 201,
                packed_items: vec![DataItem::new(0, DataValue::Byte(3))],
            },
        );
        assert_eq!(level.mobs[0].entity_data.get_byte(0), 3);
    }

    #[test]
    fn client_network_callback_forwards_set_entity_data() {
        use mc_world::entity::synched::{DataItem, DataValue};
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.handle_set_entity_data(
                7,
                &SetEntityDataPacket {
                    id: 50,
                    packed_items: vec![DataItem::new(1, DataValue::Short(88))],
                },
            );
        }
        assert_eq!(level.entities[0].mob.entity_data.get_short(1), 88);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn handle_set_entity_motion_updates_velocity_for_known_entities() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            0.5,
            65.0,
            0.5,
            ItemInstance::new(1, 1, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        let pkt = SetEntityMotionPacket {
            id: 50,
            xd: 1.5,
            yd: -0.25,
            zd: 0.75,
        };
        // 源 :742 `if (!level) return;`
        h.handle_set_entity_motion(None, &pkt);
        assert_eq!(level.entities[0].mob.entity.xd, 0.0);
        // 源 :745 未命中
        h.handle_set_entity_motion(
            Some(&mut level),
            &SetEntityMotionPacket {
                id: 999,
                ..pkt.clone()
            },
        );
        assert_eq!(level.entities[0].mob.entity.xd, 0.0);
        // 命中 Player：直接覆盖
        level.entities[0].mob.entity.xd = 9.0;
        h.handle_set_entity_motion(Some(&mut level), &pkt);
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.xd, e.yd, e.zd), (1.5, -0.25, 0.75));
        // Mob
        h.handle_set_entity_motion(
            Some(&mut level),
            &SetEntityMotionPacket {
                id: 201,
                xd: 0.5,
                yd: 0.5,
                zd: -0.5,
            },
        );
        assert_eq!(
            (
                level.mobs[0].entity.xd,
                level.mobs[0].entity.yd,
                level.mobs[0].entity.zd
            ),
            (0.5, 0.5, -0.5)
        );
        // ItemEntity
        h.handle_set_entity_motion(
            Some(&mut level),
            &SetEntityMotionPacket {
                id: 301,
                xd: -1.0,
                yd: 2.0,
                zd: 0.0,
            },
        );
        assert_eq!(
            (
                level.item_entities[0].entity.xd,
                level.item_entities[0].entity.yd,
                level.item_entities[0].entity.zd
            ),
            (-1.0, 2.0, 0.0)
        );
    }

    #[test]
    fn client_network_callback_forwards_set_entity_motion() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.handle_set_entity_motion(
                7,
                &SetEntityMotionPacket {
                    id: 50,
                    xd: 0.5,
                    yd: 0.0,
                    zd: 0.0,
                },
            );
        }
        assert_eq!(level.entities[0].mob.entity.xd, 0.5);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn level_event_all_players_sleeping_sets_local_player_flag() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.sleep_counter = 7;
        level.add_player(me);
        let pkt = LevelEventPacket {
            event_id: ALL_PLAYERS_SLEEPING as i16,
            x: 0,
            y: 0,
            z: 0,
            data: 0,
        };
        // 源 :438 `if (!level) return;`
        h.handle_level_event(None, Some(50), &pkt);
        assert!(!level.entities[0].all_players_sleeping);
        assert_eq!(level.entities[0].sleep_counter, 7);
        // local None → 无动作
        h.handle_level_event(Some(&mut level), None, &pkt);
        assert!(!level.entities[0].all_players_sleeping);
        assert_eq!(level.entities[0].sleep_counter, 7);
        // 非 9800 事件：else 分支（Rust 无 listener）→ 无动作
        h.handle_level_event(
            Some(&mut level),
            Some(50),
            &LevelEventPacket {
                event_id: 1000,
                ..pkt.clone()
            },
        );
        assert!(!level.entities[0].all_players_sleeping);
        assert_eq!(level.entities[0].sleep_counter, 7);
        // 命中：sleepCounter = 0; allPlayersSleeping = true
        h.handle_level_event(Some(&mut level), Some(50), &pkt);
        assert!(level.entities[0].all_players_sleeping);
        assert_eq!(level.entities[0].sleep_counter, 0);
    }

    #[test]
    fn client_network_callback_forwards_level_event() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            cb.handle_level_event(
                7,
                &LevelEventPacket {
                    event_id: ALL_PLAYERS_SLEEPING as i16,
                    x: 0,
                    y: 0,
                    z: 0,
                    data: 0,
                },
            );
        }
        assert!(level.entities[0].all_players_sleeping);
        assert_eq!(level.entities[0].sleep_counter, 0);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn handle_entity_event_dispatches_player_mob_and_ignores_item_and_unknown() {
        use mc_world::entity::mob::entity_event;
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.mob.walk_anim_speed = 0.0;
        me.mob.hurt_time = 0;
        level.add_player(me);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            0.5,
            65.0,
            0.5,
            ItemInstance::new(1, 1, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        let mut rng = Random::new(0);
        let hurt = EntityEventPacket {
            entity_id: 50,
            event_id: entity_event::HURT as u8,
        };
        // 源 :453 `if (!level) return;`
        h.handle_entity_event(None, &hurt, &mut rng);
        assert_eq!(level.entities[0].mob.walk_anim_speed, 0.0);
        // 源 :455-456 未命中实体 → 无动作
        h.handle_entity_event(
            Some(&mut level),
            &EntityEventPacket {
                entity_id: 999,
                event_id: entity_event::HURT as u8,
            },
            &mut rng,
        );
        assert_eq!(level.entities[0].mob.walk_anim_speed, 0.0);
        // 命中玩家 HURT：客户端 hurt(NULL,0) 直接返回，字段重置
        h.handle_entity_event(Some(&mut level), &hurt, &mut rng);
        assert_eq!(level.entities[0].mob.walk_anim_speed, 1.5);
        assert_eq!(level.entities[0].mob.hurt_time, 10);
        assert_eq!(level.entities[0].mob.hurt_duration, 10);
        assert_eq!(level.entities[0].mob.health, 20);
        // 命中 Mob DEATH
        h.handle_entity_event(
            Some(&mut level),
            &EntityEventPacket {
                entity_id: 201,
                event_id: entity_event::DEATH as u8,
            },
            &mut rng,
        );
        assert_eq!(level.mobs[0].health, 0);
        // 命中 ItemEntity：Entity 基类 handleEntityEvent 空 → 无动作
        let before = (
            level.item_entities[0].entity.x,
            level.item_entities[0].entity.y,
            level.item_entities[0].entity.z,
        );
        h.handle_entity_event(
            Some(&mut level),
            &EntityEventPacket {
                entity_id: 301,
                event_id: entity_event::HURT as u8,
            },
            &mut rng,
        );
        assert_eq!(
            (
                level.item_entities[0].entity.x,
                level.item_entities[0].entity.y,
                level.item_entities[0].entity.z
            ),
            before
        );
    }

    #[test]
    fn client_network_callback_forwards_entity_event() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.handle_entity_event(
                7,
                &EntityEventPacket {
                    entity_id: 50,
                    event_id: 2,
                },
            );
        }
        assert_eq!(level.entities[0].mob.walk_anim_speed, 1.5);
        assert_eq!(level.entities[0].mob.hurt_time, 10);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn handle_move_player_and_move_entity_lerp_known_entities() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.mob.entity.x = 1.0;
        me.mob.entity.y = 2.0;
        me.mob.entity.z = 3.0;
        me.mob.entity.x_rot = 10.0;
        me.mob.entity.y_rot = 20.0;
        level.add_player(me);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        zombie.entity.x_rot = 5.0;
        zombie.entity.y_rot = 6.0;
        level.add_mob(zombie);
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            0.5,
            65.0,
            0.5,
            ItemInstance::new(1, 1, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        // 源 :377-378 / :390-391 level 缺失 → no-op
        h.handle_move_player(
            None,
            &MovePlayerPacket {
                entity_id: 50,
                x: 10.0,
                y: 70.0,
                z: 10.0,
                x_rot: 15.0,
                y_rot: 45.0,
            },
        );
        h.handle_move_entity(
            None,
            &MoveEntityPacket {
                entity_id: 201,
                x: 1.0,
                ..Default::default()
            },
        );
        assert_eq!(
            (
                level.entities[0].mob.entity.x,
                level.entities[0].mob.entity.y,
                level.entities[0].mob.entity.z
            ),
            (1.0, 2.0, 3.0)
        );
        // MovePlayer 未命中 → no-op（源 :381-385）
        h.handle_move_player(
            Some(&mut level),
            &MovePlayerPacket {
                entity_id: 999,
                x: 9.0,
                y: 9.0,
                z: 9.0,
                x_rot: 9.0,
                y_rot: 9.0,
            },
        );
        assert_eq!(level.entities[0].mob.entity.x, 1.0);
        // MovePlayer 命中玩家：lerpTo(x, y, z, yRot, xRot, 3)（steps 未使用）
        h.handle_move_player(
            Some(&mut level),
            &MovePlayerPacket {
                entity_id: 50,
                x: 10.0,
                y: 70.0,
                z: -4.0,
                x_rot: 15.0,
                y_rot: 45.0,
            },
        );
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.x, e.y, e.z), (10.0, 70.0, -4.0));
        assert_eq!((e.y_rot, e.x_rot), (45.0, 15.0));
        // MoveEntity has_rot=false：保留目标当前旋转
        h.handle_move_entity(
            Some(&mut level),
            &MoveEntityPacket {
                entity_id: 201,
                x: 7.0,
                y: 80.0,
                z: 8.0,
                x_rot: 100.0,
                y_rot: 200.0,
                has_rot: false,
            },
        );
        let e = &level.mobs[0].entity;
        assert_eq!((e.x, e.y, e.z), (7.0, 80.0, 8.0));
        assert_eq!(
            (e.y_rot, e.x_rot),
            (6.0, 5.0),
            "has_rot=false keeps rotation"
        );
        // MoveEntity has_rot=true：采用包内旋转
        h.handle_move_entity(
            Some(&mut level),
            &MoveEntityPacket {
                entity_id: 201,
                x: 9.0,
                y: 81.0,
                z: 9.0,
                x_rot: 100.0,
                y_rot: 200.0,
                has_rot: true,
            },
        );
        let e = &level.mobs[0].entity;
        assert_eq!((e.y_rot, e.x_rot), (200.0, 100.0));
        // 命中 ItemEntity（统一 getEntity 查找）
        let before_rot = (
            level.item_entities[0].entity.y_rot,
            level.item_entities[0].entity.x_rot,
        );
        h.handle_move_entity(
            Some(&mut level),
            &MoveEntityPacket {
                entity_id: 301,
                x: 2.5,
                y: 66.0,
                z: 3.5,
                x_rot: 1.0,
                y_rot: 2.0,
                has_rot: false,
            },
        );
        let e = &level.item_entities[0].entity;
        assert_eq!((e.x, e.y, e.z), (2.5, 66.0, 3.5));
        assert_eq!((e.y_rot, e.x_rot), before_rot);
    }

    #[test]
    fn client_network_callback_forwards_move_packets() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.handle_move_player(
                7,
                &MovePlayerPacket {
                    entity_id: 50,
                    x: 3.0,
                    y: 64.0,
                    z: 5.0,
                    x_rot: 5.0,
                    y_rot: 25.0,
                },
            );
            cb.handle_move_entity(
                7,
                &MoveEntityPacket {
                    entity_id: 50,
                    x: 4.0,
                    y: 64.0,
                    z: 6.0,
                    x_rot: 6.0,
                    y_rot: 30.0,
                    has_rot: false,
                },
            );
        }
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.x, e.y, e.z), (4.0, 64.0, 6.0));
        assert_eq!(
            (e.y_rot, e.x_rot),
            (25.0, 5.0),
            "has_rot=false keeps rotation from MovePlayer"
        );
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn handle_respawn_moves_and_resets_client_player() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.mob.health = 5;
        me.mob.entity.x = 0.5;
        me.mob.entity.y = 65.0;
        me.mob.entity.z = 0.5;
        me.mob.entity.y_rot = 30.0;
        me.mob.entity.x_rot = 40.0;
        me.mob.entity.xd = 1.0;
        level.add_player(me);
        let pkt = RespawnPacket {
            entity_id: 50,
            x: 10.0,
            y: 70.0,
            z: 20.0,
        };
        // 源 :814 `if (level)`：level 缺失 → no-op
        h.handle_respawn(None, 7, &pkt);
        assert_eq!(level.entities[0].mob.health, 5);
        // 未命中 entity_id → 玩家不变
        h.handle_respawn(
            Some(&mut level),
            7,
            &RespawnPacket {
                entity_id: 999,
                ..pkt.clone()
            },
        );
        assert_eq!(level.entities[0].mob.health, 5);
        // 命中 → common：moveTo(x,y,z,yRot,xRot) → reset() → resetPos(true)
        h.handle_respawn(Some(&mut level), 7, &pkt);
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.x, e.y, e.z), (10.0, 70.0, 20.0));
        assert_eq!(e.y_rot, 30.0, "moveTo uses old yRot");
        assert_eq!(e.x_rot, 0.0, "Entity::resetPos sets xRot=0");
        assert_eq!((e.xd, e.yd, e.zd), (0.0, 0.0, 0.0));
        assert_eq!(level.entities[0].mob.health, 20, "resetPos(true) full heal");
    }

    #[test]
    fn client_network_callback_forwards_respawn() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        let mut me = make_client_test_player(50, "Me");
        me.mob.health = 5;
        level.add_player(me);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.handle_respawn(
                7,
                &RespawnPacket {
                    entity_id: 50,
                    x: 4.0,
                    y: 65.0,
                    z: 6.0,
                },
            );
        }
        let e = &level.entities[0].mob.entity;
        assert_eq!((e.x, e.y, e.z), (4.0, 65.0, 6.0));
        assert_eq!(level.entities[0].mob.health, 20);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn handle_animate_swing_and_wake_up() {
        use mc_world::entity::mob::player::SLEEP_DURATION;
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        level.set_tile_and_data(4, 64, 4, 26, 4); // bed + OCCUPIED, dir 0
        level.set_tile(3, 63, 3, 1);
        let mut me = make_client_test_player(50, "Me");
        me.player_is_sleeping = true;
        me.bed_position = (4, 64, 4);
        me.all_players_sleeping = true;
        me.sleep_counter = 0;
        // PLAYER_SLEEP_FLAG=1 → bit 1（值 2）
        me.mob
            .entity_data
            .set(16, mc_world::entity::synched::DataValue::Byte(2));
        level.add_player(me);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let swing = AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::SWING,
        };
        // 源 :757-758 level 缺失 → no-op
        h.handle_animate(None, &swing, None);
        assert!(!level.entities[0].mob.swinging);
        // 源 :761-763 自身玩家 + Swing → return
        h.handle_animate(Some(&mut level), &swing, Some(50));
        assert!(!level.entities[0].mob.swinging);
        // 源 :765-767 非玩家 / 未命中 → return
        h.handle_animate(
            Some(&mut level),
            &AnimatePacket {
                entity_id: 201,
                action: 1,
            },
            None,
        );
        h.handle_animate(
            Some(&mut level),
            &AnimatePacket {
                entity_id: 999,
                action: 1,
            },
            None,
        );
        assert!(!level.entities[0].mob.swinging);
        // 命中玩家 Swing：swing()（不唤醒）
        h.handle_animate(Some(&mut level), &swing, None);
        assert!(level.entities[0].mob.swinging);
        assert_eq!(level.entities[0].mob.swing_time, -1);
        assert!(level.entities[0].player_is_sleeping, "Swing does not wake");
        // 命中玩家 WAKE_UP：即使 local_player_entity_id==Some(50) 也执行（仅 Swing 过滤）
        level.entities[0].mob.swinging = false;
        let wake = AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::WAKE_UP,
        };
        h.handle_animate(Some(&mut level), &wake, Some(50));
        assert!(!level.entities[0].player_is_sleeping);
        assert!(!level.entities[0].all_players_sleeping);
        assert_eq!(level.entities[0].sleep_counter, SLEEP_DURATION as i16);
        assert_eq!(level.get_data(4, 64, 4), 0, "bed occupied bit cleared");
        assert_eq!(
            (
                level.entities[0].mob.entity.x,
                level.entities[0].mob.entity.y,
                level.entities[0].mob.entity.z
            ),
            (3.5, 64.0 + 1.62 + 0.1, 3.5)
        );
        // 未知 action → 无动作
        level.entities[0].player_is_sleeping = true;
        let counter = level.entities[0].sleep_counter;
        h.handle_animate(
            Some(&mut level),
            &AnimatePacket {
                entity_id: 50,
                action: 99,
            },
            None,
        );
        assert!(level.entities[0].player_is_sleeping);
        assert_eq!(level.entities[0].sleep_counter, counter);
    }

    #[test]
    fn client_network_callback_forwards_animate() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        let swing = AnimatePacket {
            entity_id: 50,
            action: AnimatePacket::SWING,
        };
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            cb.handle_animate(7, &swing);
        }
        // 自身玩家 Swing 被过滤
        assert!(!level.entities[0].mob.swinging);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.handle_animate(7, &swing);
        }
        assert!(level.entities[0].mob.swinging);
        assert_eq!(level.entities[0].mob.swing_time, -1);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn client_player_equipment_and_armor_update_remote_player() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        level.add_player(make_client_test_player(51, "Alex"));
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let eq = PlayerEquipmentPacket {
            entity_id: 51,
            item_id: 264,
            item_aux_value: 3,
        };
        // 源 :655-656 level 缺失 -> no-op
        h.handle_player_equipment(None, None, &eq);
        assert!(level.entities[1].inventory.get_selected().is_none());
        // 未命中 / 非玩家（mob 201）-> no-op
        h.handle_player_equipment(
            Some(&mut level),
            None,
            &PlayerEquipmentPacket {
                entity_id: 999,
                ..eq.clone()
            },
        );
        h.handle_player_equipment(
            Some(&mut level),
            None,
            &PlayerEquipmentPacket {
                entity_id: 201,
                ..eq.clone()
            },
        );
        assert!(level.entities[1].inventory.get_selected().is_none());
        // 本机玩家（local_player_entity_id == entity_id）-> 忽略
        h.handle_player_equipment(Some(&mut level), Some(51), &eq);
        assert!(level.entities[1].inventory.get_selected().is_none());
        // 远程玩家：槽 9 = (itemId, 63, aux)，moveToSelectedSlot(9,true) 链接 selected
        h.handle_player_equipment(Some(&mut level), Some(50), &eq);
        assert_eq!(
            level.entities[1].inventory.base.get_item(9),
            Some(ItemInstance::new(264, 63, 3))
        );
        assert_eq!(
            level.entities[1].inventory.get_selected(),
            Some(ItemInstance::new(264, 63, 3))
        );
        // itemId == 0 -> clearSlot(9)
        h.handle_player_equipment(
            Some(&mut level),
            Some(50),
            &PlayerEquipmentPacket {
                entity_id: 51,
                item_id: 0,
                item_aux_value: 0,
            },
        );
        assert_eq!(level.entities[1].inventory.base.get_item(9), None);
        // Armor：level 缺失/未命中/本机 -> 不变；远程 -> fillIn
        let armor = PlayerArmorEquipmentPacket {
            entity_id: 51,
            head: 54,
            torso: -1,
            legs: -1,
            feet: 9,
        };
        h.handle_player_armor_equipment(None, None, &armor);
        assert!(level.entities[1].get_armor(0).is_null());
        h.handle_player_armor_equipment(
            Some(&mut level),
            None,
            &PlayerArmorEquipmentPacket {
                entity_id: 999,
                ..armor.clone()
            },
        );
        h.handle_player_armor_equipment(Some(&mut level), Some(51), &armor);
        assert!(level.entities[1].get_armor(0).is_null());
        h.handle_player_armor_equipment(Some(&mut level), Some(50), &armor);
        assert_eq!(level.entities[1].get_armor(0), ItemInstance::new(310, 1, 0));
        assert!(level.entities[1].get_armor(1).is_null());
        assert!(level.entities[1].get_armor(2).is_null());
        assert_eq!(level.entities[1].get_armor(3), ItemInstance::new(265, 1, 0));
    }

    #[test]
    fn client_remove_entity_marks_or_removes_entities() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut p1 = make_client_test_player(50, "Me");
        p1.mob.entity.set_pos(2.5, 65.0, 2.5);
        level.add_player(p1);
        let mut p2 = make_client_test_player(51, "Alex");
        p2.mob.entity.set_pos(4.5, 65.0, 4.5);
        p2.mob.entity.really_remove_if_player = true;
        level.add_player(p2);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            0.5,
            65.0,
            0.5,
            ItemInstance::new(1, 1, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        // level 缺失 -> no-op
        h.handle_remove_entity(None, &RemoveEntityPacket { entity_id: 201 });
        assert!(!level.mobs[0].entity.removed);
        // 未命中 -> 无变化
        h.handle_remove_entity(Some(&mut level), &RemoveEntityPacket { entity_id: 999 });
        // 普通玩家（really_remove_if_player=false）-> removed=true，仍在列表
        h.handle_remove_entity(Some(&mut level), &RemoveEntityPacket { entity_id: 50 });
        assert!(level
            .entities
            .iter()
            .any(|p| p.mob.entity.entity_id == 50 && p.mob.entity.removed));
        // mob / item -> removed=true
        h.handle_remove_entity(Some(&mut level), &RemoveEntityPacket { entity_id: 201 });
        assert!(level.mobs[0].entity.removed);
        h.handle_remove_entity(Some(&mut level), &RemoveEntityPacket { entity_id: 301 });
        assert!(level.item_entities[0].entity.removed);
        // really_remove_if_player=true 的玩家 -> 从 players 列表移除 + 区块实体段条目移除
        let before = level.chunks.get(&(0, 0)).unwrap().entities.count_entities();
        h.handle_remove_entity(Some(&mut level), &RemoveEntityPacket { entity_id: 51 });
        assert!(!level.entities.iter().any(|p| p.mob.entity.entity_id == 51));
        let after = level.chunks.get(&(0, 0)).unwrap().entities.count_entities();
        assert_eq!(after, before - 1);
    }

    #[test]
    fn client_network_callback_forwards_equipment_and_remove_entity() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        level.add_player(make_client_test_player(51, "Alex"));
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        level.add_mob(zombie);
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            cb.handle_player_equipment(
                7,
                &PlayerEquipmentPacket {
                    entity_id: 51,
                    item_id: 264,
                    item_aux_value: 1,
                },
            );
            cb.handle_player_armor_equipment(
                7,
                &PlayerArmorEquipmentPacket {
                    entity_id: 51,
                    head: 54,
                    torso: -1,
                    legs: -1,
                    feet: -1,
                },
            );
            cb.handle_remove_entity(7, &RemoveEntityPacket { entity_id: 201 });
        }
        assert_eq!(
            level.entities[1].inventory.get_selected(),
            Some(ItemInstance::new(264, 63, 1))
        );
        assert_eq!(level.entities[1].get_armor(0), ItemInstance::new(310, 1, 0));
        assert!(level.mobs[0].entity.removed);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn client_add_item_entity_spawns_item_with_quantized_velocity() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let pkt = AddItemEntityPacket {
            id: 301,
            item_id: 264,
            item_count: 2,
            aux_value: 5,
            x: 1.0,
            y: 65.0,
            z: 2.0,
            xa: 64,
            ya: 32,
            za: -64,
        };
        let mut rng = Random::new(0);
        // level 缺失 -> no-op
        h.handle_add_item_entity(None, &pkt, &mut rng);
        assert!(level.item_entities.is_empty());
        h.handle_add_item_entity(Some(&mut level), &pkt, &mut rng);
        assert_eq!(level.item_entities.len(), 1);
        let e = &level.item_entities[0];
        assert_eq!((e.item.id, e.item.count, e.item.aux_value), (264, 2, 5));
        assert_eq!(e.entity.entity_id, 301);
        assert_eq!((e.entity.x, e.entity.y, e.entity.z), (1.0, 65.0, 2.0));
        assert_eq!(
            (e.entity.xd, e.entity.yd, e.entity.zd),
            (0.5, 0.25, -0.5),
            "quantized velocity xa/ya/za / 128"
        );
        assert_eq!(e.throw_time, 0);
    }

    #[test]
    fn client_take_item_entity_adds_or_drops_for_local_player() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            1.0,
            65.0,
            2.0,
            ItemInstance::new(264, 2, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        let mut sink = RecordSink { sent: Vec::new() };
        let pkt = TakeItemEntityPacket {
            item_id: 301,
            player_id: 50,
        };
        // level 缺失 -> no-op
        h.handle_take_item_entity(None, Some(50), &pkt, &mut sink);
        assert!(sink.sent.is_empty());
        // item 未命中 -> no-op
        h.handle_take_item_entity(
            Some(&mut level),
            Some(50),
            &TakeItemEntityPacket {
                item_id: 999,
                ..pkt.clone()
            },
            &mut sink,
        );
        assert!(sink.sent.is_empty());
        // local_player 缺失 -> 不入包/不重掷（差异：源 minecraft->player 无判空守卫）
        h.handle_take_item_entity(Some(&mut level), None, &pkt, &mut sink);
        assert!(sink.sent.is_empty());
        // item null -> return
        level.item_entities[0].item = ItemInstance::null();
        h.handle_take_item_entity(Some(&mut level), Some(50), &pkt, &mut sink);
        assert!(sink.sent.is_empty());
        level.item_entities[0].item = ItemInstance::new(264, 2, 0);
        // 有空位：inventory.add 成功 -> 不发送 DropItem
        level.entities[0].inventory.base.clear_inventory();
        h.handle_take_item_entity(Some(&mut level), Some(50), &pkt, &mut sink);
        assert!(sink.sent.is_empty(), "added without drop");
        assert!(level.entities[0]
            .inventory
            .base
            .items
            .iter()
            .flatten()
            .any(|it| it.id == 264 && it.count == 2));
        // 背包满：add 失败 -> 发送 DropItemPacket(playerId=50, item=264×2)
        for slot in level.entities[0].inventory.base.items.iter_mut() {
            *slot = Some(ItemInstance::new(1, 64, 0));
        }
        h.handle_take_item_entity(Some(&mut level), Some(50), &pkt, &mut sink);
        assert_eq!(
            sink.sent,
            vec![Packet::DropItem(DropItemPacket {
                entity_id: 50,
                drop_type: 0,
                item: ItemInstance::new(264, 2, 0),
            })]
        );
        // 非本机玩家（local 50 != player_id 51）-> 不入包/不重掷
        sink.sent.clear();
        h.handle_take_item_entity(
            Some(&mut level),
            Some(50),
            &TakeItemEntityPacket {
                item_id: 301,
                player_id: 51,
            },
            &mut sink,
        );
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn client_network_callback_forwards_add_and_take_item_entity() {
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        level.add_player(make_client_test_player(50, "Me"));
        level.entities[0].inventory.base.clear_inventory();
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.local_player_entity_id = Some(50);
            cb.level = Some(&mut level);
            cb.handle_add_item_entity(
                7,
                &AddItemEntityPacket {
                    id: 301,
                    item_id: 264,
                    item_count: 2,
                    aux_value: 0,
                    x: 1.0,
                    y: 65.0,
                    z: 2.0,
                    xa: 64,
                    ya: 0,
                    za: 0,
                },
            );
            cb.handle_take_item_entity(
                7,
                &TakeItemEntityPacket {
                    item_id: 301,
                    player_id: 50,
                },
            );
        }
        assert_eq!(level.item_entities.len(), 1);
        assert_eq!(level.item_entities[0].entity.entity_id, 301);
        assert!(level.entities[0]
            .inventory
            .base
            .items
            .iter()
            .flatten()
            .any(|it| it.id == 264 && it.count == 2));
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn client_add_mob_spawns_mob_by_type_and_assigns_data() {
        use mc_world::entity::mob::kinds::mob_types;
        use mc_world::entity::synched::{DataItem, DataValue};
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut rng = Random::new(4);
        // level 缺失 -> no-op
        h.handle_add_mob(
            None,
            &AddMobPacket {
                entity_id: 201,
                type_: mob_types::ZOMBIE,
                ..Default::default()
            },
            &mut rng,
        );
        assert!(level.mobs.is_empty());
        // type == 0 -> no-op
        h.handle_add_mob(
            Some(&mut level),
            &AddMobPacket {
                entity_id: 201,
                type_: 0,
                ..Default::default()
            },
            &mut rng,
        );
        assert!(level.mobs.is_empty());
        // unknown type -> no-op
        h.handle_add_mob(
            Some(&mut level),
            &AddMobPacket {
                entity_id: 201,
                type_: 99,
                ..Default::default()
            },
            &mut rng,
        );
        assert!(level.mobs.is_empty());
        // zombie
        let pkt = AddMobPacket {
            entity_id: 201,
            type_: mob_types::ZOMBIE,
            x: 7.0,
            y: 65.0,
            z: 8.0,
            x_rot: 10.0,
            y_rot: 20.0,
            entity_data: Default::default(),
            unpack: vec![DataItem::new(1, DataValue::Short(123))],
        };
        h.handle_add_mob(Some(&mut level), &pkt, &mut rng);
        assert_eq!(level.mobs.len(), 1);
        let m = &level.mobs[0];
        assert_eq!(m.entity.entity_type, mob_types::ZOMBIE);
        assert_eq!(m.entity.entity_id, 201);
        assert_eq!((m.entity.x, m.entity.y, m.entity.z), (7.0, 65.0, 8.0));
        assert_eq!((m.entity.y_rot, m.entity.x_rot), (20.0, 10.0));
        assert_eq!(m.entity_data.get_short(1), 123);
        assert_eq!(m.health, 12, "Zombie max health");
        // spider dispatch (another type)
        h.handle_add_mob(
            Some(&mut level),
            &AddMobPacket {
                entity_id: 202,
                type_: mob_types::SPIDER,
                ..pkt.clone()
            },
            &mut rng,
        );
        assert_eq!(level.mobs.len(), 2);
        assert_eq!(level.mobs[1].entity.entity_type, mob_types::SPIDER);
        assert_eq!(level.mobs[1].health, 8);
    }

    #[test]
    fn client_add_player_creates_player_inventory_and_message() {
        use mc_world::entity::synched::{DataItem, DataValue};
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut rng = Random::new(5);
        let pkt = AddPlayerPacket {
            owner: 77,
            name: "Alex".to_string(),
            entity_id: 51,
            x: 4.0,
            y: 66.0,
            z: 5.0,
            x_rot: 10.0,
            y_rot: 30.0,
            carried_item_id: 264,
            carried_item_aux_value: 3,
            entity_data: Default::default(),
            unpack: vec![DataItem::new(16, DataValue::Byte(2))],
        };
        // level 缺失 -> no-op
        h.handle_add_player(None, &pkt, false, &mut rng);
        assert!(level.entities.is_empty());
        assert!(h.messages.is_empty());
        h.handle_add_player(Some(&mut level), &pkt, false, &mut rng);
        assert_eq!(level.entities.len(), 1);
        let p = &level.entities[0];
        assert_eq!(p.name, "Alex");
        assert_eq!(p.owner, 77);
        assert_eq!(p.mob.entity.entity_id, 51);
        assert_eq!(
            (p.mob.entity.x, p.mob.entity.y, p.mob.entity.z),
            (4.0, 66.0, 5.0)
        );
        assert_eq!((p.mob.entity.y_rot, p.mob.entity.x_rot), (30.0, 10.0));
        assert_eq!(p.mob.entity_data.get_byte(16), 2);
        assert_eq!(
            p.inventory.base.get_item(9),
            Some(ItemInstance::new(264, 1, 3))
        );
        assert_eq!(
            p.inventory.get_selected(),
            Some(ItemInstance::new(264, 1, 3))
        );
        assert!(!p.abilities.mayfly);
        assert!(!p.abilities.instabuild);
        assert!(!p.abilities.invulnerable);
        assert_eq!(h.messages[0], "Alex joined the game");
        // carriedItemId == 0 -> clearSlot(9) & get_selected None; creative -> initAbilities flags
        let pkt2 = AddPlayerPacket {
            entity_id: 52,
            name: "Bob".to_string(),
            owner: 78,
            carried_item_id: 0,
            carried_item_aux_value: 0,
            ..pkt
        };
        h.handle_add_player(Some(&mut level), &pkt2, true, &mut rng);
        let p2 = &level.entities[1];
        assert_eq!(p2.inventory.base.get_item(9), None);
        assert_eq!(p2.inventory.get_selected(), None);
        assert!(p2.abilities.mayfly && p2.abilities.instabuild && p2.abilities.invulnerable);
        assert_eq!(h.messages[0], "Bob joined the game");
    }

    #[test]
    fn client_network_callback_forwards_add_mob_and_add_player() {
        use mc_world::entity::mob::kinds::mob_types;
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.level = Some(&mut level);
            cb.is_creative = true;
            cb.handle_add_mob(
                7,
                &AddMobPacket {
                    entity_id: 201,
                    type_: mob_types::ZOMBIE,
                    x: 1.0,
                    y: 65.0,
                    z: 2.0,
                    ..Default::default()
                },
            );
            cb.handle_add_player(
                7,
                &AddPlayerPacket {
                    owner: 77,
                    name: "Alex".to_string(),
                    entity_id: 51,
                    x: 4.0,
                    y: 66.0,
                    z: 5.0,
                    x_rot: 0.0,
                    y_rot: 0.0,
                    carried_item_id: 264,
                    carried_item_aux_value: 1,
                    entity_data: Default::default(),
                    unpack: Vec::new(),
                },
            );
        }
        assert_eq!(level.mobs.len(), 1);
        assert_eq!(level.entities.len(), 1);
        let p = &level.entities[0];
        assert_eq!(p.name, "Alex");
        assert_eq!(
            p.inventory.get_selected(),
            Some(ItemInstance::new(264, 1, 1))
        );
        assert!(p.abilities.mayfly, "is_creative forwarded");
        assert_eq!(handler.messages[0], "Alex joined the game");
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn client_start_game_creates_local_player_and_configures_level() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let before_gv = level.generator_version;
        let mut rng = Random::new(6);
        let pkt = StartGamePacket {
            level_seed: 1234,
            level_generator_version: 7,
            game_type: 1, // Survival
            entity_id: 50,
            x: 4.0,
            y: 66.0,
            z: 5.0,
        };
        // 源 :139 level 缺失 -> no-op
        h.handle_start_game(None, &pkt, 2002, &mut rng);
        let mut rng2 = Random::new(6);
        h.handle_start_game(Some(&mut level), &pkt, 2002, &mut rng2);
        assert!(level.is_client_side);
        assert_eq!(level.seed, 1234);
        assert_eq!(
            level.generator_version, before_gv,
            "源以 SharedConstants::StorageVersion 构造，不覆盖注入 Level 现值"
        );
        assert_eq!(level.entities.len(), 1);
        let p = &level.entities[0];
        assert_eq!(p.owner, 2002, "rakPeer->GetMyGUID()");
        assert_eq!(p.mob.entity.entity_id, 50);
        assert_eq!(
            (p.mob.entity.x, p.mob.entity.y, p.mob.entity.z),
            (4.0, 66.0, 5.0)
        );
        assert_eq!(p.mob.entity.x_rot, 0.0, "resetPos(false) clears xRot");
        assert!(!p.abilities.mayfly && !p.abilities.invulnerable);
        // creative game_type=2 -> GameMode::init_abilities flags
        let pkt2 = StartGamePacket {
            game_type: 2,
            entity_id: 51,
            ..pkt
        };
        h.handle_start_game(Some(&mut level), &pkt2, 2002, &mut rng2);
        assert!(level.entities[1].abilities.mayfly && level.entities[1].abilities.instabuild);
        assert_eq!(level.entities[1].owner, 2002);
    }

    #[test]
    fn client_add_entity_supports_item_entity_and_skips_unported_types() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut rng = Random::new(7);
        // level 缺失 -> no-op
        h.handle_add_entity(
            None,
            &AddEntityPacket {
                entity_id: 301,
                type_: 64,
                ..Default::default()
            },
            &mut rng,
        );
        assert!(level.item_entities.is_empty());
        // 未移植类型（IdFallingTile=66）-> return（差异）
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 301,
                type_: 66,
                ..Default::default()
            },
            &mut rng,
        );
        assert!(level.item_entities.is_empty());
        // IdItemEntity(64) 无 movement data（data=0）: 速度清零
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 301,
                type_: 64,
                x: 1.0,
                y: 65.0,
                z: 2.0,
                ..Default::default()
            },
            &mut rng,
        );
        assert_eq!(level.item_entities.len(), 1);
        let e = &level.item_entities[0];
        assert_eq!(e.entity.entity_id, 301);
        assert_eq!((e.entity.x, e.entity.y, e.entity.z), (1.0, 65.0, 2.0));
        assert_eq!((e.entity.xd, e.entity.yd, e.entity.zd), (0.0, 0.0, 0.0));
        assert!(e.item.is_null());
        // 有 movement data（data>0）: lerp_motion
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 302,
                type_: 64,
                x: 3.0,
                y: 65.0,
                z: 4.0,
                xd: 0.25,
                yd: 0.5,
                zd: -0.25,
                data: 1,
            },
            &mut rng,
        );
        assert_eq!(level.item_entities.len(), 2);
        let e2 = &level.item_entities[1];
        assert_eq!(
            (e2.entity.xd, e2.entity.yd, e2.entity.zd),
            (0.25, 0.5, -0.25)
        );
        assert_eq!((e2.entity.x, e2.entity.y, e2.entity.z), (3.0, 65.0, 4.0));
    }

    #[test]
    fn client_add_entity_primed_tnt_uses_default_ctor_and_movement() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut rng = Random::new(0);
        // level 缺失 -> no-op
        h.handle_add_entity(
            None,
            &AddEntityPacket {
                entity_id: 900,
                type_: 65,
                ..Default::default()
            },
            &mut rng,
        );
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 900,
                type_: 65,
                x: 2.5,
                y: 64.5,
                z: 3.5,
                ..Default::default()
            },
            &mut rng,
        );
        assert_eq!(level.primed_tnts.len(), 1);
        let t = &level.primed_tnts[0];
        assert_eq!(t.entity.entity_type, 65);
        assert_eq!(t.entity.entity_id, 900);
        assert_eq!(t.life, 80, "默认构造 life=80");
        assert_eq!((t.entity.x, t.entity.y, t.entity.z), (2.5, 64.5, 3.5));
        assert_eq!((t.entity.xd, t.entity.yd, t.entity.zd), (0.0, 0.0, 0.0));
        // 有 movement data → lerp_motion
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 901,
                type_: 65,
                x: 1.0,
                y: 64.0,
                z: 1.0,
                xd: 0.1,
                yd: 0.2,
                zd: -0.1,
                data: 1,
            },
            &mut rng,
        );
        assert_eq!(level.primed_tnts.len(), 2);
        let t2 = &level.primed_tnts[1];
        assert_eq!((t2.entity.xd, t2.entity.yd, t2.entity.zd), (0.1, 0.2, -0.1));
        // RemoveEntityPacket → Level::remove_entity 置 removed（含 primed_tnts 分支）
        h.handle_remove_entity(Some(&mut level), &RemoveEntityPacket { entity_id: 900 });
        assert!(level.primed_tnts[0].entity.removed);
        assert!(!level.primed_tnts[1].entity.removed);
    }

    #[test]
    fn client_add_entity_falling_tile_decodes_negative_data() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut rng = Random::new(0);
        // tile=12, data=3 → 源编码 -(12 | (3<<16))
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 930,
                type_: 66,
                x: 8.5,
                y: 70.5,
                z: 8.5,
                data: -(12 | (3 << 16)),
                ..Default::default()
            },
            &mut rng,
        );
        assert_eq!(level.falling_tiles.len(), 1);
        let ft = &level.falling_tiles[0];
        assert_eq!(ft.entity.entity_type, 66);
        assert_eq!(ft.entity.entity_id, 930);
        assert_eq!((ft.tile, ft.data, ft.time), (12, 3, 0));
        assert_eq!((ft.entity.x, ft.entity.y, ft.entity.z), (8.5, 70.5, 8.5));
        assert_eq!((ft.entity.xd, ft.entity.yd, ft.entity.zd), (0.0, 0.0, 0.0));
        // 负 data → hasMovementData false；另一组 tile/data
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 931,
                type_: 66,
                data: -(13 | (15 << 16)),
                ..Default::default()
            },
            &mut rng,
        );
        assert_eq!(level.falling_tiles.len(), 2);
        assert_eq!(level.falling_tiles[1].tile, 13);
        assert_eq!(level.falling_tiles[1].data, 15);
        // RemoveEntityPacket → Level::remove_entity 置 removed（含 falling_tiles 分支）
        h.handle_remove_entity(Some(&mut level), &RemoveEntityPacket { entity_id: 930 });
        assert!(level.falling_tiles[0].entity.removed);
        assert!(!level.falling_tiles[1].entity.removed);
    }

    #[test]
    fn client_remove_player_filters_local_owner_and_removes_by_id_or_owner() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        let mut me = make_client_test_player(50, "Me");
        me.owner = 2002;
        me.mob.entity.set_pos(2.5, 65.0, 2.5);
        level.add_player(me);
        let mut other = make_client_test_player(51, "Alex");
        other.owner = 3003;
        other.mob.entity.set_pos(4.5, 65.0, 4.5);
        level.add_player(other);
        // level 缺失 -> no-op
        h.handle_remove_player(
            None,
            3003,
            Some(50),
            &RemovePlayerPacket {
                entity_id: 51,
                owner: 3003,
            },
        );
        assert!(level.entities.iter().any(|p| p.mob.entity.entity_id == 51));
        // source == local player owner -> return（不移除）
        h.handle_remove_player(
            Some(&mut level),
            2002,
            Some(50),
            &RemovePlayerPacket {
                entity_id: 51,
                owner: 3003,
            },
        );
        assert!(level.entities.iter().any(|p| p.mob.entity.entity_id == 51));
        // 按 entityId 命中 -> reallyRemoveIfPlayer=true + remove_entity（从 entities 移除）
        h.handle_remove_player(
            Some(&mut level),
            3003,
            Some(50),
            &RemovePlayerPacket {
                entity_id: 51,
                owner: 9999,
            },
        );
        assert!(!level.entities.iter().any(|p| p.mob.entity.entity_id == 51));
        // entityId=-1 时回退 owner 查找
        let mut by_owner = make_client_test_player(52, "Bob");
        by_owner.owner = 4004;
        level.add_player(by_owner);
        h.handle_remove_player(
            Some(&mut level),
            3003,
            Some(50),
            &RemovePlayerPacket {
                entity_id: -1,
                owner: 4004,
            },
        );
        assert!(!level.entities.iter().any(|p| p.mob.entity.entity_id == 52));
        // entityId 未命中 -> owner 回退命中
        let mut fallback = make_client_test_player(53, "Cid");
        fallback.owner = 5005;
        level.add_player(fallback);
        h.handle_remove_player(
            Some(&mut level),
            3003,
            Some(50),
            &RemovePlayerPacket {
                entity_id: 999,
                owner: 5005,
            },
        );
        assert!(!level.entities.iter().any(|p| p.mob.entity.entity_id == 53));
    }

    #[test]
    fn client_interact_attack_marks_item_and_skips_client_mob_hurt() {
        use crate::packet::interact;
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut a = make_client_test_player(50, "Me");
        a.mob.entity.x = 2.0;
        a.mob.entity.y = 65.0;
        a.mob.entity.z = 2.0;
        level.add_player(a);
        let mut zombie = mc_world::entity::mob::kinds::spawn_zombie(
            &EntityIdCounter::new(),
            &mut Random::new(3),
        );
        zombie.entity.entity_id = 201;
        zombie.entity.x = 7.0;
        zombie.entity.z = 8.0;
        level.add_mob(zombie);
        let mut item_e = mc_world::entity::Entity::new(&EntityIdCounter::new());
        item_e.entity_id = 301;
        let it = mc_world::entity::item::ItemEntity::new_at(
            item_e,
            1.0,
            65.0,
            2.0,
            ItemInstance::new(1, 1, 0),
            &mut Random::new(3),
        );
        level.item_entities.push(it);
        let mut rng = Random::new(8);
        let attack_mob = InteractPacket {
            action: interact::ATTACK,
            source_id: 50,
            target_id: 201,
        };
        // level 缺失 / src 非玩家 / target 未命中 -> no-op
        h.handle_interact(None, &attack_mob, &mut rng);
        h.handle_interact(
            Some(&mut level),
            &InteractPacket {
                source_id: 201,
                ..attack_mob.clone()
            },
            &mut rng,
        );
        h.handle_interact(
            Some(&mut level),
            &InteractPacket {
                target_id: 999,
                ..attack_mob.clone()
            },
            &mut rng,
        );
        assert_eq!(level.mobs[0].health, 12);
        // 客户端 Attack mob: 无 swing、mob health 不变（Mob::hurt isClientSide→false）、无 hurt 标记
        h.handle_interact(Some(&mut level), &attack_mob, &mut rng);
        assert!(
            !level.entities[0].mob.swinging,
            "client interact has no swing"
        );
        assert_eq!(level.mobs[0].health, 12);
        assert_eq!(level.mobs[0].invulnerable_time, 0);
        // Attack ItemEntity: Entity::hurt 仅 markHurt
        let attack_item = InteractPacket {
            action: interact::ATTACK,
            source_id: 50,
            target_id: 301,
        };
        h.handle_interact(Some(&mut level), &attack_item, &mut rng);
        assert!(level.item_entities[0].entity.hurt_marked);
        // noPvM 对 item 不适用 -> item 仍 hurt；对 mob 守卫
        level.adventure_settings.no_pvm = true;
        level.item_entities[0].entity.hurt_marked = false;
        h.handle_interact(Some(&mut level), &attack_item, &mut rng);
        assert!(level.item_entities[0].entity.hurt_marked);
        h.handle_interact(Some(&mut level), &attack_mob, &mut rng);
        assert_eq!(level.mobs[0].health, 12);
        // Interact action: 无动作（entity->interact/item->interactEnemy 未移植）
        level.adventure_settings.no_pvm = false;
        h.handle_interact(
            Some(&mut level),
            &InteractPacket {
                action: interact::INTERACT,
                source_id: 50,
                target_id: 201,
            },
            &mut rng,
        );
        assert_eq!(level.mobs[0].health, 12);
    }

    #[test]
    fn client_container_set_content_sets_local_inventory_slots() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let me = make_client_test_player(50, "Me");
        level.add_player(me);
        level.entities[0].inventory.base.clear_inventory();
        let pkt = ContainerSetContentPacket {
            container_id: 0,
            items: vec![ItemInstance::new(264, 2, 0), ItemInstance::new(265, 7, 3)],
        };
        // local 缺失 -> no-op
        h.handle_container_set_content(Some(&mut level), None, &pkt);
        assert!(level.entities[0].inventory.base.get_item(9).is_none());
        // level 缺失 -> no-op（差异：源仅用 minecraft->player 指针）
        h.handle_container_set_content(None, Some(50), &pkt);
        assert!(level.entities[0].inventory.base.get_item(9).is_none());
        // 命中: 槽 9=264×2、槽 10=265×7 aux3
        h.handle_container_set_content(Some(&mut level), Some(50), &pkt);
        assert_eq!(
            level.entities[0].inventory.base.get_item(9),
            Some(ItemInstance::new(264, 2, 0))
        );
        assert_eq!(
            level.entities[0].inventory.base.get_item(10),
            Some(ItemInstance::new(265, 7, 3))
        );
        // containerId != 0 -> containerMenu 未移植 -> no-op（差异）
        let before = level.entities[0].inventory.base.get_item(9);
        h.handle_container_set_content(
            Some(&mut level),
            Some(50),
            &ContainerSetContentPacket {
                container_id: 1,
                items: vec![ItemInstance::new(1, 1, 0)],
            },
        );
        assert_eq!(level.entities[0].inventory.base.get_item(9), before);
    }

    #[test]
    fn client_noop_handlers_guard_without_side_effects() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        // 各包默认构造（最小输入）
        h.handle_add_painting(None, &AddPaintingPacket::default());
        h.handle_add_painting(Some(&mut level), &AddPaintingPacket::default());
        h.handle_explode(None, &ExplodePacket::default());
        h.handle_explode(Some(&mut level), &ExplodePacket::default());
        h.handle_tile_event(None, &TileEventPacket::default());
        h.handle_tile_event(Some(&mut level), &TileEventPacket::default());
        h.handle_use_item(&UseItemPacket::default());
        h.handle_container_open(None, None, &ContainerOpenPacket::default());
        h.handle_container_open(Some(&mut level), Some(50), &ContainerOpenPacket::default());
        h.handle_container_close(&ContainerClosePacket::default());
        h.handle_container_set_slot(None, &ContainerSetSlotPacket::default());
        h.handle_container_set_slot(Some(50), &ContainerSetSlotPacket::default());
        h.handle_container_set_data(None, &ContainerSetDataPacket::default());
        h.handle_container_set_data(Some(50), &ContainerSetDataPacket::default());
        h.handle_sign_update(None, &SignUpdatePacket::default());
        h.handle_sign_update(Some(&mut level), &SignUpdatePacket::default());
        assert!(level.entities.is_empty());
        assert!(level.mobs.is_empty());
        assert!(level.item_entities.is_empty());
    }

    #[test]
    fn client_network_callback_forwards_remaining_handlers() {
        use crate::packet::interact;
        let mut handler = ClientSideNetworkHandler::new();
        let mut sink = RecordSink { sent: Vec::new() };
        let mut level = Level::new();
        {
            let mut cb = ClientNetworkCallback::new(&mut handler, &mut sink, "Me");
            cb.my_guid = 2002;
            cb.level = Some(&mut level);
            cb.local_player_entity_id = Some(50);
            cb.handle_start_game(
                7,
                &StartGamePacket {
                    level_seed: 99,
                    level_generator_version: 0,
                    game_type: 1,
                    entity_id: 50,
                    x: 4.0,
                    y: 66.0,
                    z: 5.0,
                },
            );
            cb.handle_add_entity(
                7,
                &AddEntityPacket {
                    entity_id: 301,
                    type_: 64,
                    x: 1.0,
                    y: 65.0,
                    z: 2.0,
                    xd: 0.5,
                    yd: 0.0,
                    zd: 0.0,
                    data: 1,
                },
            );
            cb.handle_container_set_content(
                7,
                &ContainerSetContentPacket {
                    container_id: 0,
                    items: vec![ItemInstance::new(264, 2, 0)],
                },
            );
            cb.handle_interact(
                7,
                &InteractPacket {
                    action: interact::ATTACK,
                    source_id: 50,
                    target_id: 301,
                },
            );
        }
        assert!(level.is_client_side);
        assert_eq!(level.entities.len(), 1);
        assert_eq!(level.entities[0].owner, 2002);
        assert_eq!(level.item_entities.len(), 1);
        assert_eq!(
            level.entities[0].inventory.base.get_item(9),
            Some(ItemInstance::new(264, 2, 0))
        );
        assert!(level.item_entities[0].entity.hurt_marked);
        assert!(sink.sent.is_empty());
    }

    #[test]
    fn client_sign_update_and_tile_event_apply_to_tile_entities() {
        use mc_world::storage::entities_dat::StoredTileEntity;
        use mc_world::tile_entity::chest::ChestTileEntity;
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        // sign(63) 无 TE -> 源 getTileEntity 懒创建（editable=true），messages 更新
        level.set_tile(1, 64, 2, 63);
        let pkt = SignUpdatePacket {
            x: 1,
            y: 64,
            z: 2,
            lines: [
                "A".to_string(),
                "B".to_string(),
                "C".to_string(),
                "D".to_string(),
            ],
        };
        // set_tile 的 onPlace 钩子自动创建可编辑 Sign；level 缺失时 SignUpdate 不改 messages
        h.handle_sign_update(None, &pkt);
        match level.get_tile_entity(1, 64, 2) {
            Some(StoredTileEntity::Sign(sign)) => assert!(sign.messages[0].is_empty()),
            _ => panic!("expected Sign created by set_tile onPlace"),
        }
        h.handle_sign_update(Some(&mut level), &pkt);
        match level.get_tile_entity(1, 64, 2) {
            Some(StoredTileEntity::Sign(sign)) => {
                assert_eq!(sign.messages[0], "A");
                assert_eq!(sign.messages[1], "B");
                assert_eq!(sign.messages[2], "C");
                assert_eq!(sign.messages[3], "D");
                assert!(sign.is_editable());
            }
            _ => panic!("expected lazily created Sign"),
        }
        // editable=false -> 不更新
        if let Some(StoredTileEntity::Sign(sign)) = level.get_tile_entity_mut(1, 64, 2) {
            sign.set_editable(false);
        }
        h.handle_sign_update(
            Some(&mut level),
            &SignUpdatePacket {
                x: 1,
                y: 64,
                z: 2,
                lines: [
                    "X".to_string(),
                    "Y".to_string(),
                    "Z".to_string(),
                    "W".to_string(),
                ],
            },
        );
        if let Some(StoredTileEntity::Sign(sign)) = level.get_tile_entity(1, 64, 2) {
            assert_eq!(sign.messages[0], "A", "non-editable sign keeps messages");
        } else {
            panic!("expected Sign");
        }
        // 非 EntityTile 处（tile 0）SignUpdate -> 不创建 TE（源 getTileEntity 对非 EntityTile 返回 NULL）
        h.handle_sign_update(
            Some(&mut level),
            &SignUpdatePacket {
                x: 9,
                y: 64,
                z: 9,
                lines: [
                    "N".to_string(),
                    "".to_string(),
                    "".to_string(),
                    "".to_string(),
                ],
            },
        );
        assert!(level.get_tile_entity(9, 64, 9).is_none());
        // 非 Sign TE（chest）-> messages 无关；TE 保持 Chest
        level.set_tile(5, 64, 2, 54);
        level.set_tile_entity(
            5,
            64,
            2,
            StoredTileEntity::Chest(Box::new(ChestTileEntity::new())),
        );
        h.handle_tile_event(
            Some(&mut level),
            &TileEventPacket {
                x: 5,
                y: 64,
                z: 2,
                b0: 1,
                b1: 3,
            },
        );
        match level.get_tile_entity(5, 64, 2) {
            Some(StoredTileEntity::Chest(chest)) => {
                assert_eq!(
                    chest.open_count, 3,
                    "EVENT_SET_OPEN_COUNT(1) -> openCount=b1"
                );
            }
            _ => panic!("expected Chest"),
        }
        // b0 != 1 -> openCount 不变
        h.handle_tile_event(
            Some(&mut level),
            &TileEventPacket {
                x: 5,
                y: 64,
                z: 2,
                b0: 2,
                b1: 9,
            },
        );
        match level.get_tile_entity(5, 64, 2) {
            Some(StoredTileEntity::Chest(chest)) => assert_eq!(chest.open_count, 3),
            _ => panic!("expected Chest"),
        }
        // 非 EntityTile（stone=1）位置即便有 TE 也不触发（源 Tile::triggerEvent 基类空）
        level.set_tile(7, 64, 2, 1);
        level
            .chunks
            .get_mut(&(0, 0))
            .unwrap()
            .entities
            .tile_entities
            .insert(
                (7, 64, 2),
                StoredTileEntity::Chest(Box::new(ChestTileEntity::new())),
            );
        h.handle_tile_event(
            Some(&mut level),
            &TileEventPacket {
                x: 7,
                y: 64,
                z: 2,
                b0: 1,
                b1: 8,
            },
        );
        match level.get_tile_entity(7, 64, 2) {
            Some(StoredTileEntity::Chest(chest)) => {
                assert_eq!(chest.open_count, 0, "non-EntityTile does not trigger");
            }
            _ => panic!("expected Chest"),
        }
        // level 缺失 -> no-op
        h.handle_tile_event(
            None,
            &TileEventPacket {
                x: 5,
                y: 64,
                z: 2,
                b0: 1,
                b1: 7,
            },
        );
        match level.get_tile_entity(5, 64, 2) {
            Some(StoredTileEntity::Chest(chest)) => assert_eq!(chest.open_count, 3),
            _ => panic!("expected Chest"),
        }
    }

    #[test]
    fn client_handle_explode_applies_finalize_explosion() {
        use mc_world::storage::entities_dat::StoredTileEntity;
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        // 客户端：sign(63) 方块 -> 爆炸后移除；源 spawnResources 在客户端被守卫
        level.set_tile(1, 64, 2, 63);
        assert!(matches!(
            level.get_tile_entity(1, 64, 2),
            Some(StoredTileEntity::Sign(_))
        ));
        // 客户端侧：spawnResources 整体跳过（源 !level->isClientSide 守卫）
        level.is_client_side = true;
        let pkt = ExplodePacket {
            x: 1.5,
            y: 64.5,
            z: 2.5,
            r: 4.0,
            to_blow: vec![
                TilePos { x: 1, y: 64, z: 2 },
                TilePos { x: 1, y: 64, z: 2 },
                TilePos { x: 5, y: 70, z: 5 },
            ],
        };
        // level 缺失 -> no-op
        h.handle_explode(None, &pkt);
        assert_eq!(level.get_tile(1, 64, 2), 63);
        h.handle_explode(Some(&mut level), &pkt);
        // toBlow 经 TilePos hash 去重（重复坐标只处理一次）后逐块清除
        assert_eq!(level.get_tile(1, 64, 2), 0);
        assert!(level.get_tile_entity(1, 64, 2).is_none(), "TE 随方块移除");
        assert!(level.item_entities.is_empty(), "客户端不落物");
        // 空气块（5,70,5）不受影响
        assert_eq!(level.get_tile(5, 70, 5), 0);
        // 粒子随机消耗：去重后 2 项 -> 仅 j=0 一组 5 次 nextFloat
        let mut expected = Random::new(0);
        for _ in 0..5 {
            expected.next_float();
        }
        assert_eq!(level.random.next_float(), expected.next_float());
    }

    #[test]
    fn client_put_entity_replaces_existing_same_id_entity() {
        let mut h = ClientSideNetworkHandler::new();
        let mut level = Level::new();
        let mut rng = Random::new(7);
        // AddEntity(IdItemEntity=64) 同 id 再次到达 → putEntity 替换旧实体（PORT-NET-128）。
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 301,
                type_: 64,
                x: 1.0,
                y: 65.0,
                z: 2.0,
                ..Default::default()
            },
            &mut rng,
        );
        h.handle_add_entity(
            Some(&mut level),
            &AddEntityPacket {
                entity_id: 301,
                type_: 64,
                x: 5.0,
                y: 65.0,
                z: 6.0,
                ..Default::default()
            },
            &mut rng,
        );
        assert_eq!(level.item_entities.len(), 1);
        assert_eq!(level.item_entities[0].entity.entity_id, 301);
        assert_eq!(level.item_entities[0].entity.x, 5.0);
        // TNT(65) / FallingTile(66) 同 id 替换。
        for (type_, entity_id) in [(65, 311), (66, 312)] {
            for x in [1.0, 2.0] {
                h.handle_add_entity(
                    Some(&mut level),
                    &AddEntityPacket {
                        entity_id,
                        type_,
                        x,
                        y: 65.0,
                        z: 1.0,
                        ..Default::default()
                    },
                    &mut rng,
                );
            }
        }
        assert_eq!(level.primed_tnts.len(), 1);
        assert_eq!(level.primed_tnts[0].entity.entity_id, 311);
        assert_eq!(level.falling_tiles.len(), 1);
        assert_eq!(level.falling_tiles[0].entity.entity_id, 312);
        // AddItemEntityPacket 同 id 替换（source putEntity）。
        let p1 = AddItemEntityPacket {
            id: 302,
            item_id: 1,
            item_count: 1,
            aux_value: 0,
            x: 1.0,
            y: 65.0,
            z: 2.0,
            xa: 0,
            ya: 0,
            za: 0,
        };
        h.handle_add_item_entity(Some(&mut level), &p1, &mut rng);
        let p2 = AddItemEntityPacket {
            x: 9.0,
            ..p1.clone()
        };
        h.handle_add_item_entity(Some(&mut level), &p2, &mut rng);
        let matches: Vec<_> = level
            .item_entities
            .iter()
            .filter(|e| e.entity.entity_id == 302)
            .collect();
        assert_eq!(matches.len(), 1, "同 id 旧掉落物被替换");
        assert_eq!(matches[0].entity.x, 9.0);
        // 不同 id 不互相替换。
        h.handle_add_item_entity(
            Some(&mut level),
            &AddItemEntityPacket {
                id: 303,
                ..p1.clone()
            },
            &mut rng,
        );
        assert_eq!(
            level
                .item_entities
                .iter()
                .filter(|e| e.entity.entity_id == 303)
                .count(),
            1
        );
    }
}
