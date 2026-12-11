precision highp float;
in vec2 uv;
uniform sampler2D wallpaper;
uniform sampler2D previousWallpaper;
uniform vec4 source;
uniform vec4 previousSource;
uniform float previousOpacity;
uniform vec2 sampleFootprint;
out vec4 pixel;

vec3 sampleWallpaper(sampler2D image, vec4 region) {
    vec2 at = region.xy + uv * region.zw;
    if (sampleFootprint.x == 0.0) return texture(image, at).rgb;

    // Approximate glass downsamples the slice without a Gaussian pass, so one
    // work texel stands for a reduction-wide pixel footprint. Average a 5x5
    // grid across that footprint; sparse taps let fine stripes alias through.
    vec2 halfFootprint = sampleFootprint * region.zw;
    vec3 total = vec3(0.0);
    for (int y = 0; y < 5; y++) {
        for (int x = 0; x < 5; x++) {
            vec2 tap = vec2(float(x), float(y)) * 0.5 - 1.0;
            total += texture(image, at + halfFootprint * tap).rgb;
        }
    }
    return total / 25.0;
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
