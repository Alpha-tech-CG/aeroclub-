//! Faces, aiguilles, roses et fenêtres des instruments, peintes une fois au
//! démarrage (`dessin::Toile`). Dessins originaux d'après l'aspect des
//! instruments d'un C172 « six-pack » (graduations et arcs du C172S POH) ;
//! aucune image réelle n'est reprise.
//!
//! Toutes les cotes en unités du tableau (1 unité = 1 px de `PANEL_W`),
//! cadran de rayon `R` (= `DIAL_R`, face d'un instrument 3 1/8").

use super::dessin::*;
use bevy::prelude::*;

/// Pixels de texture par unité (= suréchantillonnage de la texture du tableau).
pub(crate) const ECH: f32 = super::PANEL_SCALE;
pub(crate) const R: f32 = super::DIAL_R;
/// Demi-côté des toiles d'un grand cadran (face + lunette peinte).
pub(crate) const DEMI: f32 = R + 7.0;

// --- Palette (laque mate des cadrans, peintures un peu jaunies). ---
pub(crate) const NOIR: Coul = rgb(0.055, 0.055, 0.060);
pub(crate) const BLANC: Coul = rgb(0.94, 0.94, 0.91);
pub(crate) const GRIS: Coul = rgb(0.62, 0.63, 0.63);
pub(crate) const VERT: Coul = rgb(0.10, 0.68, 0.27);
pub(crate) const JAUNE: Coul = rgb(0.98, 0.80, 0.12);
pub(crate) const ROUGE: Coul = rgb(0.86, 0.13, 0.10);
pub(crate) const ORANGE: Coul = rgb(0.98, 0.52, 0.10);
const LUNETTE: Coul = rgb(0.035, 0.035, 0.040);

// ---------------------------------------------------------------------------
// Échelles (angles d'aiguille : 0 = midi, > 0 = sens trigonométrique).
// ---------------------------------------------------------------------------

/// Interpolation linéaire dans une table croissante (x, y).
fn table(t: &[(f32, f32)], x: f32) -> f32 {
    if x <= t[0].0 {
        return t[0].1;
    }
    for w in t.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    t[t.len() - 1].1
}

/// Anémomètre : échelle non linéaire (basses vitesses plus étalées), 40 kt
/// vers 1 h, 100 kt en bas, 200 kt vers 11 h ; butée à midi.
pub(crate) fn asi_phi(kt: f32) -> f32 {
    const T: [(f32, f32); 11] = [(0.0, 0.0), (30.0, 22.0), (40.0, 40.0), (60.0, 82.0), (80.0, 124.0), (100.0, 165.0), (120.0, 204.0), (140.0, 242.0), (160.0, 278.0), (180.0, 310.0), (200.0, 338.0)];
    -table(&T, kt).to_radians()
}

/// Variomètre : 0 à 9 h, montée vers le haut (sens horaire), ±2 000 ft/min
/// vers 3 h ; les 1 000 premiers pieds sont plus étalés.
pub(crate) fn vsi_phi(fpm: f32) -> f32 {
    const T: [(f32, f32); 5] = [(0.0, 0.0), (500.0, 48.0), (1000.0, 93.0), (1500.0, 135.0), (2000.0, 170.0)];
    let d = table(&T, fpm.abs()) * fpm.signum();
    (90.0 - d).to_radians()
}

/// Compte-tours : 0 vers 7 h, 3 500 tr/min vers 5 h (300°).
pub(crate) fn rpm_phi(rpm: f32) -> f32 {
    (1.0 - 2.0 * (rpm / 3500.0).clamp(0.0, 1.0)) * 150.0_f32.to_radians()
}

/// Jauge double : f ∈ [0, 1], moitié gauche (0) de 7 h 30 à 10 h 30,
/// moitié droite (1) symétrique.
pub(crate) fn demi_phi(side: usize, f: f32) -> f32 {
    let a = (135.0 - 90.0 * f.clamp(0.0, 1.0)).to_radians();
    if side == 0 { a } else { -a }
}

// ---------------------------------------------------------------------------
// Briques communes.
// ---------------------------------------------------------------------------

/// Face noire mate (léger dégradé : plus claire au centre, comme sous la
/// lumière de la verrière) et lunette peinte (vue extérieure ; en cockpit la
/// lunette 3D la recouvre).
pub(crate) fn face(r: f32, demi: f32) -> Toile {
    let mut t = Toile::carree(demi, ECH);
    t.anneau_f(Vec2::ZERO, r - 0.5, demi - 0.6, |p| {
        let k = 0.5 + 0.5 * (p.y - p.x * 0.3) / demi;
        melange(LUNETTE, rgb(0.16, 0.16, 0.17), k * 0.6)
    });
    t.disque_f(Vec2::ZERO, r, |p| {
        let k = 1.0 - (p.length() / r).powi(2);
        melange(NOIR, rgb(0.085, 0.085, 0.09), k)
    });
    t
}

/// Graduations régulières le long d'une échelle `phi(v)`.
fn graduer(t: &mut Toile, phi: impl Fn(f32) -> f32, v0: f32, v1: f32, pas: f32, r_ext: f32, long: f32, larg: f32, coul: Coul) {
    let n = ((v1 - v0) / pas).round() as i32;
    for k in 0..=n {
        let v = v0 + k as f32 * pas;
        t.grad(phi(v), r_ext - long, r_ext, larg, coul);
    }
}

/// Aiguille effilée blanche, pointe vers le haut, axe au centre de la toile.
/// `l` longueur, `larg` largeur à la base, `queue` contrepoids.
pub(crate) fn aiguille(l: f32, larg: f32, queue: f32, coul: Coul, moyeu: f32) -> Toile {
    let mut t = Toile::carree(l + 2.0, ECH);
    let w = larg / 2.0;
    // Contrepoids (plus large, arrondi).
    if queue > 0.0 {
        t.capsule(Vec2::new(0.0, -queue), Vec2::ZERO, larg * 1.25, rgb(0.10, 0.10, 0.11));
    }
    t.poly(&[Vec2::new(-w, 0.0), Vec2::new(w, 0.0), Vec2::new(w * 0.55, l - 3.0 * larg), Vec2::new(0.0, l), Vec2::new(-w * 0.55, l - 3.0 * larg)], coul);
    // Arête légèrement plus sombre d'un côté : l'aiguille est pliée en V.
    t.poly(&[Vec2::new(0.0, 0.0), Vec2::new(w, 0.0), Vec2::new(w * 0.55, l - 3.0 * larg), Vec2::new(0.0, l)], alpha(rgb(0.0, 0.0, 0.0), 0.10));
    if moyeu > 0.0 {
        moyeu_peint(&mut t, moyeu);
    }
    t
}

/// Moyeu noir à capuchon gris (vis de l'axe).
fn moyeu_peint(t: &mut Toile, r: f32) {
    t.disque(Vec2::ZERO, r, rgb(0.08, 0.08, 0.085));
    t.disque_f(Vec2::ZERO, r * 0.45, |p| melange(rgb(0.55, 0.55, 0.57), rgb(0.25, 0.25, 0.27), (p.y + p.x) / (r * 0.9) + 0.5));
}

/// Ombre portée floue d'une aiguille (même forme, noire, adoucie).
pub(crate) fn ombre_aiguille(l: f32, larg: f32, queue: f32) -> Toile {
    let mut t = Toile::carree(l + 4.0, ECH);
    let w = larg / 2.0 + 1.2;
    let pts = [Vec2::new(-w, -queue), Vec2::new(w, -queue), Vec2::new(w * 0.6, l - 3.0 * larg), Vec2::new(0.0, l + 1.0), Vec2::new(-w * 0.6, l - 3.0 * larg)];
    for k in 0..3 {
        let e = k as f32 * 0.7;
        let p: Vec<Vec2> = pts.iter().map(|q| *q + q.normalize_or_zero() * e).collect();
        t.poly(&p, [0.0, 0.0, 0.0, 0.16]);
    }
    t
}

