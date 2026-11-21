// Peinture « vécue » des avions : sur le matériau standard (vernis), une usure
// calculée dans le repère de l'avion (les maillages sont modélisés dans ce
// repère : X droite, Y haut, Z vers l'arrière, nez vers −Z) :
// - poussière de latérite sur le ventre et le bas des flancs ;
// - suie de l'échappement (sous le capot, côté droit) qui file vers l'arrière ;
// - coulures de pluie verticales sur les flancs ;
// - micro-variations du vernis (rugosité).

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

// x : intensité de l'usure (0 neuf .. 1 avion d'école très utilisé).
@group(2) @binding(100) var<uniform> usure: vec4<f32>;
// Monde → repère du modèle de cet avion.
@group(2) @binding(101) var<uniform> modele_depuis_monde: mat4x4<f32>;

fn hash(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

fn bruit(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    return 0.5 * bruit(p) + 0.3 * bruit(p * 2.13 + 7.1) + 0.2 * bruit(p * 4.37 + 3.3);
}

// NB : smoothstep(a, b, x) exige a < b en WGSL (sinon résultat indéfini :
// marche brutale sur cartes AMD) ; pour une rampe descendante, 1 − smoothstep.

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    // Position dans le repère du modèle de l'avion.
    let p = (modele_depuis_monde * vec4<f32>(in.world_position.xyz, 1.0)).xyz;
    let k = usure.x;

    // Ventre et bas des flancs : poussière rouge des pistes et des parkings.
    let ventre = (1.0 - smoothstep(-0.95, -0.5, p.y)) * (0.45 + 0.55 * fbm(p * 2.7));
    // Suie : de la sortie d'échappement (x ≈ 0,21, z ≈ −1,3) vers l'arrière,
    // traînée qui s'élargit et pâlit, collée sous le fuselage.
    let dz = p.z + 1.25;
    let largeur = 0.07 + 0.05 * clamp(dz, 0.0, 4.0);
    let axe = 0.21 - 0.04 * clamp(dz, 0.0, 4.0);
    let suie = step(0.0, dz) * exp(-max(dz, 0.0) * 0.5) * exp(-pow((p.x - axe) / largeur, 2.0)) * (1.0 - smoothstep(-0.9, -0.45, p.y))
        * (0.6 + 0.4 * fbm(vec3(p.x * 6.0, p.y * 6.0, p.z * 1.5)));
    // Coulures : traînées verticales fines sous les fenêtres et le long des flancs.
    let coulure = smoothstep(0.66, 0.92, bruit(vec3(p.x * 1.3, p.y * 0.7, p.z * 13.0))) * (1.0 - smoothstep(-0.3, 0.35, p.y));

    var c = pbr_input.material.base_color.rgb;
    c = mix(c, c * vec3(0.66, 0.55, 0.44), clamp(ventre, 0.0, 1.0) * 0.45 * k);
    c = mix(c, vec3(0.045, 0.04, 0.035), clamp(suie, 0.0, 1.0) * 0.8 * k);
    c *= 1.0 - coulure * 0.07 * k;
    pbr_input.material.base_color = vec4(c, pbr_input.material.base_color.a);

    // Vernis : légères irrégularités ; la crasse et la suie sont mates.
    let micro = bruit(p * 38.0) - 0.5;
    pbr_input.material.perceptual_roughness = clamp(
        pbr_input.material.perceptual_roughness + micro * 0.06 + (ventre * 0.25 + suie * 0.4) * k,
        0.04, 1.0);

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
