#version 100
attribute vec2 in_position;
attribute vec2 in_uv;
uniform vec4 rect;
uniform vec4 part;
varying mediump vec2 uv;

void main() {
    gl_Position = vec4(rect.xy + in_position * rect.zw, 0.0, 1.0);
    uv = part.xy + in_uv * part.zw;
}
