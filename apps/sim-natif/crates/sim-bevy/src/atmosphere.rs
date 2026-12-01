//! Ciel physique : la lumière du soleil diffusée par l'air (Rayleigh : le bleu
//! du ciel, le rouge des couchers), par les aérosols (Mie : le halo blanc
//! autour du soleil, la brume de chaleur) et absorbée par la couche d'ozone
//! (vers 25 km : le bleu profond du zénith au crépuscule).
//!
//! Le même modèle existe deux fois :
//! - `ciel.wgsl` : calculé pour chaque pixel du dôme (le ciel affiché) ;
//! - ici, en Rust : pour la couleur de la brume et l'éclairage d'ambiance
//!   (`render::update_sky`, `ciel_env`), qui restent ainsi assortis au ciel.
//!
//! Ce qui le rend fidèle au vrai ciel :
//! - **trajets complets** jusqu'au bord de l'atmosphère (plus de borne à
//!   100 km), calculés de façon exacte par la fonction de Chapman (épaisseur
//!   d'air traversée sur une Terre ronde) : l'horizon blanchit tout seul ;
//! - **ombre de la Terre** exacte (rayon qui touche le sol) ;
//! - **diffusion multiple** approchée : la lumière déjà diffusée une fois
//!   éclaire à son tour l'air (et le sol la renvoie) ; sans elle l'horizon
//!   est trop sombre et le crépuscule tombe d'un coup ;
//! - **soleil astronomique** : vraie date, vraie latitude et longitude de la
//!   région, équation du temps, réfraction près de l'horizon.
//!
//! Unités : mètres ; directions en repère Bevy (x = est, y = haut, z = sud).
//! Le résultat est une radiance relative, mise à l'échelle par `ECLAT`.

use std::sync::atomic::{AtomicU32, Ordering};

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};

/// Rayon de la Terre et du sommet de l'atmosphère (m).
pub(crate) const R_TERRE: f32 = 6_371_000.0;
pub(crate) const R_ATMO: f32 = 6_471_000.0;
/// Hauteurs d'échelle (m) : air (Rayleigh) et aérosols (Mie : poussières et
/// fumées de brousse montent plus haut qu'en Europe).
const H_R: f32 = 8_000.0;
const H_M: f32 = 1_600.0;
/// Diffusion de Rayleigh au niveau de la mer (1/m) pour 680, 550 et 440 nm.
const BETA_R: Vec3 = Vec3::new(5.802e-6, 13.558e-6, 33.1e-6);
/// Aérosols : l'air de Brazzaville est chargé (poussière, humidité, feux de
/// brousse) : environ 5 fois l'air « standard ». Extinction = 1,11 × diffusion.
const BETA_M: f32 = 21e-6;
const EXT_M: f32 = 1.11;
/// Absorption de l'ozone (1/m à densité 1), couche centrée à 25 km, d'une
/// épaisseur équivalente de 15 km (profil en triangle de 10 à 40 km).
const BETA_OZ: Vec3 = Vec3::new(0.650e-6, 1.881e-6, 0.085e-6);
const OZ_ALT: f32 = 25_000.0;
const OZ_COLONNE: f32 = 15_000.0;
/// Asymétrie de la diffusion de Mie (vers l'avant).
const G_MIE: f32 = 0.80;
/// Diffusion multiple : gain sur la lumière déjà diffusée une fois, et albédo
/// du sol (savane, forêt, latérite).
const GAIN_MULTIPLE: f32 = 2.5;
const ALBEDO_SOL: f32 = 0.15;
/// Échelle de sortie (radiance → couleur linéaire du dôme).
pub(crate) const ECLAT: f32 = 8.6;
/// Échantillons le long du regard (répartis en carré : serrés près de l'œil).
const N_VUE: usize = 12;
/// Rayon apparent du soleil (rad) : 0,2666°.
pub(crate) const RAYON_SOLEIL: f32 = 0.004_653;
const PI: f32 = std::f32::consts::PI;

