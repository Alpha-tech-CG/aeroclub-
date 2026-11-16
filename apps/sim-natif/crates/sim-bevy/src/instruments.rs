//! Instruments de cockpit (« six-pack ») et guidage ILS.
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

use crate::aerodrome::{approach05, heading_delta, GS_DEG, RWY_HDG_DEG};
use crate::flight::*;
use crate::pages;

/// Taille du bandeau d'instruments (px logiques) = zone rendue dans la texture.
pub(crate) const PANEL_W: f32 = 740.0;
/// Gris de la tôle du tableau (le même que le tableau 3D du cockpit).
const TOLE: Color = Color::srgb(0.36, 0.38, 0.39);
pub(crate) const PANEL_H: f32 = 350.0;
/// Taille du bandeau en vue extérieure, relative à la texture.
const OVERLAY_SCALE: f32 = 0.72;
/// Suréchantillonnage de la texture (netteté sur le tableau 3D).
const PANEL_SCALE: f32 = 2.0;

/// Texture où la caméra des instruments dessine les cadrans.
#[derive(Resource)]
pub(crate) struct PanelImage(pub(crate) Handle<Image>);

impl FromWorld for PanelImage {
    fn from_world(world: &mut World) -> Self {
        let size = Extent3d {
            width: (PANEL_W * PANEL_SCALE) as u32,
            height: (PANEL_H * PANEL_SCALE) as u32,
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
            height: Val::Px(PANEL_H * OVERLAY_SCALE),
            bottom: Val::Px(16.0),
            right: Val::Px(16.0),
            ..default()
        },
        Visibility::Hidden,
        PanelOverlay,
        StateScoped(pages::AppState::Flight),
    ));
}

/// Caméra des instruments active SEULEMENT en vol et bus électrique alimenté ;
/// le bandeau n'est montré qu'en vue extérieure (en cockpit, les instruments
/// sont sur le tableau 3D).
pub(crate) fn update_panel_power(
    sim: Res<Sim>,
    in_flight: Res<pages::InFlight>,
    input: Res<FlightInput>,
    mut q: Query<&mut Camera, With<InstrumentCam>>,
    mut overlay: Query<&mut Visibility, With<PanelOverlay>>,
) {
    let on = in_flight.0 && sim.0.telemetry.electrical_on;
    for mut cam in &mut q {
        if cam.is_active != on {
            cam.is_active = on;
        }
    }
    let show = if on && !input.cockpit_view { Visibility::Inherited } else { Visibility::Hidden };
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
    Vsi,
    Heading,
    /// Barre verticale de localizer (déviation latérale).
    Localizer,
    /// Barre horizontale de glide (déviation verticale).
    Glideslope,
    /// Maquette du bille-aiguille (taux de virage).
    Turn,
    /// Bille de dérapage.
    Ball,
    /// Compte-tours.
    Tach,
    /// Jauge carburant, réservoir gauche (0) ou droit (1).
    Fuel(usize),
}

