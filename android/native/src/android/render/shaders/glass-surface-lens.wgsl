// Glass surface with the API 33 liquid lens (the LIQUID_LENS variant).
// Port of LiquidGlassEffectApi33.kt, adapted from Kyant0/AndroidLiquidGlass
// (Apache 2.0) via ReSukiSU's Lens.kt. All lens distances are full-resolution
// pixels. WGSL port of glass-surface.frag with LIQUID_LENS defined.

struct GlassSurfaceUniform {
    size: vec2<f32>,
    focus_x: f32,
    focus_y: f32,
    dim: f32,
    _pad0: f32,
    light_state: vec2<f32>,
    corner_radius: f32,
    refraction_height: f32,
    refraction_amount: f32,
    lens_enabled: u32,
    _pad1: vec4<f32>,
};

@group(0) @binding(0) var<uniform> uni: GlassSurfaceUniform;
@group(1) @binding(0) var content_image: texture_2d<f32>;
@group(1) @binding(1) var content_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn sd_rounded_rect(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - (half_size - vec2<f32>(radius));
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

fn grad_sd_rounded_rect(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> vec2<f32> {
    let q = abs(p) - (half_size - vec2<f32>(radius));
    if (q.x >= 0.0 || q.y >= 0.0) {
        let outside = max(q, vec2<f32>(0.0));
        if (dot(outside, outside) > 0.0) {
            return sign(p) * normalize(outside);
        }
    }
    let gx = step(q.y, q.x);
    return sign(p) * vec2<f32>(gx, 1.0 - gx);
}

fn circle_map(x: f32) -> f32 {
    return 1.0 - sqrt(max(0.0, 1.0 - x * x));
}

fn lens(coord: vec2<f32>, uv: vec2<f32>) -> vec4<f32> {
    let half_size = uni.size * 0.5;
    let p = coord - half_size;
    let sd = sd_rounded_rect(p, half_size, uni.corner_radius);
    if (-sd >= uni.refraction_height) {
        return textureSampleLevel(content_image, content_sampler, uv, 0.0);
    }
    let d = circle_map(1.0 - -sd / uni.refraction_height) * uni.refraction_amount;
    let grad_radius = min(
        uni.corner_radius * LENS_CORNER_GRADIENT,
        min(half_size.x, half_size.y),
    );
    let normal = grad_sd_rounded_rect(p, half_size, grad_radius);
    let grad = normal / max(length(normal), 0.00001);
    let refracted = coord + d * grad;
    let dispersion = LENS_DISPERSION * ((p.x * p.y) / (half_size.x * half_size.y));
    let offset = d * grad * dispersion;
    let red = textureSampleLevel(content_image, content_sampler, (refracted + offset) / uni.size, 0.0);
    let green = textureSampleLevel(content_image, content_sampler, refracted / uni.size, 0.0);
    let blue = textureSampleLevel(content_image, content_sampler, (refracted - offset) / uni.size, 0.0);
    return vec4<f32>(red.r, green.g, blue.b, green.a);
}

@fragment
fn fs(input: VertexOut) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let coord = uv * uni.size;
    var color: vec3<f32>;
    if (uni.lens_enabled != 0u) {
        color = lens(coord, uv).rgb;
    } else {
        color = textureSampleLevel(content_image, content_sampler, uv, 0.0).rgb;
    }
    let press = uni.light_state.y;
    let tint = mix(uni.dim - TINT_GRADIENT, uni.dim + TINT_GRADIENT, uv.y)
        - TINT_PRESS * press * max(1.0 - 2.0 * uv.y, 0.0);
    color = mix(color, GLASS_TINT, tint);
    var sheen: f32;
    if (uv.y < SHEEN_HEIGHT) {
        sheen = mix(SHEEN_TOP + SHEEN_PRESS * press, SHEEN_MIDDLE, uv.y / SHEEN_HEIGHT);
    } else {
        sheen = mix(SHEEN_MIDDLE, SHEEN_BOTTOM, (uv.y - SHEEN_HEIGHT) / (1.0 - SHEEN_HEIGHT));
    }
    color = mix(color, GLASS_SHEEN, sheen);
    let r = length(coord - vec2<f32>(uni.focus_x, uni.focus_y)) / (uni.size.y * LIGHT_RADIUS);
    var light: f32;
    if (r < LIGHT_CORE) {
        light = mix(LIGHT_CENTER + LIGHT_PRESS * press, LIGHT_EDGE, r / LIGHT_CORE);
    } else {
        light = LIGHT_EDGE * clamp((1.0 - r) / (1.0 - LIGHT_CORE), 0.0, 1.0);
    }
    color = mix(color, GLASS_LIGHT, light * uni.light_state.x);
    let shade = (SHADE_ALPHA + SHADE_PRESS * press)
        * clamp((uv.y - SHADE_START) / (1.0 - SHADE_START), 0.0, 1.0);
    return vec4<f32>(color * (1.0 - shade), 1.0);
}
