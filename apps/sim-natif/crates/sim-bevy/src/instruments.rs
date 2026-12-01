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

pub(crate) mod dessin;
mod faces;
use dessin::Toile;
#[cfg(test)]
use dessin::dir;
use faces::{demi_phi, rpm_phi, CDI_L, ECHELLE_CDI, TURN_STD_DEG};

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
pub(crate) const PANEL_SCALE: f32 = 3.0;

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
    /// Aiguilles affichées (amorties) : vitesse (kt), altitude (ft),
    /// régime, carburant G/D (fraction), inclinaison de la maquette du
    /// coordinateur (°), CDI (unités), glide (unités).
    aff_kt: f32,
    aff_alt: f32,
    aff_rpm: f32,
    aff_carbu: [f32; 2],
    aff_turn: f32,
    cdi: [f32; 2],
    glide: f32,
    /// Bille du coordinateur : position (unités) et vitesse.
    bille: [f32; 2],
    /// Gyroscope électrique du coordinateur (0 … 1).
    gyro_tc: f32,
    /// Erreur de l'horizon due aux accélérations (°, nez haut > 0), résorbée
    /// lentement par le mécanisme d'érection.
    erreur_ai: f32,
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
            aff_kt: 0.0,
            aff_alt: 0.0,
            aff_rpm: 0.0,
            aff_carbu: [0.0; 2],
            aff_turn: 0.0,
            cdi: [0.0; 2],
            glide: 0.0,
            bille: [0.0; 2],
            gyro_tc: 0.0,
            erreur_ai: 0.0,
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

/// Caméra 2D des instruments (désactivée quand le bus électrique est coupé).
#[derive(Component)]
pub(crate) struct InstrumentCam;

/// Ombre portée d'une aiguille : même mouvement que l'aiguille, décalée
/// (lumière venant du haut, aiguille à ~3 mm de la face).
#[derive(Component, Clone, Copy)]
pub(crate) struct Ombre(Vec2);
const OMBRE: Vec2 = Vec2::new(1.4, -2.0);

/// Fenêtres défilantes (`Sprite::rect`) : tambour de calage, bande du compas.
#[derive(Component, Clone, Copy)]
pub(crate) enum Fenetre {
    Kollsman,
    Compas,
}

/// Afficheurs repeints quand leur texte change : montre, radios.
#[derive(Component)]
pub(crate) struct Ecran {
    quoi: QuelEcran,
    dernier: String,
}
#[derive(Clone, Copy, PartialEq)]
enum QuelEcran {
    Chrono,
    Radio(usize),
}

/// Drapeaux des indicateurs de navigation.
#[derive(Component, Clone, Copy)]
pub(crate) enum Drapeau {
    Vers(usize),
    De(usize),
    Nav(usize),
    Gs,
}

/// Sphère de l'horizon (disque à UV recalculées) et couronne d'inclinaison.
#[derive(Component)]
pub(crate) struct Sphere;
#[derive(Component)]
pub(crate) struct Couronne;

/// Rayon du disque de la sphère visible (sous la couronne).
const R_SPHERE: f32 = DIAL_R * 0.81;
/// Sommets du bord du disque de la sphère.
const N_SPHERE: usize = 96;

/// Heures de fonctionnement affichées par le compteur du compte-tours.
const HEURES_MOTEUR: f32 = 1843.7;

/// Pose un sprite peint (toile carrée de demi-côté `demi` ou rectangle).
fn sprite(img: &Handle<Image>, taille: Vec2) -> Sprite {
    Sprite { image: img.clone(), custom_size: Some(taille), ..default() }
}

