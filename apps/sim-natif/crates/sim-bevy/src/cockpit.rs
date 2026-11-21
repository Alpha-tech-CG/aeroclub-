//! Vue cockpit : habitacle 3D simple (tableau de bord, auvent, capot, montants
//! de pare-brise, aile haute et hauban, deux manches animés) et regard libre.
//!
//! Le tableau affiche les VRAIS instruments : la caméra des instruments rend
//! dans une texture (`instruments::PanelImage`), posée ici sur le tableau et,
//! en vue extérieure, sous forme de bandeau en bas de l'écran.
//!
//! Repère : celui du modèle d'avion (origine = centre de gravité, +X droite,
//! +Y haut, −Z avant). L'habitacle suit la pose de l'avion à chaque image ;
//! le modèle extérieur est masqué en vue cockpit.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::aircraft_view::AircraftRoot;
use crate::flight::FlightInput;
use crate::instruments::{boutons, cadrans, PanelImage, AFFICHEURS, BANDE_H, COMPAS_CENTRE, COMPAS_TAILLE, PANEL_H, PANEL_W, TEXTURE_H};

/// Position des yeux du pilote (place gauche), dans le repère du tableau.
pub(crate) const EYE: Vec3 = Vec3::new(-0.28, 1.03, -0.55);
/// Le tableau, les manches, les leviers et les meubles de cabine sont posés
/// dans le fuselage du modèle extérieur (`tools/blender/c172/`) par ce
/// décalage et cette échelle : auvent au ras de la base du pare-brise, œil à
/// 1,6 m du sol (vue au-dessus du capot ≈ −11°), tableau à la largeur de la
/// cabine.
pub(crate) const ECHELLE: f32 = 0.88;
pub(crate) const DECALAGE: Vec3 = Vec3::new(0.0, -0.806, 0.534);
/// Habitacle vu de l'intérieur (parois percées sous les vitres), dans le
/// repère de l'avion, généré avec le modèle extérieur.
const HABITACLE: &str = "aircraft/C172/habitacle.glb";

/// Placement du tableau (décalage, échelle) de l'avion en cours : celui du
/// PI 01 par défaut, ou celui de `aircraft/<code>/cabine.toml`.
static PLACE: std::sync::Mutex<(Vec3, f32, Vec3)> = std::sync::Mutex::new((DECALAGE, ECHELLE, EYE));

fn place() -> (Vec3, f32, Vec3) {
    PLACE.lock().map(|p| *p).unwrap_or((DECALAGE, ECHELLE, EYE))
}

/// Œil du pilote dans le repère de l'avion.
pub(crate) fn oeil() -> Vec3 {
    let (d, e, o) = place();
    d + o * e
}

/// Cabine propre à un avion (`aircraft/<code>/cabine.toml`) : la planche
/// d'instruments commune (cadrans, radios, GPS, manches) est posée dans son
/// habitacle par `decalage` et `echelle` ; chaque modèle est facultatif
/// (chaîne vide = aucun).
#[derive(serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct ConfigCabine {
    pub(crate) decalage: [f32; 3],
    pub(crate) echelle: f32,
    /// Parois vues de l'intérieur, repère de l'avion.
    #[serde(default)]
    pub(crate) habitacle: String,
    /// Planche de bord (boîtier, commandes), repère du tableau.
    #[serde(default)]
    pub(crate) tableau: String,
    /// Meubles de cabine (sièges, plancher…), repère du tableau.
    #[serde(default)]
    pub(crate) meubles: String,
    /// Œil du pilote dans le repère du tableau (défaut : celui du PI 01).
    #[serde(default = "oeil_pi01")]
    pub(crate) oeil: [f32; 3],
}

fn oeil_pi01() -> [f32; 3] {
    EYE.to_array()
}

impl ConfigCabine {
    /// Cabine du PI 01 (défaut de tout avion sans `cabine.toml`).
    fn pi01() -> Self {
        let present = |f: &str| if crate::fleet::asset_root().join(f).is_file() { f.to_string() } else { String::new() };
        Self {
            decalage: DECALAGE.to_array(),
            echelle: ECHELLE,
            habitacle: present(HABITACLE),
            tableau: present("aircraft/C172/cockpit.glb"),
            meubles: present("aircraft/C172/cabine.glb"),
            oeil: oeil_pi01(),
        }
    }

    pub(crate) fn pour(code: &str) -> Self {
        let chemin = crate::fleet::asset_root().join(format!("aircraft/{code}/cabine.toml"));
        match std::fs::read_to_string(&chemin).map(|t| toml::from_str::<Self>(&t)) {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => {
                warn!("cabine de {code} illisible ({e}) : cabine du PI 01");
                Self::pi01()
            }
            Err(_) => Self::pi01(),
        }
    }
}

/// Modèles de cabine remplaçables selon l'avion.
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum PartieCabine {
    Habitacle,
    Tableau,
    Meubles,
}

/// Nœud « Tableau » (planche commune), placé selon la cabine de l'avion.
#[derive(Component)]
pub(crate) struct NoeudTableau;