// ---------------------------------------------------------------------------
// Anémomètre (KIAS, C172S : arc blanc 33–85, vert 48–129, jaune 129–163,
// trait rouge 163 ; échelle intérieure en MPH).
// ---------------------------------------------------------------------------
pub(crate) fn anemometre() -> Toile {
    let mut t = face(R, DEMI);
    // Arcs : blanc à l'intérieur, vert et jaune à l'extérieur, comme sur le vrai.
    t.arc(R - 17.0, R - 12.5, asi_phi(33.0), asi_phi(85.0), BLANC);
    t.arc(R - 11.5, R - 3.0, asi_phi(48.0), asi_phi(129.0), VERT);
    t.arc(R - 11.5, R - 3.0, asi_phi(129.0), asi_phi(163.0), JAUNE);
    graduer(&mut t, asi_phi, 40.0, 200.0, 5.0, R - 2.0, 6.0, 1.3, BLANC);
    graduer(&mut t, asi_phi, 40.0, 200.0, 10.0, R - 2.0, 11.0, 2.4, BLANC);
    t.grad(asi_phi(163.0), R - 18.0, R - 1.5, 2.8, ROUGE);
    for k in (40..=200).step_by(20) {
        t.chiffre(&k.to_string(), asi_phi(k as f32), R - 24.0, 13.0, BLANC);
    }
    // Échelle intérieure en MPH (petits chiffres gris).
    let mph = |m: f32| asi_phi(m * 0.869);
    for m in (40..=220).step_by(10) {
        let big = m % 20 == 0;
        t.grad(mph(m as f32), R - 38.0, R - if big { 33.0 } else { 35.5 }, 1.0, GRIS);
        if m % 40 == 0 && (80..=200).contains(&m) {
            t.chiffre(&m.to_string(), mph(m as f32), R - 44.0, 5.6, GRIS);
        }
    }
    t.texte_ex("AIRSPEED", Vec2::new(0.0, 18.0), 6.2, 0.0, Ancre::Centre, 1.0, 0.5, BLANC);
    t.texte_ex("KNOTS", Vec2::new(0.0, 10.0), 7.0, 0.0, Ancre::Centre, 1.0, 0.6, BLANC);
    t.texte_ex("MPH", Vec2::new(0.0, -14.0), 5.0, 0.0, Ancre::Centre, 1.0, 0.4, GRIS);
    t
}

// ---------------------------------------------------------------------------
// Horizon artificiel : sphère (ciel / sol, échelle de tangage), couronne
// d'inclinaison avec index « ciel », repères fixes, maquette sur pied.
// ---------------------------------------------------------------------------

/// Pixels par degré de tangage sur la sphère.
pub(crate) const PX_DEG: f32 = 2.0;
/// Demi-hauteur de la sphère peinte (le décalage de tangage est limité à 0,9 R).
pub(crate) const SPHERE_DEMI_H: f32 = R * 1.95;
pub(crate) const SPHERE_DEMI_L: f32 = R + 4.0;
pub(crate) const CIEL_HAUT: Coul = rgb(0.11, 0.33, 0.64);
pub(crate) const CIEL_BAS: Coul = rgb(0.45, 0.68, 0.90);
pub(crate) const SOL_HAUT: Coul = rgb(0.38, 0.27, 0.16);
pub(crate) const SOL_BAS: Coul = rgb(0.20, 0.14, 0.08);

pub(crate) fn sphere_horizon() -> Toile {
    let mut t = Toile::new(SPHERE_DEMI_L, SPHERE_DEMI_H, ECH);
    t.fond(|p| {
        if p.y >= 0.0 {
            melange(CIEL_BAS, CIEL_HAUT, (p.y / (R * 1.1)).powf(0.7))
        } else {
            melange(SOL_HAUT, SOL_BAS, (-p.y / (R * 1.1)).powf(0.8))
        }
    });
    // Lignes de fuite du sol (perspective d'une piste vers l'horizon).
    for a in [12.0_f32, 30.0, 55.0] {
        for s in [-1.0_f32, 1.0] {
            let d = Vec2::new(s * a.to_radians().sin(), -a.to_radians().cos());
            t.trait_(Vec2::ZERO, d * R * 1.6, 1.1, alpha(BLANC, 0.75));
        }
    }
    // Ligne d'horizon.
    t.trait_(Vec2::new(-SPHERE_DEMI_L, 0.0), Vec2::new(SPHERE_DEMI_L, 0.0), 1.8, BLANC);
    // Échelle de tangage : 5, 10, 15, 20° en haut ; 10 et 20° en bas.
    for deg in [5.0_f32, 10.0, 15.0, 20.0, -10.0, -20.0] {
        let y = deg * PX_DEG;
        let demi = if (deg.abs() as i32) % 10 == 0 { 15.0 } else { 7.0 };
        t.trait_(Vec2::new(-demi, y), Vec2::new(demi, y), 1.3, BLANC);
        if demi > 10.0 {
            for s in [-1.0_f32, 1.0] {
                t.texte_etroit(&format!("{}", deg.abs() as i32), Vec2::new(s * (demi + 7.0), y), 6.5, 0.0, BLANC);
            }
        }
    }
    t
}

/// Couronne d'inclinaison (tourne avec l'horizon) : demi-couronnes ciel et
/// sol, index « ciel » (triangle orange) en haut.
pub(crate) fn couronne_horizon() -> Toile {
    let mut t = Toile::carree(R, ECH);
    let r0 = R * 0.80;
    t.anneau_f(Vec2::ZERO, r0, R, |p| if p.y >= 0.0 { melange(rgb(0.16, 0.40, 0.72), CIEL_HAUT, 0.3) } else { rgb(0.17, 0.12, 0.07) });
    t.trait_(Vec2::new(-R, 0.0), Vec2::new(-r0, 0.0), 1.8, BLANC);
    t.trait_(Vec2::new(r0, 0.0), Vec2::new(R, 0.0), 1.8, BLANC);
    // Index « ciel » : pointe vers le haut, sur le bord intérieur de la couronne.
    t.poly(&[Vec2::new(0.0, R - 3.0), Vec2::new(-5.5, r0 + 0.5), Vec2::new(5.5, r0 + 0.5)], ORANGE);
    // Ombre intérieure : la couronne est en avant de la sphère.
    t.anneau_f(Vec2::ZERO, r0 - 3.0, r0, |p| [0.0, 0.0, 0.0, 0.35 * (1.0 - (r0 - p.length()) / 3.0)]);
    t
}

