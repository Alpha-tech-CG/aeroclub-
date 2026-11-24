//! Décor autour de FCBB : textures procédurales (asphalte, béton, savane),
//! arbres (bosquets et arbres isolés de savane) et cumulus simples.
//!
//! Tout est généré au démarrage, sans fichier image : rien à licencier, et les
//! textures ont leurs niveaux de mipmap (pas de scintillement au loin).

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::aerodrome::{airfield_distance, in_approach_funnel};
use crate::region::{shore_distance, urban_density};
use crate::world::terrain_height;

/// Textures partagées par le terrain et l'aérodrome.
#[derive(Resource)]
pub(crate) struct Textures {
    pub(crate) asphalt: Handle<Image>,
    pub(crate) concrete: Handle<Image>,
    pub(crate) grass: Handle<Image>,
    /// Façades (atlas de 8 travées × 8 étages, répétés) : maison (petite
    /// fenêtre), immeuble (bandeau vitré), et leurs fenêtres allumées la nuit.
    pub(crate) facade_maison: Handle<Image>,
    pub(crate) facade_immeuble: Handle<Image>,
    pub(crate) facade_maison_nuit: Handle<Image>,
    pub(crate) facade_immeuble_nuit: Handle<Image>,
    /// Sol « vue satellite » de la région (Copernicus Sentinel-2, 10 m/pixel)
    /// et sa couleur moyenne (pour le sol lointain), s'il est installé.
    pub(crate) sol: Option<(Handle<Image>, Color)>,
}

/// Taille d'une tuile de texture de savane sur le terrain (m).
pub(crate) const GRASS_TILE_M: f32 = 60.0;

impl FromWorld for Textures {
    fn from_world(world: &mut World) -> Self {
        let sol = charger_sol();
        let mut images = world.resource_mut::<Assets<Image>>();
        Self {
            asphalt: images.add(asphalt_image()),
            concrete: images.add(concrete_image()),
            grass: images.add(grass_image()),
            facade_maison: images.add(facade_maison_image()),
            facade_immeuble: images.add(facade_immeuble_image()),
            facade_maison_nuit: images.add(facade_nuit_image(false)),
            facade_immeuble_nuit: images.add(facade_nuit_image(true)),
            sol: sol.map(|(img, c)| (images.add(img), c)),
        }
    }
}

/// Lit `assets/regions/<région active>/sol.jpg` (produit par `tools/sentinel_sol.py`)
/// et lui ajoute ses mipmaps (sinon le sol scintille vu de haut).
/// Sols satellite déjà décodés en arrière-plan (bascule de région), par région.
static SOLS_PRETS: std::sync::Mutex<Vec<(String, Option<(Image, Color)>)>> = std::sync::Mutex::new(Vec::new());

/// Décode le sol satellite de la région `id` dans un fil à part (décodage JPEG
/// et mipmaps : ~1 s), pour que la bascule n'ait plus qu'à l'envoyer au GPU.
pub(crate) fn precharger_sol(id: &str) {
    let sol = charger_sol_de(id);
    SOLS_PRETS.lock().unwrap_or_else(|e| e.into_inner()).push((id.to_string(), sol));
}

