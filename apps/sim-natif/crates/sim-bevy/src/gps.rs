//! GPS de navigation « DIAM'S NAV » du Diam's PI 01, monté sur le tableau
//! côté instructeur (devant le siège DROIT).
//!
//! Aspect d'un GPS encastré d'avion léger (dessin original, marque maison) :
//! façade gris anthracite, touches de pages sous l'écran, colonne de touches
//! (RNG, D→, MENU, CLR, ENT) et bouton double à droite. Écran : carte mobile
//! nord en haut sur un fond dessiné (relief sombre, fleuve et lacs, villes),
//! symboles aéronautiques (terrain, zone de contrôle en tirets, VOR, NDB),
//! route directe magenta vers le terrain, vecteur de route, cercle
//! d'échelle, trace ; colonne de données à droite (GS, DTK, TRK, DIS, ETE,
//! ALT) et barres d'état.
//!
//! Comme les instruments, l'écran est dessiné en 2D par une caméra dédiée qui
//! rend dans une TEXTURE (`GpsImage`) ; `cockpit.rs` appelle `poser_ecran`
//! pour poser le boîtier et cette texture à droite du tableau.
//!
//! Alimenté par le bus avionique (master + avionique), comme les radios.

use bevy::prelude::*;
use bevy::render::camera::{ClearColorConfig, RenderTarget, ScalingMode};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;
use bevy::sprite::Anchor;
use std::sync::Mutex;

use crate::aerodrome::{rwy_center_e, rwy_center_n, rwy_hdg_deg, rwy_len, rwy_width};
use crate::flight::Sim;

/// Couche de rendu réservée au GPS (1 = instruments et personnage).
const COUCHE: usize = 3;
/// Taille de l'écran (px logiques) et suréchantillonnage de la texture.
const W: f32 = 480.0;
const H: f32 = 320.0;
const ECH: f32 = 2.0;
/// Centre de la scène 2D du GPS (loin de tout le reste).
const ORIGINE: Vec2 = Vec2::new(20_000.0, 20_000.0);
/// Barres d'état (haut, bas) et colonne de données (droite), px.
const BARRE_HAUT: f32 = 22.0;
const BARRE_BAS: f32 = 20.0;
const COLONNE: f32 = 112.0;
/// Centre de la carte (l'avion), au milieu de la zone carte.
const CARTE_X: f32 = -COLONNE / 2.0;
const CARTE_Y: f32 = (BARRE_BAS - BARRE_HAUT) / 2.0;
/// Rayon du cercle d'échelle (px).
const R_ECHELLE: f32 = 92.0;

/// Écran dans le repère du nœud « Tableau » du cockpit (m) : à droite de la
/// pile radio, au-dessus du volant de droite, face à l'instructeur.
pub(crate) const POS: Vec3 = Vec3::new(0.338, 0.618, -1.200);
/// Largeur de la dalle (m) ; la hauteur suit les proportions de l'écran.
pub(crate) const LARGEUR: f32 = 0.165;
/// Façade autour de l'écran (m) : gauche, droite (touches), haut, bas (touches).
const MARGES: [f32; 4] = [0.011, 0.026, 0.011, 0.022];

/// Repères affichés sur la carte : (étiquette, latitude, longitude).
const REPERES: &[(&str, f64, f64)] = &[
    ("STADE", -4.2734, 15.24872),
    ("PONT 15-AOUT", -4.285433, 15.269197),
    ("STE-ANNE", -4.26837, 15.28453),
];
/// Rayon de la zone de contrôle dessinée autour de Maya-Maya (m).
const CTR_M: f32 = 9_000.0;
/// Points de trace gardés et intervalle d'enregistrement (s).
const TRACE_N: usize = 90;
const TRACE_DT: f32 = 2.0;

// Couleurs de l'écran.
const CYAN: Color = Color::srgb(0.30, 0.85, 1.0);
const MAGENTA: Color = Color::srgb(0.95, 0.25, 0.85);
const GRIS: Color = Color::srgb(0.62, 0.68, 0.74);
const VERT: Color = Color::srgb(0.35, 0.95, 0.45);

#[derive(Resource)]
pub(crate) struct GpsImage(pub(crate) Handle<Image>, Handle<Image>);

impl FromWorld for GpsImage {
    fn from_world(world: &mut World) -> Self {
        let size = Extent3d { width: (W * ECH) as u32, height: (H * ECH) as u32, depth_or_array_layers: 1 };
        let mut img =
            Image::new_fill(size, TextureDimension::D2, &[6, 10, 16, 255], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        img.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        let mut images = world.resource_mut::<Assets<Image>>();
        let facade = images.add(facade_peinte());
        Self(images.add(img), facade)
    }
}

pub(crate) struct GpsPlugin;

impl Plugin for GpsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpsImage>()
            .init_resource::<Trace>()
            .init_resource::<GpsEtat>()
            .add_systems(Startup, setup_gps)
            .add_systems(Update, maj_gps);
    }
}

#[derive(Component)]
struct GpsCam;
#[derive(Component)]
struct Piste;
#[derive(Component)]
struct Terrain;
#[derive(Component)]
struct Ctr;
#[derive(Component)]
struct Repere(usize);
#[derive(Component)]
struct PointTrace(usize);
#[derive(Component)]
struct Avion;
#[derive(Component)]
struct Ecran;
#[derive(Component)]
struct Eteint;
#[derive(Component)]
struct FondCarte;
/// Balise placée sur la carte (nord, est).
#[derive(Component)]
struct Balise([f32; 2]);
/// Trait entre deux points de la carte, recalculé à chaque image.
#[derive(Component, Clone, Copy, PartialEq)]
enum Trait {
    /// Route directe vers le terrain (magenta).
    Direct,
    /// Vecteur de route (1 minute de vol), blanc.
    Vecteur,
}
#[derive(Component)]
struct CercleEchelle;
#[derive(Component, Clone, Copy, PartialEq)]
enum Champ {
    Gs,
    Dtk,
    Trk,
    Dist,
    Ete,
    Alt,
    Echelle,
    Heure,
    /// Titre de la page affichée.
    Titre,
    /// Destination directe (barre du bas).
    Dest,
    /// Contenu des pages TERRAIN (1) et POSITION (2).
    Page(usize),
    /// Message affiché en bandeau.
    Message,
}

/// Trace de l'avion (nord, est), la plus récente à la fin.
#[derive(Resource, Default)]
struct Trace {
    points: Vec<Vec2>,
    t: f32,
    /// Échelle de la carte (m par px), lissée.
    m_px: f32,
    /// Fond de carte posé (code OACI de la région dessinée).
    fond: Option<String>,
    /// Fond en cours de dessin.
    en_cours: bool,
    /// Outil de capture : temps écoulé et captures faites.
    export: (f32, usize),
}

/// Portées du cercle d'échelle (NM) choisies par RNG ▲ / ▼.
const PORTEES: [f32; 9] = [0.5, 1.0, 2.0, 3.0, 5.0, 10.0, 15.0, 20.0, 30.0];
/// Pages : carte, terrain (arrivée), position.
const PAGES: [&str; 3] = ["CARTE · NAV", "TERRAIN · ARR", "POSITION · GPS"];
/// Durée d'affichage d'un message (s).
const MESSAGE_S: f32 = 3.0;

/// Touches et boutons de la façade.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) enum Touche {
    Cdi,
    Obs,
    Msg,
    Fpl,
    Proc,
    /// RNG ▲ : portée plus grande (on dézoome).
    RngPlus,
    /// RNG ▼ : portée plus petite (on zoome).
    RngMoins,
    Direct,
    Menu,
    Clr,
    Ent,
    /// Bouton double : grand (pages) et petit (pages aussi, clic droit = arrière).
    Grand,
    Petit,
}

