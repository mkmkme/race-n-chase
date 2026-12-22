#version 100
attribute vec4 in_position_flags;
uniform mat4 view_projection;
uniform vec2 piece_origin;
varying highp vec2 corner;
varying highp vec3 color;

// The same as in city_mesh.rs.
const float POSITION_UNITS_PER_BLOCK = 1024.0;

float bit(float flags, float value) {
    return mod(floor(flags / value), 2.0);
}

void main() {
    vec3 position = in_position_flags.xyz / POSITION_UNITS_PER_BLOCK;
    position.xz += piece_origin;
    gl_Position = view_projection * vec4(position, 1.0);
    float flags = in_position_flags.w;
    float number = mod(floor(flags / 2.0), 4.0);
    corner = vec2(number < 0.5 || number > 2.5 ? 1.0 : 0.0, number > 1.5 ? 1.0 : 0.0);
    color = vec3(bit(flags, 8.0), bit(flags, 16.0), bit(flags, 32.0));
}