pub(crate) fn setup_instruments(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
    panel_img: Res<PanelImage>,
) {
    use faces::*;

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
    let inter = fonts.add(Font::try_from_bytes(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").to_vec()).expect("police Inter"));

    // Toutes les peintures sont faites ici, une fois (≈ 0,2 s en release).
    let mut img = |t: Toile| images.add(t.image());
    let carre = |d: f32| Vec2::splat(2.0 * d);

    // Textures partagées.
    let i_aig = img(aiguille(R - 6.0, 5.0, 14.0, BLANC, 6.0));
    let i_aig_o = img(ombre_aiguille(R - 6.0, 5.0, 14.0));
    let d_aig = R - 6.0 + 2.0;
    let d_aig_o = R - 6.0 + 4.0;
    let i_face = img(face(R, DEMI));
    let i_rose_nav = img(rose(R, R - 12.0, R - 25.0, R - 17.0, 9.5));
    let i_index_cdi = img(index_cdi());

    // Racine d'un cadran (z = 1) ; les couches sont ses enfants.
    let racine = |commands: &mut Commands, x: f32, y: f32| commands.spawn((Transform::from_xyz(x, STRIP_Y + y, 1.0), Visibility::default(), layer.clone())).id();
    // Aiguille tournante et son ombre.
    let aiguille_et_ombre = |p: &mut ChildBuilder, aig: &Handle<Image>, d: f32, ombre: &Handle<Image>, d_o: f32, z: f32, n: Needle| {
        p.spawn((sprite(ombre, carre(d_o)), Transform::from_translation(OMBRE.extend(z - 0.05)), n, Ombre(OMBRE), layer.clone()));
        p.spawn((sprite(aig, carre(d)), Transform::from_xyz(0.0, 0.0, z), n, layer.clone()));
    };
    // Titre en français sous le cadran (aide de l'élève), assez bas pour ne
    // pas être caché par la lunette 3D.
    let titre = |p: &mut ChildBuilder, txt: &str| {
        p.spawn((Text2d::new(txt), TextFont { font: inter.clone(), font_size: 10.5, ..default() }, TextColor(Color::srgb(0.07, 0.07, 0.08)), Transform::from_xyz(0.0, -DIAL_R - 25.0, 8.0), layer.clone()));
    };

    // ---- Anémomètre. ----
    let i = img(anemometre());
    let e = racine(&mut commands, X6[0], Y_HAUT);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i, carre(DEMI)), Transform::default(), layer.clone()));
        aiguille_et_ombre(p, &i_aig, d_aig, &i_aig_o, d_aig_o, 5.0, Needle::Airspeed);
        titre(p, "VITESSE kt");
    });

    // ---- Horizon artificiel. ----
    let i_sphere = img(sphere_horizon());
    let i_cour = img(couronne_horizon());
    let i_fixe = img(fixe_horizon());
    let m_sphere = meshes.add(disque_sphere(0.0, 0.0));
    let mat_sphere = mats.add(ColorMaterial { color: Color::WHITE, texture: Some(i_sphere) , ..default() });
    let e = racine(&mut commands, X6[1], Y_HAUT);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i_face, carre(DEMI)), Transform::default(), layer.clone()));
        p.spawn((Mesh2d(m_sphere), MeshMaterial2d(mat_sphere), Transform::from_xyz(0.0, 0.0, 1.0), Sphere, layer.clone()));
        p.spawn((sprite(&i_cour, carre(R)), Transform::from_xyz(0.0, 0.0, 2.0), Couronne, layer.clone()));
        p.spawn((sprite(&i_fixe, carre(R)), Transform::from_xyz(0.0, 0.0, 3.0), layer.clone()));
        titre(p, "HORIZON");
    });

    // ---- Altimètre. ----
    let i = img(altimetre());
    let tambour = tambour_kollsman();
    let tambour_px = Vec2::new(tambour.w as f32, tambour.h as f32);
    let i_tambour = img(tambour);
    let i_vitre_k = img(vitre_kollsman());
    let i_dixm = img(aiguille_dixmille());
    let i_mille = img(aiguille_mille());
    let e = racine(&mut commands, X6[2], Y_HAUT);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i, carre(DEMI)), Transform::default(), layer.clone()));
        let mut s = sprite(&i_tambour, 2.0 * KOLLSMAN_DEMI);
        s.rect = Some(Rect::from_corners(Vec2::ZERO, tambour_px));
        p.spawn((s, Transform::from_translation(KOLLSMAN_C.extend(0.5)), Fenetre::Kollsman, layer.clone()));
        p.spawn((sprite(&i_vitre_k, 2.0 * KOLLSMAN_DEMI), Transform::from_translation(KOLLSMAN_C.extend(0.6)), layer.clone()));
        p.spawn((sprite(&i_dixm, carre(R)), Transform::from_xyz(0.0, 0.0, 4.0), Needle::AltTenThousands, layer.clone()));
        p.spawn((sprite(&i_mille, carre(R)), Transform::from_translation(OMBRE.extend(4.4)), Needle::AltThousands, Ombre(OMBRE), layer.clone()))
            .insert(Sprite { color: Color::srgba(0.0, 0.0, 0.0, 0.35), ..sprite(&i_mille, carre(R)) });
        p.spawn((sprite(&i_mille, carre(R)), Transform::from_xyz(0.0, 0.0, 4.5), Needle::AltThousands, layer.clone()));
        aiguille_et_ombre(p, &i_aig, d_aig, &i_aig_o, d_aig_o, 5.0, Needle::AltHundreds);
        titre(p, "ALTITUDE ft");
    });

    // ---- Coordinateur de virage. ----
    let i = img(coordinateur());
    let i_bille = img(bille());
    let i_reflet = img(reflet_tube());
    let i_maq = img(maquette_virage());
    let e = racine(&mut commands, X6[0], Y_BAS);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i, carre(DEMI)), Transform::default(), layer.clone()));
        p.spawn((sprite(&i_bille, carre(7.0)), Transform::from_xyz(0.0, tube_y(0.0), 1.0), Needle::Ball, layer.clone()));
        p.spawn((sprite(&i_reflet, carre(DEMI)), Transform::from_xyz(0.0, 0.0, 1.5), layer.clone()));
        p.spawn((sprite(&i_maq, carre(R - 6.0)), Transform::from_translation((Vec2::new(0.0, 8.0) + OMBRE).extend(2.9)), Needle::Turn, Ombre(OMBRE), layer.clone()))
            .insert(Sprite { color: Color::srgba(0.0, 0.0, 0.0, 0.4), ..sprite(&i_maq, carre(R - 6.0)) });
        p.spawn((sprite(&i_maq, carre(R - 6.0)), Transform::from_xyz(0.0, 8.0, 3.0), Needle::Turn, layer.clone()));
        titre(p, "VIRAGE");
    });

    // ---- Conservateur de cap. ----
    let i_rose_dg = img(rose(R, R - 13.0, R - 31.0, R - 21.0, 12.0));
    let i_fixe = img(fixe_conservateur());
    let i_bug = img(repere_cap());
    let e = racine(&mut commands, X6[1], Y_BAS);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i_face, carre(DEMI)), Transform::default(), layer.clone()));
        p.spawn((sprite(&i_rose_dg, carre(R)), Transform::from_xyz(0.0, 0.0, 1.0), Needle::Heading, layer.clone()));
        p.spawn((sprite(&i_bug, carre(R)), Transform::from_xyz(0.0, 0.0, 1.5), CapBug, layer.clone()));
        p.spawn((sprite(&i_fixe, carre(R)), Transform::from_xyz(0.0, 0.0, 3.0), layer.clone()));
        titre(p, "CAP");
    });

    // ---- Variomètre. ----
    let i = img(variometre());
    let e = racine(&mut commands, X6[2], Y_BAS);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i, carre(DEMI)), Transform::default(), layer.clone()));
        aiguille_et_ombre(p, &i_aig, d_aig, &i_aig_o, d_aig_o, 5.0, Needle::Vsi);
        titre(p, "VARIO x100 ft/min");
    });

    // ---- Compte-tours. ----
    let i = img(compte_tours(HEURES_MOTEUR));
    let e = racine(&mut commands, X6[2], Y_TACH);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i, carre(DEMI)), Transform::default(), layer.clone()));
        aiguille_et_ombre(p, &i_aig, d_aig, &i_aig_o, d_aig_o, 5.0, Needle::Tach);
    });

    // ---- NAV 1 (VOR/ILS avec glide) et NAV 2 (VOR). ----
    let i_cdi = img(aiguille_cdi());
    let i_cdi_o = img(ombre_cdi());
    let d_cdi = 2.0 * CDI_L + 2.0;
    let i_nav = img(drapeau("NAV", 22.0, 9.0));
    let i_gs = img(drapeau("GS", 16.0, 8.0));
    let i_to = img(drapeau_vers_de(true));
    let i_fr = img(drapeau_vers_de(false));
    for nav in 0..2 {
        let i = img(fond_cdi(nav == 0));
        let e = racine(&mut commands, NAV_X, NAV_Y[nav]);
        commands.entity(e).with_children(|p| {
            p.spawn((sprite(&i, carre(DEMI)), Transform::default(), layer.clone()));
            p.spawn((sprite(&i_rose_nav, carre(R)), Transform::from_xyz(0.0, 0.0, 1.0), Needle::ObsCard(nav), layer.clone()));
            p.spawn((sprite(&i_index_cdi, carre(R)), Transform::from_xyz(0.0, 0.0, 1.5), layer.clone()));
            p.spawn((sprite(&i_to, Vec2::new(18.0, 14.0)), Transform::from_xyz(20.0, 17.0, 2.0), Drapeau::Vers(nav), layer.clone()));
            p.spawn((sprite(&i_fr, Vec2::new(18.0, 14.0)), Transform::from_xyz(20.0, -17.0, 2.0), Drapeau::De(nav), layer.clone()));
            p.spawn((sprite(&i_nav, Vec2::new(22.0, 9.0)), Transform::from_xyz(-20.0, 17.0, 2.1), Drapeau::Nav(nav), layer.clone()));
            if nav == 0 {
                p.spawn((sprite(&i_gs, Vec2::new(16.0, 8.0)), Transform::from_xyz(26.0, -30.0, 2.1), Drapeau::Gs, layer.clone()));
            }
            // Aiguille de route (verticale) et de glide (horizontale, NAV 1).
            p.spawn((sprite(&i_cdi_o, carre(d_cdi)), Transform::from_translation(Vec2::new(0.0, CDI_L).extend(4.9) + OMBRE.extend(0.0)), Needle::Cdi(nav), Ombre(OMBRE), layer.clone()));
            p.spawn((sprite(&i_cdi, carre(d_cdi)), Transform::from_xyz(0.0, CDI_L, 5.0), Needle::Cdi(nav), layer.clone()));
            if nav == 0 {
                let quart = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                p.spawn((sprite(&i_cdi_o, carre(d_cdi)), Transform::from_translation(Vec2::new(-CDI_L, 0.0).extend(5.4) + OMBRE.extend(0.0)).with_rotation(quart), Needle::Glide, Ombre(OMBRE), layer.clone()));
                p.spawn((sprite(&i_cdi, carre(d_cdi)), Transform::from_xyz(-CDI_L, 0.0, 5.5).with_rotation(quart), Needle::Glide, layer.clone()));
            }
            titre(p, if nav == 0 { "NAV 1 · ILS 05" } else { "NAV 2 · VOR" });
        });
    }

    // ---- ADF. ----
    let i = img(fond_adf());
    let i_fixe = img(fixe_adf());
    let i_adf = img(aiguille_adf());
    let e = racine(&mut commands, NAV_X, ADF_Y);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i, carre(DEMI)), Transform::default(), layer.clone()));
        p.spawn((sprite(&i_rose_nav, carre(R)), Transform::from_xyz(0.0, 0.0, 1.0), Needle::AdfCard, layer.clone()));
        p.spawn((sprite(&i_index_cdi, carre(R)), Transform::from_xyz(0.0, 0.0, 1.5), layer.clone()));
        p.spawn((sprite(&i_fixe, carre(R)), Transform::from_xyz(0.0, 0.0, 1.6), layer.clone()));
        p.spawn((sprite(&i_adf, carre(R)), Transform::from_translation(OMBRE.extend(4.9)), Needle::Adf, Ombre(OMBRE), layer.clone()))
            .insert(Sprite { color: Color::srgba(0.0, 0.0, 0.0, 0.4), ..sprite(&i_adf, carre(R)) });
        p.spawn((sprite(&i_adf, carre(R)), Transform::from_xyz(0.0, 0.0, 5.0), Needle::Adf, layer.clone()));
        titre(p, "ADF");
    });

    // ---- Jauges moteur doubles (C172S). ----
    let rd = R_DOUBLE;
    let ft = |f: f32| (f - OIL_T_MIN) / (OIL_T_MAX - OIL_T_MIN);
    let fp = |p: f32| p / OIL_P_MAX;
    let carbu = |titre| DemiEchelle { zones: vec![(0.0, 0.05, ROUGE)], n: 6, chiffres: vec![(0.0, "0"), (0.5, "12"), (1.0, "24")], titre };
    let jauges: [(Vec2, &str, &str, DemiEchelle, DemiEchelle, Needle, Needle); 4] = [
        (Vec2::new(MOTEUR_X[0], MOTEUR_Y[0]), "FUEL QTY", "U.S. GAL", carbu("L"), carbu("R"), Needle::Fuel(0), Needle::Fuel(1)),
        (
            Vec2::new(MOTEUR_X[1], MOTEUR_Y[0]),
            "",
            "",
            DemiEchelle { zones: vec![], n: 8, chiffres: vec![], titre: "EGT" },
            DemiEchelle { zones: vec![(0.0, 12.0 / FF_MAX_GPH, VERT)], n: 4, chiffres: vec![(0.0, "0"), (0.5, "10"), (1.0, "20")], titre: "GPH" },
            Needle::Egt,
            Needle::FuelFlow,
        ),
        (
            Vec2::new(MOTEUR_X[0], MOTEUR_Y[1]),
            "OIL TEMP",
            "OIL PRESS",
            DemiEchelle { zones: vec![(ft(100.0), ft(245.0), VERT), (ft(245.0), 1.0, ROUGE)], n: 7, chiffres: vec![(ft(100.0), "100"), (ft(245.0), "245")], titre: "°F" },
            DemiEchelle { zones: vec![(0.0, fp(20.0), ROUGE), (fp(50.0), fp(90.0), VERT), (fp(112.0), 1.0, ROUGE)], n: 5, chiffres: vec![(0.0, "0"), (1.0, "115")], titre: "PSI" },
            Needle::OilTemp,
            Needle::OilPress,
        ),
        (
            Vec2::new(MOTEUR_X[1], MOTEUR_Y[1]),
            "SUCTION",
            "AMPS",
            DemiEchelle { zones: vec![(0.375, 0.625, VERT)], n: 4, chiffres: vec![(0.0, "3"), (1.0, "7")], titre: "IN HG" },
            DemiEchelle { zones: vec![], n: 4, chiffres: vec![(0.0, "-"), (0.5, "0"), (1.0, "+")], titre: "AMP" },
            Needle::Suction,
            Needle::Ammeter,
        ),
    ];
    let i_aj = img(aiguille_jauge(rd));
    let i_moyeu = img(moyeu_jauge(rd));
    for (pos, haut, bas, g, d, ng, nd) in jauges {
        let i = img(jauge_double(rd, haut, bas, &g, &d));
        let e = racine(&mut commands, pos.x, pos.y);
        commands.entity(e).with_children(|p| {
            p.spawn((sprite(&i, carre(rd + 5.0)), Transform::default(), layer.clone()));
            for n in [ng, nd] {
                p.spawn((sprite(&i_aj, carre(rd)), Transform::from_translation(OMBRE.extend(4.9)), n, Ombre(OMBRE), layer.clone()))
                    .insert(Sprite { color: Color::srgba(0.0, 0.0, 0.0, 0.4), ..sprite(&i_aj, carre(rd)) });
                p.spawn((sprite(&i_aj, carre(rd)), Transform::from_xyz(0.0, 0.0, 5.0), n, layer.clone()));
            }
            p.spawn((sprite(&i_moyeu, carre(rd)), Transform::from_xyz(0.0, 0.0, 6.0), layer.clone()));
        });
    }

    // ---- Montre numérique (heure du jeu). ----
    let i = img(montre(R_CHRONO));
    let i_lcd = img(lcd_montre("00:00"));
    let e = racine(&mut commands, CHRONO.x, CHRONO.y);
    commands.entity(e).with_children(|p| {
        p.spawn((sprite(&i, carre(R_CHRONO + 6.0)), Transform::default(), layer.clone()));
        p.spawn((sprite(&i_lcd, 2.0 * LCD_DEMI), Transform::from_xyz(0.0, 3.0, 1.0), Ecran { quoi: QuelEcran::Chrono, dernier: String::new() }, layer.clone()));
    });

    // ---- Bande du haut de la texture (hors tableau) : compas magnétique et
    // afficheurs des radios, posés sur leurs fenêtres en 3D par `cockpit.rs`. ----
    let c = Vec2::new(COMPAS_CENTRE.x, STRIP_Y + COMPAS_CENTRE.y);
    let bande = bande_compas(COMPAS_TAILLE.y);
    let bande_px = Vec2::new(bande.w as f32, bande.h as f32);
    let i_bande = img(bande);
    let i_vitre = img(vitre_compas(COMPAS_TAILLE));
    let mut s = sprite(&i_bande, COMPAS_TAILLE);
    s.rect = Some(Rect::from_corners(Vec2::ZERO, bande_px));
    commands.spawn((s, Transform::from_xyz(c.x, c.y, 1.0), Fenetre::Compas, layer.clone()));
    commands.spawn((sprite(&i_vitre, COMPAS_TAILLE), Transform::from_xyz(c.x, c.y, 2.0), layer.clone()));
    for (i, a) in AFFICHEURS.iter().enumerate() {
        let c = Vec2::new(a.centre.x, STRIP_Y + a.centre.y);
        let h = img(afficheur_radio(a.taille / 2.0, "", false));
        commands.spawn((sprite(&h, a.taille), Transform::from_xyz(c.x, c.y, 1.0), Ecran { quoi: QuelEcran::Radio(i), dernier: "?".into() }, layer.clone()));
    }
}

