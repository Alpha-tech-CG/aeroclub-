//! Carte d'approche aux instruments « ILS Z RWY 05 » de Maya-Maya, au format
//! standard d'une carte d'approche (bandeau d'information, approche
//! interrompue, vue en plan, profil, tableau des vitesses, minimums).
//!
//! Les valeurs sont celles de l'ILS **du jeu** (le simulateur le fait voler :
//! localizer dans l'axe 05, plan de descente à 3° vers le point de visée à
//! 400 m du seuil, NDB 345 en finale, VOR-DME BZ). Les repères et minimums
//! sont calculés pour être cohérents avec cette géométrie ; ce n'est pas la
//! procédure publiée par l'ASECNA. Dessin et mise en page propres au jeu.

use bevy::prelude::*;

use crate::aerodrome::{AIM_FROM_THR, GS_DEG, rwy_center_e, rwy_center_n, rwy_hdg_deg, rwy_len};
use crate::carte_nav::{Etiquette, Style, Toile, Vue};
use crate::world::field_elev;

const M_PAR_NM: f32 = 1852.0;
const FT_PAR_M: f32 = 3.280_84;

/// Altitude du terrain et de la zone de toucher (ft).
pub(crate) fn elev_ft() -> f32 {
    (field_elev() * FT_PAR_M).round()
}

/// Altitude (ft QNH) sur le plan de descente à `d_nm` NM du seuil 05.
pub(crate) fn altitude_glide_ft(d_nm: f32) -> f32 {
    let d = d_nm * M_PAR_NM + AIM_FROM_THR;
    elev_ft() + d * GS_DEG.to_radians().tan() * FT_PAR_M
}

/// Distance (NM) au seuil où le plan de descente passe une altitude donnée.
pub(crate) fn distance_glide_nm(alt_ft: f32) -> f32 {
    ((alt_ft - elev_ft()) / FT_PAR_M / GS_DEG.to_radians().tan() - AIM_FROM_THR) / M_PAR_NM
}

/// Hauteur de franchissement du seuil (ft).
pub(crate) fn tch_ft() -> f32 {
    altitude_glide_ft(0.0) - elev_ft()
}

/// Axe d'approche finale (magnétique, déclinaison 2° W).
pub(crate) fn axe_final() -> f32 {
    crate::instruments::magnetique(rwy_hdg_deg()).round()
}

/// Altitude d'interception du plan de descente au point d'approche finale (ft).
pub(crate) const FAP_FT: f32 = 2500.0;
/// Repères : nom, rôle, distance au seuil (NM), altitude (ft).
pub(crate) fn reperes() -> [(&'static str, &'static str, f32, f32); 3] {
    [("MAYAX", "IAF", 12.0, 3500.0), ("NGOMA", "IF", 8.0, FAP_FT), ("TSEKE", "FAP", (distance_glide_nm(FAP_FT) * 10.0).round() / 10.0, FAP_FT)]
}
/// Altitude et hauteur de décision (ft), minimums LOC seul (ft).
pub(crate) fn da_ft() -> f32 {
    ((elev_ft() + 200.0) / 10.0).ceil() * 10.0
}
pub(crate) fn mda_loc_ft() -> f32 {
    ((elev_ft() + 430.0) / 10.0).ceil() * 10.0
}
/// Altitude arrondie à la dizaine supérieure (minimums).
fn arrondi(ft: f32) -> f32 {
    (ft / 10.0).ceil() * 10.0
}

/// Altitude minimale de secteur (25 NM autour du VOR BZ).
pub(crate) const MSA_FT: f32 = 3100.0;
/// Distance du NDB « BV » 345 au seuil (m), comme dans le simulateur.
const NDB_M: f32 = 5500.0;

/// Point sur l'axe prolongé, à `d_m` mètres avant le seuil 05 (nord, est).
fn sur_axe(d_m: f32) -> [f32; 2] {
    let c = rwy_hdg_deg().to_radians();
    let s = -rwy_len() / 2.0 - d_m;
    [rwy_center_n() + c.cos() * s, rwy_center_e() + c.sin() * s]
}

/// Taux de descente (ft/min) sur un plan à 3° pour une vitesse sol (kt).
pub(crate) fn vario_ft_min(gs_kt: f32) -> f32 {
    gs_kt * 6076.12 / 60.0 * GS_DEG.to_radians().tan()
}

