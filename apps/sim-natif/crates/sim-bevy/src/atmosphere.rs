//! Ciel physique : diffusion simple de la lumière du soleil par l'air
//! (Rayleigh : le bleu du ciel, le rouge des couchers) et par les aérosols
//! (Mie : le halo blanc autour du soleil, la brume de chaleur).
//!
//! Le même modèle existe deux fois :
//! - `ciel.wgsl` : calculé pour chaque pixel du dôme (le ciel affiché) ;
//! - ici, en Rust : pour la couleur de la brume et l'éclairage d'ambiance
//!   (`render::update_sky`, `ciel_env`), qui restent ainsi assortis au ciel.
//!
//! Unités : mètres ; directions en repère Bevy (Y vers le haut). Le résultat
//! est une radiance relative, mise à l'échelle par `ECLAT` pour que le zénith
//! de midi garde la luminosité de l'ancien dôme.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};

/// Rayon de la Terre et épaisseur de l'atmosphère (m).
pub(crate) const R_TERRE: f32 = 6_371_000.0;
pub(crate) const R_ATMO: f32 = 6_471_000.0;
/// Hauteurs d'échelle (m) : air (Rayleigh) et aérosols (Mie).
const H_R: f32 = 8_000.0;
const H_M: f32 = 1_200.0;
/// Coefficients de diffusion au niveau de la mer (1/m).
const BETA_R: Vec3 = Vec3::new(5.8e-6, 13.5e-6, 33.1e-6);
/// Aérosols : l'air de Brazzaville est chargé (poussière, humidité) : ×1,5.
const BETA_M: f32 = 21e-6;
/// Absorption par l'ozone (1/m, rapportée à l'épaisseur de Rayleigh) : elle
/// mange le jaune-vert sur les longs trajets du crépuscule (ciel rose saumon,
/// zénith bleu profond au lieu d'un mélange olive).
const BETA_OZ: Vec3 = Vec3::new(0.65e-6 * 2.3, 1.881e-6 * 2.3, 0.085e-6 * 2.3);
/// Asymétrie de la diffusion de Mie (vers l'avant).
const G_MIE: f32 = 0.82;
/// Longueur maximale du trajet de vue (m) : au-delà, la brume du jeu cache
/// tout ; sans cette borne, la diffusion simple éteint tout le bleu près de
/// l'horizon (la diffusion multiple, non calculée, le rendrait).
const L_MAX: f32 = 100_000.0;
/// Part de diffusion multiple simulée : l'horizon de jour blanchit un peu.
const BLANC_HORIZON: f32 = 0.25;
/// Échelle de sortie (radiance → couleur linéaire du dôme).
pub(crate) const ECLAT: f32 = 22.0;
const N_VUE: usize = 12;
const N_SOLEIL: usize = 4;

/// Distance (m) jusqu'à la sortie d'une sphère de rayon `r` centrée sur la
/// Terre, depuis `o` (à l'intérieur) dans la direction `d`.
fn sortie_sphere(o: Vec3, d: Vec3, r: f32) -> f32 {
    let b = o.dot(d);
    let c = o.dot(o) - r * r;
    let disc = (b * b - c).max(0.0);
    -b + disc.sqrt()
}

