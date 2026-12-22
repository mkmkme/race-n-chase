#version 100
#extension GL_OES_standard_derivatives : enable
precision highp float;
varying highp vec2 corner;
varying highp vec3 color;

void main() {
    vec2 pixels_to_edge = min(corner, 1.0 - corner) / fwidth(corner);
    if (min(pixels_to_edge.x, pixels_to_edge.y) > 1.0) {
        discard;
    }
    gl_FragColor = vec4(color, 1.0);
}
