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
@group(2) @binding(102) var<uniform> params: vec4<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let wp = in.world_position.xyz;
    let fin = textureSample(detail_tex, detail_samp, wp.xz / 1.7);
    let moyen = textureSample(detail_tex, detail_samp, wp.xz / 9.3 + vec2(0.37, 0.71)).g;
    let dist = length(wp - view.world_position);
    // Fort près de l'avion, nul au-delà de ~500 m (l'image suffit vue de haut).
    let force = 1.0 - smoothstep(40.0, 500.0, dist);

    // Nature du sol d'après la couleur (floue) de l'image : vert → herbe,
    // rouge-brun → terre, peu coloré → asphalte / béton.
    var c = pbr_input.material.base_color;
    // Ville : les toits de tôle et de béton clairs de la photo, étalés au sol
    // sous les maisons modélisées, deviennent de la terre battue / du sable.
    let lum = dot(c.rgb, vec3(0.3, 0.59, 0.11));
    let chroma0 = (max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b))) / (max(c.r, max(c.g, c.b)) + 1e-4);
    // Pas la végétation : un vert franc (g nettement au-dessus de r) reste.
    // (un gris-vert terne, flou de cour ou de toit, devient de la terre).
    let vert = smoothstep(1.10, 1.30, c.g / (c.r + 1e-4)) * smoothstep(0.12, 0.25, chroma0);
    let toit = params.x * (1.0 - smoothstep(0.22, 0.45, chroma0)) * smoothstep(0.07, 0.22, lum) * (1.0 - vert);
    let sable = mix(vec3(0.42, 0.30, 0.19), vec3(0.50, 0.40, 0.28), moyen) * (0.75 + 0.5 * fin.b);
    c = vec4(mix(c.rgb, sable, 0.85 * toit), c.a);
    let somme = c.r + c.g + c.b + 1e-4;
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let chroma = (mx - mn) / (mx + 1e-4);
    var herbe = smoothstep(0.34, 0.40, c.g / somme);
    var terre = smoothstep(0.38, 0.46, c.r / somme) * (1.0 - herbe);
    var gris = 1.0 - smoothstep(0.10, 0.30, chroma);
    let total = herbe + terre + gris + 1e-3;
    herbe /= total;
    terre /= total;
    gris /= total;
    let motif = herbe * fin.r + terre * fin.b + gris * fin.a
        + (1.0 - min(herbe + terre + gris, 1.0)) * 0.5;

    var rgb = c.rgb * mix(1.0, motif * 2.0, 0.6 * force);
    rgb *= mix(1.0, moyen * 2.0, 0.3 * force);
    // Herbe : teinte qui varie par plaques (sèche jaunâtre ↔ verte).
    let teinte = mix(vec3(1.10, 1.02, 0.78), vec3(0.88, 1.05, 0.92), moyen);
    rgb *= mix(vec3(1.0), teinte, herbe * force);
    pbr_input.material.base_color = vec4(rgb, c.a);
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