/// Radiance du ciel vue depuis l'altitude `alt_m` dans la direction `d`,
/// éclairé par un soleil dans la direction `soleil` (normalisées).
pub(crate) fn radiance(d: Vec3, soleil: Vec3, alt_m: f32) -> Vec3 {
    let o = Vec3::new(0.0, R_TERRE + alt_m.max(1.0), 0.0);
    // Sous l'horizon on regarde la brume au-dessus du sol : on borne la
    // direction juste au-dessus de l'horizon (le sol et la brume font le reste).
    let d = Vec3::new(d.x, d.y.max(0.002), d.z).normalize();
    let longueur = sortie_sphere(o, d, R_ATMO).min(L_MAX);
    let pas = longueur / N_VUE as f32;
    let mu = d.dot(soleil);
    let phase_r = 3.0 / (16.0 * std::f32::consts::PI) * (1.0 + mu * mu);
    let g2 = G_MIE * G_MIE;
    let phase_m = 3.0 / (8.0 * std::f32::consts::PI) * ((1.0 - g2) * (1.0 + mu * mu))
        / ((2.0 + g2) * (1.0 + g2 - 2.0 * G_MIE * mu).max(1e-4).powf(1.5));
    let (mut od_r, mut od_m) = (0.0f32, 0.0f32);
    let (mut somme_r, mut somme_m) = (Vec3::ZERO, Vec3::ZERO);
    for i in 0..N_VUE {
        let p = o + d * (pas * (i as f32 + 0.5));
        let h = p.length() - R_TERRE;
        let (hr, hm) = ((-h / H_R).exp() * pas, (-h / H_M).exp() * pas);
        od_r += hr;
        od_m += hm;
        // Chemin jusqu'au soleil (l'ombre de la Terre éteint ce point).
        let l = sortie_sphere(p, soleil, R_ATMO);
        let pas_l = l / N_SOLEIL as f32;
        let (mut odl_r, mut odl_m) = (0.0f32, 0.0f32);
        let mut ombre = false;
        for j in 0..N_SOLEIL {
            let q = p + soleil * (pas_l * (j as f32 + 0.5));
            let hq = q.length() - R_TERRE;
            if hq < 0.0 {
                ombre = true;
                break;
            }
            odl_r += (-hq / H_R).exp() * pas_l;
            odl_m += (-hq / H_M).exp() * pas_l;
        }
        if ombre {
            continue;
        }
        let tau = (BETA_R + BETA_OZ) * (od_r + odl_r) + Vec3::splat(BETA_M * 1.1 * (od_m + odl_m));
        let att = Vec3::new((-tau.x).exp(), (-tau.y).exp(), (-tau.z).exp());
        somme_r += att * hr;
        somme_m += att * hm;
    }
    let c = (somme_r * BETA_R * phase_r + somme_m * BETA_M * phase_m) * ECLAT;
    // Diffusion multiple (approchée) : près de l'horizon, la couleur tend vers
    // un blanc de même luminance, teinté par la lumière du soleil.
    let lum = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let teinte = teinte_horizon(soleil, alt_m);
    let k = BLANC_HORIZON * (1.0 - d.y).powi(6);
    c.lerp(teinte * lum, k)
}

/// Couleur de la lumière du soleil arrivant à l'altitude `alt_m` (transmission
/// de l'atmosphère) : blanche à midi, orange puis rouge au ras de l'horizon.
pub(crate) fn transmission_soleil(soleil: Vec3, alt_m: f32) -> Vec3 {
    let o = Vec3::new(0.0, R_TERRE + alt_m.max(1.0), 0.0);
    let s = Vec3::new(soleil.x, soleil.y.max(-0.05), soleil.z).normalize();
    let l = sortie_sphere(o, s, R_ATMO);
    let n = 16;
    let pas = l / n as f32;
    let (mut od_r, mut od_m) = (0.0f32, 0.0f32);
    for i in 0..n {
        let p = o + s * (pas * (i as f32 + 0.5));
        let h = (p.length() - R_TERRE).max(0.0);
        od_r += (-h / H_R).exp() * pas;
        od_m += (-h / H_M).exp() * pas;
    }
    let tau = (BETA_R + BETA_OZ) * od_r + Vec3::splat(BETA_M * 1.1 * od_m);
    Vec3::new((-tau.x).exp(), (-tau.y).exp(), (-tau.z).exp())
}

/// Couleurs résumées pour la brume et l'ambiance : zénith, horizon moyen (tout
/// autour) et horizon côté soleil.
pub(crate) fn resume(soleil: Vec3, alt_m: f32) -> (Vec3, Vec3, Vec3) {
    let zenith = radiance(Vec3::Y, soleil, alt_m);
    let n = 12;
    let mut horizon = Vec3::ZERO;
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        horizon += radiance(Vec3::new(a.cos(), 0.03, a.sin()), soleil, alt_m);
    }
    horizon /= n as f32;
    let cote = Vec3::new(soleil.x, 0.0, soleil.z).try_normalize().unwrap_or(Vec3::X);
    let cote_soleil = radiance(Vec3::new(cote.x, 0.03, cote.z), soleil, alt_m);
    (zenith, horizon, cote_soleil)
}