/// Distance (m) jusqu'à la sortie d'une sphère de rayon `r` centrée sur la
/// Terre, depuis `o` (à l'intérieur) dans la direction `d`.
fn sortie_sphere(o: Vec3, d: Vec3, r: f32) -> f32 {
    let b = o.dot(d);
    let c = o.dot(o) - r * r;
    let disc = (b * b - c).max(0.0);
    -b + disc.sqrt()
}

/// Fonction de Chapman pour un regard montant :
/// épaisseur d'air traversée rapportée à la verticale, `x` = rayon / hauteur
/// d'échelle, `mu` = cosinus de l'angle au zénith (0..1).
fn chapman(x: f32, mu: f32) -> f32 {
    // Ch = √(πx/2)·erfcx(y), y = √(x/2)·mu ; erfcx encadrée par ses deux
    // bornes classiques, pondérées (erreur < 1 %).
    let y = (x * 0.5).sqrt() * mu;
    let a = 1.0 / (y + (y * y + 2.0).sqrt());
    let b = 1.0 / (y + (y * y + 4.0 / PI).sqrt());
    (2.0 * x).sqrt() * (a + (b - a) / (1.0 + 1.25 * y))
}

/// Colonne d'air (m d'air à la densité du niveau de la mer) de hauteur
/// d'échelle `he`, depuis le rayon `r` dans la direction de cosinus zénithal
/// `mu`, jusqu'à l'espace. Un regard descendant passe par son point le plus
/// bas (rayon r0) puis remonte : 2 × colonne horizontale en r0 − colonne
/// montante opposée. (Le rayon ne doit pas toucher le sol : voir `touche_sol`.)
fn colonne(r: f32, mu: f32, he: f32) -> f32 {
    let e = (-(r - R_TERRE) / he).exp();
    if mu >= 0.0 {
        he * e * chapman(r / he, mu)
    } else {
        let r0 = r * (1.0 - mu * mu).max(0.0).sqrt();
        let e0 = (-(r0 - R_TERRE) / he).exp();
        he * (2.0 * e0 * chapman(r0 / he, 0.0) - e * chapman(r / he, -mu)).max(0.0)
    }
}

/// Colonne d'ozone (m à densité 1) : couche mince à 25 km, traversée d'autant
/// plus en biais que le regard est rasant (au plus ≈ 20 fois la verticale).
fn colonne_ozone(r: f32, mu: f32) -> f32 {
    let ro = R_TERRE + OZ_ALT;
    let r = r.min(ro - 100.0);
    let s = r * (1.0 - mu * mu).max(0.0).sqrt() / ro;
    OZ_COLONNE / (1.0 - s * s).max(0.0025).sqrt()
}

/// Épaisseur optique (par couleur) depuis le rayon `r` jusqu'à l'espace.
fn profondeur(r: f32, mu: f32) -> Vec3 {
    BETA_R * colonne(r, mu, H_R) + Vec3::splat(BETA_M * EXT_M * colonne(r, mu, H_M)) + BETA_OZ * colonne_ozone(r, mu)
}

/// Le rayon issu du rayon `r` (cosinus zénithal `mu`) heurte-t-il la Terre ?
#[cfg(test)]
fn touche_sol(r: f32, mu: f32) -> bool {
    mu < 0.0 && r * r * (1.0 - mu * mu) < R_TERRE * R_TERRE
}

fn exp3(v: Vec3) -> Vec3 {
    Vec3::new((-v.x).exp(), (-v.y).exp(), (-v.z).exp())
}

