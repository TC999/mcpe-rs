//! wgpu 后端：顶点缓冲上传链路（PORT-RENDER-009）。
//!
//! # 范围
//!
//! headless 设备初始化（无 surface）→ `Vec<Vertex>` 上传 → 读回逐位验证。
//! 渲染管线（pipeline/shader/纹理）与窗口表面由后续卡处理（ADR-001 §后果）。
//!
//! # 等价性锚点
//!
//! 源 `VertexDeclPTC`（`VertecDecl.h:4-10`）：6 × f32/u32 = 24 字节，
//! `color` 为 ABGR 打包（源 `Tesselator.cpp:208`）。上传到 GPU 后读回必须
//! 与 CPU 侧位模式一致（04-verification §5.3 几何对拍的缓冲层基础）。

use crate::tesselator::Vertex;

/// GPU 上下文（headless：无 surface，仅 Device/Queue）。
pub struct GpuContext {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// ChunkMesh 三层的缓冲句柄（源 `Chunk::renderChunk[NumLayers]` 语义）。
pub struct MeshBuffers {
    /// [OPAQUE, ALPHATEST, BLEND]
    pub layers: [Option<(wgpu::Buffer, u64)>; 3],
    /// 各层顶点数（buffer 字节数 / 24）
    pub layer_vertices: [u64; 3],
}

impl GpuContext {
    /// headless 初始化：请求适配器（无 surface）。
    ///
    /// 适配器不可得（CI 无 GPU、驱动缺失）→ `None`，调用方跳过测试（ADR-001 §3.3）。
    pub async fn new_headless() -> Option<Self> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await?;

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("mc-render-headless"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .ok()?;

        Some(GpuContext { device, queue })
    }

    /// 上传顶点数组。返回 (顶点缓冲, 字节数)。
    ///
    /// 布局：`VertexDeclPTC` = 24 字节/顶点（6 字段，见模块文档）。
    pub fn upload_vertices(&self, verts: &[Vertex]) -> (wgpu::Buffer, u64) {
        let byte_len = std::mem::size_of_val(verts) as u64;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mc-render-vertices"),
            size: byte_len.max(1), // wgpu 不允许 size=0
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !verts.is_empty() {
            // Vertex 是 #[repr(C)] 的 6 字段 POD（tesselator.rs:18），按位转字节
            let bytes = unsafe {
                std::slice::from_raw_parts(
                    verts.as_ptr() as *const u8,
                    std::mem::size_of_val(verts),
                )
            };
            self.queue.write_buffer(&buffer, 0, bytes);
        }
        (buffer, byte_len)
    }

    /// 读回缓冲内容（stage buffer + MAP_READ）。
    pub fn read_back(&self, buffer: &wgpu::Buffer, byte_len: u64) -> Vec<u8> {
        if byte_len == 0 {
            return Vec::new();
        }
        let stage = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mc-render-readback"),
            size: byte_len,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mc-render-copy"),
            });
        encoder.copy_buffer_to_buffer(buffer, 0, &stage, 0, byte_len);
        self.queue.submit(Some(encoder.finish()));

        let slice = stage.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        // wgpu 22 的 map_async 回调在 poll 内驱动；用通道传递结果
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let _ = self.device.poll(wgpu::Maintain::Wait);
        match rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => panic!("map_async 失败: {e}"),
            Err(e) => panic!("map_async 回调丢失: {e}"),
        }
        let data = slice.get_mapped_range().to_vec();
        stage.unmap();
        data
    }

    /// ChunkMesh 三层批量上传。
    pub fn upload_chunk_mesh(&self, mesh: &crate::chunk_mesh::ChunkMesh) -> MeshBuffers {
        use crate::chunk_mesh::MeshLayer;
        let mut buffers = [None, None, None];
        let mut vertices = [0u64; 3];
        for (i, layer) in [MeshLayer::Opaque, MeshLayer::AlphaTest, MeshLayer::Blend]
            .iter()
            .enumerate()
        {
            let layer_verts = mesh.layer(*layer);
            let (buf, len) = self.upload_vertices(layer_verts);
            vertices[i] = len / 24;
            buffers[i] = Some((buf, len));
        }
        MeshBuffers {
            layers: buffers,
            layer_vertices: vertices,
        }
    }
}