/// Remplace le sol satellite par celui de la région active (bascule de région).
pub(crate) fn remplacer_sol(world: &mut World) {
    let id = crate::region::r().id.clone();
    // Normalement déjà sur la carte graphique (`sol_envoi`) ; sinon, à l'ancienne.
    let pret = world.resource_mut::<crate::sol_envoi::SolsGpu>().prendre(&id);
    let sol = match pret {
        Some(s) => s,
        None => charger_sol().map(|(img, c)| (world.resource_mut::<Assets<Image>>().add(img), c)),
    };
    world.resource_mut::<Textures>().sol = sol;
    world.resource_mut::<crate::sol_envoi::SolsGpu>().vider();
    SOLS_PRETS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Sols décodés en arrière-plan, à envoyer à la carte graphique.
pub(crate) fn prendre_sols_decodes() -> Vec<(String, Option<(Image, Color)>)> {
    let mut p = SOLS_PRETS.lock().unwrap_or_else(|e| e.into_inner());
    if p.is_empty() {
        return Vec::new();
    }
    std::mem::take(&mut *p)
}

fn charger_sol() -> Option<(Image, Color)> {
    let id = crate::region::r().id.clone();
    let mut prets = SOLS_PRETS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = prets.iter().position(|(r, _)| *r == id) {
        return prets.swap_remove(i).1;
    }
    drop(prets);
    charger_sol_de(&id)
}

fn charger_sol_de(id: &str) -> Option<(Image, Color)> {
    use bevy::image::{CompressedImageFormats, ImageType};
    let path = crate::fleet::asset_root().join("regions").join(id).join("sol.jpg");
    let bytes = std::fs::read(&path).ok()?;
    let mut img = Image::from_buffer(
        &bytes,
        ImageType::Extension("jpg"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::RENDER_WORLD,
    )
    .map_err(|e| warn!("{} : {e}", path.display()))
    .ok()?
    .convert(TextureFormat::Rgba8UnormSrgb)?;
    let (w, h) = (img.width(), img.height());
    // Le bord de la ville se fond dans l'image du pays (pas de limite nette).
    if let Some(r) = crate::region::region(id) {
        crate::sol_national::fondre_bords(&mut img.data, w, h, r);
        crate::sol_national::verdir_region(&mut img.data, w, h, r);
    }
    let (data, levels) = mip_chain(&img.data, w, h);
    let last = &data[data.len() - 4..];
    let moyenne = Color::srgb_u8(last[0], last[1], last[2]);
    let mut out = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data[..(w * h * 4) as usize].to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    out.data = data;
    out.texture_descriptor.mip_level_count = levels;
    out.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    info!("sol satellite : {w}×{h}, {levels} niveaux de mipmaps");
    Some((out, moyenne))
}

/// Chaîne de mipmaps (moyenne 2 × 2) d'une image RGBA8 de taille quelconque.
pub(crate) fn mip_chain(base: &[u8], w: u32, h: u32) -> (Vec<u8>, u32) {
    let mut data = base.to_vec();
    let mut level = base.to_vec();
    let (mut lw, mut lh) = (w, h);
    let mut levels = 1;
    while lw > 1 || lh > 1 {
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for k in 0..4 {
                    let mut acc = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (2 * x + dx).min(lw - 1);
                        let sy = (2 * y + dy).min(lh - 1);
                        acc += level[((sy * lw + sx) * 4 + k) as usize] as u32;
                    }
                    next[((y * nw + x) * 4 + k) as usize] = ((acc + 2) / 4) as u8;
                }
            }
        }
        data.extend_from_slice(&next);
        level = next;
        lw = nw;
        lh = nh;
        levels += 1;
    }
    (data, levels)
}

// ---------------------------------------------------------------------------
// Bruit (déterministe et raccordable : la texture se répète sans couture).
// ---------------------------------------------------------------------------

pub(crate) fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_215.0
}

/// Bruit de valeur périodique (période `period` cellules).
pub(crate) fn vnoise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let g = |i: i32, j: i32| hash(i.rem_euclid(period), j.rem_euclid(period), seed);
    let (a, b, c, d) = (g(xi, yi), g(xi + 1, yi), g(xi, yi + 1), g(xi + 1, yi + 1));
    let (u, v) = (s(fx), s(fy));
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    top + (bot - top) * v
}

/// Somme d'octaves de bruit, dans [0, 1]. `u`, `v` ∈ [0, 1) sur la texture.
pub(crate) fn fbm(u: f32, v: f32, base: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    for k in 0..octaves {
        let p = base << k;
        sum += amp * vnoise(u * p as f32, v * p as f32, p, seed + k);
        norm += amp;
        amp *= 0.5;
    }
    sum / norm
}