/// Libellé du robinet carburant affiché sous la jauge.
#[derive(Component)]
pub(crate) struct SelectorLabel;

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
            scaling_mode: ScalingMode::Fixed { width: PANEL_W, height: PANEL_H },
            ..OrthographicProjection::default_2d()
        },
        Transform::from_xyz(0.0, STRIP_Y, 0.0),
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
    let m_needle = meshes.add(Rectangle::new(3.5, DIAL_R - 8.0));
    let m_needle_s = meshes.add(Rectangle::new(5.0, DIAL_R - 30.0));
    let m_redline = meshes.add(Rectangle::new(3.0, 12.0));

    // Pas de fond : la texture est transparente hors des cadrans, pour que la
    // tôle du tableau 3D (éclairée par le soleil) se voie autour. Le bandeau
    // de la vue extérieure reçoit sa couleur de fond par l'interface.

    // Disposition d'un Cessna 172 : six-pack sur deux rangées (anémomètre,
    // horizon, altimètre / bille-aiguille, conservateur de cap, variomètre),
    // puis compte-tours et jauge carburant à droite.
    let col = [-255.0_f32, -85.0, 85.0, 255.0];
    let (top, bot) = (STRIP_Y + 86.0, STRIP_Y - 88.0);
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
    let title = |p: &mut ChildBuilder, txt: &str| {
        p.spawn((Text2d::new(txt), font(11.0), TextColor(Color::srgb(0.08, 0.08, 0.09)), Transform::from_xyz(0.0, -DIAL_R - 10.0, 8.0), layer.clone()));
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
        title(p, "VITESSE kt");
    });

    // ---- Horizon artificiel : carte ciel/sol mobile + croix ILS. ----
    // Ciel et sol : deux formes découpées EXACTEMENT au cadran, recalculées à
    // chaque image.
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
        .spawn((Transform::from_xyz(col[1], top, 1.0), Visibility::default(), layer.clone()))
        .with_children(|p| {
            p.spawn((Mesh2d(m_sky), MeshMaterial2d(sky.clone()), Transform::from_xyz(0.0, 0.0, 2.0), AttitudeHalf(true), layer.clone()));
            p.spawn((Mesh2d(m_ground), MeshMaterial2d(ground.clone()), Transform::from_xyz(0.0, 0.0, 2.1), AttitudeHalf(false), layer.clone()));
            p.spawn((Mesh2d(m_ring.clone()), MeshMaterial2d(bezel.clone()), Transform::from_xyz(0.0, 0.0, 4.0), layer.clone()));
            // Échelle d'inclinaison fixe (10, 20, 30, 60°) en haut du cadran.
            for deg in [-60.0_f32, -30.0, -20.0, -10.0, 10.0, 20.0, 30.0, 60.0] {
                let big = deg.abs() == 30.0 || deg.abs() == 60.0;
                mark(p, if big { &m_tick } else { &m_tick_s }, &white, deg.to_radians(), DIAL_R - if big { 6.0 } else { 4.0 });
            }
            // Symbole avion fixe (ailes + point central) et index de roulis.
            p.spawn((Mesh2d(m_wing.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 0.0, 6.0), layer.clone()));
            p.spawn((Mesh2d(m_dot.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 0.0, 6.1), layer.clone()));
            p.spawn((Mesh2d(m_rollptr.clone()), MeshMaterial2d(yellow.clone()), Transform::from_xyz(0.0, DIAL_R - 6.0, 6.0), layer.clone()));
            p.spawn((Mesh2d(m_loc.clone()), MeshMaterial2d(magenta.clone()), Transform::from_xyz(0.0, 0.0, 7.0), Visibility::Hidden, Needle::Localizer, layer.clone()));
            p.spawn((Mesh2d(m_gs.clone()), MeshMaterial2d(magenta.clone()), Transform::from_xyz(0.0, 0.0, 7.0), Visibility::Hidden, Needle::Glideslope, layer.clone()));
            title(p, "ASSIETTE / ILS");
        });

    // ---- Altimètre : chiffres 0–9 (centaines), grande + petite aiguille. ----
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
    let d = spawn_dial(&mut commands, &layer, Vec2::new(col[3], top), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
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
        title(p, "TOURS/MIN");
    });

    // ---- Bille-aiguille (indicateur de virage) : maquette qui s'incline avec
    // le taux de virage (repères « taux standard » 3°/s) + bille de dérapage. ----
    let m_tc_wing = meshes.add(Rectangle::new(84.0, 5.0));
    let m_tc_body = meshes.add(Circle::new(7.0));
    let m_tc_fin = meshes.add(Rectangle::new(3.0, 14.0));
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
                n.spawn((Mesh2d(m_tc_fin.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, 9.0, 0.1), layer.clone()));
            });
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
    let m_dg_body = meshes.add(Rectangle::new(4.0, 30.0));
    let m_dg_wing = meshes.add(Rectangle::new(28.0, 4.0));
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
            });
        p.spawn((Mesh2d(m_index.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, DIAL_R - 4.0, 8.0), layer.clone()));
        p.spawn((Mesh2d(m_dg_body.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 0.0, 8.0), layer.clone()));
        p.spawn((Mesh2d(m_dg_wing.clone()), MeshMaterial2d(orange.clone()), Transform::from_xyz(0.0, 4.0, 8.0), layer.clone()));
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
        p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Vsi, layer.clone()))
            .with_children(|n| {
                n.spawn((Mesh2d(m_needle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 8.0) / 2.0, 0.0), layer.clone()));
            });
        title(p, "VARIO x100 ft/min");
    });

    // ---- Jauge carburant double (comme le C172 : réservoir gauche à gauche,
    // droit à droite), zones rouges sous 10 %, robinet affiché au centre. ----
    let m_fuel_needle = meshes.add(Rectangle::new(3.5, DIAL_R - 16.0));
    let d = spawn_dial(&mut commands, &layer, Vec2::new(col[3], bot), &face, &bezel, &tick, &m_face, &m_bezel, &m_tick, 0);
    let mut lows = Vec::new();
    for side in 0..2 {
        lows.push(arc(&mut meshes, DIAL_R - 6.0, DIAL_R - 1.0, fuel_angle(side, 0.0), fuel_angle(side, 0.1)));
    }
    commands.entity(d).with_children(|p| {
        for (side, a_low) in lows.into_iter().enumerate() {
            p.spawn((Mesh2d(a_low), MeshMaterial2d(red.clone()), Transform::from_xyz(0.0, 0.0, 2.0), layer.clone()));
            for k in 0..=4 {
                mark(p, &m_tick, &tick, fuel_angle(side, k as f32 / 4.0), DIAL_R - 8.0);
            }
            number(p, "E", fuel_angle(side, 0.0), DIAL_R - 22.0, 12.0);
            number(p, "F", fuel_angle(side, 1.0), DIAL_R - 22.0, 12.0);
            p.spawn((Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default(), Needle::Fuel(side), layer.clone()))
                .with_children(|n| {
                    n.spawn((Mesh2d(m_fuel_needle.clone()), MeshMaterial2d(white.clone()), Transform::from_xyz(0.0, (DIAL_R - 16.0) / 2.0, 0.0), layer.clone()));
                });
        }
        p.spawn((Text2d::new("L"), font(13.0), TextColor(label_col), Transform::from_xyz(-20.0, 0.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("R"), font(13.0), TextColor(label_col), Transform::from_xyz(20.0, 0.0, 4.0), layer.clone()));
        p.spawn((Text2d::new("BOTH"), font(11.0), TextColor(Color::srgb(0.98, 0.80, 0.15)), Transform::from_xyz(0.0, -30.0, 8.0), SelectorLabel, layer.clone()));
        title(p, "CARBURANT");
    });
}

