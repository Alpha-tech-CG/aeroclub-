//! sim-bevy — client de jeu Bevy (rendu wgpu) par-dessus le coeur de vol `fdm`.
//!
//! Migration du prototype macroquad vers **Bevy + wgpu**, comme demandé par la
//! spécification. La physique reste dans le crate `fdm` (aucune logique de vol
//! ici) ; ce binaire ne fait que : lire les entrées → faire avancer `fdm` →
//! afficher le monde, l'avion et le HUD.
//!
//! Sections (correspondance avec les modules de la spec) :
//!   - monde / rendu   → `engine/world` + `engine/renderer`
//!   - vol             → `engine/flight` (pont vers `fdm`)
//!   - entrées         → `engine/input`
//!   - caméra          → `engine/renderer`
//!   - HUD             → `engine/ui`
//!
//! Repères : `fdm` travaille en NED (X Nord, Y Est, Z Bas). Bevi est en Y-haut,
//! avant = -Z. La conversion se fait dans `ned_to_bevy`.

use bevy::audio::{AddAudioSource, Decodable, PlaybackMode, Source, Volume};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::render::camera::ClearColorConfig;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::RenderLayers;
use bevy::ui::IsDefaultUiCamera;
use fdm::{Aircraft, Controls, Simulation, State, Weather};
use std::time::Duration;

mod net;

/// Météo par défaut : vent du Sud-Ouest qui forcit avec l'altitude, turbulence
/// douce, et une couche givrante vers 1500–2800 m. Partagée entre le démarrage
/// et le rechargement d'avion depuis le menu.
fn default_weather() -> Weather {
    Weather::from_bearing(230.0, 3.0, 4.0, 0.12, 1500.0, 2800.0, 0.5)
}

// ---------------------------------------------------------------------------
// Conversion de repère NED -> Bevy (Est = X, altitude = Y, Nord = Z).
// ---------------------------------------------------------------------------
fn ned_to_bevy(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[1], -v[2], v[0])
}

// ---------------------------------------------------------------------------
// Terrain (engine/world) : relief procédural, MÊME fonction que la physique.
// ---------------------------------------------------------------------------
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Altitude du sol (m) à une position horizontale (nord, est).
fn terrain_height(north: f32, east: f32) -> f32 {
    let h = 28.0 * (north * 0.0016).sin() * (east * 0.0013).cos()
        + 12.0 * ((north + east) * 0.0032).sin()
        + 6.0 * (north * 0.006).cos() * (east * 0.005).sin();
    let d = (north * north + east * east).sqrt();
    let flat = smoothstep(300.0, 700.0, d); // aéroport plat autour de l'origine
    (h * flat).max(0.0)
}

fn terrain_color(elev: f32) -> [f32; 4] {
    let t = (elev / 45.0).clamp(0.0, 1.0);
    let (lo, hi, k) = if t < 0.5 {
        ([0.26, 0.45, 0.24], [0.45, 0.38, 0.26], t * 2.0)
    } else {
        ([0.45, 0.38, 0.26], [0.78, 0.78, 0.80], (t - 0.5) * 2.0)
    };
    let c = |a: f32, b: f32| a + (b - a) * k;
    [c(lo[0], hi[0]), c(lo[1], hi[1]), c(lo[2], hi[2]), 1.0]
}

/// Construit un pavé de terrain 4 km × 4 km centré sur l'origine (1 chunk).
fn build_terrain_mesh() -> Mesh {
    const N: usize = 200; // cellules par côté
    const SPAN: f32 = 4000.0;
    let cell = SPAN / N as f32;
    let half = SPAN / 2.0;

    let mut positions = Vec::with_capacity((N + 1) * (N + 1));
    let mut normals = Vec::with_capacity((N + 1) * (N + 1));
    let mut colors = Vec::with_capacity((N + 1) * (N + 1));

    for j in 0..=N {
        for i in 0..=N {
            let east = -half + i as f32 * cell;
            let north = -half + j as f32 * cell;
            let elev = terrain_height(north, east);
            positions.push([east, elev, north]);
            colors.push(terrain_color(elev));
            // Normale par gradient du relief (différences finies).
            let d = 2.0;
            let dh_de = (terrain_height(north, east + d) - terrain_height(north, east - d)) / (2.0 * d);
            let dh_dn = (terrain_height(north + d, east) - terrain_height(north - d, east)) / (2.0 * d);
            let n = Vec3::new(-dh_de, 1.0, -dh_dn).normalize();
            normals.push([n.x, n.y, n.z]);
        }
    }

    let mut indices = Vec::with_capacity(N * N * 6);
    let w = (N + 1) as u32;
    for j in 0..N as u32 {
        for i in 0..N as u32 {
            let a = j * w + i;
            let (b, c, d) = (a + 1, a + w, a + w + 1);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

// ---------------------------------------------------------------------------
// Ressources & composants.
// ---------------------------------------------------------------------------
#[derive(Resource)]
struct Sim(Simulation);

/// État des commandes + options (train, frein de parking, caméra, pause).
#[derive(Resource)]
struct FlightInput {
    elevator: f32,
    aileron: f32,
    rudder: f32,
    throttle: f32,
    flaps: f32,
    parking: bool,
    gear_down: bool,
    cockpit_view: bool,
    paused: bool,
}

impl Default for FlightInput {
    fn default() -> Self {
        Self {
            elevator: 0.0,
            aileron: 0.0,
            rudder: 0.0,
            throttle: 0.0,
            flaps: 0.0,
            parking: true, // on démarre frein de parking serré
            gear_down: true,
            cockpit_view: false,
            paused: false,
        }
    }
}

#[derive(Component)]
struct AircraftRoot;

/// Feu de navigation (fixe) : couleur émissive quand le bus électrique est sous
/// tension, éteint sinon.
#[derive(Component)]
struct NavLight(LinearRgba);

/// Balise anticollision (flash) sur le dos : clignote quand l'élec est active.
#[derive(Component)]
struct Beacon(LinearRgba);

#[derive(Component)]
struct ChaseCam;

#[derive(Component)]
struct HudText;

/// Marque la lumière directionnelle qui joue le rôle du soleil.
#[derive(Component)]
struct Sun;

/// Heure du jeu (0–24 h) pour le cycle jour/nuit.
#[derive(Resource)]
struct GameClock {
    hours: f32,
}

impl Default for GameClock {
    fn default() -> Self {
        Self { hours: 9.0 } // on démarre en milieu de matinée
    }
}

/// Suivi du dernier atterrissage (taux de chute au toucher des roues).
#[derive(Resource)]
struct Landing {
    prev_ground: bool,
    last_sink_fpm: Option<f32>,
    /// Temps écoulé en vol depuis le dernier décollage (s).
    air_secs: f32,
}

impl Default for Landing {
    fn default() -> Self {
        // On démarre déjà au sol : pas de faux « poser » à l'image 1.
        Self { prev_ground: true, last_sink_fpm: None, air_secs: 0.0 }
    }
}

/// Fait passer les volets au cran suivant (0 → 0.5 → 1 → 0).
fn cycle_flaps(flaps: f32) -> f32 {
    match flaps {
        f if f < 0.25 => 0.5,
        f if f < 0.75 => 1.0,
        _ => 0.0,
    }
}

/// Interpolation linéaire entre deux couleurs sRGB.
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> Color {
    Color::srgb(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)
}

// ---------------------------------------------------------------------------
// Son moteur (engine/audio) : synthétisé en temps réel, AUCUN fichier externe.
//
// Contrainte de licence de la spec : jamais de son non libre. On génère donc
// le bruit moteur échantillon par échantillon — un timbre d'harmoniques (proche
// d'une dent de scie, « bourdon » du moteur) pulsé à la fréquence d'allumage,
// plus un léger souffle. `update_engine_audio` règle ensuite la HAUTEUR (régime)
// via la vitesse de lecture et le VOLUME selon les gaz et la vitesse air.
// ---------------------------------------------------------------------------
const ENGINE_SR: u32 = 44_100;
/// Fréquence de référence (Hz) ; la vitesse de lecture la décale selon le régime.
const ENGINE_FUND: f32 = 52.0;

/// Source audio « moteur » enregistrée comme asset Bevy.
#[derive(Asset, TypePath)]
struct EngineAudio;

/// Décodeur infini : produit le flux d'échantillons du moteur.
struct EngineDecoder {
    sample_rate: u32,
    phase: f32,
    rng: u32,
}

impl EngineDecoder {
    fn new() -> Self {
        Self { sample_rate: ENGINE_SR, phase: 0.0, rng: 0x1234_5678 }
    }

    /// Bruit blanc léger (générateur congruentiel linéaire), dans [-1, 1].
    #[inline]
    fn noise(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    }
}

impl Iterator for EngineDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.phase = (self.phase + ENGINE_FUND / self.sample_rate as f32).fract();
        let p = self.phase * std::f32::consts::TAU;

        // Timbre moteur : harmoniques décroissantes (forme ~ dent de scie).
        let mut tone = 0.0;
        for k in 1..=7 {
            tone += (p * k as f32).sin() / k as f32;
        }
        tone *= 0.32;

        // Pulsation à la fréquence d'allumage + souffle d'admission.
        let pulse = 0.55 + 0.45 * p.sin().abs();
        let breath = self.noise() * 0.12 * pulse;
        Some((tone * pulse + breath).clamp(-1.0, 1.0))
    }
}

impl Source for EngineDecoder {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None // flux infini
    }
}

