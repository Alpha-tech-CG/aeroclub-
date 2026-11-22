//! GPS de navigation « DIAM'S NAV » du Diam's PI 01, monté sur le tableau
//! côté instructeur (devant le siège DROIT).
//!
//! Comme les instruments, l'écran est dessiné en 2D par une caméra dédiée qui
//! rend dans une TEXTURE (`GpsImage`) ; `cockpit.rs` pose cette texture sur un
//! boîtier à droite du tableau. Contenu : carte mobile nord en haut (piste de
//! Maya-Maya, zone de contrôle, repères visuels de la ville, trace de l'avion)
//! et bandeau de données : vitesse sol, route, altitude, distance et
//! relèvement du terrain, temps estimé.
//!
//! Alimenté par le bus avionique (master + avionique), comme les radios.

use bevy::prelude::*;
use bevy::render::camera::{ClearColorConfig, RenderTarget, ScalingMode};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;
use bevy::sprite::Anchor;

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
/// Hauteur du bandeau du haut et du bandeau de données du bas (px).
const BARRE_HAUT: f32 = 26.0;
const BARRE_BAS: f32 = 74.0;
/// Centre de la carte (l'avion) : au milieu de la zone carte.
const CARTE_Y: f32 = (BARRE_BAS - BARRE_HAUT) / 2.0;

/// Écran dans le repère du nœud « Tableau » du cockpit (m) : à droite de la
/// pile radio, au-dessus du volant de droite, face à l'instructeur.
pub(crate) const POS: Vec3 = Vec3::new(0.338, 0.618, -1.200);
/// Largeur de la dalle (m) ; la hauteur suit les proportions de l'écran.
pub(crate) const LARGEUR: f32 = 0.165;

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

#[derive(Resource)]
pub(crate) struct GpsImage(pub(crate) Handle<Image>);

