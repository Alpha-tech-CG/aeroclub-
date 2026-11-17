//! Graphe des modules de théorie, en « orbites » : la licence PPL est le
//! foyer F₁ (le soleil doré) ; chaque module est une ellipse de même foyer et
//! de même périhélie, de plus en plus allongée ; son nœud est posé sur son
//! ellipse, et les nœuds s'enroulent du premier module (tout près du foyer, en
//! bas) au dernier (en haut). Une parabole et une hyperbole (orange) avec
//! leurs asymptotes complètent la figure.
//!
//! Le fond est dessiné sur CPU (`carte_nav::Toile`) ; les nœuds cliquables
//! sont des boutons d'interface posés aux positions de `position()`.

use bevy::prelude::*;

use crate::carte_nav::{image, Toile, Vue};

/// Taille de l'image (px).
pub(crate) const W: u32 = 1600;
pub(crate) const H: u32 = 760;
/// Couleur du fond de la carte (sRGB), reprise par le panneau d'interface.
pub(crate) const FOND: [f32; 3] = [0.024, 0.047, 0.110];

/// Foyer F₁ (la licence) et distance de périhélie commune (px).
const FOYER: Vec2 = Vec2::new(1130.0, 380.0);
const PERI: f32 = 118.0;
/// Excentricités extrêmes des ellipses des modules.
const E_MIN: f32 = 0.25;
const E_MAX: f32 = 0.78;

#[derive(Resource)]
pub(crate) struct GrapheModules {
    pub(crate) image: Handle<Image>,
    /// Nombre de modules dessinés (0 = pas encore).
    pub(crate) n: usize,
    /// Modules terminés dessinés sur la route (parcours guidé).
    pub(crate) fait: usize,
}

fn lin(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| v.powf(2.2))
}

/// Excentricité de l'ellipse du module `k` sur `n` (les premières grandissent
/// vite, pour que les nœuds ne s'entassent pas près du foyer).
fn excentricite(k: usize, n: usize) -> f32 {
    E_MIN + (E_MAX - E_MIN) * (k as f32 / (n.max(2) - 1) as f32).sqrt()
}

/// Point d'une conique de foyer F (périhélie vers la droite) à l'angle `theta`.
fn conique(e: f32, theta: f32) -> Option<Vec2> {
    let den = 1.0 + e * theta.cos();
    (den > 0.02).then(|| {
        let r = PERI * (1.0 + e) / den;
        FOYER + Vec2::new(r * theta.cos(), -r * theta.sin())
    })
}

/// Angle (rad) du nœud du module `k` : de 250° (en bas, près du foyer) à 95° (en haut).
fn angle(k: usize, n: usize) -> f32 {
    (250.0 - 155.0 * k as f32 / (n.max(2) - 1) as f32).to_radians()
}

/// Position du nœud du module `k` (px dans l'image).
pub(crate) fn position(k: usize, n: usize) -> Vec2 {
    conique(excentricite(k, n), angle(k, n)).unwrap_or(FOYER)
}

/// Position du foyer, en fractions de l'image.
pub(crate) fn foyer_frac() -> Vec2 {
    FOYER / Vec2::new(W as f32, H as f32)
}