impl Decodable for EngineAudio {
    type DecoderItem = f32;
    type Decoder = EngineDecoder;
    fn decoder(&self) -> Self::Decoder {
        EngineDecoder::new()
    }
}

/// Marque l'entité qui joue le son moteur.
#[derive(Component)]
struct EngineSound;

// ---------------------------------------------------------------------------
// Application.
// ---------------------------------------------------------------------------
fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Académie de Pilotage — Simulateur (Bevy/wgpu)".into(),
                resolution: (1280.0_f32, 760.0_f32).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(net::NetPlugin)
        .insert_resource(ClearColor(Color::srgb(0.52, 0.70, 0.95)))
        .insert_resource(AmbientLight { color: Color::WHITE, brightness: 400.0 })
        // Météo par zones : vent qui forcit avec l'altitude + couche givrante.
        .insert_resource(Sim(
            Simulation::new(Aircraft::cessna_172(), State::on_ground())
                .with_weather(default_weather()),
        ))
        .insert_resource(FlightInput::default())
        .insert_resource(GameClock::default())
        .insert_resource(Landing::default())
        .insert_resource(Ils::default())
        .insert_resource(Menu::default())
        .insert_resource(Classroom::default())
        .insert_resource(Login::default())
        .add_audio_source::<EngineAudio>()
        .add_systems(
            Startup,
            (
                setup_world,
                setup_aircraft,
                setup_camera,
                setup_hud,
                setup_engine_audio,
                setup_instruments,
                setup_menu,
                setup_classroom,
                setup_login,
            ),
        )
        // Deux groupes chaînés (Bevy limite un tuple à 20 systèmes) ; l'ordre
        // global reste strict : entrées + physique, puis mises à jour/rendu.
        .add_systems(
            Update,
            (
                (
                    login_input,
                    menu_input,
                    classroom_input,
                    read_input,
                    refuel_input,
                    engine_input,
                    ice_input,
                    master_input,
                    trim_input,
                    qnh_input,
                    step_flight,
                )
                    .chain(),
                (
                    detect_landing,
                    update_aircraft,
                    update_camera,
                    update_daynight,
                    update_engine_audio,
                    update_instruments,
                    update_panel_power,
                    update_nav_lights,
                    update_papi,
                    update_menu,
                    update_classroom,
                    update_login,
                    update_hud,
                )
                    .chain(),
            )
                .chain(),
        )
        .run();
}

// ---------------------------------------------------------------------------
// Monde (engine/world + renderer).
// ---------------------------------------------------------------------------
fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Soleil.
    commands.spawn((
        DirectionalLight { illuminance: 11000.0, shadows_enabled: true, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, 0.6, 0.0)),
        Sun,
    ));

    // Terrain en relief (couleurs par sommet → matériau blanc qui les laisse passer).
    let terrain_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.95,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(build_terrain_mesh())),
        MeshMaterial3d(terrain_mat),
        Transform::default(),
    ));

    // Piste (bande sombre Nord-Sud à l'origine).
    let runway_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.16, 0.18),
        perceptual_roughness: 1.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(15.0, 0.2, 600.0))),
        MeshMaterial3d(runway_mat),
        Transform::from_xyz(0.0, 0.1, 0.0),
    ));

    // --- Marquages et aérodrome (Jalon 2). ---
    let white = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.95, 0.95),
        perceptual_roughness: 1.0,
        ..default()
    });
    let light_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 1.0, 0.7),
        emissive: LinearRgba::rgb(5.0, 5.0, 2.0), // émissif → brille la nuit
        ..default()
    });
    let taxi_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.22, 0.24),
        perceptual_roughness: 1.0,
        ..default()
    });
    let building_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.78, 0.70),
        ..default()
    });
    let sock_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.45, 0.10),
        ..default()
    });

    let dash = meshes.add(Cuboid::new(0.5, 0.02, 12.0));
    let bar = meshes.add(Cuboid::new(1.0, 0.02, 6.0));
    let light = meshes.add(Cuboid::new(0.4, 0.4, 0.4));

    // Ligne d'axe (pointillés) + seuils.
    for i in -5..=5 {
        commands.spawn((
            Mesh3d(dash.clone()),
            MeshMaterial3d(white.clone()),
            Transform::from_xyz(0.0, 0.22, i as f32 * 45.0),
        ));
    }
    for end in [-287.0_f32, 287.0] {
        for k in -3..=3 {
            commands.spawn((
                Mesh3d(bar.clone()),
                MeshMaterial3d(white.clone()),
                Transform::from_xyz(k as f32 * 2.0, 0.22, end),
            ));
        }
    }

    // Feux de bord de piste (émissifs, visibles la nuit).
    for i in -6..=6 {
        for side in [-8.2_f32, 8.2] {
            commands.spawn((
                Mesh3d(light.clone()),
                MeshMaterial3d(light_mat.clone()),
                Transform::from_xyz(side, 0.4, i as f32 * 48.0),
            ));
        }
    }

    // Taxiway + apron.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(60.0, 0.15, 10.0))),
        MeshMaterial3d(taxi_mat.clone()),
        Transform::from_xyz(37.0, 0.08, -200.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(45.0, 0.15, 45.0))),
        MeshMaterial3d(taxi_mat.clone()),
        Transform::from_xyz(78.0, 0.08, -200.0),
    ));

    // Terminal.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(22.0, 8.0, 12.0))),
        MeshMaterial3d(building_mat.clone()),
        Transform::from_xyz(92.0, 4.0, -182.0),
    ));

    // Manche à air (mât + manche orange).
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.3, 5.0, 0.3))),
        MeshMaterial3d(building_mat.clone()),
        Transform::from_xyz(18.0, 2.5, -250.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.6, 1.2, 0.8))),
        MeshMaterial3d(sock_mat.clone()),
        Transform::from_xyz(19.2, 4.6, -250.0),
    ));

    // Feux PAPI : rampe de 4 feux à gauche de la piste, abeam la zone de
    // toucher. La couleur (blanc/rouge) est mise à jour par `update_papi`
    // selon la pente d'approche vue par l'avion.
    let papi_light = meshes.add(Cuboid::new(1.1, 0.5, 1.1));
    for (i, ang) in [2.5_f32, 2.83, 3.17, 3.5].into_iter().enumerate() {
        let mat = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(6.0, 6.0, 6.0),
            ..default()
        });
        commands.spawn((
            Mesh3d(papi_light.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(-14.0 - i as f32 * 3.0, 0.8, RWY_TD_NORTH),
            Papi { angle: ang },
        ));
    }
}

