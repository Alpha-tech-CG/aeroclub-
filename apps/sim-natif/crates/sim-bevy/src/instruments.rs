//! Instruments de cockpit d'un Cessna 172 « classique » et radionavigation.
//!
//! Disposition et tailles réelles (cadrans de 3 1/8", ~8 cm) : six-pack au
//! centre, deux indicateurs VOR/ILS à droite (NAV 1 calé sur l'ILS 05, NAV 2
//! sur le VOR de l'aérodrome), compte-tours et bloc moteur (carburant G/D,
//! température et pression d'huile), montre, dépression et ampèremètre à
//! gauche, bande du compas magnétique (affichée sur le compas de l'auvent).
//!
//! Comme dans l'avion : les instruments anémo-barométriques (badin, altimètre,
//! vario), le compas, le compte-tours et les instruments à dépression marchent
//! SANS électricité ; bille-aiguille, jauges carburant et radios s'éteignent
//! quand le bus est coupé.
//!
//! Les cadrans sont dessinés en 2D par une caméra dédiée qui rend dans une
//! TEXTURE (`PanelImage`) : la même image sert au tableau de bord 3D de la vue
//! cockpit (`cockpit.rs`) et au bandeau affiché en bas de l'écran en vue
//! extérieure.


use bevy::prelude::*;
use bevy::render::camera::{ClearColorConfig, RenderTarget, ScalingMode};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;

use crate::aerodrome::{approach05, heading_delta, GS_DEG, rwy_hdg_deg};
use crate::flight::*;
use crate::pages;

/// Taille du bandeau d'instruments (px logiques) = zone rendue dans la texture.
pub(crate) const PANEL_W: f32 = 930.0;
/// Gris de la tôle du tableau (le même que le tableau 3D du cockpit).
const TOLE: Color = Color::srgb(0.36, 0.38, 0.39);
pub(crate) const PANEL_H: f32 = 532.0;
/// Bande supplémentaire en haut de la texture (compas magnétique) : hors du
/// tableau 3D, qui n'affiche que les `PANEL_H` du bas.
pub(crate) const BANDE_H: f32 = 110.0;
/// Hauteur totale de la texture (px logiques).
pub(crate) const TEXTURE_H: f32 = PANEL_H + BANDE_H;
/// Taille du bandeau en vue extérieure, relative à la texture.
const OVERLAY_SCALE: f32 = 0.6;

/// Taille (px d'interface) du bandeau d'instruments en bas à droite (vue extérieure).
pub(crate) fn taille_bandeau() -> Vec2 {
    Vec2::new(PANEL_W * OVERLAY_SCALE, TEXTURE_H * OVERLAY_SCALE)
}
/// Suréchantillonnage de la texture (netteté sur le tableau 3D).
const PANEL_SCALE: f32 = 2.0;

/// Texture où la caméra des instruments dessine les cadrans.
#[derive(Resource)]
pub(crate) struct PanelImage(pub(crate) Handle<Image>);

impl FromWorld for PanelImage {
    fn from_world(world: &mut World) -> Self {
        let size = Extent3d {
            width: (PANEL_W * PANEL_SCALE) as u32,
            height: (TEXTURE_H * PANEL_SCALE) as u32,
            depth_or_array_layers: 1,
        };
        let mut img = Image::new_fill(
            size,
            TextureDimension::D2,
            &[20, 20, 23, 255],
            TextureFormat::Bgra8UnormSrgb,
            RenderAssetUsages::default(),
        );
        img.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        Self(world.resource_mut::<Assets<Image>>().add(img))
    }
}

/// Tableau d'instruments en bas à droite de l'écran (vue extérieure seulement).
#[derive(Component)]
pub(crate) struct PanelOverlay;

/// Crée le bandeau (détruit en quittant le vol, comme le HUD).
pub(crate) fn spawn_panel_overlay(mut commands: Commands, panel: Res<PanelImage>) {
    commands.spawn((
        ImageNode::new(panel.0.clone()),
        BackgroundColor(TOLE),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(PANEL_W * OVERLAY_SCALE),
            height: Val::Px(TEXTURE_H * OVERLAY_SCALE),
            bottom: Val::Px(16.0),
            right: Val::Px(16.0),
            ..default()
        },
        Visibility::Hidden,
        PanelOverlay,
        StateScoped(pages::AppState::Flight),
    ));
}

/// Caméra des instruments active en vol (les instruments mécaniques marchent
/// sans électricité) ; le bandeau n'est montré qu'en vue extérieure (en
/// cockpit, les instruments sont sur le tableau 3D).
pub(crate) fn update_panel_power(
    in_flight: Res<pages::InFlight>,
    input: Res<FlightInput>,
    prevol: Res<crate::prevol::Prevol>,
    mut q: Query<&mut Camera, With<InstrumentCam>>,
    mut overlay: Query<&mut Visibility, With<PanelOverlay>>,
) {
    let on = in_flight.0;
    for mut cam in &mut q {
        if cam.is_active != on {
            cam.is_active = on;
        }
    }
    // Pas de bandeau d'instruments pendant la visite prévol (on est dehors).
    let show = if on && !input.cockpit_view && !prevol.actif { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut overlay {
        v.set_if_neq(show);
    }
}

// ---------------------------------------------------------------------------
// Instruments de cockpit (« six-pack ») — rendu 2D sur une caméra en
// surimpression. Isolés sur le render layer 1 ; le HUD texte reste sur la
// caméra 3D (marquée IsDefaultUiCamera). Chaque cadran = cercle + graduations
// + bezel, et une aiguille pivotante dont update_instruments règle l'angle.
// ---------------------------------------------------------------------------
pub(crate) const DIAL_R: f32 = 68.0;

/// Hauteur (px, depuis le centre écran) du bandeau d'instruments en bas.
pub(crate) const STRIP_Y: f32 = -284.0;

/// Repère l'aiguille (ou la carte) à animer, selon la grandeur affichée.
#[derive(Component, Clone, Copy)]
pub(crate) enum Needle {
    Airspeed,
    AltHundreds,
    AltThousands,
    AltTenThousands,
    Vsi,
    /// Rose du conservateur de cap.
    Heading,
    /// Maquette du bille-aiguille (taux de virage).
    Turn,
    /// Bille de dérapage.
    Ball,
    /// Compte-tours.
    Tach,
    /// Jauge carburant, réservoir gauche (0) ou droit (1).
    Fuel(usize),
    /// Indicateur VOR/ILS n° 0 (NAV 1) ou 1 (NAV 2) : rose OBS, aiguille de
    /// cap (CDI), aiguille de glide (NAV 1 seulement).
    ObsCard(usize),
    Cdi(usize),
    Glide,
    /// ADF : rose (réglée au cap) et aiguille vers la balise.
    AdfCard,
    Adf,
    Egt,
    FuelFlow,
    Suction,
    Ammeter,
    OilTemp,
    OilPress,
    /// Graduation (k) de la bande du compas magnétique.
    CompasTick(i32),
}

/// Textes animés : fenêtre de calage (hPa), drapeaux TO/FR et NAV, chiffres
/// de la bande du compas.
#[derive(Component, Clone, Copy)]
pub(crate) enum Affiche {
    Kollsman,
    VersDe(usize),
    DrapeauNav(usize),
    CompasChiffre(i32),
    /// Chronomètre numérique (heure du jeu).
    Chrono,
    /// Afficheur de la radio n° i (`AFFICHEURS`).
    Radio(usize),
}

/// Réglages et états des instruments qui ne sont pas dans le modèle de vol :
/// sélecteurs OBS, repère de cap, compas amorti, température et pression
/// d'huile (inertie thermique).
#[derive(Resource)]
pub(crate) struct Avionique {
    /// Route sélectionnée (°) sur NAV 1 et NAV 2.
    pub(crate) obs: [f32; 2],
    /// Repère de cap (°) du conservateur.
    pub(crate) cap_bug: f32,
    /// Rose de l'ADF (°), tournée par le bouton HDG.
    pub(crate) adf_carte: f32,
    /// Cap lu sur le compas (°), amorti.
    pub(crate) compas: f32,
    /// Huile : température (°F) et pression (psi), unités du C172.
    pub(crate) huile_t: f32,
    pub(crate) huile_p: f32,
    /// Premier calcul fait (huile déjà chaude si l'on démarre en vol).
    pub(crate) init: bool,
    /// Variomètre : vitesse verticale INDIQUÉE (ft/min), en retard sur la vraie.
    pub(crate) vsi: f32,
    /// Conservateur de cap : cap affiché (°), qui dérive et se recale à la main.
    pub(crate) dg: f32,
    /// Cap vrai à l'image précédente (suivi des rotations par le gyroscope).
    hdg_prec: f32,
    /// Vitesse de rotation des gyroscopes à dépression (0 arrêtés … 1 nominale).
    pub(crate) gyro: f32,
    /// Horizon artificiel : assiette et inclinaison AFFICHÉES (°).
    pub(crate) horizon: [f32; 2],
    /// Pompe à vide en panne (entraînement).
    pub(crate) panne_vide: bool,
    /// Cache rouge oublié sur le tube Pitot (visite prévol) : badin à zéro.
    pub(crate) cache_pitot: bool,
    /// Niveau d'huile bas (visite prévol) : huile plus chaude, pression plus faible.
    pub(crate) huile_basse: bool,
    /// Accélération de l'avion (m/s², repère NED), lissée : penche la rose du compas.
    acc: Vec3,
    v_prec: Vec3,
}

impl Default for Avionique {
    fn default() -> Self {
        Self { obs: [rwy_hdg_deg() + 2.0, rwy_hdg_deg() + 2.0], cap_bug: rwy_hdg_deg() + 2.0, adf_carte: 0.0, compas: rwy_hdg_deg() + 2.0,
            huile_t: 86.0,
            huile_p: 0.0,
            init: false,
            vsi: 0.0,
            dg: rwy_hdg_deg() + 2.0,
            hdg_prec: rwy_hdg_deg(),
            gyro: 1.0,
            horizon: [0.0, 0.0],
            panne_vide: false,
            cache_pitot: false,
            huile_basse: false,
            acc: Vec3::ZERO,
            v_prec: Vec3::ZERO,
        }
    }
}

/// Bande du compas magnétique dans la texture : centre (px, relatif au centre
/// du tableau) et taille. `cockpit.rs` l'affiche sur la fenêtre du compas.
pub(crate) const COMPAS_CENTRE: Vec2 = Vec2::new(-400.0, PANEL_H / 2.0 + 28.0);
pub(crate) const COMPAS_TAILLE: Vec2 = Vec2::new(112.0, 56.0);

/// Disposition d'un tableau de C172S (relevée sur une vue de face et
/// ramenée à notre tableau de 1,20 m) en px de texture, origine au centre du
/// tableau d'instruments (1 px = 0,62 mm). Six-pack (3 colonnes, 2 rangées),
/// compte-tours sous le variomètre, colonne NAV 1 / NAV 2 / ADF à droite,
/// chronomètre et quatre jauges moteur doubles à gauche.
const X6: [f32; 3] = [-136.0, 37.0, 200.0];
const Y_HAUT: f32 = 170.0;
const Y_BAS: f32 = -10.0;
const Y_TACH: f32 = -189.0;
const NAV_X: f32 = 372.0;
const NAV_Y: [f32; 2] = [191.0, 13.0];
const ADF_Y: f32 = -167.0;
const CHRONO: Vec2 = Vec2::new(-292.0, 173.0);
const MOTEUR_X: [f32; 2] = [-414.0, -290.0];
const MOTEUR_Y: [f32; 2] = [19.0, -104.0];
const R_DOUBLE: f32 = 46.0;
/// Rayon du cadran de la montre.
const R_CHRONO: f32 = 42.0;

/// Boutons de réglage au coin des cadrans (centre en px, `true` = orange) :
/// calage de l'altimètre, recalage et repère de cap du conservateur, OBS des
/// deux NAV, rose de l'ADF. `cockpit.rs` les pose en 3D.
pub(crate) fn boutons() -> Vec<(Vec2, bool)> {
    let d = (DIAL_R + 16.0) / std::f32::consts::SQRT_2;
    vec![
        (Vec2::new(X6[2] - d, Y_HAUT - d), false),
        (Vec2::new(X6[1] - d, Y_BAS - d), false),
        (Vec2::new(X6[1] + d, Y_BAS - d), true),
        (Vec2::new(NAV_X - d, NAV_Y[0] - d), false),
        (Vec2::new(NAV_X - d, NAV_Y[1] - d), false),
        (Vec2::new(NAV_X - d, ADF_Y - d), false),
    ]
}

/// Tous les cadrans ronds du tableau : centre (px, relatif au centre du
/// tableau) et rayon de la face (px). `cockpit.rs` pose dessus des lunettes
/// et des vitres en 3D.
pub(crate) fn cadrans() -> Vec<(Vec2, f32)> {
    let mut v = Vec::new();
    for x in X6 {
        v.push((Vec2::new(x, Y_HAUT), DIAL_R));
        v.push((Vec2::new(x, Y_BAS), DIAL_R));
    }
    v.push((Vec2::new(X6[2], Y_TACH), DIAL_R));
    v.push((Vec2::new(NAV_X, NAV_Y[0]), DIAL_R));
    v.push((Vec2::new(NAV_X, NAV_Y[1]), DIAL_R));
    v.push((Vec2::new(NAV_X, ADF_Y), DIAL_R));
    for x in MOTEUR_X {
        for y in MOTEUR_Y {
            v.push((Vec2::new(x, y), R_DOUBLE));
        }
    }
    v.push((CHRONO, R_CHRONO));
    v
}

/// Afficheur d'une radio : zone dans la bande du haut de la texture (px) et
/// fenêtre sur la face de l'appareil dans le cockpit (repère avion, m).
pub(crate) struct Afficheur {
    pub(crate) centre: Vec2,
    pub(crate) taille: Vec2,
    pub(crate) pos: Vec3,
    pub(crate) largeur: f32,
}

const YA: f32 = PANEL_H / 2.0 + 28.0;
const YB: f32 = PANEL_H / 2.0 + 83.0;
/// NAV/COM 1, NAV/COM 2, ADF, transpondeur, pilote automatique (positions
/// des appareils de `tools/blender/cockpit_c172.py`).
pub(crate) const AFFICHEURS: [Afficheur; 5] = [
    Afficheur { centre: Vec2::new(-130.0, YA), taille: Vec2::new(300.0, 34.0), pos: Vec3::new(0.095, 0.612, -1.2145), largeur: 0.17 },
    Afficheur { centre: Vec2::new(200.0, YA), taille: Vec2::new(300.0, 34.0), pos: Vec3::new(0.095, 0.553, -1.2145), largeur: 0.17 },
    Afficheur { centre: Vec2::new(-310.0, YB), taille: Vec2::new(260.0, 34.0), pos: Vec3::new(0.067, 0.494, -1.2145), largeur: 0.118 },
    Afficheur { centre: Vec2::new(-30.0, YB), taille: Vec2::new(260.0, 34.0), pos: Vec3::new(0.067, 0.451, -1.2145), largeur: 0.118 },
    Afficheur { centre: Vec2::new(250.0, YB), taille: Vec2::new(260.0, 34.0), pos: Vec3::new(0.067, 0.407, -1.2145), largeur: 0.118 },
];
/// VOR de l'aérodrome (fictif : au point de référence, origine du monde) ;
/// balise NDB (fictive) dans l'axe de la 05, à 5,5 km du seuil, comme un locator.
/// VOR-DME BZ 113,1 (CH 78X) : 1,4 km au nord-est du centre de Maya-Maya (OurAirports).
pub(crate) const VOR_NE: [f32; 2] = [670.0, 1192.0];
/// Portée des radios de navigation (m).
const PORTEE_VOR_M: f32 = 100_000.0;

/// Déviations ILS calculées par `update_instruments`, lues par le HUD.
#[derive(Resource, Default)]
pub(crate) struct Ils {
    pub(crate) active: bool,
    pub(crate) dev_loc: f32, // >0 = avion à droite de l'axe
    pub(crate) dev_gs: f32,  // >0 = avion au-dessus du plan
    pub(crate) dist_m: f32,
}

/// Angle (rad) d'une aiguille de cadran : f∈[0,1] balaie ~300° dans le sens
/// horaire, aiguille verticale (midi) à f=0.5.
pub(crate) fn gauge_angle(f: f32) -> f32 {
    (1.0 - 2.0 * f) * 150.0_f32.to_radians()
}

/// Spawne un cadran commun (fond + graduations + bezel) et renvoie sa racine,
/// à laquelle l'appelant ajoute ensuite l'aiguille marquée.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_dial(
    commands: &mut Commands,
    layer: &RenderLayers,
    pos: Vec2,
    face: &Handle<ColorMaterial>,
    bezel: &Handle<ColorMaterial>,
    tick: &Handle<ColorMaterial>,
    m_face: &Handle<Mesh>,
    m_bezel: &Handle<Mesh>,
    m_tick: &Handle<Mesh>,
    ticks: usize,
) -> Entity {
    commands
        .spawn((Transform::from_xyz(pos.x, pos.y, 1.0), Visibility::default(), layer.clone()))
        .with_children(|p| {
            p.spawn((
                Mesh2d(m_face.clone()),
                MeshMaterial2d(face.clone()),
                Transform::from_xyz(0.0, 0.0, 0.0),
                layer.clone(),
            ));
            for i in 0..ticks {
                let a = i as f32 / ticks as f32 * std::f32::consts::TAU;
                p.spawn((
                    Mesh2d(m_tick.clone()),
                    MeshMaterial2d(tick.clone()),
                    Transform {
                        translation: Vec3::new(a.cos() * (DIAL_R - 7.0), a.sin() * (DIAL_R - 7.0), 1.0),
                        rotation: Quat::from_rotation_z(a - std::f32::consts::FRAC_PI_2),
                        ..default()
                    },
                    layer.clone(),
                ));
            }
            p.spawn((
                Mesh2d(m_bezel.clone()),
                MeshMaterial2d(bezel.clone()),
                Transform::from_xyz(0.0, 0.0, 5.0),
                layer.clone(),
            ));
        })
        .id()
}

