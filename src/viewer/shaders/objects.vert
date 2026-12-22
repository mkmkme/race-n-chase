#version 100
attribute vec3 in_position;
attribute vec2 in_uv;
uniform mat4 view_projection;
uniform vec4 atlas_area;
varying highp vec2 uv;

void main() {
    gl_Position = view_projection * vec4(in_position, 1.0);
    uv = atlas_area.xy + in_uv * atlas_area.zw;
}