impl FromWorld for GpsImage {
    fn from_world(world: &mut World) -> Self {
        let size = Extent3d { width: (W * ECH) as u32, height: (H * ECH) as u32, depth_or_array_layers: 1 };
        let mut img =
            Image::new_fill(size, TextureDimension::D2, &[6, 10, 16, 255], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        img.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        Self(world.resource_mut::<Assets<Image>>().add(img))
    }
}

pub(crate) struct GpsPlugin;

impl Plugin for GpsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpsImage>()
            .init_resource::<Trace>()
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
#[derive(Component, Clone, Copy, PartialEq)]
enum Champ {
    Gs,
    Trk,
    Alt,
    Dist,
    Echelle,
    Ete,
}

/// Trace de l'avion (nord, est), la plus récente à la fin.
#[derive(Resource, Default)]
struct Trace {
    points: Vec<Vec2>,
    t: f32,
    /// Échelle de la carte (m par px), lissée.
    m_px: f32,
}

/// Position (nord, est) → point de la carte (px), avion au centre, nord en haut.
fn carte(n: f32, e: f32, n0: f32, e0: f32, m_px: f32) -> Vec2 {
    ORIGINE + Vec2::new((e - e0) / m_px, CARTE_Y + (n - n0) / m_px)
}

fn setup_gps(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
    image: Res<GpsImage>,
) {
    let couche = RenderLayers::layer(COUCHE);
    commands.spawn((
        Camera2d,
        Camera {
            order: -2,
            target: RenderTarget::Image(image.0.clone()),
            clear_color: ClearColorConfig::Custom(Color::srgb(0.05, 0.09, 0.13)),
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

    let carre = meshes.add(Rectangle::new(1.0, 1.0));
    let mat = |m: &mut Assets<ColorMaterial>, c: Color| m.add(c);
    let piste = mat(&mut mats, Color::srgb(0.92, 0.92, 0.95));
    let magenta = mat(&mut mats, Color::srgb(0.95, 0.25, 0.85));
    let ctr = mat(&mut mats, Color::srgba(0.35, 0.60, 1.0, 0.75));
    let repere = mat(&mut mats, Color::srgb(0.98, 0.78, 0.20));
    let trace = mat(&mut mats, Color::srgb(0.30, 0.85, 1.0));
    let avion = mat(&mut mats, Color::WHITE);
    let barre = mat(&mut mats, Color::srgb(0.02, 0.03, 0.05));
    let filet = mat(&mut mats, Color::srgb(0.20, 0.30, 0.40));
    let noir = mat(&mut mats, Color::BLACK);
    let texte = |s: &str, taille: f32, c: Color| (Text2d::new(s), TextFont { font_size: taille, ..default() }, TextColor(c));
    let cyan = Color::srgb(0.30, 0.85, 1.0);
    let gris = Color::srgb(0.60, 0.66, 0.72);

    // Zone de contrôle, terrain, piste (repositionnés à chaque image).
    commands.spawn((Mesh2d(meshes.add(Annulus::new(1.0, 1.015))), MeshMaterial2d(ctr), Transform::default(), couche.clone(), Ctr));
    commands.spawn((Mesh2d(meshes.add(Annulus::new(9.0, 11.0))), MeshMaterial2d(magenta.clone()), Transform::default(), couche.clone(), Terrain));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(piste), Transform::default(), couche.clone(), Piste));
    commands
        .spawn((Transform::default(), Visibility::default(), couche.clone(), Terrain))
        .with_children(|p| {
            p.spawn((texte(&crate::region::r().oaci, 13.0, Color::srgb(0.95, 0.45, 0.90)), Anchor::CenterLeft, Transform::from_xyz(14.0, 10.0, 0.0), couche.clone()));
        });
    for (i, (nom, _, _)) in REPERES.iter().enumerate() {
        commands
            .spawn((Mesh2d(meshes.add(Circle::new(3.5))), MeshMaterial2d(repere.clone()), Transform::default(), couche.clone(), Repere(i)))
            .with_children(|p| {
                p.spawn((texte(nom, 11.0, Color::srgb(0.98, 0.82, 0.35)), Anchor::CenterLeft, Transform::from_xyz(6.0, 0.0, 0.1), couche.clone()));
            });
    }
    let m_point = meshes.add(Circle::new(1.6));
    for i in 0..TRACE_N {
        commands.spawn((Mesh2d(m_point.clone()), MeshMaterial2d(trace.clone()), Transform::default(), Visibility::Hidden, couche.clone(), PointTrace(i)));
    }
    // Symbole avion : flèche blanche au centre de la carte.
    let fleche = Mesh::from(Triangle2d::new(Vec2::new(0.0, 11.0), Vec2::new(-7.0, -8.0), Vec2::new(7.0, -8.0)));
    commands.spawn((Mesh2d(meshes.add(fleche)), MeshMaterial2d(avion), Transform::from_translation((ORIGINE + Vec2::Y * CARTE_Y).extend(5.0)), couche.clone(), Avion));

    // Bandeau du haut : nom de l'appareil et échelle.
    let haut = ORIGINE.y + H / 2.0 - BARRE_HAUT / 2.0;
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(barre.clone()), Transform::from_xyz(ORIGINE.x, haut, 8.0).with_scale(Vec3::new(W, BARRE_HAUT, 1.0)), couche.clone()));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(filet.clone()), Transform::from_xyz(ORIGINE.x, haut - BARRE_HAUT / 2.0, 8.5).with_scale(Vec3::new(W, 1.5, 1.0)), couche.clone()));
    commands.spawn((texte("DIAM'S NAV", 15.0, cyan), Anchor::CenterLeft, Transform::from_xyz(ORIGINE.x - W / 2.0 + 10.0, haut, 9.0), couche.clone()));
    commands.spawn((texte("", 13.0, gris), Anchor::CenterRight, Transform::from_xyz(ORIGINE.x + W / 2.0 - 10.0, haut, 9.0), couche.clone(), Champ::Echelle));

    // Bandeau de données du bas : 3 colonnes × 2 lignes.
    let bas = ORIGINE.y - H / 2.0 + BARRE_BAS / 2.0;
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(barre), Transform::from_xyz(ORIGINE.x, bas, 8.0).with_scale(Vec3::new(W, BARRE_BAS, 1.0)), couche.clone()));
    commands.spawn((Mesh2d(carre.clone()), MeshMaterial2d(filet), Transform::from_xyz(ORIGINE.x, bas + BARRE_BAS / 2.0, 8.5).with_scale(Vec3::new(W, 1.5, 1.0)), couche.clone()));
    let champs = [
        ("GS", Champ::Gs, 0, 0),
        ("TRK", Champ::Trk, 1, 0),
        ("ALT", Champ::Alt, 2, 0),
        (crate::region::r().oaci.as_str(), Champ::Dist, 0, 1),
        ("ETE", Champ::Ete, 2, 1),
    ];
    for (titre, champ, col, lig) in champs {
        let x = ORIGINE.x - W / 2.0 + 12.0 + col as f32 * (W / 3.0);
        let y = bas + 18.0 - lig as f32 * 34.0;
        commands.spawn((texte(titre, 12.0, gris), Anchor::CenterLeft, Transform::from_xyz(x, y, 9.0), couche.clone()));
        let dx = if titre.len() > 3 { 44.0 } else { 34.0 };
        commands.spawn((texte("---", 20.0, Color::srgb(0.35, 1.0, 0.45)), Anchor::CenterLeft, Transform::from_xyz(x + dx, y, 9.0), couche.clone(), champ));
    }

    // Cache noir : écran éteint (avionique coupée).
    commands.spawn((Mesh2d(carre), MeshMaterial2d(noir), Transform::from_xyz(ORIGINE.x, ORIGINE.y, 20.0).with_scale(Vec3::new(W + 4.0, H + 4.0, 1.0)), couche, Eteint));
}

