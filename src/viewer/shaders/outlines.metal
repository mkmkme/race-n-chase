#include <metal_stdlib>
using namespace metal;

struct Vertex {
    float3 position [[attribute(0)]];
    float2 uv [[attribute(1)]];
};

struct Uniforms {
    float4x4 view_projection;
    float4 color;
};

struct Varyings {
    float4 position [[position]];
    float2 uv;
};

vertex Varyings vertexShader(Vertex input [[stage_in]], constant Uniforms& u [[buffer(0)]]) {
    return {u.view_projection * float4(input.position, 1.0), input.uv};
}

fragment float4 fragmentShader(Varyings input [[stage_in]],
                               constant Uniforms& u [[buffer(0)]]) {
    float2 pixels_to_edge = min(input.uv, 1.0 - input.uv) / fwidth(input.uv);
    if (min(pixels_to_edge.x, pixels_to_edge.y) > 1.0) {
        discard_fragment();
    }
    return u.color;
}
