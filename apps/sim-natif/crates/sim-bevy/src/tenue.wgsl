// Tenues des personnages (pilotes.rs) : les modèles Tripo n'ont qu'une
// texture (chemise blanche, pantalon bleu marine, peau, noir des chaussures,
// cravate et cheveux). On reconnaît chaque zone à sa couleur et on la teint
// en gardant ses ombres et ses plis : une seule texture pour toute la foule.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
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

// rgb : couleur du haut (chemise), a : 1 = teindre.
@group(2) @binding(100) var<uniform> haut: vec4<f32>;
// rgb : couleur du bas (pantalon), a : 1 = teindre.
@group(2) @binding(101) var<uniform> bas: vec4<f32>;
// x : facteur de la peau, y : rugosité ajoutée au tissu teint.
@group(2) @binding(102) var<uniform> peau: vec4<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let c = pbr_input.material.base_color.rgb; // linéaire
    let lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let sat = (mx - mn) / max(mx, 1e-4);

    // Chemise : clair et peu saturé.
    let w_haut = smoothstep(0.22, 0.42, lum) * (1.0 - smoothstep(0.12, 0.30, sat)) * haut.a;
    // Pantalon bleu marine : le bleu domine nettement, sombre.
    let bleu = (c.b - max(c.r, c.g)) / max(c.b, 1e-4);
    let w_bas = smoothstep(0.25, 0.45, bleu) * (1.0 - smoothstep(0.06, 0.14, lum)) * bas.a;
    // Peau : rouge > vert > bleu, saturée, ni noire ni claire.
    let chaud = step(c.b, c.g) * step(c.g, c.r);
    let w_peau = chaud * smoothstep(0.35, 0.55, sat) * smoothstep(0.004, 0.015, lum) * (1.0 - smoothstep(0.30, 0.45, lum));

    var o = c;
    // Teinte en gardant le relief : luminance relative à la teinte d'origine
    // (chemise ≈ 0,75, pantalon ≈ 0,016 en linéaire).
    o = mix(o, haut.rgb * clamp(lum / 0.75, 0.0, 1.3), clamp(w_haut, 0.0, 1.0));
    o = mix(o, bas.rgb * clamp(lum / 0.016, 0.0, 1.6), clamp(w_bas, 0.0, 1.0));
    o = mix(o, c * peau.x, clamp(w_peau, 0.0, 1.0));
    pbr_input.material.base_color = vec4(o, pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = clamp(pbr_input.material.perceptual_roughness + peau.y * (w_haut + w_bas), 0.0, 1.0);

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
