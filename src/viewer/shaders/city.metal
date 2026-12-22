#include <metal_stdlib>
using namespace metal;

constant float TILE_SIDE = 64.0;
// The same as in tile_atlas.rs.
constant uint PIXELS_PER_TEXEL = 4;
// The same as in city_mesh.rs.
constant float POSITION_UNITS_PER_BLOCK = 1024.0;
constant float UV_UNITS_PER_TILE = 8.0;

struct Vertex {
    short4 position_flags [[attribute(0)]];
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
    float3 position = float3(input.position_flags.xyz) / POSITION_UNITS_PER_BLOCK;
    position.xz += u.piece_origin;
    return {u.view_projection * float4(position, 1.0),
            float2(input.uv_tile.xy) / UV_UNITS_PER_TILE, float2(input.uv_tile.zw),
            float(input.position_flags.w & 1)};
}

// The colour of a pixel of a tile.
float4 tileColor(float2 tile, float2 pixel, float columns, texture2d<float> atlas,
                 texture2d<float> palettes) {
    uint2 position = uint2(tile * TILE_SIDE + pixel);
    float4 texel = atlas.read(uint2(position.x / PIXELS_PER_TEXEL, position.y));
    uint index = uint(texel[position.x % PIXELS_PER_TEXEL] * 255.0 + 0.5);
    return palettes.read(uint2(index, uint(tile.y * columns + tile.x)));
}

fragment float4 fragmentShader(Varyings input [[stage_in]],
                               bool clockwise [[front_facing]],
                               constant Uniforms& u [[buffer(0)]],
                               texture2d<float> atlas [[texture(0)]],
                               texture2d<float> palettes [[texture(1)]]) {
    float2 position = input.uv * TILE_SIDE;
    float2 across = dfdx(position);
    float2 down = dfdy(position);
    // Faces go counterclockwise, while Metal takes clockwise ones for the front.
    if (clockwise) {
        discard_fragment();
    }
    // Stay off the neighbouring tiles.
    position = clamp(position, 0.5, TILE_SIDE - 0.5);
    float4 color;
    if (max(length_squared(across), length_squared(down)) > 1.0) {
        // Smooth tiles that are drawn smaller than they are, or they flicker.
        float2 first = floor(position - 0.5);
        float2 second = min(first + 1.0, TILE_SIDE - 1.0);
        float2 part = position - 0.5 - first;
        float columns = u.atlas_tiles.x;
        float4 top = mix(tileColor(input.tile, first, columns, atlas, palettes),
                         tileColor(input.tile, float2(second.x, first.y), columns, atlas, palettes),
                         part.x);
        float4 bottom = mix(tileColor(input.tile, float2(first.x, second.y), columns, atlas, palettes),
                            tileColor(input.tile, second, columns, atlas, palettes), part.x);
        color = mix(top, bottom, part.y);
    } else {
        color = tileColor(input.tile, floor(position), u.atlas_tiles.x, atlas, palettes);
    }
    if (input.see_through > 0.5 && color.a < 0.5) {
        discard_fragment();
    }
    return float4(color.rgb, 1.0);
}