// ---------------------------------------------------------------------------
// Avion (rendu) : un petit modèle 3D en primitives, nez vers -Z (avant Bevy).
// ---------------------------------------------------------------------------
fn setup_aircraft(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let body = materials.add(Color::srgb(0.92, 0.86, 0.20));
    let wing = materials.add(Color::srgb(0.30, 0.55, 0.85));
    let tail = materials.add(Color::srgb(0.85, 0.45, 0.20));

    commands
        .spawn((Transform::from_xyz(0.0, 1.5, 0.0), Visibility::default(), AircraftRoot))
        .with_children(|p| {
            // Fuselage (longueur le long de Z, nez vers -Z).
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(1.1, 1.1, 6.0))),
                MeshMaterial3d(body.clone()),
                Transform::default(),
            ));
            // Nez.
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.8, 0.8, 1.2))),
                MeshMaterial3d(body.clone()),
                Transform::from_xyz(0.0, 0.0, -3.2),
            ));
            // Ailes.
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(11.0, 0.18, 1.6))),
                MeshMaterial3d(wing.clone()),
                Transform::from_xyz(0.0, 0.3, -0.3),
            ));
            // Stabilisateur horizontal (vers l'arrière = +Z).
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(4.0, 0.15, 1.0))),
                MeshMaterial3d(tail.clone()),
                Transform::from_xyz(0.0, 0.2, 2.7),
            ));
            // Dérive.
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.15, 1.8, 1.0))),
                MeshMaterial3d(tail.clone()),
                Transform::from_xyz(0.0, 1.0, 2.7),
            ));

            // --- Feux de navigation (allumés par le système électrique). ---
            // Nez vers -Z : aile gauche = -X (rouge), aile droite = +X (vert),
            // arrière = +Z (blanc), balise sur le dos (rouge clignotant).
            let red = LinearRgba::rgb(6.0, 0.1, 0.1);
            let green = LinearRgba::rgb(0.1, 6.0, 0.1);
            let white = LinearRgba::rgb(5.0, 5.0, 5.0);
            let beacon = LinearRgba::rgb(9.0, 0.3, 0.3);
            let bulb = meshes.add(Cuboid::new(0.3, 0.3, 0.3));

            let mut light = |emissive: LinearRgba| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb(0.05, 0.05, 0.05),
                    emissive,
                    ..default()
                })
            };

            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(red)),
                Transform::from_xyz(-5.5, 0.4, -0.3),
                NavLight(red),
            ));
            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(green)),
                Transform::from_xyz(5.5, 0.4, -0.3),
                NavLight(green),
            ));
            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(white)),
                Transform::from_xyz(0.0, 0.3, 2.9),
                NavLight(white),
            ));
            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(beacon)),
                Transform::from_xyz(0.0, 0.8, 0.0),
                Beacon(beacon),
            ));
        });
}

fn update_aircraft(sim: Res<Sim>, mut q: Query<&mut Transform, With<AircraftRoot>>) {
    let st = &sim.0.state;
    let pos = ned_to_bevy(st.position_arr());
    let fwd = ned_to_bevy(st.forward());
    let up = ned_to_bevy(st.up_dir());
    for mut t in &mut q {
        t.translation = pos;
        t.look_to(fwd, up); // le nez (-Z) s'aligne sur l'axe avant de l'avion
    }
}

// ---------------------------------------------------------------------------
// Caméra (poursuite externe ou cockpit).
// ---------------------------------------------------------------------------
fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 8.0, 25.0).looking_at(Vec3::new(0.0, 1.5, 0.0), Vec3::Y),
        ChaseCam,
        IsDefaultUiCamera, // le HUD (UI) reste sur cette caméra malgré la caméra 2D des instruments
    ));
}

fn update_camera(
    sim: Res<Sim>,
    input: Res<FlightInput>,
    mut q: Query<&mut Transform, With<ChaseCam>>,
) {
    let st = &sim.0.state;
    let pos = ned_to_bevy(st.position_arr());
    let fwd = ned_to_bevy(st.forward());
    let up = ned_to_bevy(st.up_dir());
    for mut t in &mut q {
        if input.cockpit_view {
            t.translation = pos + fwd * 1.2 + up * 1.0;
            t.look_to(fwd, up);
        } else {
            t.translation = pos - fwd * 22.0 + up * 7.0;
            t.look_at(pos + fwd * 6.0, up);
        }
    }
}

// ---------------------------------------------------------------------------
// Cycle jour/nuit : soleil animé, ciel et lumière selon l'heure (jour en 8 min).
// ---------------------------------------------------------------------------
fn update_daynight(
    time: Res<Time>,
    mut clock: ResMut<GameClock>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mut q: Query<(&mut Transform, &mut DirectionalLight), With<Sun>>,
) {
    clock.hours = (clock.hours + time.delta_secs() * (24.0 / 480.0)) % 24.0;
    let h = clock.hours;

    // Progression du jour entre 6 h et 18 h ; élévation du soleil = sin.
    let day = ((h - 6.0) / 12.0).clamp(0.0, 1.0);
    let angle = day * std::f32::consts::PI;
    let elev = if (6.0..=18.0).contains(&h) { angle.sin() } else { 0.0 };

    // Direction vers le soleil (arc Est→Ouest dans le plan X-Y).
    let toward_sun = Vec3::new(angle.cos(), angle.sin().max(0.02), 0.25).normalize();
    for (mut t, mut light) in &mut q {
        t.look_to(-toward_sun, Vec3::Y); // la lumière voyage à l'opposé du soleil
        light.illuminance = 11000.0 * elev;
        light.color = lerp3([1.0, 0.6, 0.35], [1.0, 0.98, 0.95], elev); // chaud → blanc
    }

    ambient.brightness = 60.0 + 480.0 * elev;

    let night = [0.02, 0.03, 0.08];
    let dawn = [0.95, 0.55, 0.35];
    let day_sky = [0.52, 0.70, 0.95];
    clear.0 = if elev <= 0.01 {
        lerp3(night, night, 0.0)
    } else if elev < 0.2 {
        lerp3(night, dawn, elev / 0.2)
    } else {
        lerp3(dawn, day_sky, (elev - 0.2) / 0.8)
    };
}

// ---------------------------------------------------------------------------
// Entrées (engine/input). Mapping des contrôles de la spec.
// ---------------------------------------------------------------------------
fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    time: Res<Time>,
    menu: Res<Menu>,
    classroom: Res<Classroom>,
    login: Res<Login>,
    mut input: ResMut<FlightInput>,
) {
    if menu.open || classroom.open || login.open {
        return; // login / menu / salle de classe ouverts : les touches pilotent l'UI
    }
    let dt = time.delta_secs();
    let rate = 1.8 * dt;
    let approach = |v: f32, target: f32| -> f32 {
        if v < target {
            (v + rate).min(target)
        } else {
            (v - rate).max(target)
        }
    };

    // --- Cibles clavier : Tangage ↑/↓ (cabrer = ↓), Roulis ←/→, Lacet Q/E. ---
    let mut e_tgt = keys.pressed(KeyCode::ArrowDown) as i32 as f32 - keys.pressed(KeyCode::ArrowUp) as i32 as f32;
    let mut a_tgt = keys.pressed(KeyCode::ArrowRight) as i32 as f32 - keys.pressed(KeyCode::ArrowLeft) as i32 as f32;
    let mut r_tgt = keys.pressed(KeyCode::KeyE) as i32 as f32 - keys.pressed(KeyCode::KeyQ) as i32 as f32;
    let mut throttle_up = keys.pressed(KeyCode::KeyZ);
    let mut throttle_down = keys.pressed(KeyCode::KeyX);

    // --- Manette (prioritaire si un stick est dévié). ---
    if let Some(gp) = gamepads.iter().next() {
        let dz = |v: f32| if v.abs() < 0.12 { 0.0 } else { v };
        let lx = dz(gp.get(GamepadAxis::LeftStickX).unwrap_or(0.0));
        let ly = dz(gp.get(GamepadAxis::LeftStickY).unwrap_or(0.0));
        let rx = dz(gp.get(GamepadAxis::RightStickX).unwrap_or(0.0));
        if lx != 0.0 {
            a_tgt = lx;
        }
        if ly != 0.0 {
            e_tgt = -ly; // stick vers le haut = piquer
        }
        if rx != 0.0 {
            r_tgt = rx;
        }
        throttle_up |= gp.pressed(GamepadButton::RightTrigger2);
        throttle_down |= gp.pressed(GamepadButton::LeftTrigger2);
        if gp.just_pressed(GamepadButton::East) {
            input.flaps = cycle_flaps(input.flaps);
        }
        if gp.just_pressed(GamepadButton::West) {
            input.gear_down = !input.gear_down;
        }
        if gp.just_pressed(GamepadButton::South) {
            input.cockpit_view = !input.cockpit_view;
        }
        if gp.just_pressed(GamepadButton::Select) {
            input.parking = !input.parking;
        }
        if gp.just_pressed(GamepadButton::Start) {
            input.paused = !input.paused;
        }
    }

    // --- Application (lissage vers la cible). ---
    input.elevator = approach(input.elevator, e_tgt);
    input.aileron = approach(input.aileron, a_tgt);
    input.rudder = approach(input.rudder, r_tgt);
    if throttle_up {
        input.throttle = (input.throttle + 0.5 * dt).min(1.0);
    }
    if throttle_down {
        input.throttle = (input.throttle - 0.5 * dt).max(0.0);
    }

    // --- Boutons clavier. ---
    if keys.just_pressed(KeyCode::KeyF) {
        input.flaps = cycle_flaps(input.flaps);
    }
    if keys.just_pressed(KeyCode::KeyG) {
        input.gear_down = !input.gear_down;
    }
    if keys.just_pressed(KeyCode::Space) {
        input.parking = !input.parking;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        input.cockpit_view = true;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        input.cockpit_view = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        input.paused = !input.paused;
    }

    // Dès qu'on met les gaz, on relâche le frein de parking.
    if input.throttle > 0.05 {
        input.parking = false;
    }
}

