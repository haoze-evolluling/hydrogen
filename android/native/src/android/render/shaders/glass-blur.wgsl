// Glass blur: separable Gaussian, 12 taps. WGSL port of glass-blur.frag.

struct GlassBlurUniform {
    axis: vec2<f32>,
    center_weight: f32,
    _pad0: f32,
    // WGSL uniform arrays have a 16-byte element stride: [offset, weight, 0, 0].
    taps: array<vec4<f32>, 6>,
};

@group(0) @binding(0) var<uniform> uni: GlassBlurUniform;
@group(1) @binding(0) var content_image: texture_2d<f32>;
@group(1) @binding(1) var content_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs(input: VertexOut) -> @location(0) vec4<f32> {
    let uv = input.uv;
    var pixel = textureSampleLevel(content_image, content_sampler, uv, 0.0) * uni.center_weight;
    for (var i: i32 = 0; i < 6; i = i + 1) {
        let delta = uni.axis * uni.taps[i].x;
        let pair = textureSampleLevel(content_image, content_sampler, uv + delta, 0.0)
            + textureSampleLevel(content_image, content_sampler, uv - delta, 0.0);
        pixel += pair * uni.taps[i].y;
    }
    return pixel;
}
