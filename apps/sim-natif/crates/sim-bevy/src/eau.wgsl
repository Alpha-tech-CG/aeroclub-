// Fleuve Congo et Pool Malebo : sur le matériau standard (eau brune, lisse),
// des vagues animées perturbent la normale. Le reflet du ciel (carte
// d'environnement) et celui du soleil se brisent alors en mille éclats, comme
// sur une vraie eau ; de loin, les vagues s'effacent (pas de scintillement
// parasite) et l'eau devient un miroir sombre.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
    mesh_view_bindings::{view, globals},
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

// xy : direction du vent (vers où va l'eau), z : force (0..1), w : inutilisé.
@group(2) @binding(100) var<uniform> vent: vec4<f32>;

// Pente d'un train de vagues (dérivées de sin), longueur d'onde l (m).
fn train(p: vec2<f32>, dir: vec2<f32>, l: f32, a: f32, t: f32) -> vec2<f32> {
    let k = 6.2831853 / l;
    let c = sqrt(9.81 / k); // vitesse de phase des vagues de gravité
    let phase = k * (dot(p, dir) - c * t);
    return dir * (a * k * cos(phase));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let t = globals.time;
    // Surface légèrement déformée : les trains de vagues ne forment plus de
    // lignes parfaitement parallèles (aspect « moiré » d'une eau trop régulière).
    let q = in.world_position.xz;
    let p = q + vec2<f32>(sin(q.y * 0.031 + t * 0.07) + 0.6 * sin(q.x * 0.077 - t * 0.05), cos(q.x * 0.027 - t * 0.06) + 0.6 * cos(q.y * 0.069 + t * 0.04)) * 3.0;
    let force = 0.35 + 0.65 * vent.z;
    let d0 = normalize(vent.xy + vec2<f32>(1e-4, 0.0));
    let d1 = normalize(vec2<f32>(d0.x * 0.8 - d0.y * 0.6, d0.x * 0.6 + d0.y * 0.8));
    let d2 = normalize(vec2<f32>(d0.x * 0.8 + d0.y * 0.6, -d0.x * 0.6 + d0.y * 0.8));
    // Plusieurs trains (longueurs d'onde décroissantes) : clapot de fleuve.
    let d3 = normalize(vec2<f32>(-d0.y, d0.x) + d0 * 0.3);
    let d4 = normalize(vec2<f32>(d0.y, -d0.x) + d0 * 0.5);
    var pente = train(p, d0, 9.0, 0.07, t) + train(p, d1, 5.3, 0.045, t) + train(p, d2, 3.1, 0.028, t)
        + train(p * 1.07, d3, 4.1, 0.02, t) + train(p * 0.93, d4, 2.3, 0.012, t)
        + train(p, normalize(d0 + d1), 1.7, 0.010, t) + train(p, normalize(d0 - d2 * 0.5), 0.9, 0.005, t);
    pente *= force;
    // De loin, les petites vagues ne se voient plus (sinon elles scintillent).
    let dist = length(in.world_position.xyz - view.world_position);
    pente *= 1.0 - smoothstep(150.0, 2500.0, dist) * 0.85;
    let n = normalize(vec3<f32>(-pente.x, 1.0, -pente.y));
    pbr_input.N = n;
    pbr_input.world_normal = n;

    // Eau du Congo : chargée de limon, plus claire là où la vague se creuse.
    let creux = clamp(length(pente) * 2.0, 0.0, 1.0);
    let base = pbr_input.material.base_color.rgb;
    pbr_input.material.base_color = vec4(base * (1.0 + 0.25 * creux), pbr_input.material.base_color.a);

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
