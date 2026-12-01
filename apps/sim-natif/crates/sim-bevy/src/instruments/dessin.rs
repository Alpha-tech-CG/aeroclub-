//! Petit peintre vectoriel sur CPU pour les cadrans : formes anticrénelées
//! (distance signée → couverture d'un pixel), dégradés, texte (police Inter
//! rastérisée par `fontdue`, tournée et posée à n'importe quel angle).
//!
//! Repère : unités « logiques » du tableau (1 unité = 1 px de `PANEL_W`),
//! origine au centre de la toile, y vers le HAUT ; `ech` pixels par unité.
//! Les couleurs sont en sRGB non prémultiplié `[r, g, b, a]` ; la toile garde
//! des valeurs prémultipliées pour composer correctement sur le transparent.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::sync::OnceLock;

pub(crate) type Coul = [f32; 4];

/// Couleur depuis des composantes 0–1 (opaque).
pub(crate) const fn rgb(r: f32, g: f32, b: f32) -> Coul {
    [r, g, b, 1.0]
}

/// Même couleur, autre opacité.
pub(crate) fn alpha(c: Coul, a: f32) -> Coul {
    [c[0], c[1], c[2], c[3] * a]
}

/// Mélange linéaire de deux couleurs.
pub(crate) fn melange(a: Coul, b: Coul, t: f32) -> Coul {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

/// Direction d'une aiguille d'angle `phi` (0 = midi, > 0 = sens trigonométrique).
pub(crate) fn dir(phi: f32) -> Vec2 {
    Vec2::new(-phi.sin(), phi.cos())
}

/// Angle d'aiguille (convention de `dir`) d'un point.
fn angle_de(p: Vec2) -> f32 {
    (-p.x).atan2(p.y)
}

/// Polices des cadrans : Inter SemiBold (chiffres et inscriptions).
pub(crate) fn police() -> &'static fontdue::Font {
    static P: OnceLock<fontdue::Font> = OnceLock::new();
    P.get_or_init(|| {
        fontdue::Font::from_bytes(&include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")[..], fontdue::FontSettings::default())
            .expect("police Inter SemiBold")
    })
}

pub(crate) struct Toile {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) ech: f32,
    px: Vec<Coul>,
}

/// Ancrage horizontal d'un texte.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Ancre {
    Gauche,
    Centre,
    Droite,
}

impl Toile {
    /// Toile de `demi_l` × `demi_h` unités de part et d'autre du centre.
    pub(crate) fn new(demi_l: f32, demi_h: f32, ech: f32) -> Self {
        let w = (2.0 * demi_l * ech).round() as usize;
        let h = (2.0 * demi_h * ech).round() as usize;
        Self { w, h, ech, px: vec![[0.0; 4]; w * h] }
    }

    /// Toile carrée.
    pub(crate) fn carree(demi: f32, ech: f32) -> Self {
        Self::new(demi, demi, ech)
    }

    /// Centre du pixel (i, j) en unités.
    fn point(&self, i: usize, j: usize) -> Vec2 {
        Vec2::new((i as f32 + 0.5 - self.w as f32 / 2.0) / self.ech, (self.h as f32 / 2.0 - (j as f32 + 0.5)) / self.ech)
    }

    /// Pose une couleur (non prémultipliée) avec une couverture.
    #[inline]
    fn poser(&mut self, k: usize, c: Coul, cov: f32) {
        let a = c[3] * cov;
        if a <= 0.0 {
            return;
        }
        let d = &mut self.px[k];
        let inv = 1.0 - a;
        d[0] = c[0] * a + d[0] * inv;
        d[1] = c[1] * a + d[1] * inv;
        d[2] = c[2] * a + d[2] * inv;
        d[3] = a + d[3] * inv;
    }

