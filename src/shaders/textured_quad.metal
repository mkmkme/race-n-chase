#include <metal_stdlib>
using namespace metal;

struct Vertex {
    float2 position [[attribute(0)]];
    float2 uv [[attribute(1)]];
};

struct Uniforms {
    float4 rect;
    float4 part;
};

struct Varyings {
    float4 position [[position]];
    float2 uv [[user(locn0)]];
};

vertex Varyings vertexShader(Vertex input [[stage_in]], constant Uniforms& u [[buffer(0)]]) {
    return {float4(u.rect.xy + input.position * u.rect.zw, 0.0, 1.0),
            u.part.xy + input.uv * u.part.zw};
}

fragment float4 fragmentShader(Varyings input [[stage_in]],
                               texture2d<float> quad_texture [[texture(0)]],
                               sampler quad_sampler [[sampler(0)]]) {
    return quad_texture.sample(quad_sampler, input.uv);
}