/// Construit une image sRGB répétable avec toute sa chaîne de mipmaps.
pub(crate) fn make_image(size: u32, f: impl Fn(u32, u32) -> [f32; 3]) -> Image {
    let mut level: Vec<[f32; 3]> = (0..size * size).map(|i| f(i % size, i / size)).collect();
    let to_u8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut data = Vec::new();
    let mut s = size;
    let mut levels = 0;
    loop {
        for c in &level {
            data.extend_from_slice(&[to_u8(c[0]), to_u8(c[1]), to_u8(c[2]), 255]);
        }
        levels += 1;
        if s == 1 {
            break;
        }
        // Niveau suivant : moyenne de 2 × 2 pixels.
        let n = s / 2;
        let mut next = vec![[0.0f32; 3]; (n * n) as usize];
        for y in 0..n {
            for x in 0..n {
                let mut acc = [0.0; 3];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = level[((2 * y + dy) * s + 2 * x + dx) as usize];
                    for k in 0..3 {
                        acc[k] += p[k] * 0.25;
                    }
                }
                next[(y * n + x) as usize] = acc;
            }
        }
        level = next;
        s = n;
    }
    let mut img = Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data[..(size * size * 4) as usize].to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.data = data;
    img.texture_descriptor.mip_level_count = levels;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    img
}

/// Asphalte : gris sombre, nuances à grande échelle et granulats clairs.
fn asphalt_image() -> Image {
    const S: u32 = 512;
    make_image(S, |x, y| {
        let (u, v) = (x as f32 / S as f32, y as f32 / S as f32);
        let n = fbm(u, v, 4, 6, 11);
        let fine = hash(x as i32, y as i32, 3);
        let mut g = 0.27 + 0.10 * (n - 0.5) + 0.05 * (fine - 0.5);
        if fine > 0.985 {
            g += 0.10; // granulat clair
        }
        [g * 1.02, g, g * 0.97]
    })
}

/// Béton d'aire de trafic : dalles de 7,5 m avec joints.
fn concrete_image() -> Image {
    const S: u32 = 256;
    make_image(S, |x, y| {
        let (u, v) = (x as f32 / S as f32, y as f32 / S as f32);
        let n = fbm(u, v, 4, 5, 21);
        let fine = hash(x as i32, y as i32, 5);
        let mut g = 0.60 + 0.08 * (n - 0.5) + 0.04 * (fine - 0.5);
        if x < 2 || y < 2 {
            g = 0.40; // joint de dalle
        }
        [g, g * 0.99, g * 0.96]
    })
}

/// Savane : multiplicateur de luminosité/teinte appliqué aux couleurs du
/// terrain (touffes d'herbe sèche, plaques plus vertes, terre).
fn grass_image() -> Image {
    const S: u32 = 512;
    make_image(S, |x, y| {
        let (u, v) = (x as f32 / S as f32, y as f32 / S as f32);
        let big = fbm(u, v, 3, 4, 31);
        let mid = fbm(u, v, 16, 3, 41);
        let fine = hash(x as i32, y as i32, 7);
        let b = 0.74 + 0.16 * big + 0.08 * mid + 0.06 * (fine - 0.5);
        // Plus jaune là où `mid` est haut (herbe sèche), plus vert ailleurs.
        let dry = (mid - 0.45).clamp(0.0, 0.3) / 0.3;
        [b * (0.93 + 0.12 * dry), b, b * (0.92 - 0.10 * dry)]
    })
}

/// Nombre de travées × étages par texture de façade : la texture couvre 8 × 8
/// cellules (le matériau la répète tous les 24 m × 25,6 m), ce qui permet
/// d'allumer la nuit des fenêtres DIFFÉRENTES d'une cellule à l'autre.
pub(crate) const FACADE_ATLAS: u32 = 8;
const CELLULE: u32 = 128;

/// Pixel (x, y) de l'atlas → (u, v) dans la cellule + indices de la cellule.
fn cellule(x: u32, y: u32) -> (f32, f32, u32, u32) {
    let (cx, cy) = (x / CELLULE, y / CELLULE);
    ((x % CELLULE) as f32 / CELLULE as f32, (y % CELLULE) as f32 / CELLULE as f32, cx, cy)
}

/// Fenêtre de maison 0,9 × 1,1 m dans la cellule (travée 3 m × étage 3,2 m).
const FEN_MAISON: (f32, f32, f32, f32) = (0.35, 0.65, 0.25, 0.60);
/// Baie d'immeuble.
const FEN_IMMEUBLE: (f32, f32, f32, f32) = (0.08, 0.92, 0.20, 0.72);