    /// Remplit une forme donnée par sa distance signée (unités, < 0 dedans),
    /// dans la boîte [min, max], avec une couleur fonction du point.
    pub(crate) fn forme(&mut self, min: Vec2, max: Vec2, sdf: impl Fn(Vec2) -> f32, coul: impl Fn(Vec2) -> Coul) {
        let (w, h, e) = (self.w as f32, self.h as f32, self.ech);
        let i0 = ((min.x * e + w / 2.0).floor() - 1.0).clamp(0.0, w) as usize;
        let i1 = ((max.x * e + w / 2.0).ceil() + 1.0).clamp(0.0, w) as usize;
        let j0 = ((h / 2.0 - max.y * e).floor() - 1.0).clamp(0.0, h) as usize;
        let j1 = ((h / 2.0 - min.y * e).ceil() + 1.0).clamp(0.0, h) as usize;
        for j in j0..j1 {
            for i in i0..i1 {
                let p = self.point(i, j);
                let cov = (0.5 - sdf(p) * e).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.poser(j * self.w + i, coul(p), cov);
                }
            }
        }
    }

    /// Toute la toile.
    fn boite(&self) -> (Vec2, Vec2) {
        let d = Vec2::new(self.w as f32, self.h as f32) / (2.0 * self.ech);
        (-d, d)
    }

    pub(crate) fn disque(&mut self, c: Vec2, r: f32, coul: Coul) {
        self.forme(c - r, c + r, |p| p.distance(c) - r, |_| coul);
    }

    /// Disque à remplissage variable (dégradés).
    pub(crate) fn disque_f(&mut self, c: Vec2, r: f32, coul: impl Fn(Vec2) -> Coul) {
        self.forme(c - r, c + r, |p| p.distance(c) - r, coul);
    }

    pub(crate) fn anneau(&mut self, c: Vec2, r0: f32, r1: f32, coul: Coul) {
        self.forme(c - r1, c + r1, |p| { let d = p.distance(c); (r0 - d).max(d - r1) }, |_| coul);
    }

    pub(crate) fn anneau_f(&mut self, c: Vec2, r0: f32, r1: f32, coul: impl Fn(Vec2) -> Coul) {
        self.forme(c - r1, c + r1, |p| { let d = p.distance(c); (r0 - d).max(d - r1) }, coul);
    }

    /// Arc de couronne centré à l'origine entre deux angles d'aiguille.
    pub(crate) fn arc(&mut self, r0: f32, r1: f32, phi0: f32, phi1: f32, coul: Coul) {
        let (a0, a1) = if phi0 < phi1 { (phi0, phi1) } else { (phi1, phi0) };
        let mil = (a0 + a1) / 2.0;
        let demi = (a1 - a0) / 2.0;
        self.forme(Vec2::splat(-r1), Vec2::splat(r1), |p| {
            let d = p.length();
            let mut a = angle_de(p) - mil;
            a = (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let da = (a.abs() - demi) * d.max(1e-3);
            (r0 - d).max(d - r1).max(da)
        }, |_| coul);
    }

    /// Polygone convexe (sommets dans n'importe quel sens).
    pub(crate) fn poly(&mut self, pts: &[Vec2], coul: Coul) {
        self.poly_f(pts, |_| coul);
    }

    pub(crate) fn poly_f(&mut self, pts: &[Vec2], coul: impl Fn(Vec2) -> Coul) {
        let n = pts.len();
        let mut aire = 0.0;
        for i in 0..n {
            aire += pts[i].perp_dot(pts[(i + 1) % n]);
        }
        let s = if aire >= 0.0 { 1.0 } else { -1.0 };
        let bords: Vec<(Vec2, Vec2)> = (0..n)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                // Normale sortante.
                let t = (b - a).normalize_or_zero();
                (a, Vec2::new(t.y, -t.x) * s)
            })
            .collect();
        let min = pts.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
        let max = pts.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
        self.forme(min, max, |p| bords.iter().fold(f32::MIN, |m, (a, nrm)| m.max((p - *a).dot(*nrm))), coul);
    }

    /// Trait droit à bouts carrés, de `a` à `b`.
    pub(crate) fn trait_(&mut self, a: Vec2, b: Vec2, larg: f32, coul: Coul) {
        let t = (b - a).normalize_or(Vec2::Y);
        let n = Vec2::new(-t.y, t.x) * larg / 2.0;
        self.poly(&[a - n, b - n, b + n, a + n], coul);
    }

    /// Trait à bouts ronds.
    pub(crate) fn capsule(&mut self, a: Vec2, b: Vec2, larg: f32, coul: Coul) {
        let r = larg / 2.0;
        let ab = b - a;
        let l2 = ab.length_squared().max(1e-6);
        self.forme(a.min(b) - r, a.max(b) + r, |p| {
            let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
            p.distance(a + ab * t) - r
        }, |_| coul);
    }

    /// Graduation radiale à l'angle `phi`, de `r0` à `r1`.
    pub(crate) fn grad(&mut self, phi: f32, r0: f32, r1: f32, larg: f32, coul: Coul) {
        self.trait_(dir(phi) * r0, dir(phi) * r1, larg, coul);
    }

    /// Rectangle à coins arrondis (centre, demi-taille, rayon).
    pub(crate) fn rect_arrondi(&mut self, c: Vec2, demi: Vec2, r: f32, coul: Coul) {
        self.rect_arrondi_f(c, demi, r, |_| coul);
    }

    pub(crate) fn rect_arrondi_f(&mut self, c: Vec2, demi: Vec2, r: f32, coul: impl Fn(Vec2) -> Coul) {
        self.forme(c - demi, c + demi, |p| {
            let q = (p - c).abs() - demi + r;
            q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - r
        }, coul);
    }

    /// Remplit toute la toile (fond).
    pub(crate) fn fond(&mut self, coul: impl Fn(Vec2) -> Coul) {
        let (a, b) = self.boite();
        self.forme(a, b, |_| -1.0, coul);
    }

    /// Ombre douce d'un disque (halo sombre décalé).
    pub(crate) fn ombre_disque(&mut self, c: Vec2, r: f32, flou: f32, force: f32) {
        self.forme(c - r - flou, c + r + flou, |p| p.distance(c) - r - flou, |p| {
            let d = (p.distance(c) - r).max(0.0) / flou;
            [0.0, 0.0, 0.0, force * (1.0 - d).clamp(0.0, 1.0).powi(2)]
        });
    }

    /// Largeur d'un texte (unités) à la taille `taille` (hauteur de corps, unités).
    pub(crate) fn largeur_texte(&self, txt: &str, taille: f32, serre: f32) -> f32 {
        let f = police();
        let px = taille * self.ech;
        let mut l = 0.0;
        let mut prec: Option<char> = None;
        for ch in txt.chars() {
            if let Some(p) = prec {
                l += f.horizontal_kern(p, ch, px).unwrap_or(0.0);
            }
            l += f.metrics(ch, px).advance_width + serre * self.ech;
            prec = Some(ch);
        }
        (l - if txt.is_empty() { 0.0 } else { serre * self.ech }) / self.ech
    }

    /// Texte centré verticalement sur `pos` (hauteur des capitales), tourné de
    /// `rot` (rad, sens trigonométrique), étiré horizontalement de `etire`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn texte_ex(&mut self, txt: &str, pos: Vec2, taille: f32, rot: f32, ancre: Ancre, etire: f32, serre: f32, coul: Coul) {
        let f = police();
        let px = taille * self.ech;
        let cap = 0.727 * px; // hauteur des capitales d'Inter (em)
        let larg = self.largeur_texte(txt, taille, serre) * self.ech * etire;
        let x0 = match ancre {
            Ancre::Gauche => 0.0,
            Ancre::Centre => -larg / 2.0,
            Ancre::Droite => -larg,
        };
        let (s, c) = rot.sin_cos();
        let mut x = x0;
        let mut prec: Option<char> = None;
        for ch in txt.chars() {
            if let Some(p) = prec {
                x += f.horizontal_kern(p, ch, px).unwrap_or(0.0) * etire;
            }
            let (m, bmp) = f.rasterize(ch, px);
            if m.width > 0 && m.height > 0 {
                // Coin bas-gauche du glyphe, repère « texte » en pixels (y vers le haut).
                let gx = x + m.xmin as f32 * etire;
                let gy = m.ymin as f32 - cap / 2.0;
                self.blit_glyphe(&bmp, m.width, m.height, gx, gy, etire, pos, s, c, coul);
            }
            x += (m.advance_width + serre * self.ech) * etire;
            prec = Some(ch);
        }
    }

    /// Texte simple, centré, droit.
    #[allow(dead_code)]
    pub(crate) fn texte(&mut self, txt: &str, pos: Vec2, taille: f32, coul: Coul) {
        self.texte_ex(txt, pos, taille, 0.0, Ancre::Centre, 1.0, 0.0, coul);
    }

    /// Texte étroit (chiffres de cadran, police « condensée »).
    pub(crate) fn texte_etroit(&mut self, txt: &str, pos: Vec2, taille: f32, rot: f32, coul: Coul) {
        self.texte_ex(txt, pos, taille, rot, Ancre::Centre, 0.86, -0.02 * taille, coul);
    }

    /// Pose un glyphe (couverture 8 bits) par échantillonnage bilinéaire inverse.
    #[allow(clippy::too_many_arguments)]
    fn blit_glyphe(&mut self, bmp: &[u8], gw: usize, gh: usize, gx: f32, gy: f32, etire: f32, pos: Vec2, s: f32, c: f32, coul: Coul) {
        // Repère texte (pixels) → toile (pixels) : rotation puis translation.
        let centre = Vec2::new(self.w as f32 / 2.0 + pos.x * self.ech, self.h as f32 / 2.0 - pos.y * self.ech);
        let vers_toile = |tx: f32, ty: f32| centre + Vec2::new(tx * c - ty * s, -(tx * s + ty * c));
        let coins = [
            vers_toile(gx, gy),
            vers_toile(gx + gw as f32 * etire, gy),
            vers_toile(gx, gy + gh as f32),
            vers_toile(gx + gw as f32 * etire, gy + gh as f32),
        ];
        let min = coins.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p)).floor() - 1.0;
        let max = coins.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p)).ceil() + 1.0;
        let echant = |u: f32, v: f32| -> f32 {
            // u, v en pixels du glyphe (v depuis le haut du bitmap).
            let (u, v) = (u - 0.5, v - 0.5);
            let (u0, v0) = (u.floor(), v.floor());
            let (fu, fv) = (u - u0, v - v0);
            let lire = |x: f32, y: f32| -> f32 {
                if x < 0.0 || y < 0.0 || x >= gw as f32 || y >= gh as f32 {
                    0.0
                } else {
                    bmp[y as usize * gw + x as usize] as f32 / 255.0
                }
            };
            let a = lire(u0, v0) * (1.0 - fu) + lire(u0 + 1.0, v0) * fu;
            let b = lire(u0, v0 + 1.0) * (1.0 - fu) + lire(u0 + 1.0, v0 + 1.0) * fu;
            a * (1.0 - fv) + b * fv
        };
        for j in (min.y.max(0.0) as usize)..(max.y.min(self.h as f32) as usize) {
            for i in (min.x.max(0.0) as usize)..(max.x.min(self.w as f32) as usize) {
                let d = Vec2::new(i as f32 + 0.5, j as f32 + 0.5) - centre;
                // Inverse de la rotation (repère texte, y vers le haut).
                let (dx, dy) = (d.x, -d.y);
                let tx = dx * c + dy * s;
                let ty = -dx * s + dy * c;
                let u = (tx - gx) / etire;
                let v = gh as f32 - (ty - gy);
                let cov = echant(u, v);
                if cov > 0.0 {
                    self.poser(j * self.w + i, coul, cov);
                }
            }
        }
    }

    /// Texte posé le long d'un cadran (centre à `r`, angle d'aiguille `phi`),
    /// lettres droites (lecture horizontale).
    pub(crate) fn chiffre(&mut self, txt: &str, phi: f32, r: f32, taille: f32, coul: Coul) {
        self.texte_etroit(txt, dir(phi) * r, taille, 0.0, coul);
    }

    /// Texte radial : le haut des lettres tourné vers l'extérieur (roses de cap).
    pub(crate) fn chiffre_radial(&mut self, txt: &str, phi: f32, r: f32, taille: f32, coul: Coul) {
        self.texte_etroit(txt, dir(phi) * r, taille, phi, coul);
    }

    /// Image Bevy (sRGB, alpha non prémultiplié).
    pub(crate) fn image(&self) -> Image {
        let mut data = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            let a = p[3];
            let (r, g, b) = if a > 1e-4 { (p[0] / a, p[1] / a, p[2] / a) } else { (0.0, 0.0, 0.0) };
            for v in [r, g, b, a] {
                data.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        Image::new(
            Extent3d { width: self.w as u32, height: self.h as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }

    /// Couleur (non prémultipliée) au point `p` (essais).
    #[cfg(test)]
    pub(crate) fn lire(&self, p: Vec2) -> Coul {
        let i = ((p.x * self.ech + self.w as f32 / 2.0) as usize).min(self.w - 1);
        let j = ((self.h as f32 / 2.0 - p.y * self.ech) as usize).min(self.h - 1);
        let v = self.px[j * self.w + i];
        if v[3] > 1e-4 { [v[0] / v[3], v[1] / v[3], v[2] / v[3], v[3]] } else { [0.0; 4] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disque_anticrenele() {
        let mut t = Toile::carree(10.0, 2.0);
        t.disque(Vec2::ZERO, 5.3, rgb(1.0, 0.0, 0.0));
        let c = t.lire(Vec2::ZERO);
        assert!((c[0] - 1.0).abs() < 1e-4 && (c[3] - 1.0).abs() < 1e-4, "{c:?}");
        assert_eq!(t.lire(Vec2::new(8.0, 0.0))[3], 0.0);
        // Bord : couverture partielle.
        let mut demi = 0;
        for i in 0..t.w {
            let a = t.px[(t.h / 2) * t.w + i][3];
            if a > 0.05 && a < 0.95 {
                demi += 1;
            }
        }
        assert!(demi >= 2, "bords lissés : {demi}");
    }

    #[test]
    fn texte_visible_et_centre() {
        let mut t = Toile::new(30.0, 10.0, 3.0);
        t.texte("88", Vec2::ZERO, 10.0, rgb(1.0, 1.0, 1.0));
        let total: f32 = t.px.iter().map(|p| p[3]).sum();
        assert!(total > 100.0, "le texte est dessiné");
        // Symétrie gauche/droite approximative.
        let (mut g, mut d) = (0.0, 0.0);
        for j in 0..t.h {
            for i in 0..t.w {
                let a = t.px[j * t.w + i][3];
                if i < t.w / 2 { g += a } else { d += a }
            }
        }
        assert!((g - d).abs() / (g + d) < 0.1, "{g} / {d}");
    }

    #[test]
    fn arc_dans_son_secteur() {
        let mut t = Toile::carree(20.0, 2.0);
        // Arc de midi à 3 h (angles d'aiguille 0 → -90°).
        t.arc(10.0, 15.0, 0.0, -std::f32::consts::FRAC_PI_2, rgb(0.0, 1.0, 0.0));
        assert!(t.lire(dir(-0.7) * 12.5)[3] > 0.9);
        assert!(t.lire(dir(0.7) * 12.5)[3] < 0.1);
    }
}