/// Disque de la sphère de l'horizon : éventail centré, UV dans la texture
/// `faces::sphere_horizon` selon l'assiette et l'inclinaison.
fn disque_sphere(pitch_deg: f32, roll_deg: f32) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let mut pos = vec![[0.0, 0.0, 0.0]];
    for k in 0..N_SPHERE {
        let a = k as f32 / N_SPHERE as f32 * std::f32::consts::TAU;
        pos.push([a.cos() * R_SPHERE, a.sin() * R_SPHERE, 0.0]);
    }
    let uv: Vec<[f32; 2]> = pos.iter().map(|p| uv_sphere(Vec2::new(p[0], p[1]), pitch_deg, roll_deg).to_array()).collect();
    let mut idx = Vec::new();
    for k in 0..N_SPHERE as u32 {
        idx.extend_from_slice(&[0, 1 + k, 1 + (k + 1) % N_SPHERE as u32]);
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Point `p` du cadran → UV de la sphère. En virage à droite (roll > 0), le
/// monde tourne dans le sens inverse des aiguilles d'une montre vu du
/// pilote : le ciel passe en haut à GAUCHE. Le décalage de tangage est
/// limité (butée de l'instrument).
fn uv_sphere(p: Vec2, pitch_deg: f32, roll_deg: f32) -> Vec2 {
    use faces::{PX_DEG, SPHERE_DEMI_H, SPHERE_DEMI_L};
    let r = roll_deg.to_radians();
    let t = Vec2::new(r.cos(), r.sin());
    let n = Vec2::new(-r.sin(), r.cos());
    let off = (pitch_deg * PX_DEG).clamp(-DIAL_R * 0.9, DIAL_R * 0.9);
    let q = Vec2::new(p.dot(t), p.dot(n) + off);
    Vec2::new(q.x / (2.0 * SPHERE_DEMI_L) + 0.5, 0.5 - q.y / (2.0 * SPHERE_DEMI_H))
}

/// Marque le repère de cap (au-dessus de la rose du conservateur).
#[derive(Component)]
pub(crate) struct CapBug;

/// Échelles des cadrans d'huile et du débit d'essence.
const OIL_T_MIN: f32 = 75.0;
const OIL_T_MAX: f32 = 250.0;
const OIL_P_MAX: f32 = 115.0;
const FF_MAX_GPH: f32 = 20.0;

/// Balise NDB (nord, est), m.
pub(crate) fn ndb_ne() -> [f32; 2] {
    let p = crate::aerodrome::final_approach_state(5500.0, 0.0, 0.0).position;
    [p.x, p.y]
}

/// Pleine échelle du compte-tours (tr/min).
const TACH_MAX_RPM: f32 = 3500.0;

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
    mut q: Query<(&Needle, &mut Transform, Option<&Ombre>)>,
    mut bugs: Query<&mut Transform, (With<CapBug>, Without<Needle>)>,
    mut fenetres: Query<(&Fenetre, &mut Sprite), Without<Ecran>>,
    mut ecrans: Query<(&mut Ecran, &Sprite)>,
    mut drapeaux: Query<(&Drapeau, &mut Visibility)>,
    mut images: ResMut<Assets<Image>>,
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
        // Aiguilles déjà à leur place (pas de balayage au premier affichage).
        av.aff_kt = kt;
        av.aff_alt = alt;
        av.aff_rpm = rpm;
        av.aff_carbu = if elec { fuel } else { [0.0; 2] };
        av.gyro_tc = if elec { 1.0 } else { 0.0 };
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
    // Erreur d'accélération : en accélérant, le pendule d'érection fait
    // précesser le gyroscope (horizon « nez haut » de quelques degrés), puis
    // l'érection (~5°/min) le ramène.
    let a_long = av.acc.dot(Vec3::new(f[0], f[1], f[2]));
    av.erreur_ai += (AI_ACC_DEG_S * a_long * rigidite) * dt;
    let erection = (AI_ERECTION_DEG_S * dt).min(av.erreur_ai.abs());
    av.erreur_ai = (av.erreur_ai - erection * av.erreur_ai.signum()).clamp(-AI_ERREUR_MAX, AI_ERREUR_MAX);
    let p_vrai = p_vrai + av.erreur_ai;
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

    let h_jeu = clock.hours;
    let ndb = ndb_ne();
    let rlm_ndb = (ndb[1] - pos[1]).atan2(ndb[0] - pos[0]).to_degrees().rem_euclid(360.0);
    av.adf_carte = (av.adf_carte + 20.0 * dt * input.adf_cmd).rem_euclid(360.0);
    let alt_pression_ft = (s.altitude() * 3.280_84).max(0.0);

    // --- Inerties des équipages mobiles (aiguilles amorties, bille dans son liquide). ---
    let suivre = |v: &mut f32, cible: f32, tau: f32| *v += (cible - *v) * (dt / tau).min(1.0);
    suivre(&mut av.aff_kt, kt, ASI_TAU_S);
    suivre(&mut av.aff_alt, alt, ALT_TAU_S);
    suivre(&mut av.aff_rpm, rpm, TACH_TAU_S);
    for k in 0..2 {
        let q = if elec { fuel[k] } else { 0.0 };
        suivre(&mut av.aff_carbu[k], q, CARBU_TAU_S);
    }
    // Bille : ressort amorti vers la position d'équilibre (dérapage).
    // À l'arrêt, le dérapage n'a pas de sens : la bille roule simplement
    // vers l'aile basse (sol en dévers, ou pente du parking).
    let poids_beta = ((t.airspeed - 5.0) / 10.0).clamp(0.0, 1.0);
    let cible = (t.beta.to_degrees() * 2.5 * poids_beta + s.roll_deg() * 1.6 * (1.0 - poids_beta)).clamp(-BILLE_MAX, BILLE_MAX);
    let (w, z) = (BILLE_OMEGA, BILLE_ZETA);
    let acc_b = w * w * (cible - av.bille[0]) - 2.0 * z * w * av.bille[1];
    av.bille[1] += acc_b * dt;
    let v_b = av.bille[1];
    av.bille[0] += v_b * dt;
    if av.bille[0].abs() > BILLE_MAX {
        av.bille[0] = av.bille[0].clamp(-BILLE_MAX, BILLE_MAX);
        av.bille[1] = -0.3 * av.bille[1];
    }
    // Coordinateur : gyroscope électrique, lent à se lancer et à s'arrêter.
    let cible_tc = if elec { 1.0 } else { 0.0 };
    let tau_tc = if elec { 8.0 } else { 40.0 };
    suivre(&mut av.gyro_tc, cible_tc, tau_tc);
    let turn_aff = (turn / 3.0 * TURN_STD_DEG).clamp(-40.0, 40.0) * (av.gyro_tc / 0.5).clamp(0.0, 1.0);
    suivre(&mut av.aff_turn, turn_aff, 0.35);
    // Aiguilles des indicateurs de navigation (amorties).
    let cdi_cible = [if loc_ok { -dev_loc } else { 0.0 } * ECHELLE_CDI, if vor_ok { cdi_vor } else { 0.0 } * ECHELLE_CDI];
    for k in 0..2 {
        suivre(&mut av.cdi[k], cdi_cible[k], CDI_TAU_S);
    }
    suivre(&mut av.glide, if gs_ok { -dev_gs * ECHELLE_CDI * 0.6 } else { 0.0 }, CDI_TAU_S);

    let av = &*av;
    for (needle, mut tr, ombre) in &mut q {
        let decal = ombre.map(|o| o.0).unwrap_or(Vec2::ZERO);
        let a = match needle {
            Needle::Airspeed => faces::asi_phi(av.aff_kt),
            Needle::AltHundreds => -av.aff_alt.rem_euclid(1000.0) / 1000.0 * TAU,
            Needle::AltThousands => -av.aff_alt.rem_euclid(10_000.0) / 10_000.0 * TAU,
            Needle::AltTenThousands => -av.aff_alt.rem_euclid(100_000.0) / 100_000.0 * TAU,
            Needle::Vsi => faces::vsi_phi(av.vsi),
            Needle::Heading => av.dg.to_radians(),
            // Virage à droite → maquette inclinée à droite (sens horaire).
            Needle::Turn => -av.aff_turn.to_radians(),
            // Dérapage : la bille part du côté d'où vient le vent relatif, le
            // long du tube courbe.
            Needle::Ball => {
                tr.translation.x = av.bille[0];
                tr.translation.y = faces::tube_y(av.bille[0]);
                continue;
            }
            Needle::Tach => rpm_phi(av.aff_rpm),
            Needle::Fuel(side) => demi_phi(*side, av.aff_carbu[*side]),
            Needle::AdfCard => av.adf_carte.to_radians(),
            // Gisement de la balise (relatif à l'axe de l'avion), lu sur la rose ;
            // sans courant, l'aiguille reste en position « parking » (90°).
            Needle::Adf => -(if avio { ecart(rlm_ndb - hdg) } else { 90.0 }).to_radians(),
            Needle::Egt => demi_phi(0, if tourne { 0.25 + 0.55 * input.throttle } else { 0.0 }),
            Needle::FuelFlow => {
                let gph = if tourne { sim.0.aircraft.fuel_burn_lph * (0.15 + 0.85 * input.throttle) / 3.785 } else { 0.0 };
                demi_phi(1, gph / FF_MAX_GPH)
            }
            Needle::ObsCard(nav) => av.obs[*nav].to_radians(),
            // L'aiguille montre où est la route : avion à droite de l'axe →
            // aiguille à gauche. Articulée en haut, elle se déplace et s'incline un peu.
            Needle::Cdi(nav) => {
                let x = av.cdi[*nav];
                tr.translation.x = x + decal.x;
                tr.translation.y = CDI_L + decal.y;
                (x / (3.0 * CDI_L)).atan()
            }
            // Avion au-dessus du plan → aiguille vers le bas (il faut descendre).
            Needle::Glide => {
                tr.translation.x = -CDI_L + decal.x;
                tr.translation.y = av.glide + decal.y;
                std::f32::consts::FRAC_PI_2 - (av.glide / (3.0 * CDI_L)).atan()
            }
            // Dépression (inHg) : échelle 3–7 sur la moitié gauche.
            Needle::Suction => demi_phi(0, (depression - 3.0) / 4.0),
            Needle::Ammeter => demi_phi(1, 0.5 + amperes / 120.0),
            Needle::OilTemp => demi_phi(0, (av.huile_t - OIL_T_MIN) / (OIL_T_MAX - OIL_T_MIN)),
            Needle::OilPress => demi_phi(1, av.huile_p / OIL_P_MAX),
        };
        tr.rotation = Quat::from_rotation_z(a);
    }
    for mut tr in &mut bugs {
        // Le repère tourne avec la rose : cap affiché - cap du repère.
        tr.rotation = Quat::from_rotation_z((av.dg - av.cap_bug).to_radians());
    }

    // Fenêtres défilantes : tambour de calage (hPa), rose du compas.
    for (f, mut sprite) in &mut fenetres {
        let Some(img) = images.get(&sprite.image) else { continue };
        let taille = img.size().as_vec2();
        let ech = faces::ECH;
        let rect = match f {
            Fenetre::Kollsman => {
                let mil = (faces::KOLLSMAN_MIN + faces::KOLLSMAN_MAX) / 2.0;
                let qnh = sim.0.qnh_set().clamp(faces::KOLLSMAN_MIN, faces::KOLLSMAN_MAX);
                // Valeurs croissantes vers le bas du tambour.
                let cy = taille.y / 2.0 + (qnh - mil) * faces::KOLLSMAN_PAS * ech;
                let h = faces::KOLLSMAN_DEMI.y * ech;
                Rect::new(0.0, cy - h, taille.x, cy + h)
            }
            Fenetre::Compas => {
                let cx = faces::compas_x(av.compas) * ech;
                let w = COMPAS_TAILLE.x / 2.0 * ech;
                Rect::new(cx - w, 0.0, cx + w, taille.y)
            }
        };
        if sprite.rect != Some(rect) {
            sprite.rect = Some(rect);
        }
    }

    // Drapeaux : TO / FR (VOR seulement), NAV quand le signal manque, GS.
    for (d, mut v) in &mut drapeaux {
        let ok = |nav: usize| if nav == 0 { loc_ok } else { vor_ok };
        let montre = match d {
            Drapeau::Vers(nav) => *nav == 1 && ok(1) && vers,
            Drapeau::De(nav) => *nav == 1 && ok(1) && !vers,
            Drapeau::Nav(nav) => !ok(*nav),
            Drapeau::Gs => !gs_ok,
        };
        v.set_if_neq(if montre { Visibility::Inherited } else { Visibility::Hidden });
    }

    // Afficheurs repeints quand leur texte change.
    for (mut e, sprite) in &mut ecrans {
        let texte = match e.quoi {
            QuelEcran::Chrono => {
                let m = (h_jeu * 60.0) as i32;
                format!("{:02}:{:02}", (m / 60) % 24, m % 60)
            }
            QuelEcran::Radio(i) if avio => match i {
                // COM 1 / COM 2 : fréquences du terrain (actif / attente), NAV.
                0 => {
                    let o = crate::radio::organisme();
                    format!("{:.2} {:.2}  110.30 113.10", o.tour, o.sol)
                }
                1 => {
                    let o = crate::radio::organisme();
                    format!("{:.2} {:.2}  113.10 110.30", o.sol, o.tour)
                }
                2 => "ADF  345      FRQ  278".to_string(),
                3 => format!("ALT  FL{:03}    7000", (alt_pression_ft / 100.0).round() as i32),
                _ => "AP   OFF".to_string(),
            },
            QuelEcran::Radio(_) => String::new(),
        };
        if texte == e.dernier {
            continue;
        }
        let toile = match e.quoi {
            QuelEcran::Chrono => faces::lcd_montre(&texte),
            QuelEcran::Radio(i) => faces::afficheur_radio(AFFICHEURS[i].taille / 2.0, &texte, avio),
        };
        if let Some(img) = images.get_mut(&sprite.image) {
            *img = toile.image();
        }
        e.dernier = texte;
    }
}