/// Change de cabine quand l'avion change : place la planche, recharge
/// l'habitacle, la planche de bord et les meubles de cet avion.
#[allow(clippy::type_complexity)]
pub(crate) fn adapter_cabine(
    mut commands: Commands,
    assets: Res<AssetServer>,
    courant: Res<crate::aircraft_view::ModeleCourant>,
    mut fait: Local<String>,
    racine: Query<Entity, With<CockpitRoot>>,
    mut tableau: Query<(Entity, &mut Transform), With<NoeudTableau>>,
    parties: Query<(Entity, &PartieCabine)>,
) {
    if courant.code.is_empty() || *fait == courant.code {
        return;
    }
    let (Ok(r), Ok((t_ent, mut t))) = (racine.get_single(), tableau.get_single_mut()) else { return };
    *fait = courant.code.clone();
    let c = ConfigCabine::pour(&courant.code);
    let d = Vec3::from_array(c.decalage);
    if let Ok(mut p) = PLACE.lock() {
        *p = (d, c.echelle, Vec3::from_array(c.oeil));
    }
    *t = Transform::from_translation(d).with_scale(Vec3::splat(c.echelle));
    for (e, _) in &parties {
        commands.entity(e).despawn_recursive();
    }
    for (partie, fichier, parent) in [(PartieCabine::Habitacle, &c.habitacle, r), (PartieCabine::Tableau, &c.tableau, t_ent), (PartieCabine::Meubles, &c.meubles, t_ent)] {
        if fichier.is_empty() {
            continue;
        }
        let e = commands.spawn((SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(fichier.clone()))), Transform::default(), partie)).id();
        commands.entity(parent).add_child(e);
    }
    info!("cabine de {} : tableau à {:?} × {}", courant.code, c.decalage, c.echelle);
}

/// Formes simples de l'extérieur vues du cockpit (capot, montants, ailes,
/// haubans) : masquées quand le vrai modèle extérieur est montré.
#[derive(Component)]
pub(crate) struct PieceExterieure;
/// Écran des instruments sur le tableau : centre et largeur (m). Largeur
/// choisie pour des cadrans de taille réelle (3 1/8", ~8 cm de lunette).
const SCREEN_POS: Vec3 = Vec3::new(-0.299, 0.57, -1.222);
const SCREEN_W: f32 = 0.58;
/// Saillie des lunettes des grands cadrans devant la face (m).
const LUNETTE_PROF: f32 = 0.014;
/// Fenêtre du compas magnétique sur l'auvent (`cockpit_c172.py`) : centre, taille (m).
const COMPAS_POS: Vec3 = Vec3::new(0.0, 0.86, -1.2055);
const COMPAS_W: f32 = 0.05;
/// Champ de vision vertical en cockpit (degrés) — plus large qu'en extérieur.
const FOV_COCKPIT_DEG: f32 = 70.0;
/// Champ de vision vertical en vue extérieure (défaut de Bevy).
const FOV_EXTERIOR_DEG: f32 = 45.0;
/// Regard par défaut légèrement vers le bas (tableau + horizon visibles).
const PITCH_DEFAULT: f32 = -0.12;

#[derive(Component)]
pub(crate) struct CockpitRoot;

/// Manche (volant) : `base` = position au neutre.
#[derive(Component)]
pub(crate) struct Yoke {
    base: Vec3,
}

/// Matériau de l'écran des instruments (assombri quand le bus est coupé).
#[derive(Component)]
pub(crate) struct PanelScreen;

/// Altitude (m au-dessus de l'avion) de la vue satellite, réglée à la molette.
#[derive(Resource)]
pub(crate) struct VueSatellite {
    pub(crate) hauteur: f32,
}

impl Default for VueSatellite {
    fn default() -> Self {
        // `ACADEMIE_SAT_HAUTEUR=m` (outil de capture).
        let h = std::env::var("ACADEMIE_SAT_HAUTEUR").ok().and_then(|v| v.parse().ok()).unwrap_or(700.0);
        Self { hauteur: h }
    }
}

/// Molette : rapproche / éloigne la vue satellite (150 m à 8 km).
pub(crate) fn zoom_satellite(
    input: Res<FlightInput>,
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    mut vue: ResMut<VueSatellite>,
) {
    if input.satellite_view && scroll.delta.y != 0.0 {
        vue.hauteur = (vue.hauteur * (1.0 - 0.12 * scroll.delta.y.signum())).clamp(150.0, 8000.0);
    }
}

/// Regard libre du pilote (clic droit maintenu + souris) et zoom.
#[derive(Resource, Clone, Copy)]
pub(crate) struct HeadLook {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    /// Zoom actuel (0 = vue normale, 1 = penché sur le tableau), lissé.
    pub(crate) zoom: f32,
    /// Zoom visé (molette, touche O).
    pub(crate) zoom_cible: f32,
}

impl Default for HeadLook {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: PITCH_DEFAULT, zoom: 0.0, zoom_cible: 0.0 }
    }
}

/// Zoom maximal : le champ passe de 70° à 35° (instruments lisibles).
const ZOOM_FOV_REDUCTION: f32 = 0.5;
/// Le pilote se penche d'autant vers le tableau à plein zoom (m).
const ZOOM_PENCHE_M: f32 = 0.12;

