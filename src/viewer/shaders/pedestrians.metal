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
                               texture2d<float> palettes [[texture(1)]]) {
    // Sprites go counterclockwise, while Metal takes clockwise ones for the front.
    if (clockwise) {
        discard_fragment();
    }
    // Miniquad's samplers smooth textures that are drawn smaller than they are, but
    // the average of two colour indices is an unrelated colour.
    float2 atlas_size = float2(atlas.get_width(), atlas.get_height());
    float4 pixel = atlas.read(uint2(input.uv * atlas_size));
    if (pixel.a < 0.5) {
        discard_fragment();
    }
    uint index = uint(pixel.r * 255.0 + 0.5);
    uint row = uint(u.palette_row * float(palettes.get_height()));
    return float4(palettes.read(uint2(index, row)).rgb, 1.0);
}