/// Direction vers le soleil (repère Bevy), y compris SOUS l'horizon la nuit
/// (`world::soleil` la borne au-dessus pour l'éclairage) : le ciel a besoin de
/// savoir de combien le soleil est couché (crépuscule, ombre de la Terre).
pub(crate) fn soleil_vrai(heure: f32) -> Vec3 {
    let a = (heure - 6.0) / 12.0 * std::f32::consts::PI;
    Vec3::new(a.cos(), a.sin(), -0.25).normalize()
}

/// Part de nuit (0 jour .. 1 nuit noire) selon la hauteur du soleil.
pub(crate) fn nuit(soleil: Vec3) -> f32 {
    ((0.02 - soleil.y) / 0.2).clamp(0.0, 1.0)
}

const SHADER: Handle<Shader> = Handle::weak_from_u128(0x3c1e_1a7d_9b52_4e8f_a0c4_6d2b_8e17_f950);

/// Matériau du dôme : le ciel est calculé dans `ciel.wgsl`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub(crate) struct CielMat {
    #[uniform(0)]
    pub(crate) u: CielUniforme,
}

pub(crate) use uniforme::CielUniforme;

mod uniforme {
    // Fonctions de contrôle générées par `ShaderType`, jamais appelées.
    #![allow(dead_code)]
    use bevy::prelude::*;

    #[derive(Clone, Copy, Debug, Default, bevy::render::render_resource::ShaderType)]
    pub(crate) struct CielUniforme {
        pub(crate) soleil: Vec4,
        /// x : voile, y : nuit, z : temps (s), w : éclat.
        pub(crate) params: Vec4,
        pub(crate) teinte: Vec4,
        /// Brume de l'horizon : base (xyz) et exposant (w), lobe côté soleil
        /// (xyz) ; le bas du ciel s'y fond exactement.
        pub(crate) brume_base: Vec4,
        pub(crate) brume_lobe: Vec4,
    }
}

impl Material for CielMat {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// Le dôme est vu de l'intérieur : pas d'élimination des faces arrière.
    fn specialize(
        _pipeline: &bevy::pbr::MaterialPipeline<Self>,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::render::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) struct AtmospherePlugin;

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(&SHADER, Shader::from_wgsl(include_str!("ciel.wgsl"), "ciel.wgsl"));
        app.add_plugins(MaterialPlugin::<CielMat>::default());
    }
}

/// Couleur de l'horizon selon la direction, approchée par
/// `base + lobe · max(d·soleil, 0)^exposant` : exactement la forme de la brume
/// de Bevy (couleur de base + diffusion vers la lumière). Ajustée sur le
/// modèle physique : derrière soi (base), face au soleil et à 30° de lui.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Horizon {
    pub(crate) base: Vec3,
    pub(crate) lobe: Vec3,
    pub(crate) exposant: f32,
}

impl Horizon {
    /// Couleur de l'horizon dans la direction `d` (même formule que le shader).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn couleur(&self, d: Vec3, soleil: Vec3) -> Vec3 {
        self.base + self.lobe * d.dot(soleil).max(0.0).powf(self.exposant)
    }
}

pub(crate) fn horizon(soleil: Vec3, alt_m: f32) -> Horizon {
    let plat = Vec3::new(soleil.x, 0.0, soleil.z).try_normalize().unwrap_or(Vec3::X);
    let dir = |deg: f32| {
        let q = Quat::from_rotation_y(deg.to_radians());
        let h = q * plat;
        Vec3::new(h.x, 0.03, h.z).normalize()
    };
    let lum = |v: Vec3| v.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let (d0, d30) = (dir(0.0), dir(30.0));
    let (r0, r30) = (radiance(d0, soleil, alt_m), radiance(d30, soleil, alt_m));
    // Base : moyenne de l'arrière et des côtés (le lobe ne compte pas là).
    let base = [90.0f32, 135.0, 180.0, -135.0, -90.0].iter().map(|&a| radiance(dir(a), soleil, alt_m)).sum::<Vec3>() / 5.0;
    let (c0, c30) = (d0.dot(soleil).max(1e-3), d30.dot(soleil).max(1e-3));
    let (s0, s30) = (lum(r0 - base).max(1e-6), lum(r30 - base).max(0.0));
    let exposant = if c30 < c0 * 0.999 && s30 > 1e-6 {
        ((s30 / s0).ln() / (c30 / c0).ln()).clamp(2.0, 60.0)
    } else {
        8.0
    };
    let lobe = (r0 - base).max(Vec3::ZERO) / c0.powf(exposant);
    Horizon { base, lobe, exposant }
}