/// Regard (lacet, tangage) vers le centre des instruments de vol.
fn regard_tableau() -> (f32, f32) {
    // Un peu au-dessus du centre de la texture : la rangée haute du six-pack.
    let d = SCREEN_POS + Vec3::Y * 0.06 - EYE;
    ((-d.x).atan2(-d.z), d.y.atan2(d.x.hypot(d.z)))
}

/// Champ vertical (°) de la vue cockpit selon le zoom.
fn fov_cockpit(zoom: f32) -> f32 {
    FOV_COCKPIT_DEG * (1.0 - ZOOM_FOV_REDUCTION * zoom.clamp(0.0, 1.0))
}

/// Manette des gaz (bouton noir) : avance avec les gaz.
#[derive(Component)]
pub(crate) struct ManetteGaz {
    base: Vec3,
}

/// Levier de volets : descend avec le braquage.
#[derive(Component)]
pub(crate) struct LevierVolets {
    base: Vec3,
}

pub(crate) fn setup_cockpit(
    assets: Res<AssetServer>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    panel: Res<PanelImage>,
    gps: Res<crate::gps::GpsImage>,
    mut images: ResMut<Assets<Image>>,
) {
    // Textures PBR (grain, cuir, moquette…) : voir `materiaux.rs`.
    let tex = crate::materiaux::creer_textures(&mut images);
    let mat = |m: &mut Assets<StandardMaterial>, c: Color, rough: f32| {
        m.add(StandardMaterial { base_color: c, perceptual_roughness: rough, ..default() })
    };
    let plastic = mat(&mut materials, Color::srgb(0.17, 0.17, 0.19), 0.85);
    let dark = mat(&mut materials, Color::srgb(0.06, 0.06, 0.07), 0.9);
    let paint = mat(&mut materials, Color::srgb(0.92, 0.92, 0.90), 0.45);
    let headliner = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.60, 0.56),
        perceptual_roughness: 0.95,
        normal_map_texture: Some(tex.n_tissu.clone()),
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(5.0, 5.4)),
        ..default()
    });
    let moquette = materials.add(StandardMaterial {
        base_color: Color::srgb(0.07, 0.07, 0.08),
        perceptual_roughness: 1.0,
        normal_map_texture: Some(tex.n_moquette.clone()),
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(4.8, 6.4)),
        ..default()
    });
    // Cube avec tangentes (exigées par les cartes de normales).
    let cube_t = meshes.add(Mesh::from(Cuboid::new(1.0, 1.0, 1.0)).with_generated_tangents().expect("tangentes du cube"));
    let metal = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.22, 0.24),
        metallic: 0.6,
        perceptual_roughness: 0.5,
        ..default()
    });
    // Écran des instruments : non éclairé (rétro-éclairé), toujours lisible.
    let screen = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(panel.0.clone()),
        unlit: true,
        // Fond transparent : la tôle 3D se voit entre les cadrans.
        alpha_mode: AlphaMode::Premultiplied,
        ..default()
    });
    let screen_compas = screen.clone();

    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let modele_cockpit = crate::fleet::asset_root().join("aircraft/C172/cockpit.glb").is_file();
    let modele_manche = crate::fleet::asset_root().join("aircraft/C172/manche.glb").is_file();
    // Habitacle modélisé (plancher, parois, sièges, palonniers, plafond) :
    // remplace les boîtes de secours ci-dessous.
    let modele_cabine = crate::fleet::asset_root().join("aircraft/C172/cabine.glb").is_file();
    let modele_habitacle = crate::fleet::asset_root().join(HABITACLE).is_file();
    let boxed = |c: Vec3, s: Vec3| Transform::from_translation(c).with_scale(s);
    commands.insert_resource(tex);

    commands
        .spawn((CockpitRoot, Transform::default(), Visibility::Hidden, Name::new("Cockpit")))
        .with_children(|racine| {
            // Habitacle, planche et meubles : posés par `adapter_cabine`
            // selon l'avion (PI 01 par défaut).
            let _ = modele_habitacle;
            racine
                .spawn((Transform::from_translation(DECALAGE).with_scale(Vec3::splat(ECHELLE)), Visibility::default(), Name::new("Tableau"), NoeudTableau))
                .with_children(|p| {
            let part = |p: &mut ChildBuilder, m: &Handle<StandardMaterial>, t: Transform| {
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(m.clone()), t));
            };
            // Tableau de bord C172 modélisé (tools/blender/cockpit_c172.py) ;
            // à défaut, formes simples.
            if !modele_cockpit {
                part(p, &plastic, boxed(Vec3::new(0.0, 0.50, -1.27), Vec3::new(1.18, 0.42, 0.06)));
                part(p, &dark, boxed(Vec3::new(0.0, 0.735, -1.36), Vec3::new(1.22, 0.05, 0.26)));
                part(p, &plastic, boxed(Vec3::new(0.05, 0.18, -1.15), Vec3::new(0.22, 0.10, 0.18)));
            }
            if !modele_cabine {
                // Plancher.
                p.spawn((Mesh3d(cube_t.clone()), MeshMaterial3d(moquette.clone()), boxed(Vec3::new(0.0, 0.05, -0.6), Vec3::new(1.2, 0.04, 1.6))));
            }
            // Manette des gaz (tige chromée + gros bouton noir) et levier de volets.
            let base_gaz = Vec3::new(0.014, 0.335, -1.30);
            p.spawn((Transform::from_translation(base_gaz), Visibility::default(), ManetteGaz { base: base_gaz }))
                .with_children(|g| {
                    g.spawn((Mesh3d(meshes.add(Cylinder::new(0.005, 0.16))), MeshMaterial3d(metal.clone()),
                        Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
                    g.spawn((Mesh3d(meshes.add(Cylinder::new(0.028, 0.03))), MeshMaterial3d(metal.clone()),
                        Transform::from_xyz(0.0, 0.0, 0.08).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
                });
            let base_volets = Vec3::new(0.265, 0.36, -1.225);
            p.spawn((Transform::from_translation(base_volets), Visibility::default(), LevierVolets { base: base_volets }))
                .with_children(|v| {
                    v.spawn((Mesh3d(cube.clone()), MeshMaterial3d(paint.clone()), boxed(Vec3::new(0.0, 0.0, 0.02), Vec3::new(0.05, 0.03, 0.04))));
                });
            // Capot moteur blanc, incliné vers l'avant (visible au-dessus de l'auvent).
            p.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_xyz(0.0, 0.56, -2.05)
                    .with_rotation(Quat::from_rotation_x(0.19))
                    .with_scale(Vec3::new(1.0, 0.06, 1.25)),
                PieceExterieure,
            ));
            // Montants de pare-brise (penchés vers l'arrière) + traverse haute.
            let lean = (0.40_f32).atan2(0.62);
            for x in [-0.56_f32, 0.56] {
                p.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(plastic.clone()),
                    Transform::from_xyz(x, 1.04, -1.15)
                        .with_rotation(Quat::from_rotation_x(lean))
                        .with_scale(Vec3::new(0.06, 0.74, 0.06)),
                    PieceExterieure,
                ));
                if !modele_cabine {
                    // Montant de porte entre la vitre avant et la vitre arrière.
                    part(p, &plastic, boxed(Vec3::new(x * 1.1, 0.85, -0.15), Vec3::new(0.05, 1.05, 0.06)));
                    // Bas de porte (contre-porte) jusqu'au rebord de vitre.
                    part(p, &plastic, boxed(Vec3::new(x * 1.1, 0.50, -0.45), Vec3::new(0.04, 0.42, 1.7)));
                }
            }
            p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(plastic.clone()), boxed(Vec3::new(0.0, 1.35, -0.95), Vec3::new(1.2, 0.08, 0.08)), PieceExterieure));
            // Plafond (aile haute) et ailes vues par les vitres latérales.
            if !modele_cabine {
                p.spawn((Mesh3d(cube_t.clone()), MeshMaterial3d(headliner.clone()), boxed(Vec3::new(0.0, 1.40, -0.30), Vec3::new(1.24, 0.04, 1.35))));
            }
            for s in [-1.0_f32, 1.0] {
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(paint.clone()), boxed(Vec3::new(s * 3.1, 1.46, -0.25), Vec3::new(4.9, 0.12, 1.5)), PieceExterieure));
                // Hauban : du bas du fuselage à l'aile.
                let (a, b) = (Vec3::new(s * 0.68, 0.05, -0.30), Vec3::new(s * 2.6, 1.42, -0.30));
                let len = a.distance(b);
                let ang = (b.y - a.y).atan2((b.x - a.x).abs());
                p.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(paint.clone()),
                    Transform::from_translation((a + b) / 2.0)
                        .with_rotation(Quat::from_rotation_z(s * ang))
                        .with_scale(Vec3::new(len, 0.06, 0.12)),
                    PieceExterieure,
                ));
            }
            // Écran des instruments, devant le pilote (proportions du bandeau).
            let w = SCREEN_W;
            p.spawn((
                Mesh3d(meshes.add(maillage_tableau(w))),
                MeshMaterial3d(screen),
                Transform::from_translation(SCREEN_POS),
                PanelScreen,
                NotShadowCaster,
            ));
            // Cadrans en relief : lunette noire qui dépasse du tableau, ombre
            // au bord de la face et vitre qui reflète le ciel et la cabine.
            let px = SCREEN_W / PANEL_W;
            let lunette = materials.add(StandardMaterial {
                base_color: Color::srgb(0.035, 0.035, 0.04),
                perceptual_roughness: 0.45,
                reflectance: 0.35,
                ..default()
            });
            let ombre = materials.add(StandardMaterial {
                base_color: Color::srgba(0.0, 0.0, 0.0, 0.45),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
            let vitre = materials.add(StandardMaterial {
                base_color: Color::srgba(0.85, 0.9, 1.0, 0.035),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.04,
                reflectance: 0.7,
                ..default()
            });
            for (c, r) in cadrans() {
                let centre = SCREEN_POS + Vec3::new(c.x * px, c.y * px, 0.0);
                let (r_int, r_ext) = (r * px, (r + 6.0) * px);
                let prof = LUNETTE_PROF * r / 68.0;
                p.spawn((
                    Mesh3d(meshes.add(Extrusion::new(Annulus::new(r_int, r_ext), prof).mesh().resolution(48))),
                    MeshMaterial3d(lunette.clone()),
                    Transform::from_translation(centre + Vec3::Z * prof / 2.0),
                    PickingBehavior::IGNORE,
                ));
                // Ombre portée par la lunette sur le bord de la face.
                p.spawn((
                    Mesh3d(meshes.add(Annulus::new(r_int - 5.0 * px, r_int).mesh().resolution(48))),
                    MeshMaterial3d(ombre.clone()),
                    Transform::from_translation(centre + Vec3::Z * 0.0008),
                    NotShadowCaster,
                    PickingBehavior::IGNORE,
                ));
                p.spawn((
                    Mesh3d(meshes.add(Circle::new(r_int).mesh().resolution(48))),
                    MeshMaterial3d(vitre.clone()),
                    Transform::from_translation(centre + Vec3::Z * prof * 0.7),
                    NotShadowCaster,
                    PickingBehavior::IGNORE,
                ));
            }
            // Boutons de réglage et vis de fixation des instruments.
            let plastique_bouton = materials.add(StandardMaterial {
                base_color: Color::srgb(0.04, 0.04, 0.045),
                perceptual_roughness: 0.55,
                ..default()
            });
            let bouton_orange = materials.add(StandardMaterial {
                base_color: Color::srgb(0.85, 0.42, 0.06),
                perceptual_roughness: 0.5,
                ..default()
            });
            let acier_vis = materials.add(StandardMaterial {
                base_color: Color::srgb(0.30, 0.30, 0.31),
                metallic: 0.8,
                perceptual_roughness: 0.4,
                ..default()
            });
            let vers_pilote = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            let m_bouton = meshes.add(Cylinder::new(0.0068, 0.015));
            let m_jupe = meshes.add(Cylinder::new(0.0082, 0.004));
            let m_vis = meshes.add(Cylinder::new(0.0019, 0.002));
            let liste_boutons = boutons();
            for (c, orange) in &liste_boutons {
                let centre = SCREEN_POS + Vec3::new(c.x * px, c.y * px, 0.0);
                let mat_b = if *orange { bouton_orange.clone() } else { plastique_bouton.clone() };
                p.spawn((Mesh3d(m_jupe.clone()), MeshMaterial3d(plastique_bouton.clone()), Transform::from_translation(centre + Vec3::Z * 0.002).with_rotation(vers_pilote), PickingBehavior::IGNORE));
                p.spawn((Mesh3d(m_bouton.clone()), MeshMaterial3d(mat_b), Transform::from_translation(centre + Vec3::Z * 0.010).with_rotation(vers_pilote), PickingBehavior::IGNORE));
            }
            for (c, r) in cadrans() {
                let d = (r + 15.0) / std::f32::consts::SQRT_2;
                for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let v = c + Vec2::new(sx * d, sy * d);
                    // Pas de vis sous un bouton.
                    if liste_boutons.iter().any(|(b, _)| b.distance(v) < 16.0) {
                        continue;
                    }
                    let centre = SCREEN_POS + Vec3::new(v.x * px, v.y * px, 0.0015);
                    p.spawn((Mesh3d(m_vis.clone()), MeshMaterial3d(acier_vis.clone()), Transform::from_translation(centre).with_rotation(vers_pilote), NotShadowCaster, PickingBehavior::IGNORE));
                }
            }
            // Compas magnétique : la bande dessinée avec les instruments, vue
            // dans la fenêtre du boîtier posé sur l'auvent.
            p.spawn((
                Mesh3d(meshes.add(maillage_bande(COMPAS_CENTRE, COMPAS_TAILLE, COMPAS_W))),
                MeshMaterial3d(screen_compas.clone()),
                Transform::from_translation(COMPAS_POS),
                NotShadowCaster,
            ));
            // Afficheurs des radios (fréquences, transpondeur…) sur leurs appareils.
            for a in &AFFICHEURS {
                p.spawn((
                    Mesh3d(meshes.add(maillage_bande(a.centre, a.taille, a.largeur))),
                    MeshMaterial3d(screen_compas.clone()),
                    Transform::from_translation(a.pos),
                    NotShadowCaster,
                ));
            }
            // GPS « DIAM'S NAV » côté instructeur (devant le siège droit).
            crate::gps::poser_ecran(p, &mut meshes, &mut materials, &gps);
            // Deux manches : colonne + volant (pivotent avec les ailerons,
            // avancent/reculent avec la profondeur).
            for x in [EYE.x, -EYE.x] {
                let base = Vec3::new(x, 0.459, -1.09); // colonne sortant de son passage dans le tableau
                let mut y = p.spawn((Transform::from_translation(base), Visibility::default(), Yoke { base }));
                if modele_manche {
                    y.with_children(|y| {
                        y.spawn((SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("aircraft/C172/manche.glb"))), Transform::default()));
                    });
                } else {
                    y.with_children(|y| {
                        y.spawn((Mesh3d(cube.clone()), MeshMaterial3d(metal.clone()), boxed(Vec3::new(0.0, 0.0, -0.13), Vec3::new(0.035, 0.035, 0.26))));
                        y.spawn((Mesh3d(cube.clone()), MeshMaterial3d(dark.clone()), boxed(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.30, 0.035, 0.035))));
                    });
                }
            }
                });
        });
}