// ---------------------------------------------------------------------------
// Vol (engine/flight) : pont vers fdm.
// ---------------------------------------------------------------------------
fn step_flight(
    time: Res<Time>,
    input: Res<FlightInput>,
    menu: Res<Menu>,
    classroom: Res<Classroom>,
    login: Res<Login>,
    mut sim: ResMut<Sim>,
) {
    if input.paused || menu.open || classroom.open || login.open {
        return;
    }
    let brake = if input.parking { 1.0 } else { 0.0 };
    let controls = Controls {
        elevator: input.elevator,
        aileron: input.aileron,
        rudder: input.rudder,
        throttle: input.throttle,
        flaps: input.flaps,
        brake,
    };
    let dt = time.delta_secs().min(1.0 / 20.0);
    sim.0.step_with_terrain(dt, controls, terrain_height);
}

/// Détecte le toucher des roues, mémorise le taux de chute (ft/min) et, si le
/// vol a duré, l'enregistre au backend (carnet de vol / progression).
fn detect_landing(
    sim: Res<Sim>,
    time: Res<Time>,
    menu: Res<Menu>,
    session: Res<net::Session>,
    mut landing: ResMut<Landing>,
) {
    let now = sim.0.telemetry.on_ground;
    if !now {
        landing.air_secs += time.delta_secs();
    }
    if now && !landing.prev_ground {
        // vertical_speed() est positif vers le haut ; au poser il est négatif.
        let sink = (-sim.0.state.vertical_speed() * 196.850_4).max(0.0);
        landing.last_sink_fpm = Some(sink);
        // On n'enregistre qu'un vrai vol (pas un rebond au roulage).
        if landing.air_secs > 10.0 {
            let code = if menu.chosen_aircraft_code.is_empty() {
                "C172"
            } else {
                &menu.chosen_aircraft_code
            };
            session.record_flight(
                code,
                &menu.chosen_scenario,
                (landing.air_secs / 60.0) as f64,
                Some(sink as f64),
            );
        }
        landing.air_secs = 0.0;
    }
    landing.prev_ground = now;
}

/// Touche R : refait le plein (pratique après une panne sèche).
fn refuel_input(keys: Res<ButtonInput<KeyCode>>, mut sim: ResMut<Sim>) {
    if keys.just_pressed(KeyCode::KeyR) {
        sim.0.refuel();
    }
}

/// Touche K : coupe le moteur (panne) ou le redémarre — pour s'entraîner au
/// plané et aux atterrissages moteur réduit.
fn engine_input(keys: Res<ButtonInput<KeyCode>>, mut sim: ResMut<Sim>) {
    if keys.just_pressed(KeyCode::KeyK) {
        if sim.0.engine_power() > 0.0 {
            sim.0.fail_engine();
        } else {
            sim.0.restart_engine();
        }
    }
}

/// Touche I : entre/sort des conditions givrantes. Touche H : dégivre.
fn ice_input(keys: Res<ButtonInput<KeyCode>>, mut sim: ResMut<Sim>) {
    if keys.just_pressed(KeyCode::KeyI) {
        let on = sim.0.icing_rate() > 0.0;
        sim.0.set_icing(if on { 0.0 } else { 1.0 });
    }
    if keys.just_pressed(KeyCode::KeyH) {
        sim.0.deice();
    }
}

/// Touche M : interrupteur général (master). Bus coupé = instruments éteints.
fn master_input(keys: Res<ButtonInput<KeyCode>>, mut sim: ResMut<Sim>) {
    if keys.just_pressed(KeyCode::KeyM) {
        let on = sim.0.master_on();
        sim.0.set_master(!on);
    }
}

/// Touches [ et ] : compensateur de profondeur (trim), ajusté en continu.
fn trim_input(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut sim: ResMut<Sim>) {
    let rate = 0.5 * time.delta_secs();
    if keys.pressed(KeyCode::BracketRight) {
        sim.0.adjust_trim(rate); // ] = cabreur (nez haut)
    }
    if keys.pressed(KeyCode::BracketLeft) {
        sim.0.adjust_trim(-rate); // [ = piqueur (nez bas)
    }
}

/// Touches , et . : calage altimétrique (QNH), ajusté en continu (hPa).
fn qnh_input(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut sim: ResMut<Sim>) {
    let rate = 8.0 * time.delta_secs();
    if keys.pressed(KeyCode::Period) {
        sim.0.adjust_qnh(rate); // . monte le calage
    }
    if keys.pressed(KeyCode::Comma) {
        sim.0.adjust_qnh(-rate); // , baisse le calage
    }
}

/// Éteint la caméra des instruments quand le bus électrique n'est pas alimenté.
fn update_panel_power(sim: Res<Sim>, mut q: Query<&mut Camera, With<InstrumentCam>>) {
    let on = sim.0.telemetry.electrical_on;
    for mut cam in &mut q {
        if cam.is_active != on {
            cam.is_active = on;
        }
    }
}

/// Allume les feux de navigation si le bus électrique est sous tension ; la
/// balise anticollision clignote (~1 Hz).
fn update_nav_lights(
    sim: Res<Sim>,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    nav_q: Query<(&NavLight, &MeshMaterial3d<StandardMaterial>)>,
    beacon_q: Query<(&Beacon, &MeshMaterial3d<StandardMaterial>)>,
) {
    let off = LinearRgba::rgb(0.0, 0.0, 0.0);
    let powered = sim.0.telemetry.electrical_on;

    for (nav, mat) in &nav_q {
        if let Some(m) = materials.get_mut(&mat.0) {
            m.emissive = if powered { nav.0 } else { off };
        }
    }

    // Flash bref ~1 fois par seconde.
    let flash = powered && (time.elapsed_secs() % 1.0) < 0.12;
    for (beacon, mat) in &beacon_q {
        if let Some(m) = materials.get_mut(&mat.0) {
            m.emissive = if flash { beacon.0 } else { off };
        }
    }
}

// ---------------------------------------------------------------------------
// Son moteur : lancement + modulation (régime via hauteur, volume via gaz).
// ---------------------------------------------------------------------------
fn setup_engine_audio(mut commands: Commands, mut sources: ResMut<Assets<EngineAudio>>) {
    let handle = sources.add(EngineAudio);
    commands.spawn((
        AudioPlayer(handle),
        // Source infinie : PlaybackMode::Once (pas de bufferisation d'un flux sans fin).
        // On démarre à volume nul, update_engine_audio monte le son en douceur.
        PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::new(0.0), ..default() },
        EngineSound,
    ));
}