/// Source isotrope de la diffusion multiple (par unité de diffusion), au
/// rayon `r` avec le soleil à `mu_s` : la lumière déjà diffusée par toute la
/// colonne d'air et celle renvoyée par le sol. Elle s'éteint doucement dans
/// l'ombre de la Terre (le haut du ciel, encore éclairé, la nourrit).
fn source_multiple(r: f32, mu_s: f32) -> Vec3 {
    let mu_h = -(1.0 - (R_TERRE / r).powi(2)).max(0.0).sqrt();
    let ombre = ((mu_s - mu_h) / 0.12 + 1.0).clamp(0.0, 1.0);
    let ts = exp3(profondeur(r, mu_s.max(mu_h + 0.01)));
    let colonne_verticale = BETA_R * H_R + Vec3::splat(BETA_M * H_M);
    ts * (ombre * ombre) * (colonne_verticale * (GAIN_MULTIPLE / (4.0 * PI)) + Vec3::splat(ALBEDO_SOL * mu_s.max(0.0) / (2.0 * PI)))
}

/// Radiance du ciel vue depuis l'altitude `alt_m` dans la direction `d`,
/// éclairé par un soleil dans la direction `soleil` (normalisées).
pub(crate) fn radiance(d: Vec3, soleil: Vec3, alt_m: f32) -> Vec3 {
    let o = Vec3::new(0.0, R_TERRE + alt_m.max(1.0), 0.0);
    // Sous l'horizon on regarde la brume au-dessus du sol : on borne la
    // direction juste au-dessus de l'horizon (le sol et la brume font le reste).
    let d = Vec3::new(d.x, d.y.max(0.002), d.z).normalize();
    let longueur = sortie_sphere(o, d, R_ATMO);
    let tau_o = profondeur(o.y, d.y);
    let mu = d.dot(soleil);
    let phase_r = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
    let g2 = G_MIE * G_MIE;
    let phase_m = 3.0 / (8.0 * PI) * ((1.0 - g2) * (1.0 + mu * mu)) / ((2.0 + g2) * (1.0 + g2 - 2.0 * G_MIE * mu).max(1e-4).powf(1.5));
    let (mut s_r, mut s_m, mut multiple) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
    for i in 0..N_VUE {
        let u = (i as f32 + 0.5) / N_VUE as f32;
        let t = longueur * u * u;
        let dt = 2.0 * longueur * u / N_VUE as f32;
        let p = o + d * t;
        let r = p.length();
        let haut = p / r;
        let h = r - R_TERRE;
        let (dr, dm) = ((-h / H_R).exp() * dt, (-h / H_M).exp() * dt);
        // Transmission de l'œil jusqu'au point (différence des colonnes).
        let tv = exp3((tau_o - profondeur(r, haut.dot(d))).max(Vec3::ZERO));
        let mu_s = haut.dot(soleil);
        // Ombre de la Terre : le soleil se couche pour ce point quand mu_s passe
        // sous l'horizon local mu_h. Fondu sur ~1° (taille du disque, réfraction
        // et finesse de l'échantillonnage : sinon une courbe nette barre le ciel).
        let mu_h = -(1.0 - (R_TERRE / r).powi(2)).max(0.0).sqrt();
        let eclaire = ((mu_s - mu_h) / 0.018 + 0.5).clamp(0.0, 1.0);
        if eclaire > 0.0 {
            let ts = exp3(profondeur(r, mu_s.max(mu_h + 1e-4))) * eclaire;
            s_r += tv * ts * dr;
            s_m += tv * ts * dm;
        }
        multiple += tv * source_multiple(r, mu_s) * (BETA_R * dr + Vec3::splat(BETA_M * dm));
    }
    (s_r * BETA_R * phase_r + s_m * BETA_M * phase_m + multiple) * ECLAT
}

