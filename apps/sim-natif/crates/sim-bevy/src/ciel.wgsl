// Ciel physique par pixel : même modèle que `atmosphere.rs` (garder les deux
// identiques). Diffusion de Rayleigh + Mie, ombre de la Terre, blanchiment de
// l'horizon (diffusion multiple approchée), ciel nocturne et étoiles, voile
// nuageux.

#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct Ciel {
    // xyz : direction vers le soleil ; w : inutilisé.
    soleil: vec4<f32>,
    // x : voile (0 clair .. 1 couvert), y : nuit (0..1), z : temps (s), w : éclat.
    params: vec4<f32>,
    // Teinte de la lumière du soleil (transmission) pour le blanchiment.
    teinte: vec4<f32>,
    // Brume de l'horizon (même formule que la brume de Bevy) : base + exposant,
    // lobe côté soleil.
    brume_base: vec4<f32>,
    brume_lobe: vec4<f32>,
}

@group(2) @binding(0) var<uniform> ciel: Ciel;

const R_TERRE: f32 = 6371000.0;
const R_ATMO: f32 = 6471000.0;
const H_R: f32 = 8000.0;
const H_M: f32 = 1200.0;
const BETA_R: vec3<f32> = vec3<f32>(5.8e-6, 13.5e-6, 33.1e-6);
const BETA_M: f32 = 2.1e-5;
const BETA_OZ: vec3<f32> = vec3<f32>(1.495e-6, 4.3263e-6, 0.1955e-6);
const G_MIE: f32 = 0.82;
const L_MAX: f32 = 100000.0;
const BLANC_HORIZON: f32 = 0.25;
const PI: f32 = 3.14159265;

fn sortie_sphere(o: vec3<f32>, d: vec3<f32>, r: f32) -> f32 {
    let b = dot(o, d);
    let c = dot(o, o) - r * r;
    let disc = max(b * b - c, 0.0);
    return -b + sqrt(disc);
}

fn radiance(d0: vec3<f32>, s: vec3<f32>, alt: f32) -> vec3<f32> {
    let o = vec3<f32>(0.0, R_TERRE + max(alt, 1.0), 0.0);
    let d = normalize(vec3<f32>(d0.x, max(d0.y, 0.002), d0.z));
    let longueur = min(sortie_sphere(o, d, R_ATMO), L_MAX);
    let pas = longueur / 12.0;
    let mu = dot(d, s);
    let phase_r = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
    let g2 = G_MIE * G_MIE;
    let phase_m = 3.0 / (8.0 * PI) * ((1.0 - g2) * (1.0 + mu * mu))
        / ((2.0 + g2) * pow(max(1.0 + g2 - 2.0 * G_MIE * mu, 1e-4), 1.5));
    var od_r = 0.0;
    var od_m = 0.0;
    var somme_r = vec3<f32>(0.0);
    var somme_m = vec3<f32>(0.0);
    for (var i = 0; i < 12; i++) {
        let p = o + d * (pas * (f32(i) + 0.5));
        let h = length(p) - R_TERRE;
        let hr = exp(-h / H_R) * pas;
        let hm = exp(-h / H_M) * pas;
        od_r += hr;
        od_m += hm;
        let l = sortie_sphere(p, s, R_ATMO);
        let pas_l = l / 4.0;
        var odl_r = 0.0;
        var odl_m = 0.0;
        var ombre = false;
        for (var j = 0; j < 4; j++) {
            let q = p + s * (pas_l * (f32(j) + 0.5));
            let hq = length(q) - R_TERRE;
            if (hq < 0.0) {
                ombre = true;
                break;
            }
            odl_r += exp(-hq / H_R) * pas_l;
            odl_m += exp(-hq / H_M) * pas_l;
        }
        if (ombre) {
            continue;
        }
        let tau = (BETA_R + BETA_OZ) * (od_r + odl_r) + vec3<f32>(BETA_M * 1.1 * (od_m + odl_m));
        let att = exp(-tau);
        somme_r += att * hr;
        somme_m += att * hm;
    }
    let c = (somme_r * BETA_R * phase_r + somme_m * BETA_M * phase_m) * ciel.params.w;
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let k = BLANC_HORIZON * pow(1.0 - d.y, 6.0);
    return mix(c, ciel.teinte.rgb * lum, k);
}

fn hash3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

// Étoiles : une par cellule d'une grille de directions, éclat et scintillement
// pseudo-aléatoires ; absentes près de l'horizon (brume).
fn etoiles(d: vec3<f32>, t: f32) -> vec3<f32> {
    let g = d * 220.0;
    let cellule = floor(g);
    let h = hash3(cellule);
    if (h < 0.965) {
        return vec3<f32>(0.0);
    }
    let centre = cellule + vec3<f32>(hash3(cellule + 1.3), hash3(cellule + 2.7), hash3(cellule + 4.1));
    let dist = length(g - centre);
    let eclat = pow((h - 0.965) / 0.035, 3.0) * (0.75 + 0.25 * sin(t * (2.0 + h * 5.0) + h * 40.0));
    let forme = (1.0 - smoothstep(0.0, 0.35, dist));
    let couleur = mix(vec3<f32>(0.8, 0.85, 1.0), vec3<f32>(1.0, 0.85, 0.7), hash3(cellule + 9.1));
    return couleur * eclat * forme * 3.0 * smoothstep(0.02, 0.25, d.y);
}

// NB : smoothstep(a, b, x) exige a < b en WGSL (sinon résultat indéfini :
// marche brutale sur cartes AMD) ; pour une rampe descendante, 1 − smoothstep.

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let s = normalize(ciel.soleil.xyz);
    let alt = view.world_position.y;
    var c = radiance(d, s, alt);
    // Ciel nocturne : bleu très sombre (lune, ville) + étoiles.
    let nuit = ciel.params.y;
    let voile = clamp(ciel.params.x, 0.0, 1.0);
    let fond_nuit = mix(vec3<f32>(0.006, 0.009, 0.022), vec3<f32>(0.012, 0.014, 0.020), (1.0 - smoothstep(0.0, 0.3, d.y)));
    c += fond_nuit * nuit;
    c += etoiles(d, ciel.params.z) * nuit * (1.0 - voile);
    // Bas du ciel : il se fond dans la brume, de la même couleur que celle qui
    // noie le relief lointain dans cette direction (plus de ligne d'horizon).
    let brume = ciel.brume_base.rgb + ciel.brume_lobe.rgb * pow(max(dot(d, s), 0.0), ciel.brume_base.w);
    c = mix(c, brume, (1.0 - smoothstep(0.0, 0.08, d.y)));
    // Couvert : gris de même luminance, plus sombre au zénith.
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let gris = vec3<f32>(lum) * mix(1.0, 0.75, clamp(d.y, 0.0, 1.0)) * vec3<f32>(0.95, 0.97, 1.0);
    c = mix(c, gris, voile);
    return vec4<f32>(c, 1.0);
}