// ---------------------------------------------------------------------------
// Mise en page (px).
// ---------------------------------------------------------------------------
pub(crate) const W: u32 = 1000;
pub(crate) const H: u32 = 1560;
const Y_FREQ: f32 = 64.0;
const Y_INFO: f32 = 132.0;
const Y_MISSED: f32 = 222.0;
const Y_PLAN: f32 = 330.0;
const H_PLAN: f32 = 750.0;
const Y_PROFIL: f32 = Y_PLAN + H_PLAN;
const H_PROFIL: f32 = 250.0;
const Y_TABLES: f32 = Y_PROFIL + H_PROFIL;

/// Vue en plan : du seuil 23 à 14 NM en finale (nord en haut).
const PLAN: Vue = Vue { e0: -22_000.0, e1: 6_000.0, n0: -17_000.0, n1: 4_000.0, w: W, h: H_PLAN as u32 };

const NOIR: [f32; 3] = [0.02, 0.02, 0.03];
const GRIS: [f32; 3] = [0.45, 0.45, 0.48];
const BLEU: [f32; 3] = [0.04, 0.16, 0.55];
const EAU: [f32; 3] = [0.70, 0.84, 0.95];
const TERRE: [f32; 3] = [0.99, 0.98, 0.95];

fn pv(p: [f32; 2]) -> Vec2 {
    PLAN.vers_frac(p) * Vec2::new(W as f32, H_PLAN) + Vec2::new(0.0, Y_PLAN)
}

/// Position (fraction de l'image complète, origine en haut à gauche) d'un point
/// monde (nord, est) sur la **vue en plan** de la carte, et `true` s'il tombe
/// bien dans le cadre de la vue en plan (sert au report de l'avion en vol).
pub(crate) fn plan_pos_frac(n: f32, e: f32) -> (Vec2, bool) {
    let v = pv([n, e]);
    let dedans = v.x >= 0.0 && v.x <= W as f32 && v.y >= Y_PLAN && v.y <= Y_PROFIL;
    (Vec2::new(v.x / W as f32, v.y / H as f32), dedans)
}

/// Profil : distance au seuil (NM, 13 → −1) en x, altitude (ft, 0 → 4 000) en y.
fn pp(d_nm: f32, alt_ft: f32) -> Vec2 {
    let x = 60.0 + (13.0 - d_nm) / 14.0 * (W as f32 - 120.0);
    let y = Y_PROFIL + H_PROFIL - 30.0 - (alt_ft - 800.0).max(0.0) / 3200.0 * (H_PROFIL - 60.0);
    Vec2::new(x, y)
}

fn cadre(t: &mut Toile, x0: f32, y0: f32, x1: f32, y1: f32, ep: f32) {
    for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
        t.trait_(Vec2::new(a.0, a.1), Vec2::new(b.0, b.1), ep, NOIR, 1.0, None);
    }
}