/// Suit la pose de l'avion, bascule habitacle / modèle extérieur, anime les
/// manches et les leviers.
pub(crate) fn update_cockpit(
    input: Res<FlightInput>,
    aircraft: Query<&Transform, (With<AircraftRoot>, Without<CockpitRoot>)>,
    mut vis: ParamSet<(
        Query<&mut Visibility, With<AircraftRoot>>,
        Query<&mut Visibility, With<CockpitRoot>>,
        Query<&mut Visibility, With<PieceExterieure>>,
    )>,
    modele: Query<(), With<crate::aircraft_view::GltfAvion>>,
    mut root: Query<&mut Transform, (With<CockpitRoot>, Without<AircraftRoot>, Without<Yoke>)>,
    mut yokes: Query<(&Yoke, &mut Transform), (Without<CockpitRoot>, Without<AircraftRoot>)>,
    mut leviers: Query<(Option<&ManetteGaz>, Option<&LevierVolets>, &mut Transform), (Without<Yoke>, Without<CockpitRoot>, Without<AircraftRoot>, Or<(With<ManetteGaz>, With<LevierVolets>)>)>,
) {
    let cockpit = input.cockpit_view;
    if let Ok(src) = aircraft.get_single() {
        for mut t in &mut root {
            *t = *src;
        }
    }
    // Avec le vrai modèle extérieur, on le voit aussi depuis le cockpit (capot,
    // ailes, haubans par les vitres ; sa peau et ses vitres ne sont pas
    // dessinées vues de l'intérieur) : les formes simples sont alors masquées.
    let avec_modele = !modele.is_empty();
    let ext_en_cockpit = if avec_modele { Visibility::Inherited } else { Visibility::Hidden };
    let (ext, int) = if cockpit { (ext_en_cockpit, Visibility::Inherited) } else { (Visibility::Inherited, Visibility::Hidden) };
    let simples = if avec_modele { Visibility::Hidden } else { Visibility::Inherited };
    for mut v in &mut vis.p2() {
        v.set_if_neq(simples);
    }
    for mut v in &mut vis.p0() {
        v.set_if_neq(ext);
    }
    for mut v in &mut vis.p1() {
        v.set_if_neq(int);
    }
    if !cockpit {
        return;
    }
    for (y, mut t) in &mut yokes {
        // Cabrer (> 0) = manche tiré vers le pilote (+Z).
        t.translation = y.base + Vec3::Z * (input.elevator * 0.07);
        // Ailerons à droite (> 0) = volant tourné dans le sens horaire vu du pilote.
        t.rotation = Quat::from_rotation_z(-input.aileron * 0.7);
    }
    for (gaz, volets, mut t) in &mut leviers {
        if let Some(g) = gaz {
            // Plein gaz = bouton enfoncé vers le tableau (7 cm de course).
            t.translation = g.base + Vec3::Z * (0.07 * (1.0 - input.throttle));
        }
        if let Some(v) = volets {
            t.translation = v.base - Vec3::Y * (0.09 * input.flaps);
        }
    }
}