/// Fenêtre allumée la nuit ? (≈ 45 % des maisons, 35 % des bureaux.)
fn allumee(cx: u32, cy: u32, graine: i32, part: f32) -> bool {
    hash(cx as i32, cy as i32, graine as u32) < part
}

/// Façade de maison : enduit clair taché, soubassement rougi par la latérite,
/// fenêtre à grille sombre avec encadrement. En niveaux de gris : la couleur
/// vient de la teinte du mur.
fn facade_maison_image() -> Image {
    make_image(FACADE_ATLAS * CELLULE, |x, y| {
        let (u, v, cx, cy) = cellule(x, y);
        let n = fbm(x as f32 / 1024.0, y as f32 / 1024.0, 4, 4, 51);
        let mut c = [0.92 + 0.10 * (n - 0.5); 3];
        if v > 0.87 {
            c = [0.72 + 0.06 * n, 0.55 + 0.05 * n, 0.45];
        }
        let (fx0, fx1, fy0, fy1) = FEN_MAISON;
        if (fx0..fx1).contains(&u) && v > fy1 && v < fy1 + 0.02 + 0.13 * hash(cx as i32, cy as i32, 53) {
            for k in &mut c {
                *k *= 0.88; // coulures sous la fenêtre
            }
        }
        if (fx0 - 0.02..fx1 + 0.02).contains(&u) && (fy0 - 0.02..fy1 + 0.03).contains(&v) {
            c = [0.97; 3];
            if (fx0..fx1).contains(&u) && (fy0..fy1).contains(&v) {
                let grille = ((u - fx0) * 30.0).fract() < 0.12 || ((v - fy0) * 26.0).fract() < 0.12;
                c = if grille { [0.30; 3] } else { [0.13, 0.15, 0.18] };
            }
        }
        c
    })
}

/// Façade d'immeuble : bandeau de dalle et large baie vitrée à meneaux.
fn facade_immeuble_image() -> Image {
    make_image(FACADE_ATLAS * CELLULE, |x, y| {
        let (u, v, _, _) = cellule(x, y);
        let n = fbm(x as f32 / 1024.0, y as f32 / 1024.0, 4, 4, 61);
        let mut c = [0.90 + 0.08 * (n - 0.5); 3];
        if v < 0.07 {
            c = [0.75 + 0.05 * n; 3];
        }
        let (fx0, fx1, fy0, fy1) = FEN_IMMEUBLE;
        if (fx0..fx1).contains(&u) && (fy0..fy1).contains(&v) {
            let meneau = ((u - fx0) / (fx1 - fx0) * 3.0).fract() < 0.04;
            let reflet = 0.08 * (1.0 - v) + 0.05 * fbm(u, v, 2, 2, 63);
            c = if meneau { [0.55; 3] } else { [0.16 + reflet, 0.21 + reflet, 0.27 + reflet] };
        }
        c
    })
}

/// Masque de nuit (texture émissive) : fenêtres allumées en lumière chaude
/// (ampoules jaunes, néons blanc-vert, télé bleutée), le reste noir.
fn facade_nuit_image(immeuble: bool) -> Image {
    let (fx0, fx1, fy0, fy1) = if immeuble { FEN_IMMEUBLE } else { FEN_MAISON };
    let part = if immeuble { 0.35 } else { 0.45 };
    make_image(FACADE_ATLAS * CELLULE, |x, y| {
        let (u, v, cx, cy) = cellule(x, y);
        if !((fx0..fx1).contains(&u) && (fy0..fy1).contains(&v)) || !allumee(cx, cy, 71 + immeuble as i32, part) {
            return [0.0; 3];
        }
        let teinte = match (hash(cx as i32, cy as i32, 73) * 10.0) as u32 {
            0..=5 => [1.0, 0.72, 0.38], // ampoule
            6..=8 => [0.85, 0.95, 0.85], // néon
            _ => [0.55, 0.65, 1.0],      // télévision
        };
        // Rideaux : un peu de variation dans la fenêtre.
        let k = 0.75 + 0.25 * fbm(u * 2.0, v * 2.0, 2, 2, (cx * 8 + cy) as u32);
        [teinte[0] * k, teinte[1] * k, teinte[2] * k]
    })
}

