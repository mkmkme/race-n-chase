#version 100
precision highp float;
varying highp vec2 uv;
uniform vec2 size;
uniform float spread;
uniform sampler2D digit;

void main() {
    // Each pixel keeps its size in the middle of the room that it gets.
    vec2 from_middle = abs(fract(uv * size) - 0.5) * spread;
    vec4 color = texture2D(digit, uv);
    if (max(from_middle.x, from_middle.y) > 0.5 || color.a < 0.5) {
        discard;
    }
    gl_FragColor = color;
}