/// Constantes de temps des aiguilles (s) : anémomètre, altimètre,
/// compte-tours, jauges carburant (ballottement), CDI.
const ASI_TAU_S: f32 = 0.15;
const ALT_TAU_S: f32 = 0.25;
const TACH_TAU_S: f32 = 0.12;
const CARBU_TAU_S: f32 = 2.5;
const CDI_TAU_S: f32 = 0.6;
/// Bille du coordinateur : course (unités), pulsation (rad/s), amortissement.
const BILLE_MAX: f32 = faces::TUBE_DEMI - 6.5;
const BILLE_OMEGA: f32 = 7.0;
const BILLE_ZETA: f32 = 0.55;

/// Constante de temps du variomètre (s).
const VSI_TAU_S: f32 = 2.5;
/// Dérive du conservateur de cap, gyroscope à pleine vitesse (°/s) : ~3° en
/// 15 min, d'où le recalage sur le compas tous les quarts d'heure.
const DG_DERIVE_DEG_S: f32 = 3.0 / 900.0;
/// Lancement et ralentissement des gyroscopes (s).
const GYRO_LANCEMENT_S: f32 = 20.0;
const GYRO_ARRET_S: f32 = 150.0;
/// Horizon : précession par accélération longitudinale (°/s par m/s²),
/// vitesse d'érection (°/s) et erreur maximale (°).
const AI_ACC_DEG_S: f32 = 0.12;
const AI_ERECTION_DEG_S: f32 = 5.0 / 60.0;
const AI_ERREUR_MAX: f32 = 5.0;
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