// ---------------------------------------------------------------------------
// Arbres et nuages.
// ---------------------------------------------------------------------------

/// Générateur pseudo-aléatoire minimal (décor reproductible d'une partie à l'autre).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// Arbre du décor (portée d'affichage réglée par le préréglage graphique).
#[derive(Component)]
pub(crate) struct ArbreDecor;

/// Imposteurs des arbres lointains : par tuile, un seul maillage de plans
/// croisés (silhouette d'arbre en texture), dessiné au-delà de `PRES_ARBRES`.
#[derive(Component)]
pub(crate) struct ImposteursArbres;

/// Distance (m) au-delà de laquelle les arbres du décor ne sont plus dessinés,
/// multipliée par `Preset::portee` (Bas : 2,5 km).
const PORTEE_ARBRES: f32 = 5_000.0;
/// Distance (m) de passage du modèle 3D à l'imposteur (× portée).
const PRES_ARBRES: f32 = 900.0;
/// Côté des tuiles d'imposteurs (m).
const TUILE_ARBRES: f32 = 1_000.0;

/// Règle la portée d'affichage des arbres quand le préréglage change : 3D de
/// près, imposteurs ensuite (fondu de 100 m entre les deux).
pub(crate) fn portee_arbres(
    gfx: Res<crate::render::Graphics>,
    mut pres: Query<&mut bevy::render::view::VisibilityRange, (With<ArbreDecor>, Without<ImposteursArbres>)>,
    mut loin: Query<&mut bevy::render::view::VisibilityRange, (With<ImposteursArbres>, Without<ArbreDecor>)>,
    mut dernier: Local<Option<crate::render::Preset>>,
) {
    if *dernier == Some(gfx.preset) {
        return;
    }
    *dernier = Some(gfx.preset);
    let k = gfx.preset.portee();
    let (bascule, fin) = (PRES_ARBRES * k, PORTEE_ARBRES * k);
    for mut r in &mut pres {
        *r = bevy::render::view::VisibilityRange { start_margin: 0.0..0.0, end_margin: bascule..bascule + 100.0, use_aabb: false };
    }
    // Tuiles : distance mesurée au plus proche de la boîte englobante.
    for mut r in &mut loin {
        *r = bevy::render::view::VisibilityRange { start_margin: (bascule - 700.0).max(0.0)..(bascule - 600.0).max(1.0), end_margin: fin..fin + 300.0, use_aabb: true };
    }
}