impl Touche {
    fn depuis_nom(nom: &str) -> Option<Self> {
        Some(match nom.trim().to_uppercase().as_str() {
            "CDI" => Touche::Cdi,
            "OBS" => Touche::Obs,
            "MSG" => Touche::Msg,
            "FPL" => Touche::Fpl,
            "PROC" => Touche::Proc,
            "RNG+" => Touche::RngPlus,
            "RNG-" => Touche::RngMoins,
            "D" | "DIRECT" => Touche::Direct,
            "MENU" => Touche::Menu,
            "CLR" => Touche::Clr,
            "ENT" => Touche::Ent,
            "GRAND" => Touche::Grand,
            "PETIT" => Touche::Petit,
            _ => return None,
        })
    }
}

/// Position de repos d'une touche (elle s'enfonce sous le doigt).
#[derive(Component)]
struct ReposTouche(Vec3);

/// Élément visible seulement sur une page, ou bandeau de message.
#[derive(Component, Clone, Copy, PartialEq)]
enum Vue {
    Page(usize),
    Message,
}

/// Case de l'indicateur de pages (barre du bas).
#[derive(Component)]
struct CasePage(usize);

/// État de l'appareil réglé par l'équipage.
#[derive(Resource, Default)]
pub(crate) struct GpsEtat {
    page: usize,
    /// Portée choisie (indice dans `PORTEES`) ; `None` = automatique.
    portee: Option<usize>,
    /// Destination directe : 0 terrain, 1 VOR, 2 NDB.
    dest: usize,
    message: Option<(String, f32)>,
    /// Touches appuyées depuis la dernière image (touche, clic droit).
    appuis: Vec<(Touche, bool)>,
    /// Outil de dev : appuis programmés (`ACADEMIE_GPS_TOUCHES`).
    programme: Option<Vec<(Touche, f32)>>,
    t: f32,
}

impl GpsEtat {
    /// Effet d'une touche. `m_px` : échelle actuelle (pour quitter le mode auto).
    fn appliquer(&mut self, t: Touche, arriere: bool, m_px: f32) {
        let n = PAGES.len();
        let msg = |m: &str| Some((m.to_string(), MESSAGE_S));
        match t {
            Touche::RngPlus | Touche::RngMoins => {
                let i = self.portee.unwrap_or_else(|| {
                    let r = echelle_ronde(m_px);
                    PORTEES.iter().position(|p| *p == r).unwrap_or(4)
                });
                let i = if t == Touche::RngPlus { (i + 1).min(PORTEES.len() - 1) } else { i.saturating_sub(1) };
                self.portee = Some(i);
                self.page = 0;
            }
            Touche::Clr => {
                if self.message.is_some() {
                    self.message = None;
                } else {
                    self.portee = None;
                    self.message = msg("ÉCHELLE AUTOMATIQUE");
                }
            }
            Touche::Direct => {
                self.dest = (self.dest + 1) % 3;
                self.message = msg(&format!("DIRECT VERS {}", nom_dest(self.dest)));
            }
            Touche::Menu | Touche::Grand | Touche::Petit => {
                self.page = if arriere { (self.page + n - 1) % n } else { (self.page + 1) % n };
            }
            Touche::Fpl => self.page = 0,
            Touche::Proc => self.page = 1,
            Touche::Ent => self.message = None,
            Touche::Msg => self.message = msg("AUCUN MESSAGE"),
            Touche::Cdi => self.message = msg("CDI : ÉCHELLE GPS TERMINALE 1.0 NM"),
            Touche::Obs => self.message = msg("OBS : SÉQUENCEMENT AUTOMATIQUE"),
        }
    }
}

/// Nom d'une destination directe.
fn nom_dest(d: usize) -> String {
    match d {
        1 => "BZ".into(),
        2 => "NDB".into(),
        _ => crate::region::r().oaci.clone(),
    }
}

/// Position (nord, est) d'une destination directe.
fn pos_dest(d: usize) -> [f32; 2] {
    match d {
        1 => crate::instruments::VOR_NE,
        2 => crate::instruments::ndb_ne(),
        _ => [rwy_center_n(), rwy_center_e()],
    }
}

/// Degrés décimaux → « S 04°15.62' ».
fn dms(v: f64, pos: char, neg: char, chiffres: usize) -> String {
    let h = if v < 0.0 { neg } else { pos };
    let a = v.abs();
    let d = a.floor();
    format!("{h} {:0w$}°{:05.2}'", d as i32, (a - d) * 60.0, w = chiffres)
}

/// Fond de carte dessiné dans un fil à part : (OACI, octets sRGB).
static FOND_PRET: Mutex<Option<(String, Vec<u8>)>> = Mutex::new(None);

/// Position (nord, est) → point de la carte (px), avion au centre, nord en haut.
fn carte(n: f32, e: f32, n0: f32, e0: f32, m_px: f32) -> Vec2 {
    ORIGINE + Vec2::new(CARTE_X + (e - e0) / m_px, CARTE_Y + (n - n0) / m_px)
}

/// Échelle « ronde » du cercle d'échelle (NM) pour une échelle de carte.
fn echelle_ronde(m_px: f32) -> f32 {
    let nm = R_ECHELLE * m_px / 1852.0;
    [0.5_f32, 1.0, 2.0, 3.0, 5.0, 10.0, 15.0, 20.0, 30.0].into_iter().min_by(|a, b| (a - nm).abs().total_cmp(&(b - nm).abs())).unwrap_or(5.0)
}

/// Anneau en tirets (rayon 1), `n` tirets.
fn anneau_tirets(n: usize, r0: f32, r1: f32, plein: f32) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let mut pos = Vec::new();
    let mut idx = Vec::new();
    const SEG: usize = 4;
    for k in 0..n {
        let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = a0 + plein / n as f32 * std::f32::consts::TAU;
        let base = pos.len() as u32;
        for s in 0..=SEG {
            let a = a0 + (a1 - a0) * s as f32 / SEG as f32;
            pos.push([a.cos() * r0, a.sin() * r0, 0.0]);
            pos.push([a.cos() * r1, a.sin() * r1, 0.0]);
        }
        for s in 0..SEG as u32 {
            let b = base + 2 * s;
            idx.extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(idx))
}

