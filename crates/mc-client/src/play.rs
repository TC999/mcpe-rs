//! 可玩客户端主循环（PORT-WORLD-044 / 章程 S1 Windows 单人可玩）。
//!
//! 源对应：
//! - client/Minecraft.cpp:508-602（tick 编排：gameMode → input → level.tickEntities → level.tick）
//! - client/renderer/GameRenderer.cpp:124-222（每帧相机/投影/MVP）
//! - client/renderer/LevelRenderer.cpp（区块网格重建与三层绘制）
//!
//! 本模块把已有模块串成可运行的程序：winit 窗口 + wgpu 交换链 +
//! Level 主循环 + 玩家移动/破坏/放置 + 区块网格上传。

use crate::multiplayer::MultiplayerSession;
use crate::tile_texture;
use mc_core::random::Random;
use mc_net::packet::{
    interact, player_action, AnimatePacket, ContainerClosePacket, DropItemPacket, InteractPacket,
    MovePlayerPacket, Packet, PlayerActionPacket, PlayerEquipmentPacket, RemoveBlockPacket,
    SendInventoryPacket, SetHealthPacket, UseItemPacket,
};
use mc_platform::window::InputEvent;
use mc_render::chunk_mesh::{rebuild_chunk, ChunkLevel, ChunkMesh, MeshLayer};
use mc_render::gpu::{GpuContext, RenderPipeline};
use mc_render::tesselator::Tesselator;
use mc_render::tile_renderer::{
    door_set_shape, fence_connects_to, get_water_height, liquid_slope_angle,
    tesselate_bed_in_world, tesselate_block_in_world, tesselate_cactus_in_world,
    tesselate_cross_in_world, tesselate_door_in_world, tesselate_fence_gate_in_world,
    tesselate_fence_in_world, tesselate_ladder_in_world, tesselate_row_in_world,
    tesselate_stairs_in_world, tesselate_stem_in_world, tesselate_thin_fence_in_world,
    tesselate_torch_in_world, tesselate_water_in_world, BlockFace, FaceParams, MaterialKind,
    RenderLevel, StairsLevel, ThinFenceLevel,
};
use mc_render::transform::{identity, mul, rotation, Mat4};
use mc_world::entity::mob::player::{Difficulty, Player};
use mc_world::entity::EntityIdCounter;
use mc_world::game_mode::GameMode;
use mc_world::item_instance::ItemInstance;
use mc_world::item_table::ItemKind;
use mc_world::level::{survival_continue_destroy, survival_stop_destroy, Level};
use mc_world::travel_support::WorldTravelLevel;
use std::time::Instant;

/// 源 SharedConstants::TicksPerSecond。
pub const TICKS_PER_SECOND: f64 = 20.0;
/// 视距（区块半径）。
pub const VIEW_CHUNKS: i32 = 4;
/// 每列区块的 16³ y 子块数（源 `LevelRenderer::yChunks = 128 / 16 = 8`；PORT-NET-144）。
pub const CHUNK_SECTIONS: i32 = 8;
/// 玩家眼高（源 Player::getHeadHeight）。
pub const EYE_HEIGHT: f32 = 1.62;

/// 源 GameRenderer::getFov 的默认值（options.fov 基准 70）。
pub const DEFAULT_FOV: f32 = 70.0;

/// 瞄准目标（源 `hitResult` 的 Rust 等价：方块 `(x,y,z,face)` 或实体 id，二者互斥；PORT-NET-142）。
pub type PickTarget = (Option<(i32, i32, i32, i32)>, Option<i32>);

/// 相机（源 GameRenderer 的视图参数）。
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub y_rot: f32,
    pub x_rot: f32,
    pub fov: f32,
}

impl Camera {
    /// 源 `moveCameraToPlayer` 的第一人称分支：eye = pos + heightOffset。
    pub fn from_player(player: &Player) -> Self {
        let e = &player.mob.entity;
        Camera {
            x: e.x,
            y: e.y + EYE_HEIGHT,
            z: e.z,
            y_rot: e.y_rot,
            x_rot: e.x_rot,
            fov: DEFAULT_FOV,
        }
    }

    /// 视图矩阵（源 glRotatef(xRot) → glRotatef(yRot) → glTranslatef(-eye)）。
    pub fn view(&self) -> Mat4 {
        let rx = rotation(self.x_rot, 1.0, 0.0, 0.0);
        let ry = rotation(self.y_rot + 180.0, 0.0, 1.0, 0.0);
        let mut t = identity();
        t[12] = -self.x;
        t[13] = -self.y;
        t[14] = -self.z;
        mul(&mul(&rx, &ry), &t)
    }

    /// 透视矩阵（源 gluPerspective(fov, aspect, 0.05, 1000)）。
    pub fn projection(&self, aspect: f32) -> Mat4 {
        let fov_y = 1.0 / (self.fov * mc_core::mth::DEGRAD * 0.5).tan();
        let near = 0.05f32;
        let far = 1000.0f32;
        let mut m = [0.0f32; 16];
        m[0] = fov_y / aspect;
        m[5] = fov_y;
        m[10] = (far + near) / (near - far);
        m[11] = -1.0;
        m[14] = (2.0 * far * near) / (near - far);
        m
    }

    /// 视线方向（源 getViewVector）。
    pub fn look_dir(&self) -> (f32, f32, f32) {
        let y = (self.y_rot + 180.0) * mc_core::mth::DEGRAD;
        let x = self.x_rot * mc_core::mth::DEGRAD;
        let cx = mc_core::mth::cos(x);
        (
            mc_core::mth::sin(y) * cx,
            -mc_core::mth::sin(x),
            mc_core::mth::cos(y) * cx,
        )
    }
}

/// 世界渲染适配（ChunkLevel + RenderLevel）。
pub struct WorldRender<'a> {
    pub level: &'a Level,
}

impl RenderLevel for WorldRender<'_> {
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        // 源 Tile::getBrightness → level->getBrightness（亮度斜坡 × 原始亮度）
        self.level.get_brightness(x, y, z)
    }

    fn should_render_face(&self, x: i32, y: i32, z: i32, face: BlockFace) -> bool {
        // 源 `Tile::shouldRenderFace`（Tile.cpp:511-529）
        match face {
            BlockFace::Down if y == -1 => return false,
            BlockFace::North if z == -1 => return false,
            BlockFace::South if z == 256 => return false,
            BlockFace::West if x == -1 => return false,
            BlockFace::East if x == 256 => return false,
            _ => {}
        }
        let id = self.level.get_tile(x, y, z) as u8;
        if id == 0 {
            return true;
        }
        if face == BlockFace::Up && id == 78 {
            // 源：face==1 且邻居为 topSnow → false
            return false;
        }
        !tile_texture::is_solid_render(id)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.level.get_data(x, y, z)
    }

    fn get_color(&self, x: i32, y: i32, z: i32) -> i32 {
        // 源 `Tile::getColor` 覆写（GrassTile 0x339933 / LeafTile FoliageColor /
        // TallGrass / StemTile / LiquidTile 0x999999ff）；默认 -1（白）
        let id = self.level.get_tile(x, y, z) as u8;
        let data = self.level.get_data(x, y, z);
        match id {
            2 => 0x339933,
            18 => match data & 3 {
                1 => 0x619961,
                2 => 0x80a755,
                _ => 0x48b518,
            },
            31 => {
                if data == 0 {
                    0xffffff
                } else {
                    0x339933
                }
            }
            105 => {
                let r = data * 32;
                let g = 255 - data * 8;
                let b = data * 4;
                (r << 16) | (g << 8) | b
            }
            8..=11 => 0x999999ffu32 as i32,
            _ => -1,
        }
    }

    fn light_emission(&self, tile_id: i32) -> i32 {
        u8::try_from(tile_id)
            .ok()
            .and_then(mc_world::tile_table::tile)
            .map(|t| t.light_emission)
            .unwrap_or(0)
    }

    fn get_material_kind(&self, x: i32, y: i32, z: i32) -> MaterialKind {
        let m = self.level.get_material_at(x, y, z);
        if m == mc_world::material::materials::WATER {
            MaterialKind::Water
        } else if m == mc_world::material::materials::LAVA {
            MaterialKind::Lava
        } else if m.is_solid() {
            MaterialKind::Solid
        } else {
            MaterialKind::NonSolid
        }
    }

    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.level.get_tile(x, y, z)
    }

    fn can_fence_connect(&self, tile_id: i32) -> bool {
        // 源 `FenceTile::connectsTo`：isSolidBlocking && isCubeShaped && material != vegetable
        let Ok(id) = u8::try_from(tile_id) else {
            return false;
        };
        mc_world::tile_table::tile(id).is_some_and(|t| {
            t.material.is_solid_blocking()
                && mc_world::collision::is_cube_shaped(id)
                && t.material != mc_world::material::materials::VEGETABLE
        })
    }

    fn material_blocks_motion(&self, x: i32, y: i32, z: i32) -> bool {
        self.level.get_material_at(x, y, z).blocks_motion()
    }
}

/// 液体渲染的世界适配（源 `LiquidTile` 覆写：亮度 max(self, above)、面剔除规则）。
struct LiquidRender<'a> {
    world: &'a WorldRender<'a>,
    is_water: bool,
}

impl RenderLevel for LiquidRender<'_> {
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        // 源 `LiquidTile::getBrightness`：max(level(x,y,z), level(x,y+1,z))
        let a = self.world.level.get_brightness(x, y, z);
        let b = self.world.level.get_brightness(x, y + 1, z);
        a.max(b)
    }

    fn should_render_face(&self, x: i32, y: i32, z: i32, face: BlockFace) -> bool {
        // 源 `LiquidTile::shouldRenderFace`
        let m = self.world.level.get_material_at(x, y, z);
        let own = if self.is_water {
            mc_world::material::materials::WATER
        } else {
            mc_world::material::materials::LAVA
        };
        if m == own || m == mc_world::material::materials::ICE {
            return false;
        }
        if face == BlockFace::Up {
            return true;
        }
        self.world.should_render_face(x, y, z, face)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.world.level.get_data(x, y, z)
    }

    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.world.level.get_tile(x, y, z)
    }

    fn get_color(&self, x: i32, y: i32, z: i32) -> i32 {
        self.world.get_color(x, y, z)
    }

    fn get_material_kind(&self, x: i32, y: i32, z: i32) -> MaterialKind {
        self.world.get_material_kind(x, y, z)
    }

    fn material_blocks_motion(&self, x: i32, y: i32, z: i32) -> bool {
        self.world.material_blocks_motion(x, y, z)
    }
}

impl mc_world::collision::CollisionLevel for WorldRender<'_> {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        Level::get_tile(self.level, x, y, z) as u8
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_data(self.level, x, y, z)
    }

    fn has_chunk_at(&self, x: i32, y: i32, z: i32) -> bool {
        Level::has_chunk_at(self.level, x, y, z)
    }
}

impl StairsLevel for WorldRender<'_> {
    fn get_tile_and_data(&self, x: i32, y: i32, z: i32) -> (i32, i32) {
        (self.level.get_tile(x, y, z), self.level.get_data(x, y, z))
    }

    fn render_shape_of(&self, tile_id: i32) -> i32 {
        crate::entity_batch::tile_render_shape(tile_id)
    }
}

impl ThinFenceLevel for WorldRender<'_> {
    fn is_empty_tile(&self, x: i32, y: i32, z: i32) -> bool {
        self.level.get_tile(x, y, z) == 0
    }

    fn thin_fence_solid_or_glass(&self, tile_id: i32) -> bool {
        // 源 `Tile::solid[tile]`（= isSolidRender）
        u8::try_from(tile_id)
            .map(tile_texture::is_solid_render)
            .unwrap_or(false)
    }
}

impl WorldRender<'_> {
    /// 液体渲染（源 `tesselateWaterInWorld` + `getWaterHeight` + `getSlopeAngle`）。
    fn tesselate_liquid(&self, t: &mut Tesselator, tile_id: u8, x: i32, y: i32, z: i32) -> bool {
        let is_water = matches!(tile_id, 8 | 9);
        let liquid = LiquidRender {
            world: self,
            is_water,
        };
        let h = [
            get_water_height(&liquid, x, y, z, is_water),
            get_water_height(&liquid, x, y, z + 1, is_water),
            get_water_height(&liquid, x + 1, y, z + 1, is_water),
            get_water_height(&liquid, x + 1, y, z, is_water),
        ];
        let angle = liquid_slope_angle(&liquid, x, y, z, is_water);
        let tex_up = self.get_texture(tile_id, x, y, z, BlockFace::Up);
        let tex_slope = self.get_texture(tile_id, x, y, z, BlockFace::North);
        let tex_side = [
            self.get_texture(tile_id, x, y, z, BlockFace::North),
            self.get_texture(tile_id, x, y, z, BlockFace::South),
            self.get_texture(tile_id, x, y, z, BlockFace::West),
            self.get_texture(tile_id, x, y, z, BlockFace::East),
        ];
        tesselate_water_in_world(t, &liquid, x, y, z, h, angle, tex_up, tex_slope, tex_side)
    }
}

/// 粒子的 Level 适配（源 `Particle` 直接持有 `Level*`）。
pub struct ParticleWorld<'a> {
    pub level: &'a Level,
}

impl mc_world::collision::CollisionLevel for ParticleWorld<'_> {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        Level::get_tile(self.level, x, y, z) as u8
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_data(self.level, x, y, z)
    }

    fn has_chunk_at(&self, x: i32, y: i32, z: i32) -> bool {
        Level::has_chunk_at(self.level, x, y, z)
    }
}

impl crate::particle::ParticleLevel for ParticleWorld<'_> {
    fn brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        Level::get_brightness(self.level, x, y, z)
    }

    fn material_at(&self, x: i32, y: i32, z: i32) -> mc_world::material::Material {
        self.level.get_material_at(x, y, z)
    }

    fn tile_at(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_tile(self.level, x, y, z)
    }

    fn data_at(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_data(self.level, x, y, z)
    }
}

impl ChunkLevel for WorldRender<'_> {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        Level::get_tile(self.level, x, y, z) as u8
    }

    fn get_render_layer(&self, tile_id: u8) -> MeshLayer {
        match tile_texture::render_layer(tile_id) {
            1 => MeshLayer::AlphaTest,
            2 => MeshLayer::Blend,
            _ => MeshLayer::Opaque,
        }
    }

    fn tesselate(&self, t: &mut Tesselator, tile_id: u8, x: i32, y: i32, z: i32) -> bool {
        // 源 `TileRenderer::tesselateInWorld`（TileRenderer.cpp:138-186）：按 getRenderShape 分派
        use crate::render_shape::*;
        let shape = crate::entity_batch::tile_render_shape(tile_id as i32);
        let data = self.level.get_data(x, y, z);
        let col = self.get_color(x, y, z);
        let cr = ((col >> 16) & 0xff) as f32 / 255.0;
        let cg = ((col >> 8) & 0xff) as f32 / 255.0;
        let cb = (col & 0xff) as f32 / 255.0;
        let texture = |face: BlockFace| self.get_texture(tile_id, x, y, z, face);
        match shape {
            SHAPE_BLOCK => tesselate_block_in_world(
                t,
                self,
                &FaceParams::FULL,
                x,
                y,
                z,
                cr,
                cg,
                cb,
                tile_id == 2,
                false,
                false,
                &texture,
                None,
            ),
            SHAPE_WATER => self.tesselate_liquid(t, tile_id, x, y, z),
            SHAPE_CACTUS => {
                tesselate_cactus_in_world(t, self, x, y, z, cr, cg, cb, false, &texture, None)
            }
            SHAPE_CROSS_TEXTURE => {
                let tex = self.get_texture(tile_id, x, y, z, BlockFace::Down);
                tesselate_cross_in_world(t, self, x, y, z, tile_id == 31, tex, None)
            }
            SHAPE_TORCH => {
                let tex = self.get_texture(tile_id, x, y, z, BlockFace::Down);
                tesselate_torch_in_world(t, self, x, y, z, tile_id as i32, tex, None)
            }
            SHAPE_ROWS => {
                let tex = self.get_texture(tile_id, x, y, z, BlockFace::Down);
                tesselate_row_in_world(t, self, x, y, z, tex, None)
            }
            SHAPE_LADDER => {
                let tex = self.get_texture(tile_id, x, y, z, BlockFace::Down);
                tesselate_ladder_in_world(t, self, x, y, z, tex, None)
            }
            SHAPE_DOOR => {
                let composite = mc_world::collision::door_composite_data(self, x, y, z);
                let params = door_set_shape(composite);
                tesselate_door_in_world(
                    t,
                    self,
                    x,
                    y,
                    z,
                    &params,
                    tile_texture::tile_texture(tile_id),
                    composite,
                    self.light_emission(tile_id as i32),
                )
            }
            SHAPE_BED => tesselate_bed_in_world(
                t,
                self,
                x,
                y,
                z,
                &FaceParams::new(0.0, 0.0, 0.0, 1.0, 9.0 / 16.0, 1.0),
                data,
                false,
                &texture,
            ),
            SHAPE_FENCE => {
                let connects = [
                    fence_connects_to(self, x - 1, y, z, tile_id as i32, 107),
                    fence_connects_to(self, x + 1, y, z, tile_id as i32, 107),
                    fence_connects_to(self, x, y, z - 1, tile_id as i32, 107),
                    fence_connects_to(self, x, y, z + 1, tile_id as i32, 107),
                ];
                tesselate_fence_in_world(t, self, x, y, z, connects, cr, cg, cb, false, &texture)
            }
            SHAPE_FENCE_GATE => {
                tesselate_fence_gate_in_world(t, self, x, y, z, data, cr, cg, cb, false, &texture)
            }
            SHAPE_STAIRS => {
                tesselate_stairs_in_world(t, self, x, y, z, cr, cg, cb, false, &texture)
            }
            SHAPE_STEM => {
                // 源 `StemTile::updateShape`：yy1 = (data*2+2)/16；`getConnectDir`：data<7 → -1
                let yy1 = (data * 2 + 2) as f32 / 16.0;
                let dir = if data < 7 {
                    -1
                } else if self.level.get_tile(x - 1, y, z) == 103 {
                    0
                } else if self.level.get_tile(x + 1, y, z) == 103 {
                    1
                } else if self.level.get_tile(x, y, z - 1) == 103 {
                    2
                } else if self.level.get_tile(x, y, z + 1) == 103 {
                    3
                } else {
                    -1
                };
                let tex = self.get_texture(tile_id, x, y, z, BlockFace::Down);
                tesselate_stem_in_world(t, self, x, y, z, dir, yy1, tex, None)
            }
            SHAPE_IRON_FENCE => {
                let tex = self.get_texture(tile_id, x, y, z, BlockFace::Down);
                let edge_tex = if tile_id == 102 { 4 + 9 * 16 } else { tex };
                tesselate_thin_fence_in_world(t, self, x, y, z, tile_id as i32, 20, tex, edge_tex)
            }
            _ => false,
        }
    }

    fn get_texture(&self, tile_id: u8, x: i32, y: i32, z: i32, face: BlockFace) -> i32 {
        // 楼梯：源 `StairTile::getTexture(face, data)` → `base->getTexture(face, baseData=0)`
        let (base_id, base_data) = match tile_id {
            53 => (5u8, 0),
            67 => (4, 0),
            108 => (45, 0),
            109 => (98, 0),
            114 => (112, 0),
            128 => (24, 0),
            156 => (155, 0),
            _ => (tile_id, self.level.get_data(x, y, z)),
        };
        // 源 `GrassTile::getTexture(level,x,y,z,face)`：上方是 topSnow/snow → 4*16+4
        if base_id == 2 && face.as_i32() != 0 && face.as_i32() != 1 {
            let above = self.level.get_material_at(x, y + 1, z);
            if above == mc_world::material::materials::TOP_SNOW
                || above == mc_world::material::materials::SNOW
            {
                return 4 * 16 + 4;
            }
        }
        tile_texture::tile_texture_face(base_id, base_data, face.as_i32() as u8)
    }
}

/// 一个已上传的 16×16×16 子区块网格（源 `client/renderer/Chunk` 16³ RenderChunk；PORT-NET-144）。
pub struct ChunkMeshEntry {
    pub cx: i32,
    /// y 子块索引（0..8；源 `Chunk::y = cy*16`）。
    pub cy: i32,
    pub cz: i32,
    pub mesh: ChunkMesh,
    pub buffers: Option<mc_render::gpu::MeshBuffers>,
    /// 源 `Chunk::visible`：视锥剔除结果（PORT-NET-150；窗口 render_frame 每帧更新）。
    pub visible: bool,
}

/// 游戏状态（可 headless 测试的部分）。
pub struct Game {
    pub level: Level,
    pub player_index: usize,
    /// 源 `LevelData::levelName`（存档显示名；选世界屏 PORT-CLIENT-126 读写）。
    pub level_name: String,
    pub game_mode: GameMode,
    pub random: Random,
    /// 源 `Mth::_rand`（`Mth::random()` 的第二独立随机源；与 `random` 分别写回；PORT-NET-146）。
    pub random_mth: Random,
    /// 源 GameRenderer 的 tick 计数（1/20 秒为单位）。
    pub tick: u64,
    /// 每 tick 的鼠标增量累积（源 Mouse.getDX/DY）。
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    /// 源 `GameRenderer` 的帧级鼠标转头状态（`_rotX/_rotY/_rotXlast/_rotYlast/_lastTickT`；PORT-CLIENT-138）。
    pub mouse_rot: crate::frame::FrameState,
    /// 已按下的键（源 Keyboard::isPressed）。
    pub keys_down: Vec<i32>,
    /// 左键是否按住（破坏）。
    pub mouse_left: bool,
    pub mouse_right: bool,
    /// 当前瞄准的方块（源 hitResult.type == TILE）。
    pub hit: Option<(i32, i32, i32, i32)>,
    /// 当前瞄准的实体（源 `hitResult.type == ENTITY` 的 `hitResult.entity->entityId`；PORT-NET-142）。
    /// 与 `hit` 互斥（源 hitResult 为单一类型）：命中实体时 `hit = None`。
    pub hit_entity: Option<i32>,
    /// 客户端 Level 事件队列（源 LevelRenderer listener 捕获；PORT-NET-143）。
    pub effect_queue: std::sync::Arc<std::sync::Mutex<Vec<ClientEffect>>>,
    /// 选中的快捷栏槽位。
    pub selected_slot: i32,
    /// 世界几何是否变化（供渲染层重建区块网格）。
    pub geometry_dirty: bool,
    /// 粒子引擎（源 `Minecraft::particleEngine`）。
    pub particles: crate::particle_engine::ParticleEngine,
    /// 音效引擎（源 `Minecraft::soundEngine`）。
    pub sound: crate::sound::SoundEngine,
    /// 物品栏交互状态（源 `Minecraft::gui` 的快捷栏部分）。
    pub inventory_ui: crate::inventory_ui::InventoryUi,
    /// 本 tick 待播放的音效（源 `Level::playSound` → `SoundEngine::play`）。
    pub pending_sounds: Vec<SoundRequest>,
    /// 源 `screenChooser.setScreen(SCREEN_BLOCKSELECTION)` 的待处理标记。
    pub open_block_selection: bool,
    /// 联机会话（PORT-NET-122）：Some 时 `Game` 为窗口联机模式（本地预测 + 会话世界 + 复用 HUD/粒子/音效）。
    pub remote: Option<MultiplayerSession>,
    /// 会话 Level 已移入 `Game.level`（StartGame 之后）。
    remote_synced: bool,
    /// 会话 `tick(now_ms)` 的计时起点。
    remote_start: Instant,
    /// 源 `Mob::sentX/sentY/sentZ/sentRotX/sentRotY`（MovePlayer 发包阈值，PORT-NET-123）。
    remote_sent_x: f32,
    remote_sent_y: f32,
    remote_sent_z: f32,
    remote_sent_rot_x: f32,
    remote_sent_rot_y: f32,
    /// 源 `LocalPlayer::sentInventoryItemId/Data`（PlayerEquipment 发包阈值）。
    remote_sent_item_id: i32,
    remote_sent_item_data: i32,
    /// 联机 HUD 消息（源 `Gui::guiMessages`：text, ticks，newest-first，PORT-NET-125）。
    remote_gui_messages: Vec<(String, i32)>,
    /// 上次同步时的 handler.messages 快照（用于检测新消息）。
    remote_last_handler_messages: Vec<String>,
    /// 待重建网格的具体区块（PORT-NET-130：源 LevelRenderer 脏区块）。
    /// 待重建网格的 16³ 子块 `(cx, cy, cz)`（源 `LevelRenderer::setDirty` 子块级；PORT-NET-145）。
    remote_dirty_chunks: Vec<(i32, i32, i32)>,
    /// 源 `Minecraft::missTime`（PORT-NET-132）：左键未命中且非创造 → 10 tick 冷却（逐 tick 递减）。
    pub miss_time: i32,
    /// 源 `Mouse::getX/Y`（物理像素；PORT-NET-135：Gui::tickItemDrop 的鼠标槽位判定）。
    pub cursor_x: i32,
    pub cursor_y: i32,
    /// 源 `LocalPlayer::die` 已触发（PORT-NET-135：单次死亡动作，防重发）。
    local_player_dead: bool,
    /// 源 `LocalPlayer::startSleepInBed` → `setScreen(new InBedScreen())` 的窗口屏请求（PORT-NET-137）。
    pending_in_bed_screen: bool,
    /// 窗口容器界面请求（单机 Tile::use / 联机 ContainerOpenPacket）。
    pending_container_screen: Option<ContainerOpenRequest>,
    /// 源 `handle(ContainerClosePacket*)` → `player->closeContainer()` 的窗口关闭请求。
    pending_server_container_close: bool,
    /// 当前单机打开的容器坐标（源 ChestScreen/FurnaceScreen 持有的 TileEntity；PORT-CLIENT-137）。
    container_pos: Option<(i32, i32, i32)>,
}

/// 窗口容器界面请求（源 `LocalPlayer::openContainer/openFurnace/startCrafting/startStonecutting` 或
/// `ContainerOpenPacket` → `ContainerMenu`；PORT-NET-137）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerOpenRequest {
    /// 源 `containerMenu->containerId`（联机来自 ContainerOpenPacket；单机占位 0，关闭不发包）。
    pub container_id: u8,
    /// 源 `ContainerType`（0=CONTAINER 箱、1=WORKBENCH、2=FURNACE）。
    pub type_: u8,
    pub size: u8,
    pub title: String,
    /// 单机打开的容器坐标（源 `openContainer/openFurnace/...` 传入 TileEntity 的坐标）；联机 None。
    pub pos: Option<(i32, i32, i32)>,
}

/// 容器屏两侧物品快照（`container`, `inventory`；PORT-CLIENT-137）。
pub type ContainerSnapshot = (Vec<Option<ItemInstance>>, Vec<Option<ItemInstance>>);