/// Écran du tableau : la texture des instruments SANS sa bande du haut (compas).
fn maillage_tableau(w: f32) -> Mesh {
    use bevy::render::mesh::VertexAttributeValues;
    let mut m = Mesh::from(Rectangle::new(w, w * PANEL_H / PANEL_W));
    let v0 = BANDE_H / TEXTURE_H;
    if let Some(VertexAttributeValues::Float32x2(uv)) = m.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for t in uv.iter_mut() {
            t[1] = v0 + t[1] * (1.0 - v0);
        }
    }
    m
}

/// Rectangle de `largeur` m montrant la zone (`centre`, `taille`, px) de la
/// bande du haut de la texture des instruments (compas, afficheurs radio).
fn maillage_bande(centre: Vec2, taille: Vec2, largeur: f32) -> Mesh {
    use bevy::render::mesh::VertexAttributeValues;
    let h = largeur * taille.y / taille.x;
    let mut m = Mesh::from(Rectangle::new(largeur, h));
    let u0 = (centre.x - taille.x / 2.0) / PANEL_W + 0.5;
    let u1 = (centre.x + taille.x / 2.0) / PANEL_W + 0.5;
    // y relatif au centre du tableau ; le haut de la texture est à PANEL_H/2 + BANDE_H.
    let v = |y: f32| (PANEL_H / 2.0 + BANDE_H - y) / TEXTURE_H;
    let (v0, v1) = (v(centre.y + taille.y / 2.0), v(centre.y - taille.y / 2.0));
    if let Some(VertexAttributeValues::Float32x2(uv)) = m.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for t in uv.iter_mut() {
            *t = [u0 + t[0] * (u1 - u0), v0 + t[1] * (v1 - v0)];
        }
    }
    m
}