fn setup_gps(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    mut fonts: ResMut<Assets<Font>>,
    image: Res<GpsImage>,
) {
    let couche = RenderLayers::layer(COUCHE);
    commands.spawn((
        Camera2d,
        Camera {
            order: -2,
            target: RenderTarget::Image(image.0.clone()),
            clear_color: ClearColorConfig::Custom(Color::srgb(0.025, 0.035, 0.045)),
            ..default()
        },
        OrthographicProjection {
            scaling_mode: ScalingMode::Fixed { width: W, height: H },
            ..OrthographicProjection::default_2d()
        },
        Transform::from_translation(ORIGINE.extend(0.0)),
        couche.clone(),
        GpsCam,
    ));
    let inter = fonts.add(Font::try_from_bytes(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").to_vec()).expect("police Inter"));

    let carre = meshes.add(Rectangle::new(1.0, 1.0));
    let mat = |m: &mut Assets<ColorMaterial>, c: Color| m.add(c);
    let piste = mat(&mut mats, Color::srgb(0.92, 0.92, 0.95));
    let magenta = mat(&mut mats, MAGENTA);
    let ctr = mat(&mut mats, Color::srgba(0.40, 0.62, 1.0, 0.85));
    let repere = mat(&mut mats, Color::srgb(0.98, 0.78, 0.20));
    let trace = mat(&mut mats, Color::srgba(0.30, 0.85, 1.0, 0.8));
    let blanc = mat(&mut mats, Color::WHITE);
    let noir = mat(&mut mats, Color::BLACK);
    let cyan = mat(&mut mats, CYAN);
    let barre = mat(&mut mats, Color::srgb(0.015, 0.02, 0.03));
    let filet = mat(&mut mats, Color::srgb(0.22, 0.30, 0.38));
    let texte = |s: &str, taille: f32, c: Color| (Text2d::new(s), TextFont { font: inter.clone(), font_size: taille, ..default() }, TextColor(c));

    // Fond de carte (image posée quand elle est prête).
    commands.spawn((Sprite { color: Color::NONE, ..default() }, Transform::from_translation(ORIGINE.extend(-5.0)), couche.clone(), FondCarte));

    // Zone de contrôle (tirets), terrain (cercle magenta + piste), balises.
    commands.spawn((Mesh2d(meshes.add(anneau_tirets(48, 0.994, 1.0, 0.55))), MeshMaterial2d(ctr), Transform::default(), couche.clone(), Ctr));
    commands.spawn((Mesh2d(meshes.add(Annulus::new(8.0, 10.5))), MeshMaterial2d(magenta.clone()), Transform::default(), couche.clone(), Terrain));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(piste), Transform::default(), couche.clone(), Piste));
    commands
        .spawn((Transform::default(), Visibility::default(), couche.clone(), Terrain))
        .with_children(|p| {
            p.spawn((texte(&crate::region::r().oaci, 12.0, MAGENTA), Anchor::CenterRight, Transform::from_xyz(-13.0, 9.0, 0.0), couche.clone()));
        });
    // VOR-DME : hexagone cyan dans un carré (symbole VOR-DME) ; NDB : cercles de points.
    let vor = crate::instruments::VOR_NE;
    commands
        .spawn((Transform::default(), Visibility::default(), couche.clone(), Balise(vor)))
        .with_children(|p| {
            p.spawn((Mesh2d(meshes.add(RegularPolygon::new(7.0, 6))), MeshMaterial2d(cyan.clone()), Transform::from_xyz(0.0, 0.0, 0.0), couche.clone()));
            p.spawn((Mesh2d(meshes.add(RegularPolygon::new(4.6, 6))), MeshMaterial2d(barre.clone()), Transform::from_xyz(0.0, 0.0, 0.1), couche.clone()));
            p.spawn((Mesh2d(meshes.add(Circle::new(1.4))), MeshMaterial2d(cyan.clone()), Transform::from_xyz(0.0, 0.0, 0.2), couche.clone()));
            p.spawn((texte("BZ 113.1", 10.0, CYAN), Anchor::CenterLeft, Transform::from_xyz(9.0, -9.0, 0.3), couche.clone()));
        });
    let ndb = crate::instruments::ndb_ne();
    let m_pt = meshes.add(Circle::new(1.1));
    commands
        .spawn((Transform::default(), Visibility::default(), couche.clone(), Balise(ndb)))
        .with_children(|p| {
            for (r, n) in [(4.0_f32, 8), (7.0, 12)] {
                for k in 0..n {
                    let a = k as f32 / n as f32 * std::f32::consts::TAU;
                    p.spawn((Mesh2d(m_pt.clone()), MeshMaterial2d(magenta.clone()), Transform::from_xyz(a.cos() * r, a.sin() * r, 0.0), couche.clone()));
                }
            }
            p.spawn((Mesh2d(meshes.add(Circle::new(1.8))), MeshMaterial2d(magenta.clone()), Transform::default(), couche.clone()));
            p.spawn((texte("NDB", 10.0, MAGENTA), Anchor::CenterLeft, Transform::from_xyz(10.0, -6.0, 0.3), couche.clone()));
        });
    for (i, (nom, _, _)) in REPERES.iter().enumerate() {
        commands
            .spawn((Mesh2d(meshes.add(Circle::new(3.0))), MeshMaterial2d(repere.clone()), Transform::default(), couche.clone(), Repere(i)))
            .with_children(|p| {
                p.spawn((texte(nom, 10.0, Color::srgb(0.98, 0.82, 0.35)), Anchor::CenterLeft, Transform::from_xyz(6.0, 0.0, 0.1), couche.clone()));
            });
    }
    let m_point = meshes.add(Circle::new(1.5));
    for i in 0..TRACE_N {
        commands.spawn((Mesh2d(m_point.clone()), MeshMaterial2d(trace.clone()), Transform::default(), Visibility::Hidden, couche.clone(), PointTrace(i)));
    }
    // Route directe (magenta) et vecteur de route (blanc).
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(magenta.clone()), Transform::default(), couche.clone(), Trait::Direct));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(blanc.clone()), Transform::default(), couche.clone(), Trait::Vecteur));
    // Cercle d'échelle (tirets blancs) et sa valeur.
    let centre = ORIGINE + Vec2::new(CARTE_X, CARTE_Y);
    commands.spawn((
        Mesh2d(meshes.add(anneau_tirets(40, R_ECHELLE - 0.7, R_ECHELLE + 0.7, 0.5))),
        MeshMaterial2d(mats.add(Color::srgba(1.0, 1.0, 1.0, 0.55))),
        Transform::from_translation(centre.extend(4.0)),
        couche.clone(),
        CercleEchelle,
    ));
    let a = 135.0_f32.to_radians();
    commands.spawn((texte("", 10.0, Color::WHITE), Anchor::Center, Transform::from_translation((centre + Vec2::new(a.cos(), a.sin()) * R_ECHELLE).extend(6.0)), couche.clone(), Champ::Echelle));
    // Symbole avion : silhouette blanche cernée de noir, au centre de la carte.
    let silhouette = |m: &mut Assets<Mesh>, e: f32| {
        let pts = [
            Vec2::new(0.0, 11.0 + e), Vec2::new(1.6 + e, 7.0), Vec2::new(1.6 + e, 2.5), Vec2::new(10.0 + e, -1.0 - e), Vec2::new(10.0 + e, -3.5 - e),
            Vec2::new(1.6 + e, -2.0), Vec2::new(1.2 + e, -7.0), Vec2::new(4.5 + e, -9.0 - e), Vec2::new(4.5 + e, -11.0 - e), Vec2::new(0.0, -10.0 - e),
            Vec2::new(-4.5 - e, -11.0 - e), Vec2::new(-4.5 - e, -9.0 - e), Vec2::new(-1.2 - e, -7.0), Vec2::new(-1.6 - e, -2.0), Vec2::new(-10.0 - e, -3.5 - e),
            Vec2::new(-10.0 - e, -1.0 - e), Vec2::new(-1.6 - e, 2.5), Vec2::new(-1.6 - e, 7.0),
        ];
        m.add(silhouette_mesh(&pts))
    };
    let (m_cerne, m_avion) = (silhouette(&mut meshes, 1.3), silhouette(&mut meshes, 0.0));
    commands
        .spawn((Transform::from_translation(centre.extend(7.0)), Visibility::default(), couche.clone(), Avion))
        .with_children(|p| {
            p.spawn((Mesh2d(m_cerne), MeshMaterial2d(noir.clone()), Transform::default(), couche.clone()));
            p.spawn((Mesh2d(m_avion), MeshMaterial2d(blanc.clone()), Transform::from_xyz(0.0, 0.0, 0.1), couche.clone()));
        });
    // Flèche du nord (coin haut gauche de la carte).
    let nord = ORIGINE + Vec2::new(-W / 2.0 + 16.0, H / 2.0 - BARRE_HAUT - 18.0);
    commands.spawn((Mesh2d(meshes.add(Triangle2d::new(Vec2::new(0.0, 8.0), Vec2::new(-5.0, -5.0), Vec2::new(5.0, -5.0)))), MeshMaterial2d(blanc.clone()), Transform::from_translation(nord.extend(7.0)), couche.clone()));
    commands.spawn((texte("N", 10.0, Color::WHITE), Anchor::Center, Transform::from_translation((nord + Vec2::new(0.0, -13.0)).extend(7.0)), couche.clone()));
    commands.spawn((texte("NORD EN HAUT", 8.0, GRIS), Anchor::CenterLeft, Transform::from_translation((nord + Vec2::new(10.0, 0.0)).extend(7.0)), couche.clone()));

    // Barre d'état du haut.
    let haut = ORIGINE.y + H / 2.0 - BARRE_HAUT / 2.0;
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(barre.clone()), Transform::from_xyz(ORIGINE.x, haut, 8.0).with_scale(Vec3::new(W, BARRE_HAUT, 1.0)), couche.clone()));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(filet.clone()), Transform::from_xyz(ORIGINE.x, haut - BARRE_HAUT / 2.0, 8.5).with_scale(Vec3::new(W, 1.0, 1.0)), couche.clone()));
    commands.spawn((texte("DIAM'S NAV", 12.0, CYAN), Anchor::CenterLeft, Transform::from_xyz(ORIGINE.x - W / 2.0 + 8.0, haut, 9.0), couche.clone()));
    commands.spawn((texte(PAGES[0], 11.0, Color::WHITE), Anchor::Center, Transform::from_xyz(ORIGINE.x + CARTE_X + 30.0, haut, 9.0), couche.clone(), Champ::Titre));
    commands.spawn((texte("GPS 3D", 10.0, VERT), Anchor::CenterRight, Transform::from_xyz(ORIGINE.x + W / 2.0 - 78.0, haut, 9.0), couche.clone()));
    commands.spawn((texte("", 11.0, Color::WHITE), Anchor::CenterRight, Transform::from_xyz(ORIGINE.x + W / 2.0 - 8.0, haut, 9.0), couche.clone(), Champ::Heure));

    // Colonne de données à droite : 6 cases (titre cyan, valeur blanche).
    let x0 = ORIGINE.x + W / 2.0 - COLONNE;
    let (y_haut, y_bas) = (ORIGINE.y + H / 2.0 - BARRE_HAUT, ORIGINE.y - H / 2.0 + BARRE_BAS);
    let hc = (y_haut - y_bas) / 6.0;
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(barre.clone()), Transform::from_xyz(x0 + COLONNE / 2.0, (y_haut + y_bas) / 2.0, 8.0).with_scale(Vec3::new(COLONNE, y_haut - y_bas, 1.0)), couche.clone()));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(filet.clone()), Transform::from_xyz(x0, (y_haut + y_bas) / 2.0, 8.5).with_scale(Vec3::new(1.0, y_haut - y_bas, 1.0)), couche.clone()));
    let champs = [("GS", Champ::Gs, "KT"), ("DTK", Champ::Dtk, "°"), ("TRK", Champ::Trk, "°"), ("DIS", Champ::Dist, "NM"), ("ETE", Champ::Ete, ""), ("ALT", Champ::Alt, "FT")];
    for (k, (titre, champ, unite)) in champs.into_iter().enumerate() {
        let yc = y_haut - (k as f32 + 0.5) * hc;
        if k > 0 {
            commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(filet.clone()), Transform::from_xyz(x0 + COLONNE / 2.0, yc + hc / 2.0, 8.5).with_scale(Vec3::new(COLONNE - 8.0, 0.8, 1.0)), couche.clone()));
        }
        commands.spawn((texte(titre, 9.5, CYAN), Anchor::CenterLeft, Transform::from_xyz(x0 + 6.0, yc + 10.0, 9.0), couche.clone()));
        commands.spawn((texte(unite, 9.0, GRIS), Anchor::CenterRight, Transform::from_xyz(x0 + COLONNE - 6.0, yc + 10.0, 9.0), couche.clone()));
        let couleur = if champ == Champ::Dtk { MAGENTA } else { Color::WHITE };
        commands.spawn((texte("---", 19.0, couleur), Anchor::CenterRight, Transform::from_xyz(x0 + COLONNE - 6.0, yc - 6.0, 9.0), couche.clone(), champ));
    }

    // Barre du bas : destination directe et pages.
    let bas = ORIGINE.y - H / 2.0 + BARRE_BAS / 2.0;
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(barre), Transform::from_xyz(ORIGINE.x, bas, 8.0).with_scale(Vec3::new(W, BARRE_BAS, 1.0)), couche.clone()));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(filet), Transform::from_xyz(ORIGINE.x, bas + BARRE_BAS / 2.0, 8.5).with_scale(Vec3::new(W, 1.0, 1.0)), couche.clone()));
    commands.spawn((texte(&format!("D→ {}", crate::region::r().oaci), 11.0, MAGENTA), Anchor::CenterLeft, Transform::from_xyz(ORIGINE.x - W / 2.0 + 8.0, bas, 9.0), couche.clone(), Champ::Dest));
    commands.spawn((texte("NAV", 10.0, CYAN), Anchor::CenterRight, Transform::from_xyz(ORIGINE.x + W / 2.0 - 52.0, bas, 9.0), couche.clone()));
    for k in 0..PAGES.len() {
        commands.spawn((
            Sprite { color: if k == 0 { CYAN } else { Color::srgb(0.25, 0.32, 0.38) }, custom_size: Some(Vec2::new(8.0, 5.0)), ..default() },
            Transform::from_xyz(ORIGINE.x + W / 2.0 - 40.0 + k as f32 * 11.0, bas, 9.0),
            couche.clone(),
            CasePage(k),
        ));
    }

    // Pages TERRAIN et POSITION : elles recouvrent la carte (la colonne de
    // données reste visible).
    let (gauche, droite) = (ORIGINE.x - W / 2.0, ORIGINE.x + W / 2.0 - COLONNE);
    let (y_h, y_b) = (ORIGINE.y + H / 2.0 - BARRE_HAUT, ORIGINE.y - H / 2.0 + BARRE_BAS);
    for page in 1..PAGES.len() {
        commands.spawn((
            Sprite { color: Color::srgb(0.03, 0.04, 0.055), custom_size: Some(Vec2::new(droite - gauche, y_h - y_b)), ..default() },
            Transform::from_xyz((gauche + droite) / 2.0, (y_h + y_b) / 2.0, 7.5),
            Visibility::Hidden,
            couche.clone(),
            Vue::Page(page),
        ));
        commands.spawn((
            texte("", 14.0, Color::WHITE),
            TextLayout::new_with_justify(JustifyText::Left),
            Anchor::TopLeft,
            Transform::from_xyz(gauche + 14.0, y_h - 12.0, 7.6),
            Visibility::Hidden,
            couche.clone(),
            Vue::Page(page),
            Champ::Page(page),
        ));
    }
    // Page POSITION : niveau de réception des satellites (barres).
    for k in 0..10 {
        let force = [0.92, 0.85, 0.40, 0.97, 0.78, 0.66, 0.88, 0.30, 0.71, 0.55][k];
        let h = 46.0 * force;
        let x = gauche + 30.0 + k as f32 * 24.0;
        let couleur = if force > 0.5 { CYAN } else { Color::srgb(0.30, 0.38, 0.45) };
        commands.spawn((Sprite { color: couleur, custom_size: Some(Vec2::new(14.0, h)), ..default() }, Transform::from_xyz(x, y_b + 30.0 + h / 2.0, 7.7), Visibility::Hidden, couche.clone(), Vue::Page(2)));
        commands.spawn((texte(&format!("{:02}", [3, 7, 9, 12, 16, 19, 22, 25, 28, 31][k]), 9.0, GRIS), Anchor::Center, Transform::from_xyz(x, y_b + 20.0, 7.7), Visibility::Hidden, couche.clone(), Vue::Page(2)));
    }
    // Bandeau de message (en haut de la carte).
    commands.spawn((
        Sprite { color: Color::srgba(0.02, 0.02, 0.03, 0.92), custom_size: Some(Vec2::new(droite - gauche - 40.0, 22.0)), ..default() },
        Transform::from_xyz((gauche + droite) / 2.0, y_h - 22.0, 7.8),
        Visibility::Hidden,
        couche.clone(),
        Vue::Message,
    ));
    commands.spawn((texte("", 12.0, Color::srgb(1.0, 0.85, 0.30)), Anchor::Center, Transform::from_xyz((gauche + droite) / 2.0, y_h - 22.0, 7.9), Visibility::Hidden, couche.clone(), Vue::Message, Champ::Message));

    // Cache noir : écran éteint (avionique coupée).
    commands.spawn((Mesh2d(carre), MeshMaterial2d(noir), Transform::from_xyz(ORIGINE.x, ORIGINE.y, 20.0).with_scale(Vec3::new(W + 4.0, H + 4.0, 1.0)), couche, Eteint));
}