/// 一次音效请求（源 `SoundEngine::play` 的参数）。
#[derive(Debug, Clone, PartialEq)]
pub struct SoundRequest {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub volume: f32,
    pub pitch: f32,
    /// 源 `SoundEngine::playUI` 分支（不做距离衰减）。
    pub ui: bool,
}

/// 源客户端本地玩家动作使用的 `Level -> MobLevel` 适配（PORT-NET-135）。
///
/// 既有 `ClientSideMobLevel` 固定 `is_client_side()=true`；本地玩家在单机（level.isClientSide=false）
/// 的摔伤/死亡需要真实 `Level` 的掉落生成与伤害结算，故按源 `Level::isClientSide` 透传。
struct WorldMobLevel<'a> {
    level: &'a mut Level,
    sounds: Vec<String>,
}

impl mc_world::entity::mob::MobLevel for WorldMobLevel<'_> {
    fn spawn_at_location(&mut self, x: f32, y: f32, z: f32, item_id: i32, count: i32, aux: i32) {
        let mut rng = std::mem::replace(&mut self.level.random, Random::new(0));
        self.level
            .spawn_item(x, y, z, item_id, count, aux, &mut rng);
        self.level.random = rng;
    }

    fn award_kill_score(&mut self, _victim_id: i32, _score: i32) {}

    fn broadcast_entity_event(&mut self, _entity_id: i32, _event: i32) {}

    fn play_sound(&mut self, name: &str) {
        self.sounds.push(name.to_string());
    }

    fn is_client_side(&self) -> bool {
        self.level.is_client_side
    }
}

/// 客户端 Level 事件（源 `LevelRenderer` 作为 `LevelListener` 收到的 `addParticle`/`playSound`；PORT-NET-143）。
#[derive(Debug, Clone)]
pub enum ClientEffect {
    Particle {
        name: String,
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        data: i32,
    },
    Sound {
        name: String,
        x: f32,
        y: f32,
        z: f32,
        volume: f32,
        pitch: f32,
    },
}

/// 源 `LevelRenderer::addParticle`/`playSound` 的 LevelListener 捕获端（PORT-NET-143）：
/// 事件入共享队列，由 `Game::drain_client_effects`（每 tick 末、动画 tick 之后）按源距离规则落到粒子/音效引擎。
struct ClientEffectListener {
    queue: std::sync::Arc<std::sync::Mutex<Vec<ClientEffect>>>,
}

impl mc_world::level_listener::LevelListener for ClientEffectListener {
    #[allow(clippy::too_many_arguments)]
    fn add_particle(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        data: i32,
    ) {
        if let Ok(mut q) = self.queue.lock() {
            q.push(ClientEffect::Particle {
                name: name.to_string(),
                x,
                y,
                z,
                xa,
                ya,
                za,
                data,
            });
        }
    }

    fn play_sound(&mut self, name: &str, x: f32, y: f32, z: f32, volume: f32, pitch: f32) {
        if let Ok(mut q) = self.queue.lock() {
            q.push(ClientEffect::Sound {
                name: name.to_string(),
                x,
                y,
                z,
                volume,
                pitch,
            });
        }
    }
}
impl Game {
    /// 创建世界：生成以 (0,0) 为中心的区块，落地玩家。
    pub fn new(seed: i64) -> Self {
        mc_core::mth::init_mth();
        let mut level = Level::new();
        // 生成地形（源 RandomLevelSource 的 prepareHeights + buildSurfaces）
        crate::worldgen::generate_chunks(&mut level, seed, VIEW_CHUNKS);
        Self::from_level(level, seed)
    }

    /// 以已生成 Level 构造（线程化 `prepareLevel` 完成后；源 `_levelGenerated` 的玩家落地；PORT-NET-138）。
    pub fn from_level(mut level: Level, seed: i64) -> Self {
        mc_core::mth::init_mth();
        // 源 `LevelData.getSeed()` → Level 种子（保存 level.dat 的 RandomSeed；PORT-NET-138）
        level.seed = seed;
        let mut random = Random::new(seed);

        // 出生点：已生成区块（以 0,0 为中心）内的地表；源 spawn 取世界中心 (128,128)，
        // 但 headless 只生成 VIEW_CHUNKS 半径（差异登记 D-4）。
        let spawn_x = 8;
        let spawn_z = 8;
        let counter = EntityIdCounter::new();
        let mut player = Player::new(&counter, &mut random, false, (spawn_x, 64, spawn_z));
        // 源 Entity::setPos：y 是「眼高参考」，bb.y0 = y - heightOffset。
        // 站立要求 feet = 地表方块顶面 = surface_y + 1，故 y = feet + heightOffset。
        let feet = crate::worldgen::surface_y(&level, spawn_x, spawn_z) + 1.0;
        let spawn_y = feet + player.mob.entity.height_offset;
        player
            .mob
            .entity
            .set_pos(spawn_x as f32 + 0.5, spawn_y, spawn_z as f32 + 0.5);
        let player_index = level.add_player(player);

        let mut game = Game {
            level,
            player_index,
            level_name: "World".to_string(),
            game_mode: GameMode {
                creative: false,
                immutable_world: false,
            },
            random,
            random_mth: Random::new(seed),
            tick: 0,
            mouse_dx: 0.0,
            mouse_dy: 0.0,
            mouse_rot: crate::frame::FrameState::default(),
            keys_down: Vec::new(),
            mouse_left: false,
            mouse_right: false,
            hit: None,
            hit_entity: None,
            effect_queue: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            selected_slot: 0,
            geometry_dirty: true,
            particles: crate::particle_engine::ParticleEngine::new(),
            sound: {
                let mut s = crate::sound::SoundEngine::new(crate::sound::SOUND_DISTANCE);
                s.init();
                s
            },
            inventory_ui: crate::inventory_ui::InventoryUi::new(),
            pending_sounds: Vec::new(),
            open_block_selection: false,
            remote: None,
            remote_synced: false,
            remote_start: Instant::now(),
            remote_sent_x: 0.0,
            remote_sent_y: 0.0,
            remote_sent_z: 0.0,
            remote_sent_rot_x: 0.0,
            remote_sent_rot_y: 0.0,
            remote_sent_item_id: 0,
            remote_sent_item_data: 0,
            remote_gui_messages: Vec::new(),
            remote_last_handler_messages: Vec::new(),
            remote_dirty_chunks: Vec::new(),
            miss_time: 0,
            cursor_x: 0,
            cursor_y: 0,
            local_player_dead: false,
            pending_in_bed_screen: false,
            pending_container_screen: None,
            pending_server_container_close: false,
            container_pos: None,
        };
        game.install_effect_listener();
        game
    }

    /// 源 `Minecraft::selectLevel`（Minecraft.cpp:250-267）在 `ServerLevel` 构造后落地 `LevelSettings`：
    /// `levelName` + `LevelData` 的 gameType/spawnMobs（`LevelData.cpp:22-42`）+ `setIsCreativeMode`
    /// → `gameMode->initAbilities(player->abilities)`（Minecraft.cpp:265、1496-1497）。
    ///
    /// 新建世界（WIN32 `SimpleChooseLevelScreen` → `selectLevel`）走此路径；读档走 `load_world`。
    pub fn apply_level_settings(&mut self, level_name: String, creative: bool) {
        self.level_name = level_name;
        self.game_mode.creative = creative;
        // 源 `LevelData::LevelData(const LevelSettings&, ...)`：`spawnMobs = (gameType == GameType::Survival)`。
        self.level.spawn_mobs = !creative;
        let gm = GameMode {
            creative,
            immutable_world: self.game_mode.immutable_world,
        };
        gm.init_abilities(&mut self.player_mut().abilities);
    }

    /// 源 `Level::saveLevelData` + `Level::saveGame` + `ExternalFileLevelStorage::save`（PORT-NET-138）。
    pub fn save_world(&self, dir: &str) -> bool {
        crate::world_storage::save_world(
            dir,
            &self.level,
            self.player(),
            self.game_mode.creative,
            &self.level_name,
        )
    }

    /// 源 `Minecraft::selectLevel` → `setLevel` → `_levelGenerated`（`level->loadPlayer(player, true)`；PORT-NET-138）：
    /// 读 `level.dat`（种子/时间/出生点/game_type/`loaded_player_tag`）与 `chunks.dat` 区块；
    /// 有 `loadedPlayerTag` → `player->load(tag)`；否则 `LevelData::setLoadedPlayerTo`（playerDataVersion==1）；
    /// 非客户端再 `player->resetPos(false)`。
    pub fn load_world(dir: &str) -> Option<Self> {
        let loaded = crate::world_storage::load_world_data(dir)?;
        let mut game = Self::from_level(loaded.level, loaded.level_data.seed);
        game.level_name = loaded.level_data.level_name.clone();
        let creative = loaded.level_data.game_type == mc_world::level_data::GameType::Creative;
        game.game_mode.creative = creative;
        let gm = mc_world::game_mode::GameMode {
            creative,
            immutable_world: game.game_mode.immutable_world,
        };
        gm.init_abilities(&mut game.player_mut().abilities);
        if let Some(tag) = loaded.level_data.loaded_player_tag.as_ref() {
            // 源 `Level::loadPlayer`（Level.cpp:361-366）：loadedPlayerTag != NULL → `player->load(tag)`
            let placeholder = game.empty_player();
            let mut player =
                std::mem::replace(&mut game.level.entities[game.player_index], placeholder);
            crate::world_storage::apply_player_tag(&mut player, tag);
            game.level.entities[game.player_index] = player;
        } else if loaded.level_data.player_data_version == 1 {
            // 源 `LevelData::setLoadedPlayerTo(player)`：playerDataVersion == 1 → playerData.loadPlayer
            let (x, y, z, mx, my, mz, xr, yr, fall, fire, air, on_ground) =
                loaded.level_data.player_data.load_player_values();
            let p = game.player_mut();
            p.mob.entity.set_pos(x, y, z);
            p.mob.entity.xd = mx;
            p.mob.entity.yd = my;
            p.mob.entity.zd = mz;
            p.mob.entity.set_rot(yr, xr);
            p.mob.entity.fall_distance = fall;
            p.mob.entity.on_fire = fire as i32;
            p.mob.entity.air_supply = air as i32;
            p.mob.entity.on_ground = on_ground;
        }
        // 源 `_levelGenerated`（Minecraft.cpp:1358-1361）：`if (player && !level->isClientSide) player->resetPos(false)`
        {
            let placeholder = game.empty_player();
            let mut player =
                std::mem::replace(&mut game.level.entities[game.player_index], placeholder);
            player.reset_pos(&game.level, false);
            game.level.entities[game.player_index] = player;
        }
        Some(game)
    }

    /// 空 Level + 占位玩家（线程化准备期间占位应用；源生成中 level 未就绪；PORT-NET-138）。
    pub fn new_empty() -> Self {
        Self::new_placeholder_with_remote(None)
    }

    /// 联机窗口模式构造（PORT-NET-122）：先以空 Level + 占位玩家支撑 HUD/粒子/相机；
    /// StartGame 到达后由 `tick_network` 换入会话客户端 Level 并同步 `player_index`。
    pub fn new_remote(session: MultiplayerSession) -> Self {
        Self::new_placeholder_with_remote(Some(session))
    }

    fn new_placeholder_with_remote(remote: Option<MultiplayerSession>) -> Self {
        mc_core::mth::init_mth();
        let mut random = Random::new(0);
        let counter = EntityIdCounter::new();
        let mut player = Player::new(&counter, &mut random, false, (8, 64, 8));
        player.mob.entity.set_pos(8.0, 64.0, 8.0);
        let mut level = Level::new();
        let player_index = level.add_player(player);
        let mut game = Game {
            level,
            player_index,
            level_name: "World".to_string(),
            game_mode: GameMode {
                creative: false,
                immutable_world: false,
            },
            random,
            random_mth: Random::new(0),
            tick: 0,
            mouse_dx: 0.0,
            mouse_dy: 0.0,
            mouse_rot: crate::frame::FrameState::default(),
            keys_down: Vec::new(),
            mouse_left: false,
            mouse_right: false,
            hit: None,
            hit_entity: None,
            effect_queue: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            selected_slot: 0,
            geometry_dirty: true,
            particles: crate::particle_engine::ParticleEngine::new(),
            sound: {
                let mut s = crate::sound::SoundEngine::new(crate::sound::SOUND_DISTANCE);
                s.init();
                s
            },
            inventory_ui: crate::inventory_ui::InventoryUi::new(),
            pending_sounds: Vec::new(),
            open_block_selection: false,
            remote,
            remote_synced: false,
            remote_start: Instant::now(),
            remote_sent_x: 0.0,
            remote_sent_y: 0.0,
            remote_sent_z: 0.0,
            remote_sent_rot_x: 0.0,
            remote_sent_rot_y: 0.0,
            remote_sent_item_id: 0,
            remote_sent_item_data: 0,
            remote_gui_messages: Vec::new(),
            remote_last_handler_messages: Vec::new(),
            remote_dirty_chunks: Vec::new(),
            miss_time: 0,
            cursor_x: 0,
            cursor_y: 0,
            local_player_dead: false,
            pending_in_bed_screen: false,
            pending_container_screen: None,
            pending_server_container_close: false,
            container_pos: None,
        };
        game.install_effect_listener();
        game
    }

    /// 占位玩家（用于 mem::replace 的借用规避）。
    fn empty_player(&self) -> Player {
        Player::new(
            &EntityIdCounter::new(),
            &mut Random::new(0),
            false,
            (0, 0, 0),
        )
    }

    pub fn player(&self) -> &Player {
        &self.level.entities[self.player_index]
    }

    pub fn player_mut(&mut self) -> &mut Player {
        &mut self.level.entities[self.player_index]
    }

    pub fn camera(&self) -> Camera {
        Camera::from_player(self.player())
    }

    /// 源 Minecraft::tick：一个 1/20 秒的 tick。
    pub fn tick(&mut self) {
        if self.remote.is_some() {
            self.tick_remote();
            return;
        }
        // 源 `Entity::baseTick` 在玩家移动前记录插值旧值（Entity.cpp:468-534）；Rust 玩家移动在
        // `tick_local_controls`（先于 `level.tick_entities` 的 base_tick），这里保存移动前位置，
        // tick_entities 之后恢复为相机/实体插值起点（PORT-CLIENT-139）。
        let player_prev_pos = {
            let e = &self.player().mob.entity;
            (e.x, e.y, e.z)
        };
        self.tick_local_controls();

        // 源 Level::tick 每 2 tick 调 MobSpawner::tick（Level.cpp:185-195）
        if self.tick % 2 == 0 && self.level.spawn_mobs && !self.game_mode.creative {
            let spawn_enemies = self.level.difficulty != Difficulty::Peaceful;
            mc_world::mob_spawner::tick_spawner(
                &mut self.level,
                spawn_enemies,
                true,
                &mut self.random,
            );
        }

        // 源 level->tickEntities + level->tick
        self.level.tick_entities(
            &mut self.random,
            &mut mc_world::entity::mob::ClientSideMobLevel,
        );
        self.level.tick();
        {
            // 玩家插值起点 = 移动前位置（base_tick 已被上面的移动覆盖为移动后位置）。
            let e = &mut self.player_mut().mob.entity;
            e.x_old = player_prev_pos.0;
            e.y_old = player_prev_pos.1;
            e.z_old = player_prev_pos.2;
        }
        self.tick += 1;
        // 源 `Minecraft::tick`（Minecraft.cpp:567-570）：`level->animateTick(floor(player.x), ...)` + 监听者事件落引擎（PORT-NET-143）
        let (px, py, pz) = {
            let e = &self.player().mob.entity;
            (e.x, e.y, e.z)
        };
        self.level.animate_tick(
            mc_core::mth::floor(px),
            mc_core::mth::floor(py),
            mc_core::mth::floor(pz),
        );
        self.drain_client_effects();

        // 每 tick 重算瞄准（源 GameRenderer::pick：方块 + 实体；PORT-NET-142）
        (self.hit, self.hit_entity) = self.pick_target();
        // 源 GameRenderer::pick（GameRenderer.cpp:679）：aimDirection = pickDirection
        let dir = self.camera().look_dir();
        self.player_mut().mob.aim_direction = dir;
    }

    /// 联机窗口：每帧网络交互（源 `Minecraft::update` 的 `raknetInstance->runEvents(netCallback)`，Minecraft.cpp:459-461）。
    /// 由 `PlayApp::update` 在 20Hz tick 之前每帧调用（PORT-NET-122）。
    pub fn tick_network(&mut self) {
        let mut need_listener = false;
        let Some(session) = self.remote.as_mut() else {
            return;
        };
        let now_ms = self.remote_start.elapsed().as_millis() as u64;
        if self.remote_synced {
            session.client.level = Some(std::mem::take(&mut self.level));
        }
        session.tick(now_ms);
        if session.client.level.is_some() {
            self.level = session.client.level.take().unwrap();
            self.remote_synced = true;
            if let Some(id) = session.client.local_player_entity_id {
                if let Some(idx) = self
                    .level
                    .entities
                    .iter()
                    .position(|p| p.mob.entity.entity_id == id)
                {
                    self.player_index = idx;
                }
            }
            self.game_mode.creative = session.client.is_creative;
            need_listener = true;
        }
        if session.client.level_dirty {
            session.client.level_dirty = false;
            self.geometry_dirty = true;
            session.client.dirty_chunks.clear();
            self.remote_dirty_chunks.clear();
        } else {
            // 网络层已按 16³ 子块标脏（ChunkData → 3×3 邻域整列 8 子块；UpdateBlock/Explode → 源 tileChanged ±1 子块；PORT-NET-146）。
            for s in session.client.dirty_chunks.drain(..) {
                if !self.remote_dirty_chunks.contains(&s) {
                    self.remote_dirty_chunks.push(s);
                }
            }
        }
        // 源 `ClientSideNetworkHandler::handle(ContainerOpenPacket*/ContainerClosePacket*)`（PORT-NET-137）：
        // 容器打开 → 窗口容器屏（`containerMenu->containerId`）；关闭 → 关闭容器屏。
        if let Some(packet) = session.client.pending_container_open.take() {
            self.pending_container_screen = Some(ContainerOpenRequest {
                container_id: packet.container_id,
                type_: packet.type_,
                size: packet.size,
                title: packet.title.clone(),
                pos: None,
            });
        }
        if session.client.pending_container_close {
            session.client.pending_container_close = false;
            self.pending_server_container_close = true;
        }
        // 本地预测变更（tileChanged 队列）也在每帧消费。
        self.drain_local_tile_changes();
        if need_listener {
            self.install_effect_listener();
        }
    }

    /// 取走待重建网格的脏区块（源 LevelRenderer 的脏 RenderChunk 消费，PORT-NET-130）。
    pub fn take_dirty_chunks(&mut self) -> Vec<ChunkSectionKey> {
        std::mem::take(&mut self.remote_dirty_chunks)
    }

    /// 联机会话已收到 StartGame 并同步客户端 Level（源 `minecraft->level` 非 NULL；PORT-NET-132）。
    pub fn is_remote_synced(&self) -> bool {
        self.remote.is_some() && self.remote_synced
    }

    /// 单机：`geometry_dirty` 触发全量重建（既有路径）；联机：由 `Level.client_tile_changes` 记录到按区块脏标记。
    fn mark_local_geometry_dirty(&mut self) {
        if self.remote.is_none() {
            self.geometry_dirty = true;
        }
    }

    /// 消费联机 Level 的本地预测方块变更（源 `LevelListener::tileChanged` → `LevelRenderer::tileChanged`，PORT-NET-131/145）：
    /// 每条变更按 `setDirty(x-1,y-1,z-1, x+1,y+1,z+1)` 换算 16³ 子块 `(cx,cy,cz)`（y 子块按源 yChunks=8 取模环绕）。
    fn drain_local_tile_changes(&mut self) {
        let changes = std::mem::take(&mut self.level.client_tile_changes);
        for (x, y, z) in changes {
            for s in dirty_sections_for_tile_change(x, y, z) {
                if !self.remote_dirty_chunks.contains(&s) {
                    self.remote_dirty_chunks.push(s);
                }
            }
        }
    }

    /// 窗口联机的一个 20Hz tick：本地输入/预测 + 会话世界 tick（`tickEntities` + `MultiPlayerLevel::tick`）。
    fn tick_remote(&mut self) {
        if !self.remote_synced {
            self.tick += 1;
            return;
        }
        self.tick_local_controls();
        if let Some(session) = self.remote.as_mut() {
            session.client.level = Some(std::mem::take(&mut self.level));
            session.tick_level();
            self.level = session.client.level.take().expect("session level");
        }
        // 源 `LocalPlayer::tick`（在 `level->tickEntities()` 内）的 MovePlayer/PlayerEquipment 发包（PORT-NET-123）。
        self.send_remote_updates();
        // 源 `Gui::tick` 的消息 aging（Gui.cpp:226-228）与 addMessage 同步（PORT-NET-125）。
        self.sync_remote_gui_messages();
        // 本地预测方块变更（tileChanged ±1 邻域）→ 脏区块（PORT-NET-131）。
        self.drain_local_tile_changes();
        self.tick += 1;
        // 源 `Minecraft::tick` 的 animateTick（客户端本地 Level；PORT-NET-143）
        let (px, py, pz) = {
            let e = &self.player().mob.entity;
            (e.x, e.y, e.z)
        };
        self.level.animate_tick(
            mc_core::mth::floor(px),
            mc_core::mth::floor(py),
            mc_core::mth::floor(pz),
        );
        self.drain_client_effects();
        (self.hit, self.hit_entity) = self.pick_target();
        let dir = self.camera().look_dir();
        self.player_mut().mob.aim_direction = dir;
    }

    fn remote_entity_id(&self) -> Option<i32> {
        self.remote.as_ref()?.client.local_player_entity_id
    }

    /// 源 `minecraft->raknetInstance->send(packet)`（客户端单播；非联机模式 no-op）。
    fn send_remote(&mut self, packet: Packet) {
        if let Some(session) = self.remote.as_mut() {
            session.send_packet(packet);
        }
    }

    /// 源 `GameMode::destroyBlock` 的 `RemoveBlockPacket`（GameMode.cpp:79-82，PORT-NET-123）。
    fn send_remove_block_at(&mut self, x: i32, y: i32, z: i32) {
        if let Some(entity_id) = self.remote_entity_id() {
            self.send_remote(Packet::RemoveBlock(RemoveBlockPacket {
                entity_id,
                x,
                z,
                y: y as u8,
            }));
        }
    }

    /// 源 `Gui::addMessage`/`Gui::tick`（Gui.cpp:226-228、234-254，PORT-NET-125）：把会话 handler 的消息队列
    /// （newest-first，最多 30 条）同步到 HUD 的 `(text, ticks)`：新消息 ticks=0，旧消息每 tick +1。
    fn sync_remote_gui_messages(&mut self) {
        let Some(session) = self.remote.as_ref() else {
            return;
        };
        let handler = &session.client.handler.messages;
        let old = &self.remote_last_handler_messages;
        // handler 只在头部插入新消息、超过 30 条从尾部丢弃：找出新消息条数 k（handler[k..] == old 的前缀）。
        let new_count = if old.is_empty() {
            handler.len()
        } else {
            let mut found = handler.len();
            for k in 0..handler.len() {
                let common = handler.len() - k;
                if common <= old.len() && handler[k..] == old[..common] {
                    found = k;
                    break;
                }
            }
            found
        };
        let mut updated = Vec::with_capacity(handler.len());
        for (i, msg) in handler.iter().enumerate() {
            let ticks = if i < new_count {
                0
            } else {
                self.remote_gui_messages
                    .get(i - new_count)
                    .map(|(_, t)| t.saturating_add(1))
                    .unwrap_or(0)
            };
            updated.push((msg.clone(), ticks));
        }
        self.remote_gui_messages = updated;
        self.remote_last_handler_messages = handler.clone();
    }

    /// 源 `LocalPlayer::tick`（LocalPlayer.cpp:117-142）：位置/旋转超过阈值发 `MovePlayerPacket`（y 减 heightOffset、
    /// 记录原 y），选中物品 id/aux 变化发 `PlayerEquipmentPacket`。
    fn send_remote_updates(&mut self) {
        let Some(entity_id) = self.remote_entity_id() else {
            return;
        };
        let Some(player) = self
            .level
            .entities
            .iter()
            .find(|p| p.mob.entity.entity_id == entity_id)
        else {
            return;
        };
        let (x, y, z, x_rot, y_rot, height_offset) = {
            let e = &player.mob.entity;
            (e.x, e.y, e.z, e.x_rot, e.y_rot, e.height_offset)
        };
        let selected = player.inventory.get_selected();
        let (item_id, item_data) = match selected {
            Some(it) if it.count > 0 => (it.id, it.aux()),
            _ => (0, 0),
        };
        let mut packets = Vec::new();
        if (x - self.remote_sent_x).abs() > 0.1
            || (y - self.remote_sent_y).abs() > 0.01
            || (z - self.remote_sent_z).abs() > 0.1
            || (self.remote_sent_rot_x - x_rot).abs() > 1.0
            || (self.remote_sent_rot_y - y_rot).abs() > 1.0
        {
            packets.push(Packet::MovePlayer(MovePlayerPacket {
                entity_id,
                x,
                y: y - height_offset,
                z,
                x_rot,
                y_rot,
            }));
            self.remote_sent_x = x;
            self.remote_sent_y = y;
            self.remote_sent_z = z;
            self.remote_sent_rot_x = x_rot;
            self.remote_sent_rot_y = y_rot;
        }
        if item_id != self.remote_sent_item_id || item_data != self.remote_sent_item_data {
            self.remote_sent_item_id = item_id;
            self.remote_sent_item_data = item_data;
            packets.push(Packet::PlayerEquipment(PlayerEquipmentPacket {
                entity_id,
                item_id: item_id as u16,
                item_aux_value: item_data as u16,
            }));
        }
        if let Some(session) = self.remote.as_mut() {
            for packet in packets {
                session.send_packet(packet);
            }
        }
    }