/// Couleur de la lumière du soleil arrivant à l'altitude `alt_m` (transmission
/// de l'atmosphère) : blanche à midi, orange puis rouge au ras de l'horizon,
/// nulle quand le soleil est couché.
pub(crate) fn transmission_soleil(soleil: Vec3, alt_m: f32) -> Vec3 {
    let r = R_TERRE + alt_m.max(1.0);
    // Le disque a un rayon de 0,27° : il ne disparaît pas d'un coup.
    let mu = soleil.y.max(-0.1);
    let mu_h = -(1.0 - (R_TERRE / r).powi(2)).max(0.0).sqrt();
    let visible = ((mu - mu_h) / (2.0 * RAYON_SOLEIL) + 0.5).clamp(0.0, 1.0);
    exp3(profondeur(r, mu.max(mu_h + 1e-4))) * visible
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

/// Horizon « loin du soleil » : moyenne de l'arrière et des côtés. C'est sur
/// lui que l'œil se règle (le halo du soleil ne doit pas noircir tout le ciel).
pub(crate) fn horizon_hors_soleil(soleil: Vec3, alt_m: f32) -> Vec3 {
    let plat = Vec3::new(soleil.x, 0.0, soleil.z).try_normalize().unwrap_or(Vec3::X);
    [90.0f32, 135.0, 180.0, -135.0, -90.0]
        .iter()
        .map(|&a| {
            let h = Quat::from_rotation_y(a.to_radians()) * plat;
            radiance(Vec3::new(h.x, 0.03, h.z).normalize(), soleil, alt_m)
        })
        .sum::<Vec3>()
        / 5.0
}

// ---------------------------------------------------------------------------
// Soleil astronomique.
// ---------------------------------------------------------------------------

/// Jour de l'année (1..366) du jeu : `ACADEMIE_DATE=MM-JJ` ou `AAAA-MM-JJ`,
/// sinon la date du jour. 0 = pas encore lu.
static JOUR: AtomicU32 = AtomicU32::new(0);

/// Jour de l'année d'une date (calendrier grégorien).
fn jour_de_l_annee(annee: i64, mois: u32, jour: u32) -> u32 {
    const CUMUL: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let bissextile = (annee % 4 == 0 && annee % 100 != 0) || annee % 400 == 0;
    let m = mois.clamp(1, 12);
    CUMUL[(m - 1) as usize] + jour.clamp(1, 31) + u32::from(bissextile && m > 2)
}

/// Date civile (année, mois, jour) d'un nombre de jours depuis le 1/1/1970.
fn date_civile(jours: i64) -> (i64, u32, u32) {
    // Algorithme de H. Hinnant (« days_from_civil » inversé).
    let z = jours + 719_468;
    let ere = z.div_euclid(146_097);
    let doe = z - ere * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + ere * 400 + i64::from(m <= 2), m, d)
}

