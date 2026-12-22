#version 100
#extension GL_OES_standard_derivatives : enable
precision highp float;
varying highp vec2 uv;
uniform vec4 color;

void main() {
    vec2 pixels_to_edge = min(uv, 1.0 - uv) / fwidth(uv);
    if (min(pixels_to_edge.x, pixels_to_edge.y) > 1.0) {
        discard;
    }
    gl_FragColor = color;
}
