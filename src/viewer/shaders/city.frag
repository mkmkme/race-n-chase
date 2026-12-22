#version 100
precision highp float;
varying highp vec2 uv;
varying highp vec2 tile;
varying highp float see_through;
uniform vec2 atlas_tiles;
uniform sampler2D atlas;
uniform sampler2D palettes;

const float TILE_SIDE = 64.0;
// The same as in tile_atlas.rs.
const float PIXELS_PER_TEXEL = 4.0;
const float COLORS_PER_PALETTE = 256.0;

void main() {
    // Stay off the neighbouring tiles.
    vec2 inside = clamp(floor(uv * TILE_SIDE), 0.0, TILE_SIDE - 1.0);
    // It is the same all over the face, but may come out slightly off.
    vec2 whole_tile = floor(tile + 0.5);
    vec2 atlas_size = atlas_tiles * TILE_SIDE;
    vec2 pixel = whole_tile * TILE_SIDE + inside;
    float channel = mod(pixel.x, PIXELS_PER_TEXEL);
    // Look up the middle of the texel.
    vec2 texel_middle = vec2(pixel.x - channel + PIXELS_PER_TEXEL / 2.0, pixel.y + 0.5);
    vec4 texel = texture2D(atlas, texel_middle / atlas_size);
    float index = channel < 0.5 ? texel.r
        : channel < 1.5 ? texel.g
        : channel < 2.5 ? texel.b
        : texel.a;
    float palette = whole_tile.y * atlas_tiles.x + whole_tile.x;
    vec4 color = texture2D(palettes, vec2((index * 255.0 + 0.5) / COLORS_PER_PALETTE,
                                          (palette + 0.5) / (atlas_tiles.x * atlas_tiles.y)));
    if (see_through > 0.5 && color.a < 0.5) {
        discard;
    }
    gl_FragColor = vec4(color.rgb, 1.0);
}
