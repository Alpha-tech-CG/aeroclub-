//! Bâtiment de l'aéroclub APV à Maya-Maya, côté aérogare : deux niveaux,
//! bandeaux vitrés, bandes marine et or, auvent d'entrée, mâts, et l'enseigne
//! « APV · AÉROCLUB » sur le toit, face à la piste.
//!
//! L'enseigne est du texte d'interface rendu une fois dans une image (caméra
//! d'interface hors écran), puis posé comme texture.

use bevy::prelude::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};

use crate::cinematique::monde;
use crate::pages::UiFonts;

/// Position du bâtiment (repère piste : le long de l'axe, latéral) — derrière
/// l'aire de trafic principale, entre la tour et le bout de l'aire.
/// À Maya-Maya : (−420, 705), 115 m derrière la place de l'élève ; ailleurs,
/// même recul derrière la 1re place de parking de la région.
pub(crate) fn aeroclub() -> (f32, f32) {
    let p = crate::aerodrome::places_parking()[0];
    (p.0, p.1 + 115.0 * p.1.signum())
}
/// Aérogare (pois.json « aerogare-maya-maya »), même repère ; ailleurs, à côté
/// de l'aéroclub (sert de point de vue au générique).
pub(crate) fn aerogare() -> (f32, f32) {
    let a = aeroclub();
    (a.0 - 387.0, a.1 - 16.0 * a.1.signum())
}

const LONGUEUR: f32 = 64.0;
const PROFONDEUR: f32 = 22.0;
const HAUTEUR: f32 = 9.0;

/// Accès côté ville (repère piste) : la rue de ceinture OSM qui longe la
/// clôture 30 m derrière le bâtiment est gardée malgré l'emprise de
/// l'aérodrome (`trafic::hors_aerodrome`, `acces_aeroclub` d'osm_vers_glb.py),
/// avec ses raccords aux rues de la ville (jusqu'à 780 m, au-delà de la marge
/// de 30 m de l'aérodrome).
pub(crate) fn zone_acces(along: f32, lat: f32) -> bool {
    (-640.0..-200.0).contains(&along) && (722.0..780.0).contains(&lat)
}

/// Parking entre le bâtiment et la rue de ceinture (repère du bâtiment :
/// x le long de la piste, z en s'éloignant d'elle) : demi-largeur, z de début et de fin.
const PARKING_X: f32 = 22.0;
const PARKING_Z: (f32, f32) = (15.5, 29.0);
/// Places : 2,6 m × 5 m, contre le bâtiment (nez vers lui).
const PLACE: f32 = 2.6;
const PLACE_Z: (f32, f32) = (16.0, 21.0);
/// Place de la voiture du pilote (n°).
const PLACE_PILOTE: f32 = 8.0;

fn vers_piste(p: Vec2) -> (f32, f32) {
    crate::aerodrome::ned_to_rwy(p.y, p.x)
}

fn depuis_piste(along: f32, lat: f32) -> Vec2 {
    let (n, e) = crate::aerodrome::rwy_to_ned(along, lat);
    Vec2::new(e, n)
}

/// Le point (est, nord) est-il sur le parking ?
pub(crate) fn sur_parking(p: Vec2) -> bool {
    let (along, lat) = vers_piste(p);
    (along - aeroclub().0).abs() < PARKING_X && (PARKING_Z.0..PARKING_Z.1).contains(&(lat - aeroclub().1))
}

/// Place de la voiture du pilote : (est, nord) et direction du nez (vers le bâtiment).
pub(crate) fn place_voiture() -> (Vec2, Vec2) {
    let x = -PARKING_X + (PLACE_PILOTE + 0.5) * PLACE;
    let c = depuis_piste(aeroclub().0 + x, aeroclub().1 + (PLACE_Z.0 + PLACE_Z.1) / 2.0);
    (c, (depuis_piste(0.0, -1.0) - depuis_piste(0.0, 0.0)).normalize())
}

/// Emprise du bâtiment (est, nord) : centre, direction de sa longueur,
/// demi-longueur, demi-profondeur, hauteur (enseigne comprise).
pub(crate) fn emprise() -> (Vec2, Vec2, f32, f32, f32) {
    let c = depuis_piste(aeroclub().0, aeroclub().1);
    (c, (depuis_piste(1.0, 0.0) - depuis_piste(0.0, 0.0)).normalize(), LONGUEUR / 2.0, PROFONDEUR / 2.0, HAUTEUR + 4.0)
}

/// Dalle du parking (repère du bâtiment), texture des rues de quartier.
fn maillage_parking() -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let (x0, x1, z0, z1) = (-PARKING_X, PARKING_X, PARKING_Z.0, PARKING_Z.1);
    // Dessus : comme les chaussées de l'aérodrome (`rues::hauteur_chaussee`), 2 cm plus bas.
    let y = crate::rues::CHAUSSEE_DESSUS - (0.7 - 0.14) - 0.02;
    let pos = vec![[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]];
    let uv1: Vec<[f32; 2]> = pos.iter().map(|p| [p[2] / 6.0, p[0] / 10.0]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv1.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv1)
        .with_inserted_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]))
}

