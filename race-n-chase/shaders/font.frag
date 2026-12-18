#version 100
varying mediump vec2 uv;
uniform sampler2D glyph;

void main() {
    gl_FragColor = texture2D(glyph, uv);
}