/// Regard libre en cockpit : clic droit maintenu + souris ; clic molette =
/// regard droit devant. Remis à zéro à chaque changement de vue.
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_head_look(
    time: Res<Time>,
    input: Res<FlightInput>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    mut commandes: EventReader<crate::input::SimCommand>,
    mut look: ResMut<HeadLook>,
    mut last_view: Local<bool>,
) {
    let zoom_demande = commandes.read().any(|c| *c == crate::input::SimCommand::PanelZoom);
    if input.cockpit_view != *last_view {
        *last_view = input.cockpit_view;
        *look = HeadLook::default();
        // Outil de dev : `ACADEMIE_REGARD=lacet,tangage` (radians) pour les captures.
        if let Ok(v) = std::env::var("ACADEMIE_REGARD") {
            let x: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if let [yaw, pitch] = x[..] {
                *look = HeadLook { yaw, pitch, ..HeadLook::default() };
            }
        }
        // `ACADEMIE_ZOOM=0..1` : zoom de départ (captures).
        if let Some(z) = std::env::var("ACADEMIE_ZOOM").ok().and_then(|v| v.parse::<f32>().ok()) {
            look.zoom = z;
            look.zoom_cible = z;
        }
    }
    if !input.cockpit_view {
        return;
    }
    if buttons.just_pressed(MouseButton::Middle) {
        *look = HeadLook::default();
    }
    // O : se pencher vers le tableau (regard sur les instruments, zoom),
    // ou revenir à la vue normale.
    if zoom_demande {
        if look.zoom_cible > 0.5 {
            *look = HeadLook { zoom: look.zoom, ..HeadLook::default() };
        } else {
            let (yaw, pitch) = regard_tableau();
            *look = HeadLook { yaw, pitch, zoom: look.zoom, zoom_cible: 1.0 };
        }
    }
    // Molette : zoom progressif (vers l'avant = rapprocher).
    if scroll.delta.y != 0.0 && !input.satellite_view {
        look.zoom_cible = (look.zoom_cible + 0.2 * scroll.delta.y.signum()).clamp(0.0, 1.0);
    }
    let dt = time.delta_secs().min(0.1);
    look.zoom += (look.zoom_cible - look.zoom) * (dt * 8.0).min(1.0);
    if buttons.pressed(MouseButton::Right) {
        // Sensibilité proportionnelle au champ : regard précis quand on zoome.
        let k = 0.004 * fov_cockpit(look.zoom) / FOV_COCKPIT_DEG;
        look.yaw = (look.yaw - motion.delta.x * k).clamp(-2.6, 2.6);
        look.pitch = (look.pitch - motion.delta.y * k).clamp(-1.1, 1.1);
    }
}

