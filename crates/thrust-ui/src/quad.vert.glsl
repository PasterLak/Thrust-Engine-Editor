#version 330 core
layout(location = 0) in vec4 rect;
layout(location = 1) in vec4 extra;
layout(location = 2) in vec4 shape;
layout(location = 3) in vec4 clip;
layout(location = 4) in vec4 color;
uniform vec2 screen;
out vec2 at;
out vec2 part;
flat out vec4 v_rect;
flat out vec4 v_extra;
flat out vec4 v_shape;
flat out vec4 v_clip;
flat out vec4 v_color;

void main() {
    part = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    at = mix(rect.xy, rect.zw, part);
    v_rect = rect;
    v_extra = extra;
    v_shape = shape;
    v_clip = clip;
    v_color = color;
    gl_Position = vec4(at.x / screen.x * 2.0 - 1.0, 1.0 - at.y / screen.y * 2.0, 0.0, 1.0);
}