fn update_engine_audio(
    sim: Res<Sim>,
    input: Res<FlightInput>,
    q: Query<&AudioSink, With<EngineSound>>,
) {
    // Le sink n'existe qu'une fois la lecture démarrée (une image après le spawn).
    let Ok(sink) = q.get_single() else {
        return;
    };

    let t = &sim.0.telemetry;
    let airflow = (t.airspeed / 90.0).clamp(0.0, 1.0);

    // Régime moteur AUDIBLE = régime disponible (0 en panne / panne sèche) × gaz.
    // Même au ralenti (gaz 0) un moteur qui tourne fait du bruit (0.25).
    let power = if t.out_of_fuel { 0.0 } else { sim.0.engine_power() };
    let engine_rpm = power * (0.25 + 0.75 * input.throttle);
    // Hélice en moulinet : léger souffle encore audible moteur coupé, en vol.
    let windmill = 0.10 * airflow * (1.0 - power);
    let level = (engine_rpm + windmill).clamp(0.0, 1.0);

    let target_speed = 0.6 + 1.2 * level; // hauteur : ~0.6 (coupé) → ~1.8 (plein gaz)
    // Silence total à l'arrêt moteur coupé ; sinon volume proportionnel.
    let target_vol = if input.paused || level < 0.01 {
        0.0
    } else {
        0.08 + 0.55 * level
    };

    // Lissage exponentiel : évite les sauts brusques de hauteur/volume.
    let speed = sink.speed() + (target_speed - sink.speed()) * 0.08;
    let vol = sink.volume() + (target_vol - sink.volume()) * 0.08;
    sink.set_speed(speed.max(0.05));
    sink.set_volume(vol.max(0.0));
}

// ---------------------------------------------------------------------------
// Instruments de cockpit (« six-pack ») — rendu 2D sur une caméra en
// surimpression. Isolés sur le render layer 1 ; le HUD texte reste sur la
// caméra 3D (marquée IsDefaultUiCamera). Chaque cadran = cercle + graduations
// + bezel, et une aiguille pivotante dont update_instruments règle l'angle.
// ---------------------------------------------------------------------------
const DIAL_R: f32 = 68.0;
/// Hauteur (px, depuis le centre écran) du bandeau d'instruments en bas.
const STRIP_Y: f32 = -284.0;

// --- ILS / approche (piste au cap Nord, on se pose en venant du Sud). ---
/// Zone de toucher visée (nord, m) ; la piste est centrée sur l'origine, on
/// atterrit vers le Nord au-dessus du seuil Sud (barres à nord ≈ -287).
const RWY_TD_NORTH: f32 = -260.0;
/// Pente de descente nominale (degrés).
const GS_DEG: f32 = 3.0;

/// Repère l'aiguille (ou la carte) à animer, selon la grandeur affichée.
#[derive(Component, Clone, Copy)]
enum Needle {
    Airspeed,
    AltHundreds,
    AltThousands,
    Vsi,
    Heading,
    AttitudeBar,
    /// Barre verticale de localizer (déviation latérale).
    Localizer,
    /// Barre horizontale de glide (déviation verticale).
    Glideslope,
}

/// Déviations ILS calculées par `update_instruments`, lues par le HUD.
#[derive(Resource, Default)]
struct Ils {
    active: bool,
    dev_loc: f32, // >0 = avion à droite de l'axe
    dev_gs: f32,  // >0 = avion au-dessus du plan
    dist_m: f32,
}

/// Feu PAPI : blanc si l'angle de descente vu de l'avion dépasse `angle`,
/// rouge sinon. Deux blancs + deux rouges = sur le bon plan.
#[derive(Component)]
struct Papi {
    angle: f32,
}

/// Angle (rad) d'une aiguille de cadran : f∈[0,1] balaie ~300° dans le sens
/// horaire, aiguille verticale (midi) à f=0.5.
fn gauge_angle(f: f32) -> f32 {
    (1.0 - 2.0 * f) * 150.0_f32.to_radians()
}

/// Spawne un cadran commun (fond + graduations + bezel) et renvoie sa racine,
/// à laquelle l'appelant ajoute ensuite l'aiguille marquée.
#[allow(clippy::too_many_arguments)]
fn spawn_dial(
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
struct InstrumentCam;

fn setup_instruments(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ColorMaterial>>,
) {
    use std::f32::consts::{FRAC_PI_2, PI};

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
    let m_card = meshes.add(CircularSector::from_radians(DIAL_R * 1.7, PI));
    let m_mask = meshes.add(Annulus::new(DIAL_R, DIAL_R * 1.95));
    let m_wing = meshes.add(Rectangle::new(46.0, 4.0));
    let m_dot = meshes.add(Rectangle::new(7.0, 7.0));
    let m_rollptr = meshes.add(Rectangle::new(4.0, 10.0));
    let magenta = mats.add(Color::srgb(0.85, 0.20, 0.85));
    let m_loc = meshes.add(Rectangle::new(3.0, 2.0 * (DIAL_R - 24.0)));
    let m_gs = meshes.add(Rectangle::new(2.0 * (DIAL_R - 24.0), 3.0));
    commands
        .spawn((Transform::from_xyz(xs[1], STRIP_Y, 1.0), Visibility::default(), layer.clone()))
        .with_children(|p| {
            // Carte ciel/sol : tourne (roulis) et se translate (tangage).
            p.spawn((Transform::from_xyz(0.0, 0.0, 2.0), Visibility::default(), Needle::AttitudeBar, layer.clone()))
                .with_children(|c| {
                    c.spawn((Mesh2d(m_card.clone()), MeshMaterial2d(sky.clone()), Transform::from_xyz(0.0, 0.0, 0.0), layer.clone()));
                    c.spawn((
                        Mesh2d(m_card.clone()),
                        MeshMaterial2d(ground.clone()),
                        Transform { translation: Vec3::new(0.0, 0.0, 0.1), rotation: Quat::from_rotation_z(PI), ..default() },
                        layer.clone(),
                    ));
                });
            // Masque circulaire : cache le débord de la carte hors du cadran.
            p.spawn((Mesh2d(m_mask.clone()), MeshMaterial2d(bezel.clone()), Transform::from_xyz(0.0, 0.0, 4.0), layer.clone()));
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
fn update_instruments(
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
    let roll = s.roll_deg();
    let pitch = s.pitch_deg();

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
            Needle::AttitudeBar => {
                tr.rotation = Quat::from_rotation_z(-roll.to_radians());
                tr.translation.y = (-pitch * 2.0).clamp(-42.0, 42.0);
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

/// Met à jour la couleur des feux PAPI selon la pente d'approche vue de l'avion.
fn update_papi(
    sim: Res<Sim>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    q: Query<(&Papi, &MeshMaterial3d<StandardMaterial>)>,
) {
    let pos = sim.0.state.position_arr();
    let along = (RWY_TD_NORTH - pos[0]).max(1.0);
    let gs = sim.0.state.altitude().atan2(along).to_degrees();
    for (papi, mat) in &q {
        if let Some(m) = materials.get_mut(&mat.0) {
            if gs >= papi.angle {
                m.base_color = Color::WHITE;
                m.emissive = LinearRgba::rgb(6.0, 6.0, 6.0);
            } else {
                m.base_color = Color::srgb(1.0, 0.12, 0.10);
                m.emissive = LinearRgba::rgb(6.0, 0.3, 0.2);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Menu de sélection (au lancement) : liste le catalogue (backend ou local),
// on choisit un avion + un scénario, Entrée lance le vol. Tant que le menu est
// ouvert, les commandes et la physique sont gelées (voir read_input/step_flight).
// ---------------------------------------------------------------------------
#[derive(Resource)]
struct Menu {
    open: bool,
    aircraft_idx: usize,
    scenario_idx: usize,
    chosen_aircraft: String,
    chosen_aircraft_code: String,
    chosen_scenario: String,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            open: true,
            aircraft_idx: 0,
            scenario_idx: 0,
            chosen_aircraft: String::new(),
            chosen_aircraft_code: String::new(),
            chosen_scenario: String::new(),
        }
    }
}

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct MenuList;

/// Avions locaux par défaut : (libellé affiché, code catalogue).
fn default_aircraft() -> Vec<(String, String)> {
    vec![
        ("Cessna 172 Skyhawk (C172)".to_string(), "C172".to_string()),
        ("Piper PA-28 (PA28)".to_string(), "PA28".to_string()),
        ("Diamond DA40 (DA40)".to_string(), "DA40".to_string()),
    ]
}

fn default_scenarios() -> Vec<String> {
    vec![
        "Tour de piste".to_string(),
        "Approche ILS".to_string(),
        "VFR de nuit".to_string(),
    ]
}

/// Listes à afficher : avions (libellé, code), scénarios, ligne d'état.
fn catalog_lists(backend: &net::Backend) -> (Vec<(String, String)>, Vec<String>, String) {
    match &backend.status {
        net::BackendStatus::Online(d) if !d.aircraft.is_empty() => {
            let ac = d
                .aircraft
                .iter()
                .map(|a| (format!("{} ({})", a.name, a.code), a.code.clone()))
                .collect();
            let sc = if d.scenarios.is_empty() {
                default_scenarios()
            } else {
                d.scenarios.iter().map(|s| s.title.clone()).collect()
            };
            (ac, sc, format!("backend en ligne — assets v{}", d.latest_asset_version))
        }
        net::BackendStatus::Connecting => {
            (default_aircraft(), default_scenarios(), "connexion au backend…".to_string())
        }
        _ => (default_aircraft(), default_scenarios(), "hors ligne — catalogue local".to_string()),
    }
}

fn setup_menu(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.88)),
            MenuRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("ACADÉMIE DE PILOTAGE"),
                TextFont { font_size: 34.0, ..default() },
                TextColor(Color::srgb(0.95, 0.95, 0.98)),
            ));
            p.spawn((
                Text::new("Sélection de vol"),
                TextFont { font_size: 16.0, ..default() },
                TextColor(Color::srgb(0.70, 0.72, 0.80)),
            ));
            p.spawn((
                Text::new(""),
                TextFont { font_size: 18.0, ..default() },
                TextColor(Color::srgb(0.92, 0.92, 0.96)),
                MenuList,
            ));
            p.spawn((
                Text::new("↑/↓ avion    ←/→ scénario    Entrée : commencer"),
                TextFont { font_size: 14.0, ..default() },
                TextColor(Color::srgb(0.70, 0.72, 0.80)),
            ));
        });
}

fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    backend: Res<net::Backend>,
    login: Res<Login>,
    mut menu: ResMut<Menu>,
    mut sim: ResMut<Sim>,
) {
    if login.open || !menu.open {
        return;
    }
    let (aircraft, scenarios, _) = catalog_lists(&backend);
    let (na, ns) = (aircraft.len().max(1), scenarios.len().max(1));

    if keys.just_pressed(KeyCode::ArrowDown) {
        menu.aircraft_idx = (menu.aircraft_idx + 1) % na;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        menu.aircraft_idx = (menu.aircraft_idx + na - 1) % na;
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        menu.scenario_idx = (menu.scenario_idx + 1) % ns;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        menu.scenario_idx = (menu.scenario_idx + ns - 1) % ns;
    }

    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        let (label, code) = aircraft
            .get(menu.aircraft_idx.min(na - 1))
            .cloned()
            .unwrap_or_else(|| ("Cessna 172 (C172)".to_string(), "C172".to_string()));
        menu.chosen_aircraft = label;
        menu.chosen_aircraft_code = code.clone();
        menu.chosen_scenario = scenarios.get(menu.scenario_idx.min(ns - 1)).cloned().unwrap_or_default();
        menu.open = false;

        // Charge l'avion choisi : le choix du menu change vraiment le vol.
        sim.0 = Simulation::new(Aircraft::from_code(&code), State::on_ground())
            .with_weather(default_weather());
    }
}