/// Outil de dev : `ACADEMIE_ORBITE=cap,site,distance` (°, °, m) place la vue
/// extérieure autour de l'avion (captures du modèle).
fn orbite_dev() -> Option<[f32; 3]> {
    static O: std::sync::OnceLock<Option<[f32; 3]>> = std::sync::OnceLock::new();
    *O.get_or_init(|| {
        let v: Vec<f32> = std::env::var("ACADEMIE_ORBITE").ok()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        <[f32; 3]>::try_from(v).ok()
    })
}

/// Caméra : vue cockpit (yeux du pilote) ou poursuite extérieure.
pub(crate) fn place_camera(
    input: &FlightInput,
    look: &HeadLook,
    sat: f32,
    pos: Vec3,
    rot: Quat,
    t: &mut Transform,
    proj: Option<Mut<Projection>>,
) {
    let fov = if input.cockpit_view { fov_cockpit(look.zoom) } else { FOV_EXTERIOR_DEG }.to_radians();
    if let Some(mut proj) = proj {
        if let Projection::Perspective(p) = proj.as_mut() {
            if (p.fov - fov).abs() > 1e-4 {
                p.fov = fov;
            }
        }
    }
    if input.satellite_view {
        // Verticale de l'avion, Nord (−Z dans Bevy) en haut de l'écran.
        t.translation = pos + Vec3::Y * sat;
        t.look_to(Vec3::NEG_Y, Vec3::NEG_Z);
    } else if input.cockpit_view {
        // Le pilote se penche vers l'avant (dans l'axe du regard) en zoomant.
        let regard = Quat::from_rotation_y(look.yaw) * Quat::from_rotation_x(look.pitch);
        let penche = regard * Vec3::NEG_Z * ZOOM_PENCHE_M * look.zoom.clamp(0.0, 1.0);
        t.translation = pos + rot * (oeil() + penche);
        t.rotation = rot * regard;
    } else {
        let fwd = rot * Vec3::NEG_Z;
        let up = rot * Vec3::Y;
        if let Some([cap, site, dist]) = orbite_dev() {
            // Outil de capture : caméra autour de l'avion (cap 0 = derrière).
            let d = rot * (Quat::from_rotation_y(cap.to_radians()) * Quat::from_rotation_x(-site.to_radians()) * Vec3::Z);
            t.translation = pos + d * dist;
            t.look_at(pos, up);
            return;
        }
        // Poursuite rapprochée : l'avion occupe une bonne part de l'écran.
        t.translation = pos - fwd * 16.0 + up * 4.5;
        t.look_at(pos + fwd * 5.0, up);
    }
}