/// Met à jour la sphère (UV selon l'assiette et l'inclinaison affichées) et
/// la couronne d'inclinaison de l'horizon artificiel.
pub(crate) fn update_attitude(
    av: Res<Avionique>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<&Mesh2d, With<Sphere>>,
    mut couronne: Query<&mut Transform, With<Couronne>>,
    time: Res<Time>,
    mut export: Local<(f32, usize)>,
    mut commands: Commands,
    panel: Res<PanelImage>,
) {
    let [pitch, roll] = av.horizon;
    for mesh in &q {
        if let Some(m) = meshes.get_mut(&mesh.0) {
            if let Some(bevy::render::mesh::VertexAttributeValues::Float32x2(uv)) = m.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
                uv[0] = uv_sphere(Vec2::ZERO, pitch, roll).to_array();
                for k in 0..N_SPHERE {
                    let a = k as f32 / N_SPHERE as f32 * std::f32::consts::TAU;
                    uv[k + 1] = uv_sphere(Vec2::new(a.cos(), a.sin()) * R_SPHERE, pitch, roll).to_array();
                }
            }
        }
    }
    for mut tr in &mut couronne {
        tr.rotation = Quat::from_rotation_z(roll.to_radians());
    }
    export_tableau(&time, &mut export, &mut commands, &panel);
}