/// Polygone en étoile autour de l'origine (silhouette de l'avion).
fn silhouette_mesh(pts: &[Vec2]) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let mut pos = vec![[0.0, 0.0, 0.0]];
    pos.extend(pts.iter().map(|p| [p.x, p.y, 0.0]));
    let n = pts.len() as u32;
    let mut idx = Vec::new();
    for k in 0..n {
        idx.extend_from_slice(&[0, 1 + (k + 1) % n, 1 + k]);
    }
    let c = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; c])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; c])
        .with_inserted_indices(Indices::U32(idx))
}

/// Fond de carte du GPS (emprise de la carte de navigation, 50 m/px) :
/// relief sombre estompé, eau bleue, villes ocre, grands axes gris.
fn dessiner_fond() -> Vec<u8> {
    use crate::carte_nav::{Toile, NAV};
    let v = NAV;
    let mut t = Toile::new(v.w, v.h);
    let m = (v.e1 - v.e0) / v.w as f32;
    const EAU: [f32; 3] = [0.012, 0.045, 0.16];
    const RIVE: [f32; 3] = [0.05, 0.16, 0.38];
    let frac = |x: usize, y: usize| Vec2::new((x as f32 + 0.5) / v.w as f32, (y as f32 + 0.5) / v.h as f32);
    for y in 0..v.h as usize {
        for x in 0..v.w as usize {
            let p = v.depuis_frac(frac(x, y));
            let s = crate::region::shore_distance(p[0], p[1]);
            let c = if s < 0.0 {
                EAU
            } else {
                let h = |n: f32, e: f32| crate::world::terrain_height(n, e);
                let (hn, he) = (h(p[0] + m, p[1]) - h(p[0] - m, p[1]), h(p[0], p[1] + m) - h(p[0], p[1] - m));
                let ombre = (1.0 + (hn - he) * 0.35 / m).clamp(0.75, 1.3);
                // Teinte sombre : vert profond en plaine, brun en hauteur.
                let alt = ((h(p[0], p[1]) - 250.0) / 400.0).clamp(0.0, 1.0);
                let base = [0.010 + 0.020 * alt, 0.022 + 0.004 * alt, 0.012];
                base.map(|k| k * ombre)
            };
            t.melanger(x as i32, y as i32, c, 1.0);
            if s.abs() < m * 0.9 {
                t.melanger(x as i32, y as i32, RIVE, 0.9);
            }
        }
    }
    // Lacs et fleuves hors du monde 3D (Natural Earth).
    let geo_px = |lat: f64, lon: f64| {
        let (n, e) = crate::region::geo_to_local(lat, lon);
        v.vers_frac([n, e]) * Vec2::new(v.w as f32, v.h as f32)
    };
    let g = crate::atlas::geo();
    for l in &g.lacs {
        let anneaux: Vec<Vec<Vec2>> = l.anneaux.iter().map(|r| r.iter().map(|q| geo_px(q[1], q[0])).collect()).collect();
        t.remplir(&anneaux, EAU, 1.0);
    }
    for f in &g.fleuves {
        let ep = (900.0 / m).max(2.0) * if f.rang <= 3 { 1.0 } else { 0.4 };
        for w in f.ligne.windows(2) {
            t.trait_(geo_px(w[0][1], w[0][0]), geo_px(w[1][1], w[1][0]), ep, EAU, 1.0, None);
        }
    }
    // Villes (densité des rues) puis grands axes.
    let voies = crate::trafic::lire_routes(crate::trafic::routes());
    let cell = 250.0;
    let (gw, gh) = (((v.e1 - v.e0) / cell) as usize + 1, ((v.n1 - v.n0) / cell) as usize + 1);
    let mut dens = vec![0.0f32; gw * gh];
    for voie in &voies {
        for w in voie.pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let n = (a.distance(b) / 50.0).ceil().max(1.0) as usize;
            for k in 0..n {
                let q = a.lerp(b, (k as f32 + 0.5) / n as f32);
                let (i, j) = (((q.x - v.e0) / cell) as isize, ((v.n1 - q.y) / cell) as isize);
                if i >= 0 && j >= 0 && (i as usize) < gw && (j as usize) < gh {
                    dens[j as usize * gw + i as usize] += a.distance(b) / n as f32;
                }
            }
        }
    }
    const VILLE: [f32; 3] = [0.075, 0.050, 0.016];
    for y in 0..v.h as usize {
        for x in 0..v.w as usize {
            let (fx, fy) = ((x as f32 * m) / cell, (y as f32 * m) / cell);
            let (i, j) = (fx as usize, fy as usize);
            if i + 1 >= gw || j + 1 >= gh {
                continue;
            }
            let p = v.depuis_frac(frac(x, y));
            if crate::region::shore_distance(p[0], p[1]) < 0.0 {
                continue;
            }
            let (ax, ay) = (fx - i as f32, fy - j as f32);
            let d = |i: usize, j: usize| dens[j * gw + i];
            let val = (d(i, j) * (1.0 - ax) + d(i + 1, j) * ax) * (1.0 - ay) + (d(i, j + 1) * (1.0 - ax) + d(i + 1, j + 1) * ax) * ay;
            let a = ((val - 700.0) / 1500.0).clamp(0.0, 0.75);
            t.melanger(x as i32, y as i32, VILLE, a);
        }
    }
    for voie in &voies {
        let (ep, a) = match voie.classe {
            0 => (1.4, 0.55),
            1 => (0.9, 0.3),
            _ => continue,
        };
        for w in voie.pts.windows(2) {
            let px = |q: Vec2| v.vers_frac([q.y, q.x]) * Vec2::new(v.w as f32, v.h as f32);
            t.trait_(px(w[0]), px(w[1]), ep, [0.30, 0.30, 0.32], a, None);
        }
    }
    t.octets()
}

