layout(location=0) in vec2 position;
layout(location=1) in vec2 uv;
layout(location=2) in vec4 color;
uniform vec2 viewport;
uniform vec4 crop;
uniform float shiftY;
uniform float opacity;
out vec2 texCoord;
out vec2 screenPosition;
out vec4 tint;
void main() {
    screenPosition = position + vec2(0., shiftY);
    gl_Position = vec4(screenPosition / viewport * vec2(2., -2.) + vec2(-1., 1.), 0., 1.);
    texCoord = crop.xy + uv * crop.zw;
    tint = vec4(color.rgb * color.a, color.a) * opacity;
}
