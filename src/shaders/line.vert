#version 100
attribute vec2 in_position;
uniform vec4 rect;

void main() {
    gl_Position = vec4(rect.xy + in_position * rect.zw, 0.0, 1.0);
}
