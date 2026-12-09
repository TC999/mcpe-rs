//! wgpu 顶点缓冲上传对拍（PORT-RENDER-009，L0 几何）。
//!
//! 无 GPU 环境自动跳过（ADR-001 §3.3：适配器不可得 → 打印原因，不判失败）。

use mc_render::chunk_mesh::{ChunkLevel, MeshLayer};
use mc_render::gpu::GpuContext;
use mc_render::tesselator::Vertex;

fn quantize_hash(verts: &[Vertex]) -> u64 {
    // 04-verification §5.3：位置量化 1/256 格、UV 量化 1/4096 后 FNV-1a64
    let q = |v: f32, scale: f32| -> i64 { (v * scale).round() as i64 };
    let mut h: u64 = 0xCBF29CE484222325;
    let mix = |b: u8, h: &mut u64| {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001B3);
    };
    for v in verts {
        for f in [v.x, v.y, v.z] {
            let qv = q(f, 256.0).to_le_bytes();
            for b in qv {
                mix(b, &mut h);
            }
        }
        for f in [v.u, v.v] {
            let qv = q(f, 4096.0).to_le_bytes();
            for b in qv {
                mix(b, &mut h);
            }
        }
        for b in v.color.to_le_bytes() {
            mix(b, &mut h);
        }
    }
    h
}

/// 伪随机顶点生成（确定性：种子驱动，CPU/GPU 两侧同一份）。
fn random_vertices(seed: u64, count: usize) -> Vec<Vertex> {
    let mut state = seed;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as u32
    };
    (0..count)
        .map(|_| Vertex {
            x: f32::from_bits(next()),
            y: f32::from_bits(next()),
            z: f32::from_bits(next()),
            u: f32::from_bits(next()),
            v: f32::from_bits(next()),
            color: next(),
        })
        .collect()
}

/// 异步入口：wgpu 的 request_adapter/request_device 是 async。
#[test]
fn vertex_upload_roundtrip_bit_exact() {
    let Some(ctx) = pollster::block_on(GpuContext::new_headless()) else {
        eprintln!("SKIP: 无可用 GPU 适配器（ADR-001 §3.3）");
        return;
    };

    // 场景 1：空数组
    let (buf, len) = ctx.upload_vertices(&[]);
    assert_eq!(len, 0);
    assert!(ctx.read_back(&buf, len).is_empty());

    // 场景 2：随机 1000 顶点（含 NaN/Inf/denormal 位模式——只验证位不变）
    for seed in [1u64, 0xDEADBEEF, 0x123456789ABCDEF] {
        let verts = random_vertices(seed, 1000);
        let (buf, len) = ctx.upload_vertices(&verts);
        assert_eq!(len, 24000);

        let read = ctx.read_back(&buf, len);
        assert_eq!(read.len(), 24000);
        // 逐位比较
        let want: Vec<u8> = verts
            .iter()
            .flat_map(|v| {
                let mut b = Vec::with_capacity(24);
                b.extend_from_slice(&v.x.to_le_bytes());
                b.extend_from_slice(&v.y.to_le_bytes());
                b.extend_from_slice(&v.z.to_le_bytes());
                b.extend_from_slice(&v.u.to_le_bytes());
                b.extend_from_slice(&v.v.to_le_bytes());
                b.extend_from_slice(&v.color.to_le_bytes());
                b
            })
            .collect();
        assert_eq!(read, want, "seed={seed}: GPU 读回与 CPU 顶点位模式不一致");
    }
}

/// ChunkMesh 三层批量上传（源 `Chunk::renderChunk[NumLayers]` 语义）。
#[test]
fn chunk_mesh_layered_upload() {
    let Some(ctx) = pollster::block_on(GpuContext::new_headless()) else {
        eprintln!("SKIP: 无可用 GPU 适配器（ADR-001 §3.3）");
        return;
    };

    // 构建非空 mesh：单层 OPAQUE 1 个方块的顶点
    struct OneBlockLevel;
    impl ChunkLevel for OneBlockLevel {
        fn get_tile(&self, _x: i32, _y: i32, _z: i32) -> u8 {
            1
        }
        fn get_render_layer(&self, _tile_id: u8) -> MeshLayer {
            MeshLayer::Opaque
        }
        fn tesselate(
            &self,
            tess: &mut mc_render::tesselator::Tesselator,
            _tile_id: u8,
            _x: i32,
            _y: i32,
            _z: i32,
        ) -> bool {
            // 一个满格面（4 输入 → 6 输出顶点）
            tess.vertex_uv(0.0, 0.0, 0.0, 0.0, 0.0);
            tess.vertex_uv(1.0, 0.0, 0.0, 1.0, 0.0);
            tess.vertex_uv(1.0, 1.0, 0.0, 1.0, 1.0);
            tess.vertex_uv(0.0, 1.0, 0.0, 0.0, 1.0);
            true
        }
        fn get_texture(
            &self,
            _tile_id: u8,
            _x: i32,
            _y: i32,
            _z: i32,
            _face: mc_render::tile_renderer::BlockFace,
        ) -> i32 {
            0
        }
    }

    let mesh = mc_render::chunk_mesh::rebuild_chunk(&OneBlockLevel, (0, 0, 0), (1, 1, 1));
    assert!(
        mesh.layer(MeshLayer::Opaque).len() == 6,
        "单方块单面应为 6 顶点"
    );

    let buffers = ctx.upload_chunk_mesh(&mesh);
    assert_eq!(buffers.layer_vertices[0], 6, "OPAQUE 层应有 6 顶点");
    assert_eq!(buffers.layer_vertices[1], 0, "ALPHATEST 层应为空");
    assert_eq!(buffers.layer_vertices[2], 0, "BLEND 层应为空");

    // OPAQUE 层读回逐位
    let (buf, len) = buffers.layers[0].as_ref().unwrap();
    let read = ctx.read_back(buf, *len);
    let want: Vec<u8> = mesh
        .layer(MeshLayer::Opaque)
        .iter()
        .flat_map(|v| {
            let mut b = Vec::with_capacity(24);
            b.extend_from_slice(&v.x.to_le_bytes());
            b.extend_from_slice(&v.y.to_le_bytes());
            b.extend_from_slice(&v.z.to_le_bytes());
            b.extend_from_slice(&v.u.to_le_bytes());
            b.extend_from_slice(&v.v.to_le_bytes());
            b.extend_from_slice(&v.color.to_le_bytes());
            b
        })
        .collect();
    assert_eq!(read, want, "ChunkMesh OPAQUE 层上传读回不一致");

    // 量化哈希附加断言（04 §5.3）
    let cpu_hash = quantize_hash(mesh.layer(MeshLayer::Opaque));
    assert_ne!(cpu_hash, 0, "量化哈希不应为 0");
}

/// 量化哈希函数本身的稳定性（同输入同输出）。
#[test]
fn quantize_hash_deterministic() {
    let verts = vec![
        Vertex {
            x: 0.5,
            y: 1.25,
            z: -0.75,
            u: 1.0 / 4096.0,
            v: 2.0 / 4096.0,
            color: 0x12345678,
        },
        Vertex {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            u: 0.0,
            v: 0.0,
            color: 0,
        },
    ];
    let h1 = quantize_hash(&verts);
    let h2 = quantize_hash(&verts);
    assert_eq!(h1, h2);
    // 顶点变化 → 哈希变化
    let mut verts2 = verts.clone();
    verts2[0].x += 1.0 / 256.0;
    assert_ne!(quantize_hash(&verts2), h1);
}