fn update_menu(
    menu: Res<Menu>,
    backend: Res<net::Backend>,
    mut root_q: Query<&mut Visibility, With<MenuRoot>>,
    mut list_q: Query<&mut Text, With<MenuList>>,
) {
    for mut v in &mut root_q {
        *v = if menu.open { Visibility::Visible } else { Visibility::Hidden };
    }
    if !menu.open {
        return;
    }

    let (aircraft, scenarios, status) = catalog_lists(&backend);
    let mut s = String::from("AVIONS\n");
    for (i, (label, _code)) in aircraft.iter().enumerate() {
        s.push_str(if i == menu.aircraft_idx { "  ▶ " } else { "     " });
        s.push_str(label);
        s.push('\n');
    }
    s.push_str("\nSCÉNARIOS\n");
    for (i, name) in scenarios.iter().enumerate() {
        s.push_str(if i == menu.scenario_idx { "  ▶ " } else { "     " });
        s.push_str(name);
        s.push('\n');
    }
    s.push_str(&format!("\n{status}"));

    for mut text in &mut list_q {
        text.0 = s.clone();
    }
}

// ---------------------------------------------------------------------------
// Salle de classe (formation) — les cours s'affichent DANS LE JEU. On ouvre
// l'écran avec T, on choisit une leçon (↑/↓), on lit le cours. Contenu servi
// par le backend ; secours local hors ligne.
// ---------------------------------------------------------------------------
#[derive(Resource, Default)]
struct Classroom {
    open: bool,
    index: usize,
    // --- Quiz en cours ---
    quiz_active: bool,
    quiz_code: String,
    questions: Vec<LocalQuestion>,
    q_current: usize,
    answers: Vec<usize>,
    finished: bool,
    score: u32,
}

/// Question de quiz locale (avec la bonne réponse) pour jouer hors ligne.
#[derive(Clone)]
struct LocalQuestion {
    prompt: String,
    choices: Vec<String>,
    correct: usize,
}

/// Banque de quiz locale, par code de leçon (miroir du seed backend).
fn quiz_for(code: &str) -> Vec<LocalQuestion> {
    let q = |prompt: &str, choices: &[&str], correct: usize| LocalQuestion {
        prompt: prompt.to_string(),
        choices: choices.iter().map(|s| s.to_string()).collect(),
        correct,
    };
    match code {
        "aero-portance" => vec![
            q(
                "Que se passe-t-il au-delà de l'incidence critique ?",
                &["La portance augmente encore", "La portance s'effondre (décrochage)", "La traînée disparaît", "Rien de particulier"],
                1,
            ),
            q(
                "De quoi dépend la pression dynamique ?",
                &["De la couleur de l'avion", "Du carré de la vitesse-air", "De l'heure de la journée", "Du poids seul"],
                1,
            ),
        ],
        "meteo-vent" => vec![
            q(
                "Un vent debout rend la vitesse-air :",
                &["Plus faible", "Identique", "Plus élevée", "Nulle"],
                2,
            ),
            q(
                "Un altimètre mal calé (QNH réglé trop bas) indique une altitude :",
                &["Exacte", "Plus élevée que la réalité", "Plus faible que la réalité", "Négative"],
                2,
            ),
        ],
        "proc-ils" => vec![q(
            "Sur les PAPI, « deux blancs, deux rouges » signifie :",
            &["Trop haut", "Trop bas", "Sur le plan", "Hors service"],
            2,
        )],
        _ => vec![],
    }
}

#[derive(Component)]
struct ClassroomRoot;

#[derive(Component)]
struct ClassroomText;

/// Leçons locales de secours quand le backend est injoignable (résumé court).
fn fallback_lessons() -> Vec<net::LessonDto> {
    let l = |code: &str, module: &str, title: &str, content: &str, scn: Option<&str>| net::LessonDto {
        code: code.to_string(),
        module: module.to_string(),
        title: title.to_string(),
        summary: Some(content.to_string()),
        content: Some(content.to_string()),
        scenario_code: scn.map(|s| s.to_string()),
    };
    vec![
        l("aero-portance", "AERODYNAMIQUE", "Portance et décrochage",
          "La portance dépend de la pression dynamique (½·ρ·V²), de la surface alaire et du coefficient de portance, qui croît avec l'incidence jusqu'à une valeur critique. Au-delà, l'écoulement décolle : la portance s'effondre (décrochage). On le repousse en abaissant l'incidence.",
          Some("FIRST_SOLO")),
        l("meteo-vent", "METEO", "Vent, QNH et vitesse-air",
          "Les forces dépendent de la vitesse-air (par rapport à l'air), pas de la vitesse sol : un vent debout l'augmente, un vent arrière la diminue. L'altimètre se cale sur une pression (QNH) ; mal calé, il indique une altitude fausse (~27 ft par hPa).",
          None),
        l("sys-moteur", "SYSTEMES", "Moteur, hélice et carburant",
          "L'hélice transforme la puissance en poussée, qui chute avec la vitesse. Le carburant se consomme selon le régime et allège l'avion ; réservoir vide, c'est la panne sèche. Une panne moteur impose un plané à la finesse maximale.",
          None),
        l("proc-ils", "PROCEDURES", "Approche ILS",
          "L'ILS guide vers la piste : le localizer donne l'alignement, le glide le plan de descente (~3°). On centre la croix de guidage ; les PAPI confirment le plan (deux blancs, deux rouges = sur le plan).",
          Some("ILS_APPROACH")),
    ]
}

