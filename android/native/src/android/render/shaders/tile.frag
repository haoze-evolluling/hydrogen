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
        vec2 c = vec2(.22) + cell * .56;
        float mask = coverage(rounded(p - c, vec2(.22), .44 * .28));
        return mix(color, vec3(1.), mask * (cell.x + cell.y == 0. ? 1. : .85));
    }
    const vec3 ys = vec3(.24, .5, .76), knobs = vec3(.66, .38, .58);
    for (int i = 0; i < 3; ++i) {
        float line = length(p - vec2(clamp(p.x, .1, .9), ys[i])) - .045;
        float dotD = length(p - vec2(knobs[i], ys[i])) - .13;
        color = mix(color, vec3(1.), .85 * coverage(line));
        color = mix(color, vec3(1.), .96 * coverage(dotD));
    }
    return color;
}

void main() {
    float lift = motion.x, lean = motion.y;
    vec2 pos = uv * size;
    float diagonal = dot(pos, size) / dot(size, size);
    vec4 base;
    if (hasBack) {
        base = texture(back, (uv - .5) / (1. + .025 * lift) + .5);
    } else {
        vec3 a = kind == 0 ? vec3(63,193,208) : kind == 1 ? vec3(167,155,255) : vec3(46,143,168);
        vec3 b = kind == 0 ? vec3(11,63,92) : kind == 1 ? vec3(75,63,184) : vec3(18,58,82);
        base = vec4(mix(a, b, diagonal) / 255., 1.);
    }
    if (kind != 2) {
        float glow = (1. - clamp(length(pos - size*.5) / (min(size.x,size.y)*.5), 0., 1.)) * (.16+.10*lift);
        base.rgb = mix(base.rgb, kind == 0 ? vec3(107,233,210)/255. : vec3(1.), glow);
        vec2 glyphPos = pos - size*.5 + vec2(0.,1.5*density*lift);
        base.rgb = glyph(base.rgb, glyphPos / (size.x*.30*(1.+.10*lift)) + .5);
    } else if (hasFore) {
        vec2 center = foreAt.xy + foreAt.zw*.5;
        vec2 span = foreAt.zw;
        if (hasBack) {
            center += vec2(lean / 7. * .035, -.012*lift);
            span *= 1.+.05*lift;
        }
        vec2 p = (uv - center) / span + .5;
        if (all(greaterThanEqual(p,vec2(0.))) && all(lessThanEqual(p,vec2(1.)))) {
            vec4 logo = texture(fore, p);
            base = logo + base * (1. - logo.a);
        }
    }
    base.rgb = mix(base.rgb, vec3(1.), .07 * clamp(1. - uv.y/.30, 0., 1.));
    base.rgb *= 1. - .16 * clamp((uv.y-.30)/.70, 0., 1.);
    vec2 glint = size * vec2(.3 + lean / 7. * .25, -.25);
    base.rgb = mix(base.rgb, vec3(1.), .28 * lift * clamp(1. - length(pos-glint)/(size.x*.75), 0., 1.));
    float sweep = max(0., sin(lift*3.141593));
    vec2 start = vec2(size.x * (-.85 + 1.75*lift), 0.), span = size * vec2(.85, 1.);
    float band = clamp(1. - abs(2.*dot(pos-start,span)/dot(span,span)-1.), 0., 1.);
    base.rgb = mix(base.rgb, vec3(1.), .20*sweep*band);
    pixel = base;
}