    /// 本地输入/预测/UI 侧（单机与联机共用）：鼠标转头、输入移动、破坏进度、粒子/声音/快捷栏 tick。
    fn tick_local_controls(&mut self) {
        // 源 `Minecraft::tick`（Minecraft.cpp:560-561）：`level->difficulty = options.difficulty;`
        // `if (level->isClientSide) level->difficulty = Difficulty::EASY;`（PORT-NET-136）。
        // Rust Game 未持有 Options：单机取默认 NORMAL（Options 默认值），联机客户端 EASY。
        self.level.difficulty = if self.level.is_client_side {
            Difficulty::Easy
        } else {
            Difficulty::Normal
        };
        // 源 `Minecraft::tick`（Minecraft.cpp:509）：`if (missTime > 0) missTime--;`。
        if self.miss_time > 0 {
            self.miss_time -= 1;
        }
        // 源 `Minecraft::tick` 不做鼠标转头：`GameRenderer::render` 每帧按 `deltaT * _rotXlast` 转头
        // （PORT-CLIENT-138；见 `Game::frame_rotation`）。此处不得再消费 `mouse_dx/mouse_dy`：
        // 旧路径按 `sens` 结算，与 `frame_rotation`（`sens*4` + pow 加速）系数不同，
        // 鼠标事件落在 tick 边界时旋转量会跳变（实机报告"旋转卡顿"）。

        // 源 LocalPlayer::tick → aiStep：输入 → 移动
        let (fwd, strafe) = self.wasd_input();
        let old_y = self.player().mob.entity.y;
        {
            // 源 LocalPlayer::tick：先 moveRelative 再由 aiStep/travel 做碰撞求解。
            // Level 只读借给 travel，故先把玩家移出 entities（值语义）。
            let placeholder = self.empty_player();
            let mut player =
                std::mem::replace(&mut self.level.entities[self.player_index], placeholder);
            // 源 LocalPlayer::updateAi（LocalPlayer.cpp:276-277）：xxa = input->xa、yya = input->ya。
            // KeyboardInput::tick（KeyboardInput.cpp:49-53）：前进 → ya++、左移 → xa++。
            player.mob.xxa = strafe;
            player.mob.yya = fwd;
            player.mob.jumping = self.keys_down.contains(&mc_platform::window::key::SPACE);
            // aiStep 内部做 moveRelative + travel（源 Mob::aiStep :731-737）
            let mut travel_level = WorldTravelLevel::new(&self.level);
            player.mob.ai_step(&mut travel_level);
            self.level.entities[self.player_index] = player;
        }
        // 源 `Entity::move` 末尾 `checkFallDamage(ya, onGround)`（Entity.cpp:290）：
        // LocalPlayer 的摔伤动作（PORT-NET-135）：ya = 实际 y 位移。
        let ya = self.player().mob.entity.y - old_y;
        self.check_local_fall_damage(ya);

        // 源 gameMode->tick：破坏进度（SurvivalMode::continueDestroyBlock）
        // 源 `Minecraft::handleMouseDown`（Minecraft.cpp:917-942）：使用物品中提前返回，
        // 仅当（左键未按下且 use 键未按下）时 `releaseUsingItem`。
        if !self.player().use_item.is_null() {
            let use_key_down = self.keys_down.contains(&(b'U' as i32));
            if !self.mouse_left && !use_key_down {
                self.release_using_item();
            }
        } else if self.mouse_left {
            if let Some(target) = self.hit_entity {
                // 源 `handleMouseDown`（Minecraft.cpp:931-940）：命中实体非 TILE → `stopDestroyBlock`；
                // `handleBuildAction` 每 tick（左键按住）实体 ATTACK 分支（:955-973；PORT-NET-142）。
                survival_stop_destroy(&mut self.level);
                if self.miss_time == 0 {
                    self.attack_entity(target);
                }
            } else if let Some((x, y, z, face)) = self.hit {
                let speed = 1.0 / Self::block_destroy_time(&self.level, x, y, z);
                let game_mode = GameMode {
                    creative: self.game_mode.creative,
                    immutable_world: self.game_mode.immutable_world,
                };
                let block_id = self.level.get_tile(x, y, z);
                let block_data = self.level.get_data(x, y, z);
                if survival_continue_destroy(&mut self.level, &game_mode, speed, x, y, z, face) {
                    self.mark_local_geometry_dirty();
                    // 源 ParticleEngine::destroy + 破坏音效
                    self.spawn_destroy_particles(x, y, z);
                    let (fx, fy, fz) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                    self.play_sound("random.pop", fx, fy, fz, 0.2, 1.0);
                    // 源：destroy → spawnAtLocation(ItemEntity) → 玩家拾取。
                    // ItemEntity 与拾取判定属后续卡，此处直接入包（差异登记 D-5）。
                    if !self.game_mode.creative && block_id > 0 {
                        let mut item =
                            mc_world::item_instance::ItemInstance::new(block_id, 1, block_data);
                        self.player_mut().inventory.add(&mut item);
                    }
                    // 源 `GameMode::destroyBlock`（GameMode.cpp:79-82）：破坏成功 → RemoveBlockPacket。
                    self.send_remove_block_at(x, y, z);
                }
            }
        } else {
            survival_stop_destroy(&mut self.level);
        }

        // 源 Minecraft::tick → particleEngine->tick（每 tick 推进一次）
        {
            let world = ParticleWorld { level: &self.level };
            let mut engine = std::mem::take(&mut self.particles);
            // 源 `ParticleEngine::tick` 使用 `Entity::sharedRandom`/`Mth::_rand`（PORT-NET-145：Lava tick smoke 生成）。
            let mut shared = self.random.clone();
            let mut mth = self.random_mth.clone();
            engine.tick_with_randoms(&world, &mut shared, &mut mth);
            self.particles = engine;
            self.random = shared;
            self.random_mth = mth;
        }
        // 源 SoundEngine::update：听者跟随玩家插值位置
        {
            let p = &self.level.entities[self.player_index].mob.entity;
            self.sound.update(p.x, p.y, p.z, p.y_rot);
        }
        // 源 Gui::tick 的快捷栏部分
        {
            let creative = self.game_mode.creative;
            let left = self.mouse_left;
            let (cx, cy) = (self.cursor_x, self.cursor_y);
            let mut ui = std::mem::take(&mut self.inventory_ui);
            let dropped = ui.tick(creative, left, cx, cy);
            self.inventory_ui = ui;
            if let Some(slot) = dropped {
                self.drop_inventory_slot(slot, false);
                // 源 Gui::tickItemDrop（Gui.cpp:462）：`level->playSound(player, "random.pop", 0.3f, 1)`
                let (x, y, z) = {
                    let e = &self.player().mob.entity;
                    (e.x, e.y, e.z)
                };
                self.play_sound("random.pop", x, y, z, 0.3, 1.0);
            }
        }
        // 本地玩家死亡（源 LocalPlayer::die 的客户端动作；PORT-NET-135）
        self.check_local_player_death();
    }

    /// 源 Inventory::getDestroySpeed 的近似（石头 1.5 → 1/1.5 per tick）。
    fn block_destroy_time(level: &Level, x: i32, y: i32, z: i32) -> f32 {
        let id = level.get_tile(x, y, z) as u8;
        mc_world::tile_table::tile(id)
            .map(|t| {
                if t.destroy_speed > 0.0 {
                    t.destroy_speed
                } else {
                    1.0
                }
            })
            .unwrap_or(1.0)
    }

    /// WASD 输入（源 LocalPlayer::tick 的 xxa/yya 计算）。
    fn wasd_input(&self) -> (f32, f32) {
        let mut fwd = 0.0;
        let mut strafe = 0.0;
        for k in &self.keys_down {
            match *k {
                k if k == b'W' as i32 => fwd += 1.0,
                k if k == b'S' as i32 => fwd -= 1.0,
                k if k == b'A' as i32 => strafe += 1.0,
                k if k == b'D' as i32 => strafe -= 1.0,
                _ => {}
            }
        }
        (fwd, strafe)
    }

    /// 源 GameRenderer::pick：视线 5 格内的第一个方块（`pick_target` 的方块部分；PORT-NET-142）。
    pub fn pick(&self) -> Option<(i32, i32, i32, i32)> {
        self.pick_tile().map(|(x, y, z, f, _)| (x, y, z, f))
    }

    /// 方块视线采样（返回命中距离 `t`，供实体拾取的 `dist` 判定）。
    fn pick_tile(&self) -> Option<(i32, i32, i32, i32, f32)> {
        let cam = self.camera();
        let (dx, dy, dz) = cam.look_dir();
        let range = GameMode::pick_range();
        let steps = (range * 16.0) as i32;
        let mut last_empty = (0, 0, 0);
        for i in 0..steps {
            let t = i as f32 / steps as f32 * range;
            let x = mc_core::mth::floor(cam.x + dx * t);
            let y = mc_core::mth::floor(cam.y + dy * t);
            let z = mc_core::mth::floor(cam.z + dz * t);
            if self.level.get_tile(x, y, z) != 0 {
                // 面 = 与上一格相对的方向
                let face = if x != last_empty.0 {
                    if x > last_empty.0 {
                        4
                    } else {
                        5
                    }
                } else if y != last_empty.1 {
                    if y > last_empty.1 {
                        0
                    } else {
                        1
                    }
                } else if z > last_empty.2 {
                    2
                } else {
                    3
                };
                return Some((x, y, z, face, t));
            }
            last_empty = (x, y, z);
        }
        None
    }

    /// 源 `GameRenderer::pick`（GameRenderer.cpp:648-736）的方块 + 实体拾取（PORT-NET-142）。
    ///
    /// - 方块：`pick_tile`（既有采样，距离 `t` 近似源 `clip` 命中距离）；
    /// - 实体：`from = cameraTargetPlayer->getPos(a)`、`pickDirection = getViewVector(a)`、
    ///   `range = creative ? 12 : min(dist, 3)`、`pv = pickDirection * range`、
    ///   `aabb = player.bb.expand(pv).grow(1,1,1)`；候选（除本地玩家）按 `isPickable()` 过滤；
    ///   `rr = getPickRadius()`（全部 0.1，源未覆写）、`bb = e.bb.grow(rr)`、`clip(from,to)`；
    ///   `bb.contains(from)` → 选中且 `nearest=0`（后续包含者覆盖）；否则 `dd = from.distanceTo(hit.pos)`，
    ///   `dd < nearest || nearest == 0` → 选中；最终 `nearest < dist` 才覆盖方块命中（`hitResult = ENTITY`）。
    ///
    /// 候选顺序：players → mobs → primed_tnts → falling_tiles（源按区块实体表顺序；差异登记）。
    pub fn pick_target(&self) -> PickTarget {
        if !self.player().mob.is_alive() {
            return (None, None);
        }
        let tile = self.pick_tile();
        let range0 = GameMode::pick_range();
        let mut dist = match &tile {
            Some((_, _, _, _, t)) => *t,
            None => range0,
        };
        let range = if self.game_mode.creative {
            12.0
        } else {
            if dist > 3.0 {
                dist = 3.0;
            }
            dist
        };
        let cam = self.camera();
        let (dx, dy, dz) = cam.look_dir();
        let from = mc_world::phys::vec3::Vec3::new(cam.x, cam.y, cam.z);
        let to = from.add(dx * range, dy * range, dz * range);
        let me = self.player().mob.entity.entity_id;
        let pbb = self.player().mob.entity.bb;
        let aabb = pbb
            .expand(dx * range, dy * range, dz * range)
            .grow(1.0, 1.0, 1.0);
        type Candidate = (i32, mc_world::phys::aabb::AABB);
        let mut cands: Vec<Candidate> = Vec::new();
        for p in &self.level.entities {
            let e = &p.mob.entity;
            if e.entity_id == me || e.removed {
                continue;
            }
            // 源 Player 继承 Mob::isPickable() = !removed
            if e.bb.intersects(&aabb) {
                cands.push((e.entity_id, e.bb));
            }
        }
        for m in &self.level.mobs {
            if !m.is_pickable() {
                continue;
            }
            if m.entity.bb.intersects(&aabb) {
                cands.push((m.entity.entity_id, m.entity.bb));
            }
        }
        for t in &self.level.primed_tnts {
            if !t.is_pickable() {
                continue;
            }
            if t.entity.bb.intersects(&aabb) {
                cands.push((t.entity.entity_id, t.entity.bb));
            }
        }
        for f in &self.level.falling_tiles {
            if !f.is_pickable() {
                continue;
            }
            if f.entity.bb.intersects(&aabb) {
                cands.push((f.entity.entity_id, f.entity.bb));
            }
        }
        let mut hovered: Option<i32> = None;
        let mut nearest = 0.0f32;
        for (eid, bb) in cands {
            // 源 `getPickRadius()` 基类 0.1（本项目无覆写）
            let rr = 0.1f32;
            let bb = bb.grow(rr, rr, rr);
            let hit = bb.clip(&from, &to);
            if bb.contains(&from) {
                if nearest >= 0.0 {
                    hovered = Some(eid);
                    nearest = 0.0;
                }
            } else if hit.is_hit() {
                let dd = from.distance_to(&hit.pos);
                if dd < nearest || nearest == 0.0 {
                    hovered = Some(eid);
                    nearest = dd;
                }
            }
        }
        if let Some(id) = hovered {
            if nearest < dist {
                return (None, Some(id));
            }
        }
        (tile.map(|(x, y, z, f, _)| (x, y, z, f)), None)
    }

    /// 源 `ParticleEngine::destroy`（ParticleEngine.cpp:100-119）：破坏方块碎屑。
    pub fn spawn_destroy_particles(&mut self, x: i32, y: i32, z: i32) {
        let world = ParticleWorld { level: &self.level };
        let mut engine = std::mem::take(&mut self.particles);
        let mut shared = self.random.clone();
        let mut mth = self.random_mth.clone();
        engine.destroy(&world, x, y, z, &mut shared, &mut mth);
        self.particles = engine;
        self.random = shared;
        self.random_mth = mth;
    }

    /// 源 `Level::playSound`（Level.cpp）→ `SoundEngine::play`。
    pub fn play_sound(&mut self, name: &str, x: f32, y: f32, z: f32, volume: f32, pitch: f32) {
        self.pending_sounds.push(SoundRequest {
            name: name.to_string(),
            x,
            y,
            z,
            volume,
            pitch,
            ui: false,
        });
    }

