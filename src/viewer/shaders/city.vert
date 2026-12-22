#version 100
attribute vec3 in_position;
attribute vec2 in_uv;
attribute vec2 in_tile;
uniform mat4 view_projection;
varying highp vec2 uv;
varying highp vec2 tile;

void main() {
    gl_Position = view_projection * vec4(in_position, 1.0);
    uv = in_uv;
    tile = in_tile;
}
