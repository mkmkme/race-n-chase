#version 100
varying mediump vec2 uv;
uniform sampler2D quad_texture;

void main() {
    gl_FragColor = texture2D(quad_texture, uv);
}
