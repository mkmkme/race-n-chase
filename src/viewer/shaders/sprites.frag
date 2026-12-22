#version 100
precision highp float;
varying highp vec2 uv;
uniform float palette_row;
uniform sampler2D atlas;
uniform sampler2D palettes;

// The same as in sprite_atlas.rs.
const float ATLAS_WIDTH = 1024.0;
const float PIXELS_PER_TEXEL = 4.0;

void main() {
    float column = floor(uv.x * ATLAS_WIDTH);
    float channel = mod(column, PIXELS_PER_TEXEL);
    // Look up the middle of the texel.
    float texel_middle = column - channel + PIXELS_PER_TEXEL / 2.0;
    vec4 texel = texture2D(atlas, vec2(texel_middle / ATLAS_WIDTH, uv.y));
    float index = channel < 0.5 ? texel.r
        : channel < 1.5 ? texel.g
        : channel < 2.5 ? texel.b
        : texel.a;
    if (index == 0.0) {
        discard;
    }
    gl_FragColor = vec4(texture2D(palettes, vec2((index * 255.0 + 0.5) / 256.0, palette_row)).rgb, 1.0);
}
