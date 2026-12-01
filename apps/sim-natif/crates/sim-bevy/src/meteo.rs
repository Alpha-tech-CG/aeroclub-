//! Météo visible et ressentie : soleil, nuages, plafond, pluie, brume et
//! brouillard, avec cinq situations types (touche **F4** en vol) :
//!
//! - **Beau temps** : cumulus épars, visibilité 25 km, vent faible ;
//! - **Brume** : air laiteux de saison sèche, visibilité 6 km ;
//! - **Nuageux** : cumulus nombreux, ciel grisé, visibilité 12 km ;
//! - **Orageux** : plafond bas, cumulonimbus, pluie, rafales et turbulence ;
//! - **Brouillard** : couche au sol (350 m de visibilité près de la piste),
//!   ciel dégagé au-dessus de 800 ft environ.
//!
//! Les nuages sont des « bouffées » : images de nuage générées ici (bruit
//! fractal, aucun fichier), posées face à la caméra et regroupées en cumulus.
//! La situation choisie règle aussi la brume du rendu (`DistanceFog`), le
//! voile du ciel (`render::Graphics::voile`), la lumière du soleil et le vent
//! et la turbulence du modèle de vol.

use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::camera::ChaseCam;
use crate::decor::fbm;
use crate::flight::Sim;
use crate::pages::AppState;
use crate::world::field_elev;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Ciel {
    #[default]
    Beau,
    Brume,
    Nuageux,
    Orageux,
    Brouillard,
}

/// Réglages d'une situation météo.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reglages {
    /// Visibilité (m) en altitude.
    pub(crate) visibilite_m: f32,
    /// Part des cumulus affichés (0..1).
    pub(crate) couverture: f32,
    /// Voile du ciel (0 clair .. 1 couvert sombre).
    pub(crate) voile: f32,
    /// Base des nuages au-dessus du terrain (m).
    pub(crate) base_m: f32,
    /// Plafond couvert (couche continue) au-dessus du terrain (m).
    pub(crate) plafond_m: Option<f32>,
    /// Sommet de la couche (nuages ou brume) au-dessus du terrain (m) : au-dessus,
    /// ciel bleu dégagé et mer de nuages (ou brume) sous l'avion.
    pub(crate) sommet_m: Option<f32>,
    /// Part de trouées dans la couche (0 couvert … 0,5 fragmenté).
    pub(crate) trous: f32,
    pub(crate) pluie: bool,
    pub(crate) cumulonimbus: bool,
    /// Vent au sol : provenance (°) et force (kt), turbulence (0..1).
    pub(crate) vent: (f32, f32),
    pub(crate) turbulence: f32,
}

impl Ciel {
    pub(crate) const TOUS: [Ciel; 5] = [Ciel::Beau, Ciel::Brume, Ciel::Nuageux, Ciel::Orageux, Ciel::Brouillard];

    pub(crate) fn nom(self) -> &'static str {
        match self {
            Ciel::Beau => "Beau temps",
            Ciel::Brume => "Brume",
            Ciel::Nuageux => "Nuageux",
            Ciel::Orageux => "Orageux",
            Ciel::Brouillard => "Brouillard",
        }
    }

    pub(crate) fn reglages(self) -> Reglages {
        let r = Reglages {
            visibilite_m: 25_000.0,
            couverture: 0.35,
            voile: 0.0,
            base_m: 1_500.0,
            plafond_m: None,
            sommet_m: None,
            trous: 0.0,
            pluie: false,
            cumulonimbus: false,
            vent: (230.0, 6.0),
            turbulence: 0.12,
        };
        match self {
            Ciel::Beau => r,
            // Brume de saison sèche : couche laiteuse jusqu'à ~1 500 m, air pur au-dessus.
            Ciel::Brume => Reglages { visibilite_m: 6_000.0, couverture: 0.15, voile: 0.18, sommet_m: Some(1_500.0), vent: (200.0, 4.0), turbulence: 0.05, ..r },
            // Stratocumulus fragmentés : couche de 1 100 à 1 800 m avec des trouées.
            Ciel::Nuageux => Reglages {
                visibilite_m: 12_000.0,
                couverture: 0.95,
                voile: 0.38,
                base_m: 1_100.0,
                plafond_m: Some(1_100.0),
                sommet_m: Some(1_800.0),
                trous: 0.38,
                vent: (240.0, 10.0),
                turbulence: 0.25,
                ..r
            },
            Ciel::Orageux => Reglages {
                visibilite_m: 5_000.0,
                couverture: 1.0,
                voile: 0.7,
                base_m: 700.0,
                plafond_m: Some(900.0),
                sommet_m: Some(3_200.0),
                trous: 0.0,
                pluie: true,
                cumulonimbus: true,
                vent: (260.0, 18.0),
                turbulence: 0.55,
            },
            Ciel::Brouillard => Reglages { visibilite_m: 15_000.0, couverture: 0.08, voile: 0.25, vent: (0.0, 1.0), turbulence: 0.0, ..r },
        }
    }

    /// METAR simplifié (pour l'annonce à l'écran et la radio).
    pub(crate) fn resume(self) -> String {
        let r = self.reglages();
        let vis = if self == Ciel::Brouillard { "350 m au sol".to_string() } else { format!("{:.0} km", r.visibilite_m / 1000.0) };
        let nuages = match self {
            Ciel::Beau => "quelques cumulus",
            Ciel::Brume => "ciel laiteux",
            Ciel::Nuageux => "nuages fragmentés",
            Ciel::Orageux => "couvert, orages, pluie",
            Ciel::Brouillard => "brouillard au sol",
        };
        format!("{} — vent {:03.0}° {:.0} kt, visibilité {vis}, {nuages}", self.nom(), r.vent.0, r.vent.1)
    }

    /// Fraîcheur apportée par la situation (°C) : nuages et pluie coupent le
    /// soleil, l'orage fait chuter la température.
    fn rafraichissement(self) -> f32 {
        match self {
            Ciel::Beau => 0.0,
            Ciel::Brume => 1.0,
            Ciel::Nuageux => 2.5,
            Ciel::Orageux => 6.0,
            Ciel::Brouillard => 1.5,
        }
    }
}