/// Outil de capture : avec `ACADEMIE_CAPTURES=t1,t2,…`, la texture du tableau
/// d'instruments (pleine définition, fond transparent) est aussi enregistrée à
/// chaque instant dans `ACADEMIE_CAPTURES_DOSSIER/tableau_<t>s.png`.
fn export_tableau(time: &Time, etat: &mut (f32, usize), commands: &mut Commands, panel: &PanelImage) {
    let Ok(liste) = std::env::var("ACADEMIE_CAPTURES") else { return };
    etat.0 += time.delta_secs();
    let instants: Vec<f32> = liste.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if let Some(&ti) = instants.get(etat.1) {
        if etat.0 >= ti {
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            let dossier = std::env::var("ACADEMIE_CAPTURES_DOSSIER").unwrap_or_else(|_| ".".into());
            commands.spawn(Screenshot::image(panel.0.clone())).observe(save_to_disk(format!("{dossier}/tableau_{:05.1}s.png", ti)));
            etat.1 += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(dir(demi_phi(0, 0.0)).x < 0.0 && dir(demi_phi(0, 0.0)).y < 0.0);
        assert!(dir(demi_phi(0, 1.0)).x < 0.0 && dir(demi_phi(0, 1.0)).y > 0.0);
        assert!((dir(demi_phi(1, 0.5)) - Vec2::new(1.0, 0.0)).length() < 1e-5);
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
    fn sphere_suit_l_assiette() {
        use faces::{PX_DEG, SPHERE_DEMI_H};
        // À plat, le centre du cadran voit l'horizon (milieu de la texture).
        assert!((uv_sphere(Vec2::ZERO, 0.0, 0.0) - Vec2::splat(0.5)).length() < 1e-5);
        // Nez haut de 10° : le centre voit le trait +10° (plus haut dans la texture).
        let uv = uv_sphere(Vec2::ZERO, 10.0, 0.0);
        assert!((uv.y - (0.5 - 10.0 * PX_DEG / (2.0 * SPHERE_DEMI_H))).abs() < 1e-5);
        // Butée : au-delà de ~30°, la sphère ne défile plus.
        assert_eq!(uv_sphere(Vec2::ZERO, 60.0, 0.0), uv_sphere(Vec2::ZERO, 80.0, 0.0));
    }

    #[test]
    fn virage_a_droite_ciel_en_haut_a_gauche() {
        // Incliné à droite de 30° : un point en haut à gauche du cadran est
        // dans le ciel (v < 0,5), le point symétrique en haut à droite plus bas.
        let g = uv_sphere(Vec2::new(-30.0, 10.0), 0.0, 30.0);
        let d = uv_sphere(Vec2::new(30.0, 10.0), 0.0, 30.0);
        assert!(g.y < 0.5 && g.y < d.y, "{g} {d}");
        let m = disque_sphere(0.0, 30.0);
        assert_eq!(m.count_vertices(), N_SPHERE + 1);
    }

    #[test]
    fn instruments_peints() {
        // Toutes les peintures se font sans paniquer et produisent des images.
        for t in [faces::anemometre(), faces::altimetre(), faces::coordinateur(), faces::variometre(), faces::compte_tours(HEURES_MOTEUR), faces::fond_cdi(true), faces::montre(R_CHRONO)] {
            assert!(t.w > 100 && t.h == t.w);
        }
        let img = faces::afficheur_radio(AFFICHEURS[0].taille / 2.0, "118.70 121.90  110.30 113.10", true).image();
        assert_eq!(img.width(), (AFFICHEURS[0].taille.x * faces::ECH) as u32);
    }
}
