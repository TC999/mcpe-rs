
// 复刻 GLES1.1 固定管线语义（源 gles.cpp drawArrayVTC + GameRenderer 层状态）
// 顶点：pos(3f) + uv(2f) + color(4UB ABGR 打包)；片元 = 纹理 × 顶点色（GL_MODULATE）
struct Uniforms {
    mvp: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: u32,
) -> VertexOut {
    var out: VertexOut;
    out.pos = uniforms.mvp * vec4<f32>(pos, 1.0);
    out.uv = uv;
    // ABGR 打包解包（源 Tesselator.cpp:208）→ RGBA 归一化
    let r = f32((color >> 0u) & 0xFFu);
    let g = f32((color >> 8u) & 0xFFu);
    let b = f32((color >> 16u) & 0xFFu);
    let a = f32((color >> 24u) & 0xFFu);
    out.color = vec4<f32>(r, g, b, a) / 255.0;
    return out;
}

// OPAQUE / BLEND 共用片元：GL_MODULATE
@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let tex_color = textureSample(tex, samp, in.uv);
    return tex_color * in.color;
}

// ALPHATEST 片元：GLES 默认 GREATER ref=0（alpha <= 0 丢弃）
@fragment
fn fs_main_alpha_test(in: VertexOut) -> @location(0) vec4<f32> {
    let tex_color = textureSample(tex, samp, in.uv);
    let result = tex_color * in.color;
    if (result.a <= 0.0) {
        discard;
    }
    return result;
}

// 受伤/死亡红色 overlay（源 MobRenderer.cpp:92-131）：`GL_TEXTURE_2D` 关闭 + `COLOR_MATERIAL`，
// 纯色顶点（半透明红，alpha 由 ABGR 解出）。片元 = 顶点色（不乘纹理）。
@fragment
fn fs_overlay(in: VertexOut) -> @location(0) vec4<f32> {
    return in.color;
}