/// Dalle 3D du GPS (boîtier, façade peinte, touches, boutons, écran), à
/// poser parmi les enfants du nœud « Tableau » du cockpit.
pub(crate) fn poser_ecran(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    image: &GpsImage,
) {
    use bevy::pbr::NotShadowCaster;
    let h = LARGEUR * H / W;
    let [mg, md, mh, mb] = MARGES;
    let (lf, hf) = (LARGEUR + mg + md, h + mh + mb);
    let centre_f = POS + Vec3::new((md - mg) / 2.0, (mh - mb) / 2.0, 0.0);
    let boitier = materials.add(StandardMaterial { base_color: Color::srgb(0.05, 0.05, 0.06), perceptual_roughness: 0.55, ..default() });
    let facade = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(image.1.clone()),
        perceptual_roughness: 0.62,
        ..default()
    });
    let ecran = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(image.0.clone()),
        unlit: true,
        ..default()
    });
    // Boîtier encastré et façade.
    p.spawn((Mesh3d(meshes.add(Cuboid::new(lf, hf, 0.03))), MeshMaterial3d(boitier.clone()), Transform::from_translation(centre_f - Vec3::Z * 0.0155)));
    p.spawn((Mesh3d(meshes.add(Rectangle::new(lf, hf))), MeshMaterial3d(facade), Transform::from_translation(centre_f + Vec3::Z * 0.0003), NotShadowCaster));
    // Touches : gomme gris foncé, légèrement en relief.
    let touche = materials.add(StandardMaterial { base_color: Color::srgb(0.22, 0.225, 0.24), perceptual_roughness: 0.7, ..default() });
    let m_touche = meshes.add(Cuboid::new(0.0135, 0.0058, 0.004));
    let noms_bas = [Touche::Cdi, Touche::Obs, Touche::Msg, Touche::Fpl, Touche::Proc];
    for ((x, y), t) in touches().0.into_iter().zip(noms_bas) {
        let pos = POS + Vec3::new(x, y, 0.002);
        p.spawn((Mesh3d(m_touche.clone()), MeshMaterial3d(touche.clone()), Transform::from_translation(pos), t, ReposTouche(pos)))
            .observe(touche_bas)
            .observe(touche_haut)
            .observe(touche_sortie);
    }
    let m_touche_d = meshes.add(Cuboid::new(0.016, 0.0062, 0.004));
    let noms_droite = [Touche::RngPlus, Touche::RngMoins, Touche::Direct, Touche::Menu, Touche::Clr, Touche::Ent];
    for ((x, y), t) in touches().1.into_iter().zip(noms_droite) {
        let pos = POS + Vec3::new(x, y, 0.002);
        p.spawn((Mesh3d(m_touche_d.clone()), MeshMaterial3d(touche.clone()), Transform::from_translation(pos), t, ReposTouche(pos)))
            .observe(touche_bas)
            .observe(touche_haut)
            .observe(touche_sortie);
    }
    // Bouton double (grand et petit) en bas à droite, bouton de volume en haut à gauche.
    let metal = materials.add(StandardMaterial { base_color: Color::srgb(0.07, 0.07, 0.075), perceptual_roughness: 0.45, metallic: 0.3, ..default() });
    let face_z = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let (kx, ky) = bouton_double();
    for (r, l, z, t) in [(0.0095, 0.010, 0.005, Touche::Grand), (0.0058, 0.017, 0.0085, Touche::Petit)] {
        let pos = POS + Vec3::new(kx, ky, z);
        p.spawn((Mesh3d(meshes.add(Cylinder::new(r, l))), MeshMaterial3d(metal.clone()), Transform::from_translation(pos).with_rotation(face_z), t, ReposTouche(pos)))
            .observe(touche_bas)
            .observe(touche_haut)
            .observe(touche_sortie);
    }
    p.spawn((Mesh3d(meshes.add(Rectangle::new(LARGEUR, h))), MeshMaterial3d(ecran), Transform::from_translation(POS + Vec3::Z * 0.0006), NotShadowCaster, Ecran));
}

