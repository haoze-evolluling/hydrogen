precision highp float;
in vec2 texCoord;
in vec2 screenPosition;
in vec4 tint;
uniform sampler2D image;
uniform vec4 clipRect;
uniform float clipRadius;
out vec4 pixel;
void main() {
    float coverage = 1.0;
    if (clipRadius >= 0.0) {
        vec2 halfSize = clipRect.zw * 0.5;
        float radius = min(clipRadius, min(halfSize.x, halfSize.y));
        vec2 q = abs(screenPosition - clipRect.xy - halfSize) - (halfSize - radius);
        float distance = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
        coverage = clamp(0.5 - distance, 0.0, 1.0);
    }
    pixel = texture(image, texCoord) * tint * coverage;
}
