// Sol avec texture de détail : le matériau standard (image satellite ou
// aérienne) est modulé, près de la caméra, par un grain répété à l'échelle du
// mètre, lu en coordonnées monde à deux échelles (pas de motif visible).

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
    mesh_view_bindings::view,
}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#endif

@group(2) @binding(100) var detail_tex: texture_2d<f32>;
@group(2) @binding(101) var detail_samp: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let wp = in.world_position.xyz;
    let fin = textureSample(detail_tex, detail_samp, wp.xz / 1.7).r;
    let moyen = textureSample(detail_tex, detail_samp, wp.xz / 9.3 + vec2(0.37, 0.71)).g;
    let dist = length(wp - view.world_position);
    // Fort près de l'avion, nul au-delà de ~500 m (l'image suffit vue de haut).
    let force = 1.0 - smoothstep(40.0, 500.0, dist);
    let m = mix(1.0, (fin * 0.55 + moyen * 0.45) * 2.0, 0.55 * force);
    let c = pbr_input.material.base_color;
    pbr_input.material.base_color = vec4(c.rgb * m, c.a);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