pub(crate) struct AeroclubPlugin;

impl Plugin for AeroclubPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(crate::monde::ConstruireMonde, setup_aeroclub).add_systems(Update, figer_enseigne);
    }
}

#[derive(Component)]
struct CameraEnseigne(u32);

/// Repère du bâtiment : x le long de la piste, y en haut, z en s'éloignant de la
/// piste (la façade principale regarde vers −z, donc vers la piste).
fn repere() -> Transform {
    let o = monde(aeroclub().0, aeroclub().1, 0.0);
    let ex = (monde(aeroclub().0 + 1.0, aeroclub().1, 0.0) - o).normalize();
    let ez = (monde(aeroclub().0, aeroclub().1 + 1.0, 0.0) - o).normalize();
    Transform::from_translation(o).with_rotation(Quat::from_mat3(&Mat3::from_cols(ex, Vec3::Y, ez)))
}

fn setup_aeroclub(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    fonts: Res<UiFonts>,
    tex_rues: Res<crate::rues::TexturesRues>,
    mut cache_rues: ResMut<crate::rues::MateriauxRues>,
) {
    let bitume = crate::rues::materiau_rue("chaussee_rue", &tex_rues, &mut cache_rues, &mut materials).unwrap_or_default();
    let ligne = materials.add(StandardMaterial { base_color: Color::srgb(0.88, 0.88, 0.84), perceptual_roughness: 0.8, ..default() });
    let dalle = meshes.add(maillage_parking());
    // --- Enseigne : texte rendu dans une image. ---
    let (w, h) = (1024u32, 176u32);
    let mut img = Image::new_fill(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[11, 23, 48, 255],
        TextureFormat::Bgra8UnormSrgb,
        bevy::render::render_asset::RenderAssetUsages::default(),
    );
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let enseigne = images.add(img);
    let cam = commands
        .spawn((
            Camera2d,
            Camera { target: RenderTarget::Image(enseigne.clone().into()), order: -3, clear_color: ClearColorConfig::Custom(Color::srgb(0.043, 0.090, 0.188)), ..default() },
            CameraEnseigne(0),
        ))
        .id();
    let or = Color::srgb(0.831, 0.686, 0.216);
    commands
        .spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            TargetCamera(cam),
        ))
        .with_children(|r| {
            r.spawn((Text::new("APV · AÉROCLUB"), TextFont { font: fonts.ui.clone(), font_size: 92.0, ..default() }, TextColor(or)));
            r.spawn((Text::new("ACADÉMIE DE PILOTAGE VIRTUELLE"), TextFont { font: fonts.ui.clone(), font_size: 30.0, ..default() }, TextColor(Color::srgb(0.95, 0.96, 0.98))));
        });

    // --- Matériaux. ---
    let mat = |m: &mut Assets<StandardMaterial>, c: Color, rough: f32, metal: f32| m.add(StandardMaterial { base_color: c, perceptual_roughness: rough, metallic: metal, ..default() });
    let blanc = mat(&mut materials, Color::srgb(0.93, 0.93, 0.92), 0.8, 0.0);
    let marine = mat(&mut materials, Color::srgb(0.043, 0.090, 0.188), 0.5, 0.2);
    let dore = mat(&mut materials, or, 0.35, 0.8);
    let vitre = materials.add(StandardMaterial { base_color: Color::srgb(0.14, 0.26, 0.36), perceptual_roughness: 0.06, metallic: 0.4, reflectance: 0.9, ..default() });
    let gris = mat(&mut materials, Color::srgb(0.70, 0.72, 0.74), 0.5, 0.6);
    let beton = mat(&mut materials, Color::srgb(0.66, 0.66, 0.64), 0.9, 0.0);
    let texte = materials.add(StandardMaterial {
        base_color_texture: Some(enseigne.clone()),
        emissive_texture: Some(enseigne),
        emissive: LinearRgba::rgb(0.6, 0.6, 0.6),
        perceptual_roughness: 0.6,
        ..default()
    });
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let panneau = meshes.add(Rectangle::new(1.0, 1.0));
    let cyl = meshes.add(Cylinder::new(1.0, 1.0));

    let (l, p, hh) = (LONGUEUR, PROFONDEUR, HAUTEUR);
    let avant = -p / 2.0;
    let boite = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32| Transform::from_xyz(x, y, z).with_scale(Vec3::new(sx, sy, sz));
    commands.spawn((repere(), Visibility::default(), Name::new("Aéroclub APV"), crate::collision::Solide::new("le bâtiment de l'aéroclub"))).with_children(|b| {
        let mut piece = |m: &Handle<Mesh>, ma: &Handle<StandardMaterial>, t: Transform| {
            b.spawn((Mesh3d(m.clone()), MeshMaterial3d(ma.clone()), t));
        };
        // Parvis en béton devant l'aéroclub (jusqu'à l'aire de trafic) et liseré or.
        piece(&cube, &beton, boite(0.0, 0.03, avant - 22.0, l + 24.0, 0.06, 44.0));
        piece(&cube, &dore, boite(0.0, 0.07, avant - 43.5, l + 24.0, 0.02, 0.4));
        // Parking derrière le bâtiment, ouvert sur la rue de ceinture : places tracées.
        piece(&dalle, &bitume, Transform::IDENTITY);
        let y = crate::rues::CHAUSSEE_DESSUS - (0.7 - 0.14) - 0.015;
        let mut x = -PARKING_X;
        while x <= PARKING_X + 0.01 {
            let zc = (PLACE_Z.0 + PLACE_Z.1) / 2.0;
            piece(&cube, &ligne, boite(x, y, zc, 0.12, 0.01, PLACE_Z.1 - PLACE_Z.0));
            x += PLACE;
        }
        piece(&cube, &ligne, boite(0.0, y, PLACE_Z.0 + 0.06, 2.0 * PARKING_X, 0.01, 0.12));
        // Volume, bandeaux vitrés des deux niveaux (façade et arrière), bandes marine et or.
        piece(&cube, &blanc, boite(0.0, hh / 2.0, 0.0, l, hh, p));
        for z in [avant - 0.12, -avant + 0.12] {
            piece(&cube, &vitre, boite(0.0, 1.9, z, l - 4.0, 2.6, 0.25));
            piece(&cube, &vitre, boite(0.0, 6.2, z, l - 4.0, 2.2, 0.25));
        }
        for x in [-l / 2.0 - 0.12, l / 2.0 + 0.12] {
            piece(&cube, &vitre, boite(x, 6.2, 0.0, 0.25, 2.2, p - 4.0));
        }
        piece(&cube, &marine, boite(0.0, 4.0, 0.0, l + 0.5, 1.0, p + 0.5));
        piece(&cube, &dore, boite(0.0, 4.62, 0.0, l + 0.7, 0.24, p + 0.7));
        piece(&cube, &marine, boite(0.0, hh + 0.4, 0.0, l + 0.7, 0.8, p + 0.7));
        // Auvent d'entrée et ses poteaux.
        piece(&cube, &marine, boite(0.0, 3.3, avant - 3.0, 14.0, 0.5, 6.0));
        piece(&cube, &dore, boite(0.0, 3.05, avant - 6.0, 14.0, 0.18, 0.18));
        for x in [-6.5, 6.5] {
            piece(&cyl, &gris, Transform::from_xyz(x, 1.55, avant - 5.6).with_scale(Vec3::new(0.18, 3.1, 0.18)));
        }
        // Enseigne sur le toit, face à la piste.
        let (ew, eh) = (30.0, 30.0 * 176.0 / 1024.0);
        let ey = hh + 0.8 + eh / 2.0 + 0.4;
        piece(&cube, &marine, boite(0.0, ey, avant + 1.2, ew + 1.0, eh + 1.0, 0.6));
        piece(&cube, &dore, boite(0.0, ey - eh / 2.0 - 0.55, avant + 1.2, ew + 1.2, 0.2, 0.7));
        piece(&panneau, &texte, Transform::from_xyz(0.0, ey, avant + 0.88).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)).with_scale(Vec3::new(ew, eh, 1.0)));
        // Mâts avec fanions marine et or.
        for (i, x) in [-24.0f32, -20.0, 20.0, 24.0].into_iter().enumerate() {
            piece(&cyl, &gris, Transform::from_xyz(x, 5.0, avant - 9.0).with_scale(Vec3::new(0.09, 10.0, 0.09)));
            let couleur = if i % 2 == 0 { &marine } else { &dore };
            piece(&cube, couleur, boite(x + 0.9, 9.0, avant - 9.0, 1.8, 1.1, 0.04));
        }
    });
}

/// L'enseigne ne change pas : sa caméra s'arrête après quelques images.
fn figer_enseigne(mut q: Query<(&mut Camera, &mut CameraEnseigne)>) {
    for (mut c, mut n) in &mut q {
        if c.is_active {
            n.0 += 1;
            if n.0 > 30 {
                c.is_active = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repere_droit_et_face_a_la_piste() {
        let t = repere();
        // La façade (−z local) regarde vers la piste : le centre de piste est de ce côté.
        let vers_piste = (monde(aeroclub().0, 0.0, 0.0) - t.translation).normalize();
        assert!((t.rotation * Vec3::NEG_Z).dot(vers_piste) > 0.99);
        // Repère direct.
        let m = Mat3::from_quat(t.rotation);
        assert!((m.x_axis.cross(m.y_axis) - m.z_axis).length() < 1e-4);
    }
}