/// Dessine le fond du graphe pour `n` modules, dont les `fait` premiers sont
/// terminés : la route du parcours les relie en or, le reste en pointillé.
pub(crate) fn dessiner(n: usize, fait: usize) -> Image {
    let mut t = Toile::new(W, H);
    t.tout(lin(FOND));
    let or = lin([0.83, 0.69, 0.22]);
    let orange = lin([1.0, 0.62, 0.12]);
    let bleu = lin([0.25, 0.36, 0.62]);

    // Étoiles (pseudo-aléatoires, toujours les mêmes).
    let mut graine = 0x2545_f491_u32;
    let mut alea = || {
        graine ^= graine << 13;
        graine ^= graine >> 17;
        graine ^= graine << 5;
        graine as f32 / u32::MAX as f32
    };
    for _ in 0..90 {
        let p = Vec2::new(alea() * W as f32, alea() * H as f32);
        t.disque(p, 0.8 + 1.4 * alea(), lin([0.55, 0.62, 0.78]), 0.15 + 0.25 * alea());
    }

    // Axes passant par le foyer.
    t.trait_(Vec2::new(20.0, FOYER.y), Vec2::new(W as f32 - 20.0, FOYER.y), 1.2, bleu, 0.7, None);
    t.trait_(Vec2::new(FOYER.x, 24.0), Vec2::new(FOYER.x, H as f32 - 24.0), 1.2, bleu, 0.7, None);

    let n = n.max(1);
    // Contour des ellipses.
    let pas = 240;
    let contour = |e: f32| -> Vec<Vec2> { (0..=pas).filter_map(|i| conique(e, i as f32 / pas as f32 * std::f32::consts::TAU)).collect() };

    // Rayons du foyer vers chaque nœud.
    for k in 0..n {
        t.trait_(FOYER, position(k, n), 1.0, lin([0.55, 0.60, 0.70]), 0.22, None);
    }
    // Ellipses des modules + aphélies sur l'axe.
    for k in 0..n {
        let e = excentricite(k, n);
        let pts = contour(e);
        for w in pts.windows(2) {
            t.trait_(w[0], w[1], 1.6, or, 0.55, None);
        }
        let aphelie = PERI * (1.0 + e) / (1.0 - e);
        t.disque(Vec2::new(FOYER.x - aphelie, FOYER.y), 3.2, or, 0.8);
    }

    // La route du parcours guidé, d'un module au suivant.
    for k in 0..n.saturating_sub(1) {
        let (a, b) = (position(k, n), position(k + 1, n));
        if k + 1 <= fait {
            t.trait_(a, b, 10.0, or, 0.18, None);
            t.trait_(a, b, 4.0, or, 1.0, None);
        } else {
            t.trait_(a, b, 2.5, lin([0.75, 0.80, 0.90]), 0.55, Some((10.0, 8.0)));
        }
    }

    // Parabole (e = 1) et hyperbole (e = 1,3), avec un halo, et les asymptotes.
    for e in [1.0f32, 1.3] {
        let pts: Vec<Vec2> = (0..=600)
            .filter_map(|i| conique(e, (-180.0 + 360.0 * i as f32 / 600.0).to_radians()))
            .filter(|p| p.x > -200.0 && p.x < W as f32 + 200.0 && p.y > -200.0 && p.y < H as f32 + 200.0)
            .collect();
        for w in pts.windows(2) {
            if w[0].distance(w[1]) < 80.0 {
                t.trait_(w[0], w[1], 9.0, orange, 0.10, None);
                t.trait_(w[0], w[1], 2.8, orange, 0.95, None);
            }
        }
    }
    {
        let e = 1.3f32;
        let a = PERI / (e - 1.0);
        let centre = FOYER + Vec2::new(PERI + a, 0.0);
        let th = (-1.0 / e).acos();
        for s in [1.0f32, -1.0] {
            let dir = Vec2::new(th.cos(), -s * th.sin());
            t.trait_(centre, centre + dir * 1400.0, 1.3, orange, 0.55, Some((9.0, 7.0)));
        }
    }

    // Le soleil : la licence.
    t.disque(FOYER, 34.0, or, 0.10);
    t.disque(FOYER, 24.0, or, 0.22);
    t.disque(FOYER, 16.0, lin([0.95, 0.78, 0.25]), 1.0);

    let vue = Vue { e0: 0.0, e1: 1.0, n0: 0.0, n1: 1.0, w: W, h: H };
    image(&vue, sans_fond(t.octets()))
}

/// Retire la couleur de fond (« couleur → transparence ») : le tracé reste,
/// le fond devient transparent et laisse voir la cinématique derrière.
fn sans_fond(mut px: Vec<u8>) -> Vec<u8> {
    let f = FOND.map(|v| v * 255.0);
    for p in px.chunks_exact_mut(4) {
        let c = [p[0] as f32, p[1] as f32, p[2] as f32];
        // Opacité minimale qui explique la couleur à partir du fond.
        let a = (0..3)
            .map(|k| if c[k] >= f[k] { (c[k] - f[k]) / (255.0 - f[k]) } else { (f[k] - c[k]) / f[k].max(1.0) })
            .fold(0.0f32, f32::max)
            .clamp(0.0, 1.0);
        if a <= 0.0 {
            p.copy_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        for k in 0..3 {
            p[k] = ((c[k] - f[k] * (1.0 - a)) / a).clamp(0.0, 255.0) as u8;
        }
        p[3] = (a * 255.0) as u8;
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noeuds_dans_l_image_et_en_spirale() {
        for n in [5, 13, 15] {
            let mut prec: Option<f32> = None;
            for k in 0..n {
                let p = position(k, n);
                assert!(p.x > 20.0 && p.x < W as f32 - 20.0 && p.y > 20.0 && p.y < H as f32 - 20.0, "nœud {k}/{n} hors image : {p}");
                // Chaque module est sur une ellipse plus grande que le précédent.
                let a = PERI / (1.0 - excentricite(k, n));
                if let Some(pa) = prec {
                    assert!(a > pa);
                }
                prec = Some(a);
            }
            // Le premier est près du foyer, en bas ; le dernier en haut.
            assert!(position(0, n).y > FOYER.y && position(n - 1, n).y < FOYER.y);
        }
        // Les ellipses tiennent dans l'image.
        let e = E_MAX;
        let a = PERI / (1.0 - e);
        assert!(FOYER.x - PERI * (1.0 + e) / (1.0 - e) > 10.0);
        assert!(a * (1.0 - e * e).sqrt() < FOYER.y - 10.0);
    }
}