/// Température sous abri au terrain (°C) selon l'heure et la météo, calée sur
/// le climat de Brazzaville : minimum ~22 °C vers 6 h, maximum ~31 °C vers 14 h.
/// La courbe monte vite le matin et redescend lentement le soir, comme le vrai
/// cycle diurne. Par mauvais temps l'amplitude se réduit (nuit moins fraîche,
/// après-midi moins chaude).
pub(crate) fn temperature_sol_c(heure: f32, ciel: Ciel) -> f32 {
    let (t_min, t_max) = (22.0_f32, 31.0_f32);
    let h = heure.rem_euclid(24.0);
    // Phase 0 à 6 h (minimum), 1 à 14 h (maximum), puis décroissance jusqu'à 6 h.
    let x = if (6.0..14.0).contains(&h) {
        let f = (h - 6.0) / 8.0;
        0.5 - 0.5 * (f * std::f32::consts::PI).cos()
    } else {
        let f = if h >= 14.0 { (h - 14.0) / 16.0 } else { (h + 10.0) / 16.0 };
        0.5 + 0.5 * (f * std::f32::consts::PI).cos()
    };
    let amortie = 1.0 - ciel.rafraichissement() / 10.0;
    let moyenne = (t_min + t_max) / 2.0 - ciel.rafraichissement() * 0.4;
    moyenne + (x - 0.5) * (t_max - t_min) * amortie
}

/// Humidité relative (0..1) : air saturé à l'aube (rosée, brumes), plus sec
/// l'après-midi quand il fait chaud, très humide sous la pluie.
pub(crate) fn humidite(heure: f32, ciel: Ciel) -> f32 {
    let t = temperature_sol_c(heure, Ciel::Beau);
    // ≈ 95 % à 22 °C, ≈ 60 % à 31 °C.
    let base = 0.95 - (t - 22.0) / 9.0 * 0.35;
    let plus = match ciel {
        Ciel::Beau => 0.0,
        Ciel::Nuageux => 0.08,
        Ciel::Brume => 0.12,
        Ciel::Orageux | Ciel::Brouillard => 0.3,
    };
    (base + plus).clamp(0.3, 1.0)
}

/// Intensité des thermiques (0..1) : le soleil chauffe le sol de 9 h à 17 h
/// (maximum vers 14 h), les bulles d'air chaud montent jusqu'à la base des
/// cumulus. Rien par ciel couvert, brume épaisse ou la nuit ; rien non plus
/// au-dessus des nuages (on y vole « dans l'huile »).
pub(crate) fn thermiques(heure: f32, ciel: Ciel, hauteur_sol_m: f32) -> f32 {
    let soleil = if (9.0..17.0).contains(&heure) { ((heure - 9.0) / 8.0 * std::f32::consts::PI).sin().powf(0.7) } else { 0.0 };
    let ciel_f = match ciel {
        Ciel::Beau => 1.0,
        Ciel::Nuageux => 0.6,
        Ciel::Brume => 0.25,
        Ciel::Orageux | Ciel::Brouillard => 0.0,
    };
    let base = ciel.reglages().base_m;
    // Faible au ras du sol (les bulles se forment), pleine dès 150 m, nulle
    // 200 m au-dessus de la base.
    let profil = (hauteur_sol_m / 150.0).clamp(0.2, 1.0) * (1.0 - ((hauteur_sol_m - base) / 200.0).clamp(0.0, 1.0));
    0.8 * soleil * ciel_f * profil
}

/// Écart ISA (°C) du jour au terrain.
pub(crate) fn ecart_isa_c(heure: f32, ciel: Ciel) -> f32 {
    temperature_sol_c(heure, ciel) - fdm::isa_temperature_c(field_elev())
}

#[derive(Resource, Default)]
pub(crate) struct Meteo {
    pub(crate) ciel: Ciel,
    /// Météo réelle (METAR de Maya-Maya) en vigueur, si elle est active.
    pub(crate) reel: Option<crate::metar::Metar>,
    /// Le joueur a choisi une situation (F4) : la météo réelle ne l'écrase plus.
    manuel: bool,
    /// Situation dont les réglages sont en place (vent, nuages…) et version du METAR.
    applique: Option<(Ciel, u32)>,
    version: u32,
    /// Annonce affichée (s restantes).
    annonce: f32,
}

impl Meteo {
    /// Réglages en vigueur : ceux du METAR réel s'il y en a un, sinon ceux de
    /// la situation simulée.
    pub(crate) fn reglages(&self) -> Reglages {
        match &self.reel {
            Some(m) => m.reglages(),
            None => self.ciel.reglages(),
        }
    }
}

pub(crate) struct MeteoPlugin;

impl Plugin for MeteoPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(&SHADER_NUAGE, Shader::from_wgsl(include_str!("nuage.wgsl"), "nuage.wgsl"));
        app.add_plugins(MaterialPlugin::<NuageMat>::default());
        app.init_resource::<Meteo>()
            .add_systems(Startup, setup_meteo)
            .add_systems(OnEnter(AppState::Flight), spawn_annonce)
            // Après toute la logique (heure, ciel, caméra) : la lumière du soleil
            // est atténuée et la brume réglée en dernier.
            .add_systems(PostUpdate, (soleil, brume).chain())
            .add_systems(
                Update,
                (
                    changer_meteo,
                    suivre_metar,
                    appliquer,
                    orienter_bouffees,
                    teinter_nuages,
                    suivre_plafond,
                    couche_nuageuse,
                    pluie,
                    temperature,
                    maj_annonce,
                )
                    .chain(),
            );
    }
}

// ---------------------------------------------------------------------------
// Matériau des bouffées de nuage (`nuage.wgsl`).
// ---------------------------------------------------------------------------
const SHADER_NUAGE: Handle<Shader> = Handle::weak_from_u128(0x7a41_c2e9_5d03_4b16_9e8f_2c71_d4a0_b385);

#[derive(Asset, bevy::render::render_resource::AsBindGroup, TypePath, Debug, Clone)]
pub(crate) struct NuageMat {
    #[uniform(0)]
    u: NuageUniforme,
    #[texture(1)]
    #[sampler(2)]
    texture: Handle<Image>,
}

use uniforme_nuage::NuageUniforme;

mod uniforme_nuage {
    // Fonctions de contrôle générées par `ShaderType`, jamais appelées.
    #![allow(dead_code)]
    use bevy::prelude::*;

    #[derive(Clone, Copy, Debug, Default, bevy::render::render_resource::ShaderType)]
    pub(crate) struct NuageUniforme {
        pub(crate) soleil: Vec4,
        pub(crate) lumiere: Vec4,
        pub(crate) ciel_haut: Vec4,
        pub(crate) ciel_bas: Vec4,
        /// x : voile, y : clarté, z : altitude de la base (m), w : épaisseur (m).
        pub(crate) params: Vec4,
    }
}