/// Leçons à afficher : celles du backend si en ligne, sinon le secours local.
fn classroom_lessons(backend: &net::Backend) -> Vec<net::LessonDto> {
    match &backend.status {
        net::BackendStatus::Online(d) if !d.lessons.is_empty() => d.lessons.clone(),
        _ => fallback_lessons(),
    }
}

fn setup_classroom(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                padding: UiRect::all(Val::Px(28.0)),
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.10, 0.94)),
            Visibility::Hidden,
            ClassroomRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("SALLE DE CLASSE — FORMATION"),
                TextFont { font_size: 28.0, ..default() },
                TextColor(Color::srgb(0.95, 0.95, 0.98)),
            ));
            p.spawn((
                Text::new(""),
                TextFont { font_size: 15.0, ..default() },
                TextColor(Color::srgb(0.90, 0.92, 0.96)),
                Node { width: Val::Px(1040.0), ..default() },
                ClassroomText,
            ));
        });
}

fn classroom_input(
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<Menu>,
    backend: Res<net::Backend>,
    session: Res<net::Session>,
    login: Res<Login>,
    mut classroom: ResMut<Classroom>,
) {
    if menu.open || login.open {
        return; // pas pendant le login ni le menu de sélection
    }
    if keys.just_pressed(KeyCode::KeyT) {
        classroom.open = !classroom.open;
        if !classroom.open {
            classroom.quiz_active = false; // on quitte : on ferme un quiz en cours
        }
    }
    if !classroom.open {
        return;
    }

    let lessons = classroom_lessons(&backend);
    let n = lessons.len().max(1);
    let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);

    if !classroom.quiz_active {
        // --- Mode lecture ---
        if keys.just_pressed(KeyCode::ArrowDown) {
            classroom.index = (classroom.index + 1) % n;
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            classroom.index = (classroom.index + n - 1) % n;
        }
        if enter {
            let idx = classroom.index.min(lessons.len().saturating_sub(1));
            if let Some(l) = lessons.get(idx) {
                let qs = quiz_for(&l.code);
                if !qs.is_empty() {
                    classroom.quiz_code = l.code.clone();
                    classroom.questions = qs;
                    classroom.q_current = 0;
                    classroom.answers.clear();
                    classroom.finished = false;
                    classroom.score = 0;
                    classroom.quiz_active = true;
                }
            }
        }
    } else if classroom.finished {
        // --- Écran de résultat : Entrée pour revenir au cours ---
        if enter {
            classroom.quiz_active = false;
        }
    } else {
        // --- Quiz en cours : touches 1 à 4 pour répondre ---
        let pick = if keys.just_pressed(KeyCode::Digit1) {
            Some(0)
        } else if keys.just_pressed(KeyCode::Digit2) {
            Some(1)
        } else if keys.just_pressed(KeyCode::Digit3) {
            Some(2)
        } else if keys.just_pressed(KeyCode::Digit4) {
            Some(3)
        } else {
            None
        };
        if let Some(p) = pick {
            let cur = classroom.q_current;
            let valid = classroom.questions.get(cur).is_some_and(|q| p < q.choices.len());
            if valid {
                classroom.answers.push(p);
                classroom.q_current += 1;
                if classroom.q_current >= classroom.questions.len() {
                    let correct = classroom
                        .answers
                        .iter()
                        .zip(classroom.questions.iter())
                        .filter(|(a, q)| **a == q.correct)
                        .count();
                    let total = classroom.questions.len().max(1);
                    classroom.score = (100 * correct / total) as u32;
                    classroom.finished = true;
                    // Envoi au backend : correction + progression côté serveur.
                    let answers_i32: Vec<i32> = classroom.answers.iter().map(|&a| a as i32).collect();
                    session.submit_quiz(&classroom.quiz_code, answers_i32);
                }
            }
        }
    }
}

fn update_classroom(
    classroom: Res<Classroom>,
    backend: Res<net::Backend>,
    session: Res<net::Session>,
    mut root_q: Query<&mut Visibility, With<ClassroomRoot>>,
    mut text_q: Query<&mut Text, With<ClassroomText>>,
) {
    for mut v in &mut root_q {
        *v = if classroom.open { Visibility::Visible } else { Visibility::Hidden };
    }
    if !classroom.open {
        return;
    }

    let header = if session.is_authed() {
        match session.syllabus_pct() {
            Some(p) => format!("Élève : {} · progression {} %\n\n", session.username(), p),
            None => format!("Élève : {}\n\n", session.username()),
        }
    } else {
        "Non connecté — la progression n'est pas enregistrée\n\n".to_string()
    };
    let body = if classroom.quiz_active {
        render_quiz(&classroom)
    } else {
        render_reading(&classroom, &backend)
    };
    let s = format!("{header}{body}");

    for mut text in &mut text_q {
        text.0 = s.clone();
    }
}

/// Mode lecture : liste des leçons + contenu de la leçon sélectionnée.
fn render_reading(classroom: &Classroom, backend: &net::Backend) -> String {
    let lessons = classroom_lessons(backend);
    let idx = classroom.index.min(lessons.len().saturating_sub(1));

    let source = match &backend.status {
        net::BackendStatus::Online(d) if !d.lessons.is_empty() => "backend",
        _ => "hors ligne (local)",
    };

    let mut s = format!("Programme — {} leçon(s) · source : {}\n\n", lessons.len(), source);
    for (i, l) in lessons.iter().enumerate() {
        s.push_str(if i == idx { "  ▶ " } else { "     " });
        s.push_str(&format!("[{}] {}\n", l.module, l.title));
    }
    s.push_str("\n──────────────────────────────\n\n");
    if let Some(l) = lessons.get(idx) {
        s.push_str(&format!("{}   ·   {}\n\n", l.title, l.module));
        if let Some(c) = &l.content {
            s.push_str(c);
        } else if let Some(su) = &l.summary {
            s.push_str(su);
        }
        if let Some(scn) = &l.scenario_code {
            s.push_str(&format!("\n\n➤ Exercice pratique : scénario « {} »", scn));
        }
        let qn = quiz_for(&l.code).len();
        if qn > 0 {
            s.push_str(&format!("\n\n[Entrée] passer le quiz ({} questions)", qn));
        }
    }
    s.push_str("\n\n↑/↓ choisir une leçon      T fermer");
    s
}

/// Mode quiz : question courante + choix, ou écran de résultat.
fn render_quiz(classroom: &Classroom) -> String {
    if classroom.finished {
        let passed = classroom.score >= 70;
        return format!(
            "QUIZ — {}\n\nRésultat : {} %\n{}\n\nEntrée : revenir au cours      T fermer",
            classroom.quiz_code,
            classroom.score,
            if passed { "✔  Réussi (seuil 70 %)" } else { "✘  Échoué (seuil 70 %)" },
        );
    }
    let total = classroom.questions.len();
    let cur = classroom.q_current.min(total.saturating_sub(1));
    let mut s = format!("QUIZ — {}\n\nQuestion {}/{}\n\n", classroom.quiz_code, cur + 1, total);
    if let Some(q) = classroom.questions.get(cur) {
        s.push_str(&q.prompt);
        s.push_str("\n\n");
        for (i, c) in q.choices.iter().enumerate() {
            s.push_str(&format!("  {}) {}\n", i + 1, c));
        }
    }
    s.push_str("\nTape le numéro de ta réponse (1-4)      T fermer");
    s
}

// ---------------------------------------------------------------------------
// Écran de connexion (login) dans le jeu : l'élève saisit ses identifiants
// (ou Échap pour jouer en invité). La saisie passe par les événements clavier.
// ---------------------------------------------------------------------------
#[derive(Resource)]
struct Login {
    open: bool,
    username: String,
    password: String,
    field: usize, // 0 = identifiant, 1 = mot de passe
}

impl Default for Login {
    fn default() -> Self {
        Self { open: true, username: String::new(), password: String::new(), field: 0 }
    }
}

#[derive(Component)]
struct LoginRoot;

#[derive(Component)]
struct LoginText;

