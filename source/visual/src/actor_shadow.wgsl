// The characters' shadows (actor_shadow.rs): silhouettes into the atlas,
// then the map triangles under them with the atlas laid straight down.

struct SilhouetteIn {
    @location(0) clip: vec2<f32>,
    @location(1) value: f32,
}

struct SilhouetteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) value: f32,
}

@vertex
fn silhouette_vertex(in: SilhouetteIn) -> SilhouetteOut {
    var out: SilhouetteOut;
    out.clip = vec4<f32>(in.clip, 0.0, 1.0);
    out.value = in.value;
    return out;
}

// Black at the shadow's alpha: the atlas keeps the alpha alone.
@fragment
fn silhouette_fragment(in: SilhouetteOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.value, 0.0, 0.0, 1.0);
}

struct ReceiveIn {
    @location(0) clip: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) rect: vec4<f32>,
}

struct ReceiveOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4<f32>,
}

@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;

@vertex
fn receive_vertex(in: ReceiveIn) -> ReceiveOut {
    var out: ReceiveOut;
    out.clip = in.clip;
    out.uv = in.uv;
    out.rect = in.rect;
    return out;
}

// Past the box the exe's clamped texture gives its cleared border. The
// four copies FUN_1401a1ee0 lays over the silhouette, as taps: in place,
// half a texel up, and a quarter down with 3/16 to either side.
@fragment
fn receive_fragment(in: ReceiveOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(atlas));
    let a = textureSample(atlas, bilinear, in.uv).r
        + textureSample(atlas, bilinear, in.uv + vec2<f32>(0.0, -0.5) * texel).r
        + textureSample(atlas, bilinear, in.uv + vec2<f32>(-0.1875, 0.25) * texel).r
        + textureSample(atlas, bilinear, in.uv + vec2<f32>(0.1875, 0.25) * texel).r;
    if any(in.uv < in.rect.xy) || any(in.uv > in.rect.zw) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, a * 0.25);
}
