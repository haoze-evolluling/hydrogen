precision highp float;
in vec2 uv;
uniform sampler2D content;
uniform vec2 size;
uniform float focusX;
uniform float focusY;
uniform float dim;
uniform vec2 lightState;
out vec4 pixel;

#ifdef LIQUID_LENS
// Port of LiquidGlassEffectApi33.kt, adapted from Kyant0/AndroidLiquidGlass
// (Apache 2.0) via ReSukiSU's Lens.kt. All lens distances are full-resolution pixels.
uniform float cornerRadius;
uniform float refractionHeight;
uniform float refractionAmount;
uniform bool lensEnabled;

float sdRoundedRect(vec2 p, vec2 halfSize, float radius) {
    vec2 q = abs(p) - (halfSize - vec2(radius));
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

vec2 gradSdRoundedRect(vec2 p, vec2 halfSize, float radius) {
    vec2 q = abs(p) - (halfSize - vec2(radius));
    if (q.x >= 0.0 || q.y >= 0.0) {
        vec2 outside = max(q, 0.0);
        if (dot(outside, outside) > 0.0) return sign(p) * normalize(outside);
    }
    float gx = step(q.y, q.x);
    return sign(p) * vec2(gx, 1.0 - gx);
}

float circleMap(float x) {
    return 1.0 - sqrt(max(0.0, 1.0 - x * x));
}

vec4 lens(vec2 coord) {
    vec2 halfSize = size * 0.5;
    vec2 p = coord - halfSize;
    float sd = sdRoundedRect(p, halfSize, cornerRadius);
    if (-sd >= refractionHeight) return texture(content, uv);

    float d = circleMap(1.0 - -sd / refractionHeight) * refractionAmount;
    float gradRadius = min(cornerRadius * LENS_CORNER_GRADIENT, min(halfSize.x, halfSize.y));
    vec2 normal = gradSdRoundedRect(p, halfSize, gradRadius);
    vec2 grad = normal / max(length(normal), 0.00001);
    vec2 refracted = coord + d * grad;
    float dispersion = LENS_DISPERSION * ((p.x * p.y) / (halfSize.x * halfSize.y));
    vec2 offset = d * grad * dispersion;
    vec4 red = texture(content, (refracted + offset) / size);
    vec4 green = texture(content, refracted / size);
    vec4 blue = texture(content, (refracted - offset) / size);
    return vec4(red.r, green.g, blue.b, green.a);
}
#endif

void main() {
    vec2 coord = uv * size;
#ifdef LIQUID_LENS
    vec3 color = lensEnabled ? lens(coord).rgb : texture(content, uv).rgb;
#else
    vec3 color = texture(content, uv).rgb;
#endif
    float press = lightState.y;
    float tint = mix(dim - TINT_GRADIENT, dim + TINT_GRADIENT, uv.y)
        - TINT_PRESS * press * max(1. - 2. * uv.y, 0.);
    color = mix(color, GLASS_TINT, tint);
    float sheen = uv.y < SHEEN_HEIGHT
        ? mix(SHEEN_TOP + SHEEN_PRESS * press, SHEEN_MIDDLE, uv.y / SHEEN_HEIGHT)
        : mix(SHEEN_MIDDLE, SHEEN_BOTTOM, (uv.y - SHEEN_HEIGHT) / (1. - SHEEN_HEIGHT));
    color = mix(color, GLASS_SHEEN, sheen);
    float r = length(coord - vec2(focusX, focusY)) / (size.y * LIGHT_RADIUS);
    float light = r < LIGHT_CORE
        ? mix(LIGHT_CENTER + LIGHT_PRESS * press, LIGHT_EDGE, r / LIGHT_CORE)
        : LIGHT_EDGE * clamp((1. - r) / (1. - LIGHT_CORE), 0., 1.);
    color = mix(color, GLASS_LIGHT, light * lightState.x);
    float shade = (SHADE_ALPHA + SHADE_PRESS * press) * clamp((uv.y - SHADE_START) / (1. - SHADE_START), 0., 1.);
    pixel = vec4(color * (1. - shade), 1.);
}
