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

// Hachage entier (PCG 2D) : aucune perte de précision loin de l'origine.
fn h2(p: vec2<f32>) -> vec2<f32> {
    let c = vec2<i32>(floor(p));
    var v = vec2<u32>(c) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2<u32>(16u);
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2<u32>(16u);
    return vec2<f32>(v & vec2<u32>(0xffffffu)) / 16777215.0;
}

// Houppiers (cellules) : distance au centre, identité, direction vers le centre.
fn couronnes(p: vec2<f32>) -> vec4<f32> {
    let i = floor(p);
    let f = fract(p);
    var d = 9.0;
    var id = 0.0;
    var o = vec2(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2(f32(x), f32(y));
            let h = h2(i + g);
            let r = g + h - f;
            let m = dot(r, r) * (0.75 + 0.5 * h.x);
            if m < d {
                d = m;
                id = h.y;
                o = r;
            }
        }
    }
    return vec4(sqrt(d), id, o);
}

// Campagne vue du ciel : forêt en canopée, savane vive, eau qui reflète le ciel.
fn nature(c: vec3<f32>, wp: vec3<f32>, mp: vec2<f32>, dist: f32, eau: f32, grain: f32, zone: f32) -> vec3<f32> {
    let l = dot(c, vec3(0.3, 0.59, 0.11));
    let vert = smoothstep(1.02, 1.22, c.g / (c.r + 1e-4)) * smoothstep(0.98, 1.08, c.g / (c.b + 1e-4));
    // Forêt = vert sombre de l'image, lisière irrégulière (pas de contour net).
    // (l inclut déjà l'estompage du relief : seuils bas, la savane reste savane.)
    let bord = couronnes(mp / 90.0).x * 0.016;
    let foret = vert * (1.0 - smoothstep(0.045 + bord, 0.088 + bord, l));
    let savane = vert * (1.0 - foret);
    // Teintes mesurées sur des vues aériennes : très peu de bleu.
    var s = mix(c, c * vec3(0.66, 0.86, 0.34), foret);
    s = mix(s, s * vec3(0.98, 1.02, 0.56), savane);
    // Grandes nuances du paysage : massifs plus ou moins sombres, herbes olive.
    s *= mix(1.0, 0.82 + 0.36 * zone, foret);
    s = mix(s, s * vec3(1.06, 0.97, 0.78), savane * smoothstep(0.42, 0.68, zone));
    s = mix(s, s * vec3(0.84, 0.94, 0.80), savane * (1.0 - smoothstep(0.30, 0.52, zone)));
    let pres = 1.0 - smoothstep(2500.0, 11000.0, dist);
    if pres > 0.0 && foret > 0.02 {
        // Déformation continue : les houppiers ne s'alignent jamais.
        let w = mp + 9.0 * vec2(sin(mp.y / 37.0 + sin(mp.x / 71.0)), sin(mp.x / 43.0 + sin(mp.y / 59.0)));
        let a = couronnes(w / 38.0);
        let b = couronnes(w / 15.0 + vec2(3.7, 1.3));
        let g = couronnes(w / 97.0 + vec2(1.1, 5.2));
        let dome = clamp(1.0 - a.x * a.x * 1.2, 0.0, 1.0);
        let petit = clamp(1.0 - b.x * b.x * 1.3, 0.0, 1.0);
        // Creux sombres entre les arbres, côté éclairé au nord-ouest.
        let creux = smoothstep(0.55, 1.0, a.x);
        let ombre = (0.30 + 0.85 * dome + 0.14 * dot(a.zw, vec2(-0.6, 0.6))) * (0.72 + 0.42 * petit) * (1.0 - 0.45 * creux);
        // Essences par groupes : la couleur varie par bouquets, pas arbre par arbre.
        let essence = clamp(a.y * 0.62 + g.y * 0.38 + (zone - 0.5) * 0.3, 0.0, 1.0);
        var t = mix(vec3(0.012, 0.037, 0.009), vec3(0.037, 0.084, 0.019), smoothstep(0.12, 0.52, essence));
        t = mix(t, vec3(0.074, 0.144, 0.032), smoothstep(0.58, 0.86, essence));
        t = mix(t, vec3(0.20, 0.235, 0.13), smoothstep(0.978, 0.99, a.y)); // grands arbres pâles
        let massif = clamp(l / 0.075, 0.72, 1.30);
        let canopee = t * ombre * massif * 1.45;
        s = mix(s, canopee, foret * pres * 0.88);
    }
    if eau > 0.01 {
        let v = normalize(view.world_position - wp);
        let fres = pow(1.0 - max(v.y, 0.0), 4.0);
        let ciel = mix(vec3(0.030, 0.070, 0.090), vec3(0.42, 0.54, 0.64), 0.05 + 0.80 * fres) * (0.92 + 0.16 * grain);
        s = mix(s, ciel, smoothstep(0.1, 0.6, eau));
    }
    return s;
}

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
    var alpha = c.a;
    if params.y > 0.5 {
        let eau = 1.0 - clamp(c.a, 0.0, 1.0);
        let mp = wp.xz + params.zw;
        let zone = textureSample(detail_tex, detail_samp, mp / 2300.0).g;
        rgb = nature(rgb, wp, mp, dist, eau, fin.g, zone);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.12, smoothstep(0.1, 0.6, eau));
        alpha = 1.0;
    }
    pbr_input.material.base_color = vec4(rgb, alpha);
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
