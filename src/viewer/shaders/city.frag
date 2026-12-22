#version 100
precision highp float;
varying highp vec2 uv;
varying highp vec2 tile;
varying highp float see_through;
uniform vec2 atlas_tiles;
uniform sampler2D atlas;

const float HALF_PIXEL = 0.5 / 64.0;

void main() {
    // Stay off the neighbouring tiles.
    vec2 inside = clamp(uv, HALF_PIXEL, 1.0 - HALF_PIXEL);
    vec4 color = texture2D(atlas, (tile + inside) / atlas_tiles);
    if (see_through > 0.5 && color.a < 0.5) {
        discard;
    }
    gl_FragColor = vec4(color.rgb, 1.0);
}
