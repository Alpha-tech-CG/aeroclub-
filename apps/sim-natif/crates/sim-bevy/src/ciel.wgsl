// Ciel physique par pixel : même modèle que `atmosphere.rs` (garder les deux
// identiques). Diffusion de Rayleigh + Mie + absorption de l'ozone, trajets
// complets par la fonction de Chapman, ombre de la Terre exacte, diffusion
// multiple approchée ; disque solaire (assombri au bord), étoiles qui tournent
// autour du pôle céleste, ciel couvert selon la loi de la CIE.

#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct Ciel {
    // xyz : direction vers le soleil ; w : temps sidéral (rad).
    soleil: vec4<f32>,
    // x : voile (0 clair .. 1 couvert), y : nuit (0..1), z : temps (s), w : éclat.
    params: vec4<f32>,
    // x : luminance de l'horizon loin du soleil, y : latitude (rad),
    // z : éclat du disque solaire.
    divers: vec4<f32>,
    // Brume de l'horizon (même formule que la brume de Bevy) : base + exposant,
    // lobe côté soleil.
    brume_base: vec4<f32>,
    brume_lobe: vec4<f32>,
}

@group(2) @binding(0) var<uniform> ciel: Ciel;

const R_TERRE: f32 = 6371000.0;
const R_ATMO: f32 = 6471000.0;
const H_R: f32 = 8000.0;
const H_M: f32 = 1600.0;
const BETA_R: vec3<f32> = vec3<f32>(5.802e-6, 13.558e-6, 33.1e-6);
const BETA_M: f32 = 21e-6;
const EXT_M: f32 = 1.11;
const BETA_OZ: vec3<f32> = vec3<f32>(0.650e-6, 1.881e-6, 0.085e-6);
const OZ_ALT: f32 = 25000.0;
const OZ_COLONNE: f32 = 15000.0;
const G_MIE: f32 = 0.80;
const GAIN_MULTIPLE: f32 = 2.5;
const ALBEDO_SOL: f32 = 0.15;
const ECLAT: f32 = 8.6;
const RAYON_SOLEIL: f32 = 0.004653;
const PI: f32 = 3.14159265;

fn sortie_sphere(o: vec3<f32>, d: vec3<f32>, r: f32) -> f32 {
    let b = dot(o, d);
    let c = dot(o, o) - r * r;
    let disc = max(b * b - c, 0.0);
    return -b + sqrt(disc);
}

fn chapman(x: f32, mu: f32) -> f32 {
    let y = sqrt(x * 0.5) * mu;
    let a = 1.0 / (y + sqrt(y * y + 2.0));
    let b = 1.0 / (y + sqrt(y * y + 4.0 / PI));
    return sqrt(2.0 * x) * (a + (b - a) / (1.0 + 1.25 * y));
}

fn colonne(r: f32, mu: f32, he: f32) -> f32 {
    // Sans `return` anticipé (sinon une ellipse nette apparaissait sur les
    // pilotes AMD là où le soleil passe l'horizon d'un échantillon).
    let e = exp(-(r - R_TERRE) / he);
    let m = abs(mu);
    let montant = he * e * chapman(r / he, m);
    let r0 = r * sqrt(max(1.0 - mu * mu, 0.0));
    let e0 = exp(-(r0 - R_TERRE) / he);
    let descendant = he * max(2.0 * e0 * chapman(r0 / he, 0.0) - e * chapman(r / he, m), 0.0);
    return select(descendant, montant, mu >= 0.0);
}

fn colonne_ozone(r0: f32, mu: f32) -> f32 {
    let ro = R_TERRE + OZ_ALT;
    let r = min(r0, ro - 100.0);
    let s = r * sqrt(max(1.0 - mu * mu, 0.0)) / ro;
    return OZ_COLONNE / sqrt(max(1.0 - s * s, 0.0025));
}