/// Éléments fixes de l'horizon : repères d'inclinaison (10, 20, 30, 45, 60,
/// 90°) en haut, maquette orange sur son pied, plaque du bas.
pub(crate) fn fixe_horizon() -> Toile {
    let mut t = Toile::carree(R, ECH);
    for deg in [10.0_f32, 20.0, 30.0, 45.0, 60.0, 90.0] {
        for s in [-1.0_f32, 1.0] {
            let phi = (s * deg).to_radians();
            match deg as i32 {
                45 => {
                    let c = dir(phi);
                    let n = Vec2::new(-c.y, c.x);
                    t.poly(&[c * (R - 9.5), c * (R - 2.0) + n * 3.2, c * (R - 2.0) - n * 3.2], BLANC);
                }
                10 | 20 => t.grad(phi, R - 8.0, R - 1.5, 1.6, BLANC),
                _ => t.grad(phi, R - 12.5, R - 1.5, 2.4, BLANC),
            }
        }
    }
    // Repère zéro : triangle creux (deux côtés).
    t.trait_(Vec2::new(-4.5, R - 2.0), Vec2::new(0.0, R - 10.0), 1.4, BLANC);
    t.trait_(Vec2::new(4.5, R - 2.0), Vec2::new(0.0, R - 10.0), 1.4, BLANC);
    // Plaque du bas (avec le bouton de réglage de la maquette).
    t.poly_f(&[Vec2::new(-15.0, -R), Vec2::new(15.0, -R), Vec2::new(11.0, -R * 0.62), Vec2::new(-11.0, -R * 0.62)], |p| melange(rgb(0.10, 0.10, 0.11), rgb(0.20, 0.20, 0.22), (p.y + R) / (R * 0.4)));
    t.texte_ex("ATTITUDE", Vec2::new(0.0, -R * 0.76), 4.6, 0.0, Ancre::Centre, 1.0, 0.4, GRIS);
    // Pied de la maquette (en V) et maquette.
    let ombre = alpha(rgb(0.0, 0.0, 0.0), 0.35);
    for (dx, dy, c) in [(1.2, -1.6, ombre), (0.0, 0.0, ORANGE)] {
        let o = Vec2::new(dx, dy);
        t.poly(&[o + Vec2::new(-1.6, -R * 0.62), o + Vec2::new(1.6, -R * 0.62), o + Vec2::new(1.2, -3.0), o + Vec2::new(-1.2, -3.0)], c);
        for s in [-1.0_f32, 1.0] {
            t.poly(&[o + Vec2::new(s * 8.0, -1.8), o + Vec2::new(s * 36.0, -1.8), o + Vec2::new(s * 36.0, 1.8), o + Vec2::new(s * 8.0, 1.8)], c);
            t.poly(&[o + Vec2::new(s * 8.0, 1.8), o + Vec2::new(s * 11.0, 1.8), o + Vec2::new(s * 11.0, -7.0), o + Vec2::new(s * 8.0, -7.0)], c);
            t.trait_(o + Vec2::new(s * 2.0, -2.0), o + Vec2::new(s * 9.5, -7.0), 2.0, c);
        }
        t.disque(o, 3.0, c);
    }
    t
}

// ---------------------------------------------------------------------------
// Altimètre : 0–9 (100 ft / graduation de 20 ft), trois aiguilles, fenêtre
// de calage à 3 h (tambour en hPa), secteur hachuré sous 10 000 ft.
// ---------------------------------------------------------------------------
pub(crate) const KOLLSMAN_C: Vec2 = Vec2::new(22.5, 0.0);
pub(crate) const KOLLSMAN_DEMI: Vec2 = Vec2::new(10.5, 12.0);
/// Unités de tambour par hPa.
pub(crate) const KOLLSMAN_PAS: f32 = 8.5;
pub(crate) const KOLLSMAN_MIN: f32 = 940.0;
pub(crate) const KOLLSMAN_MAX: f32 = 1060.0;