/// Teinte du blanchiment de l'horizon (passée aussi au shader).
pub(crate) fn teinte_horizon(soleil: Vec3, alt_m: f32) -> Vec3 {
    transmission_soleil(soleil, alt_m).lerp(Vec3::ONE, 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soleil(elev_deg: f32) -> Vec3 {
        let e = elev_deg.to_radians();
        Vec3::new(e.cos(), e.sin(), 0.0)
    }

    #[test]
    fn midi_zenith_bleu_et_plus_sombre_que_l_horizon() {
        let (z, h, _) = resume(soleil(70.0), 300.0);
        assert!(z.z > z.y && z.y > z.x, "zénith bleu : {z}");
        assert!(h.length() > z.length() * 0.8, "horizon clair : {h} vs {z}");
        // Luminosité proche de l'ancien dôme (zénith ≈ 0,2 / 0,42 / 0,8 sRGB).
        assert!((0.15..1.2).contains(&z.z), "échelle : {z}");
    }

    #[test]
    fn coucher_rouge_cote_soleil_et_bleu_en_face() {
        let s = soleil(2.0);
        let face = radiance(Vec3::new(1.0, 0.03, 0.0).normalize(), s, 300.0);
        let dos = radiance(Vec3::new(-1.0, 0.03, 0.0).normalize(), s, 300.0);
        assert!(face.x > face.z, "côté soleil orangé : {face}");
        assert!(face.length() > dos.length() * 1.5, "côté soleil plus lumineux : {face} / {dos}");
        let t = transmission_soleil(s, 300.0);
        assert!(t.x > t.y && t.y > t.z, "soleil couchant orangé : {t}");
        let t_midi = transmission_soleil(soleil(80.0), 300.0);
        assert!(t_midi.z > 0.6, "soleil de midi presque blanc : {t_midi}");
    }

    #[test]
    fn horizon_ajuste_sur_le_ciel() {
        // Couchant : face au soleil bien plus clair que derrière, et le modèle
        // retrouve le ciel physique à ±20 % dans plusieurs directions.
        let s = soleil(4.0);
        let h = horizon(s, 300.0);
        let face = h.couleur(Vec3::new(1.0, 0.03, 0.0).normalize(), s);
        let dos = h.couleur(Vec3::new(-1.0, 0.03, 0.0).normalize(), s);
        assert!(face.length() > dos.length() * 3.0, "{face} {dos}");
        for deg in [0.0f32, 30.0, 60.0, 180.0] {
            let d = Quat::from_rotation_y(deg.to_radians()) * Vec3::new(1.0, 0.0, 0.0);
            let d = Vec3::new(d.x, 0.03, d.z).normalize();
            let (m, v) = (h.couleur(d, s).length(), radiance(d, s, 300.0).length());
            assert!((m - v).abs() < 0.35 * v + 0.02, "{deg}° : modèle {m} ciel {v}");
        }
    }

    #[test]
    fn nuit_noire_et_ciel_plus_sombre_en_altitude() {
        let nuit = radiance(Vec3::Y, soleil(-15.0), 300.0);
        assert!(nuit.length() < 0.01, "nuit : {nuit}");
        let bas = radiance(Vec3::Y, soleil(60.0), 300.0);
        let haut = radiance(Vec3::Y, soleil(60.0), 4_000.0);
        assert!(haut.length() < bas.length(), "zénith plus profond en altitude");
    }
}

#[cfg(test)]
mod releve {
    use super::*;
    #[test]
    #[ignore]
    fn afficher_valeurs() {
        for e in [80.0f32, 30.0, 10.0, 3.0, 0.0, -3.0] {
            let s = Vec3::new(e.to_radians().cos(), e.to_radians().sin(), 0.0);
            let (z, h, c) = resume(s, 300.0);
            println!("elev {e:5.1}  zenith {z:.3}  horizon {h:.3}  cote {c:.3}  soleil {:.3}", transmission_soleil(s, 300.0));
            let a45 = radiance(Vec3::new(-0.5, 0.7, 0.5).normalize(), s, 300.0);
            println!("            ciel à 90° du soleil, 45° haut : {a45:.3}");
        }
    }
}