/// Direction (unitaire) d'une aiguille tournée de `phi` (0 = midi, > 0 = sens
/// inverse des aiguilles d'une montre).
fn dir(phi: f32) -> Vec2 {
    Vec2::new(-phi.sin(), phi.cos())
}

/// Arc de couronne entre deux angles d'aiguille (zones colorées des cadrans).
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

/// Angle d'une aiguille carburant. Réservoir gauche (0) : moitié gauche du
/// cadran, E en bas (7 h 30), F en haut (10 h 30) ; droit (1) : symétrique.
fn fuel_angle(side: usize, q: f32) -> f32 {
    let a = (135.0 - 90.0 * q.clamp(0.0, 1.0)).to_radians();
    if side == 0 { a } else { -a }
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

/// Convertit l'état de vol en angles d'aiguilles (et attitude de la carte),
/// et calcule le guidage ILS (localizer + glide) affiché sur l'horizon.
pub(crate) fn update_instruments(
    sim: Res<Sim>,
    input: Res<FlightInput>,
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
    let power = if t.out_of_fuel { 0.0 } else { sim.0.engine_power() };
    let rpm = engine_rpm(power, input.throttle, kt, t.on_ground);
    let turn = turn_rate_deg(s);
    let fuel = sim.0.tank_fractions();

    // --- Géométrie ILS piste 05 (FCBB) : glide au point de visée, localizer
    // au-delà du seuil 23. ---
    let pos = s.position_arr(); // [nord, est, bas]
    let app = approach05(pos[0], pos[1], s.altitude());
    let d = app.to_td.max(1.0);
    // Déviation verticale : angle réel - pente nominale, pleine échelle ±0,7°.
    let dev_gs = ((app.slope_deg - GS_DEG) / 0.7).clamp(-1.0, 1.0);
    // Déviation latérale : angle vu du localizer, pleine échelle ±2,5°.
    let dev_loc = (app.lat.atan2(app.to_loc.max(1.0)).to_degrees() / 2.5).clamp(-1.0, 1.0);
    // Établi : avant le toucher, cap à ±60° de l'axe 050, en vol, dans la portée (18 km).
    let inbound = heading_delta(hdg, RWY_HDG_DEG).abs() < 60.0;
    let on_app = app.to_td > 40.0 && app.to_td < 18000.0 && !t.on_ground && inbound;

    ils.active = on_app;
    ils.dev_loc = dev_loc;
    ils.dev_gs = dev_gs;
    ils.dist_m = d;

    let scale = DIAL_R - 20.0;
    let vis = if on_app { Visibility::Visible } else { Visibility::Hidden };

    for (needle, mut tr, mut v) in &mut q {
        match needle {
            Needle::Airspeed => {
                tr.rotation = Quat::from_rotation_z(gauge_angle((kt / ASI_MAX_KT).clamp(0.0, 1.0)));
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
                tr.rotation = Quat::from_rotation_z(vsi_angle(vs));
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
            // Virage à droite → maquette inclinée à droite (sens horaire).
            Needle::Turn => {
                let a = (turn / 3.0 * TURN_STD_DEG).clamp(-45.0, 45.0);
                tr.rotation = Quat::from_rotation_z(-a.to_radians());
            }
            // Dérapage : la bille part du côté d'où vient le vent relatif.
            Needle::Ball => {
                tr.translation.x = (t.beta.to_degrees() * 2.5).clamp(-31.0, 31.0);
            }
            Needle::Tach => {
                tr.rotation = Quat::from_rotation_z(gauge_angle(rpm / TACH_MAX_RPM));
            }
            Needle::Fuel(side) => {
                tr.rotation = Quat::from_rotation_z(fuel_angle(*side, fuel[*side]));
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

/// Affiche la position du robinet carburant sous la jauge (rouge sur OFF).
pub(crate) fn update_selector_label(sim: Res<Sim>, mut q: Query<(&mut Text2d, &mut TextColor), With<SelectorLabel>>) {
    let s = sim.0.fuel_selector;
    for (mut t, mut c) in &mut q {
        if t.0 != s.label() {
            t.0 = s.label().to_string();
            c.0 = if s == fdm::FuelSelector::Off { Color::srgb(0.95, 0.25, 0.2) } else { Color::srgb(0.98, 0.80, 0.15) };
        }
    }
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
    fn jauges_carburant_symetriques() {
        // Gauche : E en bas à gauche, F en haut à gauche ; droite : symétrique.
        assert!(dir(fuel_angle(0, 0.0)).x < 0.0 && dir(fuel_angle(0, 0.0)).y < 0.0);
        assert!(dir(fuel_angle(0, 1.0)).x < 0.0 && dir(fuel_angle(0, 1.0)).y > 0.0);
        assert!((dir(fuel_angle(1, 0.5)) - Vec2::new(1.0, 0.0)).length() < 1e-5);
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
