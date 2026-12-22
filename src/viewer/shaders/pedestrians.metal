#include <metal_stdlib>
using namespace metal;

struct Vertex {
    float3 position [[attribute(0)]];
    float2 uv [[attribute(1)]];
};

struct Uniforms {
    float4x4 view_projection;
    float4 atlas_area;
    float palette_row;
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
                               constant Uniforms& u [[buffer(0)]],
                               texture2d<float> atlas [[texture(0)]],
                               sampler atlas_sampler [[sampler(0)]],
                               texture2d<float> palettes [[texture(1)]],
                               sampler palettes_sampler [[sampler(1)]]) {
    // Sprites go counterclockwise, while Metal takes clockwise ones for the front.
    if (clockwise) {
        discard_fragment();
    }
    float4 pixel = atlas.sample(atlas_sampler, input.uv);
    if (pixel.a < 0.5) {
        discard_fragment();
    }
    float column = (pixel.r * 255.0 + 0.5) / 256.0;
    return float4(palettes.sample(palettes_sampler, float2(column, u.palette_row)).rgb, 1.0);
}