fn profondeur(r: f32, mu: f32) -> vec3<f32> {
    return BETA_R * colonne(r, mu, H_R) + vec3<f32>(BETA_M * EXT_M * colonne(r, mu, H_M)) + BETA_OZ * colonne_ozone(r, mu);
}

fn touche_sol(r: f32, mu: f32) -> bool {
    return mu < 0.0 && r * r * (1.0 - mu * mu) < R_TERRE * R_TERRE;
}

fn source_multiple(r: f32, mu_s: f32) -> vec3<f32> {
    let rr = R_TERRE / r;
    let mu_h = -sqrt(max(1.0 - rr * rr, 0.0));
    let ombre = clamp((mu_s - mu_h) / 0.12 + 1.0, 0.0, 1.0);
    let ts = exp(-profondeur(r, max(mu_s, mu_h + 0.01)));
    let colonne_verticale = BETA_R * H_R + vec3<f32>(BETA_M * H_M);
    return ts * (ombre * ombre) * (colonne_verticale * (GAIN_MULTIPLE / (4.0 * PI)) + vec3<f32>(ALBEDO_SOL * max(mu_s, 0.0) / (2.0 * PI)));
}

fn radiance(d0: vec3<f32>, s: vec3<f32>, alt: f32) -> vec3<f32> {
    let o = vec3<f32>(0.0, R_TERRE + max(alt, 1.0), 0.0);
    let d = normalize(vec3<f32>(d0.x, max(d0.y, 0.002), d0.z));
    let longueur = sortie_sphere(o, d, R_ATMO);
    let tau_o = profondeur(o.y, d.y);
    let mu = dot(d, s);
    let phase_r = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
    let g2 = G_MIE * G_MIE;
    let phase_m = 3.0 / (8.0 * PI) * ((1.0 - g2) * (1.0 + mu * mu))
        / ((2.0 + g2) * pow(max(1.0 + g2 - 2.0 * G_MIE * mu, 1e-4), 1.5));
    var s_r = vec3<f32>(0.0);
    var s_m = vec3<f32>(0.0);
    var multiple = vec3<f32>(0.0);
    for (var i = 0; i < 12; i++) {
        let u = (f32(i) + 0.5) / 12.0;
        let t = longueur * u * u;
        let dt = 2.0 * longueur * u / 12.0;
        let p = o + d * t;
        let r = length(p);
        let haut = p / r;
        let h = r - R_TERRE;
        let dr = exp(-h / H_R) * dt;
        let dm = exp(-h / H_M) * dt;
        let tv = exp(-max(tau_o - profondeur(r, dot(haut, d)), vec3<f32>(0.0)));
        let mu_s = dot(haut, s);
        let rr = R_TERRE / r;
        let mu_h = -sqrt(max(1.0 - rr * rr, 0.0));
        let eclaire = clamp((mu_s - mu_h) / 0.018 + 0.5, 0.0, 1.0);
        // Sans branche (les pilotes AMD compilaient mal ce `if` dans la boucle :
        // une ellipse nette apparaissait autour du soleil au crépuscule).
        let ts = exp(-profondeur(r, max(mu_s, mu_h + 1e-4))) * eclaire;
        s_r += tv * ts * dr;
        s_m += tv * ts * dm;
        multiple += tv * source_multiple(r, mu_s) * (BETA_R * dr + vec3<f32>(BETA_M * dm));
    }
    return (s_r * BETA_R * phase_r + s_m * BETA_M * phase_m + multiple) * ciel.params.w;
}

