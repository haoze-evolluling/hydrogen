// Glass crop: the wallpaper slice for a glass surface. WGSL port of
// the legacy glass-crop.frag.

struct GlassCropUniform {
    source: vec4<f32>,
    previous_source: vec4<f32>,
    previous_opacity: f32,
    _pad0: f32,
    sample_footprint: vec2<f32>,
    _pad1: vec2<f32>,
};

@group(0) @binding(0) var<uniform> uni: GlassCropUniform;
@group(1) @binding(0) var wallpaper_image: texture_2d<f32>;
@group(1) @binding(1) var wallpaper_sampler: sampler;
@group(2) @binding(0) var previous_image: texture_2d<f32>;
@group(2) @binding(1) var previous_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn sample_wallpaper(
    image: texture_2d<f32>,
    image_sampler: sampler,
    region: vec4<f32>,
    uv: vec2<f32>,
) -> vec3<f32> {
    let at = region.xy + uv * region.zw;
    if (uni.sample_footprint.x == 0.0) {
        return textureSampleLevel(image, image_sampler, at, 0.0).rgb;
    }
    // Approximate glass downsamples the slice without a Gaussian pass, so one
    // work texel stands for a reduction-wide pixel footprint. Average a 5x5
    // grid across that footprint.
    let half_footprint = uni.sample_footprint * region.zw;
    var total = vec3<f32>(0.0);
    for (var y: i32 = 0; y < 5; y = y + 1) {
        for (var x: i32 = 0; x < 5; x = x + 1) {
            let tap = vec2<f32>(f32(x), f32(y)) * 0.5 - vec2<f32>(1.0);
            total += textureSampleLevel(image, image_sampler, at + half_footprint * tap, 0.0).rgb;
        }
    }
    return total / 25.0;
}

@fragment
fn fs(input: VertexOut) -> @location(0) vec4<f32> {
    let uv = input.uv;
    var color = sample_wallpaper(wallpaper_image, wallpaper_sampler, uni.source, uv);
    if (uni.previous_opacity > 0.0) {
        let previous = sample_wallpaper(
            previous_image,
            previous_sampler,
            uni.previous_source,
            uv,
        );
        color = mix(color, previous, uni.previous_opacity);
    }
    let luma = dot(color, vec3<f32>(0.213, 0.715, 0.072));
    let saturated = mix(vec3<f32>(luma), color, GLASS_SATURATION);
    let contrast_shift = (luma - 0.5) * (GLASS_CONTRAST - 1.0);
    return vec4<f32>(clamp(saturated + vec3<f32>(contrast_shift), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