/// Les vitres (et les disques de l'hélice) ne portent pas d'ombre : le
/// soleil entre dans la cabine par les fenêtres.
pub(crate) fn vitres_sans_ombre(mut commands: Commands, q: Query<(Entity, &bevy::gltf::GltfMaterialName), Added<bevy::gltf::GltfMaterialName>>) {
    for (e, nom) in &q {
        if matches!(nom.0.as_str(), "vitre" | "lentille" | "flou_lent" | "flou_rapide" | "flou_bout") {
            // `try_insert` : le modèle a pu être remplacé entre-temps (changement d'avion).
            commands.entity(e).try_insert(NotShadowCaster);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regard_tableau_vers_le_bas_et_devant() {
        let (yaw, pitch) = regard_tableau();
        assert!(yaw.abs() < 0.1, "{yaw}");
        assert!(pitch < -0.25 && pitch > -0.6, "{pitch}");
        assert!(fov_cockpit(1.0) < 40.0 && fov_cockpit(0.0) == FOV_COCKPIT_DEG);
    }

    #[test]
    fn camera_cockpit_aux_yeux_du_pilote() {
        let input = FlightInput { cockpit_view: true, ..FlightInput::default() };
        let rot = Quat::from_rotation_y(0.7);
        let pos = Vec3::new(10.0, 320.0, -40.0);
        let mut t = Transform::default();
        place_camera(&input, &HeadLook { yaw: 0.0, pitch: 0.0, ..HeadLook::default() }, 700.0, pos, rot, &mut t, None);
        assert!(t.translation.distance(pos + rot * oeil()) < 1e-4);
        // L'œil est dans la cabine du modèle extérieur : à ~1,6 m du sol
        // (roues à 1,5 m sous le centre de gravité), sous le toit (0,40 m).
        let o = oeil();
        assert!(o.y > 0.0 && o.y < 0.25 && o.z.abs() < 0.2, "{o:?}");
        // Regard droit devant = axe avant de l'avion.
        let fwd = t.rotation * Vec3::NEG_Z;
        assert!(fwd.distance(rot * Vec3::NEG_Z) < 1e-4);
        // Regard à gauche (yaw > 0) : la caméra tourne vers −X avion.
        place_camera(&input, &HeadLook { yaw: 1.0, pitch: 0.0, ..HeadLook::default() }, 700.0, pos, Quat::IDENTITY, &mut t, None);
        assert!((t.rotation * Vec3::NEG_Z).x < -0.5);
        // Vue satellite : à la verticale, regard vers le bas, Nord en haut.
        let sat = FlightInput { satellite_view: true, ..FlightInput::default() };
        place_camera(&sat, &HeadLook::default(), 700.0, pos, rot, &mut t, None);
        assert!((t.translation - (pos + Vec3::Y * 700.0)).length() < 1e-3);
        assert!((t.rotation * Vec3::NEG_Z - Vec3::NEG_Y).length() < 1e-4);
        assert!((t.rotation * Vec3::Y - Vec3::NEG_Z).length() < 1e-4);
    }

    #[test]
    fn cabine_du_pi02_lue_et_pi01_par_defaut() {
        let c = ConfigCabine::pour("PI02");
        assert!(c.habitacle.ends_with("PI02/habitacle.glb"), "{c:?}");
        assert!(c.meubles.is_empty() && c.echelle > 0.5);
        // Œil du PI 02 dans sa cabine : devant le centre de gravité, plus haut que l'auvent.
        let oeil = Vec3::from_array(c.decalage) + Vec3::from_array(c.oeil) * c.echelle;
        assert!(oeil.y > 1.0 && oeil.z < -0.9, "{oeil:?}");
        // Un avion sans cabine.toml garde celle du PI 01.
        let d = ConfigCabine::pour("C172");
        assert_eq!(d.decalage, DECALAGE.to_array());
        assert_eq!(d.oeil, EYE.to_array());
    }

    #[test]
    fn ecran_devant_le_pilote_et_sous_l_horizon() {
        // L'écran des instruments est devant les yeux, sous la ligne d'horizon,
        // et pas plus de 35° en dessous (visible avec le champ de 70°).
        // Un peu au-dessus du centre de la texture : la rangée haute du six-pack.
    let d = SCREEN_POS + Vec3::Y * 0.06 - EYE;
        // L'écran tient dans le tableau (1,18 m de large).
        assert!(SCREEN_POS.x - SCREEN_W / 2.0 >= -0.59 && SCREEN_POS.x + SCREEN_W / 2.0 <= 0.59);
        let below = (-d.y).atan2(-d.z).to_degrees();
        assert!(d.z < 0.0 && below > 5.0 && below < FOV_COCKPIT_DEG / 2.0, "{below}");
    }
}
