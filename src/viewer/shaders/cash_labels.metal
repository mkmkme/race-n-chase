#include <metal_stdlib>
using namespace metal;

struct Vertex {
    float3 position [[attribute(0)]];
    float2 uv [[attribute(1)]];
};

struct Uniforms {
    float4x4 view_projection;
    float2 size;
    float spread;
};

struct Varyings {
    float4 position [[position]];
    float2 uv;
};

vertex Varyings vertexShader(Vertex input [[stage_in]], constant Uniforms& u [[buffer(0)]]) {
    return {u.view_projection * float4(input.position, 1.0), input.uv};
}

fragment float4 fragmentShader(Varyings input [[stage_in]],
                               constant Uniforms& u [[buffer(0)]],
                               texture2d<float> digit [[texture(0)]],
                               sampler digit_sampler [[sampler(0)]]) {
    // Each pixel keeps its size in the middle of the room that it gets.
    float2 from_middle = abs(fract(input.uv * u.size) - 0.5) * u.spread;
    float4 color = digit.sample(digit_sampler, input.uv);
    if (max(from_middle.x, from_middle.y) > 0.5 || color.a < 0.5) {
        discard_fragment();
    }
    return color;
}
