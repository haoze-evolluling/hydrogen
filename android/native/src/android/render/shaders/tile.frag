precision highp float;
in vec2 uv;
uniform int kind;
uniform vec2 size;
uniform vec2 motion; // lift, lean around Y in degrees
uniform float density;
uniform bool hasBack, hasFore;
uniform sampler2D back, fore;
uniform vec4 foreAt;
out vec4 pixel;

float rounded(vec2 p, vec2 halfSize, float r) {
    vec2 q = abs(p) - halfSize + r;
    return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r;
}
float coverage(float d) { return clamp(.5 - d / max(fwidth(d), .0001), 0., 1.); }
vec3 glyph(vec3 color, vec2 p) {
    if (kind == 0) {
        vec2 cell = step(vec2(.5), p);
        vec2 c = vec2(LIBRARY_CELL_SIZE * .5) + cell * LIBRARY_CELL_STRIDE;
        float mask = coverage(rounded(p - c, vec2(LIBRARY_CELL_SIZE * .5), LIBRARY_CELL_SIZE * LIBRARY_CELL_RADIUS));
        return mix(color, TILE_HIGHLIGHT, mask * (cell.x + cell.y == 0. ? 1. : LIBRARY_CELL_ALPHA));
    }
    const vec3 ys = SLIDER_Y, knobs = SLIDER_X;
    for (int i = 0; i < 3; ++i) {
        float line = length(p - vec2(clamp(p.x, SLIDER_RAIL_CENTER_INSET, 1. - SLIDER_RAIL_CENTER_INSET), ys[i])) - SLIDER_RAIL_RADIUS;
        float dotD = length(p - vec2(knobs[i], ys[i])) - SLIDER_KNOB_RADIUS;
        color = mix(color, TILE_HIGHLIGHT, SLIDER_RAIL_ALPHA * coverage(line));
        color = mix(color, TILE_HIGHLIGHT, SLIDER_KNOB_ALPHA * coverage(dotD));
    }
    return color;
}

void main() {
    float lift = motion.x, lean = motion.y;
    vec2 pos = uv * size;
    float diagonal = dot(pos, size) / dot(size, size);
    vec4 base;
    if (hasBack) {
        base = texture(back, (uv - .5) / (1. + TILE_BACKGROUND_ZOOM * lift) + .5);
    } else {
        vec3 a = kind == 0 ? LIBRARY_START : kind == 1 ? SETTINGS_START : FALLBACK_START;
        vec3 b = kind == 0 ? LIBRARY_END : kind == 1 ? SETTINGS_END : FALLBACK_END;
        base = vec4(mix(a, b, diagonal), 1.);
    }
    if (kind != 2) {
        float glow = (1. - clamp(length(pos - size*.5) / (min(size.x,size.y)*.5), 0., 1.)) * (GLOW_ALPHA + GLOW_LIFT * lift);
        base.rgb = mix(base.rgb, kind == 0 ? TILE_ACCENT : TILE_HIGHLIGHT, glow);
        vec2 glyphPos = pos - size*.5 + vec2(0.,TILE_GLYPH_SHIFT_DP * density * lift);
        base.rgb = glyph(base.rgb, glyphPos / (size.x * GLYPH_SIZE_RATIO * (1. + TILE_GLYPH_ZOOM * lift)) + .5);
    } else if (hasFore) {
        vec2 center = foreAt.xy + foreAt.zw*.5;
        vec2 span = foreAt.zw;
        if (hasBack) {
            center += vec2(lean / TILE_LEAN_REFERENCE * TILE_LOGO_LEAN, -TILE_LOGO_SHIFT * lift);
            span *= 1. + TILE_LOGO_ZOOM * lift;
        }
        vec2 p = (uv - center) / span + .5;
        if (all(greaterThanEqual(p,vec2(0.))) && all(lessThanEqual(p,vec2(1.)))) {
            vec4 logo = texture(fore, p);
            base = logo + base * (1. - logo.a);
        }
    }
    base.rgb = mix(base.rgb, TILE_HIGHLIGHT, TOP_LIGHT_ALPHA * clamp(1. - uv.y / TOP_LIGHT_STOP, 0., 1.));
    base.rgb *= 1. - SHADE_ALPHA * clamp((uv.y - TOP_LIGHT_STOP) / (1. - TOP_LIGHT_STOP), 0., 1.);
    vec2 glint = size * vec2(GLINT_ORIGIN_X + lean / TILE_LEAN_REFERENCE * GLINT_LEAN, GLINT_ORIGIN_Y);
    base.rgb = mix(base.rgb, TILE_HIGHLIGHT, GLINT_ALPHA * lift * clamp(1. - length(pos-glint) / (size.x * GLINT_RADIUS), 0., 1.));
    float sweep = max(0., sin(lift*3.141593));
    vec2 start = vec2(size.x * (-SWEEP_SPAN + SWEEP_TRAVEL * lift), 0.), span = size * vec2(SWEEP_SPAN, 1.);
    float band = clamp(1. - abs(2.*dot(pos-start,span)/dot(span,span)-1.), 0., 1.);
    base.rgb = mix(base.rgb, TILE_HIGHLIGHT, SWEEP_ALPHA * sweep * band);
    pixel = base;
}
