// Bouffée de cumulus éclairée comme un vrai nuage (image face à la caméra) :
// - côté soleil éclatant, côté opposé gris (la lumière s'éteint en traversant
//   des centaines de mètres de gouttelettes) ;
// - base plate au niveau de condensation, plus sombre que le sommet ;
// - à contre-jour, cœur sombre et bords minces qui s'illuminent (liseré
//   argenté : diffusion des gouttelettes très tournée vers l'avant) ;
// - lumière du ciel par le haut, reflet du sol par le bas ; brume de Bevy.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, fog},
    pbr_functions::apply_fog,
}

struct Nuage {
    // xyz : direction vers le soleil.
    soleil: vec4<f32>,
    // Lumière directe du soleil arrivant au nuage (couleur × force).
    lumiere: vec4<f32>,
    // Lumière du ciel (par le haut) et du sol (par le bas).
    ciel_haut: vec4<f32>,
    ciel_bas: vec4<f32>,
    // x : voile (ciel couvert), y : clarté (1 ; cumulonimbus plus sombre),
    // z : altitude de la base (m, monde), w : épaisseur typique (m).
    params: vec4<f32>,
}

@group(2) @binding(0) var<uniform> nuage: Nuage;
@group(2) @binding(1) var tex: texture_2d<f32>;
@group(2) @binding(2) var tex_s: sampler;

const PI: f32 = 3.14159265;

fn henyey_greenstein(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * c, 1e-4), 1.5));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = textureSample(tex, tex_s, in.uv);
    let pos = in.world_position.xyz;
    // Base plate : sous le niveau de condensation, pas de nuage.
    let base = nuage.params.z;
    // Fondu sur ~200 m (vue d'en dessous, une coupe nette traçait une longue
    // ligne) ; les bouffées toutes proches de la caméra s'estompent (on entre
    // dans le nuage, l'image plate ne doit pas couvrir l'écran).
    let dist = length(view.world_position - pos);
    let a = t.a * smoothstep(base - 40.0, base + 160.0, pos.y) * smoothstep(250.0, 1200.0, dist);
    if (a < 0.004) {
        discard;
    }
    // Normale d'une boule bombée vers la caméra (l'image tourne autour de la
    // verticale pour lui faire face).
    let vers_cam = normalize(view.world_position - pos);
    let avant = normalize(vec3<f32>(vers_cam.x, 0.0, vers_cam.z) + vec3<f32>(0.0, 0.0, 1e-5));
    let droite = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), avant));
    let p = vec2<f32>(in.uv.x - 0.5, 0.52 - in.uv.y) * 2.0;
    let z = sqrt(max(1.0 - dot(p, p), 0.0));
    let n = normalize(droite * p.x + vec3<f32>(0.0, 1.0, 0.0) * p.y + avant * (0.3 + 0.7 * z));
    let s = normalize(nuage.soleil.xyz);

    // Côté éclairé / côté à l'ombre (lumière enveloppante : un nuage n'a pas
    // de terminateur net).
    let eclaire = mix(0.25, 1.0, smoothstep(-0.6, 0.7, dot(n, s)));
    // Hauteur dans le nuage : la base, sous toute l'épaisseur, est grise.
    let hauteur = clamp((pos.y - base) / max(nuage.params.w, 1.0), 0.0, 1.0);
    let dessous = mix(0.5, 1.0, sqrt(hauteur));
    // Liseré argenté à contre-jour, sur les bords minces seulement.
    let cos_v = dot(-vers_cam, s);
    let mince = 1.0 - smoothstep(0.15, 0.9, t.a);
    let lisere = henyey_greenstein(cos_v, 0.6) * mince * 0.8;
    let relief = t.r;
    let direct = nuage.lumiere.rgb * (eclaire * dessous * relief + lisere);
    let ambiant = mix(nuage.ciel_bas.rgb, nuage.ciel_haut.rgb, n.y * 0.5 + 0.5) * mix(0.65, 1.0, hauteur);
    var c = (direct + ambiant) * nuage.params.y;
    // Ciel couvert : la lumière directe est diffusée, tout tourne au gris.
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = mix(c, vec3<f32>(l * 0.92, l * 0.95, l), clamp(nuage.params.x, 0.0, 1.0));
    return apply_fog(fog, vec4<f32>(c, a), pos, view.world_position);
}
