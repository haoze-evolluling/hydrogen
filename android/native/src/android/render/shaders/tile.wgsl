// Dock tile bake: WGSL port of the legacy tile.frag (panel.vert becomes
// fullscreen.wgsl). Same maths, same theme constants.

struct TileUniform {
    size: vec2<f32>,
    motion: vec2<f32>,
    density: f32,
    kind: i32,
    has_back: u32,
    has_fore: u32,
    fore_at: vec4<f32>,
    _pad: vec3<f32>,
};

@group(0) @binding(0) var<uniform> uni: TileUniform;
@group(1) @binding(0) var back_image: texture_2d<f32>;
@group(1) @binding(1) var back_sampler: sampler;
@group(2) @binding(0) var fore_image: texture_2d<f32>;
@group(2) @binding(1) var fore_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn rounded(p: vec2<f32>, half_size: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn coverage(d: f32) -> f32 {
    return clamp(0.5 - d / max(fwidth(d), 0.0001), 0.0, 1.0);
}

fn glyph(color: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
    if (uni.kind == 0) {
        let cell = step(vec2<f32>(0.5), p);
        let c = vec2<f32>(LIBRARY_CELL_SIZE * 0.5) + cell * LIBRARY_CELL_STRIDE;
        let mask = coverage(rounded(
            p - c,
            vec2<f32>(LIBRARY_CELL_SIZE * 0.5),
            LIBRARY_CELL_SIZE * LIBRARY_CELL_RADIUS,
        ));
        var factor = LIBRARY_CELL_ALPHA;
        if (cell.x + cell.y == 0.0) {
            factor = 1.0;
        }
        return mix(color, TILE_HIGHLIGHT, mask * factor);
    }
    let ys = SLIDER_Y;
    let knobs = SLIDER_X;
    var result = color;
    for (var i: i32 = 0; i < 3; i = i + 1) {
        let line = length(p - vec2<f32>(
            clamp(p.x, SLIDER_RAIL_CENTER_INSET, 1.0 - SLIDER_RAIL_CENTER_INSET),
            ys[i],
        )) - SLIDER_RAIL_RADIUS;
        let dot_d = length(p - vec2<f32>(knobs[i], ys[i])) - SLIDER_KNOB_RADIUS;
        result = mix(result, TILE_HIGHLIGHT, SLIDER_RAIL_ALPHA * coverage(line));
        result = mix(result, TILE_HIGHLIGHT, SLIDER_KNOB_ALPHA * coverage(dot_d));
    }
    return result;
}

@fragment
fn fs(input: VertexOut) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let lift = uni.motion.x;
    let lean = uni.motion.y;
    let pos = uv * uni.size;
    let diagonal = dot(pos, uni.size) / dot(uni.size, uni.size);
    var base: vec4<f32>;
    if (uni.has_back != 0u) {
        let at = (uv - vec2<f32>(0.5)) / (1.0 + TILE_BACKGROUND_ZOOM * lift) + vec2<f32>(0.5);
        base = textureSampleLevel(back_image, back_sampler, at, 0.0);
    } else {
        var start: vec3<f32>;
        var end: vec3<f32>;
        if (uni.kind == 0) {
            start = LIBRARY_START;
            end = LIBRARY_END;
        } else if (uni.kind == 1) {
            start = SETTINGS_START;
            end = SETTINGS_END;
        } else {
            start = FALLBACK_START;
            end = FALLBACK_END;
        }
        base = vec4<f32>(mix(start, end, diagonal), 1.0);
    }
    if (uni.kind != 2) {
        let glow = (1.0 - clamp(
            length(pos - uni.size * 0.5) / (min(uni.size.x, uni.size.y) * 0.5),
            0.0,
            1.0,
        )) * (GLOW_ALPHA + GLOW_LIFT * lift);
        let glow_color = select(TILE_HIGHLIGHT, TILE_ACCENT, uni.kind == 0);
        base = vec4<f32>(mix(base.rgb, glow_color, glow), base.a);
        let glyph_pos = pos - uni.size * 0.5
            + vec2<f32>(0.0, TILE_GLYPH_SHIFT_DP * uni.density * lift);
        let glyph_scale = uni.size.x * GLYPH_SIZE_RATIO * (1.0 + TILE_GLYPH_ZOOM * lift);
        base = vec4<f32>(glyph(base.rgb, glyph_pos / glyph_scale + vec2<f32>(0.5)), base.a);
    } else if (uni.has_fore != 0u) {
        var center = uni.fore_at.xy + uni.fore_at.zw * 0.5;
        var span = uni.fore_at.zw;
        if (uni.has_back != 0u) {
            center += vec2<f32>(lean / TILE_LEAN_REFERENCE * TILE_LOGO_LEAN, -TILE_LOGO_SHIFT * lift);
            span *= 1.0 + TILE_LOGO_ZOOM * lift;
        }
        let p = (uv - center) / span + vec2<f32>(0.5);
        if (all(p >= vec2<f32>(0.0)) && all(p <= vec2<f32>(1.0))) {
            let logo = textureSampleLevel(fore_image, fore_sampler, p, 0.0);
            base = logo + base * (1.0 - logo.a);
        }
    }
    let top_light = clamp(1.0 - uv.y / TOP_LIGHT_STOP, 0.0, 1.0);
    base = vec4<f32>(mix(base.rgb, TILE_HIGHLIGHT, TOP_LIGHT_ALPHA * top_light), base.a);
    let shade = 1.0 - SHADE_ALPHA
        * clamp((uv.y - TOP_LIGHT_STOP) / (1.0 - TOP_LIGHT_STOP), 0.0, 1.0);
    base = vec4<f32>(base.rgb * shade, base.a);
    let glint = uni.size * vec2<f32>(
        GLINT_ORIGIN_X + lean / TILE_LEAN_REFERENCE * GLINT_LEAN,
        GLINT_ORIGIN_Y,
    );
    let glint_alpha = GLINT_ALPHA * lift
        * clamp(1.0 - length(pos - glint) / (uni.size.x * GLINT_RADIUS), 0.0, 1.0);
    base = vec4<f32>(mix(base.rgb, TILE_HIGHLIGHT, glint_alpha), base.a);
    let sweep = max(0.0, sin(lift * 3.141593));
    let sweep_start = vec2<f32>(uni.size.x * (-SWEEP_SPAN + SWEEP_TRAVEL * lift), 0.0);
    let sweep_span = uni.size * vec2<f32>(SWEEP_SPAN, 1.0);
    let band = clamp(
        1.0 - abs(2.0 * dot(pos - sweep_start, sweep_span) / dot(sweep_span, sweep_span) - 1.0),
        0.0,
        1.0,
    );
    base = vec4<f32>(mix(base.rgb, TILE_HIGHLIGHT, SWEEP_ALPHA * sweep * band), base.a);
    return base;
}
