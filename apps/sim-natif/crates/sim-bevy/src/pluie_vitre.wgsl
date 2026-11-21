// Pluie sur le pare-brise : gouttes et filets d'eau sur la vitre, calculés
// dans le repère de l'avion (X droite, Y haut, Z arrière).
// - À l'arrêt ou au roulage lent : gouttes rondes qui perlent et glissent vers
//   le bas.
// - En vol : le vent relatif les étire en filets qui remontent la vitre.

#import bevy_pbr::forward_io::VertexOutput

struct Pluie {
    // x : intensité (0..1), y : vitesse-air (kt), z : temps (s), w : inutilisé.
    params: vec4<f32>,
    // Monde → repère de l'avion.
    modele_depuis_monde: mat4x4<f32>,
}

@group(2) @binding(0) var<uniform> pluie: Pluie;

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Une couche de gouttes : grille de cellules, une goutte par cellule (ou pas),
// décalée dans le temps ; `etirement` allonge la goutte le long de v.
fn couche(uv: vec2<f32>, echelle: f32, t: f32, glisse: f32, etirement: f32, graine: f32) -> f32 {
    var p = uv * echelle;
    p.y += t * glisse;
    let cellule = floor(p);
    let f = fract(p) - 0.5;
    let h = hash2(cellule + graine);
    if (h < 0.55) {
        return 0.0;
    }
    let centre = vec2<f32>(hash2(cellule + graine + 3.1) - 0.5, hash2(cellule + graine + 7.7) - 0.5) * 0.6;
    var d = f - centre;
    d.y /= etirement;
    let r = 0.08 + 0.12 * hash2(cellule + graine + 1.9);
    // Vie de la goutte : apparaît, puis s'efface (les gouttes se renouvellent).
    let vie = fract(t * (0.15 + 0.3 * h) + h * 10.0);
    let presence = smoothstep(0.0, 0.1, vie) * (1.0 - smoothstep(0.75, 1.0, vie));
    return (1.0 - smoothstep(r * 0.55, r, length(d))) * presence;
}

// NB : smoothstep(a, b, x) exige a < b en WGSL (sinon résultat indéfini :
// marche brutale sur cartes AMD) ; pour une rampe descendante, 1 − smoothstep.

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let intensite = pluie.params.x;
    if (intensite <= 0.001) {
        discard;
    }
    let p = (pluie.modele_depuis_monde * vec4<f32>(in.world_position.xyz, 1.0)).xyz;
    // Coordonnées sur la vitre : u en travers, v le long de la pente (vers le haut).
    let uv = vec2<f32>(p.x, p.y - p.z * 0.6);
    let kt = pluie.params.y;
    let t = pluie.params.z;
    // En vol, l'eau remonte la vitre (vent relatif) ; au sol, elle descend.
    let vol = smoothstep(25.0, 60.0, kt);
    let glisse = mix(-0.25, 3.5, vol);
    let etire = mix(1.2, 4.5, vol);
    var g = couche(uv, 22.0, t, glisse, etire, 0.0);
    g = max(g, couche(uv, 41.0, t * 1.3, glisse * 1.4, etire, 17.0) * 0.8);
    g = max(g, couche(uv, 9.0, t * 0.6, glisse * 0.5, etire * 0.8, 41.0) * 0.6);
    // Voile d'eau fin sur toute la vitre (ciel un peu brouillé).
    let voile = 0.06;
    let a = clamp((g * 0.55 + voile) * intensite, 0.0, 0.7);
    // Une goutte réfracte le ciel clair au-dessus : reflet pâle bleuté.
    let couleur = mix(vec3<f32>(0.55, 0.6, 0.65), vec3<f32>(0.85, 0.9, 0.95), g);
    return vec4<f32>(couleur * 0.6, a);
}