pub(crate) fn altimetre() -> Toile {
    use std::f32::consts::TAU;
    let mut t = face(R, DEMI);
    for i in 0..50 {
        let phi = -(i as f32) / 50.0 * TAU;
        if i % 5 == 0 {
            t.grad(phi, R - 11.0, R - 1.5, 2.6, BLANC);
            t.chiffre(&(i / 5).to_string(), phi, R - 22.0, 16.0, BLANC);
        } else {
            t.grad(phi, R - 7.0, R - 1.5, 1.3, BLANC);
        }
    }
    t.texte_ex("ALT", Vec2::new(-20.0, 14.0), 8.5, 0.0, Ancre::Centre, 1.0, 0.6, BLANC);
    t.texte_ex("100 FEET", Vec2::new(0.0, 27.0), 4.8, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t.texte_ex("CALIBRATED TO", Vec2::new(-20.0, 2.0), 3.6, 0.0, Ancre::Centre, 1.0, 0.2, GRIS);
    t.texte_ex("20,000 FEET", Vec2::new(-20.0, -3.0), 3.6, 0.0, Ancre::Centre, 1.0, 0.2, GRIS);
    t.texte_ex("hPa", KOLLSMAN_C + Vec2::new(0.0, -KOLLSMAN_DEMI.y - 4.0), 4.0, 0.0, Ancre::Centre, 1.0, 0.2, GRIS);
    // Fenêtre de calage : cadre creux (le tambour est posé dedans).
    t.rect_arrondi(KOLLSMAN_C, KOLLSMAN_DEMI + 1.6, 1.8, rgb(0.02, 0.02, 0.025));
    // Secteur hachuré (fenêtre « basse altitude », visible sous 10 000 ft).
    let (c0, r0, r1) = (Vec2::new(0.0, 0.0), 21.0, 33.0);
    let (a0, a1) = (-145.0_f32.to_radians(), -205.0_f32.to_radians());
    t.arc(r0, r1, a0, a1, BLANC);
    for k in -8..8 {
        // Bandes noires obliques.
        let x = k as f32 * 4.6;
        let a = Vec2::new(x - 10.0, -40.0);
        let b = Vec2::new(x + 10.0, -14.0);
        t.forme(a.min(b) - 3.0, a.max(b) + 3.0, |p| {
            let ab = b - a;
            let tt = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            let d_band = p.distance(a + ab * tt) - 1.15;
            let d = (p - c0).length();
            let mut ang = (-p.x).atan2(p.y);
            if ang > 0.0 {
                ang -= std::f32::consts::TAU;
            }
            let da = ((a1 - ang).max(ang - a0)) * d;
            d_band.max(r0 - d).max(d - r1).max(da)
        }, |_| NOIR);
    }
    t
}

/// Tambour de calage (hPa) : bande verticale, chiffres tous les 5 hPa.
pub(crate) fn tambour_kollsman() -> Toile {
    let demi_h = (KOLLSMAN_MAX - KOLLSMAN_MIN) / 2.0 * KOLLSMAN_PAS + KOLLSMAN_DEMI.y;
    let mut t = Toile::new(KOLLSMAN_DEMI.x, demi_h, ECH);
    t.fond(|_| rgb(0.07, 0.07, 0.075));
    let mil = (KOLLSMAN_MIN + KOLLSMAN_MAX) / 2.0;
    for h in (KOLLSMAN_MIN as i32)..=(KOLLSMAN_MAX as i32) {
        // Valeurs croissantes vers le BAS : on tourne le bouton, le chiffre monte.
        let y = -(h as f32 - mil) * KOLLSMAN_PAS;
        let x1 = KOLLSMAN_DEMI.x;
        t.trait_(Vec2::new(x1 - 3.0, y), Vec2::new(x1, y), 0.9, BLANC);
        t.trait_(Vec2::new(x1 - 1.6, y + KOLLSMAN_PAS / 2.0), Vec2::new(x1, y + KOLLSMAN_PAS / 2.0), 0.6, GRIS);
        t.texte_ex(&h.to_string(), Vec2::new(-1.5, y), 6.4, 0.0, Ancre::Centre, 0.82, -0.1, BLANC);
    }
    t
}

/// Ombrage fixe de la fenêtre de calage (tambour cylindrique) et index.
pub(crate) fn vitre_kollsman() -> Toile {
    let mut t = Toile::new(KOLLSMAN_DEMI.x, KOLLSMAN_DEMI.y, ECH);
    let h = KOLLSMAN_DEMI.y;
    t.fond(|p| [0.0, 0.0, 0.0, 0.75 * ((p.y.abs() / h).powi(3))]);
    // Index : petit triangle blanc à gauche.
    t.poly(&[Vec2::new(-KOLLSMAN_DEMI.x, 2.2), Vec2::new(-KOLLSMAN_DEMI.x + 3.2, 0.0), Vec2::new(-KOLLSMAN_DEMI.x, -2.2)], ORANGE);
    t.trait_(Vec2::new(KOLLSMAN_DEMI.x - 5.0, 0.0), Vec2::new(KOLLSMAN_DEMI.x, 0.0), 0.8, ORANGE);
    t
}

/// Aiguille des 10 000 ft : trait fin et triangle au bord.
pub(crate) fn aiguille_dixmille() -> Toile {
    let mut t = Toile::carree(R, ECH);
    t.trait_(Vec2::ZERO, Vec2::new(0.0, R - 12.0), 1.2, BLANC);
    t.poly(&[Vec2::new(0.0, R - 12.0), Vec2::new(-4.5, R - 2.5), Vec2::new(4.5, R - 2.5)], BLANC);
    t
}

/// Aiguille des 1 000 ft : courte et large, pointe en losange.
pub(crate) fn aiguille_mille() -> Toile {
    let mut t = Toile::carree(R, ECH);
    let l = R * 0.56;
    t.poly(&[Vec2::new(-3.0, 0.0), Vec2::new(3.0, 0.0), Vec2::new(5.0, l - 12.0), Vec2::new(0.0, l), Vec2::new(-5.0, l - 12.0)], BLANC);
    t.poly(&[Vec2::new(0.0, 0.0), Vec2::new(3.0, 0.0), Vec2::new(5.0, l - 12.0), Vec2::new(0.0, l)], alpha(rgb(0.0, 0.0, 0.0), 0.10));
    t
}

// ---------------------------------------------------------------------------
// Coordinateur de virage : maquette vue de l'arrière, repères L/R du taux
// standard, tube courbe de la bille (bille noire dans un liquide clair).
// ---------------------------------------------------------------------------
/// Taux standard : maquette inclinée de 20°.
pub(crate) const TURN_STD_DEG: f32 = 20.0;
/// Tube : centre du bas de l'arc et rayon de courbure.
pub(crate) const TUBE_Y0: f32 = -30.0;
pub(crate) const TUBE_RC: f32 = 95.0;
pub(crate) const TUBE_DEMI: f32 = 33.0;
/// Hauteur de la bille sur le tube à l'abscisse `x`.
pub(crate) fn tube_y(x: f32) -> f32 {
    TUBE_Y0 + TUBE_RC - (TUBE_RC * TUBE_RC - x * x).max(0.0).sqrt()
}

pub(crate) fn coordinateur() -> Toile {
    let mut t = face(R, DEMI);
    for deg in [90.0_f32, -90.0, 90.0 + TURN_STD_DEG, -90.0 - TURN_STD_DEG] {
        t.grad(deg.to_radians(), R - 13.0, R - 2.0, 3.2, BLANC);
    }
    t.texte_etroit("L", dir((90.0 + TURN_STD_DEG + 11.0_f32).to_radians()) * (R - 12.0), 11.0, 0.0, BLANC);
    t.texte_etroit("R", dir((-90.0 - TURN_STD_DEG - 11.0_f32).to_radians()) * (R - 12.0), 11.0, 0.0, BLANC);
    t.texte_ex("D.C.", Vec2::new(0.0, 46.0), 4.6, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t.texte_ex("ELEC", Vec2::new(0.0, 40.0), 4.6, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t.texte_ex("TURN COORDINATOR", Vec2::new(0.0, -13.0), 5.0, 0.0, Ancre::Centre, 1.0, 0.35, BLANC);
    t.texte_ex("2 MIN.", Vec2::new(0.0, -45.0), 6.5, 0.0, Ancre::Centre, 1.0, 0.5, BLANC);
    t.texte_ex("NO PITCH", Vec2::new(0.0, -53.0), 4.2, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t.texte_ex("INFORMATION", Vec2::new(0.0, -58.0), 4.2, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    // Tube : arc épais, verre légèrement laiteux, liquide clair.
    let centre = Vec2::new(0.0, TUBE_Y0 + TUBE_RC);
    let ang = (TUBE_DEMI / TUBE_RC).asin();
    let tube = |p: Vec2, e: f32| {
        let q = p - centre;
        let d = q.length();
        let a = (q.x).atan2(-q.y).abs();
        let bout = (a - ang) * TUBE_RC;
        // Extrémités arrondies : distance au cap.
        let radial = (d - TUBE_RC).abs() - e;
        if bout > 0.0 {
            let fin = centre + Vec2::new(ang.sin() * q.x.signum(), -ang.cos()) * TUBE_RC;
            p.distance(fin) - e
        } else {
            radial
        }
    };
    let bb = (Vec2::new(-TUBE_DEMI - 9.0, TUBE_Y0 - 9.0), Vec2::new(TUBE_DEMI + 9.0, TUBE_Y0 + 16.0));
    t.forme(bb.0, bb.1, |p| tube(p, 7.8), |_| rgb(0.02, 0.02, 0.02));
    t.forme(bb.0, bb.1, |p| tube(p, 6.6), |p| {
        let q = p - centre;
        let r = (q.length() - TUBE_RC) / 6.6; // -1 (haut) … 1 (bas)
        melange(rgb(0.88, 0.89, 0.84), rgb(0.62, 0.64, 0.60), (r + 1.0) / 2.0)
    });
    // Repères de la bille centrée.
    for s in [-1.0_f32, 1.0] {
        let x = s * 7.2;
        let y = tube_y(x);
        t.trait_(Vec2::new(x, y - 7.0), Vec2::new(x, y + 7.0), 1.4, rgb(0.05, 0.05, 0.05));
    }
    t
}

/// Reflet du tube (au-dessus de la bille).
pub(crate) fn reflet_tube() -> Toile {
    let mut t = Toile::carree(DEMI, ECH);
    let centre = Vec2::new(0.0, TUBE_Y0 + TUBE_RC);
    t.forme(Vec2::new(-TUBE_DEMI, TUBE_Y0 - 8.0), Vec2::new(TUBE_DEMI, TUBE_Y0 + 14.0), |p| {
        let q = p - centre;
        let a = q.x.atan2(-q.y).abs() * TUBE_RC - (TUBE_DEMI - 5.0);
        ((q.length() - (TUBE_RC - 4.2)).abs() - 1.1).max(a)
    }, |_| [1.0, 1.0, 1.0, 0.45]);
    t
}

pub(crate) fn bille() -> Toile {
    let mut t = Toile::carree(7.0, ECH);
    t.disque_f(Vec2::ZERO, 5.6, |p| melange(rgb(0.02, 0.02, 0.02), rgb(0.25, 0.25, 0.26), ((p.y + p.x * 0.4) / 5.6 + 0.3).max(0.0)));
    t.disque(Vec2::new(-1.6, 2.0), 1.1, [1.0, 1.0, 1.0, 0.55]);
    t
}

/// Maquette du coordinateur (vue de derrière), centrée sur son axe.
pub(crate) fn maquette_virage() -> Toile {
    let mut t = Toile::carree(R - 6.0, ECH);
    t.poly(&[Vec2::new(-47.0, -1.2), Vec2::new(-8.0, -3.4), Vec2::new(8.0, -3.4), Vec2::new(47.0, -1.2), Vec2::new(47.0, 1.3), Vec2::new(8.0, 3.0), Vec2::new(-8.0, 3.0), Vec2::new(-47.0, 1.3)], BLANC);
    t.disque(Vec2::ZERO, 7.0, BLANC);
    t.disque(Vec2::ZERO, 2.2, rgb(0.25, 0.25, 0.25));
    t.poly(&[Vec2::new(-1.8, 5.0), Vec2::new(1.8, 5.0), Vec2::new(1.0, 17.0), Vec2::new(-1.0, 17.0)], BLANC);
    t.trait_(Vec2::new(-11.0, 12.0), Vec2::new(11.0, 12.0), 2.2, BLANC);
    t
}

// ---------------------------------------------------------------------------
// Conservateur de cap : rose (chiffres à l'extérieur des graduations),
// index triangulaire, maquette fixe, repères à 45°, repère de cap orange.
// ---------------------------------------------------------------------------
fn nom_cap(k: i32) -> String {
    match k {
        0 => "N".into(),
        9 => "E".into(),
        18 => "S".into(),
        27 => "W".into(),
        k => k.to_string(),
    }
}

/// Rose de cap tournante (transparente au centre).
/// `r_chiffres` : rayon des chiffres ; graduations entre `r_g0` et `r_g1`.
pub(crate) fn rose(rayon: f32, r_chiffres: f32, r_g0: f32, r_g1: f32, taille: f32) -> Toile {
    let mut t = Toile::carree(rayon, ECH);
    for i in 0..72 {
        let phi = -(i as f32 * 5.0).to_radians();
        let big = i % 2 == 0;
        let r0 = if big { r_g0 } else { r_g0 + (r_g1 - r_g0) * 0.45 };
        t.grad(phi, r0, r_g1, if big { 1.8 } else { 1.1 }, BLANC);
        if i % 6 == 0 {
            t.chiffre_radial(&nom_cap(i / 2), phi, r_chiffres, if i % 18 == 0 { taille * 1.15 } else { taille }, BLANC);
        }
    }
    t
}

/// Éléments fixes du conservateur : index du haut, maquette, repères 45°.
pub(crate) fn fixe_conservateur() -> Toile {
    let mut t = Toile::carree(R, ECH);
    // Index de foi : triangle blanc, pointe vers le haut, à l'intérieur de la rose.
    t.poly(&[Vec2::new(0.0, 33.5), Vec2::new(-4.2, 24.0), Vec2::new(4.2, 24.0)], BLANC);
    for k in 1..8 {
        if k == 4 {
            continue;
        }
        let phi = k as f32 * std::f32::consts::FRAC_PI_4;
        t.grad(phi, 24.0, 30.0, 2.0, BLANC);
    }
    t.grad(std::f32::consts::PI, 24.0, 30.0, 2.0, BLANC);
    let ombre = alpha(rgb(0.0, 0.0, 0.0), 0.4);
    for (o, c) in [(Vec2::new(1.0, -1.4), ombre), (Vec2::ZERO, BLANC)] {
        // Maquette vue de dessus.
        t.poly(&[o + Vec2::new(-2.4, -17.0), o + Vec2::new(2.4, -17.0), o + Vec2::new(2.8, 9.0), o + Vec2::new(0.0, 15.0), o + Vec2::new(-2.8, 9.0)], c);
        t.poly(&[o + Vec2::new(-18.0, 1.0), o + Vec2::new(18.0, 1.0), o + Vec2::new(18.0, 4.0), o + Vec2::new(-18.0, 4.0)], c);
        t.poly(&[o + Vec2::new(-7.5, -16.0), o + Vec2::new(7.5, -16.0), o + Vec2::new(7.5, -13.5), o + Vec2::new(-7.5, -13.5)], c);
    }
    // Ligne de foi prolongée (fine, vers le bas, comme sur le vrai).
    t.trait_(Vec2::new(0.0, -24.0), Vec2::new(0.0, -19.0), 1.2, BLANC);
    t
}

/// Repère de cap (orange), au bord de la rose.
pub(crate) fn repere_cap() -> Toile {
    let mut t = Toile::carree(R, ECH);
    let y0 = R - 5.0;
    t.poly(&[Vec2::new(-6.5, y0), Vec2::new(-6.5, R - 0.5), Vec2::new(-2.2, R - 0.5), Vec2::new(-2.2, y0 + 1.8)], ORANGE);
    t.poly(&[Vec2::new(6.5, y0), Vec2::new(6.5, R - 0.5), Vec2::new(2.2, R - 0.5), Vec2::new(2.2, y0 + 1.8)], ORANGE);
    t.poly(&[Vec2::new(-6.5, y0), Vec2::new(6.5, y0), Vec2::new(6.5, y0 + 1.8), Vec2::new(-6.5, y0 + 1.8)], ORANGE);
    t
}

// ---------------------------------------------------------------------------
// Variomètre.
// ---------------------------------------------------------------------------
pub(crate) fn variometre() -> Toile {
    let mut t = face(R, DEMI);
    for s in [-1.0_f32, 1.0] {
        let phi = |v: f32| vsi_phi(s * v);
        graduer(&mut t, phi, 0.0, 2000.0, 100.0, R - 2.0, 6.0, 1.3, BLANC);
        graduer(&mut t, phi, 0.0, 2000.0, 500.0, R - 2.0, 11.0, 2.6, BLANC);
        for k in [5, 10, 15] {
            t.chiffre(&k.to_string(), phi(k as f32 * 100.0), R - 23.0, 14.0, BLANC);
        }
    }
    t.chiffre("20", -std::f32::consts::FRAC_PI_2, R - 24.0, 14.0, BLANC);
    t.chiffre("0", vsi_phi(0.0), R - 20.0, 14.0, BLANC);
    t.texte_ex("UP", Vec2::new(-30.0, 15.0), 7.0, 0.0, Ancre::Centre, 1.0, 0.5, BLANC);
    t.poly(&[Vec2::new(-30.0, 25.0), Vec2::new(-33.0, 20.5), Vec2::new(-27.0, 20.5)], BLANC);
    t.texte_ex("DN", Vec2::new(-30.0, -15.0), 7.0, 0.0, Ancre::Centre, 1.0, 0.5, BLANC);
    t.poly(&[Vec2::new(-30.0, -25.0), Vec2::new(-33.0, -20.5), Vec2::new(-27.0, -20.5)], BLANC);
    t.texte_ex("VERTICAL SPEED", Vec2::new(6.0, 24.0), 5.4, 0.0, Ancre::Centre, 1.0, 0.3, BLANC);
    t.texte_ex("100 FEET PER MINUTE", Vec2::new(6.0, 17.0), 3.8, 0.0, Ancre::Centre, 1.0, 0.2, GRIS);
    t
}

// ---------------------------------------------------------------------------
// Compte-tours (C172S : arc vert 2 100–2 700, trait rouge 2 700) avec
// compteur horaire.
// ---------------------------------------------------------------------------
pub(crate) fn compte_tours(heures: f32) -> Toile {
    let mut t = face(R, DEMI);
    t.arc(R - 11.0, R - 3.0, rpm_phi(2100.0), rpm_phi(2700.0), VERT);
    graduer(&mut t, rpm_phi, 0.0, 3500.0, 100.0, R - 2.0, 6.0, 1.3, BLANC);
    graduer(&mut t, rpm_phi, 0.0, 3500.0, 500.0, R - 2.0, 11.0, 2.6, BLANC);
    t.grad(rpm_phi(2700.0), R - 14.0, R - 1.0, 3.0, ROUGE);
    for k in (0..=35).step_by(5) {
        t.chiffre(&k.to_string(), rpm_phi(k as f32 * 100.0), R - 23.0, 14.0, BLANC);
    }
    t.texte_ex("RPM", Vec2::new(0.0, 22.0), 8.0, 0.0, Ancre::Centre, 1.0, 0.7, BLANC);
    t.texte_ex("HUNDREDS", Vec2::new(0.0, 13.0), 4.6, 0.0, Ancre::Centre, 1.0, 0.4, GRIS);
    // Compteur horaire (tambours ; dernier chiffre = dixièmes, fond blanc).
    let txt = format!("{:05.0}", (heures * 10.0).floor().min(99999.0));
    let w = 4.6;
    let c0 = Vec2::new(0.0, -26.0);
    t.rect_arrondi(c0, Vec2::new(w * 2.5 + 1.5, 5.6), 1.2, rgb(0.0, 0.0, 0.0));
    for (k, ch) in txt.chars().enumerate() {
        let c = c0 + Vec2::new((k as f32 - 2.0) * w, 0.0);
        let dernier = k == 4;
        t.rect_arrondi_f(c, Vec2::new(w / 2.0 - 0.3, 4.6), 0.4, |p| {
            let base = if dernier { rgb(0.90, 0.90, 0.86) } else { rgb(0.10, 0.10, 0.11) };
            melange(base, rgb(0.0, 0.0, 0.0), ((p.y - c.y).abs() / 4.6).powi(2) * 0.8)
        });
        t.texte_ex(&ch.to_string(), c, 6.2, 0.0, Ancre::Centre, 0.9, 0.0, if dernier { NOIR } else { BLANC });
    }
    t.texte_ex("HOURS", c0 + Vec2::new(0.0, -9.0), 4.0, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t
}

// ---------------------------------------------------------------------------
// Indicateurs VOR/ILS (CDI) et ADF.
// ---------------------------------------------------------------------------
/// Distance entre l'axe des aiguilles CDI/glide et le centre.
pub(crate) const CDI_L: f32 = R * 0.70;
pub(crate) const ECHELLE_CDI: f32 = R - 30.0;

/// Fond fixe d'un indicateur de navigation : points d'écart, cercle central,
/// index de route, échelle de glide (NAV 1).
pub(crate) fn fond_cdi(glide: bool) -> Toile {
    let mut t = face(R, DEMI);
    // Zone intérieure un peu plus claire (le mécanisme est derrière une vitre).
    t.disque_f(Vec2::ZERO, R - 19.0, |p| melange(rgb(0.09, 0.09, 0.10), NOIR, p.length() / (R - 19.0)));
    for k in 1..=5 {
        for s in [-1.0_f32, 1.0] {
            let x = s * k as f32 * ECHELLE_CDI / 5.0;
            t.anneau(Vec2::new(x, 0.0), 1.4, 2.6, BLANC);
        }
    }
    t.anneau(Vec2::ZERO, 5.0, 6.6, BLANC);
    if glide {
        for k in -2..=2 {
            let y = k as f32 * ECHELLE_CDI * 0.3;
            if k != 0 {
                t.anneau(Vec2::new(ECHELLE_CDI - 4.0, y), 1.3, 2.4, BLANC);
            }
        }
    }
    t.texte_ex("OBS", Vec2::new(-34.0, -40.0), 5.0, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t
}

/// Index fixes (au-dessus de la rose) : triangle de route en haut, réciproque en bas.
pub(crate) fn index_cdi() -> Toile {
    let mut t = Toile::carree(R, ECH);
    t.poly(&[Vec2::new(0.0, R - 6.5), Vec2::new(-5.0, R - 0.8), Vec2::new(5.0, R - 0.8)], BLANC);
    t.poly(&[Vec2::new(0.0, -R + 6.5), Vec2::new(-3.8, -R + 0.8), Vec2::new(3.8, -R + 0.8)], BLANC);
    t
}

/// Aiguille CDI : trait blanc articulé en haut (axe au centre de la toile),
/// pendant vers le bas sur 2 × `CDI_L`.
pub(crate) fn aiguille_cdi() -> Toile {
    let mut t = Toile::carree(2.0 * CDI_L + 2.0, ECH);
    t.trait_(Vec2::new(0.0, -12.0), Vec2::new(0.0, -2.0 * CDI_L + 12.0), 2.6, BLANC);
    t.trait_(Vec2::new(0.4, -12.0), Vec2::new(0.4, -2.0 * CDI_L + 12.0), 0.9, alpha(rgb(0.0, 0.0, 0.0), 0.12));
    t
}

/// Ombre d'une aiguille CDI (même forme, floue).
pub(crate) fn ombre_cdi() -> Toile {
    let mut t = Toile::carree(2.0 * CDI_L + 2.0, ECH);
    for e in [3.4, 4.6, 6.0] {
        t.trait_(Vec2::new(0.0, -12.0), Vec2::new(0.0, -2.0 * CDI_L + 12.0), e, [0.0, 0.0, 0.0, 0.13]);
    }
    t
}

/// Drapeau d'avertissement (rayé rouge et blanc) avec son inscription.
pub(crate) fn drapeau(txt: &str, l: f32, h: f32) -> Toile {
    let mut t = Toile::new(l / 2.0, h / 2.0, ECH);
    t.fond(|p| {
        let k = ((p.x + p.y) / 3.2).floor() as i32;
        if k.rem_euclid(2) == 0 { ROUGE } else { rgb(0.95, 0.92, 0.88) }
    });
    t.rect_arrondi(Vec2::ZERO, Vec2::new(l / 2.0 - 2.0, h / 2.0 - 1.5), 1.0, ROUGE);
    t.texte_ex(txt, Vec2::ZERO, h * 0.62, 0.0, Ancre::Centre, 1.0, 0.3, BLANC);
    t
}

/// Drapeau TO (triangle vers le haut) ou FR (vers le bas), blanc sur noir.
pub(crate) fn drapeau_vers_de(vers: bool) -> Toile {
    let mut t = Toile::new(9.0, 7.0, ECH);
    t.rect_arrondi(Vec2::ZERO, Vec2::new(9.0, 7.0), 1.0, rgb(0.02, 0.02, 0.02));
    t.texte_ex(if vers { "TO" } else { "FR" }, Vec2::new(0.0, 0.0), 7.5, 0.0, Ancre::Centre, 1.0, 0.3, BLANC);
    t
}

/// Aiguille de l'ADF : flèche jaune et queue.
pub(crate) fn aiguille_adf() -> Toile {
    let mut t = Toile::carree(R, ECH);
    let c = rgb(0.98, 0.78, 0.18);
    t.poly(&[Vec2::new(0.0, R - 12.0), Vec2::new(-5.0, R - 26.0), Vec2::new(5.0, R - 26.0)], c);
    t.trait_(Vec2::new(0.0, R - 25.0), Vec2::new(0.0, -(R - 16.0)), 2.6, c);
    t.poly(&[Vec2::new(-4.0, -(R - 14.0)), Vec2::new(4.0, -(R - 14.0)), Vec2::new(4.0, -(R - 20.0)), Vec2::new(0.0, -(R - 23.0)), Vec2::new(-4.0, -(R - 20.0))], c);
    moyeu_peint(&mut t, 4.5);
    t
}

/// Fond de l'ADF (face, zone intérieure).
pub(crate) fn fond_adf() -> Toile {
    let mut t = face(R, DEMI);
    t.disque_f(Vec2::ZERO, R - 19.0, |p| melange(rgb(0.09, 0.09, 0.10), NOIR, p.length() / (R - 19.0)));
    t
}

pub(crate) fn fixe_adf() -> Toile {
    let mut t = Toile::carree(R, ECH);
    for k in 1..8 {
        let phi = k as f32 * std::f32::consts::FRAC_PI_4;
        t.grad(phi, R - 9.0, R - 4.0, 2.0, BLANC);
    }
    t.texte_ex("ADF", Vec2::new(0.0, -18.0), 6.0, 0.0, Ancre::Centre, 1.0, 0.5, GRIS);
    t.texte_ex("HDG", Vec2::new(-34.0, -40.0), 5.0, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t
}

// ---------------------------------------------------------------------------
// Jauges moteur doubles (C172S).
// ---------------------------------------------------------------------------
pub(crate) struct DemiEchelle<'a> {
    /// Zones colorées (f0, f1, couleur).
    pub(crate) zones: Vec<(f32, f32, Coul)>,
    /// Graduations : nombre d'intervalles.
    pub(crate) n: usize,
    /// Chiffres (f, texte).
    pub(crate) chiffres: Vec<(f32, &'a str)>,
    pub(crate) titre: &'a str,
}

pub(crate) fn jauge_double(rd: f32, haut: &str, bas: &str, g: &DemiEchelle, d: &DemiEchelle) -> Toile {
    let mut t = face(rd, rd + 5.0);
    for (side, e) in [(0usize, g), (1, d)] {
        for (a, b, c) in &e.zones {
            t.arc(rd - 7.0, rd - 2.0, demi_phi(side, *a), demi_phi(side, *b), *c);
        }
        for k in 0..=e.n {
            let f = k as f32 / e.n as f32;
            let big = k == 0 || k == e.n || (e.n % 2 == 0 && k == e.n / 2);
            t.grad(demi_phi(side, f), rd - if big { 9.0 } else { 6.0 }, rd - 1.5, if big { 1.8 } else { 1.1 }, BLANC);
        }
        for (f, txt) in &e.chiffres {
            t.chiffre(txt, demi_phi(side, *f), rd - 15.0, 7.0, BLANC);
        }
        let sx = if side == 0 { -1.0 } else { 1.0 };
        t.texte_ex(e.titre, Vec2::new(sx * 22.0, -9.0), 5.0, 0.0, Ancre::Centre, 1.0, 0.4, BLANC);
    }
    t.texte_ex(haut, Vec2::new(0.0, 27.0), 4.4, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t.texte_ex(bas, Vec2::new(0.0, -27.0), 4.4, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t
}

/// Aiguille de jauge double.
pub(crate) fn aiguille_jauge(rd: f32) -> Toile {
    let mut t = Toile::carree(rd, ECH);
    let l = rd - 4.0;
    t.poly(&[Vec2::new(-1.8, 8.0), Vec2::new(1.8, 8.0), Vec2::new(1.1, l - 3.0), Vec2::new(0.0, l), Vec2::new(-1.1, l - 3.0)], BLANC);
    t
}

/// Moyeu central d'une jauge double (au-dessus des deux aiguilles).
pub(crate) fn moyeu_jauge(rd: f32) -> Toile {
    let mut t = Toile::carree(rd, ECH);
    t.ombre_disque(Vec2::new(0.6, -0.8), 9.5, 2.0, 0.5);
    t.disque_f(Vec2::ZERO, 9.5, |p| melange(rgb(0.14, 0.14, 0.15), rgb(0.04, 0.04, 0.05), (p.length() / 9.5).powi(2)));
    t
}

// ---------------------------------------------------------------------------
// Montre numérique (LCD réfléchissant, segments sombres) et afficheurs radio
// (tubes fluorescents orange) : chiffres à 7 segments.
// ---------------------------------------------------------------------------
/// Segments allumés (a b c d e f g) d'un chiffre.
pub(crate) fn segments(c: char) -> Option<[bool; 7]> {
    Some(match c {
        '0' => [true, true, true, true, true, true, false],
        '1' => [false, true, true, false, false, false, false],
        '2' => [true, true, false, true, true, false, true],
        '3' => [true, true, true, true, false, false, true],
        '4' => [false, true, true, false, false, true, true],
        '5' => [true, false, true, true, false, true, true],
        '6' => [true, false, true, true, true, true, true],
        '7' => [true, true, true, false, false, false, false],
        '8' => [true; 7],
        '9' => [true, true, true, true, false, true, true],
        '-' => [false, false, false, false, false, false, true],
        ' ' => [false; 7],
        _ => return None,
    })
}

/// Dessine un chiffre à 7 segments (hauteur `h`), légèrement penché.
pub(crate) fn sept_segments(t: &mut Toile, c: Vec2, h: f32, on: [bool; 7], allume: Coul, eteint: Coul) {
    let w = h * 0.56;
    let e = h * 0.13; // épaisseur
    let pente = 0.08;
    let pt = |x: f32, y: f32| c + Vec2::new(x + y * pente, y);
    let (hx, hy) = (w / 2.0, h / 2.0);
    // (début, fin) de chaque segment.
    let segs = [
        (pt(-hx, hy), pt(hx, hy)),
        (pt(hx, hy), pt(hx, 0.0)),
        (pt(hx, 0.0), pt(hx, -hy)),
        (pt(-hx, -hy), pt(hx, -hy)),
        (pt(-hx, 0.0), pt(-hx, -hy)),
        (pt(-hx, hy), pt(-hx, 0.0)),
        (pt(-hx, 0.0), pt(hx, 0.0)),
    ];
    for (k, (a, b)) in segs.iter().enumerate() {
        let d = (*b - *a).normalize_or_zero();
        let (a, b) = (*a + d * e * 0.12, *b - d * e * 0.12);
        let n = Vec2::new(-d.y, d.x) * e / 2.0;
        let pts = [a, a + d * e / 2.0 + n, b - d * e / 2.0 + n, b, b - d * e / 2.0 - n, a + d * e / 2.0 - n];
        t.poly(&pts, if on[k] { allume } else { eteint });
    }
}

/// Ligne de texte d'afficheur : chiffres à 7 segments, lettres en petites
/// capitales, point décimal. Renvoie la largeur occupée.
pub(crate) fn ligne_segments(t: &mut Toile, txt: &str, x0: f32, y: f32, h: f32, allume: Coul, eteint: Coul) -> f32 {
    let pas = h * 0.74;
    let mut x = x0;
    let mut chars = txt.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '.' || c == ':' {
            // Point et deux-points : leur propre petite case.
            let xc = x + pas * 0.06;
            if c == '.' {
                t.disque(Vec2::new(xc, y - h / 2.0 + h * 0.08), h * 0.08, allume);
            } else {
                t.disque(Vec2::new(xc + h * 0.04, y + h * 0.2), h * 0.07, allume);
                t.disque(Vec2::new(xc, y - h * 0.2), h * 0.07, allume);
            }
            x += pas * 0.3;
            continue;
        }
        if let Some(on) = segments(c) {
            sept_segments(t, Vec2::new(x + pas / 2.0, y), h, on, allume, eteint);
            x += pas;
        } else {
            // Lettres : petites capitales (annonciateurs).
            t.texte_ex(&c.to_string(), Vec2::new(x + pas * 0.35, y + h * 0.12), h * 0.52, 0.0, Ancre::Centre, 1.0, 0.0, allume);
            x += pas * 0.7;
        }
    }
    x - x0
}

/// Fond de la montre numérique (cadran rond, fenêtre LCD, boutons).
pub(crate) fn montre(rc: f32) -> Toile {
    let mut t = face(rc, rc + 6.0);
    t.rect_arrondi(Vec2::new(0.0, 3.0), Vec2::new(31.0, 14.0), 2.5, rgb(0.02, 0.02, 0.02));
    t.texte_ex("OAT", Vec2::new(-24.0, 23.0), 4.2, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t.texte_ex("°C °F", Vec2::new(18.0, 23.0), 4.2, 0.0, Ancre::Centre, 1.0, 0.3, GRIS);
    t.texte_ex("UT   LT   FT   ET", Vec2::new(0.0, -15.0), 4.0, 0.0, Ancre::Centre, 1.0, 0.2, GRIS);
    for (x, nom) in [(-13.0, "SEL"), (13.0, "CTL")] {
        t.ombre_disque(Vec2::new(x + 0.5, -27.5), 5.0, 1.5, 0.6);
        t.disque_f(Vec2::new(x, -27.0), 5.0, |p| melange(rgb(0.55, 0.55, 0.56), rgb(0.22, 0.22, 0.23), (p.y + 27.0 + 5.0) / 10.0 * -1.0 + 1.0));
        t.texte_ex(nom, Vec2::new(x, -35.5), 3.6, 0.0, Ancre::Centre, 1.0, 0.2, GRIS);
    }
    t
}

/// LCD de la montre (repeint à chaque minute).
pub(crate) const LCD_DEMI: Vec2 = Vec2::new(29.0, 12.0);
pub(crate) fn lcd_montre(txt: &str) -> Toile {
    let mut t = Toile::new(LCD_DEMI.x, LCD_DEMI.y, ECH);
    t.fond(|p| melange(rgb(0.60, 0.64, 0.55), rgb(0.47, 0.51, 0.43), (p.y + LCD_DEMI.y) / (2.0 * LCD_DEMI.y) * -1.0 + 1.0));
    let h = 15.0;
    let l = txt.chars().map(|c| if c == ':' { 0.3 } else { 1.0 }).sum::<f32>() * h * 0.74;
    ligne_segments(&mut t, txt, -l / 2.0, -0.5, h, rgb(0.06, 0.07, 0.06), alpha(rgb(0.0, 0.0, 0.0), 0.035));
    t.texte_ex("LT", Vec2::new(-LCD_DEMI.x + 4.5, -LCD_DEMI.y + 3.0), 3.6, 0.0, Ancre::Centre, 1.0, 0.0, rgb(0.06, 0.07, 0.06));
    t
}

/// Afficheur d'une radio (tube fluorescent orange sur verre fumé).
pub(crate) fn afficheur_radio(demi: Vec2, txt: &str, allume: bool) -> Toile {
    let mut t = Toile::new(demi.x, demi.y, ECH);
    t.fond(|p| melange(rgb(0.05, 0.03, 0.03), rgb(0.015, 0.01, 0.01), (p.y / demi.y + 1.0) / 2.0));
    if allume {
        let cases = txt.chars().map(|c| if c == '.' || c == ':' { 0.3 } else { 1.0 }).sum::<f32>().max(1.0);
        let h = (demi.y * 1.15).min((2.0 * demi.x - 14.0) / (cases * 0.74));
        let orange = rgb(1.0, 0.46, 0.12);
        let x0 = -demi.x + 8.0;
        ligne_segments(&mut t, txt, x0, 0.0, h, orange, alpha(orange, 0.0));
    }
    // Reflet du verre (bande claire en haut).
    t.forme(Vec2::new(-demi.x, demi.y * 0.4), Vec2::new(demi.x, demi.y), |p| demi.y * 0.4 - p.y, |p| [1.0, 1.0, 1.0, 0.05 * (p.y / demi.y)]);
    t
}

// ---------------------------------------------------------------------------
// Compas magnétique : bande de la rose (vue de dos : les caps croissent vers
// la gauche), défilée dans la fenêtre par `Sprite::rect`.
// ---------------------------------------------------------------------------
pub(crate) const COMPAS_PXD: f32 = 2.0;
/// Caps couverts par la bande : de −30° à 390°.
pub(crate) const COMPAS_H0: f32 = -30.0;
pub(crate) const COMPAS_H1: f32 = 390.0;

/// Abscisse (unités depuis le bord gauche de la bande) d'un cap.
pub(crate) fn compas_x(h: f32) -> f32 {
    (COMPAS_H1 - h) * COMPAS_PXD
}

pub(crate) fn bande_compas(haut: f32) -> Toile {
    let demi_l = (COMPAS_H1 - COMPAS_H0) * COMPAS_PXD / 2.0;
    let mut t = Toile::new(demi_l, haut / 2.0, ECH);
    t.fond(|_| rgb(0.05, 0.05, 0.05));
    let y_bas = -haut / 2.0 + 6.0;
    for k in ((COMPAS_H0 as i32)..=(COMPAS_H1 as i32)).step_by(5) {
        let x = compas_x(k as f32) - demi_l;
        let big = k.rem_euclid(30) == 0;
        let moyen = k.rem_euclid(10) == 0;
        let l = if big { 13.0 } else if moyen { 9.0 } else { 6.0 };
        t.trait_(Vec2::new(x, y_bas), Vec2::new(x, y_bas + l), if big { 1.8 } else { 1.2 }, BLANC);
        if big {
            let nom = match k.rem_euclid(360) {
                0 => "N".to_string(),
                90 => "E".to_string(),
                180 => "S".to_string(),
                270 => "W".to_string(),
                a => (a / 10).to_string(),
            };
            t.texte_etroit(&nom, Vec2::new(x, 7.0), 15.0, 0.0, BLANC);
        }
    }
    t
}

/// Vitre du compas : ombrage cylindrique et ligne de foi orange.
pub(crate) fn vitre_compas(taille: Vec2) -> Toile {
    let d = taille / 2.0;
    let mut t = Toile::new(d.x, d.y, ECH);
    t.fond(|p| {
        let k = (p.x / d.x).abs();
        [0.0, 0.0, 0.0, 0.85 * k.powi(3)]
    });
    t.trait_(Vec2::new(0.0, -d.y + 2.0), Vec2::new(0.0, d.y - 2.0), 2.2, ORANGE);
    t.forme(Vec2::new(-d.x, d.y * 0.5), Vec2::new(d.x, d.y), |p| d.y * 0.55 - p.y, |_| [1.0, 1.0, 1.0, 0.06]);
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echelles_monotones() {
        // Anémomètre : sens horaire (angle décroissant), 100 kt en bas.
        let mut prec = asi_phi(0.0);
        for k in (10..=200).step_by(10) {
            let a = asi_phi(k as f32);
            assert!(a < prec, "{k}");
            prec = a;
        }
        assert!(dir(asi_phi(100.0)).y < -0.95);
        // Variomètre : 0 à 9 h, ±2 000 symétriques.
        assert!((dir(vsi_phi(0.0)) - Vec2::new(-1.0, 0.0)).length() < 1e-5);
        assert!((dir(vsi_phi(1500.0)).y + dir(vsi_phi(-1500.0)).y).abs() < 1e-5);
        assert!(dir(vsi_phi(1000.0)).y > 0.9);
    }

    #[test]
    fn bille_au_fond_du_tube() {
        assert!((tube_y(0.0) - TUBE_Y0).abs() < 1e-4);
        assert!(tube_y(20.0) > tube_y(0.0) && (tube_y(20.0) - tube_y(-20.0)).abs() < 1e-4);
    }

    #[test]
    fn faces_peintes() {
        // L'anémomètre a son arc vert à 100 kt, l'horizon son ciel en haut.
        let t = anemometre();
        let p = dir(asi_phi(107.0)) * (R - 4.0);
        let c = t.lire(p);
        assert!(c[1] > 0.5 && c[0] < 0.3, "vert : {c:?}");
        let s = sphere_horizon();
        assert!(s.lire(Vec2::new(0.0, 30.0))[2] > 0.6);
        assert!(s.lire(Vec2::new(30.0, -30.0))[2] < 0.3);
    }
}