    /// 源 `SoundEngine::playUI`。
    pub fn play_ui_sound(&mut self, name: &str, volume: f32, pitch: f32) {
        self.pending_sounds.push(SoundRequest {
            name: name.to_string(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            volume,
            pitch,
            ui: true,
        });
    }

    /// 取出本 tick 全部已解析的音效（名字 → 具体文件 + 音量 + 音调）。
    ///
    /// 源在 `play` 内即时解析；这里延迟到帧末，便于平台后端批量提交。
    pub fn drain_sounds(&mut self) -> Vec<(crate::sound::SoundDesc, f32, f32)> {
        let reqs = std::mem::take(&mut self.pending_sounds);
        let mut out = Vec::new();
        for r in reqs {
            let played = if r.ui {
                self.sound.play_ui(&r.name, r.volume, r.pitch)
            } else {
                self.sound.play(&r.name, r.x, r.y, r.z, r.volume, r.pitch)
            };
            if let Some(v) = played {
                out.push(v);
            }
        }
        out
    }

    /// 源 `LocalPlayer::swing`（LocalPlayer.cpp:388-397）：`Mob::swing()`，`swingTime == -1` 时发 `AnimatePacket(Swing)`
    /// （PORT-NET-127）。
    fn swing_local(&mut self) {
        self.player_mut().mob.swing();
        if self.remote.is_some() && self.player().mob.swing_time == -1 {
            if let Some(entity_id) = self.remote_entity_id() {
                self.send_remote(Packet::Animate(AnimatePacket {
                    action: AnimatePacket::SWING,
                    entity_id,
                }));
            }
        }
    }

    /// 源 `Minecraft::handleBuildAction` 实体 ATTACK 分支（Minecraft.cpp:968-973；PORT-NET-142）：
    /// `player->swing(); InteractPacket(Attack, player->entityId, targetId); raknetInstance->send; gameMode->attack(player, entity);`。
    fn attack_entity(&mut self, target_id: i32) {
        self.swing_local();
        let player_id = self.player().mob.entity.entity_id;
        self.send_remote(Packet::Interact(InteractPacket {
            action: interact::ATTACK,
            source_id: player_id,
            target_id,
        }));
        // 源 `GameMode::attack`（GameMode.cpp:39-45）：noPvP && isPlayer / noPvM && isMob → return；否则 player->attack(entity)。
        if self.level.adventure_settings.no_pvp
            && self
                .level
                .entities
                .iter()
                .any(|p| p.mob.entity.entity_id == target_id)
        {
            return;
        }
        if self.level.adventure_settings.no_pvm
            && self
                .level
                .mobs
                .iter()
                .any(|m| m.entity.entity_id == target_id)
        {
            return;
        }
        self.player_attack(target_id);
    }

    /// 源 `GameMode::interact`（GameMode.cpp:34-36）→ `Player::interact(entity)`（Player.cpp:696-712；PORT-NET-142）。
    fn interact_entity(&mut self, target_id: i32) {
        let player_id = self.player().mob.entity.entity_id;
        self.send_remote(Packet::Interact(InteractPacket {
            action: interact::INTERACT,
            source_id: player_id,
            target_id,
        }));
        self.player_interact(target_id);
    }

    /// 源 `Entity::interactPreventDefault()`（Entity.cpp:924-926）：默认 false；唯一覆写 TripodCamera 未移植（差异登记）。
    fn interact_prevent_default(&self, _target_id: i32) -> bool {
        false
    }

    /// 源 `Player::attack(Entity*)`（Player.cpp:719-731；PORT-NET-142）：
    /// `dmg = inventory->getAttackDamage(entity)`；`dmg > 0` → `entity->hurt(this, dmg)`；
    /// `item && entity->isMob() && !abilities.instabuild` → `item->hurtEnemy(mob)`；count<=0 清选中槽。
    fn player_attack(&mut self, target_id: i32) {
        let dmg = self.level.entities[self.player_index]
            .inventory
            .attack_damage();
        if dmg <= 0 {
            return;
        }
        let (ax, az) = {
            let e = &self.level.entities[self.player_index].mob.entity;
            (e.x, e.z)
        };
        let mut target_mob = false;
        if let Some(mi) = self
            .level
            .mobs
            .iter()
            .position(|m| m.entity.entity_id == target_id)
        {
            // 源 `Mob::hurt(source, dmg)`（Mob.cpp:391-441）：source_pos=(attacker.x, attacker.z)；
            // 客户端 `isClientSide` → 早退（伤害由服务端广播），单机真实结算；
            // 经 `WorldMobLevel`（PORT-NET-135）透传 `level.is_client_side` 与掉落/音效。
            target_mob = true;
            let mut mob = self.level.mobs.remove(mi);
            let (mx, my, mz) = (mob.entity.x, mob.entity.y, mob.entity.z);
            let sounds = {
                let mut ml = WorldMobLevel {
                    level: &mut self.level,
                    sounds: Vec::new(),
                };
                mob.hurt_base(dmg, Some((ax, az)), &mut ml, &mut self.random);
                ml.sounds
            };
            self.level.mobs.insert(mi, mob);
            self.flush_mob_sounds_at(sounds, mx, my, mz);
        } else if let Some(pi) = self
            .level
            .entities
            .iter()
            .position(|p| p.mob.entity.entity_id == target_id)
        {
            // 源 `Player::hurt(source, dmg)`（Player.cpp:665-694）：source 为玩家（非 BaseEnemy/Arrow）→ is_hostile=false。
            let placeholder = self.empty_player();
            let mut target = std::mem::replace(&mut self.level.entities[pi], placeholder);
            let difficulty = self.level.difficulty;
            let sounds = {
                let mut ml = WorldMobLevel {
                    level: &mut self.level,
                    sounds: Vec::new(),
                };
                target.hurt(dmg, false, difficulty, &mut ml, &mut self.random);
                ml.sounds
            };
            let (tx, ty, tz) = {
                let e = &target.mob.entity;
                (e.x, e.y, e.z)
            };
            self.level.entities[pi] = target;
            self.flush_mob_sounds_at(sounds, tx, ty, tz);
        } else if let Some(ii) = self
            .level
            .item_entities
            .iter()
            .position(|it| it.entity.entity_id == target_id)
        {
            // 源 `Entity::hurt(int)` 虚分派：`ItemEntity::hurt(dmg)`（ItemEntity.cpp 健康值）；非 Mob → 无 item hurtEnemy。
            self.level.item_entities[ii].hurt(dmg);
        }
        // PrimedTnt/FallingTile 源未覆写 hurt（Entity::hurt → markHurt + false），无可观测效果。
        if target_mob && !self.level.entities[self.player_index].abilities.instabuild {
            if let Some(mut item) = self.level.entities[self.player_index]
                .inventory
                .get_selected()
            {
                item.hurt_enemy();
                let selected = self.level.entities[self.player_index].inventory.selected;
                if item.count <= 0 {
                    self.level.entities[self.player_index]
                        .inventory
                        .base
                        .clear_slot(selected);
                } else {
                    self.level.entities[self.player_index].set_carried_item(Some(item));
                }
            }
        }
    }

    /// 源 `Player::interact(Entity*)`（Player.cpp:696-712；PORT-NET-142）：
    /// `if (entity->interact(this)) return;` → `item && entity->isMob()` → `item->interactEnemy(mob)`；count<=0 清选中槽。
    fn player_interact(&mut self, target_id: i32) {
        let Some(mi) = self
            .level
            .mobs
            .iter()
            .position(|m| m.entity.entity_id == target_id)
        else {
            return;
        };
        let mut mob = self.level.mobs.remove(mi);
        // 源 `Sheep::interact`（Sheep.cpp:87-103）：剪毛（Shears）；其余已移植生物 `interact` 返回 super(false)。
        let handled = if mob.entity.entity_type == mc_world::entity::mob::kinds::mob_types::SHEEP {
            mc_world::entity::mob::kinds::sheep_interact(
                &mut self.level,
                &mut mob,
                self.player_index,
            )
        } else {
            false
        };
        if !handled {
            // 源 `ItemInstance::interactEnemy(Mob*)` 虚分派：仅 `DyePowderItem` 有覆写（染羊；PORT-NET-098）。
            if let Some(mut item) = self.level.entities[self.player_index]
                .inventory
                .get_selected()
            {
                mc_world::entity::mob::kinds::dye_interact_enemy(&mut item, &mut mob);
                let selected = self.level.entities[self.player_index].inventory.selected;
                if item.count <= 0 {
                    self.level.entities[self.player_index]
                        .inventory
                        .base
                        .clear_slot(selected);
                } else {
                    self.level.entities[self.player_index].set_carried_item(Some(item));
                }
            }
        }
        self.level.mobs.insert(mi, mob);
    }

    /// 源 `MobLevel::play_sound` 的实体位置版本（`Level::playSound(Entity*, name, volume, pitch)`：
    /// `entity->x, entity->y - heightOffset, entity->z`；PORT-NET-142 用于被攻击生物 hurt 音）。
    fn flush_mob_sounds_at(&mut self, sounds: Vec<String>, x: f32, y: f32, z: f32) {
        for name in sounds {
            self.play_sound(&name, x, y, z, 1.0, 1.0);
        }
    }

    /// 源 GameMode::startDestroyBlock（创造模式一次破坏；生存累积）。
    pub fn start_destroy(&mut self) {
        if let Some((x, y, z, face)) = self.hit {
            if self.game_mode.creative {
                if self.game_mode.destroy_block(&mut self.level, x, y, z, face) {
                    self.mark_local_geometry_dirty();
                    self.send_remove_block_at(x, y, z);
                }
            } else if survival_continue_destroy(
                &mut self.level,
                &self.game_mode,
                0.0,
                x,
                y,
                z,
                face,
            ) {
                self.send_remove_block_at(x, y, z);
            }
        }
    }

    /// 源 GameMode::useItemOn（右键放置）。
    /// 返回是否被方块/物品使用吸收（源 `mayUse=false` 条件：`useItemOn` 返回 true）。
    pub fn use_item_on(&mut self) -> bool {
        let Some((x, y, z, face)) = self.hit else {
            return false;
        };
        // 源 `GameMode::useItemOn`（GameMode.cpp:92-95）：客户端先发 UseItemPacket（物品可为空）。
        if let Some(entity_id) = self.remote_entity_id() {
            let item = self
                .player()
                .inventory
                .get_selected()
                .unwrap_or_else(mc_world::item_instance::ItemInstance::null);
            self.send_remote(Packet::UseItem(UseItemPacket {
                x,
                y,
                z,
                face,
                click_x: 0.5,
                click_y: 0.5,
                click_z: 0.5,
                entity_id,
                item_id: item.id as i16,
                item_data: item.aux() as u8,
                item,
            }));
        }
        // 源 `GameMode::useItemOn`（GameMode.cpp:96-99）：方块 `use` 优先于物品使用（PORT-NET-137）。
        let tile_id = self.level.get_tile(x, y, z);
        if tile_id > 0 && self.use_tile_on_client(tile_id, x, y, z) {
            return true;
        }
        let selected = self.player().inventory.get_selected();
        let Some(item) = selected else {
            return false;
        };
        if item.is_null() {
            return false;
        }
        let mut item_ref = mc_world::game_mode::ItemRef {
            id: item.id,
            aux: item.aux(),
            count: item.count,
        };
        let placed = self.game_mode.use_item_on(
            &mut self.level,
            Some(&mut item_ref),
            x,
            y,
            z,
            face,
            (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
        );
        if placed {
            self.mark_local_geometry_dirty();
            // 源 `handleBuildAction`（Minecraft.cpp:1003-1005）：useItemOn 成功 → `player->swing()`。
            self.swing_local();
        }
        if placed && !self.game_mode.creative {
            // 消耗（源 :110 SurvivalMode 直接使用 → count--）
            let selected_slot = self.selected_slot;
            let linked = self.player().inventory.base.linked_slots[selected_slot as usize];
            self.player_mut().inventory.base.remove_item(linked, 1);
        }
        placed
    }

    // ---- PORT-NET-137：方块 use 触发（床/容器界面；STOP_SLEEPING / ContainerClose 链路） ----

    /// 取走 InBedScreen 弹出请求（`LocalPlayer::startSleepInBed` → `setScreen(new InBedScreen())`）。
    pub fn take_in_bed_screen(&mut self) -> bool {
        std::mem::take(&mut self.pending_in_bed_screen)
    }

    /// 取走容器界面打开请求（单机 Tile::use 或联机 ContainerOpenPacket）。
    pub fn take_container_screen(&mut self) -> Option<ContainerOpenRequest> {
        self.pending_container_screen.take()
    }

    /// 取走服务器 `ContainerClosePacket` 触发的关闭容器屏请求（窗口层消费）。
    pub fn take_server_container_close(&mut self) -> bool {
        std::mem::take(&mut self.pending_server_container_close)
    }

    /// 源 `Tile::use` 子集（PORT-NET-137）：床（BedTile::use）/ 容器（Chest/Furnace/Workbench/Stonecutter）。
    /// 返回是否吞掉物品使用（源 `GameMode::useItemOn` 的 `t > 0 && Tile::use(...) → true`）。
    fn use_tile_on_client(&mut self, tile_id: i32, x: i32, y: i32, z: i32) -> bool {
        // 源 `TntTile::use`（TntTile.h:58-66，PORT-CLIENT-136）：打火石 → hurt(1) + destroy(EXPLODE_BIT) + setTile(0)。
        if tile_id == mc_world::tile_tnt::TNT_TILE_ID {
            let player_idx = self.player_index;
            let mut random = self.random.clone();
            let handled =
                mc_world::tile_tnt::use_tile(&mut self.level, x, y, z, player_idx, &mut random);
            self.random = random;
            if handled {
                self.mark_local_geometry_dirty();
                return true;
            }
        }
        // 源 `DoorTile::use`（DoorTile.cpp:110-126）：铁门恒吞（无变化/无声音）；木门切下格 OPEN 位 + SOUND_OPEN_DOOR。
        if tile_id == mc_world::tile_door::DOOR_WOOD_ID as i32
            || tile_id == mc_world::tile_door::DOOR_IRON_ID as i32
        {
            let (handled, changed, play_sound) =
                mc_world::tile_door::use_tile(&mut self.level, x, y, z);
            if handled {
                if changed.is_some() {
                    self.mark_local_geometry_dirty();
                }
                if play_sound {
                    self.play_door_sound(x, y, z);
                }
                return true;
            }
        }
        // 源 `TrapDoorTile::use` / `FenceGateTile::use`（TrapDoorTile.cpp:65-73、FenceGateTile.h:70-87）：
        // 活板门 96 / 栅栏门 107；栅栏门打开方向用玩家 yRot。
        if tile_id == mc_world::tile_use::TRAPDOOR_ID as i32
            || tile_id == mc_world::tile_use::FENCE_GATE_ID as i32
        {
            let y_rot = self.player().mob.entity.y_rot;
            let (handled, changed, play_sound) =
                mc_world::tile_use::use_tile(&mut self.level, x, y, z, y_rot);
            if handled {
                if changed.is_some() {
                    self.mark_local_geometry_dirty();
                }
                if play_sound {
                    self.play_door_sound(x, y, z);
                }
                return true;
            }
        }
        // 源 `RedStoneOreTile::use`（RedStoneOreTile.h:40-45）：interact 点亮后返回基类 false（不吞物品使用）。
        if (tile_id == mc_world::tile_use::REDSTONE_ORE_ID as i32
            || tile_id == mc_world::tile_use::REDSTONE_ORE_LIT_ID as i32)
            && mc_world::tile_use::redstone_ore_interact(&mut self.level, x, y, z)
        {
            self.mark_local_geometry_dirty();
        }
        if tile_id == mc_world::bed::BED_TILE_ID as i32 {
            self.use_bed(x, y, z);
            return true;
        }
        let is_container = tile_id == mc_world::tile_use::CHEST_ID as i32
            || tile_id == mc_world::tile_use::WORKBENCH_ID as i32
            || tile_id == mc_world::tile_use::FURNACE_ID as i32
            || tile_id == mc_world::tile_use::FURNACE_LIT_ID as i32
            || tile_id == mc_world::tile_use::STONECUTTER_ID as i32;
        if !is_container {
            return false;
        }
        if self.level.is_client_side {
            // 源 `ChestTile/FurnaceTile/Workbench*/StonecutterTile::use`：`if (level->isClientSide) return true;`
            // （界面由 `ContainerOpenPacket` 打开）
            return true;
        }
        // 单机：`LocalPlayer::openContainer/openFurnace/startCrafting/startStonecutting`（仅非创造模式打开界面）
        if !self.game_mode.creative {
            let (type_, title, size) = match tile_id {
                id if id == mc_world::tile_use::CHEST_ID as i32 => (0u8, "Chest".to_string(), 27u8),
                id if id == mc_world::tile_use::FURNACE_ID as i32
                    || id == mc_world::tile_use::FURNACE_LIT_ID as i32 =>
                {
                    (2u8, "Furnace".to_string(), 3u8)
                }
                id if id == mc_world::tile_use::WORKBENCH_ID as i32 => {
                    (1u8, "Crafting".to_string(), 0u8)
                }
                _ => (1u8, "Stonecutter".to_string(), 0u8),
            };
            self.pending_container_screen = Some(ContainerOpenRequest {
                container_id: 0,
                type_,
                size,
                title,
                pos: Some((x, y, z)),
            });
            self.container_pos = Some((x, y, z));
        }
        true
    }

    /// 源 `LevelRenderer::levelEvent` 的 `SOUND_OPEN_DOOR` 分支（LevelRenderer.cpp:1285-1294）：
    /// `Mth::random() < 0.5` → `random.door_open`，否则 `random.door_close`；
    /// 位置 `(x+0.5, y+0.5, z+0.5)`，音量 1，`pitch = level->random.nextFloat()*0.1 + 0.9`。
    fn play_door_sound(&mut self, x: i32, y: i32, z: i32) {
        let opening = self.random_mth.next_float() < 0.5;
        let pitch = self.random.next_float() * 0.1 + 0.9;
        let name = if opening {
            "random.door_open"
        } else {
            "random.door_close"
        };
        self.play_sound(
            name,
            x as f32 + 0.5,
            y as f32 + 0.5,
            z as f32 + 0.5,
            1.0,
            pitch,
        );
    }

    /// 源 `BedTile::use`（BedTile.cpp:19-91）的客户端可观察子集（PORT-NET-137）。
    ///
    /// 差异登记：`level->dimension->mayRespawn()` 炸弹分支（0.6.1 仅 Overworld，恒可重生）省略；
    /// `displayClientMessage` 的单机 HUD 消息未接。
    fn use_bed(&mut self, x: i32, y: i32, z: i32) {
        if self.player().is_sleeping() {
            let (bx, by, bz) = self.player().bed_position;
            let dims_match = (bx == x) as i32 + (by == y) as i32 + (bz == z) as i32;
            let max_dist = (bx - x).abs().max((by - y).abs()).max((bz - z).abs());
            if dims_match >= 2 && max_dist < 3 {
                self.stop_sleeping(false, true, true);
                return;
            }
        }
        if self.level.is_client_side {
            return;
        }
        let (mut x, mut z) = (x, z);
        let mut data = self.level.get_data(x, y, z);
        if !mc_world::bed::is_head_piece(data) {
            let dir = mc_world::bed::direction(data) as usize;
            x += mc_world::bed::HEAD_DIRECTION_OFFSETS[dir].0;
            z += mc_world::bed::HEAD_DIRECTION_OFFSETS[dir].1;
            if self.level.get_tile(x, y, z) != mc_world::bed::BED_TILE_ID as i32 {
                return;
            }
            data = self.level.get_data(x, y, z);
        }
        if mc_world::bed::is_occupied(data) {
            let sleeping_here = self
                .level
                .entities
                .iter()
                .any(|p| p.is_sleeping() && p.bed_position == (x, y, z));
            if !sleeping_here {
                mc_world::bed::set_occupied(&mut self.level, x, y, z, false);
            } else {
                return;
            }
        }
        let placeholder = self.empty_player();
        let mut player =
            std::mem::replace(&mut self.level.entities[self.player_index], placeholder);
        let result = player.start_sleep_in_bed(&mut self.level, x, y, z);
        self.level.entities[self.player_index] = player;
        if result == mc_world::entity::mob::player::bed_sleeping_result::OK {
            mc_world::bed::set_occupied(&mut self.level, x, y, z, true);
            self.pending_in_bed_screen = true;
        }
    }

    // ---- PORT-NET-135：LocalPlayer / GameMode 的动作包触发 ----

    /// 源 `ItemInstance::use` → `Item::use` 的本地子集（FoodItem / BowlFoodItem / BowItem；
    /// 其余物品 `Item::use` 无状态）。
    fn item_use_local(&mut self, item: &ItemInstance) {
        let Some(def) = item.item_def() else {
            return;
        };
        let is_client_side = self.level.is_client_side;
        match &def.kind {
            ItemKind::Food { .. } | ItemKind::BowlFood { .. } => {
                // 源 FoodItem::use：`if (!abilities.invulnerable && isHurt()) startUsingItem(instance, EAT_DURATION)`
                // EAT_DURATION = (int)(20 * 1.6) = 32
                if !self.player().abilities.invulnerable && self.player().is_hurt() {
                    let p = self.player_mut();
                    p.start_using_item(*item, 32, is_client_side);
                }
            }
            ItemKind::Bow => {
                // 源 BowItem::use：`if (abilities.instabuild || inventory->hasResource(Item::arrow->id)) startUsingItem(...)`
                // 源 BowItem::getUseDuration = 20 * 60 * 60
                let has_arrow = self.player().inventory.base.has_resource(262);
                if self.player().abilities.instabuild || has_arrow {
                    let p = self.player_mut();
                    p.start_using_item(*item, 20 * 60 * 60, is_client_side);
                }
            }
            _ => {}
        }
    }

    /// 源 `GameMode::useItem`（GameMode.cpp:114-130）：`item->use(level, player)`；
    /// `level->isClientSide` → `UseItemPacket(item, entityId, aimDirection)`（face=255，
    /// x/y/z = aim*32768）；返回/清除空物品由 `handleBuildAction :1025-1027` 处理。
    pub fn use_item(&mut self) {
        let Some(item) = self.player().inventory.get_selected() else {
            return;
        };
        if item.is_null() {
            return;
        }
        self.item_use_local(&item);
        if self.level.is_client_side {
            if let Some(entity_id) = self.remote_entity_id() {
                let aim = self.player().mob.aim_direction;
                self.send_remote(Packet::UseItem(UseItemPacket {
                    x: (aim.0 * 32768.0) as i32,
                    y: (aim.1 * 32768.0) as i32,
                    z: (aim.2 * 32768.0) as i32,
                    face: 255,
                    click_x: 0.0,
                    click_y: 0.0,
                    click_z: 0.0,
                    entity_id,
                    item_id: item.id as i16,
                    item_data: item.aux() as u8,
                    item,
                }));
            }
        }
        // 源 handleBuildAction（Minecraft.cpp:1025-1027）：`item && item->count <= 0` → clearSlot(selected)
        if self
            .player()
            .inventory
            .get_selected()
            .map(|i| i.count <= 0)
            .unwrap_or(false)
        {
            let selected = self.player().inventory.selected;
            self.player_mut().inventory.base.clear_slot(selected);
        }
    }

    /// 源 `GameMode::releaseUsingItem`（GameMode.cpp:150-156）：客户端发
    /// `PlayerActionPacket(RELEASE_USE_ITEM, 0, 0, 0, 0, entityId)` → `player->releaseUsingItem()`。
    pub fn release_using_item(&mut self) {
        if self.level.is_client_side {
            if let Some(entity_id) = self.remote_entity_id() {
                self.send_remote(Packet::PlayerAction(PlayerActionPacket {
                    action: player_action::RELEASE_USE_ITEM,
                    x: 0,
                    y: 0,
                    z: 0,
                    face: 0,
                    entity_id,
                }));
            }
        }
        let is_client_side = self.level.is_client_side;
        self.player_mut().release_using_item(is_client_side);
    }

    /// 源 `LocalPlayer::stopSleepInBed`（LocalPlayer.cpp:488-497）：客户端发
    /// `PlayerActionPacket(STOP_SLEEPING, 0, 0, 0, 0, entityId)` → `super::stopSleepInBed`。
    ///
    /// 触发点（InBedScreen 的 Leave Bed 按钮 / 床交互）窗口 UI 未移植（差异登记）；
    /// 客户端层动作与源一致。
    pub fn stop_sleeping(
        &mut self,
        forceful_wake_up: bool,
        update_level_list: bool,
        save_respawn_point: bool,
    ) {
        if self.level.is_client_side {
            if let Some(entity_id) = self.remote_entity_id() {
                self.send_remote(Packet::PlayerAction(PlayerActionPacket {
                    action: player_action::STOP_SLEEPING,
                    x: 0,
                    y: 0,
                    z: 0,
                    face: 0,
                    entity_id,
                }));
            }
        }
        let placeholder = self.empty_player();
        let mut player =
            std::mem::replace(&mut self.level.entities[self.player_index], placeholder);
        player.stop_sleep_in_bed(
            &mut self.level,
            forceful_wake_up,
            update_level_list,
            save_respawn_point,
        );
        self.level.entities[self.player_index] = player;
    }

    /// 源 `LocalPlayer::closeContainer`（LocalPlayer.cpp:220-227）：客户端发
    /// `ContainerClosePacket(containerMenu->containerId)` → `super::closeContainer()` → `setScreen(NULL)`。
    ///
    /// 触发点（容器界面 ESC/关闭）窗口 UI 未移植（差异登记）；客户端层动作与源一致。
    pub fn close_container(&mut self, container_id: i32) {
        if self.level.is_client_side {
            self.send_remote(Packet::ContainerClose(ContainerClosePacket {
                container_id: container_id as u8,
            }));
        }
        self.container_pos = None;
    }

    /// 当前单机打开容器的两侧物品快照（源 `ChestScreen::setupPane` 的 `inventoryItems/chestItems`；
    /// PORT-CLIENT-137）：返回 `(container, inventory)`；未打开或容器实体缺失 → `None`。
    pub fn container_snapshot(&self) -> Option<ContainerSnapshot> {
        let pos = self.container_pos?;
        let container = match self.level.get_tile_entity(pos.0, pos.1, pos.2)? {
            mc_world::storage::entities_dat::StoredTileEntity::Chest(chest) => (0..chest
                .container_size())
                .map(|i| chest.container.get_item(i).filter(|it| !it.is_null()))
                .collect::<Vec<_>>(),
            _ => return None,
        };
        let inv = (9..self.player().inventory.base.container_size())
            .map(|i| {
                self.player()
                    .inventory
                    .base
                    .get_item(i)
                    .filter(|it| !it.is_null())
            })
            .collect();
        Some((container, inv))
    }

    /// 源 `ChestScreen::handleAddItem`（ChestScreen.cpp:307-378）的整组搬运（`percent=100`）：
    /// `side=0` 背包面板 → 箱子，`side=1` 箱子面板 → 背包；`to.add(&mut item)` 合并/空槽，
    /// 剩余留在源槽（`count<=0` 清槽）；写回后 `tile_entity_changed`。返回是否发生搬运。
    pub fn container_click(&mut self, side: u8, index: usize) -> bool {
        let Some(pos) = self.container_pos else {
            return false;
        };
        let slot = index as i32;
        let mut item = match side {
            0 => {
                let Some(it) = self.player().inventory.base.get_item(9 + slot) else {
                    return false;
                };
                if it.is_null() {
                    return false;
                }
                it
            }
            1 => {
                let Some(mc_world::storage::entities_dat::StoredTileEntity::Chest(chest)) =
                    self.level.get_tile_entity(pos.0, pos.1, pos.2)
                else {
                    return false;
                };
                let Some(it) = chest.container.get_item(slot) else {
                    return false;
                };
                if it.is_null() {
                    return false;
                }
                it
            }
            _ => return false,
        };
        // 目标容器 `add(&mut taken)`（源 `to->add`）：合并/空槽；剩余留在 item.count。
        if side == 0 {
            let Some(mc_world::storage::entities_dat::StoredTileEntity::Chest(chest)) =
                self.level.get_tile_entity_mut(pos.0, pos.1, pos.2)
            else {
                return false;
            };
            chest.container.add(&mut item);
        } else {
            self.player_mut().inventory.base.add(&mut item);
        }
        // 源槽写回（源 `item->count -= moved`；<=0 clearSlot）。
        if side == 0 {
            let p = self.player_mut();
            if item.count <= 0 {
                p.inventory.base.clear_slot(9 + slot);
            } else {
                p.inventory.base.set_item(9 + slot, Some(&item));
            }
        } else if let Some(mc_world::storage::entities_dat::StoredTileEntity::Chest(chest)) =
            self.level.get_tile_entity_mut(pos.0, pos.1, pos.2)
        {
            if item.count <= 0 {
                chest.container.clear_slot(slot);
            } else {
                chest.container.set_item(slot, Some(&item));
            }
        }
        self.level.tile_entity_changed(pos.0, pos.1, pos.2);
        true
    }

    /// 源 `LocalPlayer::drop`（LocalPlayer.cpp:445-458）：联机客户端发 `DropItemPacket(entityId, item)`
    /// 并删除物品（不本地生成实体）；单机走 `Player::drop`（生成 ItemEntity）。
    fn local_drop(&mut self, item: ItemInstance, randomly: bool) {
        if item.is_null() {
            return;
        }
        if self.level.is_client_side {
            if let Some(entity_id) = self.remote_entity_id() {
                self.send_remote(Packet::DropItem(DropItemPacket {
                    entity_id,
                    // 源 DropItemPacket(entityId, item) 构造把 dropType 置 0（DropItemPacket.h:13-18）
                    drop_type: 0,
                    item,
                }));
            }
        } else {
            // 源 Player::drop 内部用 random 决定方向（LocalPlayer::drop 传 randomly）。
            let placeholder = self.empty_player();
            let mut player =
                std::mem::replace(&mut self.level.entities[self.player_index], placeholder);
            player.drop(item, randomly, &mut self.level, &mut self.random);
            self.level.entities[self.player_index] = player;
        }
    }

    /// 源 `FillingContainer::dropSlot(slot, onlyClearContainer=false, randomly)`（FillingContainer.cpp:315-328）。
    fn drop_inventory_slot(&mut self, slot: i32, randomly: bool) {
        let mut slot = slot;
        {
            let base = &self.player().inventory.base;
            if slot >= 0 && slot < base.num_linked_slots {
                slot = base.linked_slots[slot as usize];
            }
            if slot < 0 || slot >= base.items.len() as i32 {
                return;
            }
        }
        let Some(item) = self.player().inventory.base.items[slot as usize] else {
            return;
        };
        if item.count == 0 {
            return;
        }
        self.local_drop(item.copy(), randomly);
        self.player_mut().inventory.base.clear_slot(slot);
    }

    /// 源 `dropSlot(slot, onlyClearContainer=true, ...)` 的清空分支（死亡 dropAll(clientSide=true) 用）。
    fn clear_inventory_slot_only(&mut self, slot: i32) {
        let base = &mut self.player_mut().inventory.base;
        if slot < 0 || slot >= base.items.len() as i32 {
            return;
        }
        let has = base.items[slot as usize]
            .map(|it| it.count != 0)
            .unwrap_or(false);
        if has {
            if let Some(it) = base.items[slot as usize].as_mut() {
                it.count = 0;
            }
            base.release(slot);
            base.compress_linked_slot_list(slot);
        }
    }

    /// 源 `LocalPlayer::die`（LocalPlayer.cpp:368-386）：
    /// 客户端 `SendInventoryPacket(this, true)` → `inventory->dropAll(isClientSide)` → armor 逐个 drop → `super::die`。
    fn local_player_die(&mut self) {
        let is_client_side = self.level.is_client_side;
        if is_client_side {
            if let Some(entity_id) = self.remote_entity_id() {
                let base = &self.player().inventory.base;
                let mut items = Vec::new();
                let start = mc_world::inventory::MAX_SELECTION_SIZE as i32;
                let mut num_items = 0i16;
                for i in start..base.container_size() {
                    num_items += 1;
                    items.push(base.get_item(i).unwrap_or_else(ItemInstance::null));
                }
                for i in 0..4 {
                    items.push(self.player().get_armor(i));
                }
                self.send_remote(Packet::SendInventory(SendInventoryPacket {
                    entity_id,
                    extra: SendInventoryPacket::EXTRA_DROP,
                    num_items,
                    items,
                }));
            }
        }
        // 源 `inventory->dropAll(level->isClientSide)`（FillingContainer.cpp:330-335）：
        // 客户端只清空（onlyClearContainer=true），单机真实掉落（Player::drop）。
        let num_linked = self.player().inventory.base.num_linked_slots;
        let count = self.player().inventory.base.items.len() as i32;
        for i in num_linked..count {
            if is_client_side {
                self.clear_inventory_slot_only(i);
            } else {
                self.drop_inventory_slot(i, true);
            }
        }
        // 源 LocalPlayer.cpp:377-383：`if (!ItemInstance::isArmorItem(item)) return;`（源早退保留）
        for i in 0..4 {
            let item = self.player().get_armor(i);
            if !ItemInstance::is_armor_item(Some(&item)) {
                break;
            }
            self.local_drop(item.copy(), true);
            self.player_mut().set_armor(i, None);
        }
        // super::die(source=NULL) → Player::die
        let placeholder = self.empty_player();
        let mut player =
            std::mem::replace(&mut self.level.entities[self.player_index], placeholder);
        let sounds = {
            let mut ml = WorldMobLevel {
                level: &mut self.level,
                sounds: Vec::new(),
            };
            player.die(false, &mut ml);
            ml.sounds
        };
        self.level.entities[self.player_index] = player;
        self.flush_mob_sounds(sounds);
    }

    /// 安装客户端 Level 事件监听者（源 `LevelRenderer` 注册到 `Level::addListener`；PORT-NET-143）。
    fn install_effect_listener(&mut self) {
        self.level.add_listener(Box::new(ClientEffectListener {
            queue: self.effect_queue.clone(),
        }));
    }

    /// 源 `LevelRenderer::addParticle`（LevelRenderer.cpp:1081-1123）与 `playSound`（:1071-1079）：
    /// 距离剔除（粒子 16²；声音 dd=16，volume>1 时 dd*=volume）后转给粒子/音效引擎（PORT-NET-143）。
    fn drain_client_effects(&mut self) {
        let effects = {
            let mut q = self.effect_queue.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *q)
        };
        if effects.is_empty() {
            return;
        }
        let (px, py, pz) = {
            let e = &self.player().mob.entity;
            (e.x, e.y, e.z)
        };
        let mut shared = self.random.clone();
        let mut mth = self.random_mth.clone();
        for eff in effects {
            match eff {
                ClientEffect::Particle {
                    name,
                    x,
                    y,
                    z,
                    xa,
                    ya,
                    za,
                    data,
                } => {
                    let dx = px - x;
                    let dy = py - y;
                    let dz = pz - z;
                    if dx * dx + dy * dy + dz * dz > 16.0 * 16.0 {
                        continue;
                    }
                    let p = match name.as_str() {
                        "smoke" => crate::particle::Particle::smoke(
                            x,
                            y,
                            z,
                            xa,
                            ya,
                            za,
                            1.0,
                            &mut shared,
                            &mut mth,
                        ),
                        "largesmoke" => crate::particle::Particle::smoke(
                            x,
                            y,
                            z,
                            xa,
                            ya,
                            za,
                            2.5,
                            &mut shared,
                            &mut mth,
                        ),
                        "flame" => crate::particle::Particle::flame(
                            x,
                            y,
                            z,
                            xa,
                            ya,
                            za,
                            &mut shared,
                            &mut mth,
                        ),
                        "iconcrack" => {
                            let icon = breaking_item_icon(data);
                            crate::particle::Particle::breaking_item(
                                x,
                                y,
                                z,
                                xa,
                                ya,
                                za,
                                icon,
                                &mut shared,
                                &mut mth,
                            )
                        }
                        "snowballpoof" => {
                            let icon = mc_world::item_table::item(332).map(|d| d.icon).unwrap_or(0);
                            crate::particle::Particle::breaking_item_static(
                                x,
                                y,
                                z,
                                icon,
                                &mut shared,
                                &mut mth,
                            )
                        }
                        "bubble" => crate::particle::Particle::bubble(
                            x,
                            y,
                            z,
                            xa,
                            ya,
                            za,
                            &mut shared,
                            &mut mth,
                        ),
                        "crit" => {
                            let world = ParticleWorld { level: &self.level };
                            crate::particle_engine::make_crit(
                                x,
                                y,
                                z,
                                xa,
                                ya,
                                za,
                                1.0,
                                &mut shared,
                                &mut mth,
                                &world,
                            )
                        }
                        "explode" => crate::particle::Particle::explode(
                            x,
                            y,
                            z,
                            xa,
                            ya,
                            za,
                            &mut shared,
                            &mut mth,
                        ),
                        "lava" => crate::particle::Particle::lava(x, y, z, &mut shared, &mut mth),
                        "reddust" => crate::particle::Particle::red_dust(
                            x,
                            y,
                            z,
                            xa,
                            ya,
                            za,
                            1.0,
                            &mut shared,
                            &mut mth,
                        ),
                        _ => continue,
                    };
                    self.particles.add(p);
                }
                ClientEffect::Sound {
                    name,
                    x,
                    y,
                    z,
                    volume,
                    pitch,
                } => {
                    let dd = if volume > 1.0 { 16.0 * volume } else { 16.0 };
                    let dx = px - x;
                    let dy = py - y;
                    let dz = pz - z;
                    if dx * dx + dy * dy + dz * dz < dd * dd {
                        self.play_sound(&name, x, y, z, volume, pitch);
                    }
                }
            }
        }
        self.random = shared;
        self.random_mth = mth;
    }
    fn flush_mob_sounds(&mut self, sounds: Vec<String>) {
        if sounds.is_empty() {
            return;
        }
        let (x, y, z) = {
            let e = &self.player().mob.entity;
            (e.x, e.y, e.z)
        };
        for name in sounds {
            self.play_sound(&name, x, y, z, 1.0, 1.0);
        }
    }

    /// 本地玩家死亡检测（`Mob::hurt` → virtual `LocalPlayer::die` 的客户端等价）：
    /// `health <= 0` 首次触发死亡动作。
    fn check_local_player_death(&mut self) {
        let health = self.player().mob.health;
        if health <= 0 && !self.local_player_dead {
            self.local_player_dead = true;
            self.local_player_die();
        } else if health > 0 {
            self.local_player_dead = false;
        }
    }

    /// 源 `Entity::checkFallDamage(ya, onGround)`（Entity.cpp:541-564）：本地玩家摔距累计/落地触发。
    ///
    /// 差异登记：源 `Entity::move` 对所有实体调用（Rust 世界层 `travel` 未接，mobs 摔伤仍是既有差异）；
    /// 本卡只在客户端本地玩家 `aiStep` 后补这一路（LocalPlayer 摔伤动作包）。
    pub fn check_local_fall_damage(&mut self, ya: f32) {
        let flying = self.player().abilities.flying || self.player().mob.entity.no_physics;
        if flying {
            // 源 LocalPlayer::move：options.isFlying 时 fallDistance = 0（LocalPlayer.cpp:232-236）
            self.player_mut().mob.entity.fall_distance = 0.0;
            return;
        }
        let on_ground = self.player().mob.entity.on_ground;
        if on_ground {
            let dist = self.player().mob.entity.fall_distance;
            if dist > 0.0 {
                self.player_mut().mob.entity.fall_distance = 0.0;
                self.local_cause_fall_damage(dist);
            }
        } else if ya < 0.0 {
            self.player_mut().mob.entity.fall_distance -= ya;
        }
    }

    /// 源 `LocalPlayer::causeFallDamage`（LocalPlayer.cpp:460-471）+ `Mob::causeFallDamage`（Mob.cpp:541-556）。
    fn local_cause_fall_damage(&mut self, distance: f32) {
        let dmg = (distance - 3.0).ceil() as i32;
        if dmg <= 0 {
            return;
        }
        if self.level.is_client_side {
            self.send_remote(Packet::SetHealth(SetHealthPacket {
                health: SetHealthPacket::HEALTH_MODIFY_OFFSET + dmg,
            }));
        }
        // super::causeFallDamage(distance) → Mob::causeFallDamage（音效 + hurt(NULL, dmg)）
        let placeholder = self.empty_player();
        let mut player =
            std::mem::replace(&mut self.level.entities[self.player_index], placeholder);
        let sounds = {
            let mut ml = WorldMobLevel {
                level: &mut self.level,
                sounds: Vec::new(),
            };
            player.mob.cause_fall_damage(distance, &mut ml);
            ml.sounds
        };
        self.level.entities[self.player_index] = player;
        self.flush_mob_sounds(sounds);
    }

    /// 源 `Minecraft.cpp:686-717` 的键盘分派（WIN32 分支）。
    ///
    /// - 数字键 1..9 → 选快捷栏槽（源 `:695-700`，`digit-1`）
    /// - 其余交给 `Gui::handleKeyPressed`（源 `:692`）
    pub fn handle_key_pressed(&mut self, key: i32) {
        // 源 WIN32 调试键 O（Minecraft.cpp:813-817）：主背包（slot >= MAX_SELECTION_SIZE）
        // 逐槽 `dropSlot(i, false)` → LocalPlayer::drop → DropItemPacket。
        if key == b'O' as i32 {
            let start = mc_world::inventory::MAX_SELECTION_SIZE as i32;
            let count = self.player().inventory.base.items.len() as i32;
            for i in start..count {
                self.drop_inventory_slot(i, false);
            }
            return;
        }
        // 数字键（源 `key >= '0' && key <= '9'`）
        if (b'0' as i32..=b'9' as i32).contains(&key) {
            let digit = key - b'0' as i32;
            let slot = digit - 1;
            if (0..self.inventory_ui.num_slots() - 1).contains(&slot) {
                self.player_mut().inventory.select_slot(slot);
                self.selected_slot = slot;
            }
            return;
        }
        // 源 `Gui::handleKeyPressed`：c/4 前后选槽、d 打开方块选择屏
        let mut ui = std::mem::take(&mut self.inventory_ui);
        let mut inv = self.player().inventory.clone();
        let action = ui.handle_key(key, &mut inv);
        self.inventory_ui = ui;
        self.player_mut().inventory = inv;
        match action {
            crate::inventory_ui::ClickAction::SelectSlot(slot) => {
                self.selected_slot = slot;
            }
            crate::inventory_ui::ClickAction::OpenBlockSelection => {
                self.open_block_selection = true;
            }
            crate::inventory_ui::ClickAction::None => {}
        }
    }

    /// 源 `Gui::handleClick`：GUI 坐标下点击快捷栏。
    pub fn handle_gui_click(
        &mut self,
        button: i32,
        x: i32,
        y: i32,
    ) -> crate::inventory_ui::ClickAction {
        let mut ui = std::mem::take(&mut self.inventory_ui);
        let mut inv = self.player().inventory.clone();
        let action = ui.handle_click(button, x, y, &mut inv);
        self.inventory_ui = ui;
        self.player_mut().inventory = inv;
        match action {
            crate::inventory_ui::ClickAction::SelectSlot(slot) => {
                self.selected_slot = slot;
                self.play_ui_sound("random.click", 1.0, 1.0);
            }
            crate::inventory_ui::ClickAction::OpenBlockSelection => {
                self.open_block_selection = true;
            }
            crate::inventory_ui::ClickAction::None => {}
        }
        action
    }

    /// 源 `GameRenderer::tick`（GameRenderer.cpp:752-763）的鼠标转头速度结算：
    /// 仅帧内最后一个 tick（`nTick == maxTick`）把累积转向折成 `_rotXlast/_rotYlast` 并清零。
    pub fn tick_frame_rotation(&mut self, max_tick: i32) {
        self.mouse_rot.rot_x_last =
            crate::frame_tick::rotation_last(self.mouse_rot.rot_x, max_tick);
        self.mouse_rot.rot_y_last =
            crate::frame_tick::rotation_last(self.mouse_rot.rot_y, max_tick);
        self.mouse_rot.rot_x = 0.0;
        self.mouse_rot.rot_y = 0.0;
    }

    /// 源 `GameRenderer::render`（GameRenderer.cpp:126-150）的鼠标转头：每帧一次。
    /// `allow_turn` 为 false（屏幕覆盖事件）时只累积不转头；鼠标增量总是被消费。
    pub fn frame_rotation(&mut self, a: f32, allow_turn: bool) {
        // 源 `options.sensitivity` 默认 0.5（S1 输入路径未接 Options，沿用同一常量）。
        let ss = 0.5f32 * 0.6 + 0.2;
        let sens = ss * ss * ss * 8.0;
        let xo = self.mouse_dx * sens * 4.0;
        let yo = self.mouse_dy * sens * 4.0;
        let now = self.tick as f32 + a;
        let mut delta_t = now - self.mouse_rot.last_tick_t;
        if delta_t > 3.0 {
            delta_t = 3.0;
        }
        self.mouse_rot.last_tick_t = now;
        self.mouse_rot.rot_x += xo;
        self.mouse_rot.rot_y += yo;
        if allow_turn {
            // 源 `options.invertYMouse` 默认 false → yAxis = -1。
            let y_axis = -1.0f32;
            let (dx, dy) = (
                delta_t * self.mouse_rot.rot_x_last,
                delta_t * self.mouse_rot.rot_y_last * y_axis,
            );
            self.player_mut().mob.entity.turn(dx, dy);
        }
        self.mouse_dx = 0.0;
        self.mouse_dy = 0.0;
    }

    /// 处理输入事件（返回是否需要重绘网格）。
    pub fn handle_input(&mut self, event: &InputEvent) -> bool {
        match event {
            InputEvent::Key { key, pressed } => {
                if *pressed {
                    if !self.keys_down.contains(key) {
                        self.keys_down.push(*key);
                    }
                    if *key == mc_platform::window::key::F {
                        self.player_mut().abilities.flying = !self.player_mut().abilities.flying;
                        let flying = self.player().abilities.flying;
                        self.player_mut().mob.entity.no_physics = flying;
                    }
                    self.handle_key_pressed(*key);
                } else {
                    self.keys_down.retain(|k| k != key);
                }
                true
            }
            InputEvent::CursorMoved { x, y } => {
                // 源 Mouse::getX/Y（物理像素；PORT-NET-135：Gui::tickItemDrop 槽位判定）
                self.cursor_x = *x as i32;
                self.cursor_y = *y as i32;
                false
            }
            InputEvent::MouseMotion { dx, dy } => {
                // 源 Mouse.getDX/DY 的原始增量；灵敏度曲线在 tick() 内统一施加
                self.mouse_dx += dx;
                self.mouse_dy += dy;
                false
            }
            InputEvent::MouseButton { button, pressed } => {
                match *button {
                    0 => {
                        // 源 `handleBuildAction`（Minecraft.cpp:953-957）：REMOVE 且 `missTime > 0` → 直接返回。
                        if *pressed && self.miss_time > 0 {
                            return true;
                        }
                        self.mouse_left = *pressed;
                        if *pressed {
                            if self.hit_entity.is_some() {
                                // 源 `handleBuildAction` 实体 ATTACK 分支在 tick 内执行（tick_local_controls）；
                                // 命中实体为 `hitResult.isHit()` → 不设置 missTime、不 startDestroyBlock。
                            } else {
                                self.start_destroy();
                                // 源 `handleMouseAction`（Minecraft.cpp:931-937）：左键命中方块 → `player->swing()`。
                                if self.hit.is_some() {
                                    self.swing_local();
                                } else if !self.game_mode.creative {
                                    // 源 :963-966：未命中且非创造 → `missTime = 10`（Minecraft.cpp:965）。
                                    self.miss_time = 10;
                                }
                            }
                        } else {
                            survival_stop_destroy(&mut self.level);
                        }
                    }
                    1 => {
                        self.mouse_right = *pressed;
                        if *pressed && self.player().use_item.is_null() {
                            if let Some(target) = self.hit_entity {
                                // 源 `Minecraft::handleBuildAction`（Minecraft.cpp:974-1028）实体 INTERACT 分支：
                                // `interactPreventDefault` → mayUse；InteractPacket + gameMode->interact；
                                // `mayUse && item && !usingItem` → gameMode->useItem（PORT-NET-142）。
                                let may_use = !self.interact_prevent_default(target);
                                self.interact_entity(target);
                                if may_use {
                                    self.use_item();
                                }
                            } else {
                                // 源 `Minecraft::handleBuildAction`（:1002-1028）：命中方块先 `useItemOn`；
                                // 未被吸收（`mayUse`）→ `gameMode->useItem`（UseItem face=255）。
                                let used_on = self.use_item_on();
                                if !used_on {
                                    self.use_item();
                                }
                            }
                        }
                    }
                    _ => {}
                }
                true
            }
            InputEvent::Wheel { delta } => {
                let n = 9i32;
                let slot = ((self.selected_slot - *delta as i32) % n + n) % n;
                self.selected_slot = slot;
                self.player_mut().inventory.select_slot(slot);
                false
            }
            _ => false,
        }
    }

    /// 构建视距内所有区块的 16³ 子块网格（源 LevelRenderer 的 8 个 y 子块 `Chunk`；PORT-NET-144）。
    pub fn build_chunk_meshes(&self, pcx: i32, pcz: i32) -> Vec<ChunkMeshEntry> {
        let mut out = Vec::new();
        let render = WorldRender { level: &self.level };
        for cx in (pcx - VIEW_CHUNKS)..=(pcx + VIEW_CHUNKS) {
            for cz in (pcz - VIEW_CHUNKS)..=(pcz + VIEW_CHUNKS) {
                if !self.level.has_chunk(cx, cz) {
                    continue;
                }
                for cy in 0..CHUNK_SECTIONS {
                    let mesh = rebuild_chunk(&render, (cx * 16, cy * 16, cz * 16), (16, 16, 16));
                    out.push(ChunkMeshEntry {
                        cx,
                        cy,
                        cz,
                        mesh,
                        buffers: None,
                        visible: true,
                    });
                }
            }
        }
        out
    }
}

/// 联机窗口的区块网格构建（PORT-NET-121）：按玩家所在区块构建视距内已加载区块
/// （源 `LevelRenderer` 只对已加载区块重建网格；`WorldRender` 复用共享渲染适配）。
/// 单个已加载区块的 8 个 16³ 子块网格（源 `LevelRenderer` 的 `Chunk`（16³）重建，PORT-NET-130/144）。
pub fn build_chunk_mesh(level: &Level, cx: i32, cz: i32) -> Option<Vec<ChunkMeshEntry>> {
    if !level.has_chunk(cx, cz) {
        return None;
    }
    let mut out = Vec::with_capacity(CHUNK_SECTIONS as usize);
    for cy in 0..CHUNK_SECTIONS {
        if let Some(entry) = build_chunk_section(level, cx, cy, cz) {
            out.push(entry);
        }
    }
    Some(out)
}

/// 单个 16³ 子块网格（源 `Chunk::rebuild`；PORT-NET-145）。未加载列或 cy 越界返回 None。
pub fn build_chunk_section(level: &Level, cx: i32, cy: i32, cz: i32) -> Option<ChunkMeshEntry> {
    if !level.has_chunk(cx, cz) || !(0..CHUNK_SECTIONS).contains(&cy) {
        return None;
    }
    let render = WorldRender { level };
    let mesh = rebuild_chunk(&render, (cx * 16, cy * 16, cz * 16), (16, 16, 16));
    Some(ChunkMeshEntry {
        cx,
        cy,
        cz,
        mesh,
        buffers: None,
        visible: true,
    })
}

pub fn build_remote_meshes(level: &Level, pcx: i32, pcz: i32) -> Vec<ChunkMeshEntry> {
    let mut out = Vec::new();
    for cx in (pcx - VIEW_CHUNKS)..=(pcx + VIEW_CHUNKS) {
        for cz in (pcz - VIEW_CHUNKS)..=(pcz + VIEW_CHUNKS) {
            if let Some(entries) = build_chunk_mesh(level, cx, cz) {
                out.extend(entries);
            }
        }
    }
    out
}
/// GUI 2D 的深度跨度（源 `GameRenderer::setupGuiScreen` 的 `glOrthof(..., 2000, 3000)`）。
pub const HUD_Z_RANGE: f32 = 2000.0;

/// 屏幕空间正交矩阵（GL 列主序）：(0,0) 左上，(w,h) 右下。
///
/// # z 映射
///
/// 源在 `setupGuiScreen` 里用 `glOrthof(0, sw, sh, 0, 2000, 3000)` + `glTranslatef(0,0,-2000)`，
/// GUI 元素画在 `blitOffset = -90` 附近。wgpu 的 NDC z 是 **[0,1]**（GL 是 [-1,1]），
/// 若沿用 `z_ndc = -z`，`-90` 会映射到 90 并被裁剪——HUD 整层消失（S1 实机验收发现）。
/// 这里改为把 `z ∈ [-HUD_Z_RANGE, 0]` 线性映射到 `[0, 1]`：
/// `z_ndc = z / 2000 + 1`，`-90 → 0.955`、`0 → 1.0`、`-2000 → 0.0`。
///
/// 注意 HUD 管线是 `depth_compare: Always` 且不写深度，所以 z 只影响裁剪，
/// 前后顺序完全由绘制顺序决定（与源 GUI 阶段关闭深度测试一致）。
pub fn ortho_matrix(width: f32, height: f32) -> [f32; 16] {
    [
        2.0 / width,
        0.0,
        0.0,
        0.0,
        0.0,
        -2.0 / height,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0 / HUD_Z_RANGE,
        0.0,
        -1.0,
        1.0,
        1.0,
        1.0,
    ]
}

/// HUD 2D 顶点（纯色四边形；UV 指向图集 255 号纯白 tile）。
/// 源 client/gui/Gui.cpp:61-127 的 HUD 子集：准星 + 快捷栏 + 生命条（差异登记：无图标纹理）。
pub fn build_hud_vertices(
    game: &Game,
    width: u32,
    height: u32,
) -> Vec<mc_render::tesselator::Vertex> {
    use mc_render::tesselator::{Mode, Tesselator};
    let w = width as f32;
    let h = height as f32;
    // 源 Gui::InvGuiScale = 1/3（Gui.cpp 常量）：HUD 用 GUI 坐标绘制，
    // 正交投影把 [0, w/3] × [0, h/3] 映满视口。
    let inv = 1.0 / 3.0;
    let sw = w * inv;
    let sh = h * inv;
    let white_u = (255 % 16) as f32 * 16.0 / 256.0 + 8.0 / 256.0;
    let white_v = (255 / 16) as f32 * 16.0 / 256.0 + 8.0 / 256.0;
    let mut t = Tesselator::new();
    t.begin(Mode::Quads);
    // wgpu 的 NDC z 区间是 [0,1]（不是 GL 的 [-1,1]）：正交矩阵 z_ndc = -z，
    // 故 z 必须为负；深度比较是 Less，后画者要更靠前 → z 从 -0.5 递增趋近 0。
    let mut z = -0.5f32;
    let mut quad = |t: &mut Tesselator, x0: f32, y0: f32, x1: f32, y1: f32, color: u32| {
        z += 0.001;
        t.color_abgr(color);
        // 源 GUI 顶点顺序：(x0,y0) (x0,y1) (x1,y1) (x1,y0)（Tesselator 处理 quad 拆分）
        t.vertex_uv(x0, y0, z, white_u, white_v);
        t.vertex_uv(x0, y1, z, white_u, white_v);
        t.vertex_uv(x1, y1, z, white_u, white_v);
        t.vertex_uv(x1, y0, z, white_u, white_v);
    };
    // 准星（屏幕中心 4x4 十字，源 Minecraft::render 里的准星）
    let cx = sw / 2.0;
    let cy = sh / 2.0;
    quad(&mut t, cx - 4.0, cy - 0.5, cx + 4.0, cy + 0.5, 0xffffffff);
    quad(&mut t, cx - 0.5, cy - 4.0, cx + 0.5, cy + 4.0, 0xffffffff);
    // 快捷栏：源 getSlotPos（Gui.cpp:160-165）xBase = screenWidth/2 - numSlots*10、
    // yBase = screenHeight - 22；renderToolBar（:709-721）底色 180x22、选中框 24x22。
    let num_slots = 9i32;
    let y_base = sh - 22.0;
    let x_base = sw / 2.0 - num_slots as f32 * 10.0;
    let slots_width = 20.0 * num_slots as f32;
    quad(
        &mut t,
        x_base,
        y_base,
        x_base + slots_width,
        y_base + 22.0,
        0x80ffffff,
    );
    // 选中槽高亮（源 :733：xBase-1+20*selected, yBase-1, 24x22）
    let sel_x = x_base - 1.0 + 20.0 * game.selected_slot as f32;
    quad(
        &mut t,
        sel_x,
        y_base - 1.0,
        sel_x + 24.0,
        y_base + 21.0,
        0xffffffff,
    );
    // 生命条（10 颗心 = 20 血，每颗 8x8，源 renderHearts 的简化；位于快捷栏上方）
    let health = game.player().mob.health.clamp(0, 20);
    let hx = sw / 2.0 - 80.0;
    let hy = y_base - 12.0;
    for i in 0..10 {
        let x = hx + i as f32 * 8.0;
        let filled = health >= (i + 1) * 2;
        let half = health == i * 2 + 1;
        let color = if filled || half {
            0xff3333ff
        } else {
            0xff000000
        };
        quad(&mut t, x, hy, x + 7.0, hy + 7.0, color);
    }
    t.end()
}

/// 源 Tile::getBrightness 与渲染层共用的亮度斜坡入口。
pub fn brightness_at(level: &Level, x: i32, y: i32, z: i32) -> f32 {
    level.get_brightness(x, y, z)
}

/// 帧计时器（源 Minecraft 的 tick 累积）。
#[derive(Debug)]
pub struct FrameClock {
    last: Instant,
    accum: f64,
    pub ticks: u64,
}

impl Default for FrameClock {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameClock {
    pub fn new() -> Self {
        FrameClock {
            last: Instant::now(),
            accum: 0.0,
            ticks: 0,
        }
    }