/// Silhouette d'arbre (houppier irrégulier sur un tronc) pour les imposteurs :
/// blanche, teintée par la couleur des sommets ; alpha découpé.
pub(crate) fn texture_silhouette() -> Image {
    const L: u32 = 128;
    const H: u32 = 128;
    // Grappes de feuillage (centre u, centre v, rayon) : houppier large et bosselé.
    const GRAPPES: [(f32, f32, f32); 11] = [
        (0.50, 0.17, 0.17), (0.31, 0.24, 0.16), (0.69, 0.24, 0.16), (0.17, 0.38, 0.15), (0.83, 0.38, 0.15), (0.40, 0.36, 0.19),
        (0.61, 0.37, 0.19), (0.27, 0.52, 0.14), (0.73, 0.52, 0.14), (0.50, 0.53, 0.17), (0.50, 0.33, 0.20),
    ];
    let mut data = Vec::with_capacity((L * H * 4) as usize);
    for j in 0..H {
        for i in 0..L {
            let (u, v) = ((i as f32 + 0.5) / L as f32, (j as f32 + 0.5) / H as f32); // v : 0 haut
            let n = fbm(u, v, 8, 3, 77);
            // Grappe la plus en avant sous ce pixel : chacune est un petit dôme.
            let mut dome: f32 = -1.0;
            for (cu, cv, r) in GRAPPES {
                let r = r * (0.88 + 0.3 * n);
                let d2 = ((u - cu).powi(2) + (v - cv).powi(2)) / (r * r);
                if d2 < 1.0 {
                    let haut = (1.0 - d2).sqrt() * (1.0 - (v - cv + r) / (2.0 * r) * 0.45);
                    dome = dome.max(haut);
                }
            }
            let houppier = dome >= 0.0;
            let tronc = (u - 0.5).abs() < 0.022 + 0.012 * v && v > 0.55;
            let a = if houppier || tronc { 255 } else { 0 };
            let (r, g, b) = if houppier {
                let l = (0.42 + 0.72 * dome + (n - 0.5) * 0.35).clamp(0.22, 1.0);
                (l, l, l)
            } else {
                (0.72, 0.68, 0.60) // troncs pâles des grands arbres
            };
            data.extend_from_slice(&[(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, a]);
        }
    }
    let mut img = Image::new(
        Extent3d { width: L, height: H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, ..default() });
    img
}

/// Arbre lointain : pied, hauteur, rotation, couleur.
pub(crate) type ArbreLoin = (Vec3, f32, f32, [f32; 4]);

/// Maillage d'imposteurs : deux plans croisés par arbre (pied, taille, couleur).
pub(crate) fn maillage_imposteurs(arbres: &[ArbreLoin]) -> Mesh {
    let (mut pos, mut nor, mut uv, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    for &(pied, haut, rot, c) in arbres {
        let large = haut * 0.95;
        for k in 0..2 {
            let a = rot + k as f32 * std::f32::consts::FRAC_PI_2;
            let d = Vec3::new(a.cos(), 0.0, a.sin()) * (large / 2.0);
            let i0 = pos.len() as u32;
            for (o, h, u, v) in [(-1.0, 0.0, 0.0, 1.0), (1.0, 0.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (-1.0, 1.0, 0.0, 0.0)] {
                let q = pied + d * o + Vec3::Y * (haut * h);
                pos.push(q.to_array());
                nor.push([0.0, 1.0, 0.0]);
                uv.push([u, v]);
                col.push(c);
            }
            idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Rayon (m) jusqu'où l'on plante des arbres.
const TREE_RADIUS: f32 = 5600.0;

/// Arbres et cumulus.
pub(crate) fn setup_decor(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let trunk = meshes.add(Cylinder::new(0.3, 1.0));
    let crown = meshes.add(Sphere::new(1.0).mesh().ico(2).expect("icosphère"));
    let bark = materials.add(StandardMaterial { base_color: Color::srgb(0.30, 0.22, 0.15), perceptual_roughness: 1.0, ..default() });
    let leaves: Vec<Handle<StandardMaterial>> = [[0.16, 0.30, 0.10], [0.22, 0.34, 0.12], [0.28, 0.36, 0.14], [0.13, 0.25, 0.10]]
        .into_iter()
        .map(|c| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                perceptual_roughness: 0.95,
                reflectance: 0.2,
                ..default()
            })
        })
        .collect();

    let mut rng = Rng(0x00F0_CBB0_5023);
    let mut spots: Vec<(f32, f32)> = Vec::new();
    // Bosquets / forêts-galeries.
    for _ in 0..110 {
        let (r, a) = (TREE_RADIUS * rng.next().sqrt(), rng.range(0.0, std::f32::consts::TAU));
        let (cn, ce) = (r * a.cos(), r * a.sin());
        let count = rng.range(8.0, 32.0) as usize;
        let spread = rng.range(60.0, 200.0);
        for _ in 0..count {
            let dn = (rng.next() + rng.next() - 1.0) * spread;
            let de = (rng.next() + rng.next() - 1.0) * spread;
            spots.push((cn + dn, ce + de));
        }
    }
    // Arbres isolés de savane.
    for _ in 0..700 {
        let (r, a) = (TREE_RADIUS * rng.next().sqrt(), rng.range(0.0, std::f32::consts::TAU));
        spots.push((r * a.cos(), r * a.sin()));
    }

    let mut planted = 0;
    // Imposteurs par tuile : (pied, hauteur, rotation, couleur).
    let mut tuiles: std::collections::HashMap<(i32, i32), Vec<ArbreLoin>> = std::collections::HashMap::new();
    let teintes = [[0.16, 0.30, 0.10], [0.22, 0.34, 0.12], [0.28, 0.36, 0.14], [0.13, 0.25, 0.10]];
    for (n, e) in spots {
        if (n * n + e * e).sqrt() > TREE_RADIUS
            || airfield_distance(n, e) < 120.0
            || in_approach_funnel(n, e)
            || shore_distance(n, e) < 30.0
            || urban_density(n, e) > 0.35
        {
            continue;
        }
        let h = terrain_height(n, e);
        let size = rng.range(3.5, 8.0);
        let trunk_h = size * rng.range(0.45, 0.8);
        let flat = rng.range(0.5, 0.75); // houppier aplati (manguier, acacia)
        let i_feuille = (rng.next() * leaves.len() as f32) as usize % leaves.len();
        let leaf = leaves[i_feuille].clone();
        commands.spawn((
            Mesh3d(trunk.clone()),
            MeshMaterial3d(bark.clone()),
            Transform::from_xyz(e, h + trunk_h / 2.0, -n).with_scale(Vec3::new(size * 0.12, trunk_h, size * 0.12)),
            NotShadowCaster,
            ArbreDecor,
            Name::new("Arbre (tronc)"),
            bevy::render::view::VisibilityRange::abrupt(0.0, PORTEE_ARBRES),
        ));
        commands.spawn((
            Mesh3d(crown.clone()),
            MeshMaterial3d(leaf),
            Transform::from_xyz(e, h + trunk_h + size * flat * 0.6, -n)
                .with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
                .with_scale(Vec3::new(size, size * flat, size * rng.range(0.8, 1.1))),
            ArbreDecor,
            Name::new("Arbre (houppier)"),
            bevy::render::view::VisibilityRange::abrupt(0.0, PORTEE_ARBRES),
        ));
        // Même arbre en imposteur (couleur du feuillage, un peu éclaircie par
        // la texture), pour le lointain.
        let t = teintes[i_feuille];
        let haut = trunk_h + size * flat * 1.2;
        tuiles
            .entry(((e / TUILE_ARBRES).floor() as i32, (n / TUILE_ARBRES).floor() as i32))
            .or_default()
            .push((Vec3::new(e, h, -n), haut, rng.range(0.0, std::f32::consts::PI), [t[0] * 1.6, t[1] * 1.6, t[2] * 1.6, 1.0]));
        planted += 1;
    }
    let mat_loin = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(texture_silhouette())),
        alpha_mode: AlphaMode::Mask(0.5),
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.95,
        reflectance: 0.2,
        ..default()
    });
    let n_tuiles = tuiles.len();
    for (_, arbres) in tuiles {
        commands.spawn((
            Mesh3d(meshes.add(maillage_imposteurs(&arbres))),
            MeshMaterial3d(mat_loin.clone()),
            NotShadowCaster,
            ImposteursArbres,
            Name::new("Arbres lointains"),
            bevy::render::view::VisibilityRange { start_margin: 200.0..300.0, end_margin: PORTEE_ARBRES..PORTEE_ARBRES + 300.0, use_aabb: true },
        ));
    }
    info!("décor : {planted} arbres ({n_tuiles} tuiles d'imposteurs)");

    // (Les nuages sont gérés par `meteo.rs` : billboards selon la météo.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bruit_raccordable() {
        // La valeur au bord droit égale celle du bord gauche : pas de couture.
        for v in [0.0, 0.3, 0.77] {
            assert!((fbm(0.0, v, 4, 5, 1) - fbm(1.0, v, 4, 5, 1)).abs() < 1e-4);
        }
    }

    #[test]
    fn mipmaps_image_rectangulaire() {
        // 6 × 3 → 3 × 1 → 1 × 1 : 3 niveaux, dernier niveau = moyenne.
        let base = vec![100u8; 6 * 3 * 4];
        let (data, levels) = mip_chain(&base, 6, 3);
        assert_eq!(levels, 3);
        assert_eq!(data.len(), (18 + 3 + 1) * 4);
        assert_eq!(data[data.len() - 4], 100);
    }

    #[test]
    fn chaine_de_mipmaps_complete() {
        let img = make_image(8, |_, _| [0.5, 0.5, 0.5]);
        assert_eq!(img.texture_descriptor.mip_level_count, 4); // 8, 4, 2, 1
        assert_eq!(img.data.len(), (64 + 16 + 4 + 1) * 4);
    }
}
