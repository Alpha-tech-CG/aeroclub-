//! Instruments de cockpit (« six-pack ») en 2D sur une caméra en surimpression,
//! et guidage ILS.


use bevy::prelude::*;
use bevy::render::camera::ClearColorConfig;
use bevy::render::view::RenderLayers;

use crate::{flight::*, world::*};
use crate::pages;

/// Caméra des instruments active SEULEMENT en vol et bus électrique alimenté :
/// hors du vol (pages, pause) elle est coupée, sinon elle se dessinerait
/// par-dessus les pages.
pub(crate) fn update_panel_power(
    sim: Res<Sim>,
    in_flight: Res<pages::InFlight>,
    mut q: Query<&mut Camera, With<InstrumentCam>>,
) {
    let on = in_flight.0 && sim.0.telemetry.electrical_on;
    for mut cam in &mut q {
        if cam.is_active != on {
            cam.is_active = on;
        }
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
    Vsi,
    Heading,
    /// Barre verticale de localizer (déviation latérale).
    Localizer,
    /// Barre horizontale de glide (déviation verticale).
    Glideslope,
}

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
) {
    use std::f32::consts::FRAC_PI_2;

    // Caméra 2D en surimpression : ne rend QUE la couche 1 (les instruments)
    // et n'efface pas l'image 3D (ClearColorConfig::None).
    commands.spawn((
        Camera2d,
        Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
        RenderLayers::layer(1),
        InstrumentCam,
    ));
    let layer = RenderLayers::layer(1);
    let label_col = Color::srgb(0.75, 0.75, 0.80);

    // Matériaux.
    let panel = mats.add(Color::srgb(0.08, 0.08, 0.09));
    let bezel = mats.add(Color::srgb(0.03, 0.03, 0.04));
    let face = mats.add(Color::srgb(0.11, 0.12, 0.14));
    let tick = mats.add(Color::srgb(0.70, 0.72, 0.78));
    let white = mats.add(Color::srgb(0.92, 0.92, 0.95));
    let red = mats.add(Color::srgb(0.90, 0.22, 0.18));
    let yellow = mats.add(Color::srgb(0.98, 0.80, 0.15));
    let orange = mats.add(Color::srgb(0.98, 0.55, 0.12));
    let sky = mats.add(Color::srgb(0.26, 0.52, 0.80));
    let ground = mats.add(Color::srgb(0.46, 0.33, 0.19));

    // Meshes partagés.
    let m_face = meshes.add(Circle::new(DIAL_R));
    let m_bezel = meshes.add(Annulus::new(DIAL_R, DIAL_R + 6.0));
    let m_tick = meshes.add(Rectangle::new(2.5, 10.0));
    let m_needle = meshes.add(Rectangle::new(3.5, DIAL_R - 8.0));
    let m_needle_s = meshes.add(Rectangle::new(5.0, DIAL_R - 30.0));

    // Bandeau de fond.
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(1240.0, 176.0))),
        MeshMaterial2d(panel.clone()),
        Transform::from_xyz(0.0, STRIP_Y, 0.0),
        layer.clone(),
    ));

    let xs = [-500.0_f32, -250.0, 0.0, 250.0, 500.0];

    // ---- Anémomètre (position 0) : aiguille rouge. ----
    let d = spawn_dial(&mut commands, &layer, Vec2::new(xs[0], STRIP_Y), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 9);
    commands.entity(d).with_children(|p| {
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Airspeed, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(red.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        p.spawn((Text2d::new("VITESSE kt"), TextFont { font_size: 11.0, ..default() }, TextColor(label_col), Transform::from_xyz(0.0, -DIAL_R - 10.0, 8.0), layer.clone()));
    });

    // ---- Horizon artificiel (position 1) : carte ciel/sol mobile. ----
    // Ciel et sol : deux formes découpées EXACTEMENT au cadran, recalculées à
    // chaque image (plus de grande carte masquée qui débordait du tableau).
    let m_sky = meshes.add(attitude_half(0.0, 0.0, true));
    let m_ground = meshes.add(attitude_half(0.0, 0.0, false));
    let m_ring = meshes.add(Annulus::new(DIAL_R, DIAL_R + 6.0));
    let m_wing = meshes.add(Rectangle::new(46.0, 4.0));
    let m_dot = meshes.add(Rectangle::new(7.0, 7.0));
    let m_rollptr = meshes.add(Rectangle::new(4.0, 10.0));
    let magenta = mats.add(Color::srgb(0.85, 0.20, 0.85));
    let m_loc = meshes.add(Rectangle::new(3.0, 2.0 * (DIAL_R - 24.0)));
    let m_gs = meshes.add(Rectangle::new(2.0 * (DIAL_R - 24.0), 3.0));
    commands
        .spawn((Transform::from_xyz(xs[1], STRIP_Y, 1.0), Visibility::default(), layer.clone()))
        .with_children(|p| {
            // Ciel / sol (formes mises à jour par update_instruments) + bezel.
            p.spawn((Mesh2d(m_sky), MeshMaterial2d(sky.clone()), Transform::from_xyz(0.0, 0.0, 2.0), AttitudeHalf(true), layer.clone()));
            p.spawn((Mesh2d(m_ground), MeshMaterial2d(ground.clone()), Transform::from_xyz(0.0, 0.0, 2.1), AttitudeHalf(false), layer.clone()));
            p.spawn((Mesh2d(m_ring.clone()), MeshMaterial2d(bezel.clone()), Transform::from_xyz(0.0, 0.0, 4.0), layer.clone()));
            // Symbole avion fixe (ailes + point central) et index de roulis.
            p.spawn((Mesh2d(m_wing.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 0.0, 6.0), layer.clone()));
            p.spawn((Mesh2d(m_dot.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 0.0, 6.1), layer.clone()));
            p.spawn((Mesh2d(m_rollptr.clone()), MeshMaterial2d(yellow.clone()), Transform::from_xyz(0.0, DIAL_R - 6.0, 6.0), layer.clone()));
            // Croix ILS (magenta) : barres localizer (verticale) + glide
            // (horizontale), masquées hors approche.
            p.spawn((Mesh2d(m_loc.clone()), MeshMaterial2d(magenta.clone()), Transform::from_xyz(0.0, 0.0, 7.0), Visibility::Hidden, Needle::Localizer, layer.clone()));
            p.spawn((Mesh2d(m_gs.clone()), MeshMaterial2d(magenta.clone()), Transform::from_xyz(0.0, 0.0, 7.0), Visibility::Hidden, Needle::Glideslope, layer.clone()));
            p.spawn((Text2d::new("ASSIETTE / ILS"), TextFont { font_size: 11.0, ..default() }, TextColor(label_col), Transform::from_xyz(0.0, -DIAL_R - 10.0, 8.0), layer.clone()));
        });

    // ---- Altimètre (position 2) : grande aiguille (centaines) + petite (milliers). ----
    let d = spawn_dial(&mut commands, &layer, Vec2::new(xs[2], STRIP_Y), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 10);
    commands.entity(d).with_children(|p| {
        p.spawn((Transform::from_xyz(0.0, 0.0, 6.0), Visibility::default(), Needle::AltThousands, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle_s.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 30.0) / 2.0, 0.0), layer.clone()));
            });
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::AltHundreds, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        p.spawn((Text2d::new("ALTITUDE ft"), TextFont { font_size: 11.0, ..default() }, TextColor(label_col), Transform::from_xyz(0.0, -DIAL_R - 10.0, 8.0), layer.clone()));
    });

    // ---- Variomètre (position 3). ----
    let d = spawn_dial(&mut commands, &layer, Vec2::new(xs[3], STRIP_Y), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 8);
    commands.entity(d).with_children(|p| {
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Vsi, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(yellow.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        p.spawn((Text2d::new("VARIO"), TextFont { font_size: 11.0, ..default() }, TextColor(label_col), Transform::from_xyz(0.0, -DIAL_R - 10.0, 8.0), layer.clone()));
    });

    // ---- Compas / cap (position 4) : carte tournante sous un index fixe. ----
    let d = spawn_dial(&mut commands, &layer, Vec2::new(xs[4], STRIP_Y), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    let m_cmark = meshes.add(Rectangle::new(6.0, 16.0));
    let m_index = meshes.add(Rectangle::new(4.0, 10.0));
    commands.entity(d).with_children(|p| {
        p.spawn((Transform::from_xyz(0.0, 0.0, 3.0), Visibility::default(), Needle::Heading, layer.clone()))
            .with_children(|c| {
                // N (rouge) en haut de la carte.
                c.spawn((Mesh2d(m_cmark.clone()), MeshMaterial2d(red.clone()), Transform::from_xyz(0.0, DIAL_R - 14.0, 0.0), layer.clone()));
                // E (droite), S (bas), W (gauche) en ticks blancs.
                for a_deg in [0.0_f32, -90.0, 180.0] {
                    let a = a_deg.to_radians();
                    c.spawn((
                        Mesh2d(m_tick.clone()),
                        MeshMaterial2d(white.clone()),
                        Transform {
                            translation: Vec3::new(a.cos() * (DIAL_R - 12.0), a.sin() * (DIAL_R - 12.0), 0.0),
                            rotation: Quat::from_rotation_z(a - FRAC_PI_2),
                            ..default()
                        },
                        layer.clone(),
                    ));
                }
            });
        // Index fixe (jaune) au sommet.
        p.spawn((Mesh2d(m_index.clone()), MeshMaterial2d(yellow.clone()), Transform::from_xyz(0.0, DIAL_R + 1.0, 8.0), layer.clone()));
        p.spawn((Text2d::new("CAP"), TextFont { font_size: 11.0, ..default() }, TextColor(label_col), Transform::from_xyz(0.0, -DIAL_R - 10.0, 8.0), layer.clone()));
    });
}

/// Convertit l'état de vol en angles d'aiguilles (et attitude de la carte),
/// et calcule le guidage ILS (localizer + glide) affiché sur l'horizon.
pub(crate) fn update_instruments(
    sim: Res<Sim>,
    mut ils: ResMut<Ils>,
    mut q: Query<(&Needle, &mut Transform, &mut Visibility)>,
) {
    use std::f32::consts::TAU;
    let s = &sim.0.state;
    let t = &sim.0.telemetry;
    let kt = t.airspeed * 1.943_84;
    // L'altimètre affiche l'altitude INDIQUÉE (selon le calage QNH).
    let alt = (sim.0.indicated_altitude() * 3.280_84).max(0.0);
    let vs = s.vertical_speed() * 196.850_4;
    let hdg = s.heading_deg();

    // --- Géométrie ILS (approche cap Nord depuis le Sud). ---
    let pos = s.position_arr(); // [nord, est, bas]
    let (north, east) = (pos[0], pos[1]);
    let along = RWY_TD_NORTH - north; // >0 quand l'avion est au Sud du seuil
    let d = along.max(1.0);
    let height = s.altitude(); // m au-dessus de la zone de toucher (élévation ≈ 0)
    // Déviation verticale : angle réel - pente nominale, pleine échelle ±0,7°.
    let dev_gs = ((height.atan2(d).to_degrees() - GS_DEG) / 0.7).clamp(-1.0, 1.0);
    // Déviation latérale : angle par rapport à l'axe, pleine échelle ±2,5°.
    let dev_loc = (east.atan2(d).to_degrees() / 2.5).clamp(-1.0, 1.0);
    // Établi : au Sud du seuil, cap ~Nord, en vol, dans la portée.
    let north_bound = hdg < 70.0 || hdg > 290.0;
    let on_app = along > 40.0 && along < 9000.0 && !t.on_ground && north_bound;

    ils.active = on_app;
    ils.dev_loc = dev_loc;
    ils.dev_gs = dev_gs;
    ils.dist_m = d;

    let scale = DIAL_R - 20.0;
    let vis = if on_app { Visibility::Visible } else { Visibility::Hidden };

    for (needle, mut tr, mut v) in &mut q {
        match needle {
            Needle::Airspeed => {
                tr.rotation = Quat::from_rotation_z(gauge_angle((kt / 160.0).clamp(0.0, 1.0)));
            }
            Needle::AltHundreds => {
                let f = alt.rem_euclid(1000.0) / 1000.0;
                tr.rotation = Quat::from_rotation_z(-f * TAU);
            }
            Needle::AltThousands => {
                let f = alt.rem_euclid(10000.0) / 10000.0;
                tr.rotation = Quat::from_rotation_z(-f * TAU);
            }
            Needle::Vsi => {
                let f = (vs / 2000.0).clamp(-1.0, 1.0);
                tr.rotation = Quat::from_rotation_z((90.0 - f * 160.0).to_radians());
            }
            Needle::Heading => {
                tr.rotation = Quat::from_rotation_z(hdg.to_radians());
            }
            // La barre va vers où piloter : à droite de l'axe → barre à gauche.
            Needle::Localizer => {
                *v = vis;
                tr.translation.x = -dev_loc * scale;
            }
            Needle::Glideslope => {
                *v = vis;
                tr.translation.y = -dev_gs * scale;
            }
        }
    }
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
    // Normale de la ligne d'horizon (côté ciel) et point de passage.
    let roll = -roll_deg.to_radians();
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
    sim: Res<Sim>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<(&AttitudeHalf, &Mesh2d)>,
) {
    let s = &sim.0.state;
    let (pitch, roll) = (s.pitch_deg(), s.roll_deg());
    for (half, mesh) in &q {
        if let Some(m) = meshes.get_mut(&mesh.0) {
            *m = attitude_half(pitch, roll, half.0);
        }
    }
}
