#include <metal_stdlib>
using namespace metal;

struct Vertex {
    float2 position [[attribute(0)]];
};

struct Uniforms {
    float4 rect;
    float4 color;
};

struct Varyings {
    float4 position [[position]];
};

vertex Varyings vertexShader(Vertex input [[stage_in]], constant Uniforms& u [[buffer(0)]]) {
    return {float4(u.rect.xy + input.position * u.rect.zw, 0.0, 1.0)};
}

fragment float4 fragmentShader(constant Uniforms& u [[buffer(0)]]) {
    return u.color;
}
