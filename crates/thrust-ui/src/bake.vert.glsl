#version 330 core
out vec2 part;

void main() {
    part = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0;
    gl_Position = vec4(part * 2.0 - 1.0, 0.0, 1.0);
}
