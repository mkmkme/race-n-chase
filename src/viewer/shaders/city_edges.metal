#include <metal_stdlib>
using namespace metal;

// The same as in city_mesh.rs.
constant float POSITION_UNITS_PER_BLOCK = 1024.0;

struct Vertex {
    short4 position_flags [[attribute(0)]];
};

struct Uniforms {
    float4x4 view_projection;
    float2 piece_origin;
};

struct Varyings {
    float4 position [[position]];
    float2 corner;
    float3 color [[flat]];
};

vertex Varyings vertexShader(Vertex input [[stage_in]], constant Uniforms& u [[buffer(0)]]) {
    float3 position = float3(input.position_flags.xyz) / POSITION_UNITS_PER_BLOCK;
    position.xz += u.piece_origin;
    int flags = input.position_flags.w;
    int corner = (flags >> 1) & 3;
    return {u.view_projection * float4(position, 1.0),
            float2(corner == 0 || corner == 3, corner >= 2),
            float3((flags >> 3) & 1, (flags >> 4) & 1, (flags >> 5) & 1)};
}

fragment float4 fragmentShader(Varyings input [[stage_in]]) {
    float2 pixels_to_edge = min(input.corner, 1.0 - input.corner) / fwidth(input.corner);
    if (min(pixels_to_edge.x, pixels_to_edge.y) > 1.0) {
        discard_fragment();
    }
    return float4(input.color, 1.0);
}
