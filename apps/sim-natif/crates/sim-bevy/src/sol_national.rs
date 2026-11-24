//! Image satellite du Congo entre les villes (`regions/congo/sol/<S05E013>.jpg`,
//! cases de 1°, ~77 m, `tools/sol_national.py`, Copernicus Sentinel-2).
//!
//! Sert à habiller le relief lointain, à placer les forêts là où l'image montre
//! vraiment de la végétation, et à fondre le bord du sol de chaque ville dans le
//! paysage alentour. Lu depuis des fils de calcul : tout passe par un cache.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use bevy::image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Pixels par côté d'une case de 1°.
const N: usize = 1440;
/// Cases gardées décodées (~6 Mo chacune).
const CASES_MAX: usize = 28;

type Case = Option<Arc<Vec<u8>>>;
/// (image fine ?, ligne, colonne) : cases de 1°, ou sous-cases de 0,25° (~19 m,
/// `tools/sol_fin.py`) le long des routes aériennes.
type Cle = (bool, i32, i32);

struct Cache {
    cases: HashMap<Cle, (Case, u64)>,
    horloge: u64,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn lire_case((fin, la, lo): Cle) -> Case {
    let hemi = if la >= 0 { 'N' } else { 'S' };
    let (dossier, nom) = if fin {
        ("sol_fin", format!("{hemi}{:03}E{lo:03}.jpg", la.abs()))
    } else {
        ("sol", format!("{hemi}{:02}E{lo:03}.jpg", la.abs()))
    };
    let p = crate::fleet::asset_root().join("regions").join("congo").join(dossier).join(nom);
    let octets = std::fs::read(p).ok()?;
    let img = Image::from_buffer(&octets, ImageType::Extension("jpg"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD)
        .ok()?
        .convert(TextureFormat::Rgba8UnormSrgb)?;
    if img.width() as usize != N || img.height() as usize != N {
        return None;
    }
    Some(Arc::new(img.data.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect()))
}

/// Case décodée (lue au besoin, hors du verrou).
fn case(cle: Cle) -> Case {
    {
        let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let c = g.get_or_insert_with(|| Cache { cases: HashMap::new(), horloge: 0 });
        c.horloge += 1;
        let t = c.horloge;
        if let Some(x) = c.cases.get_mut(&cle) {
            x.1 = t;
            return x.0.clone();
        }
    }
    let lue = lire_case(cle);
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let c = g.get_or_insert_with(|| Cache { cases: HashMap::new(), horloge: 0 });
    c.horloge += 1;
    let t = c.horloge;
    if c.cases.len() >= CASES_MAX {
        if let Some(k) = c.cases.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| *k) {
            c.cases.remove(&k);
        }
    }
    c.cases.insert(cle, (lue.clone(), t));
    lue
}

/// Lecture interpolée dans une case ; (u, v) en 0..1 depuis le coin nord-ouest.
fn echantillon(d: &[u8], u: f64, v: f64) -> [f32; 3] {
    let x = (u * N as f64 - 0.5).clamp(0.0, (N - 1) as f64) as f32;
    let y = (v * N as f64 - 0.5).clamp(0.0, (N - 1) as f64) as f32;
    let (i, j) = ((x as usize).min(N - 2), (y as usize).min(N - 2));
    let (fx, fy) = (x - i as f32, y - j as f32);
    let p = |a: usize, b: usize, c: usize| d[(b * N + a) * 3 + c] as f32;
    let mut s = [0.0; 3];
    for (c, v) in s.iter_mut().enumerate() {
        let h = p(i, j, c) + (p(i + 1, j, c) - p(i, j, c)) * fx;
        let b = p(i, j + 1, c) + (p(i + 1, j + 1, c) - p(i, j + 1, c)) * fx;
        *v = h + (b - h) * fy;
    }
    s
}

/// Lecteur qui garde les dernières cases : des millions de lectures voisines.
#[derive(Default)]
pub(crate) struct Lecteur {
    cle: Option<(i32, i32)>,
    donnees: Case,
    cle_fine: Option<(i32, i32)>,
    fine: Case,
}

impl Lecteur {
    /// Couleur sRGB (0..255) au point géographique, interpolée : image fine si
    /// elle existe ici, sinon image nationale ; None sans image.
    pub(crate) fn couleur(&mut self, lat: f64, lon: f64) -> Option<[f32; 3]> {
        let (q, r) = ((lat * 4.0).floor() as i32, (lon * 4.0).floor() as i32);
        if self.cle_fine != Some((q, r)) {
            self.cle_fine = Some((q, r));
            self.fine = case((true, q, r));
        }
        if let Some(d) = self.fine.as_ref() {
            return Some(echantillon(d, lon * 4.0 - r as f64, (q + 1) as f64 - lat * 4.0));
        }
        let (la, lo) = (lat.floor() as i32, lon.floor() as i32);
        if self.cle != Some((la, lo)) {
            self.cle = Some((la, lo));
            self.donnees = case((false, la, lo));
        }
        let d = self.donnees.as_ref()?;
        Some(echantillon(d, lon - lo as f64, (la + 1) as f64 - lat))
    }
}

/// Part de couvert arboré (0..1) d'après la couleur de l'image : forêt = vert
/// sombre, savane = vert clair (quelques arbres), sol nu et eau = aucun.
pub(crate) fn couvert(c: [f32; 3]) -> f32 {
    let [r, g, b] = c;
    if g < r + 4.0 || g < b + 2.0 {
        // Sol sec reverdi : quelques bosquets (voir `foret.rs`).
        return 0.03;
    }
    let lum = 0.3 * r + 0.59 * g + 0.11 * b;
    0.04 + 0.93 * (1.0 - crate::world::smoothstep(58.0, 100.0, lum))
}

/// Variation douce (0..1) à l'échelle de quelques km, stable d'une région à l'autre.
fn bruit(lat: f64, lon: f64) -> f32 {
    let a = (lat * 173.0 + 1.3 * (lon * 97.0).sin()).sin();
    let b = (lon * 211.0 + 1.7 * (lat * 131.0).sin()).sin();
    (0.5 + 0.25 * a + 0.25 * b) as f32
}

/// Herbe de saison des pluies : les images gardent la saison sèche (sol brun,
/// brûlis). Le brun devient un vert de savane de même luminosité ; les pistes
/// de latérite, très rouges, restent en partie visibles.
pub(crate) fn verdir(p: &mut [u8], force: f32, n: f32) {
    let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
    let rapport = r / g.max(1.0);
    let lat = crate::world::smoothstep(1.32, 1.62, rapport);
    let t = force * crate::world::smoothstep(0.96, 1.10, rapport) * (1.0 - 0.62 * lat);
    if t <= 0.0 {
        return;
    }
    let l = (0.3 * r + 0.59 * g + 0.11 * b) * 1.04;
    let cible = [l * (0.78 + 0.10 * n), l * (1.10 - 0.04 * n), l * (0.58 - 0.08 * n)];
    for (q, v) in cible.into_iter().enumerate() {
        p[q] = (p[q] as f32 + (v.min(255.0) - p[q] as f32) * t) as u8;
    }
}

/// Reverdit le sol d'une ville hors du bâti et de l'aérodrome.
pub(crate) fn verdir_region(data: &mut [u8], w: u32, h: u32, r: &'static crate::region::Region) {
    const BLOC: usize = 32;
    let (e0, n0, e1, n1) = r.etendue();
    let (pe, pn) = ((e1 - e0) / w as f32, (n1 - n0) / h as f32);
    let (w, h) = (w as usize, h as usize);
    let (gw, gh) = (w / BLOC + 2, h / BLOC + 2);
    // Grille de force : la ville et l'aérodrome gardent leurs vraies couleurs.
    let grille: Vec<f32> = crate::region::avec_region(r, || {
        let mut g = Vec::with_capacity(gw * gh);
        for j in 0..gh {
            for i in 0..gw {
                let (e, n) = (e0 + (i * BLOC) as f32 * pe, n1 - (j * BLOC) as f32 * pn);
                let ville = crate::world::smoothstep(0.02, 0.18, crate::region::urban_density(n, e));
                let piste = crate::world::smoothstep(150.0, 500.0, crate::aerodrome::airfield_distance(n, e));
                g.push((1.0 - ville) * piste);
            }
        }
        g
    });
    let m_lon = 111_320.0 * r.lat0.to_radians().cos();
    for j in 0..h {
        let (gj, fj) = (j / BLOC, (j % BLOC) as f32 / BLOC as f32);
        let n = n1 - (j as f32 + 0.5) * pn;
        let lat = r.lat0 + n as f64 / 110_574.0;
        for i in 0..w {
            let (gi, fi) = (i / BLOC, (i % BLOC) as f32 / BLOC as f32);
            let v = |a: usize, b: usize| grille[b * gw + a];
            let haut = v(gi, gj) + (v(gi + 1, gj) - v(gi, gj)) * fi;
            let bas = v(gi, gj + 1) + (v(gi + 1, gj + 1) - v(gi, gj + 1)) * fi;
            let force = haut + (bas - haut) * fj;
            if force <= 0.01 {
                continue;
            }
            let e = e0 + (i as f32 + 0.5) * pe;
            let lon = r.lon0 + e as f64 / m_lon;
            let k = (j * w + i) * 4;
            verdir(&mut data[k..k + 3], force, bruit(lat, lon));
        }
    }
}

/// Texture d'une tuile de relief (`cote` m depuis (e0, n0), Nord en haut), avec
/// ses mipmaps. None si l'image du pays n'est pas installée ici.
pub(crate) fn image_tuile(e0: f32, n0: f32, cote: f32, px: u32) -> Option<Image> {
    let mut l = Lecteur::default();
    let mut data = Vec::with_capacity((px * px * 4) as usize);
    let pas = cote / px as f32;
    let mut trouve = false;
    for j in 0..px {
        for i in 0..px {
            let (e, n) = (e0 + (i as f32 + 0.5) * pas, n0 + cote - (j as f32 + 0.5) * pas);
            let (lat, lon) = crate::region::local_to_geo(n, e);
            let c = l.couleur(lat, lon);
            trouve |= c.is_some();
            let c = c.unwrap_or([96.0, 112.0, 62.0]);
            let mut p = [c[0] as u8, c[1] as u8, c[2] as u8];
            verdir(&mut p, 1.0, bruit(lat, lon));
            data.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
    if !trouve {
        return None;
    }
    peindre_eau(&mut data, px, e0, n0, cote);
    let (chaine, niveaux) = crate::decor::mip_chain(&data, px, px);
    let mut img = Image::new(
        Extent3d { width: px, height: px, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.data = chaine;
    img.texture_descriptor.mip_level_count = niveaux;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    Some(img)
}

/// Segments de cours d'eau par case de 0,25° : (lat, lon, lat, lon, largeur m).
type Eaux = HashMap<(i32, i32), Vec<[f32; 5]>>;
static RIVIERES: OnceLock<Eaux> = OnceLock::new();

fn rivieres() -> &'static Eaux {
    RIVIERES.get_or_init(|| {
        let mut m = Eaux::new();
        let p = crate::fleet::asset_root().join("regions").join("congo").join("rivieres.bin");
        let Ok(b) = std::fs::read(p) else { return m };
        let u32_en = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
        let f32_en = |i: usize| b.get(i..i + 4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]));
        let Some(n) = u32_en(0) else { return m };
        let mut o = 4;
        for _ in 0..n {
            let (Some(l), Some(np)) = (f32_en(o), u32_en(o + 4)) else { break };
            o += 8;
            let mut prec: Option<(f32, f32)> = None;
            for _ in 0..np {
                let (Some(la), Some(lo)) = (f32_en(o), f32_en(o + 4)) else { return m };
                o += 8;
                if let Some((a, c)) = prec {
                    let marge = l / 2.0 / 110_000.0;
                    for q in ((a.min(la) - marge) * 4.0).floor() as i32..=((a.max(la) + marge) * 4.0).floor() as i32 {
                        for r in ((c.min(lo) - marge) * 4.0).floor() as i32..=((c.max(lo) + marge) * 4.0).floor() as i32 {
                            m.entry((q, r)).or_default().push([a, c, la, lo, l]);
                        }
                    }
                }
                prec = Some((la, lo));
            }
        }
        m
    })
}

fn dist_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    ((px - ax - t * dx).powi(2) + (py - ay - t * dy).powi(2)).sqrt()
}

/// Demi-largeur (m) de la forêt-galerie sur chaque berge.
const GALERIE: f32 = 105.0;

/// Peint les cours d'eau dans l'image d'une tuile : couleur d'eau, et alpha < 1
/// pour que le shader y mette le reflet du ciel. Sur les grands fleuves, les îles
/// (vertes sur l'image) restent de la terre.
fn peindre_eau(data: &mut [u8], px: u32, e0: f32, n0: f32, cote: f32) {
    let pas = cote / px as f32;
    let w = px as usize;
    let (sud, ouest) = crate::region::local_to_geo(n0 - 2_000.0, e0 - 2_000.0);
    let (nord, est) = crate::region::local_to_geo(n0 + cote + 2_000.0, e0 + cote + 2_000.0);
    let eaux = rivieres();
    let mut masque = vec![0.0f32; w * w];
    let mut large = vec![false; w * w];
    let mut galerie = vec![0.0f32; w * w];
    for q in (sud * 4.0).floor() as i32..=(nord * 4.0).floor() as i32 {
        for r in (ouest * 4.0).floor() as i32..=(est * 4.0).floor() as i32 {
            let Some(v) = eaux.get(&(q, r)) else { continue };
            for s in v {
                if s[4] < 20.0 && pas > 40.0 {
                    continue; // ruisseaux : seulement sur les tuiles fines
                }
                let pixel = |la: f32, lo: f32| {
                    let (n, e) = crate::region::geo_to_local(la as f64, lo as f64);
                    ((e - e0) / pas, (n0 + cote - n) / pas)
                };
                let (ax, ay) = pixel(s[0], s[1]);
                let (bx, by) = pixel(s[2], s[3]);
                let hw = (s[4] / 2.0 / pas).max(0.6);
                // Forêt-galerie : bande d'arbres de part et d'autre des rivières.
                let berge = if s[4] >= 20.0 { hw + (GALERIE / pas).max(0.8) } else { hw };
                let (x0, x1) = ((ax.min(bx) - berge - 2.0).floor().max(0.0) as i32, (ax.max(bx) + berge + 2.0).ceil().min(w as f32 - 1.0) as i32);
                let (y0, y1) = ((ay.min(by) - berge - 2.0).floor().max(0.0) as i32, (ay.max(by) + berge + 2.0).ceil().min(w as f32 - 1.0) as i32);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let d = dist_segment(x as f32 + 0.5, y as f32 + 0.5, ax, ay, bx, by);
                        let cov = (hw + 0.5 - d).clamp(0.0, 1.0);
                        if berge > hw {
                            // Lisière irrégulière.
                            let v = 0.62 + 0.38 * ((x as f32 * pas * 0.019).sin() * (y as f32 * pas * 0.023).cos() + 0.35 * (x as f32 * pas * 0.071 + y as f32 * pas * 0.053).sin());
                            let k = y as usize * w + x as usize;
                            galerie[k] = galerie[k].max((hw + (berge - hw) * v + 1.0 - d).clamp(0.0, 1.0));
                        }
                        if cov > 0.0 {
                            let k = y as usize * w + x as usize;
                            masque[k] = masque[k].max(cov);
                            large[k] |= s[4] >= 150.0;
                        }
                    }
                }
            }
        }
    }
    for (k, &m) in galerie.iter().enumerate() {
        if m <= 0.0 {
            continue;
        }
        let i = k * 4;
        for (q, v) in [50.0f32, 86.0, 40.0].into_iter().enumerate() {
            data[i + q] = (data[i + q] as f32 + (v - data[i + q] as f32) * m * 0.72) as u8;
        }
    }
    for (k, &m) in masque.iter().enumerate() {
        if m <= 0.0 {
            continue;
        }
        let i = k * 4;
        let (r, g, b) = (data[i] as f32, data[i + 1] as f32, data[i + 2] as f32);
        let m = if large[k] && g > r + 12.0 && g > b + 8.0 { m * 0.12 } else { m };
        for (q, eau) in [52.0f32, 78.0, 88.0].into_iter().enumerate() {
            data[i + q] = (data[i + q] as f32 + (eau - data[i + q] as f32) * m * 0.85) as u8;
        }
        data[i + 3] = (255.0 * (1.0 - m)) as u8;
    }
}

