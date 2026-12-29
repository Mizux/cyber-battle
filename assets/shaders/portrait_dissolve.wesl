import bevy_sprite_render::mesh2d::{
    vertex_output::VertexOutput,
    view_bindings::view,
};

@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;
@if(OKLAB_OUTPUT)
import bevy_render::color_operations::linear_rgb_to_oklab;

struct PortraitDissolveUniform {
    // x: dissolve progress (0.0 -> 1.0)
    // y: glowing edge width (e.g. 0.072)
    // z: fatal impact flash intensity (0.0 -> 1.0)
    // w: master opacity (0.0 -> 1.0)
    params: vec4<f32>,
    // x: texture aspect ratio (width / height) for isotropic noise
    // y: per-kill random seed
    // z: organic FBM noise frequency scale
    // w: bottom-to-top directional sweep weight
    noise_params: vec4<f32>,
    // Outer glowing ember/ash edge color (linear RGBA)
    edge_color_outer: vec4<f32>,
    // Inner white-hot glowing core color right on the dissolving rim (linear RGBA)
    edge_color_inner: vec4<f32>,
    // Brief fatal impact flash tint (linear RGBA)
    flash_color: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> material: PortraitDissolveUniform;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var portrait_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var portrait_sampler: sampler;

// Artifact-free 2D hash (Dave Hoskins) that behaves consistently across Metal, Vulkan, WebGPU, and WebGL2.
fn hash21(p_in: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p_in.x, p_in.y, p_in.x) * 0.1031);
    p3 = p3 + vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - vec2<f32>(15.0)) + vec2<f32>(10.0));

    let a = hash21(i + vec2<f32>(0.0, 0.0));
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));

    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var sum = 0.0;
    var amp = 0.52;
    for (var i = 0; i < 4; i = i + 1) {
        sum = sum + amp * value_noise(p);
        p = p * 2.08 + vec2<f32>(17.3, 9.2);
        amp = amp * 0.5;
    }
    return clamp(sum / 0.975, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let progress = clamp(material.params.x, 0.0, 1.0);
    let edge_width = max(material.params.y, 0.001);
    let flash = clamp(material.params.z, 0.0, 1.0);
    let master_alpha = clamp(material.params.w, 0.0, 1.0);

    let aspect = max(material.noise_params.x, 0.25);
    let seed = material.noise_params.y;
    let noise_scale = material.noise_params.z;
    let sweep_weight = clamp(material.noise_params.w, 0.0, 0.85);

    // Aspect-corrected coordinates with subtle vertical updraft elongation for wispy rising ash.
    let uv_aspect = vec2<f32>(in.uv.x * aspect, in.uv.y);
    let seed_offset = vec2<f32>(seed * 13.7, seed * 7.3);

    // Light domain warp gives silky Terra Battle ether-wisp dissolution tendrils.
    let warp_x = value_noise(uv_aspect * 4.5 + seed_offset) - 0.5;
    let warp_y = value_noise(uv_aspect * 4.5 + seed_offset + vec2<f32>(23.1, 11.7)) - 0.5;
    let warped_uv = vec2<f32>(uv_aspect.x * 1.15, uv_aspect.y * 0.82)
        + vec2<f32>(warp_x, warp_y) * 0.14;

    // Layer 1: smooth multi-octave billowing dissolution fronts (dominant).
    let organic = fbm(warped_uv * noise_scale + seed_offset);

    // Layer 2: fine crystalline ash/sand sparkle along the receding contour (delicate, non-blocky).
    let fine_dust = value_noise(uv_aspect * 56.0 + seed_offset * 2.3);
    let micro_spark = hash21(floor(uv_aspect * 165.0) + seed_offset * 3.1);

    let noise_pattern = organic * 0.82 + fine_dust * 0.14 + micro_spark * 0.04;

    // Directional bottom-to-top & outer-edge-inward sweep so extremities crumble first
    // and the character's upper silhouette / face lingers a beat before evaporating upward.
    let bottom_to_top = 1.0 - in.uv.y; // UV y=1 is bottom, y=0 is top on Bevy Rectangle
    let edge_to_center = 1.0 - abs(in.uv.x - 0.5) * 2.0;
    let sweep = bottom_to_top * 0.80 + edge_to_center * 0.20;

    let mask = clamp(noise_pattern * (1.0 - sweep_weight) + sweep * sweep_weight, 0.0, 1.0);

    // Remap progress so progress=0 leaves 100% intact with no edge glow,
    // and progress=1 dissolves 100% cleanly with zero stray pixels.
    let threshold = progress * (1.0 + edge_width * 2.4) - edge_width * 1.2;
    let diff = mask - threshold;

    // Smoothly ramp edge/char/lift intensity in as dissolve starts so there is zero pop at t=0.
    let active_dissolve = smoothstep(0.0, 0.06, progress);

    // Subtle upward vapor lift right along the burning frontier (computed before uniform textureSample).
    let near_front = 1.0 - smoothstep(0.0, edge_width * 1.8, max(diff, 0.0));
    let lift_strength = near_front * active_dissolve;
    let sample_uv = clamp(
        in.uv + vec2<f32>((fine_dust - 0.5) * 0.012 * lift_strength, 0.026 * lift_strength),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );

    // Always sample in uniform control flow before discarding.
    let tex = textureSample(portrait_texture, portrait_sampler, sample_uv);

    if (tex.a < 0.015 || master_alpha <= 0.001 || diff < 0.0) {
        discard;
    }

    var rgb = tex.rgb;

    // Gradually drain color saturation as the fallen character turns to ash.
    let luma = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    rgb = mix(rgb, vec3<f32>(luma), progress * 0.48);

    // Charred darkening band immediately ahead of the luminous burn front for crisp contrast.
    let char_band = (1.0 - smoothstep(edge_width * 0.75, edge_width * 2.2, diff)) * active_dissolve;
    rgb = mix(rgb, rgb * 0.24, char_band * 0.80);

    // Sleek incandescent dissolve ribbon (rich ember outer -> scorching white-gold core + fine glitter).
    let edge_t = (1.0 - clamp(diff / edge_width, 0.0, 1.0)) * active_dissolve;
    if (edge_t > 0.0) {
        let sparkle = 0.86 + 0.34 * micro_spark;
        let core_t = smoothstep(0.45, 0.90, edge_t);
        let glow_rgb = mix(material.edge_color_outer.rgb, material.edge_color_inner.rgb, core_t)
            * (1.38 * sparkle);
        let glow_mix = smoothstep(0.0, 0.48, edge_t);
        rgb = mix(rgb, glow_rgb, glow_mix);
    }

    // Brief fatal-hit flash on initial pop-in.
    if (flash > 0.001) {
        rgb = mix(rgb, material.flash_color.rgb, flash * 0.82);
    }

    // Smooth anti-aliased tip alpha on the outermost sliver of the dissolve contour.
    let tip_alpha = smoothstep(0.0, edge_width * 0.18, diff);
    var out_color = vec4<f32>(rgb, tex.a * master_alpha * tip_alpha);

@if(TONEMAP_IN_SHADER)
    out_color = tonemapping::tone_mapping(out_color, view.color_grading);
@if(SRGB_OUTPUT)
    out_color = vec4<f32>(linear_to_srgb(out_color.rgb), out_color.a);
@if(OKLAB_OUTPUT)
    out_color = vec4<f32>(linear_rgb_to_oklab(out_color.rgb), out_color.a);

    return out_color;
}
