#include <metal_stdlib>
using namespace metal;

constant float HALF_PIXEL = 0.5 / 64.0;
// The same as in city_mesh.rs.
constant float POSITION_UNITS_PER_BLOCK = 1024.0;
constant float UV_UNITS_PER_TILE = 8.0;

struct Vertex {
    short4 position_see_through [[attribute(0)]];
    uchar4 uv_tile [[attribute(1)]];
};

struct Uniforms {
    float4x4 view_projection;
    float2 atlas_tiles;
    float2 piece_origin;
};

struct Varyings {
    float4 position [[position]];
    float2 uv;
    float2 tile [[flat]];
    float see_through [[flat]];
};

vertex Varyings vertexShader(Vertex input [[stage_in]], constant Uniforms& u [[buffer(0)]]) {
    float3 position = float3(input.position_see_through.xyz) / POSITION_UNITS_PER_BLOCK;
    position.xz += u.piece_origin;
    return {u.view_projection * float4(position, 1.0),
            float2(input.uv_tile.xy) / UV_UNITS_PER_TILE, float2(input.uv_tile.zw),
            float(input.position_see_through.w)};
}

fragment float4 fragmentShader(Varyings input [[stage_in]],
                               bool clockwise [[front_facing]],
                               constant Uniforms& u [[buffer(0)]],
                               texture2d<float> atlas [[texture(0)]],
                               sampler atlas_sampler [[sampler(0)]]) {
    // Faces go counterclockwise, while Metal takes clockwise ones for the front.
    if (clockwise) {
        discard_fragment();
    }
    // Stay off the neighbouring tiles.
    float2 inside = clamp(input.uv, HALF_PIXEL, 1.0 - HALF_PIXEL);
    float4 color = atlas.sample(atlas_sampler, (input.tile + inside) / u.atlas_tiles);
    if (input.see_through > 0.5 && color.a < 0.5) {
        discard_fragment();
    }
    return float4(color.rgb, 1.0);
}
