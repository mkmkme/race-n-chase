#include <metal_stdlib>
using namespace metal;

struct Vertex {
    float3 position [[attribute(0)]];
    float2 uv [[attribute(1)]];
};

struct Uniforms {
    float4x4 view_projection;
    float4 atlas_area;
};

struct Varyings {
    float4 position [[position]];
    float2 uv;
};

vertex Varyings vertexShader(Vertex input [[stage_in]], constant Uniforms& u [[buffer(0)]]) {
    float2 uv = u.atlas_area.xy + input.uv * u.atlas_area.zw;
    return {u.view_projection * float4(input.position, 1.0), uv};
}

fragment float4 fragmentShader(Varyings input [[stage_in]],
                               bool clockwise [[front_facing]],
                               texture2d<float> atlas [[texture(0)]],
                               sampler atlas_sampler [[sampler(0)]]) {
    // Sprites go counterclockwise, while Metal takes clockwise ones for the front.
    if (clockwise) {
        discard_fragment();
    }
    float4 color = atlas.sample(atlas_sampler, input.uv);
    if (color.a < 0.5) {
        discard_fragment();
    }
    return float4(color.rgb, 1.0);
}
