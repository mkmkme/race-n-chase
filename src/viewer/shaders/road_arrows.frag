#version 100
#extension GL_OES_standard_derivatives : enable
precision highp float;
varying highp vec2 uv;
uniform vec4 color;

const float HEAD_LENGTH = 1.0 / 3.0;
const float SHAFT_WIDTH = 0.25;

void main() {
    // The arrow points to the top of the quad. From far away, its shaft would
    // be too thin to see.
    float shaft = max(SHAFT_WIDTH, fwidth(uv.x));
    float width = uv.y < HEAD_LENGTH ? uv.y / HEAD_LENGTH : shaft;
    if (abs(uv.x * 2.0 - 1.0) > width) {
        discard;
    }
    gl_FragColor = color;
}