// Disque solaire : transmission de l'air le long du regard, bord assombri
// (le limbe du soleil est plus froid et plus sombre que le centre).
fn disque(d: vec3<f32>, s: vec3<f32>, alt: f32) -> vec3<f32> {
    let c = dot(d, s);
    let angle = acos(clamp(c, -1.0, 1.0));
    // Bord adouci sur ~1/8 du rayon (pas d'escalier de pixels).
    let x = angle / RAYON_SOLEIL;
    if (x > 1.15) {
        return vec3<f32>(0.0);
    }
    let bord = 1.0 - smoothstep(0.9, 1.1, x);
    let mu = sqrt(max(1.0 - min(x, 1.0) * min(x, 1.0), 0.0));
    let limbe = vec3<f32>(1.0) - vec3<f32>(0.40, 0.50, 0.62) * (1.0 - mu);
    let r = R_TERRE + max(alt, 1.0);
    let rr = R_TERRE / r;
    let mu_h = -sqrt(max(1.0 - rr * rr, 0.0));
    if (d.y < mu_h) {
        return vec3<f32>(0.0);
    }
    let t = exp(-profondeur(r, max(d.y, mu_h + 1e-4)));
    return t * limbe * bord * ciel.divers.z * (ciel.params.w / ECLAT);
}

fn hash3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

// Étoiles : une par cellule d'une grille de directions sur la voûte céleste
// (qui tourne autour du pôle), éclat et scintillement pseudo-aléatoires.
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
    return couleur * eclat * forme * 3.0;
}

// Rotation de `v` autour de l'axe unitaire `a` d'un angle `ang` (Rodrigues).
fn tourner(v: vec3<f32>, a: vec3<f32>, ang: f32) -> vec3<f32> {
    let c = cos(ang);
    let s = sin(ang);
    return v * c + cross(a, v) * s + a * dot(a, v) * (1.0 - c);
}

// NB : smoothstep(a, b, x) exige a < b en WGSL (sinon résultat indéfini :
// marche brutale sur cartes AMD) ; pour une rampe descendante, 1 − smoothstep.

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let s = normalize(ciel.soleil.xyz);
    let alt = view.world_position.y;
    let voile = clamp(ciel.params.x, 0.0, 1.0);
    let nuit = ciel.params.y;
    var c = radiance(d, s, alt);
    let lum_ciel = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));

    // Ciel nocturne : bleu très sombre (lueur du ciel, ville).
    let fond_nuit = mix(vec3<f32>(0.006, 0.009, 0.022), vec3<f32>(0.016, 0.014, 0.016), (1.0 - smoothstep(0.0, 0.3, d.y)));
    c += fond_nuit * nuit;
    // Étoiles : la voûte tourne autour de l'axe des pôles (pôle nord au nord,
    // élevé de la latitude) ; elles s'effacent quand le ciel s'éclaircit et
    // près de l'horizon (brume).
    let lat = ciel.divers.y;
    let pole = vec3<f32>(0.0, sin(lat), -cos(lat));
    let de = tourner(d, pole, ciel.soleil.w);
    // Pas avant la fin du crépuscule civil (soleil à −6°, nuit ≈ 0,5).
    let visibles = (1.0 - smoothstep(0.004, 0.03, lum_ciel)) * smoothstep(0.02, 0.25, d.y) * smoothstep(0.5, 0.85, nuit);
    c += etoiles(de, ciel.params.z) * visibles * (1.0 - voile);

    // Disque solaire (caché par un voile épais).
    c += disque(d, s, alt) * clamp(1.0 - voile * 1.6, 0.0, 1.0);

    // Bas du ciel : il se fond dans la brume, de la même couleur que celle qui
    // noie le relief lointain dans cette direction (plus de ligne d'horizon).
    let brume = ciel.brume_base.rgb + ciel.brume_lobe.rgb * pow(max(dot(d, s), 0.0), ciel.brume_base.w);
    c = mix(c, brume, (1.0 - smoothstep(0.0, 0.08, d.y)));
    // Couvert (loi de la CIE) : gris plus clair au zénith qu'à l'horizon, plus
    // sombre si la couche est épaisse (même formule que `atmosphere::gris_couvert`).
    let l = ciel.divers.x * (1.0 + 2.0 * clamp(d.y, 0.0, 1.0)) / 3.0 * 1.6 * (1.0 - 0.5 * voile);
    let gris = vec3<f32>(l) * vec3<f32>(0.95, 0.97, 1.0) + fond_nuit * nuit;
    c = mix(c, gris, voile);
    return vec4<f32>(c, 1.0);
}