    /// 返回本帧应执行的 tick 数（源 while (tickCount < elapsed * 20)）。
    pub fn poll_ticks(&mut self) -> u32 {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        self.accum += dt;
        let step = 1.0 / TICKS_PER_SECOND;
        let mut n = 0;
        while self.accum >= step && n < 10 {
            self.accum -= step;
            self.ticks += 1;
            n += 1;
        }
        n
    }

    /// 帧内插值系数 a（源 `a = tickCount / 20 - floor(...)`）。
    pub fn alpha(&self) -> f32 {
        (self.accum * TICKS_PER_SECOND) as f32
    }
}

/// 源 `Gui::addMessage`（Gui.cpp:239-246）的字体宽度自动折行（PORT-NET-129）：
/// 当整串宽度超过 `max_width` 时，取满足 `font.width(prefix) <= max_width` 的最大前缀为一行，重复至剩余宽度不超限。
pub fn wrap_message_lines(font: &crate::font::Font, message: &str, max_width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest: Vec<char> = message.chars().collect();
    while !rest.is_empty() {
        let whole: String = rest.iter().collect();
        if font.width(&whole) <= max_width {
            break;
        }
        let mut i = 1usize;
        while i < rest.len() {
            let candidate: String = rest[..=i].iter().collect();
            if font.width(&candidate) <= max_width {
                i += 1;
            } else {
                break;
            }
        }
        lines.push(rest[..i].iter().collect());
        rest = rest[i..].to_vec();
    }
    lines.push(rest.into_iter().collect());
    lines
}
/// 可玩应用：把 Game 与窗口/GPU 绑定。
pub struct PlayApp {
    pub game: Game,
    pub clock: FrameClock,
    pub meshes: Vec<ChunkMeshEntry>,
    pub dirty: bool,
    /// 本帧是否重建了区块网格（渲染层据此决定是否重传 GPU 缓冲）。
    pub rebuilt: bool,
    /// 上次构建网格时玩家所在区块（源 LevelRenderer 的视距变化判定）。
    last_chunk: Option<(i32, i32)>,
    /// 运行期纹理集（源 `Minecraft::textures`）。
    pub textures: crate::textures::Textures,
    /// 位图字体（源 `Minecraft::font`）。
    pub font: crate::font::Font,
    /// 语言表（源 `I18n::_strings`，PORT-CLIENT-124）。
    pub i18n: crate::i18n::I18n,
    /// 粒子渲染的相机基向量（每帧按插值位置重算）。
    pub particle_cam: crate::particle_render::ParticleCamera,
    /// 本帧增量重建的 16³ 子块 `(cx,cy,cz)`（PORT-NET-133/145：窗口只重新上传这些子块的 GPU 缓冲）。
    pub rebuilt_chunks: Vec<ChunkSectionKey>,
    /// 本帧是否为全量重建（清空 GPU 上传缓存后全量上传）。
    pub full_rebuild: bool,
    /// 远脏子块挂起队列（源 `dirtyChunks` 中超出每帧 3 个或时间预算的剩余项；PORT-NET-143/145）。
    pub pending_dirty_chunks: Vec<ChunkSectionKey>,
}

impl PlayApp {
    /// HUD 构建所需的游戏状态只读访问。
    pub fn game_ref(&self) -> &Game {
        &self.game
    }

    /// 可变访问（用于取出待播放音效等消费型接口）。
    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    pub fn new(seed: i64) -> Self {
        Self::from_game(Game::new(seed))
    }

    /// 联机窗口模式（PORT-NET-122）：`Game::new_remote(session)` + 相同纹理/字体/HUD/粒子/音效资源。
    pub fn new_remote(session: MultiplayerSession) -> Self {
        Self::from_game(Game::new_remote(session))
    }

    /// 线程化准备期间的占位应用（源 `Minecraft::isGeneratingLevel`：ProgressScreen + 空 Level；PORT-NET-138）。
    pub fn new_placeholder() -> Self {
        Self::from_game(Game::new_empty())
    }

    /// 线程化 `prepareLevel` 完成后的应用（源 `_levelGenerated`：以生成好的 Level 建玩家/渲染）。
    pub fn new_prepared(level: Level, seed: i64) -> Self {
        Self::from_game(Game::from_level(level, seed))
    }

    pub fn from_game(game: Game) -> Self {
        let textures = crate::textures::Textures::load_default();
        let font = load_font(&textures);
        let mut i18n = crate::i18n::I18n::new();
        i18n.load_language("en_US");
        PlayApp {
            game,
            clock: FrameClock::new(),
            meshes: Vec::new(),
            dirty: true,
            rebuilt: false,
            last_chunk: None,
            textures,
            font,
            i18n,
            particle_cam: crate::particle_render::ParticleCamera::new(0.0, 0.0, 0.0, 0.0, 0.0),
            rebuilt_chunks: Vec::new(),
            full_rebuild: false,
            pending_dirty_chunks: Vec::new(),
        }
    }

    /// 渲染相机：源 `GameRenderer` 用帧插值 a（`xOld + (x - xOld) * a`）定位 cameraTargetPlayer。
    pub fn camera(&self) -> Camera {
        let a = self.clock.alpha();
        let player = self.game.player();
        let e = &player.mob.entity;
        let mut cam = Camera::from_player(player);
        cam.x = e.x_old + (e.x - e.x_old) * a;
        cam.y = e.y_old + (e.y - e.y_old) * a + EYE_HEIGHT;
        cam.z = e.z_old + (e.z - e.z_old) * a;
        cam.y_rot = e.y_rot_o + (e.y_rot - e.y_rot_o) * a;
        cam.x_rot = e.x_rot_o + (e.x_rot - e.x_rot_o) * a;
        cam
    }

    /// 按当前帧插值系数刷新粒子相机（源 `ParticleEngine::render` 的 xOff/yOff/zOff）。
    pub fn update_particle_camera(&mut self) {
        let a = self.clock.alpha();
        let e = &self.game.player().mob.entity;
        let x = e.x_old + (e.x - e.x_old) * a;
        let y = e.y_old + (e.y - e.y_old) * a;
        let z = e.z_old + (e.z - e.z_old) * a;
        let y_rot = e.y_rot_o + (e.y_rot - e.y_rot_o) * a;
        let x_rot = e.x_rot_o + (e.x_rot - e.x_rot_o) * a;
        self.particle_cam = crate::particle_render::ParticleCamera::new(x, y, z, y_rot, x_rot);
    }

    /// 源 `Gui::render` 的 HUD 批次（按纹理分组）。
    ///
    /// `width`/`height` 是**物理像素**的窗口尺寸（源 `minecraft->width/height`）；
    /// HUD 内部再乘 `InvGuiScale` 得到 GUI 坐标。传 0 会让所有坐标退化到原点。
    pub fn hud_batches(&self, width: i32, height: i32) -> Vec<crate::hud_render::HudBatch> {
        // 源 StartGame 之前无 level/player（窗口仍在 ProgressScreen）；联机未同步时不显示占位玩家 HUD（PORT-NET-132）。
        if self.game.remote.is_some() && !self.game.is_remote_synced() {
            return Vec::new();
        }
        let game = &self.game;
        let p = game.player();
        let inv = &p.inventory;
        let slots = (0..9)
            .map(|i| {
                inv.base.get_item(i).and_then(|item| {
                    if item.is_null() {
                        None
                    } else {
                        Some(crate::hud_render::HudSlotItem {
                            id: item.id,
                            aux: item.aux(),
                            count: item.count,
                            damage: item.damage_value(),
                            max_damage: item.max_damage(),
                        })
                    }
                })
            })
            .collect();
        let selected_name = inv.get_selected().and_then(|it| {
            if it.is_null() {
                None
            } else {
                Some(item_display_name(&self.i18n, &it))
            }
        });
        // 源 `Gui::render`（Gui.cpp:70-71）按实际窗口尺寸计算 `screenWidth/screenHeight`；
        // `HudLayout::default()` 是 640×480 默认值，窗口路径必须用真实物理尺寸（PORT-CLIENT-140）。
        let inv_gui_scale = 1.0 / 3.0f32;
        let input = crate::hud_render::HudInput {
            width,
            height,
            inv_gui_scale,
            can_hurt_player: !game.game_mode.creative,
            is_survival: !game.game_mode.creative,
            health: p.mob.health,
            last_health: p.mob.health,
            invulnerable_time: p.mob.entity.invulnerable_time,
            under_water: false,
            air_supply: p.mob.entity.air_supply,
            selected: game.selected_slot,
            tick_count: game.inventory_ui.tick_count,
            messages: if game.remote.is_some() {
                // 源 Gui::init（Gui.cpp:417）：`MAX_MESSAGE_WIDTH = c.guiWidth = (int)(width * invGuiScale)`；
                // 字符宽度按 `Font::width` 折行（PORT-NET-129）。
                let max_width = (width as f32 * (1.0 / 3.0)) as i32;
                let mut lines = Vec::new();
                for (msg, ticks) in &game.remote_gui_messages {
                    for line in wrap_message_lines(&self.font, msg, max_width) {
                        lines.push((line, *ticks));
                    }
                }
                lines
            } else {
                Vec::new()
            },
            item_name_overlay_time: game.inventory_ui.item_name_overlay_time,
            selected_item_name: selected_name,
            slots,
        };
        let layout = crate::hud::HudLayout {
            num_slots: 9,
            mc_width: width,
            mc_height: height,
            inv_gui_scale,
            gui_scale: 1.0 / inv_gui_scale,
        };
        crate::hud_render::build_hud(&input, &self.font, &layout)
    }

