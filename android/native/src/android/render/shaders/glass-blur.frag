precision highp float;
in vec2 uv;
uniform sampler2D content;
uniform vec2 axis;
uniform float centerWeight;
uniform vec2 taps[6]; // Linear sampler combines adjacent Gaussian weights.
out vec4 pixel;
void main() {
    pixel = texture(content, uv) * centerWeight;
    for (int i = 0; i < 6; ++i) {
        vec2 delta = axis * taps[i].x;
        pixel += (texture(content, uv + delta) + texture(content, uv - delta)) * taps[i].y;
    }
}
