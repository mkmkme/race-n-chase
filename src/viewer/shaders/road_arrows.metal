#include <metal_stdlib>
using namespace metal;

constant float HEAD_LENGTH = 1.0 / 3.0;
constant float SHAFT_WIDTH = 0.25;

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
    // The arrow points to the top of the quad. From far away, its shaft would
    // be too thin to see.
    float shaft = max(SHAFT_WIDTH, fwidth(input.uv.x));
    float width = input.uv.y < HEAD_LENGTH ? input.uv.y / HEAD_LENGTH : shaft;
    if (abs(input.uv.x * 2.0 - 1.0) > width) {
        discard_fragment();
    }
    return u.color;
}