    /// 粒子渲染批次（源 `GameRenderer.cpp:317-318` 的 `particleEngine->render`）。
    pub fn particle_batches(&self) -> Vec<crate::hud_render::HudBatch> {
        let world = ParticleWorld {
            level: &self.game.level,
        };
        self.game
            .particles
            .render(&self.particle_cam, self.clock.alpha(), &world)
    }

    /// 实体渲染批次（源 `LevelRenderer::renderEntities`）：mob → 世界空间顶点，按纹理分组。
    ///
    /// PORT-CLIENT-128：按 `shouldRender` + 视锥 + `hasChunkAt` 剔除，`rendererId` 升序排序。
    pub fn entity_batches(&self, aspect: f32) -> Vec<crate::entity_batch::EntityBatch> {
        let cam = self.camera();
        let proj = cam.projection(aspect);
        let view_m = cam.view();
        // 注意 `Frustum::calculate(proj, modl)` 计算 `modl × proj`（源 Frustum.h:68-160），
        // 传入顺序交换即得本工程的 `P × V`（与区块 `mvp` 同一约定）。
        let frustum = mc_render::frustum::Frustum::calculate(&view_m, &proj);
        let culler = mc_render::frustum::FrustumCuller::new(frustum);
        let mob = crate::entity_batch::build_mob_batches(
            &self.game.level,
            self.clock.alpha(),
            (cam.x, cam.y, cam.z),
            Some(&culler),
        );
        // PORT-CLIENT-129：掉落物 / 点燃 TNT / 下落方块。
        let special = crate::entity_batch::build_special_batches(
            &self.game.level,
            self.clock.alpha(),
            cam.y_rot,
            (cam.x, cam.y, cam.z),
            Some(&culler),
        );
        // PORT-CLIENT-130：正常批次在前，受伤/死亡 overlay 批次在末尾
        // （源 `MobRenderer` 在每个实体画完后画 overlay；overlay 需 `GL_EQUAL` 深度）。
        let (overlay, normal): (Vec<_>, Vec<_>) = mob.into_iter().partition(|b| b.overlay);
        let mut batches = normal;
        // PORT-CLIENT-133：玩家（本地第三人称或远端玩家）。窗口当前固定第一人称。
        let player_batches = crate::entity_batch::build_player_batches(
            &self.game.level,
            self.clock.alpha(),
            false, // third_person：窗口固定第一人称
            Some(self.game.player_index),
        );
        batches.extend(player_batches);
        batches.extend(special);
        batches.extend(overlay);
        batches
    }

    /// 每帧推进：tick + 按需重建网格。
    ///
    /// 源 LevelRenderer 只在区块脏（方块变化）或玩家跨区块时才重建网格；
    /// 每帧无条件重建会产生 O(视距²) 的顶点分配（81 区块 × 1.5M 顶点），
    /// release 高帧率下几秒即耗尽显存（S1 实机验收发现，差异登记 D-6）。
    pub fn update(&mut self) {
        // 源 `Minecraft::update`：每帧先 `raknetInstance->runEvents(netCallback)`（联机模式；单机 no-op）。
        self.game.tick_network();
        let ticks = self.clock.poll_ticks();
        for _ in 0..ticks {
            self.game.tick();
        }
        if ticks > 0 {
            // 源 `GameRenderer::tick` 只在帧内最后一个 tick（`nTick == maxTick`）结算转头速度
            // （PORT-CLIENT-138）。
            self.game.tick_frame_rotation((ticks - 1) as i32);
        }
        // 源 `Minecraft::update`（:469-470）：`level->updateLights()` 每帧一次（PORT-NET-125 帧/刻分离；单机由 Level::tick 内部处理）。
        if self.game.remote.is_some() {
            while self.game.level.update_lights() {}
        }
        let p = self.game.player();
        let pcx = mc_core::mth::floor(p.mob.entity.x) >> 4;
        let pcz = mc_core::mth::floor(p.mob.entity.z) >> 4;
        let moved_chunk = self.last_chunk != Some((pcx, pcz));
        let dirty_chunks = self.game.take_dirty_chunks();
        // 输入事件不再置 `dirty`：只有世界几何变化才全量重建（PORT-CLIENT-138）。
        if self.dirty || self.game.geometry_dirty {
            self.game.geometry_dirty = false;
            self.dirty = false;
            self.last_chunk = Some((pcx, pcz));
            self.meshes = self.game.build_chunk_meshes(pcx, pcz);
            self.rebuilt = true;
            self.full_rebuild = true;
            self.rebuilt_chunks.clear();
            self.pending_dirty_chunks.clear();
        } else if moved_chunk {
            // 源 `LevelRenderer::updateDirtyChunks`：跨区块时只移除离开视距的列、重建新进入的列，
            // 视距内未变化的列复用已有网格（PORT-CLIENT-138）；否则每跨 16 格就要重建 648 个 16³ 子块。
            self.last_chunk = Some((pcx, pcz));
            let x0 = pcx - VIEW_CHUNKS;
            let x1 = pcx + VIEW_CHUNKS;
            let z0 = pcz - VIEW_CHUNKS;
            let z1 = pcz + VIEW_CHUNKS;
            self.meshes
                .retain(|m| m.cx >= x0 && m.cx <= x1 && m.cz >= z0 && m.cz <= z1);
            let mut added = Vec::new();
            for cx in x0..=x1 {
                for cz in z0..=z1 {
                    if !self.game.level.has_chunk(cx, cz)
                        || self.meshes.iter().any(|m| m.cx == cx && m.cz == cz)
                    {
                        continue;
                    }
                    if let Some(entries) = build_chunk_mesh(&self.game.level, cx, cz) {
                        added.extend(entries);
                    }
                }
            }
            for m in &added {
                let key = (m.cx, m.cy, m.cz);
                if !self.rebuilt_chunks.contains(&key) {
                    self.rebuilt_chunks.push(key);
                }
            }
            self.meshes.extend(added);
            self.pending_dirty_chunks.extend(dirty_chunks);
            self.full_rebuild = false;
            self.rebuilt = true;
        } else {
            self.pending_dirty_chunks.extend(dirty_chunks);
            if !self.pending_dirty_chunks.is_empty() {
                // 源 `LevelRenderer::updateDirtyChunks` 快速路径（LevelRenderer.cpp:593-749；PORT-NET-143/145/152）：
                // 选择段源等价（toAdd[3] 插入 + near 排序 + 压缩）；重建段：nearChunks 逆序全部；toAdd 索引 2→0，
                // 时间预算（chunkWatch 1/100s）与 visible 提前退出（!visible && i != count-1 → 清除 toAdd[i]/toAdd[0]）。
                let e = &self.game.player().mob.entity;
                let (px, py, pz) = (e.x, e.y, e.z);
                let sel =
                    select_dirty_chunks_source(&self.pending_dirty_chunks, pcx, pcz, px, py, pz);
                let mut pending = sel.remaining;
                // 源 `Stopwatch chunkWatch; chunkWatch.start();` 在 near 重建之前（LevelRenderer.cpp:675-677）。
                let start = Instant::now();
                for &(cx, cy, cz) in sel.near.iter().rev() {
                    self.rebuild_dirty_section(cx, cy, cz);
                }
                for i in (0..3).rev() {
                    let Some((cx, cy, cz)) = sel.to_add[i] else {
                        continue;
                    };
                    if start.elapsed() >= std::time::Duration::from_millis(10) {
                        // 源 `ttt >= MaxFrameTime` → break；非空 toAdd 在压缩中已被移除 → 未重建项不再保留（源行为，差异登记）。
                        break;
                    }
                    let visible = self
                        .meshes
                        .iter()
                        .find(|m| m.cx == cx && m.cy == cy && m.cz == cz)
                        .map(|m| m.visible)
                        .unwrap_or(true);
                    if !visible && i != 2 {
                        // 源 `toAdd[i] = NULL; toAdd[0] = NULL; break;`：被清空项留在 dirtyChunks（挂起）。
                        pending.push((cx, cy, cz));
                        if i != 0 {
                            if let Some(t) = sel.to_add[0] {
                                if sel.to_add[i] != Some(t) {
                                    pending.push(t);
                                }
                            }
                        }
                        break;
                    }
                    self.rebuild_dirty_section(cx, cy, cz);
                }
                self.pending_dirty_chunks = pending;
                self.rebuilt = true;
            }
        }
        // 源 `LevelRenderer::render`（LevelRenderer.cpp:331-333）：每次渲染 `resortChunks` + `DistanceChunkSorter` 排序后绘制
        // （PORT-NET-140）：重排 meshes 供窗口按序上传/绘制。
        self.sort_render_meshes();
    }

    /// 重建单个 16³ 子块网格（源 `Chunk::rebuild`；PORT-NET-145）并登记为窗口增量上传项。
    fn rebuild_dirty_section(&mut self, cx: i32, cy: i32, cz: i32) {
        let entry = build_chunk_section(&self.game.level, cx, cy, cz);
        match entry {
            Some(mesh_entry) => {
                if let Some(slot) = self
                    .meshes
                    .iter_mut()
                    .find(|m| m.cx == cx && m.cy == cy && m.cz == cz)
                {
                    *slot = mesh_entry;
                } else {
                    self.meshes.push(mesh_entry);
                }
            }
            None => self
                .meshes
                .retain(|m| !(m.cx == cx && m.cy == cy && m.cz == cz)),
        }
        let key = (cx, cy, cz);
        if !self.rebuilt_chunks.contains(&key) {
            self.rebuilt_chunks.push(key);
        }
    }

    fn sort_render_meshes(&mut self) {
        let e = &self.game.player().mob.entity;
        let sections: Vec<(i32, i32, i32, bool)> = self
            .meshes
            .iter()
            .map(|m| (m.cx, m.cy, m.cz, m.visible))
            .collect();
        let order = sort_section_order_visible(&sections, e.x, e.y, e.z);
        if order.len() < 2 {
            return;
        }
        let mut old: Vec<Option<ChunkMeshEntry>> = std::mem::take(&mut self.meshes)
            .into_iter()
            .map(Some)
            .collect();
        let mut new = Vec::with_capacity(old.len());
        for i in order {
            new.push(old[i].take().expect("sort_section_order is a permutation"));
        }
        self.meshes = new;
    }
}

/// 线程化世界准备（源 `Minecraft::setLevel` 的 `generateLevelThread = new CThread(prepareLevel_tspawn)`；PORT-NET-138）。
///
/// 后台线程执行 `prepareLevel` 等价流程（`worldgen::generate_chunks_with_progress`：逐区块生成并更新进度），
/// 完成后通过 channel 交回 `Level`；窗口层在 `frame_update` 轮询（源 `isGeneratingLevel` 期间的 `tick` 提前返回）。
pub struct LevelPrepare {
    /// 世界种子（完成后 `Game::from_level` 使用）。
    pub seed: i64,
    rx: std::sync::mpsc::Receiver<Level>,
    /// 源 `progressStagePercentage`（0..=100；`AtomicI32` 供后台线程写入）。
    progress: std::sync::Arc<std::sync::atomic::AtomicI32>,
}

impl LevelPrepare {
    /// 启动准备线程（源 `Minecraft::setLevel` 的 threadedLevelCreation 分支）。
    pub fn start(seed: i64, radius: i32) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let progress = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(0));
        let p = progress.clone();
        std::thread::Builder::new()
            .name("prepareLevel".to_string())
            .spawn(move || {
                let mut level = Level::new();
                crate::worldgen::generate_chunks_with_progress(
                    &mut level,
                    seed,
                    radius,
                    &mut |v| {
                        p.store(v, std::sync::atomic::Ordering::Relaxed);
                    },
                );
                // 源 `generateLevel` 末尾 `isGeneratingLevel = false`（Minecraft.cpp:1334）
                let _ = tx.send(level);
            })
            .expect("prepareLevel thread");
        LevelPrepare { seed, rx, progress }
    }

    /// 非阻塞检查：完成后返回生成好的 Level（源 `isGeneratingLevel` 变 false 后的 `_levelGenerated`）。
    pub fn try_finish(&mut self) -> Option<Level> {
        self.rx.try_recv().ok()
    }