impl Material for NuageMat {
    fn fragment_shader() -> bevy::render::render_resource::ShaderRef {
        SHADER_NUAGE.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// L'image tourne pour faire face à la caméra, mais on la garde visible des
    /// deux côtés.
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

// ---------------------------------------------------------------------------
// Textures générées (aucun fichier).
// ---------------------------------------------------------------------------
fn image_rgba(n: u32, f: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let c = f((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            for (k, v) in c.iter().enumerate() {
                // Couleurs en sRGB, alpha linéaire.
                let v = if k < 3 { v.clamp(0.0, 1.0).powf(1.0 / 2.2) } else { v.clamp(0.0, 1.0) };
                data.push((v * 255.0) as u8);
            }
        }
    }
    Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// Bouffée de cumulus : boule floue à bord découpé par le bruit, dessus
/// éclairé, dessous plus gris (le billboard garde son haut vers le ciel).
fn texture_bouffee(graine: u32) -> Image {
    image_rgba(128, |u, v| {
        let (dx, dy) = (u - 0.5, v - 0.52);
        let r = (dx * dx * 1.0 + dy * dy * 1.25).sqrt() * 2.0;
        let n = fbm(u * 1.0, v * 1.0, 4, 5, graine);
        let bord = (1.0 - r + (n - 0.5) * 0.55).clamp(0.0, 1.0);
        let a = (bord * 2.6).min(1.0).powf(1.3);
        // Ombrage vertical : haut blanc, bas gris bleuté.
        let l = 1.0 - 0.38 * v.powf(1.4) + (n - 0.5) * 0.10;
        [l, l * 1.01, l * 1.04, a]
    })
}

/// Éblouissement autour du soleil (lumière diffusée dans l'œil et l'optique) :
/// halo doux seulement. Le disque lui-même, à sa vraie taille (0,53°), est
/// dessiné par le ciel (`ciel.wgsl`).
fn texture_soleil() -> Image {
    image_rgba(128, |u, v| {
        let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let halo = (1.0 - r).max(0.0).powf(4.0) * 0.08; // ×14 en HDR
        [1.0, 0.97 - halo * 0.1, 0.90 - halo * 0.2, halo.min(1.0)]
    })
}

/// Couche nuageuse (se répète) : dessous gris bosselé, ou dessus blanc moutonné
/// (ombré dans les creux). `trous` : part de trouées (bords fondus).
fn texture_couche(trous: f32, dessus: bool) -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    let mut img = texture_couche_brute(trous, dessus);
    // Répétée sur des dizaines de km : sans ce mode, l'échantillonneur étire le
    // bord de l'image et la couche paraît d'une seule couleur.
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

fn texture_couche_brute(trous: f32, dessus: bool) -> Image {
    image_rgba(256, |u, v| {
        let n = fbm(u, v, 4, 6, 77);
        let fin = fbm(u * 4.0, v * 4.0, 3, 6, 91);
        let a = if trous <= 0.0 {
            (0.82 + (n - 0.5) * 0.4).clamp(0.6, 1.0).max(if dessus { 1.0 } else { 0.0 })
        } else {
            let t = ((n - trous - 0.04) / 0.08).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        if dessus {
            // Dessus : sommets éclatants, creux légèrement bleutés.
            // Bourrelets : sommets éclatants, creux ombrés (le soleil vient de haut).
            let l = 0.78 + (n - 0.5) * 0.70 + (fin - 0.5) * 0.25;
            [l, l, l * 1.02, a]
        } else {
            let l = 0.55 + (n - 0.5) * 0.35;
            [l, l * 1.01, l * 1.05, a]
        }
    })
}

// ---------------------------------------------------------------------------
// Création : soleil, champ de cumulus, plafond, gouttes de pluie.
// ---------------------------------------------------------------------------
#[derive(Component)]
struct Soleil;

/// Bouffée d'un nuage : n° du nuage, position relative à la base, partie
/// « tour » (sommet de cumulonimbus) ou corps.
#[derive(Component)]
struct Bouffee {
    nuage: usize,
    dessus_base: f32,
    tour: bool,
}

#[derive(Component)]
struct Plafond;

/// Dessus de la couche nuageuse (mer de nuages).
#[derive(Component)]
struct DessusCouche;

#[derive(Component)]
struct Goutte(Vec3);

#[derive(Resource)]
struct MateriauxMeteo {
    nuage: Vec<Handle<NuageMat>>,
    sombre: Handle<NuageMat>,
    soleil: Handle<StandardMaterial>,
    /// Dessous et dessus de la couche nuageuse.
    plafond: Handle<StandardMaterial>,
    dessus: Handle<StandardMaterial>,
}

/// Nombre de nuages du champ.
const NUAGES: usize = 70;
/// Nuages qui deviennent des cumulonimbus par temps orageux.
const CB: usize = 7;
const GOUTTES: usize = 500;

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

fn setup_meteo(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mats_nuage: ResMut<Assets<NuageMat>>,
    mut images: ResMut<Assets<Image>>,
) {
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let mut mat_nuage = |img: Handle<Image>| mats_nuage.add(NuageMat { u: NuageUniforme::default(), texture: img });
    let nuage: Vec<_> = (0..4).map(|k| mat_nuage(images.add(texture_bouffee(11 + k)))).collect();
    let sombre = mat_nuage(images.add(texture_bouffee(5)));
    let soleil = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(texture_soleil())),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        fog_enabled: false,
        // `look_at` tourne le quad face arrière vers la caméra : sans ceci il
        // était éliminé et le soleil n'apparaissait jamais.
        cull_mode: None,
        ..default()
    });
    commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(soleil.clone()), Transform::default(), NotShadowCaster, NotShadowReceiver, Soleil));

    // Champ de cumulus autour de Maya-Maya (2,5 à 18 km), 6 bouffées de corps
    // + 5 de « tour » (empilées) par nuage.
    let mut rng = Rng(0x0C0F_FEE5);
    for i in 0..NUAGES {
        let (r, a) = (rng.range(2_500.0, 18_000.0), rng.range(0.0, std::f32::consts::TAU));
        let (cn, ce) = (r * a.cos(), r * a.sin());
        let taille = rng.range(260.0, 560.0);
        for k in 0..11 {
            let tour = k >= 6;
            let (off, h, t) = if tour {
                let j = (k - 6) as f32;
                (Vec2::new(rng.range(-0.3, 0.3) * taille, rng.range(-0.3, 0.3) * taille), taille * (1.0 + j * 1.1), taille * (1.5 - j * 0.12))
            } else {
                (Vec2::new(rng.range(-1.0, 1.0) * taille, rng.range(-0.7, 0.7) * taille), rng.range(0.15, 0.55) * taille, taille * rng.range(0.9, 1.5))
            };
            let mat = if tour && k <= 7 { sombre.clone() } else { nuage[(i + k) % nuage.len()].clone() };
            commands.spawn((
                Mesh3d(quad.clone()),
                MeshMaterial3d(mat),
                Transform::from_xyz(ce + off.x, field_elev() + 1_500.0 + h, -cn + off.y).with_scale(Vec3::new(t * 1.4, t, 1.0)),
                Visibility::Hidden,
                Name::new("Nuage"),
                NotShadowCaster,
                NotShadowReceiver,
                Bouffee { nuage: i, dessus_base: h, tour },
            ));
        }
    }

    // Plafond couvert : grande nappe horizontale, vue de dessous comme de dessus.
    let tex = images.add(texture_couche(0.0, false));
    let plafond_handle = materials.add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.77, 0.80),
        base_color_texture: Some(tex),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(12.0)),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(60_000.0, 60_000.0))),
        MeshMaterial3d(plafond_handle.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
        Plafond,
    ));
    // Dessus de la couche : mer de nuages blanche, très étendue (au-dessus, la
    // visibilité porte loin et le bord ne doit pas se voir).
    let dessus = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(texture_couche(0.0, true))),
        alpha_mode: AlphaMode::Opaque,
        unlit: true,
        cull_mode: None,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(40.0)),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(200_000.0, 200_000.0))),
        MeshMaterial3d(dessus.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
        DessusCouche,
    ));

    // Pluie : traits fins autour de la caméra.
    let trait_pluie = meshes.add(Rectangle::new(0.012, 0.55));
    let mat_pluie = materials.add(StandardMaterial {
        base_color: Color::srgba(0.80, 0.85, 0.92, 0.35),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let mut rng = Rng(0xBADC_0FFE);
    for _ in 0..GOUTTES {
        let p = Vec3::new(rng.range(-15.0, 15.0), rng.range(-10.0, 10.0), rng.range(-15.0, 15.0));
        commands.spawn((Mesh3d(trait_pluie.clone()), MeshMaterial3d(mat_pluie.clone()), Transform::from_translation(p), Visibility::Hidden, NotShadowCaster, NotShadowReceiver, Goutte(p)));
    }
    let plafond_mat = plafond_handle;
    commands.insert_resource(MateriauxMeteo { nuage, sombre, soleil, plafond: plafond_mat, dessus });
}

// ---------------------------------------------------------------------------
// Choix et application de la situation.
// ---------------------------------------------------------------------------
fn changer_meteo(keys: Res<ButtonInput<KeyCode>>, state: Res<State<AppState>>, mut meteo: ResMut<Meteo>) {
    // Outil de dev : `ACADEMIE_METEO=orageux|brume|nuageux|brouillard`.
    if meteo.applique.is_none() {
        if let Ok(v) = std::env::var("ACADEMIE_METEO") {
            meteo.ciel = match v.as_str() {
                "brume" => Ciel::Brume,
                "nuageux" => Ciel::Nuageux,
                "orageux" => Ciel::Orageux,
                "brouillard" => Ciel::Brouillard,
                _ => Ciel::Beau,
            };
        }
    }
    if *state.get() == AppState::Flight && keys.just_pressed(KeyCode::F4) {
        let i = Ciel::TOUS.iter().position(|c| *c == meteo.ciel).unwrap_or(0);
        meteo.ciel = Ciel::TOUS[(i + 1) % Ciel::TOUS.len()];
        // Choix du joueur : on quitte la météo réelle jusqu'au prochain vol.
        meteo.manuel = true;
        meteo.reel = None;
        meteo.annonce = 6.0;
    }
}

/// Météo réelle : un nouveau METAR remplace la situation (sauf choix du
/// joueur avec F4, ou option coupée).
fn suivre_metar(recu: Res<crate::metar::MetarRecu>, opts: Res<crate::pages::GameOptions>, mut meteo: ResMut<Meteo>) {
    if !opts.meteo_reelle || meteo.manuel {
        if meteo.reel.is_some() && !opts.meteo_reelle {
            meteo.reel = None;
            meteo.version += 1;
        }
        return;
    }
    let Ok(m) = recu.0.lock() else { return };
    let Some(m) = m.as_ref() else { return };
    if meteo.reel.as_ref() == Some(m) {
        return;
    }
    meteo.ciel = m.ciel();
    meteo.reel = Some(m.clone());
    meteo.version += 1;
    meteo.annonce = 8.0;
}

/// Met en place la situation : nuages visibles et à la bonne hauteur, vent
/// et turbulence dans le modèle de vol.
fn appliquer(
    mut meteo: ResMut<Meteo>,
    mut gfx: ResMut<crate::render::Graphics>,
    mut sim: ResMut<Sim>,
    mut bouffees: Query<(&Bouffee, &mut Transform, &mut Visibility)>,
    mut plafond: Query<&mut Visibility, (With<Plafond>, Without<Bouffee>)>,
) {
    if meteo.applique == Some((meteo.ciel, meteo.version)) {
        return;
    }
    let premiere = meteo.applique.is_none();
    meteo.applique = Some((meteo.ciel, meteo.version));
    let r = meteo.reglages();
    // QNH réel : l'altimètre doit être calé, comme en vrai.
    if let Some(q) = meteo.reel.as_ref().and_then(|m| m.qnh_hpa) {
        sim.0.qnh_actual = q;
    }
    gfx.voile = r.voile;
    gfx.visibility_m = r.visibilite_m;
    let visibles = (r.couverture * NUAGES as f32).round() as usize;
    for (b, mut t, mut v) in &mut bouffees {
        let montre = b.nuage < visibles && (!b.tour || (r.cumulonimbus && b.nuage < CB));
        v.set_if_neq(if montre { Visibility::Inherited } else { Visibility::Hidden });
        // Sous une couche, les cumulus en percent le sommet : bosses de la mer de nuages.
        let base = r.sommet_m.map_or(r.base_m, |s| s - 120.0);
        t.translation.y = field_elev() + base + b.dessus_base;
    }
    for mut v in &mut plafond {
        v.set_if_neq(if r.plafond_m.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Au premier passage, le vent du vol (mission, vent de travers…) est gardé.
    if !premiere {
        sim.0.set_weather(fdm::Weather::from_bearing(
            r.vent.0,
            r.vent.1 / 1.943_84,
            4.0,
            r.turbulence,
            field_elev() + r.base_m,
            field_elev() + r.base_m + 1_300.0,
            if r.cumulonimbus { 0.8 } else { 0.4 },
        ));
    }
}

// ---------------------------------------------------------------------------
// Soleil : disque et halo, lumière atténuée sous un ciel couvert.
// ---------------------------------------------------------------------------
fn soleil(
    meteo: Res<Meteo>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    mut suns: Query<(&GlobalTransform, &mut DirectionalLight), With<crate::world::Sun>>,
    mut disque: Query<(&mut Transform, &mut Visibility), With<Soleil>>,
    mats: Option<Res<MateriauxMeteo>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let r = meteo.reglages();
    let Ok(cam) = cams.get_single() else { return };
    let Some((sun_g, mut lumiere)) = suns.iter_mut().next() else { return };
    let r = Reglages { voile: voile_effectif(&r, cam.translation().y - field_elev()), ..r };
    // La lumière voyage vers −toward_sun : son avant (−Z local) pointe à l'opposé du soleil.
    let vers_soleil = -sun_g.forward().as_vec3();
    lumiere.illuminance *= 1.0 - 0.75 * r.voile;
    let visible = vers_soleil.y > -0.02 && r.voile < 0.6;
    for (mut t, mut v) in &mut disque {
        v.set_if_neq(if visible { Visibility::Inherited } else { Visibility::Hidden });
        let d = 30_000.0;
        t.translation = cam.translation() + vers_soleil * d;
        t.look_at(cam.translation(), Vec3::Y);
        // Halo plus large et plus chaud près de l'horizon.
        let taille = d * 0.11 * (1.0 + (1.0 - vers_soleil.y.clamp(0.0, 1.0)) * 0.6);
        t.scale = Vec3::splat(taille);
    }
    if let Some(m) = mats.and_then(|m| materials.get_mut(&m.soleil)) {
        let a = (1.0 - r.voile * 1.6).clamp(0.0, 1.0) * if r.visibilite_m < 8_000.0 { 0.6 } else { 1.0 };
        // Teinte de la lumière du soleil (atmosphère) : blanc doré le jour,
        // orange puis rouge quand il se couche.
        // Le disque est des milliers de fois plus lumineux que le ciel : en
        // HDR il doit dépasser nettement le ciel autour (sinon, avec
        // l'exposition réglée sur le couchant, il disparaît dans la lueur).
        let l = lumiere.color.to_linear();
        let k = 14.0 * a;
        let c = Color::LinearRgba(LinearRgba::new(l.red * k, l.green * 0.97 * k, l.blue * 0.9 * k, 1.0));
        if m.base_color != c {
            m.base_color = c;
        }
    }
}

// ---------------------------------------------------------------------------
// Brume et brouillard : la distance de visibilité suit la situation et, par
// brouillard, la hauteur de la caméra au-dessus du terrain.
// ---------------------------------------------------------------------------
fn brume(
    meteo: Res<Meteo>,
    mut sky: ResMut<crate::render::SkyColors>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    expos: Query<&bevy::render::camera::Exposure, With<ChaseCam>>,
    suns: Query<&DirectionalLight, With<crate::world::Sun>>,
    mut fogs: Query<&mut DistanceFog>,
    mut clear: ResMut<ClearColor>,
) {
    let r = meteo.reglages();
    let h = cams.get_single().map(|c| c.translation().y - field_elev()).unwrap_or(500.0);
    let (vis, blanc) = visibilite(meteo.ciel, h, r.visibilite_m);
    // Dans la couche : on est dans le nuage. Au-dessus : air limpide, la mer de
    // nuages (ou la brume) s'étend jusqu'à l'horizon.
    let k = dans_couche(&r, h);
    let a = au_dessus_couche(&r, h);
    let vis = vis + (60_000.0 - vis) * a;
    let blanc = blanc * (1.0 - a);
    let (vis, blanc) = (vis + (70.0 - vis) * k, blanc.max(0.95 * k));
    if (sky.blanc - blanc).abs() > 1e-3 {
        sky.blanc = blanc;
    }
    let b = sky.brume;
    let horizon = LinearRgba::rgb(b.base.x, b.base.y, b.base.z);
    // Lobe côté soleil : Bevy le multiplie par la lumière du soleil (couleur ×
    // éclairement × exposition de la caméra) ; on divise d'autant pour obtenir
    // exactement le lobe du ciel.
    let expo = expos.get_single().copied().unwrap_or_default().exposure();
    let lumiere = suns
        .iter()
        .next()
        .map(|l| {
            let c = l.color.to_linear();
            Vec3::new(c.red, c.green, c.blue) * l.illuminance * expo
        })
        .unwrap_or(Vec3::ZERO);
    let lobe = if lumiere.min_element() > 1e-4 { b.lobe / lumiere } else { Vec3::ZERO } * (1.0 - blanc);
    let laiteux = LinearRgba::rgb(LAITEUX.x, LAITEUX.y, LAITEUX.z);
    let c = Color::LinearRgba(LinearRgba::rgb(
        horizon.red + (laiteux.red - horizon.red) * blanc,
        horizon.green + (laiteux.green - horizon.green) * blanc,
        horizon.blue + (laiteux.blue - horizon.blue) * blanc,
    ));
    for mut f in &mut fogs {
        f.falloff = FogFalloff::from_visibility_squared(vis);
        f.color = c;
        f.directional_light_color = Color::LinearRgba(LinearRgba::new(lobe.x, lobe.y, lobe.z, 1.0));
        f.directional_light_exponent = b.exposant;
    }
    if blanc > 0.5 {
        clear.0 = c;
    }
}

/// Visibilité (m) et part de blanc laiteux de la brume, selon la situation et
/// la hauteur au-dessus du terrain (m). Le brouillard est une couche au sol.
/// Blanc laiteux de la brume épaisse (linéaire), partagé avec le ciel.
pub(crate) const LAITEUX: Vec3 = Vec3::new(0.78, 0.80, 0.82);

pub(crate) fn visibilite(ciel: Ciel, hauteur_m: f32, vis_haut: f32) -> (f32, f32) {
    match ciel {
        Ciel::Brouillard => {
            // 350 m au sol, couche jusqu'à ~200 m, ciel clair au-dessus de ~250 m.
            let t = ((hauteur_m - 60.0) / 190.0).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            (350.0 + (vis_haut - 350.0) * t, 0.95 * (1.0 - t))
        }
        Ciel::Brume => (vis_haut, 0.35),
        Ciel::Orageux => (vis_haut, 0.25),
        _ => (vis_haut, 0.0),
    }
}

// ---------------------------------------------------------------------------
// Bouffées face à la caméra, plafond qui suit, pluie autour de la caméra.
// ---------------------------------------------------------------------------
fn orienter_bouffees(cams: Query<&GlobalTransform, With<ChaseCam>>, mut q: Query<(&Bouffee, &mut Transform, &Visibility)>) {
    let Ok(cam) = cams.get_single() else { return };
    let p = cam.translation();
    const PAVE: f32 = 36_000.0;
    for (_b, mut t, v) in &mut q {
        // Le champ de cumulus se répète tous les 36 km : il suit l'avion partout.
        let (dx, dz) = (p.x - t.translation.x, p.z - t.translation.z);
        t.translation.x += (dx / PAVE).round() * PAVE;
        t.translation.z += (dz / PAVE).round() * PAVE;
        if *v == Visibility::Hidden {
            continue;
        }
        // Tourne autour de la verticale vers la caméra : le dessus reste en haut.
        let d = Vec2::new(p.x - t.translation.x, p.z - t.translation.z);
        if d.length_squared() > 1.0 {
            t.rotation = Quat::from_rotation_y(d.x.atan2(d.y));
        }
    }
}

/// Éclairage des nuages selon l'heure (dorés au couchant, gris sous un voile,
/// presque noirs la nuit) : uniformes du shader des bouffées, teinte de la
/// mer de nuages et du plafond.
fn teinter_nuages(
    clock: Res<crate::world::GameClock>,
    meteo: Res<Meteo>,
    sky: Res<crate::render::SkyColors>,
    mats: Option<Res<MateriauxMeteo>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mats_nuage: ResMut<Assets<NuageMat>>,
    mut prec: Local<(f32, f32, f32)>,
) {
    let Some(mats) = mats else { return };
    let soleil = crate::atmosphere::soleil_vrai(clock.hours);
    let r = meteo.reglages();
    let voile = r.voile;
    let base = field_elev() + r.sommet_m.map_or(r.base_m, |s| s - 120.0);
    if (soleil.y - prec.0).abs() < 0.002 && (voile - prec.1).abs() < 0.01 && (base - prec.2).abs() < 1.0 && prec.0 != 0.0 {
        return;
    }
    *prec = (soleil.y + 1e-4, voile, base);
    let (direct, haut, bas) = lumieres_nuage(soleil, sky.zenith.to_linear(), sky.horizon.to_linear(), voile, base);
    for (h, clarte) in mats.nuage.iter().map(|h| (h, 1.0)).chain(std::iter::once((&mats.sombre, 0.45))) {
        if let Some(m) = mats_nuage.get_mut(h) {
            m.u = NuageUniforme {
                soleil: soleil.extend(0.0),
                lumiere: direct.extend(1.0),
                ciel_haut: haut.extend(1.0),
                ciel_bas: bas.extend(1.0),
                params: Vec4::new(voile, clarte, base, 650.0),
            };
        }
    }
    let c = nuage_eclaire(soleil, sky.horizon.to_linear(), voile);
    let dessus = nuage_eclaire(soleil, sky.horizon.to_linear(), 0.0);
    if let Some(m) = materials.get_mut(&mats.dessus) {
        let k = 1.25; // en plein soleil, le dessus des nuages éblouit
        m.base_color = Color::LinearRgba(LinearRgba::new(dessus.x * k, dessus.y * k, dessus.z * k, 1.0));
    }
    if let Some(m) = materials.get_mut(&mats.plafond) {
        // Dessous d'une couche : gris, éclairé seulement par la lumière qui la
        // traverse (sombre la nuit, plus sombre si la couche est épaisse).
        let g = c * (0.85 - 0.35 * voile);
        m.base_color = Color::LinearRgba(LinearRgba::new(g.x, g.y, g.z, 1.0));
    }
}

/// Lumières reçues par un nuage dont la base est à l'altitude `base` (m) :
/// directe du soleil (après l'atmosphère, atténuée par le voile), du ciel par
/// le haut, du sol par le bas. Linéaires, même échelle que l'ancien nuage
/// blanc (≈ 1 à midi).
pub(crate) fn lumieres_nuage(soleil: Vec3, zenith: LinearRgba, horizon: LinearRgba, voile: f32, base: f32) -> (Vec3, Vec3, Vec3) {
    let tr = crate::atmosphere::transmission_soleil(soleil, base + 300.0);
    let m = tr.max_element();
    let jour = ((soleil.y + 0.02) / 0.06).clamp(0.0, 1.0);
    // Teinte de la transmission, force adoucie (l'œil s'adapte au couchant).
    let direct = tr / m.max(1e-3) * m.sqrt() * 0.95 * jour * (1.0 - 0.7 * voile.clamp(0.0, 1.0));
    let z = Vec3::new(zenith.red, zenith.green, zenith.blue);
    let h = Vec3::new(horizon.red, horizon.green, horizon.blue);
    let haut = (z * 0.5 + h * 0.5) * 0.6 + Vec3::splat(0.01);
    // Sol de savane et de forêt, éclairé par le soleil et le ciel.
    let sol = Vec3::new(0.30, 0.32, 0.22) * (direct * soleil.y.max(0.0) + h * 0.5);
    let bas = sol * 0.6 + h * 0.15 + Vec3::splat(0.006);
    (direct, haut, bas)
}

/// Couleur d'un nuage (linéaire) : la lumière du soleil qui traverse
/// l'atmosphère jusqu'à lui (blanche à midi, dorée puis orange au couchant),
/// plus la lumière diffuse du ciel ; la nuit, à peine visibles. Sous un voile,
/// gris de même clarté.
pub(crate) fn nuage_eclaire(soleil: Vec3, horizon: LinearRgba, voile: f32) -> Vec3 {
    let tr = crate::atmosphere::transmission_soleil(soleil, field_elev() + 1_500.0);
    let tr = tr / tr.max_element().max(1e-3);
    let jour = ((soleil.y + 0.03) / 0.12).clamp(0.0, 1.0);
    let ciel = Vec3::new(horizon.red, horizon.green, horizon.blue);
    let c = tr * (0.95 * jour) + ciel * 0.45 + Vec3::splat(0.02);
    let l = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    c.lerp(Vec3::splat(l * 0.8), voile.clamp(0.0, 1.0)).min(Vec3::splat(1.3))
}

/// Part (0..1) de la hauteur `h` (m au-dessus du terrain) AU-DESSUS du sommet
/// de la couche (fondu sur 150 m).
pub(crate) fn au_dessus_couche(r: &Reglages, h: f32) -> f32 {
    r.sommet_m.map_or(0.0, |t| crate::world::smoothstep(t, t + 150.0, h))
}

/// Part (0..1) de `h` DANS la couche nuageuse (entre plafond et sommet).
pub(crate) fn dans_couche(r: &Reglages, h: f32) -> f32 {
    match (r.plafond_m, r.sommet_m) {
        (Some(b), Some(t)) => crate::world::smoothstep(b - 30.0, b + 30.0, h) * (1.0 - crate::world::smoothstep(t - 30.0, t + 30.0, h)),
        _ => 0.0,
    }
}

/// Voile du ciel vu d'une hauteur `h` : au-dessus de la couche, ciel bleu.
pub(crate) fn voile_effectif(r: &Reglages, h: f32) -> f32 {
    r.voile * (1.0 - au_dessus_couche(r, h))
}

/// Couche nuageuse : trouées selon la météo, dessus qui suit la caméra au
/// sommet de la couche, voile du ciel qui se lève quand on passe au-dessus.
fn couche_nuageuse(
    meteo: Res<Meteo>,
    mats: Option<Res<MateriauxMeteo>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut gfx: ResMut<crate::render::Graphics>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    mut dessus: Query<(&mut Transform, &mut Visibility), (With<DessusCouche>, Without<Plafond>)>,
    mut dessous: Query<&mut Visibility, (With<Plafond>, Without<DessusCouche>)>,
    mut trous_faits: Local<Option<f32>>,
) {
    let r = meteo.reglages();
    let Some(mats) = mats else { return };
    // Textures refaites quand la part de trouées change (changement de météo).
    // Vu de haut, une couche fragmentée paraît plus fermée qu'en dessous (on la
    // regarde de biais) : le dessus a moins de trouées.
    if *trous_faits != Some(r.trous) {
        *trous_faits = Some(r.trous);
        if let Some(m) = materials.get_mut(&mats.plafond) {
            m.base_color_texture = Some(images.add(texture_couche(r.trous, false)));
        }
        if let Some(m) = materials.get_mut(&mats.dessus) {
            m.base_color_texture = Some(images.add(texture_couche(r.trous * 0.55, true)));
            m.alpha_mode = if r.trous > 0.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
        }
    }
    let Ok(cam) = cams.get_single() else { return };
    let p = cam.translation();
    let h = p.y - field_elev();
    let v = voile_effectif(&r, h);
    if (gfx.voile - v).abs() > 0.01 {
        gfx.voile = v;
    }
    let couche = r.plafond_m.zip(r.sommet_m);
    // Au-dessus de la couche, la nappe grise du dessous ne doit pas voiler la mer
    // de nuages (on ne voit que le dessus, et le sol par les trouées).
    let sous_le_sommet = r.sommet_m.is_none_or(|s| h < s);
    for mut v in &mut dessous {
        v.set_if_neq(if r.plafond_m.is_some() && sous_le_sommet { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (mut t, mut vis) in &mut dessus {
        vis.set_if_neq(if couche.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((_, sommet)) = couche {
            t.translation = Vec3::new((p.x / 2_000.0).round() * 2_000.0, field_elev() + sommet, (p.z / 2_000.0).round() * 2_000.0);
        }
    }
}

fn suivre_plafond(meteo: Res<Meteo>, cams: Query<&GlobalTransform, With<ChaseCam>>, mut q: Query<&mut Transform, With<Plafond>>) {
    let Some(base) = meteo.reglages().plafond_m else { return };
    let Ok(cam) = cams.get_single() else { return };
    let p = cam.translation();
    for mut t in &mut q {
        // Accroché par pas de 2 km : la texture ne glisse pas avec la caméra.
        t.translation = Vec3::new((p.x / 2_000.0).round() * 2_000.0, field_elev() + base, (p.z / 2_000.0).round() * 2_000.0);
    }
}

fn pluie(
    time: Res<Time>,
    meteo: Res<Meteo>,
    state: Res<State<AppState>>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    mut q: Query<(&mut Goutte, &mut Transform, &mut Visibility)>,
) {
    let r = meteo.reglages();
    let Ok(cam) = cams.get_single() else { return };
    let p = cam.translation();
    let sous_plafond = r.plafond_m.is_none_or(|b| p.y < field_elev() + b);
    let actif = r.pluie && sous_plafond && *state.get() == AppState::Flight;
    let dt = time.delta_secs();
    for (mut g, mut t, mut v) in &mut q {
        v.set_if_neq(if actif { Visibility::Inherited } else { Visibility::Hidden });
        if !actif {
            continue;
        }
        g.0.y -= 9.0 * dt;
        if g.0.y < -10.0 {
            g.0.y += 20.0;
        }
        t.translation = p + g.0;
        let d = p - t.translation;
        t.rotation = Quat::from_rotation_y(d.x.atan2(d.z));
    }
}

// ---------------------------------------------------------------------------
// Annonce à l'écran au changement de situation.
// ---------------------------------------------------------------------------
#[derive(Component)]
struct TexteMeteo;

fn spawn_annonce(mut commands: Commands, fonts: Res<crate::pages::UiFonts>) {
    commands.spawn((
        Text::new(""),
        TextFont { font: fonts.ui.clone(), font_size: 18.0, ..default() },
        TextColor(Color::srgb(0.95, 0.96, 0.98)),
        Node { position_type: PositionType::Absolute, top: Val::Px(70.0), left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-300.0)), width: Val::Px(600.0), justify_content: JustifyContent::Center, ..default() },
        Visibility::Hidden,
        StateScoped(AppState::Flight),
        TexteMeteo,
    ));
}

/// Température de l'air : l'écart ISA du jour (heure + météo) est donné au
/// modèle de vol, qui en déduit la densité de l'air (performances).
fn temperature(clock: Res<crate::world::GameClock>, meteo: Res<Meteo>, sim: Option<ResMut<Sim>>) {
    let Some(mut sim) = sim else { return };
    // Température réelle (METAR) si elle est connue.
    let e = match meteo.reel.as_ref().and_then(|m| m.temp_c) {
        Some(t) => t - fdm::isa_temperature_c(field_elev()),
        None => ecart_isa_c(clock.hours, meteo.ciel),
    };
    // Évolution lente : pas de saut quand on change de météo (F4).
    let actuel = sim.0.ecart_isa_c;
    // Avion neuf ou à l'arrêt : valeur directe (sinon le premier décollage se
    // ferait dans un air ISA, trop dense).
    let arret = sim.0.state.velocity.length() < 3.0;
    if arret && (actuel - e).abs() > 3.0 {
        sim.0.ecart_isa_c = e;
    } else if (actuel - e).abs() > 0.01 {
        sim.0.ecart_isa_c = actuel + (e - actuel).clamp(-0.02, 0.02);
    }
    sim.0.humidite = meteo.reel.as_ref().and_then(|m| m.humidite()).unwrap_or_else(|| humidite(clock.hours, meteo.ciel));
    let hauteur = sim.0.state.altitude() - field_elev();
    sim.0.thermique = if sim.0.telemetry.on_ground { 0.0 } else { thermiques(clock.hours, meteo.ciel, hauteur) };
}

fn maj_annonce(
    time: Res<Time>,
    clock: Res<crate::world::GameClock>,
    mut meteo: ResMut<Meteo>,
    mut q: Query<(&mut Text, &mut Visibility), With<TexteMeteo>>,
) {
    meteo.annonce = (meteo.annonce - time.delta_secs()).max(0.0);
    let montre = meteo.annonce > 0.0;
    let t = temperature_sol_c(clock.hours, meteo.ciel);
    let txt = match &meteo.reel {
        Some(m) => format!("Météo réelle {} : {}   (F4 : changer)", crate::region::r().oaci, m.en_clair()),
        None => format!("Météo : {}, {t:.0} °C   (F4 : changer)", meteo.ciel.resume()),
    };
    for (mut t, mut v) in &mut q {
        v.set_if_neq(if montre { Visibility::Inherited } else { Visibility::Hidden });
        if montre && t.0 != txt {
            t.0 = txt.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brouillard_en_couche_au_sol() {
        let (sol, blanc_sol) = visibilite(Ciel::Brouillard, 0.0, 15_000.0);
        let (haut, blanc_haut) = visibilite(Ciel::Brouillard, 400.0, 15_000.0);
        assert!((sol - 350.0).abs() < 1.0 && blanc_sol > 0.8);
        assert!((haut - 15_000.0).abs() < 1.0 && blanc_haut < 0.01);
    }

    #[test]
    fn orage_plus_sombre_et_plus_venteux_que_beau_temps() {
        let (b, o) = (Ciel::Beau.reglages(), Ciel::Orageux.reglages());
        assert!(o.voile > b.voile && o.vent.1 > b.vent.1 && o.turbulence > b.turbulence);
        assert!(o.visibilite_m < b.visibilite_m && o.pluie && o.plafond_m.is_some());
    }

    #[test]
    fn temperature_suit_la_journee_et_la_meteo() {
        let t6 = temperature_sol_c(6.0, Ciel::Beau);
        let t14 = temperature_sol_c(14.0, Ciel::Beau);
        assert!((t6 - 22.0).abs() < 0.5 && (t14 - 31.0).abs() < 0.5, "{t6} {t14}");
        // Continue à minuit et monte le matin.
        assert!((temperature_sol_c(23.999, Ciel::Beau) - temperature_sol_c(0.0, Ciel::Beau)).abs() < 0.05);
        assert!(temperature_sol_c(10.0, Ciel::Beau) > t6);
        // L'orage rafraîchit l'après-midi.
        assert!(temperature_sol_c(14.0, Ciel::Orageux) < t14 - 3.0);
        // Écart ISA positif à Maya-Maya (ISA ≈ 13 °C au terrain).
        assert!(ecart_isa_c(14.0, Ciel::Beau) > 15.0);
    }

    #[test]
    fn thermiques_l_apres_midi_sous_les_cumulus() {
        assert!(thermiques(14.0, Ciel::Beau, 600.0) > 0.6);
        assert_eq!(thermiques(7.0, Ciel::Beau, 600.0), 0.0);
        assert_eq!(thermiques(14.0, Ciel::Orageux, 600.0), 0.0);
        // Au-dessus de la base des cumulus (1 500 m) : air calme.
        assert_eq!(thermiques(14.0, Ciel::Beau, 1800.0), 0.0);
        assert!(humidite(6.0, Ciel::Beau) > humidite(14.0, Ciel::Beau) + 0.25);
    }

    #[test]
    fn nuages_blancs_a_midi_dores_au_couchant() {
        let ciel = LinearRgba::new(0.4, 0.5, 0.65, 1.0);
        let midi = nuage_eclaire(Vec3::new(0.1, 0.99, -0.1).normalize(), ciel, 0.0);
        assert!(midi.min_element() > 0.8, "midi : nuage blanc lumineux {midi}");
        let couchant = nuage_eclaire(Vec3::new(-0.98, 0.05, -0.2).normalize(), LinearRgba::new(0.5, 0.35, 0.2, 1.0), 0.0);
        assert!(couchant.x > couchant.z * 1.5, "couchant : doré {couchant}");
        let nuit = nuage_eclaire(Vec3::new(0.0, -0.5, -0.2).normalize(), LinearRgba::new(0.01, 0.012, 0.02, 1.0), 0.0);
        assert!(nuit.max_element() < 0.05, "nuit : sombre {nuit}");
    }

    #[test]
    fn f4_fait_le_tour_des_situations() {
        let mut c = Ciel::Beau;
        for _ in 0..Ciel::TOUS.len() {
            let i = Ciel::TOUS.iter().position(|x| *x == c).unwrap();
            c = Ciel::TOUS[(i + 1) % Ciel::TOUS.len()];
        }
        assert_eq!(c, Ciel::Beau);
    }
}

/// Bascule de région (`monde::basculer`) : les cumulus restent au même endroit
/// du ciel dans le nouveau repère.
pub(crate) fn decaler_nuages(world: &mut World, d: Vec3) {
    let mut q = world.query_filtered::<&mut Transform, With<Bouffee>>();
    for mut t in q.iter_mut(world) {
        t.translation += d;
    }
}