/// Dalle 3D du GPS (boîtier + écran), à poser parmi les enfants du nœud
/// « Tableau » du cockpit.
pub(crate) fn poser_ecran(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    image: &GpsImage,
) {
    use bevy::pbr::NotShadowCaster;
    let h = LARGEUR * H / W;
    let boitier = materials.add(StandardMaterial { base_color: Color::srgb(0.05, 0.05, 0.06), perceptual_roughness: 0.55, ..default() });
    let ecran = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(image.0.clone()),
        unlit: true,
        ..default()
    });
    // Boîtier encastré : un peu plus grand que la dalle, avec un rebord.
    p.spawn((
        Mesh3d(meshes.add(Cuboid::new(LARGEUR + 0.024, h + 0.030, 0.03))),
        MeshMaterial3d(boitier.clone()),
        Transform::from_translation(POS - Vec3::Z * 0.016),
    ));
    // Bandeau de boutons sous l'écran.
    let bouton = materials.add(StandardMaterial { base_color: Color::srgb(0.18, 0.19, 0.21), perceptual_roughness: 0.6, ..default() });
    let m_bouton = meshes.add(Cuboid::new(0.018, 0.007, 0.006));
    for k in 0..5 {
        let x = POS.x - LARGEUR / 2.0 + 0.02 + k as f32 * (LARGEUR - 0.04) / 4.0;
        p.spawn((Mesh3d(m_bouton.clone()), MeshMaterial3d(bouton.clone()), Transform::from_xyz(x, POS.y - h / 2.0 - 0.0085, POS.z + 0.001)));
    }
    p.spawn((Mesh3d(meshes.add(Rectangle::new(LARGEUR, h))), MeshMaterial3d(ecran), Transform::from_translation(POS), NotShadowCaster, Ecran));
}