/// Image de la carte ILS (RGBA sRGB).
pub(crate) fn carte_ils() -> Vec<u8> {
    let mut t = Toile::new(W, H);
    t.tout([1.0; 3]);
    let wf = W as f32;
    // ---- Bandeau : cadres. ----
    cadre(&mut t, 2.0, 2.0, wf - 2.0, H as f32 - 2.0, 2.5);
    for y in [Y_FREQ, Y_INFO, Y_MISSED, Y_PLAN, Y_PROFIL, Y_TABLES] {
        t.trait_(Vec2::new(2.0, y), Vec2::new(wf - 2.0, y), 2.0, NOIR, 1.0, None);
    }
    for x in [250.0, 500.0, 750.0] {
        t.trait_(Vec2::new(x, Y_FREQ), Vec2::new(x, Y_INFO), 1.2, NOIR, 1.0, None);
    }
    for x in [170.0, 330.0, 520.0, 700.0] {
        t.trait_(Vec2::new(x, Y_INFO), Vec2::new(x, Y_MISSED), 1.2, NOIR, 1.0, None);
    }
    // Cercle des altitudes minimales de secteur (à droite du bandeau).
    let msa = Vec2::new(wf - 95.0, Y_INFO + 45.0);
    t.cercle(msa, 38.0, 1.6, NOIR, 1.0, false);

    // ---- Vue en plan. ----
    let m = (PLAN.e1 - PLAN.e0) / wf;
    for y in 0..H_PLAN as usize {
        for x in 0..W as usize {
            let p = PLAN.depuis_frac(Vec2::new((x as f32 + 0.5) / wf, (y as f32 + 0.5) / H_PLAN));
            let eau = crate::region::shore_distance(p[0], p[1]) < 0.0;
            t.melanger(x as i32, (y as f32 + Y_PLAN) as i32, if eau { EAU } else { TERRE }, 1.0);
        }
    }
    // Routes principales (repères visuels, gris clair).
    for v in crate::trafic::lire_routes(crate::trafic::routes()).iter().filter(|v| v.classe == 0) {
        for w in v.pts.windows(2) {
            let (a, b) = (pv([w[0].y, w[0].x]), pv([w[1].y, w[1].x]));
            if a.y > Y_PLAN && b.y > Y_PLAN && a.y < Y_PROFIL && b.y < Y_PROFIL {
                t.trait_(a, b, 1.2, [0.78, 0.74, 0.70], 1.0, None);
            }
        }
    }
    // Points cotés : le plus haut relief par maille de 4 km.
    for (n, e, _) in points_cotes() {
        let c = pv([n, e]);
        t.disque(c, 2.5, NOIR, 1.0);
    }
    // Piste.
    let thr = sur_axe(0.0);
    let fin = sur_axe(-rwy_len());
    t.trait_(pv(thr), pv(fin), 7.0, NOIR, 1.0, None);
    // Faisceau du localizer : flèche allongée, moitié grisée.
    let c = rwy_hdg_deg().to_radians();
    let perp = [-c.sin(), c.cos()];
    let (a, b) = (sur_axe(0.0), sur_axe(8.0 * M_PAR_NM));
    let largeur = 0.9 * M_PAR_NM;
    let b1 = [b[0] + perp[0] * largeur, b[1] + perp[1] * largeur];
    let b2 = [b[0] - perp[0] * largeur, b[1] - perp[1] * largeur];
    t.remplir(&[vec![pv(a), pv(b), pv(b1)]], [0.75, 0.75, 0.78], 1.0);
    for (p, q) in [(a, b1), (a, b2), (b1, b), (b, b2)] {
        t.trait_(pv(p), pv(q), 1.4, NOIR, 1.0, None);
    }
    // Axe d'approche (trait épais) du repère d'approche initiale au seuil.
    let iaf = sur_axe(12.0 * M_PAR_NM);
    t.trait_(pv(iaf), pv(thr), 3.0, NOIR, 1.0, None);
    // Repères (triangles) et NDB.
    for (_, _, d, _) in reperes() {
        t.triangle(pv(sur_axe(d * M_PAR_NM)), 9.0, NOIR, true);
    }
    let ndb = pv(sur_axe(NDB_M));
    for r in [5.0, 9.0, 13.0] {
        t.cercle(ndb, r, 1.0, [0.55, 0.03, 0.38], 1.0, true);
    }
    t.disque(ndb, 2.5, [0.55, 0.03, 0.38], 1.0);
    // VOR-DME BZ.
    let vor = pv(crate::instruments::VOR_NE);
    t.cercle(vor, 9.0, 2.0, BLEU, 1.0, false);
    t.disque(vor, 2.5, BLEU, 1.0);
    cadre(&mut t, vor.x - 12.0, vor.y - 12.0, vor.x + 12.0, vor.y + 12.0, 1.4);
    // Approche interrompue : montée dans l'axe, virage à gauche vers BZ (tireté).
    let depart = sur_axe(-rwy_len() - 2500.0);
    t.trait_(pv(fin), pv(depart), 2.2, NOIR, 1.0, Some((10.0, 6.0)));
    let virage = [depart[0] + perp[0] * 2500.0, depart[1] + perp[1] * 2500.0];
    t.trait_(pv(depart), pv(virage), 2.2, NOIR, 1.0, Some((10.0, 6.0)));
    t.trait_(pv(virage), pv(crate::instruments::VOR_NE), 2.2, NOIR, 1.0, Some((10.0, 6.0)));
    // Attente sur BZ : hippodrome, rapprochement vers l'ouest (axe 232°), virages à gauche.
    let v = crate::instruments::VOR_NE;
    let ax = [-(c.cos()), -(c.sin())];
    let l = 1.0 * M_PAR_NM * 2.0;
    let r = 1600.0;
    let p1 = v;
    let p2 = [v[0] - ax[0] * l, v[1] - ax[1] * l];
    let p3 = [p2[0] + perp[0] * 2.0 * r, p2[1] + perp[1] * 2.0 * r];
    let p4 = [v[0] + perp[0] * 2.0 * r, v[1] + perp[1] * 2.0 * r];
    for (p, q) in [(p1, p2), (p3, p4)] {
        t.trait_(pv(p), pv(q), 1.8, NOIR, 1.0, None);
    }
    for (centre, debut) in [([(p2[0] + p3[0]) / 2.0, (p2[1] + p3[1]) / 2.0], p2), ([(p1[0] + p4[0]) / 2.0, (p1[1] + p4[1]) / 2.0], p4)] {
        let rr = pv(debut).distance(pv(centre));
        let cc = pv(centre);
        let a0 = (pv(debut) - cc).to_angle();
        for k in 0..24 {
            let (u0, u1) = (a0 + std::f32::consts::PI * k as f32 / 24.0, a0 + std::f32::consts::PI * (k + 1) as f32 / 24.0);
            t.trait_(cc + Vec2::from_angle(u0) * rr, cc + Vec2::from_angle(u1) * rr, 1.8, NOIR, 1.0, None);
        }
    }
    // Barre d'échelle 0 – 5 NM.
    let nm = M_PAR_NM / m;
    for i in 0..5 {
        let col = if i % 2 == 0 { NOIR } else { [1.0; 3] };
        let y = Y_PROFIL - 20.0;
        t.trait_(Vec2::new(30.0 + i as f32 * nm, y), Vec2::new(30.0 + (i + 1) as f32 * nm, y), 5.0, col, 1.0, None);
    }
    cadre(&mut t, 30.0, Y_PROFIL - 23.0, 30.0 + 5.0 * nm, Y_PROFIL - 17.0, 1.0);

    // ---- Profil. ----
    let sol = pp(13.0, elev_ft()).y;
    t.trait_(Vec2::new(40.0, sol), Vec2::new(wf - 40.0, sol), 1.5, GRIS, 1.0, None);
    t.remplir(&[vec![pp(0.0, elev_ft()), pp(-0.95, elev_ft()), pp(-0.95, elev_ft() - 60.0), pp(0.0, elev_ft() - 60.0)]], NOIR, 1.0);
    let [(_, _, d_iaf, a_iaf), (_, _, d_if, a_if), (_, _, d_fap, a_fap)] = reperes();
    t.trait_(pp(d_iaf, a_iaf), pp(d_if, a_if), 2.6, NOIR, 1.0, None);
    t.trait_(pp(d_if, a_if), pp(d_fap, a_fap), 2.6, NOIR, 1.0, None);
    t.trait_(pp(d_fap, a_fap), pp(0.0, altitude_glide_ft(0.0)), 3.2, NOIR, 1.0, None);
    // LOC seul : palier à la MDA (tireté).
    t.trait_(pp(d_fap, mda_loc_ft()), pp(0.0, mda_loc_ft()), 1.6, GRIS, 1.0, Some((8.0, 5.0)));
    // Approche interrompue : flèche de remontée.
    t.trait_(pp(0.0, da_ft()), pp(-0.9, 1600.0), 2.0, NOIR, 1.0, Some((8.0, 5.0)));
    for (_, _, d, a) in reperes() {
        t.trait_(pp(d, a), Vec2::new(pp(d, a).x, sol), 1.0, GRIS, 1.0, Some((4.0, 4.0)));
        t.triangle(pp(d, a) - Vec2::new(0.0, 14.0), 6.0, NOIR, true);
    }
    let pndb = pp(NDB_M / M_PAR_NM, altitude_glide_ft(NDB_M / M_PAR_NM));
    t.trait_(pndb, Vec2::new(pndb.x, sol), 1.0, [0.55, 0.03, 0.38], 1.0, Some((4.0, 4.0)));

    // ---- Tableaux du bas : vitesses sol et minimums. ----
    let y2 = Y_TABLES + 90.0;
    t.trait_(Vec2::new(2.0, y2), Vec2::new(wf - 2.0, y2), 1.6, NOIR, 1.0, None);
    for k in 0..7 {
        let x = 200.0 + k as f32 * 110.0;
        t.trait_(Vec2::new(x, Y_TABLES), Vec2::new(x, y2), 1.0, NOIR, 1.0, None);
    }
    for k in 0..5 {
        let x = 200.0 + k as f32 * 200.0;
        t.trait_(Vec2::new(x, y2), Vec2::new(x, H as f32 - 2.0), 1.0, NOIR, 1.0, None);
    }
    t.octets()
}

