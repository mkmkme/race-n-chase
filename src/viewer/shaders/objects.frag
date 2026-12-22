#version 100
precision highp float;
varying highp vec2 uv;
uniform sampler2D atlas;

void main() {
    vec4 color = texture2D(atlas, uv);
    if (color.a < 0.5) {
        discard;
    }
    gl_FragColor = vec4(color.rgb, 1.0);
}