#[allow(clippy::too_many_arguments)]
fn maj_gps(
    time: Res<Time>,
    sim: Res<Sim>,
    in_flight: Res<crate::pages::InFlight>,
    mut trace: ResMut<Trace>,
    mut cam: Query<&mut Camera, With<GpsCam>>,
    mut objets: ParamSet<(
        Query<&mut Transform, With<Piste>>,
        Query<&mut Transform, With<Terrain>>,
        Query<&mut Transform, With<Ctr>>,
        Query<(&Repere, &mut Transform)>,
        Query<(&PointTrace, &mut Transform, &mut Visibility)>,
        Query<&mut Transform, With<Avion>>,
        Query<&mut Visibility, With<Eteint>>,
    )>,
    mut champs: Query<(&Champ, &mut Text2d)>,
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
    let s = &sim.0.state;
    let t = &sim.0.telemetry;
    let allume = t.electrical_on && sim.0.avionics_on;
    for mut v in &mut objets.p6() {
        v.set_if_neq(if allume { Visibility::Hidden } else { Visibility::Inherited });
    }
    if !allume {
        return;
    }
    let (n0, e0) = (s.position.x, s.position.y);
    let v = Vec2::new(s.velocity.x, s.velocity.y);
    let gs_kt = v.length() * 1.943_84;
    let trk = if gs_kt > 3.0 { v.y.atan2(v.x).to_degrees().rem_euclid(360.0) } else { s.heading_deg().rem_euclid(360.0) };
    let (dn, de) = (rwy_center_n() - n0, rwy_center_e() - e0);
    let dist_m = (dn * dn + de * de).sqrt();
    let brg = de.atan2(dn).to_degrees().rem_euclid(360.0);

    // Échelle : serrée près du terrain, plus large en navigation.
    let cible = (dist_m / 140.0).clamp(18.0, 120.0);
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

    let hdg = rwy_hdg_deg().to_radians();
    for mut tr in &mut objets.p0() {
        let c = carte(rwy_center_n(), rwy_center_e(), n0, e0, m_px);
        tr.translation = c.extend(2.0);
        tr.rotation = Quat::from_rotation_z(-hdg);
        tr.scale = Vec3::new((rwy_width() * 2.0 / m_px).max(3.0), rwy_len() / m_px, 1.0);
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

    let alt_ft = sim.0.indicated_altitude() * 3.280_84;
    let nm = dist_m / 1852.0;
    let ete = if gs_kt > 20.0 { format!("{:02.0}:{:02.0}", (nm / gs_kt * 60.0).floor(), (nm / gs_kt * 3600.0) % 60.0) } else { "--:--".into() };
    for (champ, mut txt) in &mut champs {
        let val = match champ {
            Champ::Gs => format!("{gs_kt:.0} KT"),
            Champ::Trk => format!("{trk:03.0}"),
            Champ::Alt => format!("{alt_ft:.0} FT"),
            Champ::Dist => format!("{nm:.1} NM {brg:03.0}"),
            Champ::Ete => ete.clone(),
            Champ::Echelle => format!("{:.1} NM", W * m_px / 1852.0 / 2.0),
        };
        if txt.0 != val {
            txt.0 = val;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carte_nord_en_haut_est_a_droite() {
        let c = carte(1000.0, 0.0, 0.0, 0.0, 10.0) - ORIGINE;
        assert!((c.y - CARTE_Y - 100.0).abs() < 1e-3 && c.x.abs() < 1e-3);
        let c = carte(0.0, 500.0, 0.0, 0.0, 10.0) - ORIGINE;
        assert!((c.x - 50.0).abs() < 1e-3);
    }

    #[test]
    fn ecran_cote_instructeur() {
        // À droite de l'axe (x > 0), du côté du siège droit (œil instructeur ≈ +0,28 m).
        assert!(POS.x > 0.2 && POS.x - LARGEUR / 2.0 > 0.18);
    }
}
