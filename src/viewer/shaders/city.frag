#version 100
precision highp float;
varying highp vec2 uv;
varying highp vec2 tile;
uniform vec2 atlas_tiles;
uniform sampler2D atlas;

const float HALF_PIXEL = 0.5 / 64.0;

void main() {
    // Stay off the neighbouring tiles.
    vec2 inside = clamp(uv, HALF_PIXEL, 1.0 - HALF_PIXEL);
    gl_FragColor = vec4(texture2D(atlas, (tile + inside) / atlas_tiles).rgb, 1.0);
}