/// Vrai si le point est sur un cours d'eau (avec une marge de berge en m).
pub(crate) fn sur_riviere(lat: f64, lon: f64, marge: f32) -> bool {
    let Some(v) = rivieres().get(&((lat * 4.0).floor() as i32, (lon * 4.0).floor() as i32)) else { return false };
    let (y, x) = (lat as f32, lon as f32);
    v.iter().any(|s| s[4] >= 20.0 && dist_segment(x, y, s[1], s[0], s[3], s[2]) * 110_900.0 < s[4] / 2.0 + marge)
}

/// Fond le bord du sol d'une ville (image RGBA couvrant sa grille) dans l'image
/// du pays, sur 3 km : plus de marche nette à la limite de la zone détaillée.
pub(crate) fn fondre_bords(data: &mut [u8], w: u32, h: u32, r: &crate::region::Region) {
    const BANDE: f32 = 3_000.0;
    let (e0, n0, e1, n1) = r.etendue();
    let (pe, pn) = ((e1 - e0) / w as f32, (n1 - n0) / h as f32);
    let m_lon = 111_320.0 * r.lat0.to_radians().cos();
    let mut l = Lecteur::default();
    for j in 0..h as usize {
        let n = n1 - (j as f32 + 0.5) * pn;
        for i in 0..w as usize {
            let e = e0 + (i as f32 + 0.5) * pe;
            let bord = (e - e0).min(e1 - e).min(n - n0).min(n1 - n);
            if bord >= BANDE {
                continue;
            }
            let (lat, lon) = (r.lat0 + n as f64 / 110_574.0, r.lon0 + e as f64 / m_lon);
            let Some(c) = l.couleur(lat, lon) else { continue };
            let t = crate::world::smoothstep(0.0, BANDE, bord);
            let k = (j * w as usize + i) * 4;
            for (q, v) in c.iter().enumerate() {
                data[k + q] = (v + (data[k + q] as f32 - v) * t) as u8;
            }
        }
    }
}