    /// 当前进度百分比（源 `progressStagePercentage`）。
    pub fn progress(&self) -> i32 {
        self.progress.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// 源 `LevelRenderer::render` 每次渲染的 `resortChunks` + `DistanceChunkSorter` 排序（LevelRenderer.cpp:331-333、
/// DistanceChunkSorter.h：`distanceToSqr(player)`，距离平方 > 32² 且 y<64 时 ×10；无平局判据）；
/// PORT-NET-140。
///
/// Rust 网格按 16×128 整列区块（无 16³ 子块）→ 中心取 `(cx*16+8, 64, cz*16+8)`、`y=0`（<64 的远处惩罚对整列统一生效，
/// 差异登记）；平局保持传入顺序（Rust 稳定排序），源 `std::sort` 对平局元素顺序未指定（差异登记）。
/// 返回按渲染顺序排列的输入下标。
pub fn sort_chunk_order(chunks: &[(i32, i32)], px: f32, py: f32, pz: f32) -> Vec<usize> {
    use crate::chunk_sorter::{distance_less, SortChunk};
    let keys: Vec<SortChunk> = chunks
        .iter()
        .enumerate()
        .map(|(i, &(cx, cz))| {
            let xm = (cx * 16 + 8) as f32;
            let ym = 64.0f32;
            let zm = (cz * 16 + 8) as f32;
            let dx = px - xm;
            let dy = py - ym;
            let dz = pz - zm;
            SortChunk {
                id: i as i32,
                visible: true,
                y: 0,
                distance_sqr: dx * dx + dy * dy + dz * dz,
            }
        })
        .collect();
    let mut order: Vec<usize> = (0..chunks.len()).collect();
    order.sort_by(|&a, &b| {
        if distance_less(&keys[a], &keys[b]) {
            std::cmp::Ordering::Less
        } else if distance_less(&keys[b], &keys[a]) {
            std::cmp::Ordering::Greater
        } else {
            a.cmp(&b)
        }
    });
    order
}

/// 16³ 子块键 `(cx, cy, cz)`（源 `LevelRenderer` 的 `Chunk` 坐标；PORT-NET-145）。
pub type ChunkSectionKey = (i32, i32, i32);

/// 源 `LevelRenderer::tileChanged`（LevelRenderer.cpp:841-874）→ `setDirty(x-1,y-1,z-1, x+1,y+1,z+1)`：
/// 每轴 floorDiv(16) 得到覆盖的子块范围（最多 2 个/轴）；源 `yy = y % yChunks; if (yy<0) yy+=yChunks` →
/// Rust `rem_euclid(CHUNK_SECTIONS)` 保留 y 环绕（如 y=127 时 y+1=128 → cy=8 → 0）。
pub fn dirty_sections_for_tile_change(x: i32, y: i32, z: i32) -> Vec<ChunkSectionKey> {
    let mut out = Vec::new();
    for cx in (x - 1).div_euclid(16)..=(x + 1).div_euclid(16) {
        for cy in (y - 1).div_euclid(16)..=(y + 1).div_euclid(16) {
            let cy = cy.rem_euclid(CHUNK_SECTIONS);
            for cz in (z - 1).div_euclid(16)..=(z + 1).div_euclid(16) {
                out.push((cx, cy, cz));
            }
        }
    }
    out
}

/// 源 `Chunk::distanceToSqr`（子块中心 `(cx*16+8, cy*16+8, cz*16+8)`；PORT-NET-144/145）。
pub fn section_distance_sqr(cx: i32, cy: i32, cz: i32, px: f32, py: f32, pz: f32) -> f32 {
    let xm = (cx * 16 + 8) as f32;
    let ym = (cy * 16 + 8) as f32;
    let zm = (cz * 16 + 8) as f32;
    let dx = px - xm;
    let dy = py - ym;
    let dz = pz - zm;
    dx * dx + dy * dy + dz * dz
}

/// 源 `LevelRenderer::updateDirtyChunks` 快速路径的选择段（LevelRenderer.cpp:623-671、:717-745；PORT-NET-152）：
/// - 视野外（`|cx-pcx|>VIEW_CHUNKS || |cz-pcz|>VIEW_CHUNKS`）或非法 cy 丢弃（既有 Rust 行为）；
/// - `distanceToSqr > 32²` 的远子块按源 `toAdd[3]` 插入算法（含源 `index--`/`index > 0` 边界；未插入者留在 remaining）；
/// - `distanceToSqr <= 32²` 的近子块进 `near`（源 nearChunks），按 `DirtyChunkSorter`（`dirty_less`；visible 恒 true，id 取 dirty 原下标）排序；
/// - 非空 `toAdd` 项从 remaining 移除（源 :721-741 压缩），其余保持原顺序。
pub struct DirtyChunkSelection {
    pub near: Vec<ChunkSectionKey>,
    pub to_add: [Option<ChunkSectionKey>; 3],
    pub remaining: Vec<ChunkSectionKey>,
}
pub fn select_dirty_chunks_source(
    dirty: &[ChunkSectionKey],
    pcx: i32,
    pcz: i32,
    px: f32,
    py: f32,
    pz: f32,
) -> DirtyChunkSelection {
    use crate::chunk_sorter::{dirty_less, SortChunk};
    let count = 3usize;
    let key = |s: ChunkSectionKey, id: i32| -> SortChunk {
        SortChunk {
            id,
            visible: true,
            y: s.1 * 16,
            distance_sqr: section_distance_sqr(s.0, s.1, s.2, px, py, pz),
        }
    };
    let mut near: Vec<(ChunkSectionKey, i32)> = Vec::new();
    let mut to_add: [Option<(ChunkSectionKey, i32)>; 3] = [None; 3];
    let mut dropped = vec![false; dirty.len()];
    for (i, &chunk) in dirty.iter().enumerate() {
        if (chunk.0 - pcx).abs() > VIEW_CHUNKS
            || (chunk.2 - pcz).abs() > VIEW_CHUNKS
            || !(0..CHUNK_SECTIONS).contains(&chunk.1)
        {
            dropped[i] = true;
            continue;
        }
        let d = section_distance_sqr(chunk.0, chunk.1, chunk.2, px, py, pz);
        if d > 1024.0 {
            // 源 `toAdd` 插入（LevelRenderer.cpp:635-656）
            let mut index = 0usize;
            while index < count {
                if let Some((t, tid)) = to_add[index] {
                    if !dirty_less(&key(t, tid), &key(chunk, i as i32)) {
                        break;
                    }
                }
                index += 1;
            }
            let index = index as i32 - 1;
            if index > 0 {
                let mut x = index;
                loop {
                    x -= 1;
                    if x == 0 {
                        break;
                    }
                    to_add[(x - 1) as usize] = to_add[x as usize];
                }
                to_add[index as usize] = Some((chunk, i as i32));
            }
            continue;
        }
        dropped[i] = true;
        near.push((chunk, i as i32));
    }
    near.sort_by(|a, b| {
        if dirty_less(&key(a.0, a.1), &key(b.0, b.1)) {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    let near: Vec<ChunkSectionKey> = near.into_iter().map(|(s, _)| s).collect();
    let to_add_keys: [Option<ChunkSectionKey>; 3] = [
        to_add[0].map(|(s, _)| s),
        to_add[1].map(|(s, _)| s),
        to_add[2].map(|(s, _)| s),
    ];
    let mut remaining = Vec::new();
    for (i, &chunk) in dirty.iter().enumerate() {
        if dropped[i] {
            continue;
        }
        if to_add_keys.iter().flatten().any(|&t| t == chunk) {
            continue;
        }
        remaining.push(chunk);
    }
    DirtyChunkSelection {
        near,
        to_add: to_add_keys,
        remaining,
    }
}

/// 源 `LevelRenderer::render` 的 `resortChunks` + `DistanceChunkSorter`（16³ 子块粒度；PORT-NET-144）：
/// 子块中心 `(cx*16+8, cy*16+8, cz*16+8)`；`SortChunk.y = cy*16`（`distance_less` 对 `d>32² && y<64` 的子块 ×10）；
/// 平局保持输入顺序（源 `std::sort` 平局未定义，差异登记）。返回渲染顺序下标。
pub fn sort_section_order(sections: &[(i32, i32, i32)], px: f32, py: f32, pz: f32) -> Vec<usize> {
    let sections: Vec<(i32, i32, i32, bool)> = sections
        .iter()
        .map(|&(cx, cy, cz)| (cx, cy, cz, true))
        .collect();
    sort_section_order_visible(&sections, px, py, pz)
}

/// 含可见性优先级的子块排序（源 `DirtyChunkSorter`：visible 优先 → 距离 → 平局保持输入顺序；PORT-NET-150）。
pub fn sort_section_order_visible(
    sections: &[(i32, i32, i32, bool)],
    px: f32,
    py: f32,
    pz: f32,
) -> Vec<usize> {
    use crate::chunk_sorter::{distance_less, SortChunk};
    let keys: Vec<SortChunk> = sections
        .iter()
        .enumerate()
        .map(|(i, &(cx, cy, cz, visible))| {
            let xm = (cx * 16 + 8) as f32;
            let ym = (cy * 16 + 8) as f32;
            let zm = (cz * 16 + 8) as f32;
            let dx = px - xm;
            let dy = py - ym;
            let dz = pz - zm;
            SortChunk {
                id: i as i32,
                visible,
                y: cy * 16,
                distance_sqr: dx * dx + dy * dy + dz * dz,
            }
        })
        .collect();
    let mut order: Vec<usize> = (0..sections.len()).collect();
    order.sort_by(|&a, &b| {
        if keys[a].visible != keys[b].visible {
            return if keys[a].visible {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        if distance_less(&keys[a], &keys[b]) {
            std::cmp::Ordering::Less
        } else if distance_less(&keys[b], &keys[a]) {
            std::cmp::Ordering::Greater
        } else {
            a.cmp(&b)
        }
    });
    order
}

/// 源 `LevelRenderer::getLinearCoord`（子块在视距环内的线性索引：`(zz*yChunks + cy)*xChunks + xx`；PORT-NET-151）。
pub fn section_linear_index(cx: i32, cy: i32, cz: i32, pcx: i32, pcz: i32) -> u32 {
    let n = 2 * VIEW_CHUNKS + 1;
    let xx = (cx - (pcx - VIEW_CHUNKS)).rem_euclid(n);
    let zz = (cz - (pcz - VIEW_CHUNKS)).rem_euclid(n);
    ((zz * CHUNK_SECTIONS + cy) * n + xx) as u32
}

/// 源 `LevelRenderer::cull` 的可见性重算条件：`!visible || ((i + cullStep) & 15) == 0`（PORT-NET-151）。
pub fn should_cull_subchunk(visible: bool, linear_index: u32, cull_step: u32) -> bool {
    !visible || ((linear_index + cull_step) & 15) == 0
}
/// 源 `Culler::isVisible(AABB)` / `Chunk::cull` 的视锥剔除（PORT-NET-150）：
/// 从 `mvp`（列主序，GL 裁剪空间 `-w..w`）提取 6 个裁剪平面；对子块 AABB `[cx*16..+16, cy*16..+16, cz*16..+16]`
/// 做 p-vertex 测试（任一平面全部在外 → 不可见）。
pub fn section_visible(mvp: &Mat4, cx: i32, cy: i32, cz: i32) -> bool {
    let mut rows = [[0.0f32; 4]; 4];
    for (r, row) in rows.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = mvp[c * 4 + r];
        }
    }
    let r0 = rows[0];
    let r1 = rows[1];
    let r2 = rows[2];
    let r3 = rows[3];
    let planes = [
        [r3[0] + r0[0], r3[1] + r0[1], r3[2] + r0[2], r3[3] + r0[3]],
        [r3[0] - r0[0], r3[1] - r0[1], r3[2] - r0[2], r3[3] - r0[3]],
        [r3[0] + r1[0], r3[1] + r1[1], r3[2] + r1[2], r3[3] + r1[3]],
        [r3[0] - r1[0], r3[1] - r1[1], r3[2] - r1[2], r3[3] - r1[3]],
        [r3[0] + r2[0], r3[1] + r2[1], r3[2] + r2[2], r3[3] + r2[3]],
        [r3[0] - r2[0], r3[1] - r2[1], r3[2] - r2[2], r3[3] - r2[3]],
    ];
    let x0 = (cx * 16) as f32;
    let y0 = (cy * 16) as f32;
    let z0 = (cz * 16) as f32;
    let x1 = x0 + 16.0;
    let y1 = y0 + 16.0;
    let z1 = z0 + 16.0;
    for pl in planes {
        let px = if pl[0] >= 0.0 { x1 } else { x0 };
        let py = if pl[1] >= 0.0 { y1 } else { y0 };
        let pz = if pl[2] >= 0.0 { z1 } else { z0 };
        if pl[0] * px + pl[1] * py + pl[2] * pz + pl[3] < 0.0 {
            return false;
        }
    }
    true
}

/// 源 `Item::getIcon(0)`（Item.h:244-246）用于 `iconcrack` 的 BreakingItem 纹理索引（PORT-NET-149）：
/// 普通物品取 `ItemDef.icon`；TileItem 家族 `icon = -1` 时按 `TileItem` 构造 `setIcon(Tile::tiles[id]->getTexture(2))`
/// 以 `tile_texture(tile_id)` 计算（Tile/AuxTile 的 parent、TilePlanter 的 tile_id；Cloth/Slab/Sapling/Leaf 取 def.id 作为 tile id）。
pub fn breaking_item_icon(item_id: i32) -> i32 {
    let Some(def) = mc_world::item_table::item(item_id) else {
        return 0;
    };
    if def.icon >= 0 {
        return def.icon;
    }
    use mc_world::item_table::ItemKind;
    let tile_id = match def.kind {
        ItemKind::Tile { parent } | ItemKind::AuxTile { parent } => Some(parent),
        ItemKind::TilePlanter { tile_id } => Some(tile_id),
        ItemKind::SlabTile => {
            // 源 `StoneSlabTileItem::getIcon(0)` → `StoneSlabTile::getTexture(2, STONE_SLAB=0)` = 5
            return 5;
        }
        ItemKind::ClothTile | ItemKind::SaplingTile | ItemKind::LeafTile => Some(def.id),
        _ => None,
    };
    tile_id
        .map(|t| crate::tile_texture::tile_texture(t as u8))
        .unwrap_or(0)
}
/// 纹理名 → 静态字符串（运行期纹理集的名字全部来自 `textures::name` 常量）。
fn texture_name_static(name: &str) -> &'static str {
    for cand in [
        crate::textures::name::TERRAIN,
        crate::textures::name::PARTICLES,
        crate::textures::name::GUI,
        crate::textures::name::GUI_ICONS,
        crate::textures::name::GUI_ITEMS,
        crate::textures::name::GUI_BLOCKS,
        crate::textures::name::DIRT,
        crate::textures::name::FONT,
        crate::textures::name::TITLE,
        crate::textures::name::WHITE,
        crate::textures::name::MOB_CHAR,
        crate::textures::name::MOB_CHICKEN,
        crate::textures::name::MOB_COW,
        crate::textures::name::MOB_CREEPER,
        crate::textures::name::MOB_PIG,
        crate::textures::name::MOB_PIGZOMBIE,
        crate::textures::name::MOB_SHEEP,
        crate::textures::name::MOB_SHEEP_FUR,
        crate::textures::name::MOB_SKELETON,
        crate::textures::name::MOB_SPIDER,
        crate::textures::name::MOB_ZOMBIE,
        crate::textures::name::ARMOR_CLOTH_1,
        crate::textures::name::ARMOR_CLOTH_2,
        crate::textures::name::ARMOR_CHAIN_1,
        crate::textures::name::ARMOR_CHAIN_2,
        crate::textures::name::ARMOR_IRON_1,
        crate::textures::name::ARMOR_IRON_2,
        crate::textures::name::ARMOR_DIAMOND_1,
        crate::textures::name::ARMOR_DIAMOND_2,
        crate::textures::name::ARMOR_GOLD_1,
        crate::textures::name::ARMOR_GOLD_2,
    ] {
        if cand == name {
            return cand;
        }
    }
    crate::textures::name::TERRAIN
}

/// 从纹理集里的 `font/default.png` 推导字符宽度表（源 `Font::init`）。
pub fn load_font(textures: &crate::textures::Textures) -> crate::font::Font {
    let mut f = crate::font::Font::new();
    if let Some(tex) = textures.get(crate::textures::name::FONT) {
        f.init(tex);
    }
    f
}

/// 物品显示名（源 `ItemInstance::getName()` → `I18n::get(desc + ".name")`）。
///
/// 源查 `assets/lang/en_US.lang`；语言表为空（资产缺失）时回退到旧的可读化占位（差异 D-1）。
pub fn item_display_name(
    i18n: &crate::i18n::I18n,
    item: &mc_world::item_instance::ItemInstance,
) -> String {
    if i18n.is_empty() {
        return readable_item_name(item.id);
    }
    i18n.get_or_fallback(&format!("{}.name", item.description_id()))
}

/// 语言表缺失时的可读化回退（旧行为；源无此分支）。
fn readable_item_name(id: i32) -> String {
    match mc_world::item_table::item(id) {
        Some(def) => {
            let raw = def.desc_id.trim_start_matches("item.");
            let mut out = String::with_capacity(raw.len());
            let mut upper = true;
            for ch in raw.chars() {
                if ch == '.' || ch == '_' {
                    out.push(' ');
                    upper = true;
                } else if upper {
                    out.extend(ch.to_uppercase());
                    upper = false;
                } else {
                    out.push(ch);
                }
            }
            out
        }
        None => format!("Item {id}"),
    }
}

/// 渲染器（持有 GPU 资源）。
pub struct Renderer {
    pub pipeline: RenderPipeline,
    /// HUD 专用管线（独立 MVP uniform，避免与 3D 通道互相覆盖）。
    pub hud_pipeline: RenderPipeline,
    pub hud_bind_group: wgpu::BindGroup,
    pub depth: wgpu::TextureView,
    pub bind_group: wgpu::BindGroup,
    pub width: u32,
    pub height: u32,
    /// HUD/粒子批次用的每纹理绑定组（源 `loadAndBindTexture` 的 GPU 等价物）。
    pub hud_bind_groups: Vec<(&'static str, wgpu::BindGroup)>,
    /// 3D 通道（实体批次）用的每纹理绑定组：与地形共用同一管线，只换纹理。
    pub world_bind_groups: Vec<(&'static str, wgpu::BindGroup)>,
}

impl Renderer {
    pub fn new(
        ctx: &GpuContext,
        width: u32,
        height: u32,
        color_format: wgpu::TextureFormat,
        textures: &crate::textures::Textures,
    ) -> Self {
        // 真实地形图集（源 terrain.png）；缺失时 Textures 已回退程序化占位（D-3）
        let terrain = textures
            .get(crate::textures::name::TERRAIN)
            .cloned()
            .unwrap_or_else(|| mc_render::texture::TextureAtlas {
                width: crate::atlas::ATLAS_SIZE,
                height: crate::atlas::ATLAS_SIZE,
                rgba: crate::atlas::procedural_atlas(),
            });
        let pipeline = ctx.create_pipeline_for(
            &terrain.rgba,
            terrain.width,
            terrain.height,
            color_format,
            wgpu::TextureFormat::Depth32Float,
        );
        // HUD/粒子走 2D 管线：不参与深度测试、不写深度、不剔除（源 setupGuiScreen 之后
        // GUI 阶段的 glDisable(GL_DEPTH_TEST) + glDepthMask(false) + 关 CULL_FACE）
        let hud_pipeline = ctx.create_hud_pipeline_for(
            &terrain.rgba,
            terrain.width,
            terrain.height,
            color_format,
            wgpu::TextureFormat::Depth32Float,
        );
        // 每个运行期纹理一个绑定组（源按名字绑定）
        let hud_bind_groups: Vec<(&'static str, wgpu::BindGroup)> = textures
            .iter()
            .map(|(name, atlas)| {
                (
                    texture_name_static(name),
                    ctx.create_bind_group_with_atlas(&hud_pipeline, atlas),
                )
            })
            .collect();
        // 3D 通道（实体）绑定组：源 `MobRenderer::bindTexture(mob->getTexture())`。
        let world_bind_groups: Vec<(&'static str, wgpu::BindGroup)> = textures
            .iter()
            .map(|(name, atlas)| {
                (
                    texture_name_static(name),
                    ctx.create_bind_group_with_atlas(&pipeline, atlas),
                )
            })
            .collect();
        let depth = create_depth(ctx, width, height);
        let bind_group =
            ctx.create_bind_group(&pipeline, &pipeline.texture_view, &pipeline.sampler);
        let hud_bind_group = ctx.create_bind_group(
            &hud_pipeline,
            &hud_pipeline.texture_view,
            &hud_pipeline.sampler,
        );
        Renderer {
            pipeline,
            hud_pipeline,
            hud_bind_group,
            depth,
            bind_group,
            width,
            height,
            hud_bind_groups,
            world_bind_groups,
        }
    }

    /// 按纹理名取 HUD 绑定组（源 `textures->loadAndBindTexture(name)`）。
    pub fn hud_bind_group_for(&self, name: &str) -> &wgpu::BindGroup {
        self.hud_bind_groups
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, g)| g)
            .unwrap_or(&self.hud_bind_group)
    }

    /// 按纹理名取 3D 通道绑定组（实体批次的 `bindTexture`）；未知名字回退地形。
    pub fn world_bind_group_for(&self, name: &str) -> &wgpu::BindGroup {
        self.world_bind_groups
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, g)| g)
            .unwrap_or(&self.bind_group)
    }

    pub fn resize(&mut self, ctx: &GpuContext, width: u32, height: u32) {
        self.width = width.max(1);
        self.height = height.max(1);
        self.depth = create_depth(ctx, self.width, self.height);
    }
}

fn create_depth(ctx: &GpuContext, width: u32, height: u32) -> wgpu::TextureView {
    let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mc-depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

#[cfg(test)]
mod remote_mesh_tests {
    use super::*;

    #[test]
    fn build_remote_meshes_only_includes_loaded_chunks() {
        let mut level = Level::new();
        assert!(build_remote_meshes(&level, 0, 0).is_empty());
        level.ensure_chunk(0, 0);
        level.set_tile(1, 10, 1, 1);
        let meshes = build_remote_meshes(&level, 0, 0);
        assert_eq!(meshes.len(), 8, "每列 8 个 16³ y 子块（PORT-NET-144）");
        assert_eq!(
            meshes
                .iter()
                .map(|m| (m.cx, m.cy, m.cz))
                .collect::<Vec<_>>(),
            (0..8).map(|cy| (0, cy, 0)).collect::<Vec<_>>()
        );
        assert!(meshes.iter().all(|m| m.buffers.is_none()));
    }

    #[test]
    fn build_chunk_mesh_returns_only_loaded_chunk() {
        let mut level = Level::new();
        assert!(build_chunk_mesh(&level, 0, 0).is_none());
        level.ensure_chunk(0, 0);
        let entries = build_chunk_mesh(&level, 0, 0).expect("loaded chunk meshes");
        assert_eq!(entries.len(), 8);
        assert_eq!((entries[0].cx, entries[0].cy, entries[0].cz), (0, 0, 0));
        assert!(entries.iter().all(|m| m.buffers.is_none()));
    }

    #[test]
    fn chunk_mesh_split_into_16_cubed_sections() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile(1, 70, 1, 1));
        let entries = build_chunk_mesh(&level, 0, 0).expect("loaded");
        let non_empty: Vec<i32> = entries
            .iter()
            .filter(|e| !e.mesh.all_empty())
            .map(|e| e.cy)
            .collect();
        assert_eq!(non_empty, vec![4], "y=70 → cy=4（64..80）子块");
        assert!(level.set_tile(2, 10, 2, 1));
        let entries = build_chunk_mesh(&level, 0, 0).unwrap();
        let non_empty: Vec<i32> = entries
            .iter()
            .filter(|e| !e.mesh.all_empty())
            .map(|e| e.cy)
            .collect();
        assert_eq!(non_empty, vec![0, 4], "y=10 → cy=0 与 y=70 → cy=4");
    }

    #[test]
    fn render_sections_sorted_by_3d_distance_with_low_section_penalty() {
        // player (8,70,8)：cy4 中心 y=72（d=4 近）；cy0 中心 y=8（d=3844 > 32² 且 y=0<64 → ×10）→ cy4 先
        assert_eq!(
            sort_section_order(&[(0, 0, 0), (0, 4, 0)], 8.0, 70.0, 8.0),
            vec![1, 0]
        );
        // 同一列 dx=50：cy0（y=0<64，d=6344→×10）vs cy7（y=112，d=5000 无罚）→ cy7 先
        assert_eq!(
            sort_section_order(&[(3, 0, 0), (3, 7, 0)], 6.0, 70.0, 8.0),
            vec![1, 0],
            "低子块（y<64）远处 ×10 惩罚"
        );
    }
    #[test]
    fn remote_game_syncs_level_and_ticks_after_start_game() {
        use mc_net::net_event_callback::NetEventCallback;
        use mc_net::packet::StartGamePacket;

        let session = MultiplayerSession::connect("127.0.0.1", 1, 2002, "Steve")
            .expect("connection attempt should start");
        let mut game = Game::new_remote(session);
        assert!(game.remote.is_some());
        assert_eq!(game.level.entities.len(), 1, "占位玩家");
        let pkt = StartGamePacket {
            level_seed: 1234,
            level_generator_version: 0,
            game_type: 2,
            entity_id: 50,
            x: 4.0,
            y: 66.0,
            z: 5.0,
        };
        game.remote
            .as_mut()
            .unwrap()
            .client
            .handle_start_game(0, &pkt);
        game.tick_network();
        assert!(game.remote.as_ref().unwrap().client.level.is_none());
        assert_eq!(game.level.seed, 1234);
        assert_eq!(game.level.entities.len(), 1);
        let player = &game.level.entities[game.player_index];
        assert_eq!(player.mob.entity.entity_id, 50);
        assert_eq!(player.owner, 2002);
        assert!(game.game_mode.creative);
        assert!(game.geometry_dirty);
        game.tick();
        assert_eq!(
            game.level.time, 1,
            "联机 tick 走客户端 MultiPlayerLevel::tick"
        );
    }

    #[test]
    fn level_difficulty_follows_source_rules() {
        use mc_net::net_event_callback::NetEventCallback;
        use mc_net::packet::StartGamePacket;

        let mut game = Game::new(12345);
        game.tick();
        assert_eq!(
            game.level.difficulty,
            Difficulty::Normal,
            "单机 options 默认 NORMAL"
        );
        let session = MultiplayerSession::connect("127.0.0.1", 1, 2002, "Steve")
            .expect("connection attempt should start");
        let mut remote = Game::new_remote(session);
        let pkt = StartGamePacket {
            level_seed: 1234,
            level_generator_version: 0,
            game_type: 1,
            entity_id: 50,
            x: 4.0,
            y: 66.0,
            z: 5.0,
        };
        remote
            .remote
            .as_mut()
            .unwrap()
            .client
            .handle_start_game(0, &pkt);
        remote.tick_network();
        remote.tick();
        assert_eq!(
            remote.level.difficulty,
            Difficulty::Easy,
            "联机客户端恒 EASY"
        );
    }

    #[test]
    fn remote_miss_time_set_and_decrements() {
        use mc_net::net_event_callback::NetEventCallback;
        use mc_net::packet::StartGamePacket;

        let session = MultiplayerSession::connect("127.0.0.1", 1, 2002, "Steve")
            .expect("connection attempt should start");
        let mut game = Game::new_remote(session);
        assert!(!game.is_remote_synced(), "StartGame 前未同步");
        // Survival StartGame ↓ 使 game_mode.creative=false（非创造未命中才置 missTime）。
        let pkt = StartGamePacket {
            level_seed: 1234,
            level_generator_version: 0,
            game_type: 1,
            entity_id: 50,
            x: 4.0,
            y: 66.0,
            z: 5.0,
        };
        game.remote
            .as_mut()
            .unwrap()
            .client
            .handle_start_game(0, &pkt);
        game.tick_network();
        assert!(game.is_remote_synced(), "StartGame 后已同步");
        assert!(game.hit.is_none());
        game.handle_input(&mc_platform::window::InputEvent::MouseButton {
            button: 0,
            pressed: true,
        });
        assert_eq!(game.miss_time, 10, "未命中且非创造 → missTime=10");
        game.handle_input(&mc_platform::window::InputEvent::MouseButton {
            button: 0,
            pressed: true,
        });
        assert_eq!(game.miss_time, 10, "missTime>0 时左键直接返回");
        game.tick();
        assert_eq!(game.miss_time, 9, "每 tick missTime--");
    }

    #[test]
    fn remote_game_syncs_gui_messages_with_ticks() {
        let session = MultiplayerSession::connect("127.0.0.1", 1, 2002, "Steve")
            .expect("connection attempt should start");
        let mut game = Game::new_remote(session);
        game.remote.as_mut().unwrap().client.handler.messages = vec!["first".to_string()];
        game.sync_remote_gui_messages();
        assert_eq!(game.remote_gui_messages, vec![("first".to_string(), 0)]);
        game.sync_remote_gui_messages();
        assert_eq!(game.remote_gui_messages, vec![("first".to_string(), 1)]);
        game.remote
            .as_mut()
            .unwrap()
            .client
            .handler
            .messages
            .insert(0, "new".to_string());
        game.sync_remote_gui_messages();
        assert_eq!(
            game.remote_gui_messages,
            vec![("new".to_string(), 0), ("first".to_string(), 2)]
        );
        // >30 条新消息尾部截断：新消息 0、旧消息年龄保留（Gui::addMessage 上限 30）。
        let handler: Vec<String> = (0..30).map(|i| format!("m{i}")).collect();
        game.remote.as_mut().unwrap().client.handler.messages = handler;
        game.sync_remote_gui_messages();
        assert_eq!(game.remote_gui_messages.len(), 30);
        {
            let msgs = &mut game.remote.as_mut().unwrap().client.handler.messages;
            msgs.insert(0, "mnew".to_string());
            msgs.truncate(30);
        }
        game.sync_remote_gui_messages();
        assert_eq!(game.remote_gui_messages[0], ("mnew".to_string(), 0));
        assert_eq!(game.remote_gui_messages[1], ("m0".to_string(), 1));
        assert_eq!(game.remote_gui_messages.len(), 30);
    }

    #[test]
    fn wrap_message_lines_splits_by_font_width() {
        let mut font = crate::font::Font::new();
        for w in font.char_widths.iter_mut() {
            *w = 6;
        }
        assert_eq!(
            wrap_message_lines(&font, "abcdef", 12),
            vec!["ab", "cd", "ef"]
        );
        assert_eq!(
            wrap_message_lines(&font, "abcde", 12),
            vec!["ab", "cd", "e"]
        );
        assert_eq!(wrap_message_lines(&font, "ab", 12), vec!["ab"]);
        assert_eq!(wrap_message_lines(&font, "", 12), vec![""]);
    }

    #[test]
    fn local_prediction_changes_mark_chunk_dirty() {
        use mc_net::net_event_callback::NetEventCallback;
        use mc_net::packet::StartGamePacket;

        let session = MultiplayerSession::connect("127.0.0.1", 1, 2002, "Steve")
            .expect("connection attempt should start");
        let mut game = Game::new_remote(session);
        let pkt = StartGamePacket {
            level_seed: 1234,
            level_generator_version: 0,
            game_type: 2,
            entity_id: 50,
            x: 4.0,
            y: 66.0,
            z: 5.0,
        };
        game.remote
            .as_mut()
            .unwrap()
            .client
            .handle_start_game(0, &pkt);
        game.tick_network();
        let _ = game.take_dirty_chunks();
        assert!(game.level.multiplayer_client);
        assert!(game.level.set_tile(1, 20, 1, 1));
        game.tick_network();
        let dirty = game.take_dirty_chunks();
        // set_tile(1,20,1) → tileChanged 子块 (0,1,0)（y 20 → cy=1；x/z 无边界跨块）
        assert!(
            dirty.contains(&(0, 1, 0)),
            "local set_tile should mark section dirty: {dirty:?}"
        );
    }

    #[test]
    fn dirty_sections_for_tile_change_matches_source_set_dirty() {
        // 块内方块：单子块
        assert_eq!(dirty_sections_for_tile_change(5, 5, 5), vec![(0, 0, 0)]);
        // 边界 x/z=16、y=64（±1 均跨 16 边界）：2×2×2 = 8 子块
        let mut got = dirty_sections_for_tile_change(16, 64, 16);
        got.sort();
        assert_eq!(
            got,
            vec![
                (0, 3, 0),
                (0, 3, 1),
                (0, 4, 0),
                (0, 4, 1),
                (1, 3, 0),
                (1, 3, 1),
                (1, 4, 0),
                (1, 4, 1),
            ]
        );
        // y=127 → y+1=128 → floorDiv=8 → 源 `yy = y % yChunks` 环绕为 0（PORT-NET-145）
        let got = dirty_sections_for_tile_change(0, 127, 0);
        assert!(got.contains(&(-1, 7, -1)));
        assert!(got.contains(&(-1, 0, -1)));
        assert!(got.contains(&(0, 7, 0)));
        assert!(got.contains(&(0, 0, 0)));
    }

    #[test]
    fn playapp_full_rebuild_sets_upload_plan() {
        let session = MultiplayerSession::connect("127.0.0.1", 1, 2002, "Steve")
            .expect("connection attempt should start");
        let mut app = PlayApp::new_remote(session);
        app.update();
        assert!(app.full_rebuild, "首帧全量重建 → 窗口全量上传");
        assert!(app.rebuilt_chunks.is_empty());
    }

    #[test]
    fn frame_rotation_skips_turn_while_screen_covers() {
        let mut game = Game::new(12345);
        let y0 = game.player().mob.entity.y_rot;
        game.handle_input(&InputEvent::MouseMotion { dx: 60.0, dy: 0.0 });
        game.frame_rotation(0.0, false);
        assert_eq!(game.mouse_dx, 0.0, "鼠标增量总是被消费");
        game.tick_frame_rotation(0);
        assert!(game.mouse_rot.rot_x_last != 0.0, "屏幕覆盖时转向仍折成速度");
        game.tick = 1;
        game.frame_rotation(0.0, false);
        assert_eq!(game.player().mob.entity.y_rot, y0, "屏幕覆盖时不转头");
    }

    #[test]
    fn playapp_cross_chunk_rebuild_is_incremental() {
        let mut app = PlayApp::new(12345);
        app.update();
        assert!(app.full_rebuild, "首帧全量重建");
        app.full_rebuild = false;
        app.rebuilt = false;
        let before = app.meshes.len();
        let p = app.game.player().mob.entity.clone();
        app.game_mut()
            .player_mut()
            .mob
            .entity
            .set_pos(p.x + 16.0, p.y, p.z);
        app.update();
        assert!(!app.full_rebuild, "跨区块只做增量重建");
        assert!(app.rebuilt, "增量重建需通知窗口补传");
        let after: Vec<(i32, i32, i32)> = app.meshes.iter().map(|m| (m.cx, m.cy, m.cz)).collect();
        assert!(!after.is_empty(), "仍有视距内网格");
        assert!(after.len() < before, "世界边缘列已移出视距");
        let pcx = mc_core::mth::floor(app.game.player().mob.entity.x) >> 4;
        let pcz = mc_core::mth::floor(app.game.player().mob.entity.z) >> 4;
        assert!(
            after.iter().all(|&(cx, _, cz)| cx >= pcx - VIEW_CHUNKS
                && cx <= pcx + VIEW_CHUNKS
                && cz >= pcz - VIEW_CHUNKS
                && cz <= pcz + VIEW_CHUNKS),
            "网格列必须在新的视距环内"
        );
        let unique: std::collections::HashSet<_> = after.iter().copied().collect();
        assert_eq!(unique.len(), after.len(), "同一子块不应重复");
        assert_eq!(after.len() % 8, 0, "每列 8 个 16³ 子块");
    }

    #[test]
    fn singleplayer_bed_use_starts_sleep_and_stop_wakes() {
        let mut game = Game::new(12345);
        // 夜晚（源 `level->isDay()` = `skyDarken < 4`）
        game.level.sky_darken = 15;
        let e = game.player().mob.entity.clone();
        let x = e.x.floor() as i32 + 2;
        let y = (e.y - e.height_offset).floor() as i32;
        let z = e.z.floor() as i32;
        // 床：尾块 data=0（朝 SOUTH），头块 data=8（朝向 0 + HEAD_PIECE_DATA）
        assert!(game.level.set_tile_and_data(x, y, z, 26, 0));
        assert!(game.level.set_tile_and_data(x, y, z + 1, 26, 8));
        game.hit = Some((x, y, z, 1));
        // 源 `GameMode::useItemOn` 先 `Tile::use`（BedTile::use）→ 吞掉物品使用
        assert!(game.use_item_on(), "床交互吸收本次使用");
        assert!(game.player().is_sleeping());
        assert_eq!(game.player().bed_position, (x, y, z + 1));
        assert!(game.take_in_bed_screen(), "InBedScreen 请求");
        assert_ne!(game.level.get_data(x, y, z + 1) & 4, 0, "头块占用位");
        // 已睡后再点同一张床：`stopSleepInBed(false, true, true)`
        assert!(game.use_item_on());
        assert!(!game.player().is_sleeping());
        assert_eq!(game.level.get_data(x, y, z + 1) & 4, 0);
    }

    /// PORT-CLIENT-136：单机存档内 `Tile::use` 子集（门/铁门/活板门/栅栏门/红石矿/TNT）。
    #[test]
    fn singleplayer_tile_use_subset_matches_source() {
        let mut game = Game::new(12345);
        let (x, y, z) = (2, 70, 2);
        // 木门：下格 data 0（关闭）+ 上格 data 8（UPPER_BIT）。
        assert!(game
            .level
            .set_tile_and_data(x, y, z, mc_world::tile_door::DOOR_WOOD_ID as i32, 0));
        assert!(game.level.set_tile_and_data(
            x,
            y + 1,
            z,
            mc_world::tile_door::DOOR_WOOD_ID as i32,
            8
        ));
        game.hit = Some((x, y, z, 2));
        assert!(game.use_item_on(), "木门交互吞掉物品使用");
        assert_eq!(game.level.get_data(x, y, z) & 4, 4, "下格 OPEN 位翻转");
        assert!(
            game.pending_sounds
                .iter()
                .any(|s| s.name.starts_with("random.door_")),
            "SOUND_OPEN_DOOR 本地播放"
        );
        assert!(game.use_item_on());
        assert_eq!(game.level.get_data(x, y, z) & 4, 0, "再点一次关闭");
        // 铁门：handled 但不切换、不播声。
        game.pending_sounds.clear();
        assert!(game
            .level
            .set_tile_and_data(x, y, z, mc_world::tile_door::DOOR_IRON_ID as i32, 0));
        assert!(game.level.set_tile_and_data(
            x,
            y + 1,
            z,
            mc_world::tile_door::DOOR_IRON_ID as i32,
            8
        ));
        game.hit = Some((x, y, z, 2));
        assert!(game.use_item_on(), "铁门 use 返回 true");
        assert_eq!(game.level.get_data(x, y, z) & 4, 0, "铁门不切换");
        assert!(game.pending_sounds.is_empty(), "铁门不播开门声");
        // 活板门：data ^= 4。
        assert!(game
            .level
            .set_tile_and_data(x, y, z, mc_world::tile_use::TRAPDOOR_ID as i32, 0));
        game.hit = Some((x, y, z, 2));
        assert!(game.use_item_on());
        assert_eq!(game.level.get_data(x, y, z), 4, "活板门切 OPEN 位");
        // 栅栏门：data 朝向 2、玩家 yRot 0 → 原方向 == (0+2)%4 → 改向 0 并打开。
        assert!(game
            .level
            .set_tile_and_data(x, y, z, mc_world::tile_use::FENCE_GATE_ID as i32, 2));
        game.player_mut().mob.entity.y_rot = 0.0;
        game.hit = Some((x, y, z, 2));
        assert!(game.use_item_on());
        assert_eq!(game.level.get_data(x, y, z), 4, "栅栏门朝向修正 + OPEN_BIT");
        // 红石矿：interact 点亮且不吞物品使用（空手 → 返回 false）。
        assert!(game.level.set_tile_and_data(
            x,
            y,
            z,
            mc_world::tile_use::REDSTONE_ORE_ID as i32,
            0
        ));
        game.hit = Some((x, y, z, 2));
        assert!(!game.use_item_on(), "红石矿 use 返回基类 false");
        assert_eq!(
            game.level.get_tile(x, y, z),
            mc_world::tile_use::REDSTONE_ORE_LIT_ID as i32,
            "红石矿点亮"
        );
        // TNT：空手 → 不点燃；打火石 → 点燃 + 方块清零 + PrimedTnt 入列。
        assert!(game
            .level
            .set_tile_and_data(x, y, z, mc_world::tile_tnt::TNT_TILE_ID, 0));
        game.hit = Some((x, y, z, 2));
        let tnt_before = game.level.primed_tnts.len();
        assert!(!game.use_item_on(), "空手不能点燃 TNT");
        assert_eq!(
            game.level.get_tile(x, y, z),
            mc_world::tile_tnt::TNT_TILE_ID
        );
        game.player_mut()
            .inventory
            .base
            .set_item(36, Some(&ItemInstance::new(259, 1, 0)));
        assert!(game.player_mut().inventory.move_to_selected_slot(36, false));
        game.hit = Some((x, y, z, 2));
        assert!(game.use_item_on(), "打火石点燃 TNT");
        assert_eq!(game.level.get_tile(x, y, z), 0, "TNT setTile(0)");
        assert_eq!(
            game.level.primed_tnts.len(),
            tnt_before + 1,
            "PrimedTnt 入列"
        );
    }

    /// PORT-CLIENT-137：单机箱子屏点击搬运（背包 ⇄ 箱子）+ 快照 + 关闭清坐标。
    #[test]
    fn singleplayer_chest_click_moves_items_between_sides() {
        let mut game = Game::new(12345);
        let (x, y, z) = (2, 70, 2);
        assert!(game
            .level
            .set_tile_and_data(x, y, z, mc_world::tile_use::CHEST_ID as i32, 0));
        // 背包区第一格（库存槽 9）放 5 个泥土。
        game.player_mut()
            .inventory
            .base
            .set_item(9, Some(&ItemInstance::new(3, 5, 0)));
        game.hit = Some((x, y, z, 2));
        assert!(game.use_item_on(), "箱子交互打开容器屏");
        let request = game.take_container_screen().expect("容器屏请求");
        assert_eq!(request.pos, Some((x, y, z)), "单机容器坐标随请求传递");
        assert_eq!(request.type_, 0, "ChestScreen");
        // 快照：箱子 27 槽、背包 36 槽（源 getItems(inventoryPane) 槽 9..45）。
        let (container, inventory) = game.container_snapshot().expect("容器快照");
        assert_eq!(container.len(), 27);
        assert_eq!(inventory.len(), 36);
        assert_eq!(inventory[0].map(|i| (i.id, i.count)), Some((3, 5)));
        // 点击背包槽 0（库存槽 9）：整组泥土进箱子。
        assert!(game.container_click(0, 0), "背包 → 箱子");
        let (container, inventory) = game.container_snapshot().expect("容器快照");
        assert_eq!(container[0].map(|i| (i.id, i.count)), Some((3, 5)));
        assert!(inventory[0].is_none(), "源槽清空");
        let chest = game.level.get_tile_entity(x, y, z).expect("箱子实体");
        match chest {
            mc_world::storage::entities_dat::StoredTileEntity::Chest(c) => {
                assert_eq!(
                    c.container.get_item(0).map(|i| (i.id, i.count)),
                    Some((3, 5)),
                    "写回 ChestTileEntity"
                );
            }
            _ => panic!("应为箱子实体"),
        }
        // 点击箱子槽 0：整组泥土回背包。
        assert!(game.container_click(1, 0), "箱子 → 背包");
        let (container, inventory) = game.container_snapshot().expect("容器快照");
        assert!(container[0].is_none(), "箱子槽清空");
        assert_eq!(inventory[0].map(|i| (i.id, i.count)), Some((3, 5)));
        // 关闭容器后快照失效。
        game.close_container(0);
        assert!(game.container_snapshot().is_none(), "关闭后无容器快照");
    }

    /// PORT-CLIENT-139：玩家移动后插值起点仍是移动前位置（相机插值有效，不再 20Hz 阶梯）。
    #[test]
    fn player_tick_keeps_interpolation_origin_before_move() {
        let mut game = Game::new(12345);
        game.keys_down.push(b'W' as i32);
        let before = {
            let e = &game.player().mob.entity;
            (e.x, e.y, e.z)
        };
        game.tick();
        let e = &game.player().mob.entity;
        assert_eq!(
            (e.x_old, e.y_old, e.z_old),
            before,
            "插值起点必须是移动前位置"
        );
        assert!(
            (e.x, e.z) != (before.0, before.2),
            "按 W 应产生位移（实际 {:.3},{:.3}）",
            e.x,
            e.z
        );
    }

    /// PORT-CLIENT-139：`Game::tick` 不再消费鼠标增量（只由 `frame_rotation` 每帧消费）。
    #[test]
    fn tick_does_not_consume_mouse_rotation() {
        let mut game = Game::new(12345);
        game.mouse_dx = 40.0;
        let y_rot = game.player().mob.entity.y_rot;
        game.tick();
        assert_eq!(game.player().mob.entity.y_rot, y_rot, "tick 不转向");
        assert_eq!(game.mouse_dx, 40.0, "tick 不清零鼠标增量");
        // 源 `GameRenderer::render`：累积 → tick 折成 `rot_x_last` → 每帧 `turn(deltaT*last)`。
        game.frame_rotation(0.0, false);
        game.tick_frame_rotation(0);
        game.frame_rotation(0.5, true);
        assert_ne!(
            game.player().mob.entity.y_rot,
            y_rot,
            "frame_rotation 才应用转向"
        );
    }

    /// PORT-CLIENT-140：快捷栏按实际窗口尺寸贴底（源 `Gui::getSlotPos` 的 screenHeight - 22）。
    #[test]
    fn hud_toolbar_uses_actual_window_size() {
        let app = PlayApp::from_game(Game::new(12345));
        for (w, h) in [(1536, 864), (1024, 640)] {
            let batches = app.hud_batches(w, h);
            let gui = batches
                .iter()
                .find(|b| b.texture == crate::textures::name::GUI)
                .expect("快捷栏批次");
            let max_y = gui.verts.iter().map(|v| v.y).fold(f32::MIN, f32::max);
            let expected_bottom = ((h as f32 / 3.0) as i32) as f32;
            assert!(
                (max_y - expected_bottom).abs() < 0.01,
                "快捷栏底部应贴窗口底部（w={w} h={h}）: {max_y} != {expected_bottom}"
            );
        }
    }

    #[test]
    fn threaded_level_prepare_reports_progress_and_builds_game() {
        let mut prep = LevelPrepare::start(12345, 1);
        let mut level = None;
        for _ in 0..5000 {
            if let Some(lv) = prep.try_finish() {
                level = Some(lv);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let level = level.expect("prepareLevel 线程完成");
        // 源 `progressStagePercentage = 100 * pp++ / Max`：3x3 区块最后回报 100*8/9 = 88
        assert_eq!(prep.progress(), 100 * 8 / 9);
        assert_eq!(level.chunks.len(), 9);
        // 源 `_levelGenerated`：以生成好的 Level 建玩家（落地）
        let game = Game::from_level(level, 12345);
        assert_eq!(game.level.chunks.len(), 9);
        assert_eq!(game.level.entities.len(), 1);
        assert!(game.player().mob.entity.y > 1.0);
    }

    #[test]
    fn save_and_load_world_applies_loaded_player_tag() {
        let dir = std::env::temp_dir().join(format!("mcpe_rs_world_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir_s = dir.to_str().unwrap().to_string();
        let mut game = Game::new(12345);
        game.level.time = 54321;
        assert!(game.level.set_tile_and_data(2, 70, 2, 1, 0));
        {
            let p = game.player_mut();
            p.mob.entity.set_pos(30.5, 70.0, 31.5);
            p.mob.health = 13;
            p.score = 7;
            p.bed_position = (3, 64, 5);
            p.sleep_counter = 7;
            p.inventory.base.set_item(
                9,
                Some(&mc_world::item_instance::ItemInstance::new(3, 5, 0)),
            );
            p.abilities.instabuild = true;
            p.abilities.invulnerable = true;
        }
        assert!(game.save_world(&dir_s), "save_world");
        assert!(std::path::Path::new(&format!("{dir_s}/level.dat")).exists());
        let loaded = Game::load_world(&dir_s).expect("load_world");
        assert_eq!(loaded.level.seed, 12345);
        assert_eq!(loaded.level.time, 54321);
        assert_eq!(loaded.level.get_tile(2, 70, 2), 1, "区块经 chunks.dat 恢复");
        let p = loaded.player();
        assert_eq!(p.mob.health, 13);
        assert_eq!(p.score, 7);
        assert_eq!(p.bed_position, (3, 64, 5));
        assert_eq!(p.sleep_counter, 7);
        assert!(p.abilities.instabuild, "abilities 经 loadedPlayerTag 载入");
        assert!(p.abilities.invulnerable);
        assert_eq!(
            p.inventory.base.get_item(9).map(|i| (i.id, i.count)),
            Some((3, 5)),
            "Inventory 经 loadedPlayerTag 载入"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn render_chunk_distance_order_matches_distance_sorter_with_stable_ties() {
        // 源 `Chunk::distanceToSqr`：区块中心 (cx*16+8, 64, cz*16+8)；近→远
        assert_eq!(
            sort_chunk_order(&[(0, 0), (1, 0), (2, 0)], 100.0, 70.0, 8.0),
            vec![2, 1, 0]
        );
        // 对称平局（d <= 32²）保持输入顺序
        assert_eq!(
            sort_chunk_order(&[(0, 0), (1, 0)], 16.0, 70.0, 8.0),
            vec![0, 1]
        );
        // 远处平局（d > 32² 且 y<64 → ×10，双方相同）仍保持输入顺序
        assert_eq!(
            sort_chunk_order(&[(14, 0), (10, 0)], 200.0, 70.0, 8.0),
            vec![0, 1]
        );
        assert_eq!(
            sort_chunk_order(&[(3, 3), (0, 0), (2, 1)], 0.0, 70.0, 0.0),
            vec![1, 2, 0]
        );
    }

    #[test]
    fn pick_target_finds_entity_and_suppresses_tile_hit() {
        let mut game = Game::new(12345);
        let (px, py, pz, me) = {
            let e = &game.player().mob.entity;
            (e.x, e.y, e.z, e.entity_id)
        };
        let mut random = Random::new(7);
        let counter = EntityIdCounter::new();
        let mut target = Player::new(&counter, &mut random, false, (0, 0, 0));
        let tid = me + 1000;
        target.mob.entity.entity_id = tid;
        // 相机 yaw=0 → 视线 (0,0,-1)；目标玩家位于正前方 2 格、眼高射线穿过其 bb
        target.mob.entity.set_pos(px, py + EYE_HEIGHT, pz - 2.0);
        game.level.add_player(target);
        game.player_mut().mob.entity.set_rot(0.0, 0.0);
        let (tile, entity) = game.pick_target();
        assert!(
            tile.is_none(),
            "实体命中时 hitResult.type=ENTITY（hit=None）"
        );
        assert_eq!(entity, Some(tid));
        // 视线转向后方 → 不再命中
        game.player_mut().mob.entity.set_rot(180.0, 0.0);
        let (_, entity) = game.pick_target();
        assert_eq!(entity, None);
    }

    #[test]
    fn attack_entity_applies_damage_and_respects_no_pvp() {
        let mut game = Game::new(12345);
        let (px, py, pz, me) = {
            let e = &game.player().mob.entity;
            (e.x, e.y, e.z, e.entity_id)
        };
        let mut random = Random::new(7);
        let counter = EntityIdCounter::new();
        let mut target = Player::new(&counter, &mut random, false, (0, 0, 0));
        let tid = me + 1000;
        target.mob.entity.entity_id = tid;
        target.mob.entity.set_pos(px, py + EYE_HEIGHT, pz - 2.0);
        game.level.add_player(target);
        game.player_mut().mob.entity.set_rot(0.0, 0.0);
        let dmg = game.player().inventory.attack_damage();
        assert!(dmg > 0);
        // 源 handleBuildAction 每 tick（左键按住）实体 ATTACK：swing + InteractPacket + gameMode->attack
        game.hit_entity = Some(tid);
        game.mouse_left = true;
        game.tick();
        let health = game
            .level
            .entities
            .iter()
            .find(|p| p.mob.entity.entity_id == tid)
            .unwrap()
            .mob
            .health;
        assert_eq!(
            health,
            20 - dmg,
            "单机 player->attack → target->hurt 结算伤害"
        );
        // noPvP：GameMode::attack 早退（目标重置后不再受伤）
        for p in game.level.entities.iter_mut() {
            if p.mob.entity.entity_id == tid {
                p.mob.health = 20;
                p.mob.invulnerable_time = 0;
            }
        }
        game.level.adventure_settings.no_pvp = true;
        game.hit_entity = Some(tid);
        game.mouse_left = true;
        game.tick();
        let health = game
            .level
            .entities
            .iter()
            .find(|p| p.mob.entity.entity_id == tid)
            .unwrap()
            .mob
            .health;
        assert_eq!(health, 20, "adventureSettings.noPvp 阻止对玩家攻击");
        game.mouse_left = false;
    }

    #[test]
    fn interact_entity_applies_dye_enemy() {
        let mut game = Game::new(12345);
        let (px, py, pz, me) = {
            let e = &game.player().mob.entity;
            (e.x, e.y, e.z, e.entity_id)
        };
        let mut random = Random::new(7);
        let counter = EntityIdCounter::new();
        let mut sheep = mc_world::entity::mob::kinds::spawn_sheep(&counter, &mut random);
        let sid = me + 2000;
        sheep.entity.entity_id = sid;
        sheep.entity.set_pos(px, py, pz - 2.0);
        sheep.sheep_set_color(0);
        game.level.add_mob(sheep);
        // 快捷栏放置染料（aux=1 → ClothTile data = !1 & 0xf = 14 != 0）
        game.player_mut()
            .inventory
            .base
            .set_item(40, Some(&ItemInstance::new(351, 5, 1)));
        assert!(game.player_mut().inventory.move_to_selected_slot(40, false));
        game.player_interact(sid);
        let sheep = game
            .level
            .mobs
            .iter()
            .find(|m| m.entity.entity_id == sid)
            .unwrap();
        let expected = mc_world::entity::mob::kinds::cloth_tile_data_for_item_aux_value(1);
        assert_ne!(expected, 0);
        assert_eq!(
            sheep.sheep_color(),
            expected,
            "DyePowderItem::interactEnemy 染羊"
        );
        let sel = game.player().inventory.get_selected().unwrap();
        assert_eq!(sel.count, 4, "染料使用一次后 count-1");
    }

    #[test]
    fn level_listener_effects_drain_with_distance_culling() {
        let mut game = Game::new(12345);
        let (px, py, pz) = {
            let e = &game.player().mob.entity;
            (e.x, e.y, e.z)
        };
        game.level
            .add_particle("smoke", px, py + 1.0, pz, 0.0, 0.0, 0.0, 0);
        game.level
            .add_particle("reddust", px, py + 1.0, pz, 0.0, 0.0, 0.0, 0);
        game.level
            .add_particle("flame", px, py + 1.0, pz, 0.0, 0.0, 0.0, 0);
        game.level
            .add_particle("lava", px, py + 1.0, pz, 0.0, 0.0, 0.0, 0);
        game.level
            .add_particle("smoke", px + 100.0, py, pz, 0.0, 0.0, 0.0, 0);
        game.level.play_sound("random.pop", px, py, pz, 0.5, 1.0);
        game.level
            .play_sound("random.pop", px + 100.0, py, pz, 0.5, 1.0);
        game.drain_client_effects();
        assert_eq!(game.particles.count_particles(), "M 4 T 0");
        assert_eq!(game.pending_sounds.len(), 1, ">16 格的音效被剔除");
    }

    #[test]
    fn dirty_selection_matches_source_toadd_insertion_and_compaction() {
        // 玩家 (40,70,8)，pcx=2,pcz=0；cy=4 中心 y=72 → dy=-2
        let dirty = vec![
            (0, 4, 0),
            (2, 4, 0),
            (4, 4, 0),
            (5, 4, 0),
            (6, 4, 0),
            (8, 4, 0),
            (0, 0, 0),
        ];
        let sel = select_dirty_chunks_source(&dirty, 2, 0, 40.0, 70.0, 8.0);
        assert_eq!(sel.near, vec![(2, 4, 0)], "近子块 d=4 <= 1024");
        // 源 toAdd[3] 插入算法（LevelRenderer.cpp:635-656）：
        // (0,4,0) d1028 → toAdd[2]；(4,4,0) d1028 → toAdd[1]；(5,4,0)/(6,4,0)/(0,0,0) 因 dirty_less 阻断未插入
        assert_eq!(
            sel.to_add,
            [None, Some((4, 4, 0)), Some((0, 4, 0))],
            "源 toAdd 插入边界（index--/index>0）逐行复刻"
        );
        assert_eq!(
            sel.remaining,
            vec![(5, 4, 0), (6, 4, 0), (0, 0, 0)],
            "未插入 toAdd 的远子块保留原顺序（源压缩 :721-741）；视野外 (8,4,0) 丢弃"
        );
        assert!(section_distance_sqr(2, 4, 0, 40.0, 70.0, 8.0) <= 1024.0);
        assert!(section_distance_sqr(6, 4, 0, 40.0, 70.0, 8.0) > 1024.0);
    }

    #[test]
    fn lava_particle_tick_emits_smoke_with_shared_random() {
        let mut game = Game::new(12345);
        let mut shared = Random::new(0);
        let mut mth = Random::new(0);
        let mut lava = crate::particle::Particle::lava(8.5, 70.0, 8.5, &mut shared, &mut mth);
        lava.lifetime = 1000;
        lava.age = 0;
        game.particles.add(lava);
        assert_eq!(game.particles.count_particles(), "M 1 T 0");
        let mut engine = std::mem::take(&mut game.particles);
        let mut r1 = Random::new(7);
        let mut r2 = Random::new(7);
        engine.tick_with_randoms(&ParticleWorld { level: &game.level }, &mut r1, &mut r2);
        game.particles = engine;
        assert_eq!(
            game.particles.count_particles(),
            "M 2 T 0",
            "LavaParticle::tick 以 sharedRandom.nextFloat() > age/lifetime 生成 smoke"
        );
    }

    #[test]
    fn listener_dispatches_explode_particle() {
        let mut game = Game::new(12345);
        let (px, py, pz) = {
            let e = &game.player().mob.entity;
            (e.x, e.y, e.z)
        };
        game.level
            .add_particle("explode", px, py + 1.0, pz, 0.1, 0.2, 0.3, 0);
        game.drain_client_effects();
        assert_eq!(game.particles.count_particles(), "M 1 T 0");
    }

    #[test]
    fn listener_dispatches_bubble_crit_and_breaking_items() {
        let mut game = Game::new(12345);
        let (px, py, pz) = {
            let e = &game.player().mob.entity;
            (e.x, e.y, e.z)
        };
        game.level
            .add_particle("bubble", px, py + 1.0, pz, 0.0, 0.0, 0.0, 0);
        game.level
            .add_particle("crit", px, py + 1.0, pz, 0.0, 0.0, 0.0, 0);
        game.level
            .add_particle("iconcrack", px, py + 1.0, pz, 0.0, 0.0, 0.0, 332);
        game.level
            .add_particle("snowballpoof", px, py + 1.0, pz, 0.0, 0.0, 0.0, 0);
        game.drain_client_effects();
        // MISC：bubble + crit；BreakingItem 归 ITEM_TEXTURE 桶（count_particles 只显示 M/T）
        assert_eq!(game.particles.count_particles(), "M 2 T 0");
        assert_eq!(
            crate::particle_engine::texture_slot(crate::particle::ParticleKind::BreakingItem),
            crate::particle::ITEM_TEXTURE
        );
    }

    #[test]
    fn breaking_item_icon_resolves_plain_and_tile_items() {
        assert_eq!(breaking_item_icon(332), 14, "snowball icon");
        assert_eq!(
            breaking_item_icon(1),
            crate::tile_texture::tile_texture(1),
            "TileItem parent=1 → tile_texture(1)（源 getTexture(2)）"
        );
        assert_eq!(breaking_item_icon(-12345), 0, "未知物品回退 0");
        assert_eq!(
            breaking_item_icon(44),
            5,
            "Slab getIcon(0) → getTexture(2, STONE_SLAB)=5"
        );
        assert_eq!(
            breaking_item_icon(35),
            crate::tile_texture::tile_texture(35)
        );
        assert_eq!(breaking_item_icon(6), crate::tile_texture::tile_texture(6));
        assert_eq!(
            breaking_item_icon(18),
            crate::tile_texture::tile_texture(18)
        );
    }

    #[test]
    fn frustum_visibility_culls_sections_behind_camera() {
        // 裁剪体 [-1,1]^3：0.05 缩放使子块 0..16 → 0..0.8 落在体内
        let mut mvp = identity();
        mvp[0] = 0.05;
        mvp[5] = 0.05;
        mvp[10] = 0.05;
        mvp[15] = 1.0;
        assert!(
            section_visible(&mvp, 0, 0, 0),
            "子块 0..16 → 0..0.8 ∈ [-1,1] 可见"
        );
        assert!(
            !section_visible(&mvp, 40, 0, 0),
            "x 2..2.8 超出右侧平面不可见"
        );
    }

    #[test]
    fn sort_section_order_visible_prioritizes_visible() {
        let secs = [(0, 0, 0, false), (3, 0, 0, true), (1, 0, 0, false)];
        let order = sort_section_order_visible(&secs, 8.0, 8.0, 8.0);
        assert_eq!(order[0], 1, "visible 优先");
        assert_eq!(order, vec![1, 0, 2]);
    }

    #[test]
    fn cull_step_schedule_and_linear_index_match_source() {
        assert!(should_cull_subchunk(true, 0, 0));
        assert!(!should_cull_subchunk(true, 0, 1));
        assert!(should_cull_subchunk(true, 0, 16));
        assert!(should_cull_subchunk(false, 5, 3));
        let i = section_linear_index(2, 4, 0, 2, 0);
        assert_eq!(i, ((4 * 8 + 4) * 9 + 4) as u32);
        assert!(section_linear_index(100, 7, -50, 2, 0) < (9 * 8 * 9) as u32);
    }
    /// PORT-CLIENT-141：草方块按面选纹理（顶 0 / 底 2 / 侧 3），顶面带草色 tint。
    #[test]
    fn grass_block_renders_per_face_texture() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile_and_data(1, 10, 1, 2, 0));
        let render = WorldRender { level: &level };
        let mesh = rebuild_chunk(&render, (0, 0, 0), (16, 16, 16));
        let verts = mesh.layer(MeshLayer::Opaque);
        assert!(!verts.is_empty(), "草方块应产生 Opaque 网格");
        let br = level.get_brightness(1, 11, 1);
        assert!(br > 0.0, "白天顶部亮度应为正（实际 {br}）");
        let has_uv = |u0: f32, u1: f32| verts.iter().any(|v| v.u >= u0 && v.u < u1);
        assert!(has_uv(0.0, 1.0 / 16.0), "顶面 grass_top 纹理（tex 0）");
        assert!(
            has_uv(3.0 / 16.0, 4.0 / 16.0),
            "侧面 grass_side 纹理（tex 3）"
        );
        assert!(has_uv(2.0 / 16.0, 3.0 / 16.0), "底面 dirt 纹理（tex 2）");
        let rgb = |c: u32| {
            (
                (c & 0xff) as i32,
                ((c >> 8) & 0xff) as i32,
                ((c >> 16) & 0xff) as i32,
            )
        };
        // golden 基线（render/tile_renderer.json 的 grass 用例）：草方块六面为白 × 面亮度系数；
        // 源非 AO 路径的"顶面乘 0x339933"与本仓 golden 不一致，按 golden 保留全白（见任务卡差异）。
        let all_white = verts.iter().all(|v| {
            let (r, g, b) = rgb(v.color);
            r == g && g == b
        });
        assert!(all_white, "草方块六面应为白 × 面亮度系数");
    }

    /// PORT-CLIENT-141：上方有雪时草方块侧面用 68（4*16+4）。
    #[test]
    fn grass_side_under_snow_uses_snow_cap_texture() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile_and_data(1, 10, 1, 2, 0));
        assert!(level.set_tile_and_data(1, 11, 1, 78, 0));
        let render = WorldRender { level: &level };
        assert_eq!(
            ChunkLevel::get_texture(&render, 2, 1, 10, 1, BlockFace::South),
            4 * 16 + 4
        );
        let mut level2 = Level::new();
        level2.ensure_chunk(0, 0);
        assert!(level2.set_tile_and_data(1, 10, 1, 2, 0));
        let render2 = WorldRender { level: &level2 };
        assert_eq!(
            ChunkLevel::get_texture(&render2, 2, 1, 10, 1, BlockFace::South),
            3,
            "无雪时 grass_side"
        );
    }

    /// PORT-CLIENT-141：水走液体渲染（BLEND 层、水位 < 1、纹理 205/206）。
    #[test]
    fn water_block_uses_liquid_renderer() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile_and_data(1, 10, 1, 8, 0));
        let render = WorldRender { level: &level };
        let mesh = rebuild_chunk(&render, (0, 0, 0), (16, 16, 16));
        let verts = mesh.layer(MeshLayer::Blend);
        assert!(!verts.is_empty(), "水应在 BLEND 层");
        let max_y = verts.iter().map(|v| v.y).fold(f32::MIN, f32::max);
        assert!(
            max_y < 11.0 - 1e-3,
            "液体表面高度应小于满格（max_y={max_y}）"
        );
        let has = |u0: f32, u1: f32| verts.iter().any(|v| v.u >= u0 && v.u <= u1 + 1e-3);
        assert!(
            has(208.0 / 256.0, 209.0 / 256.0),
            "水面 UV 来自 water 纹理 205（xt=208）"
        );
        assert!(
            has(224.0 / 256.0, 225.0 / 256.0),
            "水侧面 UV 来自 water 侧面纹理 206（xt=224）"
        );
    }

    /// PORT-CLIENT-141：十字植物走 cross 渲染（AlphaTest 层），不再是整块。
    #[test]
    fn tallgrass_uses_cross_renderer() {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        assert!(level.set_tile_and_data(1, 10, 1, 31, 1));
        let render = WorldRender { level: &level };
        let mesh = rebuild_chunk(&render, (0, 0, 0), (16, 16, 16));
        assert!(
            !mesh.layer(MeshLayer::AlphaTest).is_empty(),
            "高草应在 AlphaTest 层"
        );
        assert!(
            mesh.layer(MeshLayer::Opaque).is_empty(),
            "高草不应再按整块渲染"
        );
    }
}
