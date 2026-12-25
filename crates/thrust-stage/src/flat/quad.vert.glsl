layout(location = 0) in vec4 axes;
layout(location = 1) in vec4 place;
layout(location = 2) in vec4 source;
layout(location = 3) in vec4 color;
uniform vec4 view;
out vec2 corner;
out vec2 at;
flat out vec4 ink;
flat out vec4 traits;
out vec2 spot;

void main() {
    corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    vec2 point = axes.xy * corner.x + axes.zw * corner.y + place.xy;
    at = mix(source.xy, source.zw, vec2(corner.x, -corner.y) * 0.5 + 0.5);
    ink = color;
    spot = point;
    traits = vec4(place.z, place.w, length(axes.xy), length(axes.zw));
    gl_Position = vec4((point - view.xy) / view.zw, 0.0, 1.0);
}