/// Clic sur une touche : elle s'enfonce, l'action est faite à l'image suivante.
fn touche_bas(trigger: Trigger<Pointer<Down>>, mut q: Query<(&Touche, &ReposTouche, &mut Transform)>, mut etat: ResMut<GpsEtat>) {
    let bouton = trigger.event().button;
    if bouton == PointerButton::Middle {
        return;
    }
    let Ok((t, repos, mut tr)) = q.get_mut(trigger.entity()) else { return };
    tr.translation = repos.0 - Vec3::Z * 0.0012;
    etat.appuis.push((*t, bouton == PointerButton::Secondary));
}

fn touche_haut(trigger: Trigger<Pointer<Up>>, mut q: Query<(&ReposTouche, &mut Transform)>) {
    if let Ok((repos, mut tr)) = q.get_mut(trigger.entity()) {
        tr.translation = repos.0;
    }
}

fn touche_sortie(trigger: Trigger<Pointer<Out>>, mut q: Query<(&ReposTouche, &mut Transform)>) {
    if let Ok((repos, mut tr)) = q.get_mut(trigger.entity()) {
        tr.translation = repos.0;
    }
}

/// Touches (centres en m, relatifs au centre de l'écran) : rangée du bas
/// (pages) et colonne de droite (RNG ▲, RNG ▼, D→, MENU, CLR, ENT).
fn touches() -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let h = LARGEUR * H / W;
    let y_bas = -h / 2.0 - MARGES[3] * 0.52;
    let bas = (0..5).map(|k| (-LARGEUR / 2.0 + 0.020 + k as f32 * (LARGEUR - 0.040) / 4.0, y_bas)).collect();
    let x_d = LARGEUR / 2.0 + MARGES[1] * 0.5;
    let droite = (0..6).map(|k| (x_d, h / 2.0 - 0.009 - k as f32 * 0.0135)).collect();
    (bas, droite)
}

/// Centre du bouton double (m, relatif au centre de l'écran).
fn bouton_double() -> (f32, f32) {
    let h = LARGEUR * H / W;
    (LARGEUR / 2.0 + MARGES[1] * 0.5, -h / 2.0 - MARGES[3] * 0.2)
}

/// Façade peinte : anthracite, cadre noir de l'écran, inscriptions des
/// touches, marque. Toile en millimètres.
fn facade_peinte() -> Image {
    use crate::instruments::dessin::{alpha, melange, rgb, Ancre, Toile};
    let h = LARGEUR * H / W;
    let [mg, md, mh, mb] = MARGES;
    let (lf, hf) = ((LARGEUR + mg + md) * 1000.0, (h + mh + mb) * 1000.0);
    let mut t = Toile::new(lf / 2.0, hf / 2.0, 6.0);
    // Repère de la toile : centre de la façade ; écran décalé.
    let ecran = Vec2::new(-(md - mg) / 2.0, -(mh - mb) / 2.0) * 1000.0;
    let mm = |x: f32, y: f32| ecran + Vec2::new(x, y) * 1000.0;
    let blanc = rgb(0.95, 0.95, 0.96);
    let gris = rgb(0.55, 0.57, 0.60);
    t.fond(|p| melange(rgb(0.17, 0.175, 0.185), rgb(0.10, 0.10, 0.11), (0.5 - p.y / hf).clamp(0.0, 1.0)));
    // Chanfrein clair en haut, ombre en bas.
    t.forme(Vec2::new(-lf / 2.0, hf / 2.0 - 1.2), Vec2::new(lf / 2.0, hf / 2.0), |p| hf / 2.0 - 1.2 - p.y, |_| rgb(0.28, 0.29, 0.30));
    t.forme(Vec2::new(-lf / 2.0, -hf / 2.0), Vec2::new(lf / 2.0, -hf / 2.0 + 1.2), |p| p.y - (-hf / 2.0 + 1.2), |_| rgb(0.05, 0.05, 0.055));
    // Cadre de l'écran (noir, coins arrondis).
    t.rect_arrondi(ecran, Vec2::new(LARGEUR * 500.0 + 2.2, h * 500.0 + 2.2), 2.5, rgb(0.01, 0.01, 0.012));
    // Marque (haut gauche) et nom de page.
    t.texte_ex("DIAM'S NAV", mm(-LARGEUR / 2.0, h / 2.0) + Vec2::new(1.0, mh * 500.0 + 0.6), 3.6, 0.0, Ancre::Gauche, 1.0, 0.25, blanc);
    t.texte_ex("GPS", mm(LARGEUR / 2.0, h / 2.0) + Vec2::new(-1.0, mh * 500.0 + 0.6), 2.6, 0.0, Ancre::Droite, 1.0, 0.25, gris);
    // Inscriptions des touches (au-dessus de chacune).
    let (bas, droite) = touches();
    for ((x, y), nom) in bas.iter().zip(["CDI", "OBS", "MSG", "FPL", "PROC"]) {
        t.texte_ex(nom, mm(*x, *y) + Vec2::new(0.0, 5.3), 2.9, 0.0, Ancre::Centre, 1.0, 0.15, blanc);
    }
    for ((x, y), nom) in droite.iter().zip(["RNG ▲", "RNG ▼", "D→", "MENU", "CLR", "ENT"]) {
        t.texte_ex(nom, mm(*x, *y) + Vec2::new(0.0, 5.0), 2.6, 0.0, Ancre::Centre, 1.0, 0.1, blanc);
    }
    // Bouton double : anneau gravé et inscription.
    let (kx, ky) = bouton_double();
    t.anneau(mm(kx, ky), 10.5, 11.2, alpha(rgb(0.0, 0.0, 0.0), 0.6));
    t.texte_ex("PUSH CRSR", mm(kx, ky) + Vec2::new(0.0, -12.0), 2.3, 0.0, Ancre::Centre, 1.0, 0.1, gris);
    t.image()
}

