precision highp float;
in vec2 uv;
uniform sampler2D wallpaper;
uniform sampler2D previousWallpaper;
uniform vec4 source;
uniform vec4 previousSource;
uniform float previousOpacity;
uniform vec2 sampleOffset;
out vec4 pixel;

vec3 sampleWallpaper(sampler2D image, vec4 region) {
    vec2 at = region.xy + uv * region.zw;
    vec3 center = texture(image, at).rgb;
    if (sampleOffset.x == 0.0) return center;

    vec2 delta = sampleOffset * region.zw;
    vec2 flipped = delta * vec2(1.0, -1.0);
    return (2.0 * center + texture(image, at + delta).rgb + texture(image, at - delta).rgb
        + texture(image, at + flipped).rgb + texture(image, at - flipped).rgb) / 6.0;
}

void main() {
    vec3 color = sampleWallpaper(wallpaper, source);
    if (previousOpacity > 0.0) {
        vec3 previous = sampleWallpaper(previousWallpaper, previousSource);
        color = mix(color, previous, previousOpacity);
    }
    float luma = dot(color, vec3(.213, .715, .072));
    vec3 saturated = mix(vec3(luma), color, GLASS_SATURATION);
    float contrastShift = (luma - .5) * (GLASS_CONTRAST - 1.);
    pixel = vec4(clamp(saturated + vec3(contrastShift), 0., 1.), 1.);
}
