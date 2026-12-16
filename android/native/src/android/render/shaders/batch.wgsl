// 2D batch pipeline: same math as the legacy batch.vert + batch.frag, written
// as one WGSL module. All positions are in physical pixels (origin top-left).

struct BatchUniform {
    viewport: vec2<f32>,
    shift_y: f32,
    opacity: f32,
    crop: vec4<f32>,
    clip_rect: vec4<f32>,
    clip_radius: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var<uniform> uni: BatchUniform;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
    @location(1) screen_position: vec2<f32>,
    @location(2) tint: vec4<f32>,
};

@vertex
fn vs(input: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.screen_position = input.position + vec2<f32>(0.0, uni.shift_y);
    out.position = vec4<f32>(
        out.screen_position / uni.viewport * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0),
        0.0,
        1.0,
    );
    out.tex_coord = uni.crop.xy + input.uv * uni.crop.zw;
    out.tint = vec4<f32>(input.color.rgb * input.color.a, input.color.a) * uni.opacity;
    return out;
}

@fragment
fn fs(input: VertexOut) -> @location(0) vec4<f32> {
    var coverage: f32 = 1.0;
    if (uni.clip_radius >= 0.0) {
        let half_size = uni.clip_rect.zw * 0.5;
        let radius = min(uni.clip_radius, min(half_size.x, half_size.y));
        let q = abs(input.screen_position - uni.clip_rect.xy - half_size)
            - (half_size - vec2<f32>(radius));
        let distance = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
        coverage = clamp(0.5 - distance, 0.0, 1.0);
    }
    return textureSampleLevel(image, image_sampler, input.tex_coord, 0.0) * input.tint * coverage;
}
