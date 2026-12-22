#include <metal_stdlib>
using namespace metal;

// The same as in sprite_atlas.rs.
constant uint PIXELS_PER_TEXEL = 4;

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

// The colour of a pixel of the atlas, or nothing if it is transparent.
float4 pixelColor(float2 position, uint palette, texture2d<float> atlas,
                  texture2d<float> palettes) {
    uint2 pixel = uint2(position);
    float4 texel = atlas.read(uint2(pixel.x / PIXELS_PER_TEXEL, pixel.y));
    uint index = uint(texel[pixel.x % PIXELS_PER_TEXEL] * 255.0 + 0.5);
    return index == 0 ? float4(0.0) : float4(palettes.read(uint2(index, palette)).rgb, 1.0);
}

fragment float4 fragmentShader(Varyings input [[stage_in]],
                               bool clockwise [[front_facing]],
                               constant Uniforms& u [[buffer(0)]],
                               texture2d<float> atlas [[texture(0)]],
                               texture2d<float> palettes [[texture(1)]]) {
    float2 atlas_size = float2(atlas.get_width() * PIXELS_PER_TEXEL, atlas.get_height());
    float2 position = input.uv * atlas_size;
    float2 across = dfdx(position);
    float2 down = dfdy(position);
    // Sprites go counterclockwise, while Metal takes clockwise ones for the front.
    if (clockwise) {
        discard_fragment();
    }
    uint palette = uint(u.palette_row * float(palettes.get_height()));
    float4 color;
    if (max(length_squared(across), length_squared(down)) > 1.0) {
        // Smooth sprites that are drawn smaller than they are, or they flicker.
        position = max(position - 0.5, 0.0);
        float2 first = floor(position);
        float2 second = min(first + 1.0, atlas_size - 1.0);
        float2 part = position - first;
        float4 top = mix(pixelColor(first, palette, atlas, palettes),
                         pixelColor(float2(second.x, first.y), palette, atlas, palettes), part.x);
        float4 bottom = mix(pixelColor(float2(first.x, second.y), palette, atlas, palettes),
                            pixelColor(second, palette, atlas, palettes), part.x);
        color = mix(top, bottom, part.y);
    } else {
        color = pixelColor(position, palette, atlas, palettes);
    }
    if (color.a < 0.5) {
        discard_fragment();
    }
    // Transparent pixels have no colour to mix in.
    return float4(color.rgb / color.a, 1.0);
}