fn jour_initial() -> u32 {
    if let Ok(v) = std::env::var("ACADEMIE_DATE") {
        let p: Vec<u32> = v.split('-').filter_map(|x| x.trim().parse().ok()).collect();
        match p.as_slice() {
            [a, m, j] => return jour_de_l_annee(*a as i64, *m, *j),
            [m, j] => return jour_de_l_annee(2026, *m, *j),
            _ => {}
        }
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    // Heure d'Afrique de l'Ouest (UTC+1).
    let (a, m, j) = date_civile((secs + 3_600).div_euclid(86_400));
    jour_de_l_annee(a, m, j)
}

/// Jour de l'année courant du jeu.
pub(crate) fn jour_annee() -> u32 {
    let j = JOUR.load(Ordering::Relaxed);
    if j != 0 {
        return j;
    }
    let j = jour_initial();
    JOUR.store(j, Ordering::Relaxed);
    j
}

/// Minuit passé dans le jeu : on change de jour.
pub(crate) fn jour_suivant() {
    let j = jour_annee();
    JOUR.store(if j >= 365 { 1 } else { j + 1 }, Ordering::Relaxed);
}

/// Déclinaison du soleil et équation du temps (min) pour un jour de l'année
/// et une heure UTC (formules de la NOAA).
fn ephemerides(jour: f32, heure_utc: f32) -> (f32, f32) {
    let g = std::f32::consts::TAU / 365.0 * (jour - 1.0 + (heure_utc - 12.0) / 24.0);
    let decl = 0.006_918 - 0.399_912 * g.cos() + 0.070_257 * g.sin() - 0.006_758 * (2.0 * g).cos() + 0.000_907 * (2.0 * g).sin()
        - 0.002_697 * (3.0 * g).cos()
        + 0.001_48 * (3.0 * g).sin();
    let eqt = 229.18 * (0.000_075 + 0.001_868 * g.cos() - 0.032_077 * g.sin() - 0.014_615 * (2.0 * g).cos() - 0.040_849 * (2.0 * g).sin());
    (decl, eqt)
}

/// Direction vers le soleil (repère Bevy : x est, y haut, z sud) à l'heure
/// locale `heure` (UTC+1) du jour `jour`, vue de (`lat`, `lon`) en degrés.
/// Avec la réfraction : près de l'horizon le soleil paraît ~0,5° plus haut.
pub(crate) fn soleil_astro(heure: f32, jour: f32, lat: f32, lon: f32) -> Vec3 {
    let (decl, eqt) = ephemerides(jour, heure - 1.0);
    // Temps solaire vrai (min) et angle horaire (rad, positif l'après-midi).
    let tsv = heure * 60.0 + eqt + 4.0 * lon - 60.0;
    let ha = (tsv / 4.0 - 180.0).to_radians();
    let phi = lat.to_radians();
    let est = -decl.cos() * ha.sin();
    let nord = phi.cos() * decl.sin() - phi.sin() * decl.cos() * ha.cos();
    let haut = phi.sin() * decl.sin() + phi.cos() * decl.cos() * ha.cos();
    let v = Vec3::new(est, haut, -nord).normalize();
    // Réfraction (formule de Bennett), en degrés d'élévation.
    let elev = v.y.clamp(-1.0, 1.0).asin().to_degrees();
    if elev < -2.0 {
        return v;
    }
    let e = elev.max(-1.0);
    let refr = (1.0 / (e + 7.31 / (e + 4.4)).to_radians().tan()) / 60.0;
    let nouvelle = (elev + refr).to_radians();
    let plat = Vec3::new(v.x, 0.0, v.z).try_normalize().unwrap_or(Vec3::X);
    (plat * nouvelle.cos() + Vec3::Y * nouvelle.sin()).normalize()
}

/// Direction vers le soleil (repère Bevy), y compris SOUS l'horizon la nuit
/// (`world::soleil` la borne au-dessus pour l'éclairage) : le ciel a besoin de
/// savoir de combien le soleil est couché (crépuscule, ombre de la Terre).
/// Date du jeu, position de la région active.
pub(crate) fn soleil_vrai(heure: f32) -> Vec3 {
    let r = crate::region::r();
    soleil_astro(heure, jour_annee() as f32, r.lat0 as f32, r.lon0 as f32)
}

/// Angle de rotation de la voûte étoilée (rad) : temps sidéral local.
pub(crate) fn temps_sideral(heure: f32) -> f32 {
    let r = crate::region::r();
    // 0 h sidéral ≈ 0 h UTC à l'équinoxe de mars (jour 80) ; +3,94 min par jour.
    let jours = jour_annee() as f32 - 80.0 + (heure - 1.0) / 24.0;
    let h = (heure - 1.0) + 12.0 + jours * (24.0 / 365.24) + r.lon0 as f32 / 15.0;
    (h / 24.0).fract() * std::f32::consts::TAU
}

/// Part de nuit (0 jour .. 1 nuit noire) selon la hauteur du soleil : de +2°
/// à −12° (fin du crépuscule nautique, plus aucune lueur à l'horizon).
pub(crate) fn nuit(soleil: Vec3) -> f32 {
    ((0.035 - soleil.y) / 0.243).clamp(0.0, 1.0)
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
        /// xyz : direction du soleil ; w : temps sidéral (rad).
        pub(crate) soleil: Vec4,
        /// x : voile, y : nuit, z : temps (s), w : éclat.
        pub(crate) params: Vec4,
        /// x : luminance de l'horizon loin du soleil (ciel couvert) ;
        /// y : latitude (rad) ; z : éclat du disque solaire.
        pub(crate) divers: Vec4,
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
    let base = horizon_hors_soleil(soleil, alt_m);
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

/// Ciel couvert : luminance relative selon la hauteur au-dessus de l'horizon
/// (`y` = sinus de l'élévation) — loi de la CIE : le zénith est 3 fois plus
/// clair que l'horizon. Rapportée à la luminance `l_horizon` de l'horizon
/// clair ; plus le voile est épais, plus le ciel est sombre. Même formule
/// dans `ciel.wgsl`.
pub(crate) fn gris_couvert(l_horizon: f32, y: f32, voile: f32) -> f32 {
    l_horizon * (1.0 + 2.0 * y.clamp(0.0, 1.0)) / 3.0 * 1.6 * (1.0 - 0.5 * voile.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soleil(elev_deg: f32) -> Vec3 {
        let e = elev_deg.to_radians();
        Vec3::new(e.cos(), e.sin(), 0.0)
    }

    fn lum(v: Vec3) -> f32 {
        v.dot(Vec3::new(0.2126, 0.7152, 0.0722))
    }

    /// Colonne d'air par intégration numérique (référence).
    fn colonne_num(r: f32, mu: f32, he: f32) -> f32 {
        let o = Vec3::new(0.0, r, 0.0);
        let d = Vec3::new((1.0 - mu * mu).max(0.0).sqrt(), mu, 0.0);
        let l = sortie_sphere(o, d, R_TERRE + 30.0 * he);
        let n = 20_000;
        (0..n).map(|i| (-((o + d * (l * (i as f32 + 0.5) / n as f32)).length() - R_TERRE) / he).exp() * l / n as f32).sum()
    }

    #[test]
    fn chapman_suit_l_integration() {
        for he in [H_R, H_M] {
            for alt in [10.0f32, 3_000.0] {
                for mu in [1.0f32, 0.5, 0.2, 0.05, 0.0, -0.01, -0.02] {
                    let r = R_TERRE + alt;
                    if touche_sol(r, mu) {
                        continue;
                    }
                    let (a, b) = (colonne(r, mu, he), colonne_num(r, mu, he));
                    assert!((a - b).abs() < 0.06 * b, "H={he} alt={alt} mu={mu} : {a} contre {b}");
                }
            }
        }
    }

    #[test]
    fn midi_zenith_bleu_et_horizon_plus_clair_et_plus_blanc() {
        let (z, h, _) = resume(soleil(70.0), 300.0);
        assert!(z.z > z.y && z.y > z.x, "zénith bleu : {z}");
        assert!(lum(h) > lum(z), "horizon plus clair que le zénith : {h} vs {z}");
        // Horizon plus blanc (moins saturé) que le zénith.
        assert!(h.z / h.x < z.z / z.x, "horizon blanchi : {h} vs {z}");
        assert!((0.3..1.2).contains(&z.z), "échelle : {z}");
    }

    #[test]
    fn apres_midi_horizon_deux_a_quatre_fois_le_zenith() {
        // Ciel clair mesuré (CIE, modèles de Preetham et Hosek) : soleil à 30°,
        // horizon à 90° du soleil 2,5 à 5 fois plus lumineux que le zénith
        // (plutôt 5 par air chargé comme à Brazzaville).
        let s = soleil(30.0);
        let z = lum(radiance(Vec3::Y, s, 300.0));
        let cote = lum(radiance(Vec3::new(0.0, 0.03, 1.0).normalize(), s, 300.0));
        assert!((2.0..5.5).contains(&(cote / z)), "rapport {:.2}", cote / z);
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
    fn crepuscule_progressif() {
        // Le ciel s'éteint par paliers : soleil à −3° encore bien clair, −6°
        // (fin du crépuscule civil) faible, −12° presque noir.
        let z = |e: f32| lum(radiance(Vec3::Y, soleil(e), 300.0));
        let (z0, z3, z6, z12) = (z(0.0), z(-3.0), z(-6.0), z(-12.0));
        assert!(z3 > z0 * 0.08 && z3 < z0, "−3° : {z3} / {z0}");
        assert!(z6 < z3 * 0.5 && z6 > z0 * 0.003, "−6° : {z6} / {z3}");
        assert!(z12 < z0 * 0.002, "−12° : {z12}");
        // Au crépuscule, le zénith reste bleu (ozone).
        let c = radiance(Vec3::Y, soleil(-3.0), 300.0);
        assert!(c.z > c.x, "zénith bleu au crépuscule : {c}");
    }

    #[test]
    fn horizon_ajuste_sur_le_ciel() {
        // Couchant : face au soleil bien plus clair que derrière, et le modèle
        // retrouve le ciel physique à ±35 % dans plusieurs directions.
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
        let nuit = radiance(Vec3::Y, soleil(-18.0), 300.0);
        assert!(nuit.length() < 0.001, "nuit : {nuit}");
        let bas = radiance(Vec3::Y, soleil(60.0), 300.0);
        let haut = radiance(Vec3::Y, soleil(60.0), 4_000.0);
        assert!(haut.length() < bas.length(), "zénith plus profond en altitude");
    }

    #[test]
    fn soleil_de_brazzaville() {
        let (lat, lon) = (-4.25, 15.25);
        // 30 novembre (jour 334) : lever ≈ 5 h 40, coucher ≈ 18 h 05, et à midi
        // le soleil passe presque au zénith, un peu au SUD (déclinaison −21,7°).
        let s = |h: f32| soleil_astro(h, 334.0, lat, lon);
        let lever = (0..600).map(|k| 5.0 + k as f32 / 600.0 * 2.0).find(|&h| s(h).y > 0.0).unwrap();
        let coucher = (0..600).map(|k| 17.0 + k as f32 / 600.0 * 2.0).find(|&h| s(h).y < 0.0).unwrap();
        assert!((5.5..5.9).contains(&lever), "lever {lever}");
        assert!((17.9..18.3).contains(&coucher), "coucher {coucher}");
        let midi = s(11.8);
        assert!(midi.y > 0.95 && midi.z > 0.1, "midi au sud, haut : {midi}");
        assert!(s(9.0).x > 0.5, "le matin à l'est");
        // 1er juillet : le soleil passe au NORD (déclinaison +23°).
        let juillet = soleil_astro(12.0, 182.0, lat, lon);
        assert!(juillet.z < -0.3, "juillet au nord : {juillet}");
    }

    #[test]
    fn dates() {
        assert_eq!(date_civile(0), (1970, 1, 1));
        assert_eq!(date_civile(20_787), (2026, 11, 30));
        assert_eq!(jour_de_l_annee(2026, 11, 30), 334);
        assert_eq!(jour_de_l_annee(2024, 3, 1), 61);
    }
}

#[cfg(test)]
mod releve {
    use super::*;
    #[test]
    #[ignore]
    fn afficher_valeurs() {
        for e in [80.0f32, 30.0, 10.0, 3.0, 0.0, -3.0, -6.0, -12.0] {
            let s = Vec3::new(e.to_radians().cos(), e.to_radians().sin(), 0.0);
            let (z, h, c) = resume(s, 300.0);
            println!("elev {e:5.1}  zenith {z:.3}  horizon {h:.3}  cote {c:.3}  soleil {:.3}", transmission_soleil(s, 300.0));
            let a45 = radiance(Vec3::new(-0.5, 0.7, 0.5).normalize(), s, 300.0);
            let h90 = radiance(Vec3::new(0.0, 0.03, 1.0).normalize(), s, 300.0);
            println!("            90° du soleil, 45° haut : {a45:.3}   horizon à 90° : {h90:.3}");
        }
    }
}