fn setup_login(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(16.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.98)),
            LoginRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("ACADÉMIE DE PILOTAGE — CONNEXION"),
                TextFont { font_size: 26.0, ..default() },
                TextColor(Color::srgb(0.95, 0.95, 0.98)),
            ));
            p.spawn((
                Text::new(""),
                TextFont { font_size: 18.0, ..default() },
                TextColor(Color::srgb(0.90, 0.92, 0.96)),
                Node { width: Val::Px(680.0), ..default() },
                LoginText,
            ));
        });
}

fn login_input(
    mut events: EventReader<KeyboardInput>,
    session: Res<net::Session>,
    mut login: ResMut<Login>,
) {
    if !login.open {
        return;
    }
    for ev in events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        match &ev.logical_key {
            Key::Enter => {
                if !login.username.is_empty() && !login.password.is_empty() {
                    session.login(&login.username, &login.password);
                }
            }
            Key::Escape => {
                login.open = false; // jouer en invité
            }
            Key::Tab => {
                login.field = 1 - login.field;
            }
            Key::Backspace => {
                if login.field == 0 {
                    login.username.pop();
                } else {
                    login.password.pop();
                }
            }
            Key::Space => {
                if login.field == 0 {
                    login.username.push(' ');
                } else {
                    login.password.push(' ');
                }
            }
            Key::Character(s) => {
                for c in s.chars().filter(|c| !c.is_control()) {
                    if login.field == 0 {
                        login.username.push(c);
                    } else {
                        login.password.push(c);
                    }
                }
            }
            _ => {}
        }
    }
}

fn update_login(
    mut login: ResMut<Login>,
    session: Res<net::Session>,
    mut root_q: Query<&mut Visibility, With<LoginRoot>>,
    mut text_q: Query<&mut Text, With<LoginText>>,
) {
    if login.open && session.auth_status() == net::AuthStatus::Ok {
        login.open = false; // connexion réussie : on entre dans le jeu
    }
    for mut v in &mut root_q {
        *v = if login.open { Visibility::Visible } else { Visibility::Hidden };
    }
    if !login.open {
        return;
    }

    let caret = |i: usize| if login.field == i { "_" } else { "" };
    let masked = "•".repeat(login.password.chars().count());
    let status = match session.auth_status() {
        net::AuthStatus::Pending => "Connexion…",
        net::AuthStatus::Failed => "Échec : identifiants invalides (mot de passe ≥ 8 caractères).",
        _ => "",
    };
    let s = format!(
        "Identifiant  : {}{}\nMot de passe : {}{}\n\n{}\n\nTab : changer de champ     Entrée : se connecter\n(le compte est créé s'il n'existe pas)     Échap : jouer en invité",
        login.username,
        caret(0),
        masked,
        caret(1),
        status
    );
    for mut text in &mut text_q {
        text.0 = s.clone();
    }
}

// ---------------------------------------------------------------------------
// HUD (engine/ui).
// ---------------------------------------------------------------------------
fn setup_hud(mut commands: Commands) {
    commands.spawn((
        Text::new("HUD"),
        TextFont { font_size: 20.0, ..default() },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(12.0),
            ..default()
        },
        HudText,
    ));
}

fn update_hud(
    sim: Res<Sim>,
    input: Res<FlightInput>,
    clock: Res<GameClock>,
    landing: Res<Landing>,
    ils: Res<Ils>,
    backend: Res<net::Backend>,
    menu: Res<Menu>,
    mut q: Query<&mut Text, With<HudText>>,
) {
    const MS_TO_KT: f32 = 1.943_84;
    const M_TO_FT: f32 = 3.280_84;
    const MS_TO_FPM: f32 = 196.850_4;
    let s = &sim.0.state;
    let t = &sim.0.telemetry;

    let etat = if t.stalled {
        "DÉCROCHAGE"
    } else if t.on_ground {
        "AU SOL"
    } else {
        "EN VOL"
    };

    let hh = clock.hours.floor();
    let mm = (clock.hours - hh) * 60.0;
    let poser = match landing.last_sink_fpm {
        Some(f) => {
            let q = if f < 200.0 {
                "en douceur"
            } else if f < 500.0 {
                "correct"
            } else {
                "brutal !"
            };
            format!("{:.0} ft/min ({})", f, q)
        }
        None => "—".to_string(),
    };

    let ils_line = if ils.active {
        format!(
            "\nILS       LOC {:+.1}  GS {:+.1}  dist {:.1} km",
            ils.dev_loc,
            ils.dev_gs,
            ils.dist_m / 1000.0
        )
    } else {
        String::new()
    };

    let backend_line = match &backend.status {
        net::BackendStatus::Connecting => "\nBackend   connexion…".to_string(),
        net::BackendStatus::Online(d) => format!(
            "\nBackend   en ligne — {} avions, {} scénarios (assets v{})",
            d.aircraft.len(),
            d.scenarios.len(),
            d.latest_asset_version
        ),
        net::BackendStatus::Offline(_) => "\nBackend   hors ligne (jeu jouable)".to_string(),
    };

    let vol_line = if !menu.open && !menu.chosen_aircraft.is_empty() {
        format!("\nVol       {} · {}", menu.chosen_aircraft, menu.chosen_scenario)
    } else {
        String::new()
    };

    let wind_line = format!(
        "\nVent      {:03.0}° {:.0} kt",
        sim.0.wind_bearing_from_deg(),
        sim.0.wind_speed() * MS_TO_KT
    );

    let fuel_line = format!(
        "\nCarburant {:>5.0} L ({:.0} %){}",
        sim.0.fuel_l(),
        sim.0.fuel_fraction() * 100.0,
        if t.out_of_fuel { "  PANNE SÈCHE" } else { "" }
    );

    let moteur_line = if t.engine_power <= 0.0 && !t.out_of_fuel {
        "\nMoteur    EN PANNE (K pour redémarrer)".to_string()
    } else {
        String::new()
    };

    let ice_line = if t.ice > 0.01 || sim.0.icing_rate() > 0.0 {
        format!(
            "\nGivre     {:>5.0} %{}",
            t.ice * 100.0,
            if sim.0.icing_rate() > 0.0 { "  conditions givrantes" } else { "" }
        )
    } else {
        String::new()
    };

    let elec_line = if !t.electrical_on {
        "\nÉlec.     HORS TENSION (M master)".to_string()
    } else {
        format!(
            "\nBatterie  {:>5.0} %{}",
            t.battery * 100.0,
            if t.alternator_on { "" } else { "  (sur batterie)" }
        )
    };

    let trim_line = format!("\nTrim      {:>+5.0} %", sim.0.trim() * 100.0);

    let ge_line = if t.ground_effect < 0.90 && !t.on_ground {
        "\nEffet de sol actif".to_string()
    } else {
        String::new()
    };

    let txt = format!(
        "Heure     {:02.0}:{:02.0}\nVitesse   {:>5.0} kt\nAltitude  {:>5.0} ft\nQNH       {:>5.0} hPa\nVario     {:>5.0} ft/min\nCap       {:>5.0} °\nAssiette  {:>5.1} °\nInclin.   {:>5.1} °\nGaz       {:>5.0} %\nVolets    {:>5.0} %\nTrain     {}\nFrein P.  {}\nPoser     {}\n{}{}{}{}{}{}{}{}{}{}{}\n\n↑/↓ tangage  ←/→ roulis  Q/E lacet  Z/X gaz  [ ] trim  , . QNH\nF volets  G train  Espace frein P.  R plein  K moteur  I givre  H dégivrer  M master  T cours  C/V vues  Échap pause\nManette : sticks + gâchettes supportés",
        hh,
        mm,
        t.airspeed * MS_TO_KT,
        sim.0.indicated_altitude() * M_TO_FT,
        sim.0.qnh_set(),
        s.vertical_speed() * MS_TO_FPM,
        s.heading_deg(),
        s.pitch_deg(),
        s.roll_deg(),
        input.throttle * 100.0,
        input.flaps * 100.0,
        if input.gear_down { "SORTI" } else { "RENTRÉ" },
        if input.parking { "SERRÉ" } else { "relâché" },
        poser,
        etat,
        ils_line,
        backend_line,
        vol_line,
        wind_line,
        fuel_line,
        moteur_line,
        ice_line,
        elec_line,
        trim_line,
        ge_line,
    );

    for mut text in &mut q {
        text.0 = txt.clone();
    }
}
