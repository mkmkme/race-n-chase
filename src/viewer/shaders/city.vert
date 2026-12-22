#version 100
attribute vec4 in_position_see_through;
attribute vec4 in_uv_tile;
uniform mat4 view_projection;
uniform vec2 piece_origin;
varying highp vec2 uv;
varying highp vec2 tile;
varying highp float see_through;

// The same as in city_mesh.rs.
const float POSITION_UNITS_PER_BLOCK = 1024.0;
const float UV_UNITS_PER_TILE = 8.0;

void main() {
    vec3 position = in_position_see_through.xyz / POSITION_UNITS_PER_BLOCK;
    position.xz += piece_origin;
    gl_Position = view_projection * vec4(position, 1.0);
    uv = in_uv_tile.xy / UV_UNITS_PER_TILE;
    tile = in_uv_tile.zw;
    see_through = in_position_see_through.w;
}