/// Relief le plus haut par maille de 4 km de la vue en plan : (nord, est, ft).
pub(crate) fn points_cotes() -> Vec<(f32, f32, f32)> {
    let mut v = Vec::new();
    let pas = 4000.0;
    let mut n = PLAN.n0 + pas / 2.0;
    while n < PLAN.n1 {
        let mut e = PLAN.e0 + pas / 2.0;
        while e < PLAN.e1 {
            let mut best = (n, e, f32::MIN);
            for i in 0..8 {
                for j in 0..8 {
                    let (nn, ee) = (n - pas / 2.0 + i as f32 * pas / 8.0, e - pas / 2.0 + j as f32 * pas / 8.0);
                    if crate::region::shore_distance(nn, ee) < 0.0 {
                        continue;
                    }
                    let h = crate::world::terrain_height(nn, ee);
                    if h > best.2 {
                        best = (nn, ee, h);
                    }
                }
            }
            if best.2 > f32::MIN {
                v.push((best.0, best.1, (best.2 * FT_PAR_M).round()));
            }
            e += pas;
        }
        n += pas;
    }
    // Seulement les points marquants : les 9 plus hauts.
    v.sort_by(|a, b| b.2.total_cmp(&a.2));
    v.truncate(9);
    v
}

/// Textes de la carte (positions en fraction de l'image).
pub(crate) fn etiquettes() -> Vec<Etiquette> {
    let (wf, hf) = (W as f32, H as f32);
    let mut v = Vec::new();
    macro_rules! px {
        ($x:expr, $y:expr, $t:expr, $s:expr $(,)?) => {
            v.push(Etiquette { pos: Vec2::new($x / wf, $y / hf), texte: $t, style: $s })
        };
    }
    let e = elev_ft();
    let [(n_iaf, _, d_iaf, a_iaf), (n_if, _, d_if, a_if), (n_fap, _, d_fap, a_fap)] = reperes();
    // Titre.
    px!(14.0, 10.0, format!("{}\n{}", crate::region::r().oaci, crate::region::r().atis_entete().to_uppercase()), Style::PlaqueTitre);
    px!(wf - 330.0, 10.0, format!("ILS Z  RWY {}\nCONGO · carte du jeu", crate::aerodrome::Piste::P05.numero()), Style::PlaqueTitre);
    // Fréquences.
    for (x, t) in [
        (12.0, "BRAZZAVILLE Approach\n127.1  128.9"),
        (262.0, "BRAZZAVILLE Tour\n118.7  121.1"),
        (512.0, "Sol\n121.9"),
        (762.0, "Urgence\n121.5"),
    ] {
        px!(x, Y_FREQ + 10.0, t.into(), Style::Plaque);
    }
    // Ligne d'information.
    px!(12.0, Y_INFO + 8.0, "LOC  IBZ\n110.30".into(), Style::PlaqueGras);
    px!(182.0, Y_INFO + 8.0, format!("Axe final\n{:03.0}°", axe_final()), Style::PlaqueGras);
    px!(342.0, Y_INFO + 8.0, format!("GS {n_fap}\n{a_fap:.0}' ({:.0}')", a_fap - e), Style::PlaqueGras);
    px!(532.0, Y_INFO + 8.0, "ILS DA(H)\nvoir minimums".into(), Style::Plaque);
    px!(712.0, Y_INFO + 8.0, format!("Alt. terrain {e:.0}'\nTDZE {e:.0}'"), Style::Plaque);
    px!(wf - 128.0, Y_INFO + 30.0, format!("{MSA_FT:.0}'"), Style::PlaqueGras);
    px!(wf - 150.0, Y_INFO + 86.0, "MSA 25 NM BZ".into(), Style::Plaque);
    // Approche interrompue et notes.
    px!(
        12.0,
        Y_MISSED + 8.0,
        format!(
            "APPROCHE INTERROMPUE : monter dans l'axe {:03.0}° jusqu'à 1600', virer à GAUCHE\nvers BZ en montée vers 3500' ; attente sur BZ (rapprochement {:03.0}°, virages à gauche).\nCalage : hPa · Altitude de transition : 4000' · Niveau de transition : par l'ATC.\nVitesses : approche initiale 100 kt max · finale 70 kt (PI 01) · TCH {:.0}'.",
            axe_final(),
            (axe_final() + 180.0) % 360.0,
            tch_ft()
        ),
        Style::Plaque,
    );
    // Vue en plan.
    let lab = |p: [f32; 2], dx: f32, dy: f32| {
        let q = pv(p);
        (q.x + dx, q.y + dy)
    };
    macro_rules! plan {
        ($p:expr, $dx:expr, $dy:expr, $t:expr, $s:expr $(,)?) => {{
            let (x, y) = lab($p, $dx, $dy);
            v.push(Etiquette { pos: Vec2::new(x / wf, y / hf), texte: $t, style: $s });
        }};
    }
    plan!(sur_axe(d_iaf * M_PAR_NM), 12.0, -10.0, format!("{n_iaf}  (IAF)\nD{d_iaf:.1}  {a_iaf:.0}'"), Style::PlaqueGras);
    plan!(sur_axe(d_if * M_PAR_NM), 12.0, -10.0, format!("{n_if}  (IF)\nD{d_if:.1}  {a_if:.0}'"), Style::PlaqueGras);
    plan!(sur_axe(d_fap * M_PAR_NM), 12.0, -10.0, format!("{n_fap}  (FAP)\nD{d_fap:.1}  {a_fap:.0}'"), Style::PlaqueGras);
    plan!(sur_axe(NDB_M), -120.0, 6.0, "NDB  BV 345".into(), Style::Plaque);
    plan!(crate::instruments::VOR_NE, 18.0, -18.0, "VOR-DME BZ 113.1\nCH 78X".into(), Style::Plaque);
    plan!(sur_axe(5.5 * M_PAR_NM), -150.0, 24.0, format!("{:03.0}°  ILS IBZ 110.30", axe_final()), Style::PlaqueTitre);
    plan!(sur_axe(-rwy_len() - 2500.0), -40.0, -40.0, "Interrompue\n1600'".into(), Style::Plaque);
    for (n, ee, ft) in points_cotes() {
        plan!([n, ee], 4.0, -6.0, format!("{ft:.0}"), Style::PlaquePetit);
    }
    px!(30.0, Y_PROFIL - 44.0, "0                         5 NM".into(), Style::PlaquePetit);
    px!(wf - 430.0, Y_PLAN + 8.0, "Directions magnétiques · altitudes en pieds QNH".into(), Style::PlaquePetit);
    // Profil.
    let pt = |d: f32, a: f32| pp(d, a);
    for (n, role, d, a) in reperes() {
        let q = pt(d, a);
        px!(q.x - 30.0, q.y - 52.0, format!("{n} ({role})\nD{d:.1}  {a:.0}'"), Style::PlaquePetit);
    }
    let q = pt(NDB_M / M_PAR_NM, altitude_glide_ft(NDB_M / M_PAR_NM));
    px!(q.x - 20.0, q.y + 6.0, format!("BV\n{:.0}'", altitude_glide_ft(NDB_M / M_PAR_NM)), Style::PlaquePetit);
    let q = pt(2.0, mda_loc_ft());
    px!(q.x, q.y + 4.0, format!("LOC seul : MDA {:.0}'", mda_loc_ft()), Style::PlaquePetit);
    let q = pt(0.0, elev_ft());
    px!(q.x - 30.0, q.y + 8.0, format!("TCH {:.0}'", tch_ft()), Style::PlaquePetit);
    px!(q.x + 40.0, q.y - 40.0, format!("RWY {}\n{e:.0}'", crate::aerodrome::Piste::P05.numero()), Style::PlaquePetit);
    px!(pt(6.5, a_if).x, pt(6.5, a_if).y - 22.0, format!("{:03.0}°", axe_final()), Style::PlaqueGras);
    px!(pt(2.6, altitude_glide_ft(2.6)).x, pt(2.6, altitude_glide_ft(2.6)).y - 26.0, format!("GS {:.2}°", GS_DEG), Style::PlaquePetit);
    // Distances / altitudes sur le plan de descente.
    let mut ligne = String::from("Distance au seuil   ");
    let mut alts = String::from("Altitude (GS)        ");
    for d in [4.0_f32, 3.0, 2.0, 1.0] {
        ligne += &format!("D{d:.1}       ");
        alts += &format!("{:.0}'      ", altitude_glide_ft(d));
    }
    px!(60.0, Y_PROFIL + 8.0, format!("{ligne}\n{alts}"), Style::PlaquePetit);
    // Tableau des vitesses.
    px!(12.0, Y_TABLES + 10.0, format!("Vitesse sol (kt)\nTaux GS {:.2}° (ft/min)\n{n_fap} → seuil (min:s)", GS_DEG), Style::Plaque);
    for (k, gs) in [70.0_f32, 90.0, 100.0, 120.0, 140.0, 160.0].iter().enumerate() {
        let s = (d_fap / gs * 3600.0).round() as i32;
        px!(210.0 + k as f32 * 110.0, Y_TABLES + 10.0, format!("{gs:.0}\n{:.0}\n{}:{:02}", vario_ft_min(*gs), s / 60, s % 60), Style::Plaque);
    }
    // Minimums.
    let y2 = Y_TABLES + 100.0;
    px!(12.0, y2, "MINIMUMS\n\nCatégorie A\nCatégorie B\nCatégorie C\nCatégorie D".into(), Style::PlaqueGras);
    px!(212.0, y2, format!("ILS\nDA(H) {:.0}' ({:.0}')\nRVR 550 m\nRVR 550 m\nRVR 550 m\nRVR 550 m", da_ft(), da_ft() - e), Style::Plaque);
    px!(412.0, y2, format!("LOC (GS hors service)\nMDA(H) {:.0}' ({:.0}')\n1500 m\n1500 m\n2400 m\n3600 m", mda_loc_ft(), mda_loc_ft() - e), Style::Plaque);
    px!(612.0, y2, format!("INDIRECTE (MDA, visi)\n\n{:.0}'  1500 m\n{:.0}'  1600 m\n{:.0}'  2400 m\n{:.0}'  3600 m", arrondi(e + 600.0), arrondi(e + 650.0), arrondi(e + 800.0), arrondi(e + 900.0)), Style::Plaque);
    px!(812.0, y2, "Procédure et\nminimums du jeu,\ncalculés sur l'ILS\nsimulé : ne pas\nutiliser pour\nun vol réel.".into(), Style::PlaqueAlerte);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_de_descente_coherent() {
        // Au seuil : hauteur de franchissement ≈ 400 m × tan 3° ≈ 69 ft.
        assert!((tch_ft() - 69.0).abs() < 2.0, "{}", tch_ft());
        // Le FAP est là où le plan passe 2 500 ft, aller-retour exact.
        let d = distance_glide_nm(FAP_FT);
        assert!((altitude_glide_ft(d) - FAP_FT).abs() < 0.5 && d > 4.0 && d < 4.6, "{d}");
        // Au NDB (5,5 km) : ≈ 2 060 ft, comme le simulateur.
        let a = altitude_glide_ft(5500.0 / 1852.0);
        assert!((a - 2061.0).abs() < 15.0, "{a}");
        // 3° : 531 ft/min à 100 kt (règle « vitesse × 5 »).
        assert!((vario_ft_min(100.0) - 531.0).abs() < 2.0);
        // Axe final magnétique : 050° vrai + 2° W.
        assert_eq!(axe_final(), 52.0);
        assert!(da_ft() > elev_ft() + 190.0 && mda_loc_ft() > da_ft());
    }

    #[test]
    fn carte_dessinee() {
        let img = carte_ils();
        assert_eq!(img.len(), (W * H * 4) as usize);
        assert!(etiquettes().len() > 20);
        assert!(!points_cotes().is_empty());
    }
}