#[allow(clippy::too_many_arguments)]
fn maj_gps(
    mut commands: Commands,
    time: Res<Time>,
    sim: Res<Sim>,
    clock: Res<crate::world::GameClock>,
    in_flight: Res<crate::pages::InFlight>,
    mut trace: ResMut<Trace>,
    mut images: ResMut<Assets<Image>>,
    image: Res<GpsImage>,
    mut cam: Query<&mut Camera, With<GpsCam>>,
    mut objets: ParamSet<(
        Query<&mut Transform, With<Piste>>,
        Query<&mut Transform, With<Terrain>>,
        Query<&mut Transform, With<Ctr>>,
        Query<(&Repere, &mut Transform)>,
        Query<(&PointTrace, &mut Transform, &mut Visibility)>,
        Query<&mut Transform, With<Avion>>,
        Query<&mut Visibility, With<Eteint>>,
        Query<(&Balise, &mut Transform)>,
    )>,
    mut traits: Query<(&Trait, &mut Transform), (Without<Piste>, Without<Terrain>, Without<Ctr>, Without<Repere>, Without<PointTrace>, Without<Avion>, Without<Balise>, Without<FondCarte>)>,
    mut fond: Query<(&mut Sprite, &mut Transform), (With<FondCarte>, Without<Piste>, Without<Terrain>, Without<Ctr>, Without<Repere>, Without<PointTrace>, Without<Avion>, Without<Balise>)>,
    mut champs: Query<(&Champ, &mut Text2d)>,
    mut etat: ResMut<GpsEtat>,
    mut vues: Query<(&Vue, &mut Visibility), (Without<PointTrace>, Without<Eteint>)>,
    mut cases: Query<(&CasePage, &mut Sprite), Without<FondCarte>>,
) {
    let actif = in_flight.0;
    for mut c in &mut cam {
        if c.is_active != actif {
            c.is_active = actif;
        }
    }
    if !actif {
        return;
    }
    // Fond de carte : dessiné une fois par région, dans un fil à part.
    let region = crate::region::r();
    if trace.fond.as_deref() != Some(region.oaci.as_str()) {
        let pret = FOND_PRET.lock().ok().and_then(|mut f| f.take());
        match pret {
            Some((oaci, octets)) if oaci == region.oaci => {
                let h = images.add(crate::carte_nav::image(&crate::carte_nav::NAV, octets));
                for (mut s, _) in &mut fond {
                    s.image = h.clone();
                    s.color = Color::WHITE;
                }
                trace.fond = Some(oaci);
                trace.en_cours = false;
            }
            _ if !trace.en_cours => {
                trace.en_cours = true;
                std::thread::spawn(move || {
                    let octets = crate::region::avec_region(region, dessiner_fond);
                    if let Ok(mut f) = FOND_PRET.lock() {
                        *f = Some((region.oaci.clone(), octets));
                    }
                });
            }
            _ => {}
        }
    }

    let s = &sim.0.state;
    let t = &sim.0.telemetry;
    let allume = t.electrical_on && sim.0.avionics_on;
    for mut v in &mut objets.p6() {
        v.set_if_neq(if allume { Visibility::Hidden } else { Visibility::Inherited });
    }
    export_gps(&time, &mut trace.export, &mut commands, &image);
    if !allume {
        return;
    }
    // Appuis programmés (captures) : `ACADEMIE_GPS_TOUCHES=RNG-@4,MENU@8`.
    if etat.programme.is_none() {
        etat.programme = Some(
            std::env::var("ACADEMIE_GPS_TOUCHES")
                .unwrap_or_default()
                .split(',')
                .filter_map(|x| {
                    let (nom, t) = x.split_once('@')?;
                    Some((Touche::depuis_nom(nom)?, t.trim().parse().ok()?))
                })
                .collect(),
        );
    }
    etat.t += time.delta_secs();
    let maintenant = etat.t;
    let dus: Vec<Touche> = etat.programme.as_ref().map(|p| p.iter().filter(|(_, t)| *t <= maintenant).map(|(k, _)| *k).collect()).unwrap_or_default();
    if let Some(p) = etat.programme.as_mut() {
        p.retain(|(_, t)| *t > maintenant);
    }
    for k in dus {
        etat.appuis.push((k, false));
    }
    let appuis = std::mem::take(&mut etat.appuis);
    for (k, arriere) in appuis {
        let m = trace.m_px;
        etat.appliquer(k, arriere, m);
    }
    if let Some((_, t)) = etat.message.as_mut() {
        *t -= time.delta_secs();
    }
    if etat.message.as_ref().is_some_and(|(_, t)| *t <= 0.0) {
        etat.message = None;
    }
    for (v, mut vis) in &mut vues {
        let montre = match v {
            Vue::Page(p) => *p == etat.page,
            Vue::Message => etat.message.is_some(),
        };
        vis.set_if_neq(if montre { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (c, mut sp) in &mut cases {
        sp.color = if c.0 == etat.page { CYAN } else { Color::srgb(0.25, 0.32, 0.38) };
    }

    let (n0, e0) = (s.position.x, s.position.y);
    let v = Vec2::new(s.velocity.x, s.velocity.y);
    let gs_kt = v.length() * 1.943_84;
    let trk = if gs_kt > 3.0 { v.y.atan2(v.x).to_degrees().rem_euclid(360.0) } else { s.heading_deg().rem_euclid(360.0) };
    let dest = pos_dest(etat.dest);
    let (dn, de) = (dest[0] - n0, dest[1] - e0);
    let dist_m = (dn * dn + de * de).sqrt();
    let brg = de.atan2(dn).to_degrees().rem_euclid(360.0);

    // Échelle : choisie au RNG, sinon serrée près du but, plus large en navigation.
    let cible = match etat.portee {
        Some(i) => PORTEES[i] * 1852.0 / R_ECHELLE,
        None => (dist_m / 120.0).clamp(15.0, 140.0),
    };
    trace.m_px = if trace.m_px <= 0.0 { cible } else { trace.m_px + (cible - trace.m_px) * (time.delta_secs() * 0.8).min(1.0) };
    let m_px = trace.m_px;

    // Trace : un point toutes les 2 s, dès que l'avion roule.
    trace.t += time.delta_secs();
    if trace.t >= TRACE_DT && gs_kt > 2.0 {
        trace.t = 0.0;
        trace.points.push(Vec2::new(n0, e0));
        if trace.points.len() > TRACE_N {
            trace.points.remove(0);
        }
    }

    // Fond : image de 50 m/px à placer et mettre à l'échelle.
    use crate::carte_nav::NAV;
    for (mut sp, mut tr) in &mut fond {
        let c = carte((NAV.n0 + NAV.n1) / 2.0, (NAV.e0 + NAV.e1) / 2.0, n0, e0, m_px);
        tr.translation = c.extend(-5.0);
        sp.custom_size = Some(Vec2::new((NAV.e1 - NAV.e0) / m_px, (NAV.n1 - NAV.n0) / m_px));
    }

    let hdg = rwy_hdg_deg().to_radians();
    for mut tr in &mut objets.p0() {
        let c = carte(rwy_center_n(), rwy_center_e(), n0, e0, m_px);
        tr.translation = c.extend(2.0);
        tr.rotation = Quat::from_rotation_z(-hdg);
        tr.scale = Vec3::new((rwy_width() * 2.0 / m_px).max(3.0), (rwy_len() / m_px).max(10.0), 1.0);
    }
    for mut tr in &mut objets.p1() {
        tr.translation = carte(rwy_center_n(), rwy_center_e(), n0, e0, m_px).extend(3.0);
    }
    for mut tr in &mut objets.p2() {
        tr.translation = carte(rwy_center_n(), rwy_center_e(), n0, e0, m_px).extend(1.0);
        tr.scale = Vec3::splat(CTR_M / m_px);
    }
    for (r, mut tr) in &mut objets.p3() {
        let (_, lat, lon) = REPERES[r.0];
        let (n, e) = crate::region::geo_to_local(lat, lon);
        tr.translation = carte(n, e, n0, e0, m_px).extend(4.0);
    }
    for (b, mut tr) in &mut objets.p7() {
        tr.translation = carte(b.0[0], b.0[1], n0, e0, m_px).extend(4.5);
    }
    let pts = trace.points.clone();
    for (p, mut tr, mut vis) in &mut objets.p4() {
        match pts.get(p.0) {
            Some(q) => {
                tr.translation = carte(q.x, q.y, n0, e0, m_px).extend(1.5);
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for mut tr in &mut objets.p5() {
        tr.rotation = Quat::from_rotation_z(-trk.to_radians());
    }
    // Route directe et vecteur de route (distance parcourue en une minute).
    let avion = carte(n0, e0, n0, e0, m_px);
    let terrain = carte(dest[0], dest[1], n0, e0, m_px);
    let vecteur = avion + Vec2::new(trk.to_radians().sin(), trk.to_radians().cos()) * (gs_kt * 1852.0 / 60.0 / m_px).max(12.0);
    for (tr_kind, mut tr) in &mut traits {
        let (a, b, ep, z) = match tr_kind {
            Trait::Direct => (avion, terrain, 2.4, 2.5),
            Trait::Vecteur => (avion, vecteur, 1.4, 6.0),
        };
        let d = b - a;
        tr.translation = ((a + b) / 2.0).extend(z);
        tr.rotation = Quat::from_rotation_z(d.y.atan2(d.x));
        tr.scale = Vec3::new(d.length().max(0.01), ep, 1.0);
    }

    let alt_ft = sim.0.indicated_altitude() * 3.280_84;
    let nm = dist_m / 1852.0;
    let ete = if gs_kt > 20.0 {
        let min = nm / gs_kt * 60.0;
        format!("{:02}:{:02}", min.floor() as i32, ((min.fract()) * 60.0).floor() as i32)
    } else {
        "--:--".into()
    };
    let mag = |a: f32| crate::instruments::magnetique(a);
    let heure = {
        let m = (clock.hours * 60.0) as i32;
        format!("{:02}:{:02} LT", (m / 60) % 24, m % 60)
    };
    let r = crate::region::r();
    let org = crate::radio::organisme();
    let (lat, lon) = crate::region::local_to_geo(n0, e0);
    let page1 = format!(
        "{}   {}\n{}\n\nÉLÉV       {:.0} FT\nPISTE      {:02.0}/{:02.0}   {:.0} m\nTOUR       {:.2}\nSOL        {:.2}\nILS 05     110.30\nVOR BZ     113.10\n\nRLM {:03.0}°   {:.1} NM",
        r.oaci,
        r.terrain.to_uppercase(),
        r.atc.to_uppercase(),
        r.elev * 3.280_84,
        (mag(rwy_hdg_deg()) / 10.0).round(),
        ((mag(rwy_hdg_deg()) + 180.0) % 360.0 / 10.0).round(),
        rwy_len(),
        org.tour,
        org.sol,
        mag((rwy_center_e() - e0).atan2(rwy_center_n() - n0).to_degrees().rem_euclid(360.0)),
        (rwy_center_e() - e0).hypot(rwy_center_n() - n0) / 1852.0,
    );
    let page2 = format!(
        "POSITION\n{}\n{}\n\nALT GPS    {:.0} FT\nVITESSE    {:.0} KT\nVARIO      {:+.0} FT/MIN\nHEURE      {}\n\nSATELLITES 8   PRÉCISION 4 m",
        dms(lat, 'N', 'S', 2),
        dms(lon, 'E', 'W', 3),
        s.altitude() * 3.280_84,
        gs_kt,
        s.vertical_speed() * 196.850_4,
        heure,
    );
    for (champ, mut txt) in &mut champs {
        let val = match champ {
            Champ::Gs => format!("{gs_kt:.0}"),
            Champ::Dtk => format!("{:03.0}", mag(brg)),
            Champ::Trk => format!("{:03.0}", mag(trk)),
            Champ::Dist => format!("{nm:.1}"),
            Champ::Ete => ete.clone(),
            Champ::Alt => format!("{:.0}", (alt_ft / 10.0).round() * 10.0),
            Champ::Echelle => {
                let r = echelle_ronde(m_px);
                if r < 1.0 { format!("{r:.1}") } else { format!("{r:.0}") }
            }
            Champ::Heure => heure.clone(),
            Champ::Titre => PAGES[etat.page].to_string(),
            Champ::Dest => format!("D→ {}", nom_dest(etat.dest)),
            Champ::Page(1) => page1.clone(),
            Champ::Page(_) => page2.clone(),
            Champ::Message => etat.message.as_ref().map(|m| m.0.clone()).unwrap_or_default(),
        };
        if txt.0 != val {
            txt.0 = val;
        }
    }
}

/// Outil de capture : avec `ACADEMIE_CAPTURES`, l'écran du GPS est aussi
/// enregistré (`gps_<t>s.png` dans `ACADEMIE_CAPTURES_DOSSIER`).
fn export_gps(time: &Time, etat: &mut (f32, usize), commands: &mut Commands, image: &GpsImage) {
    let Ok(liste) = std::env::var("ACADEMIE_CAPTURES") else { return };
    etat.0 += time.delta_secs();
    let instants: Vec<f32> = liste.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if let Some(&ti) = instants.get(etat.1) {
        if etat.0 >= ti {
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            let dossier = std::env::var("ACADEMIE_CAPTURES_DOSSIER").unwrap_or_else(|_| ".".into());
            commands.spawn(Screenshot::image(image.0.clone())).observe(save_to_disk(format!("{dossier}/gps_{:05.1}s.png", ti)));
            etat.1 += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carte_nord_en_haut_est_a_droite() {
        let c = carte(1000.0, 0.0, 0.0, 0.0, 10.0) - ORIGINE;
        assert!((c.y - CARTE_Y - 100.0).abs() < 1e-3 && (c.x - CARTE_X).abs() < 1e-3);
        let c = carte(0.0, 500.0, 0.0, 0.0, 10.0) - ORIGINE;
        assert!((c.x - CARTE_X - 50.0).abs() < 1e-3);
    }

    #[test]
    fn ecran_cote_instructeur() {
        // À droite de l'axe (x > 0), du côté du siège droit (œil instructeur ≈ +0,28 m).
        assert!(POS.x > 0.2 && POS.x - LARGEUR / 2.0 - MARGES[0] > 0.18);
    }

    #[test]
    fn echelle_ronde_proche() {
        assert_eq!(echelle_ronde(5.0 * 1852.0 / R_ECHELLE), 5.0);
        assert_eq!(echelle_ronde(1.1 * 1852.0 / R_ECHELLE), 1.0);
    }

    #[test]
    fn touches_du_gps() {
        let mut e = GpsEtat::default();
        // Depuis l'échelle automatique (≈ 5 NM), RNG ▼ passe à 3 NM, RNG ▲ revient à 5.
        let m = 5.0 * 1852.0 / R_ECHELLE;
        e.appliquer(Touche::RngMoins, false, m);
        assert_eq!(e.portee.map(|i| PORTEES[i]), Some(3.0));
        e.appliquer(Touche::RngPlus, false, m);
        assert_eq!(e.portee.map(|i| PORTEES[i]), Some(5.0));
        // CLR : retour à l'automatique (avec un message), puis CLR efface le message.
        e.appliquer(Touche::Clr, false, m);
        assert!(e.portee.is_none() && e.message.is_some());
        e.appliquer(Touche::Clr, false, m);
        assert!(e.message.is_none());
        // Pages : MENU avance, clic droit sur le bouton recule, PROC va au terrain.
        e.appliquer(Touche::Menu, false, m);
        assert_eq!(e.page, 1);
        e.appliquer(Touche::Grand, true, m);
        assert_eq!(e.page, 0);
        e.appliquer(Touche::Petit, true, m);
        assert_eq!(e.page, PAGES.len() - 1);
        e.appliquer(Touche::Proc, false, m);
        assert_eq!(e.page, 1);
        // D→ : terrain → VOR → NDB → terrain.
        for attendu in [1, 2, 0] {
            e.appliquer(Touche::Direct, false, m);
            assert_eq!(e.dest, attendu);
        }
        assert_eq!(Touche::depuis_nom("rng-"), Some(Touche::RngMoins));
    }

    #[test]
    fn coordonnees_lisibles() {
        assert_eq!(dms(-4.26, 'N', 'S', 2), "S 04°15.60'");
        assert_eq!(dms(15.25, 'E', 'W', 3), "E 015°15.00'");
    }

    #[test]
    fn touches_sur_la_facade() {
        let h = LARGEUR * H / W;
        let (bas, droite) = touches();
        for (x, y) in bas {
            assert!(x.abs() < LARGEUR / 2.0 && y < -h / 2.0 && y > -h / 2.0 - MARGES[3]);
        }
        for (x, _) in droite {
            assert!(x > LARGEUR / 2.0 && x < LARGEUR / 2.0 + MARGES[1]);
        }
        let img = facade_peinte();
        assert!(img.width() > 500);
    }
}