/// Caméra 2D des instruments (désactivée quand le bus électrique est coupé).
#[derive(Component)]
pub(crate) struct InstrumentCam;

pub(crate) fn setup_instruments(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    panel_img: Res<PanelImage>,
) {
    use std::f32::consts::TAU;

    // Caméra 2D des instruments : ne rend QUE la couche 1, dans la texture
    // `PanelImage`, cadrée exactement sur le bandeau. Ordre -1 : la texture
    // est à jour avant le rendu de la vue 3D de la même image.
    commands.spawn((
        Camera2d,
        Camera {
            order: -1,
            target: RenderTarget::Image(panel_img.0.clone()),
            // Noir transparent : la texture est alors « prémultipliée » (couleur × alpha),
            // ce que l'écran 3D mélange sans assombrir les bords ni le texte.
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        OrthographicProjection {
            scaling_mode: ScalingMode::Fixed { width: PANEL_W, height: TEXTURE_H },
            ..OrthographicProjection::default_2d()
        },
        Transform::from_xyz(0.0, STRIP_Y + BANDE_H / 2.0, 0.0),
        RenderLayers::layer(1),
        InstrumentCam,
    ));
    let layer = RenderLayers::layer(1);
    let label_col = Color::srgb(0.75, 0.75, 0.80);

    // Matériaux.
    let bezel = mats.add(Color::srgb(0.03, 0.03, 0.04));
    let face = mats.add(Color::srgb(0.11, 0.12, 0.14));
    let tick = mats.add(Color::srgb(0.80, 0.82, 0.86));
    let white = mats.add(Color::srgb(0.92, 0.92, 0.95));
    let red = mats.add(Color::srgb(0.90, 0.22, 0.18));
    let yellow = mats.add(Color::srgb(0.98, 0.80, 0.15));
    let orange = mats.add(Color::srgb(0.98, 0.55, 0.12));
    let green = mats.add(Color::srgb(0.20, 0.72, 0.30));
    let sky = mats.add(Color::srgb(0.26, 0.52, 0.80));
    let ground = mats.add(Color::srgb(0.46, 0.33, 0.19));
    let tube = mats.add(Color::srgb(0.03, 0.03, 0.035));

    // Meshes partagés.
    let m_face = meshes.add(Circle::new(DIAL_R));
    let m_bezel = meshes.add(Annulus::new(DIAL_R, DIAL_R + 6.0));
    let m_tick = meshes.add(Rectangle::new(2.5, 10.0));
    let m_tick_s = meshes.add(Rectangle::new(1.5, 6.0));
    // Aiguilles effilées avec contrepoids (même repère qu'un rectangle centré :
    // l'axe du cadran est à −longueur/2).
    let m_needle = meshes.add(aiguille_mesh(DIAL_R - 8.0, 4.5, 12.0));
    let m_needle_s = meshes.add(aiguille_mesh(DIAL_R - 30.0, 8.0, 6.0));
    let m_hub = meshes.add(Circle::new(5.5));
    let m_hub_c = meshes.add(Circle::new(2.2));
    let hub = mats.add(Color::srgb(0.10, 0.10, 0.11));
    let hub_c = mats.add(Color::srgb(0.55, 0.55, 0.58));
    let m_redline = meshes.add(Rectangle::new(3.0, 12.0));

    // Pas de fond : la texture est transparente hors des cadrans, pour que la
    // tôle du tableau 3D (éclairée par le soleil) se voie autour. Le bandeau
    // de la vue extérieure reçoit sa couleur de fond par l'interface.

    // Disposition d'un Cessna 172 : six-pack sur deux rangées (anémomètre,
    // horizon, altimètre / bille-aiguille, conservateur de cap, variomètre),
    // puis compte-tours et jauge carburant à droite.
    // (col[3] = colonne du compte-tours et du bloc moteur.)
    let col = X6;
    let (top, bot) = (STRIP_Y + Y_HAUT, STRIP_Y + Y_BAS);
    let font = |size: f32| TextFont { font_size: size, ..default() };
    // Graduation (petite ou grande) et chiffre le long d'un cadran.
    let mark = |p: &mut ChildBuilder, mesh: &Handle<Mesh>, mat: &Handle<ColorMaterial>, phi: f32, r: f32| {
        p.spawn((
            Mesh2d(mesh.clone()),
            MeshMaterial2d(mat.clone()),
            Transform::from_translation((dir(phi) * r).extend(3.0)).with_rotation(Quat::from_rotation_z(phi)),
            layer.clone(),
        ));
    };
    let number = |p: &mut ChildBuilder, txt: &str, phi: f32, r: f32, size: f32| {
        p.spawn((Text2d::new(txt), font(size), TextColor(Color::srgb(0.92, 0.92, 0.95)), Transform::from_translation((dir(phi) * r).extend(4.0)), layer.clone()));
    };
    let arc = |meshes: &mut Assets<Mesh>, r0: f32, r1: f32, phi0: f32, phi1: f32| meshes.add(arc_mesh(r0, r1, phi0, phi1));
    // Titre sous le cadran, assez bas pour ne pas être caché par la lunette 3D
    // (qui dépasse du tableau et masque le bas du cadran vu d'en haut).
    let title = |p: &mut ChildBuilder, txt: &str| {
        p.spawn((Text2d::new(txt), font(11.0), TextColor(Color::srgb(0.08, 0.08, 0.09)), Transform::from_xyz(0.0, -DIAL_R - 25.0, 8.0), layer.clone()));
    };

    // ---- Anémomètre (0–180 kt) : arcs blanc (volets), vert, jaune, trait rouge VNE. ----
    let asi = |kt: f32| gauge_angle(kt / ASI_MAX_KT);
    let a_white = arc(&mut meshes, DIAL_R - 12.0, DIAL_R - 7.0, asi(33.0), asi(85.0));
    let a_green = arc(&mut meshes, DIAL_R - 6.0, DIAL_R - 1.0, asi(48.0), asi(129.0));
    let a_yellow = arc(&mut meshes, DIAL_R - 6.0, DIAL_R - 1.0, asi(129.0), asi(163.0));
    let d = spawn_dial(&mut commands, &layer, Vec2::new(col[0], top), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    commands.entity(d).with_children(|p| {
        for (m, mat) in [(a_white, &white), (a_green, &green), (a_yellow, &yellow)] {
            p.spawn((Mesh2d(m), MeshMaterial2d(mat.clone()), Transform::from_xyz(0.0, 0.0, 2.0), layer.clone()));
        }
        mark(p, &m_redline, &red, asi(163.0), DIAL_R - 4.0);
        for k in (30..=180).step_by(10) {
            let big = k % 20 == 0;
            mark(p, if big { &m_tick } else { &m_tick_s }, &tick, asi(k as f32), DIAL_R - if big { 8.0 } else { 6.0 });
            if big && k >= 40 {
                number(p, &k.to_string(), asi(k as f32), DIAL_R - 24.0, 12.0);
            }
        }
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Airspeed, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        p.spawn((Text2d::new("KNOTS"), font(9.0), TextColor(label_col), Transform::from_xyz(0.0, -24.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("AIRSPEED"), font(7.0), TextColor(label_col), Transform::from_xyz(0.0, 22.0, 4.0), layer.clone()));
        title(p, "VITESSE kt");
    });

    // ---- Horizon artificiel : carte ciel/sol mobile + croix ILS. ----
    // Ciel et sol : deux formes découpées EXACTEMENT au cadran, recalculées à
    // chaque image.
    let m_sky = meshes.add(attitude_half(0.0, 0.0, true));
    let m_ground = meshes.add(attitude_half(0.0, 0.0, false));
    let m_ring = meshes.add(Annulus::new(DIAL_R, DIAL_R + 6.0));
    let m_wing = meshes.add(Rectangle::new(26.0, 4.0));
    let m_coude = meshes.add(Rectangle::new(4.0, 9.0));
    let m_dot = meshes.add(Circle::new(3.5));
    let m_rollptr = meshes.add(Triangle2d::new(Vec2::new(0.0, 8.0), Vec2::new(-6.0, -4.0), Vec2::new(6.0, -4.0)));
    let m_ligne = meshes.add(Rectangle::new(1.0, 2.0));
    commands
        .spawn((Transform::from_xyz(col[1], top, 1.0), Visibility::default(), layer.clone()))
        .with_children(|p| {
            p.spawn((Mesh2d(m_sky), MeshMaterial2d(sky.clone()), Transform::from_xyz(0.0, 0.0, 2.0), AttitudeHalf(true), layer.clone()));
            p.spawn((Mesh2d(m_ground), MeshMaterial2d(ground.clone()), Transform::from_xyz(0.0, 0.0, 2.1), AttitudeHalf(false), layer.clone()));
            p.spawn((Mesh2d(m_ring.clone()), MeshMaterial2d(bezel.clone()), Transform::from_xyz(0.0, 0.0, 4.0), layer.clone()));
            // Ligne d'horizon et échelle de tangage (5, 10, 15, 20°) : elles
            // suivent l'assiette et l'inclinaison (voir `update_attitude`).
            p.spawn((Mesh2d(m_ligne.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 0.0, 3.0), LigneTangage { deg: 0.0, demi: 0.0 }, layer.clone()));
            for deg in [-20.0_f32, -15.0, -10.0, -5.0, 5.0, 10.0, 15.0, 20.0] {
                let dix = deg.rem_euclid(10.0) == 0.0;
                let demi = if dix { 17.0 } else { 9.0 };
                p.spawn((Mesh2d(m_ligne.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 0.0, 3.0).with_scale(Vec3::new(2.0 * demi, 0.75, 1.0)), LigneTangage { deg, demi }, layer.clone()))
                    .with_children(|l| {
                        if dix {
                            // (Le parent est mis à l'échelle : on compense pour le texte.)
                            for sx in [-1.0_f32, 1.0] {
                                l.spawn((
                                    Text2d::new(format!("{}", deg.abs() as i32)),
                                    font(8.0),
                                    TextColor(Color::srgb(0.95, 0.95, 0.97)),
                                    Transform::from_xyz(sx * 0.72, 0.0, 0.1).with_scale(Vec3::new(1.0 / (2.0 * demi), 1.0 / 0.75, 1.0)),
                                    layer.clone(),
                                ));
                            }
                        }
                    });
            }
            // Échelle d'inclinaison (10, 20, 30, 60, 90°) : elle tourne avec
            // l'horizon sous l'index fixe du haut du cadran.
            p.spawn((Transform::from_xyz(0.0, 0.0, 3.5), Visibility::default(), EchelleInclinaison, layer.clone()))
                .with_children(|e| {
                    for deg in [-90.0_f32, -60.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 60.0, 90.0] {
                        let big = deg == 0.0 || deg.abs() == 30.0 || deg.abs() == 60.0 || deg.abs() == 90.0;
                        mark(e, if big { &m_tick } else { &m_tick_s }, &white, deg.to_radians(), DIAL_R - if big { 6.0 } else { 4.0 });
                    }
                });
            // Maquette fixe : deux demi-ailes coudées et un point central.
            for sx in [-1.0_f32, 1.0] {
                p.spawn((Mesh2d(m_wing.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(sx * 27.0, 0.0, 6.0), layer.clone()));
                p.spawn((Mesh2d(m_coude.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(sx * 14.0, -3.5, 6.0), layer.clone()));
            }
            p.spawn((Mesh2d(m_dot.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 0.0, 6.1), layer.clone()));
            // Index d'inclinaison fixe (triangle orange, pointe vers le haut).
            p.spawn((Mesh2d(m_rollptr.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, DIAL_R - 17.0, 6.0), layer.clone()));
            title(p, "HORIZON");
        });

    // ---- Altimètre : chiffres 0–9, trois aiguilles (100, 1 000, 10 000 ft). ----
    let m_dixmille_trait = meshes.add(Rectangle::new(1.6, DIAL_R - 14.0));
    let m_dixmille_tri = meshes.add(Triangle2d::new(Vec2::new(0.0, -7.0), Vec2::new(-5.0, 4.0), Vec2::new(5.0, 4.0)));
    let d = spawn_dial(&mut commands, &layer, Vec2::new(col[2], top), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    commands.entity(d).with_children(|p| {
        for i in 0..50 {
            let phi = -(i as f32) / 50.0 * TAU;
            let big = i % 5 == 0;
            mark(p, if big { &m_tick } else { &m_tick_s }, &tick, phi, DIAL_R - if big { 8.0 } else { 6.0 });
            if big {
                number(p, &(i / 5).to_string(), phi, DIAL_R - 24.0, 14.0);
            }
        }
        p.spawn((Text2d::new("ALT"), font(9.0), TextColor(label_col), Transform::from_xyz(0.0, 22.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("100 FT"), font(6.5), TextColor(label_col), Transform::from_xyz(-22.0, -4.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("1000 FT"), font(6.5), TextColor(label_col), Transform::from_xyz(0.0, -26.0, 4.0), layer.clone()));
        // Fenêtre de calage (hPa), à 3 h comme sur l'altimètre réel.
        p.spawn((Mesh2d(meshes.add(Rectangle::new(34.0, 15.0))), MeshMaterial2d(bezel.clone()), Transform::from_xyz(30.0, 0.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("1013"), font(11.0), TextColor(Color::srgb(0.92, 0.92, 0.95)), Transform::from_xyz(30.0, 0.0, 4.5), Affiche::Kollsman, layer.clone()));
        // Aiguille des 10 000 ft : trait fin terminé par un triangle au bord.
        p.spawn((Transform::from_xyz(0.0, 0.0, 5.5), Visibility::default(), Needle::AltTenThousands, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_dixmille_trait.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 14.0) / 2.0, 0.0), layer.clone()));
                n.spawn((Mesh2d(m_dixmille_tri.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, DIAL_R - 12.0, 0.0), layer.clone()));
            });
        p.spawn((Transform::from_xyz(0.0, 0.0, 6.0), Visibility::default(), Needle::AltThousands, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle_s.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 30.0) / 2.0, 0.0), layer.clone()));
            });
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::AltHundreds, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        title(p, "ALTITUDE ft");
    });

    // ---- Compte-tours (0–3 500 tr/min) : arc vert 2 100–2 700, trait rouge 2 700. ----
    let rpm_phi = |rpm: f32| gauge_angle(rpm / TACH_MAX_RPM);
    let a_rpm = arc(&mut meshes, DIAL_R - 6.0, DIAL_R - 1.0, rpm_phi(2100.0), rpm_phi(2700.0));
    let d = spawn_dial(&mut commands, &layer, Vec2::new(X6[2], STRIP_Y + Y_TACH), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    commands.entity(d).with_children(|p| {
        p.spawn((Mesh2d(a_rpm), MeshMaterial2d(green.clone()), Transform::from_xyz(0.0, 0.0, 2.0), layer.clone()));
        mark(p, &m_redline, &red, rpm_phi(2700.0), DIAL_R - 4.0);
        for k in (0..=35).step_by(1) {
            let big = k % 5 == 0;
            mark(p, if big { &m_tick } else { &m_tick_s }, &tick, rpm_phi(k as f32 * 100.0), DIAL_R - if big { 8.0 } else { 6.0 });
            if big {
                number(p, &k.to_string(), rpm_phi(k as f32 * 100.0), DIAL_R - 24.0, 13.0);
            }
        }
        p.spawn((Text2d::new("RPM x100"), font(9.0), TextColor(label_col), Transform::from_xyz(0.0, -24.0, 4.0), layer.clone()));
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Tach, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        // Pas de titre : comme le vrai, « RPM x100 » est écrit sur la face.
    });

    // ---- Bille-aiguille (indicateur de virage) : maquette qui s'incline avec
    // le taux de virage (repères « taux standard » 3°/s) + bille de dérapage. ----
    // Maquette vue de derrière : ailes effilées, fuselage rond, dérive et plan fixe.
    let m_tc_wing = meshes.add(poly_mesh(&[Vec2::new(-44.0, -1.2), Vec2::new(-7.0, -3.2), Vec2::new(7.0, -3.2), Vec2::new(44.0, -1.2), Vec2::new(44.0, 1.2), Vec2::new(7.0, 3.2), Vec2::new(-7.0, 3.2), Vec2::new(-44.0, 1.2)]));
    let m_tc_body = meshes.add(Circle::new(7.5));
    let m_tc_fin = meshes.add(poly_mesh(&[Vec2::new(-1.8, -6.0), Vec2::new(1.8, -6.0), Vec2::new(1.0, 7.0), Vec2::new(-1.0, 7.0)]));
    let m_tc_plan = meshes.add(Rectangle::new(22.0, 2.4));
    let m_tube = meshes.add(Rectangle::new(80.0, 15.0));
    let m_ball = meshes.add(Circle::new(6.5));
    let d = spawn_dial(&mut commands, &layer, Vec2::new(col[0], bot), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    commands.entity(d).with_children(|p| {
        // Repères : ailes à plat (horizontal) et taux standard (20° en dessous).
        for deg in [90.0_f32, -90.0, 90.0 + TURN_STD_DEG, -90.0 - TURN_STD_DEG] {
            mark(p, &m_tick, &white, deg.to_radians(), DIAL_R - 8.0);
        }
        number(p, "L", (90.0 + TURN_STD_DEG + 14.0_f32).to_radians(), DIAL_R - 20.0, 12.0);
        number(p, "R", (-90.0 - TURN_STD_DEG - 14.0_f32).to_radians(), DIAL_R - 20.0, 12.0);
        p.spawn((Text2d::new("2 MIN"), font(9.0), TextColor(label_col), Transform::from_xyz(0.0, 24.0, 4.0), layer.clone()));
        p.spawn((Transform::from_xyz(0.0, 4.0, 6.0), Visibility::default(), Needle::Turn, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_tc_wing.clone()), MeshMaterial2d(white.clone()), Transform::default(), layer.clone()));
                n.spawn((Mesh2d(m_tc_body.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 0.0, 0.1), layer.clone()));
                n.spawn((Mesh2d(m_tc_fin.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 11.0, 0.1), layer.clone()));
                n.spawn((Mesh2d(m_tc_plan.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 9.0, 0.1), layer.clone()));
            });
        p.spawn((Text2d::new("TURN COORDINATOR"), font(6.5), TextColor(label_col), Transform::from_xyz(0.0, 38.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("NO PITCH INFORMATION"), font(5.5), TextColor(label_col), Transform::from_xyz(0.0, -48.0, 4.0), layer.clone()));
        p.spawn((Mesh2d(m_tube.clone()), MeshMaterial2d(tube.clone()), Transform::from_xyz(0.0, -30.0, 4.0), layer.clone()));
        for x in [-8.5_f32, 8.5] {
            p.spawn((Mesh2d(m_tick_s.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(x, -30.0, 4.5).with_scale(Vec3::new(1.0, 2.6, 1.0)), layer.clone()));
        }
        p.spawn((Mesh2d(m_ball.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, -30.0, 5.0), Needle::Ball, layer.clone()));
        title(p, "VIRAGE");
    });

    // ---- Conservateur de cap : rose graduée tournante (N, 3, 6, E…) sous un
    // index fixe, maquette d'avion au centre. ----
    let d = spawn_dial(&mut commands, &layer, Vec2::new(col[1], bot), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    let m_index = meshes.add(Rectangle::new(4.0, 12.0));
    let m_bug = meshes.add(Rectangle::new(12.0, 7.0));
    // Maquette vue de dessus : fuselage effilé, ailes, plan fixe.
    let m_dg_body = meshes.add(poly_mesh(&[Vec2::new(-2.6, -24.0), Vec2::new(2.6, -24.0), Vec2::new(3.2, 10.0), Vec2::new(0.0, 26.0), Vec2::new(-3.2, 10.0)]));
    let m_dg_wing = meshes.add(poly_mesh(&[Vec2::new(-26.0, -3.0), Vec2::new(26.0, -3.0), Vec2::new(26.0, 0.5), Vec2::new(4.0, 4.0), Vec2::new(-4.0, 4.0), Vec2::new(-26.0, 0.5)]));
    let m_dg_plan = meshes.add(Rectangle::new(20.0, 4.0));
    let m_dg_45 = meshes.add(Triangle2d::new(Vec2::new(0.0, -5.0), Vec2::new(-4.0, 3.0), Vec2::new(4.0, 3.0)));
    commands.entity(d).with_children(|p| {
        p.spawn((Transform::from_xyz(0.0, 0.0, 3.0), Visibility::default(), Needle::Heading, layer.clone()))
            .with_children(|c| {
                for i in 0..72 {
                    let h = i as f32 * 5.0;
                    let phi = -h.to_radians();
                    let big = i % 2 == 0;
                    mark(c, if big { &m_tick } else { &m_tick_s }, &tick, phi, DIAL_R - if big { 8.0 } else { 6.0 });
                    if i % 6 == 0 {
                        let txt = match i / 6 {
                            0 => "N".to_string(),
                            3 => "E".to_string(),
                            6 => "S".to_string(),
                            9 => "W".to_string(),
                            k => (k * 3).to_string(),
                        };
                        let col = if i == 0 { Color::srgb(0.98, 0.55, 0.12) } else { Color::srgb(0.92, 0.92, 0.95) };
                        c.spawn((
                            Text2d::new(txt),
                            font(13.0),
                            TextColor(col),
                            Transform::from_translation((dir(phi) * (DIAL_R - 24.0)).extend(4.0)).with_rotation(Quat::from_rotation_z(phi)),
                            layer.clone(),
                        ));
                    }
                }
                // Repère de cap (orange), réglé par l'équipage ; il tourne avec la rose.
                c.spawn((Transform::default(), Visibility::default(), CapBug, layer.clone()))
                    .with_children(|b| {
                        b.spawn((Mesh2d(m_bug.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, DIAL_R - 3.5, 2.0), layer.clone()));
                    });
            });
        p.spawn((Mesh2d(m_index.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, DIAL_R - 4.0, 8.0), layer.clone()));
        p.spawn((Mesh2d(m_dg_body.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 0.0, 8.0), layer.clone()));
        p.spawn((Mesh2d(m_dg_wing.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 4.0, 8.0), layer.clone()));
        p.spawn((Mesh2d(m_dg_plan.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, -19.0, 8.0), layer.clone()));
        // Repères fixes tous les 45° au bord (lecture des caps relatifs).
        for k in 1..8 {
            let phi = k as f32 * std::f32::consts::FRAC_PI_4;
            p.spawn((
                Mesh2d(m_dg_45.clone()),
                MeshMaterial2d(white.clone()),
                Transform::from_translation((dir(phi) * (DIAL_R - 3.0)).extend(8.0)).with_rotation(Quat::from_rotation_z(phi)),
                layer.clone(),
            ));
        }
        title(p, "CAP");
    });

    // ---- Variomètre (±2 000 ft/min, chiffres en centaines). ----
    let d = spawn_dial(&mut commands, &layer, Vec2::new(col[2], bot), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    commands.entity(d).with_children(|p| {
        for k in -20_i32..=20 {
            let phi = vsi_angle(k as f32 * 100.0);
            let big = k % 5 == 0;
            mark(p, if big { &m_tick } else { &m_tick_s }, &tick, phi, DIAL_R - if big { 8.0 } else { 6.0 });
            if big && k.abs() != 20 {
                number(p, &k.abs().to_string(), phi, DIAL_R - 22.0, 12.0);
            }
        }
        p.spawn((Text2d::new("UP"), font(9.0), TextColor(label_col), Transform::from_xyz(-24.0, 16.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("DN"), font(9.0), TextColor(label_col), Transform::from_xyz(-24.0, -16.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("VERTICAL\nSPEED"), font(6.5), TextColor(label_col), Transform::from_xyz(22.0, 14.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("100 FEET\nPER MINUTE"), font(5.5), TextColor(label_col), Transform::from_xyz(24.0, -14.0, 4.0), layer.clone()));
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Vsi, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        title(p, "VARIO x100 ft/min");
    });

    // Moyeux des aiguilles (anémomètre, altimètre, variomètre, compte-tours).
    for c in [Vec2::new(col[0], top), Vec2::new(col[2], top), Vec2::new(col[2], bot), Vec2::new(X6[2], STRIP_Y + Y_TACH)] {
        commands.spawn((Mesh2d(m_hub.clone()), MeshMaterial2d(hub.clone()), Transform::from_xyz(c.x, c.y, 9.4), layer.clone()));
        commands.spawn((Mesh2d(m_hub_c.clone()), MeshMaterial2d(hub_c.clone()), Transform::from_xyz(c.x, c.y, 9.5), layer.clone()));
    }

    // ---- Indicateurs de navigation, colonne à droite du six-pack : NAV 1
    // (VOR/ILS avec glide), NAV 2 (VOR), ADF. ----
    let m_cdi = meshes.add(Rectangle::new(3.5, 2.0 * (DIAL_R - 22.0)));
    let m_gsn = meshes.add(Rectangle::new(2.0 * (DIAL_R - 22.0), 3.5));
    let m_point = meshes.add(Circle::new(2.6));
    let m_tri = meshes.add(Triangle2d::new(Vec2::new(0.0, -7.0), Vec2::new(-6.0, 4.0), Vec2::new(6.0, 4.0)));
    let echelle = DIAL_R - 22.0;
    // Rose graduée tous les 5°, chiffrée tous les 30° (N, E, S, W en lettres).
    let rose = |c: &mut ChildBuilder| {
        for i in 0..72 {
            let phi = -(i as f32 * 5.0).to_radians();
            let big = i % 2 == 0;
            mark(c, if big { &m_tick } else { &m_tick_s }, &tick, phi, DIAL_R - if big { 7.0 } else { 5.0 });
            if i % 6 == 0 {
                let txt = match i / 6 {
                    0 => "N".to_string(),
                    3 => "E".to_string(),
                    6 => "S".to_string(),
                    9 => "W".to_string(),
                    k => (k * 3).to_string(),
                };
                c.spawn((
                    Text2d::new(txt),
                    font(11.0),
                    TextColor(Color::srgb(0.92, 0.92, 0.95)),
                    Transform::from_translation((dir(phi) * (DIAL_R - 20.0)).extend(1.0)).with_rotation(Quat::from_rotation_z(phi)),
                    layer.clone(),
                ));
            }
        }
    };
    for nav in 0..2 {
        let d = spawn_dial(&mut commands, &layer, Vec2::new(NAV_X, STRIP_Y + NAV_Y[nav]), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
        commands.entity(d).with_children(|p| {
            p.spawn((Transform::from_xyz(0.0, 0.0, 2.0), Visibility::default(), Needle::ObsCard(nav), layer.clone()))
                .with_children(|c| rose(c));
            // Index de route (haut) et index réciproque (bas).
            p.spawn((Mesh2d(m_tri.clone()), MeshMaterial2d(yellow.clone()), Transform::from_xyz(0.0, DIAL_R - 2.0, 6.0), layer.clone()));
            p.spawn((Mesh2d(m_index.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, -DIAL_R + 5.0, 6.0), layer.clone()));
            // Points d'écart (2° par point en VOR), 5 de chaque côté ; glide à droite.
            for k in -5..=5_i32 {
                if k != 0 {
                    p.spawn((Mesh2d(m_point.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(k as f32 * echelle / 5.0, 0.0, 6.0), layer.clone()));
                    if nav == 0 && k.abs() <= 2 {
                        p.spawn((Mesh2d(m_point.clone()), MeshMaterial2d(yellow.clone()), Transform::from_xyz(echelle + 6.0, k as f32 * echelle * 0.3, 6.0), layer.clone()));
                    }
                }
            }
            p.spawn((Mesh2d(m_point.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 0.0, 6.0).with_scale(Vec3::splat(2.2)), layer.clone()));
            p.spawn((Mesh2d(m_cdi.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 0.0, 7.0), Needle::Cdi(nav), layer.clone()));
            if nav == 0 {
                p.spawn((Mesh2d(m_gsn.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 0.0, 7.1), Needle::Glide, layer.clone()));
            }
            // Drapeaux : TO / FR, et NAV (rouge) quand le signal manque.
            p.spawn((Text2d::new(""), font(11.0), TextColor(Color::WHITE), Transform::from_xyz(-24.0, 22.0, 8.0), Affiche::VersDe(nav), layer.clone()));
            p.spawn((Text2d::new("NAV"), font(11.0), TextColor(Color::srgb(0.95, 0.25, 0.2)), Transform::from_xyz(24.0, 22.0, 8.0), Affiche::DrapeauNav(nav), layer.clone()));
            p.spawn((Text2d::new("OBS"), font(8.0), TextColor(label_col), Transform::from_xyz(-46.0, -52.0, 8.0), layer.clone()));
            title(p, if nav == 0 { "NAV 1 · ILS 05" } else { "NAV 2 · VOR" });
        });
    }
    // ADF : rose réglable (bouton HDG) et aiguille vers la balise NDB.
    let m_adf = meshes.add(Triangle2d::new(Vec2::new(0.0, DIAL_R - 12.0), Vec2::new(-4.0, 0.0), Vec2::new(4.0, 0.0)));
    let m_adf_queue = meshes.add(Rectangle::new(3.0, DIAL_R - 20.0));
    let d = spawn_dial(&mut commands, &layer, Vec2::new(NAV_X, STRIP_Y + ADF_Y), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    commands.entity(d).with_children(|p| {
        p.spawn((Transform::from_xyz(0.0, 0.0, 2.0), Visibility::default(), Needle::AdfCard, layer.clone()))
            .with_children(|c| rose(c));
        p.spawn((Mesh2d(m_tri.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, DIAL_R - 2.0, 6.0), layer.clone()));
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Adf, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_adf.clone()), MeshMaterial2d(yellow.clone()), Transform::default(), layer.clone()));
                n.spawn((Mesh2d(m_adf_queue.clone()), MeshMaterial2d(yellow.clone()), Transform::from_xyz(0.0, -(DIAL_R - 20.0) / 2.0, 0.0), layer.clone()));
            });
        p.spawn((Mesh2d(m_dg_wing.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 0.0, 8.0), layer.clone()));
        p.spawn((Mesh2d(m_dg_body.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, -4.0, 8.0), layer.clone()));
        p.spawn((Text2d::new("HDG"), font(8.0), TextColor(label_col), Transform::from_xyz(-46.0, -52.0, 8.0), layer.clone()));
        title(p, "ADF");
    });

    // ---- Jauges moteur doubles (C172S), à gauche : deux demi-échelles par
    // cadran, aiguille gauche à gauche, aiguille droite à droite. ----
    let r_d = R_DOUBLE;
    let m_dface = meshes.add(Circle::new(r_d));
    let m_dbezel = meshes.add(Annulus::new(r_d, r_d + 4.0));
    let m_dneedle = meshes.add(Rectangle::new(3.0, r_d - 10.0));
    // (titre gauche, titre droit, zones gauche, zones droite, aiguilles)
    type Zones = Vec<(f32, f32, Handle<ColorMaterial>)>;
    let ft = |f: f32| (f - OIL_T_MIN) / (OIL_T_MAX - OIL_T_MIN);
    let fp = |p: f32| p / OIL_P_MAX;
    let jauges: [(Vec2, &str, &str, Zones, Zones, Needle, Needle); 4] = [
        (Vec2::new(MOTEUR_X[0], MOTEUR_Y[0]), "FUEL L", "FUEL R", vec![(0.0, 0.1, red.clone())], vec![(0.0, 0.1, red.clone())], Needle::Fuel(0), Needle::Fuel(1)),
        (Vec2::new(MOTEUR_X[1], MOTEUR_Y[0]), "EGT", "GPH", vec![], vec![(0.0, 0.7, green.clone())], Needle::Egt, Needle::FuelFlow),
        (
            Vec2::new(MOTEUR_X[0], MOTEUR_Y[1]),
            "OIL °F",
            "OIL PSI",
            vec![(ft(100.0), ft(245.0), green.clone()), (ft(245.0), 1.0, red.clone())],
            vec![(0.0, fp(20.0), red.clone()), (fp(50.0), fp(90.0), green.clone()), (fp(110.0), 1.0, red.clone())],
            Needle::OilTemp,
            Needle::OilPress,
        ),
        (Vec2::new(MOTEUR_X[1], MOTEUR_Y[1]), "VAC", "AMP", vec![(0.375, 0.625, green.clone())], vec![], Needle::Suction, Needle::Ammeter),
    ];
    for (pos, tg, td, zg, zd, ng, nd) in jauges {
        let mut arcs = Vec::new();
        for (side, zones) in [(0usize, zg), (1, zd)] {
            for (a, b, m) in zones {
                arcs.push((meshes.add(arc_mesh(r_d - 6.0, r_d - 1.0, demi_angle(side, a), demi_angle(side, b))), m));
            }
        }
        commands
            .spawn((Transform::from_xyz(pos.x, STRIP_Y + pos.y, 1.0), Visibility::default(), layer.clone()))
            .with_children(|p| {
                p.spawn((Mesh2d(m_dface.clone()), MeshMaterial2d(face.clone()), Transform::default(), layer.clone()));
                p.spawn((Mesh2d(m_dbezel.clone()), MeshMaterial2d(bezel.clone()), Transform::from_xyz(0.0, 0.0, 5.0), layer.clone()));
                for (m, mat) in arcs {
                    p.spawn((Mesh2d(m), MeshMaterial2d(mat), Transform::from_xyz(0.0, 0.0, 2.0), layer.clone()));
                }
                for side in 0..2 {
                    for k in 0..=4 {
                        mark(p, &m_tick_s, &tick, demi_angle(side, k as f32 / 4.0), r_d - 6.0);
                    }
                }
                p.spawn((Text2d::new(tg.to_string()), font(8.0), TextColor(label_col), Transform::from_xyz(-14.0, 14.0, 4.0), layer.clone()));
                p.spawn((Text2d::new(td.to_string()), font(8.0), TextColor(label_col), Transform::from_xyz(14.0, -14.0, 4.0), layer.clone()));
                for needle in [ng, nd] {
                    p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), needle, layer.clone()))
                        .with_children(|n| {
                            n.spawn((Mesh2d(m_dneedle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (r_d - 10.0) / 2.0, 0.0), layer.clone()));
                        });
                }
            });
    }

    // ---- Chronomètre numérique (heure du jeu, afficheur LCD). ----
    commands
        .spawn((Transform::from_xyz(CHRONO.x, STRIP_Y + CHRONO.y, 1.0), Visibility::default(), layer.clone()))
        .with_children(|p| {
            p.spawn((Mesh2d(meshes.add(Circle::new(R_CHRONO))), MeshMaterial2d(face.clone()), Transform::default(), layer.clone()));
            p.spawn((Mesh2d(meshes.add(Annulus::new(R_CHRONO, R_CHRONO + 5.0))), MeshMaterial2d(bezel.clone()), Transform::from_xyz(0.0, 0.0, 5.0), layer.clone()));
            p.spawn((Mesh2d(meshes.add(Rectangle::new(58.0, 26.0))), MeshMaterial2d(mats.add(Color::srgb(0.10, 0.17, 0.10))), Transform::from_xyz(0.0, 2.0, 2.0), layer.clone()));
            p.spawn((Text2d::new("00:00"), font(18.0), TextColor(Color::srgb(0.55, 0.95, 0.45)), Transform::from_xyz(0.0, 2.0, 3.0), Affiche::Chrono, layer.clone()));
            p.spawn((Text2d::new("CHRONOMETER"), font(7.0), TextColor(label_col), Transform::from_xyz(0.0, 24.0, 3.0), layer.clone()));
            p.spawn((Text2d::new("UT   LT   ET"), font(7.0), TextColor(label_col), Transform::from_xyz(0.0, -20.0, 3.0), layer.clone()));
        });

    // ---- Bande du haut de la texture (hors tableau) : compas magnétique et
    // afficheurs des radios, posés sur leurs fenêtres en 3D par `cockpit.rs`. ----
    let c = Vec2::new(COMPAS_CENTRE.x, STRIP_Y + COMPAS_CENTRE.y);
    commands.spawn((Mesh2d(meshes.add(Rectangle::new(COMPAS_TAILLE.x, COMPAS_TAILLE.y))), MeshMaterial2d(tube.clone()), Transform::from_xyz(c.x, c.y, 1.0), layer.clone()));
    commands.spawn((Mesh2d(meshes.add(Rectangle::new(2.5, COMPAS_TAILLE.y - 6.0))), MeshMaterial2d(orange.clone()), Transform::from_xyz(c.x, c.y, 4.0), layer.clone()));
    for k in -6..=6 {
        commands.spawn((Mesh2d(m_tick_s.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(c.x, c.y - 18.0, 3.0), Needle::CompasTick(k), layer.clone()));
    }
    for k in -1..=1 {
        commands.spawn((Text2d::new(""), font(15.0), TextColor(Color::WHITE), Transform::from_xyz(c.x, c.y + 4.0, 3.0), Affiche::CompasChiffre(k), layer.clone()));
    }
    let lcd = mats.add(Color::srgb(0.02, 0.02, 0.025));
    for (i, a) in AFFICHEURS.iter().enumerate() {
        let c = Vec2::new(a.centre.x, STRIP_Y + a.centre.y);
        commands.spawn((Mesh2d(meshes.add(Rectangle::new(a.taille.x, a.taille.y))), MeshMaterial2d(lcd.clone()), Transform::from_xyz(c.x, c.y, 1.0), layer.clone()));
        commands.spawn((
            Text2d::new(""),
            font(a.taille.y * 0.5),
            TextColor(Color::srgb(1.0, 0.55, 0.12)),
            Transform::from_xyz(c.x, c.y, 3.0),
            Affiche::Radio(i),
            layer.clone(),
        ));
    }
}

/// Marque le repère de cap (enfant de la rose du conservateur).
#[derive(Component)]
pub(crate) struct CapBug;

/// Échelles des cadrans d'huile.
const OIL_T_MIN: f32 = 75.0;
const OIL_T_MAX: f32 = 250.0;
const OIL_P_MAX: f32 = 115.0;

/// Angle d'une aiguille de jauge double (f ∈ [0, 1]). Moitié gauche (0) :
/// bas à 7 h 30, haut à 10 h 30 ; moitié droite (1) : symétrique.
fn demi_angle(side: usize, f: f32) -> f32 {
    let a = (135.0 - 90.0 * f.clamp(0.0, 1.0)).to_radians();
    if side == 0 { a } else { -a }
}

/// Balise NDB (nord, est), m.
fn ndb_ne() -> [f32; 2] {
    let p = crate::aerodrome::final_approach_state(5500.0, 0.0, 0.0).position;
    [p.x, p.y]
}

/// Direction (unitaire) d'une aiguille tournée de `phi` (0 = midi, > 0 = sens
/// inverse des aiguilles d'une montre).
fn dir(phi: f32) -> Vec2 {
    Vec2::new(-phi.sin(), phi.cos())
}

/// Arc de couronne entre deux angles d'aiguille (zones colorées des cadrans).
/// Polygone convexe plein (éventail de triangles), points dans le sens trigonométrique.
fn poly_mesh(pts: &[Vec2]) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let pos: Vec<[f32; 3]> = pts.iter().map(|p| [p.x, p.y, 0.0]).collect();
    let mut idx = Vec::new();
    for i in 1..pts.len() as u32 - 1 {
        idx.extend_from_slice(&[0, i, i + 1]);
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(idx))
}

/// Aiguille effilée, dans le repère d'un rectangle centré de hauteur `l` :
/// pointe en +l/2, axe de rotation en −l/2, contrepoids de `queue` px derrière.
fn aiguille_mesh(l: f32, larg: f32, queue: f32) -> Mesh {
    let (h, w) = (l / 2.0, larg / 2.0);
    poly_mesh(&[
        Vec2::new(-w, -h - queue),
        Vec2::new(w, -h - queue),
        Vec2::new(w, h - 2.2 * larg),
        Vec2::new(0.0, h),
        Vec2::new(-w, h - 2.2 * larg),
    ])
}

fn arc_mesh(r0: f32, r1: f32, phi0: f32, phi1: f32) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    const N: u32 = 24;
    let mut pos = Vec::new();
    let mut idx = Vec::new();
    for i in 0..=N {
        let d = dir(phi0 + (phi1 - phi0) * i as f32 / N as f32);
        pos.push([d.x * r0, d.y * r0, 0.0]);
        pos.push([d.x * r1, d.y * r1, 0.0]);
    }
    for i in 0..N {
        let a = 2 * i;
        idx.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(idx))
}

/// Pleine échelle de l'anémomètre (kt) et du compte-tours (tr/min).
const ASI_MAX_KT: f32 = 180.0;
const TACH_MAX_RPM: f32 = 3500.0;
/// Inclinaison de la maquette du bille-aiguille au taux standard (3°/s).
const TURN_STD_DEG: f32 = 20.0;

/// Angle de l'aiguille du variomètre : 0 à 9 h, montée dans le sens horaire.
fn vsi_angle(fpm: f32) -> f32 {
    let f = (fpm / 2000.0).clamp(-1.0, 1.0);
    (90.0 - f * 160.0).to_radians()
}

/// Régime moteur affiché (tr/min) : ralenti ≈ 650, plein gaz ≈ 2 700 au
/// point fixe (+ un peu avec la vitesse) ; hélice en moulinet moteur arrêté.
pub(crate) fn engine_rpm(power: f32, throttle: f32, kt: f32, on_ground: bool) -> f32 {
    let rpm = if power > 0.05 {
        (650.0 + 2050.0 * throttle) * (0.75 + 0.25 * power) + kt * 3.0
    } else if on_ground {
        0.0
    } else {
        (kt * 12.0).min(1400.0)
    };
    rpm.clamp(0.0, TACH_MAX_RPM)
}

/// Taux de virage (°/s, > 0 à droite) à partir de la rotation de l'avion.
pub(crate) fn turn_rate_deg(s: &fdm::State) -> f32 {
    let w = s.orientation * s.ang_vel; // vitesse de rotation dans le monde (NED)
    w.z.to_degrees() // axe « bas » : > 0 = sens horaire vu du dessus = virage à droite
}

/// Écart d'angle ramené dans [-180, 180[ (degrés).
fn ecart(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

/// Indication d'un récepteur VOR : (écart de l'aiguille ∈ [-1, 1], vers la
/// station ?). `radial` = relèvement de l'avion vu de la station (°),
/// `obs` = route sélectionnée. Pleine échelle ±10°. Aiguille > 0 = la route
/// est à droite (il faut virer à droite pour la rejoindre).
pub(crate) fn indication_vor(radial: f32, obs: f32) -> (f32, bool) {
    let d = ecart(radial - obs);
    if d.abs() <= 90.0 {
        // FROM : avion à droite de la route (radial plus grand) → aiguille à gauche.
        ((-d / 10.0).clamp(-1.0, 1.0), false)
    } else {
        // TO : on regarde la route vers la station.
        ((ecart(d - 180.0) / 10.0).clamp(-1.0, 1.0), true)
    }
}

/// Convertit l'état de vol en angles d'aiguilles et en textes, et calcule la
/// radionavigation (ILS 05 sur NAV 1, VOR de l'aérodrome sur NAV 2).
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_instruments(
    time: Res<Time>,
    sim: Res<Sim>,
    input: Res<FlightInput>,
    clock: Res<crate::world::GameClock>,
    mut av: ResMut<Avionique>,
    mut ils: ResMut<Ils>,
    mut q: Query<(&Needle, &mut Transform, &mut Visibility)>,
    mut bugs: Query<&mut Transform, (With<CapBug>, Without<Needle>)>,
    mut textes: Query<(&Affiche, &mut Text2d, &mut Transform, &mut Visibility), (Without<Needle>, Without<CapBug>)>,
    mut commandes: EventReader<crate::input::SimCommand>,
) {
    use std::f32::consts::TAU;
    let dt = time.delta_secs().min(0.1);
    let s = &sim.0.state;
    let t = &sim.0.telemetry;
    let kt = t.airspeed * 1.943_84;
    // L'altimètre affiche l'altitude INDIQUÉE (selon le calage QNH).
    let alt = (sim.0.indicated_altitude() * 3.280_84).max(0.0);
    let vs = s.vertical_speed() * 196.850_4;
    let hdg = s.heading_deg();
    let power = crate::flight::puissance_moteur(&sim.0);
    // Démarreur : ~250 tr/min ; sinon régime selon puissance, gaz et vitesse.
    let rpm = if t.cranking && !t.engine_running { 250.0 } else { engine_rpm(power, input.throttle, kt, t.on_ground) };
    // Radios alimentées : bus électrique ET master avionique.
    let avio = t.electrical_on && sim.0.avionics_on;
    // Prise Pitot bouchée par le givre sans réchauffage : le badin tombe à zéro.
    // Cache oublié sur le tube Pitot (visite prévol bâclée) : même effet.
    let kt = if (sim.0.ice() > 0.3 && !input.feux.pitot) || av.cache_pitot { 0.0 } else { kt };
    let tourne = power > 0.05 && rpm > 400.0;
    let turn = turn_rate_deg(s);
    let fuel = sim.0.tank_fractions();
    let elec = t.electrical_on;

    if !av.init {
        av.init = true;
        if tourne && !t.on_ground {
            av.huile_t = 185.0;
        }
        av.compas = magnetique(hdg);
        av.vsi = vs;
        av.hdg_prec = hdg;
        av.v_prec = Vec3::new(s.velocity.x, s.velocity.y, s.velocity.z);
        if tourne {
            av.gyro = 1.0;
            av.dg = magnetique(hdg);
            av.horizon = [s.pitch_deg(), s.roll_deg()];
        } else {
            // Avion froid : gyroscopes arrêtés, horizon penché, conservateur
            // sur un cap quelconque (il faudra le recaler après la mise en route).
            av.gyro = 0.0;
            av.dg = (hdg + 37.0).rem_euclid(360.0);
            av.horizon = HORIZON_AU_REPOS;
        }
    }
    for c in commandes.read() {
        match c {
            // Le pilote tourne le bouton du conservateur jusqu'au cap du compas
            // (à faire en palier stabilisé : en virage, le compas ment).
            crate::input::SimCommand::DgSync => av.dg = av.compas,
            crate::input::SimCommand::VacuumFailure => av.panne_vide = !av.panne_vide,
            _ => {}
        }
    }
    // --- Réglages de l'équipage (touches maintenues : 20°/s). ---
    av.obs[1] = (av.obs[1] + 20.0 * dt * input.obs_cmd).rem_euclid(360.0);
    av.cap_bug = (av.cap_bug + 20.0 * dt * input.bug_cmd).rem_euclid(360.0);
    // Variomètre : capsule à fuite calibrée, retard de quelques secondes.
    av.vsi += (vs - av.vsi) * (dt / VSI_TAU_S).min(1.0);
    // Compas : la rose, pendulaire, s'aligne sur la verticale APPARENTE
    // (pesanteur - accélération) ; d'où les erreurs de virage et d'accélération.
    if dt > 0.0 {
        let v = Vec3::new(s.velocity.x, s.velocity.y, s.velocity.z);
        let a = (v - av.v_prec) / dt;
        av.v_prec = v;
        av.acc = av.acc.lerp(a, (dt / 0.3).min(1.0));
    }
    let f = s.forward();
    let b = s.up_dir();
    let cap_lu = cap_compas(Vec3::new(f[0], f[1], f[2]), -Vec3::new(b[0], b[1], b[2]), av.acc);
    let c = av.compas + ecart(cap_lu - av.compas) * (dt * 2.5).min(1.0);
    av.compas = c.rem_euclid(360.0);
    // Huile : la température monte lentement avec la puissance (τ ≈ 2 min),
    // la pression suit le régime (plus forte huile froide).
    // Huile basse : moins d'huile pour évacuer la chaleur, pression plus faible.
    let (chaud, moins_p) = if av.huile_basse { (35.0, 14.0) } else { (0.0, 0.0) };
    let t_cible = if tourne { 140.0 + chaud + 90.0 * input.throttle - 0.15 * kt } else { 86.0 };
    av.huile_t += (t_cible - av.huile_t) * (dt / 120.0).min(1.0);
    let p_cible = if tourne { 25.0 - moins_p + 50.0 * (rpm / 2700.0).min(1.1) + 15.0 * ((180.0 - av.huile_t) / 100.0).clamp(0.0, 1.0) } else { 0.0 };
    av.huile_p += (p_cible - av.huile_p) * (dt * 2.0).min(1.0);
    // Pompe à vide entraînée par le moteur : ~5 inHg dès 1 000 tr/min.
    let depression = 5.0 * ((rpm - 300.0) / 700.0).clamp(0.0, 1.0) + 0.3 * (rpm / 2700.0).min(1.0);
    let depression = if av.panne_vide { 0.0 } else { depression };
    // Gyroscopes : lancés en ~1 min par la dépression, ils ralentissent en
    // plusieurs minutes quand elle disparaît (les instruments « meurent » lentement).
    let cible = ((depression - 2.0) / 2.5).clamp(0.0, 1.0);
    let tau = if cible > av.gyro { GYRO_LANCEMENT_S } else { GYRO_ARRET_S };
    av.gyro += (cible - av.gyro) * (dt / tau).min(1.0);
    // Rigidité : gyroscope lancé, l'instrument suit exactement l'avion ;
    // ralenti, il décroche et précesse.
    let rigidite = (av.gyro / 0.6).clamp(0.0, 1.0).powi(3);
    let (p_vrai, r_vrai) = (s.pitch_deg(), s.roll_deg());
    let k = (dt * 25.0 * rigidite).min(1.0);
    av.horizon[0] += (p_vrai - av.horizon[0]) * k;
    av.horizon[1] += ecart(r_vrai - av.horizon[1]) * k;
    let chute = (dt * 0.05 * (1.0 - rigidite)).min(1.0);
    av.horizon[0] += (HORIZON_AU_REPOS[0] - av.horizon[0]) * chute;
    av.horizon[1] += (HORIZON_AU_REPOS[1] - av.horizon[1]) * chute;
    // Conservateur : suit les rotations de l'avion tant que son gyroscope
    // tourne, et dérive lentement (précession, rotation de la Terre).
    let d_cap = ecart(hdg - av.hdg_prec);
    av.hdg_prec = hdg;
    let derive = DG_DERIVE_DEG_S + 2.0 * (1.0 - rigidite);
    av.dg = (av.dg + d_cap * rigidite + derive * dt * av.gyro.max(0.05)).rem_euclid(360.0);
    // Ampèremètre : charge après démarrage (batterie à refaire), décharge
    // moteur arrêté avec le master, zéro master coupé.
    let amperes = if !sim.0.master_on() {
        0.0
    } else if t.alternator_on {
        2.0 + 40.0 * (1.0 - t.battery).clamp(0.0, 1.0)
    } else {
        -8.0
    };

    // --- ILS piste 05 (FCBB) sur NAV 1 : glide au point de visée, localizer
    // au-delà du seuil 23. ---
    let pos = s.position_arr(); // [nord, est, bas]
    let app = approach05(pos[0], pos[1], s.altitude());
    let d = app.to_td.max(1.0);
    // Déviation verticale : angle réel - pente nominale, pleine échelle ±0,7°.
    let dev_gs = ((app.slope_deg - GS_DEG) / 0.7).clamp(-1.0, 1.0);
    // Déviation latérale : angle vu du localizer, pleine échelle ±2,5°.
    let dev_loc = (app.lat.atan2(app.to_loc.max(1.0)).to_degrees() / 2.5).clamp(-1.0, 1.0);
    // Signal utilisable : devant l'antenne (secteur ±35° autour de l'axe), en portée.
    let devant = app.to_loc > 0.0 && app.lat.atan2(app.to_loc).to_degrees().abs() < 35.0;
    let loc_ok = avio && devant && app.to_loc < 33_000.0;
    let gs_ok = loc_ok && app.to_td > 40.0 && app.to_td < 18_500.0 && !t.on_ground;
    // Le HUD garde son guidage « approche établie » (cap vers la piste).
    let inbound = heading_delta(hdg, rwy_hdg_deg()).abs() < 60.0;
    ils.active = gs_ok && inbound;
    ils.dev_loc = dev_loc;
    ils.dev_gs = dev_gs;
    ils.dist_m = d;

    // --- VOR de l'aérodrome sur NAV 2. ---
    let (dn, de) = (pos[0] - VOR_NE[0], pos[1] - VOR_NE[1]);
    let dist_vor = dn.hypot(de);
    // Radiales magnétiques (comme un vrai VOR) : déclinaison 2° W.
    let radial = magnetique(de.atan2(dn).to_degrees());
    let vor_ok = avio && dist_vor < PORTEE_VOR_M && dist_vor > 150.0;
    let (cdi_vor, vers) = indication_vor(radial, av.obs[1]);

    let scale = DIAL_R - 22.0;
    let h_jeu = clock.hours;
    let ndb = ndb_ne();
    let rlm_ndb = (ndb[1] - pos[1]).atan2(ndb[0] - pos[0]).to_degrees().rem_euclid(360.0);
    av.adf_carte = (av.adf_carte + 20.0 * dt * input.adf_cmd).rem_euclid(360.0);
    let alt_pression_ft = (s.altitude() * 3.280_84).max(0.0);

    for (needle, mut tr, mut _v) in &mut q {
        match needle {
            Needle::Airspeed => {
                tr.rotation = Quat::from_rotation_z(gauge_angle((kt / ASI_MAX_KT).clamp(0.0, 1.0)));
            }
            Needle::AltHundreds => {
                let f = alt.rem_euclid(1000.0) / 1000.0;
                tr.rotation = Quat::from_rotation_z(-f * TAU);
            }
            Needle::AltTenThousands => {
                let f = alt.rem_euclid(100_000.0) / 100_000.0;
                tr.rotation = Quat::from_rotation_z(-f * TAU);
            }
            Needle::AltThousands => {
                let f = alt.rem_euclid(10000.0) / 10000.0;
                tr.rotation = Quat::from_rotation_z(-f * TAU);
            }
            Needle::Vsi => {
                tr.rotation = Quat::from_rotation_z(vsi_angle(av.vsi));
            }
            Needle::Heading => {
                tr.rotation = Quat::from_rotation_z(av.dg.to_radians());
            }
            // Virage à droite → maquette inclinée à droite (sens horaire).
            // Instrument électrique : au repos sans courant.
            Needle::Turn => {
                let a = if elec { (turn / 3.0 * TURN_STD_DEG).clamp(-45.0, 45.0) } else { 0.0 };
                tr.rotation = Quat::from_rotation_z(-a.to_radians());
            }
            // Dérapage : la bille part du côté d'où vient le vent relatif.
            Needle::Ball => {
                tr.translation.x = (t.beta.to_degrees() * 2.5).clamp(-31.0, 31.0);
            }
            Needle::Tach => {
                tr.rotation = Quat::from_rotation_z(gauge_angle(rpm / TACH_MAX_RPM));
            }
            // Jauges électriques : à E sans courant.
            Needle::Fuel(side) => {
                let q = if elec { fuel[*side] } else { 0.0 };
                tr.rotation = Quat::from_rotation_z(demi_angle(*side, q));
            }
            Needle::AdfCard => {
                tr.rotation = Quat::from_rotation_z(av.adf_carte.to_radians());
            }
            // Gisement de la balise (relatif à l'axe de l'avion), lu sur la rose ;
            // sans courant, l'aiguille reste en position « parking » (90°).
            Needle::Adf => {
                let g = if avio { ecart(rlm_ndb - hdg) } else { 90.0 };
                tr.rotation = Quat::from_rotation_z(-g.to_radians());
            }
            Needle::Egt => {
                let f = if tourne { 0.25 + 0.55 * input.throttle } else { 0.0 };
                tr.rotation = Quat::from_rotation_z(demi_angle(0, f));
            }
            Needle::FuelFlow => {
                let gph = if tourne { sim.0.aircraft.fuel_burn_lph * (0.15 + 0.85 * input.throttle) / 3.785 } else { 0.0 };
                tr.rotation = Quat::from_rotation_z(demi_angle(1, gph / 19.0));
            }
            Needle::ObsCard(nav) => {
                tr.rotation = Quat::from_rotation_z(av.obs[*nav].to_radians());
            }
            // L'aiguille montre où est la route : avion à droite de l'axe → aiguille à gauche.
            Needle::Cdi(nav) => {
                let x = match nav {
                    0 if loc_ok => -dev_loc,
                    1 if vor_ok => cdi_vor,
                    _ => 0.0,
                };
                tr.translation.x = x * scale;
            }
            // Avion au-dessus du plan → aiguille vers le bas (il faut descendre).
            Needle::Glide => {
                tr.translation.y = if gs_ok { -dev_gs * scale * 0.6 } else { 0.0 };
            }
            // Dépression (inHg) : échelle 3–7 sur la moitié gauche.
            Needle::Suction => {
                tr.rotation = Quat::from_rotation_z(demi_angle(0, (depression - 3.0) / 4.0));
            }
            Needle::Ammeter => {
                tr.rotation = Quat::from_rotation_z(demi_angle(1, 0.5 + amperes / 120.0));
            }
            Needle::OilTemp => {
                tr.rotation = Quat::from_rotation_z(demi_angle(0, (av.huile_t - OIL_T_MIN) / (OIL_T_MAX - OIL_T_MIN)));
            }
            Needle::OilPress => {
                tr.rotation = Quat::from_rotation_z(demi_angle(1, av.huile_p / OIL_P_MAX));
            }
            // Compas : rose vue de dos, les caps croissent vers la GAUCHE de la
            // ligne de foi (comme sur un vrai compas de C172).
            Needle::CompasTick(k) => {
                let h = (av.compas / 5.0).floor() * 5.0 + *k as f32 * 5.0;
                let x = -ecart(h - av.compas) * COMPAS_PX_PAR_DEG;
                tr.translation.x = COMPAS_CENTRE.x + x;
                let grand = (h.rem_euclid(360.0) % 30.0).abs() < 0.5;
                tr.scale = Vec3::new(1.0, if grand { 2.2 } else { 1.2 }, 1.0);
                *_v = if x.abs() <= COMPAS_TAILLE.x / 2.0 - 4.0 { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
    for mut tr in &mut bugs {
        tr.rotation = Quat::from_rotation_z(-av.cap_bug.to_radians());
    }

    for (aff, mut txt, mut tr, mut v) in &mut textes {
        let (texte, visible) = match aff {
            Affiche::Kollsman => (format!("{:.0}", sim.0.qnh_set()), true),
            Affiche::VersDe(nav) => {
                let ok = if *nav == 0 { loc_ok } else { vor_ok };
                // Un localizer n'a pas de TO/FROM ; le VOR oui.
                let s = if *nav == 1 && ok { if vers { "TO" } else { "FR" } } else { "" };
                (s.to_string(), true)
            }
            Affiche::DrapeauNav(nav) => {
                let ok = if *nav == 0 { loc_ok } else { vor_ok };
                ("NAV".to_string(), !ok)
            }
            Affiche::Chrono => {
                let m = (h_jeu * 60.0) as i32;
                (format!("{:02}:{:02}", (m / 60) % 24, m % 60), true)
            }
            Affiche::Radio(i) => {
                let txt = match i {
                    // COM 1 / COM 2 : fréquences du terrain (actif / attente).
                    0 => { let o = crate::radio::organisme(); format!("{:.2} {:.2}  110.30 113.10", o.tour, o.sol) }
                    1 => { let o = crate::radio::organisme(); format!("{:.2} {:.2}  113.10 110.30", o.sol, o.tour) }
                    2 => "ADF  345      FRQ  278".to_string(),
                    3 => format!("ALT  FL{:03}    7000", (alt_pression_ft / 100.0).round() as i32),
                    _ => "AP   OFF".to_string(),
                };
                (txt, avio)
            }
            Affiche::CompasChiffre(k) => {
                let h = ((av.compas / 30.0).round() + *k as f32) * 30.0;
                let x = -ecart(h - av.compas) * COMPAS_PX_PAR_DEG;
                tr.translation.x = COMPAS_CENTRE.x + x;
                let nom = match h.rem_euclid(360.0).round() as i32 {
                    0 | 360 => "N".to_string(),
                    90 => "E".to_string(),
                    180 => "S".to_string(),
                    270 => "W".to_string(),
                    a => (a / 10).to_string(),
                };
                (nom, x.abs() <= COMPAS_TAILLE.x / 2.0 - 10.0)
            }
        };
        if txt.0 != texte {
            txt.0 = texte;
        }
        v.set_if_neq(if visible { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Échelle de la bande du compas (px par degré) : ±25° visibles.
const COMPAS_PX_PAR_DEG: f32 = 2.0;

/// Constante de temps du variomètre (s).
const VSI_TAU_S: f32 = 1.8;
/// Dérive du conservateur de cap, gyroscope à pleine vitesse (°/s) : ~3° en
/// 15 min, d'où le recalage sur le compas tous les quarts d'heure.
const DG_DERIVE_DEG_S: f32 = 3.0 / 900.0;
/// Lancement et ralentissement des gyroscopes (s).
const GYRO_LANCEMENT_S: f32 = 20.0;
const GYRO_ARRET_S: f32 = 150.0;
/// Horizon d'un gyroscope arrêté : penché sur le côté, maquette basse.
const HORIZON_AU_REPOS: [f32; 2] = [-8.0, 22.0];
/// Inclinaison magnétique à Brazzaville (FCBB) : ~ -28° (champ remontant,
/// hémisphère magnétique sud : erreurs du compas inversées et modérées).
pub(crate) const INCLINAISON_MAG_DEG: f32 = -28.0;
/// Débattement de la rose dans sa cuve (°).
const COMPAS_INCLINAISON_MAX: f32 = 18.0;

/// Cap lu sur un compas à rose pendulaire : la rose se couche sur la
/// verticale apparente (pesanteur - accélération), limitée par sa cuve, et
/// indique la composante du champ magnétique dans son plan.
/// `nez`, `bas_avion` : axes de l'avion ; `acc` : accélération (NED, m/s²).
pub(crate) fn cap_compas_dip(nez: Vec3, bas_avion: Vec3, acc: Vec3, inclinaison_deg: f32) -> f32 {
    let g = Vec3::new(0.0, 0.0, 9.81);
    let mut n = (g - acc).normalize_or(Vec3::Z);
    // Rose en butée : pas plus de 18° hors de l'axe de la cuve.
    let ang = n.angle_between(bas_avion);
    let max = COMPAS_INCLINAISON_MAX.to_radians();
    if ang > max {
        let axe = bas_avion.cross(n).normalize_or(Vec3::X);
        n = Quat::from_axis_angle(axe, max) * bas_avion;
    }
    let i = inclinaison_deg.to_radians();
    let b = Vec3::new(i.cos(), 0.0, i.sin());
    let bp = b - b.dot(n) * n;
    let xp = nez - nez.dot(n) * n;
    n.dot(bp.cross(xp)).atan2(bp.dot(xp)).to_degrees().rem_euclid(360.0)
}

/// Cap magnétique lu au compas : déclinaison de Brazzaville (2° W) comprise.
fn cap_compas(nez: Vec3, bas_avion: Vec3, acc: Vec3) -> f32 {
    (cap_compas_dip(nez, bas_avion, acc, INCLINAISON_MAG_DEG) - crate::plan_vol::DECLINAISON_DEG).rem_euclid(360.0)
}

/// Cap vrai → cap magnétique (déclinaison 2° W : on ajoute 2°).
pub(crate) fn magnetique(vrai: f32) -> f32 {
    (vrai - crate::plan_vol::DECLINAISON_DEG).rem_euclid(360.0)
}

/// Trait de l'échelle de tangage de l'horizon (`deg` au-dessus de l'horizon ;
/// `demi` = demi-largeur en px, 0 pour la ligne d'horizon qui va d'un bord à l'autre).
#[derive(Component)]
pub(crate) struct LigneTangage {
    deg: f32,
    demi: f32,
}

/// Échelle d'inclinaison de l'horizon (tourne avec le roulis).
#[derive(Component)]
pub(crate) struct EchelleInclinaison;

/// Pixels par degré de tangage sur l'horizon artificiel.
const PX_PAR_DEG_TANGAGE: f32 = 2.0;

/// Position (centre) et demi-largeur visible d'un trait de tangage, ou `None`
/// s'il sort de la fenêtre de l'instrument.
fn trait_tangage(deg: f32, demi: f32, pitch: f32, roll_deg: f32) -> Option<(Vec2, f32)> {
    let r = roll_deg.to_radians();
    let n = Vec2::new(-r.sin(), r.cos());
    let d = ((deg - pitch) * PX_PAR_DEG_TANGAGE).clamp(-DIAL_R * 2.0, DIAL_R * 2.0);
    let limite = DIAL_R - 9.0;
    if demi == 0.0 {
        // Ligne d'horizon : même butée que les moitiés ciel / sol.
        let d = (-pitch * PX_PAR_DEG_TANGAGE).clamp(-DIAL_R * 0.9, DIAL_R * 0.9);
        return Some((n * d, (DIAL_R * DIAL_R - d * d).max(0.0).sqrt()));
    }
    // Trait entièrement dans la fenêtre, à l'écart de l'échelle d'inclinaison.
    (d.hypot(demi) < limite - 8.0).then_some((n * d, demi))
}

/// Moitié de l'horizon artificiel : `true` = ciel, `false` = sol.
#[derive(Component)]
pub(crate) struct AttitudeHalf(bool);

/// Forme ciel (ou sol) de l'horizon artificiel : le disque du cadran coupé par
/// la ligne d'horizon, décalée par l'assiette et tournée par l'inclinaison.
fn attitude_half(pitch_deg: f32, roll_deg: f32, sky: bool) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    use bevy::render::render_asset::RenderAssetUsages;
    const N: usize = 72;
    let r = DIAL_R;
    // Normale de la ligne d'horizon (côté ciel) et point de passage. En
    // virage à droite (roll > 0), le monde tourne dans le sens inverse des
    // aiguilles d'une montre vu du pilote : le ciel passe en haut à GAUCHE.
    let roll = roll_deg.to_radians();
    let n = Vec2::new(-roll.sin(), roll.cos());
    let c = n * (-pitch_deg * 2.0).clamp(-r * 0.9, r * 0.9);
    let side = |p: Vec2| (p - c).dot(n) * if sky { 1.0 } else { -1.0 };

    // Découpe du polygone du cercle par le demi-plan (Sutherland–Hodgman).
    let circle: Vec<Vec2> = (0..N)
        .map(|i| {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            Vec2::new(a.cos(), a.sin()) * r
        })
        .collect();
    let mut poly = Vec::with_capacity(N + 2);
    for i in 0..N {
        let (a, b) = (circle[i], circle[(i + 1) % N]);
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            poly.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            poly.push(a + (b - a) * t);
        }
    }
    let positions: Vec<[f32; 3]> = poly.iter().map(|p| [p.x, p.y, 0.0]).collect();
    let mut indices = Vec::new();
    for i in 1..poly.len().saturating_sub(1) {
        indices.extend_from_slice(&[0u32, i as u32, i as u32 + 1]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    let uvs = vec![[0.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// Recalcule les formes ciel/sol selon l'assiette et l'inclinaison.
pub(crate) fn update_attitude(
    av: Res<Avionique>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<(&AttitudeHalf, &Mesh2d)>,
    mut lignes: Query<(&LigneTangage, &mut Transform, &mut Visibility), Without<EchelleInclinaison>>,
    mut echelle: Query<&mut Transform, With<EchelleInclinaison>>,
) {
    let [pitch, roll] = av.horizon;
    for (half, mesh) in &q {
        if let Some(m) = meshes.get_mut(&mesh.0) {
            *m = attitude_half(pitch, roll, half.0);
        }
    }
    let rot = Quat::from_rotation_z(roll.to_radians());
    for (l, mut tr, mut vis) in &mut lignes {
        match trait_tangage(l.deg, l.demi, pitch, roll) {
            Some((c, demi)) => {
                tr.translation.x = c.x;
                tr.translation.y = c.y;
                tr.rotation = rot;
                tr.scale.x = 2.0 * demi;
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for mut tr in &mut echelle {
        tr.rotation = rot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn centroid_x(m: &Mesh) -> f32 {
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("positions")
        };
        p.iter().map(|v| v[0]).sum::<f32>() / p.len() as f32
    }

    #[test]
    fn compte_tours_ralenti_plein_gaz_moulinet() {
        assert!((engine_rpm(1.0, 0.0, 0.0, true) - 650.0).abs() < 1.0);
        let plein = engine_rpm(1.0, 1.0, 0.0, true);
        assert!((2600.0..2800.0).contains(&plein), "{plein}");
        assert_eq!(engine_rpm(0.0, 1.0, 0.0, true), 0.0); // moteur arrêté au sol
        assert!(engine_rpm(0.0, 0.0, 80.0, false) > 500.0); // moulinet en vol
    }

    #[test]
    fn taux_de_virage_positif_a_droite() {
        let mut s = fdm::State::level_flight(1000.0, 50.0);
        s.ang_vel = bevy::math::Vec3::new(0.0, 0.0, 3.0_f32.to_radians()); // lacet à droite
        assert!((turn_rate_deg(&s) - 3.0).abs() < 1e-3);
    }

    #[test]
    fn vor_vers_et_depuis() {
        // Sur le radial 090 avec OBS 090 : FROM, centré.
        assert_eq!(indication_vor(90.0, 90.0), (0.0, false));
        // Radial 095, OBS 090 (FROM) : avion à droite de la route → aiguille à gauche.
        assert!(indication_vor(95.0, 90.0).0 < 0.0);
        // Au sud de la station (radial 180), OBS 000 : TO, centré.
        let (x, vers) = indication_vor(180.0, 0.0);
        assert!(vers && x.abs() < 1e-4);
        // Radial 190 (un peu à l'ouest), OBS 000 TO : route à droite → aiguille à droite.
        assert!(indication_vor(190.0, 0.0).0 > 0.0);
        // Pleine échelle à 10°.
        assert_eq!(indication_vor(120.0, 90.0).0, -1.0);
    }

    #[test]
    fn jauges_doubles_symetriques() {
        // Gauche : bas à gauche à 0, haut à gauche à 1 ; droite : symétrique.
        assert!(dir(demi_angle(0, 0.0)).x < 0.0 && dir(demi_angle(0, 0.0)).y < 0.0);
        assert!(dir(demi_angle(0, 1.0)).x < 0.0 && dir(demi_angle(0, 1.0)).y > 0.0);
        assert!((dir(demi_angle(1, 0.5)) - Vec2::new(1.0, 0.0)).length() < 1e-5);
    }

    #[test]
    fn instruments_dans_le_tableau() {
        // Aucun cadran ne déborde de la zone affichée sur le tableau.
        let (w, h) = (PANEL_W / 2.0, PANEL_H / 2.0);
        let r = DIAL_R + 6.0;
        for (x, y) in [(X6[0], Y_HAUT), (X6[2], Y_TACH), (NAV_X, NAV_Y[0]), (NAV_X, ADF_Y)] {
            assert!(x.abs() + r <= w && y.abs() + r <= h, "{x} {y}");
        }
        assert!(MOTEUR_X[0].abs() + R_DOUBLE + 4.0 <= w);
        // Les boutons ne touchent aucune lunette.
        for (b, _) in boutons() {
            for (c, r) in cadrans() {
                assert!(b.distance(c) >= r + 6.0 + 9.0 - 2.0, "bouton {b} / cadran {c}");
            }
        }
        // Les lunettes 3D (face + 6 px) ne se chevauchent pas.
        let c = cadrans();
        assert_eq!(c.len(), 15);
        for (i, (a, ra)) in c.iter().enumerate() {
            for (b, rb) in &c[i + 1..] {
                assert!(a.distance(*b) >= ra + rb + 12.0, "{a} / {b}");
            }
        }
    }

    /// Cap du compas pour un avion incliné de `bank`° à droite, au cap `cap`°,
    /// en virage coordonné (verticale apparente = axe de l'avion).
    fn compas_en_virage(cap: f32, bank: f32, dip: f32) -> f32 {
        let q = Quat::from_rotation_z(cap.to_radians()) * Quat::from_rotation_x(bank.to_radians());
        let nez = q * Vec3::X;
        let bas = q * Vec3::Z;
        // Accélération centripète telle que g - a soit dans l'axe de l'avion.
        let acc = Vec3::new(0.0, 0.0, 9.81) - bas * (9.81 / bank.to_radians().cos());
        cap_compas_dip(nez, bas, acc, dip)
    }

    #[test]
    fn compas_juste_en_palier() {
        for cap in [0.0, 45.0, 90.0, 200.0, 315.0] {
            let c = compas_en_virage(cap, 0.0, 65.0);
            assert!(ecart(c - cap).abs() < 0.1, "{cap} -> {c}");
        }
    }

    #[test]
    fn compas_erreur_de_virage_au_nord() {
        // Hémisphère nord : virage à droite au cap nord, le compas part d'abord
        // à GAUCHE (« retard au nord ») ; au cap sud, il anticipe.
        let c = compas_en_virage(0.0, 15.0, 65.0);
        assert!(ecart(c) < -5.0, "nord : {c}");
        let c = compas_en_virage(180.0, 15.0, 65.0);
        assert!(ecart(c - 180.0) > 5.0, "sud : {c}");
        // Hémisphère sud (Brazzaville) : c'est l'inverse, en plus faible.
        let c = compas_en_virage(0.0, 15.0, INCLINAISON_MAG_DEG);
        assert!(ecart(c) > 0.5, "nord, hémisphère sud : {c}");
    }

    #[test]
    fn compas_erreur_d_acceleration_cap_est() {
        // Hémisphère nord, cap est, accélération : le compas indique un virage vers le nord.
        let a = Vec3::new(0.0, 1.5, 0.0);
        let c = cap_compas_dip(Vec3::Y, Vec3::Z, a, 65.0);
        assert!(ecart(c - 90.0) < -2.0, "{c}");
    }

    #[test]
    fn echelle_de_tangage_suit_l_assiette() {
        // À plat : le trait +10° est 20 px au-dessus du centre.
        let (c, demi) = trait_tangage(10.0, 17.0, 0.0, 0.0).unwrap();
        assert!((c - Vec2::new(0.0, 20.0)).length() < 1e-4 && demi == 17.0);
        // Nez haut de 10° : il passe au centre ; le trait −20° sort de la fenêtre.
        let (c, _) = trait_tangage(10.0, 17.0, 10.0, 0.0).unwrap();
        assert!(c.length() < 1e-4);
        assert!(trait_tangage(-20.0, 17.0, 15.0, 0.0).is_none());
        // Incliné à droite de 90° : « au-dessus de l'horizon » pointe à gauche.
        let (c, _) = trait_tangage(10.0, 17.0, 0.0, 90.0).unwrap();
        assert!((c - Vec2::new(-20.0, 0.0)).length() < 1e-3);
        // La ligne d'horizon reste dans le cadran et le traverse.
        let (c, demi) = trait_tangage(0.0, 0.0, 80.0, 0.0).unwrap();
        assert!(c.length() <= DIAL_R * 0.9 + 1e-3 && demi > 0.0);
    }

    #[test]
    fn variometre_zero_a_neuf_heures() {
        // 0 ft/min : aiguille horizontale vers la gauche ; montée = sens horaire.
        assert!((dir(vsi_angle(0.0)) - Vec2::new(-1.0, 0.0)).length() < 1e-5);
        assert!(dir(vsi_angle(1000.0)).y > 0.9);
    }

    #[test]
    fn virage_a_droite_ciel_en_haut_a_gauche() {
        let sky = attitude_half(0.0, 30.0, true);
        assert!(centroid_x(&sky) < -1.0, "ciel côté gauche : {}", centroid_x(&sky));
        let ground = attitude_half(0.0, 30.0, false);
        assert!(centroid_x(&ground) > 1.0);
    }
}
