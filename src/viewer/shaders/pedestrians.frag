#version 100
precision highp float;
varying highp vec2 uv;
uniform float palette_row;
uniform sampler2D atlas;
uniform sampler2D palettes;

void main() {
    vec4 pixel = texture2D(atlas, uv);
    if (pixel.a < 0.5) {
        discard;
    }
    float column = (pixel.r * 255.0 + 0.5) / 256.0;
    gl_FragColor = vec4(texture2D(palettes, vec2(column, palette_row)).rgb, 1.0);
}
