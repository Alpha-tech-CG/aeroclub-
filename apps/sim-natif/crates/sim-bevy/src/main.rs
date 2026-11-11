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

use bevy::audio::AddAudioSource;
use bevy::prelude::*;
use fdm::Simulation;

mod net;
mod portail;
mod pages;
mod career;
mod dashboard;
mod flight;
mod world;
mod aircraft_view;
mod camera;
mod input;
mod hud;
mod audio;
mod instruments;
mod simvars;
mod fleet;
mod render;
mod screens;

use aircraft_view::*;
use audio::*;
use camera::*;
use flight::*;
use hud::*;
use input::*;
use instruments::*;
use pages::AppState;
use simvars::*;
use world::*;

// Réexports utilisés par les autres modules (`crate::Sim`, `crate::GameClock`…).
pub(crate) use flight::{default_weather, FlightInput, Landing, Sim};
pub(crate) use world::GameClock;

// ---------------------------------------------------------------------------
// Application.
// ---------------------------------------------------------------------------
fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Académie de Pilotage — Simulateur (Bevy/wgpu)".into(),
                        resolution: (1280.0_f32, 760.0_f32).into(),
                        ..default()
                    }),
                    ..default()
                })
                // Modèles 3D, etc. : dossier `assets/` partagé du simulateur.
                .set(AssetPlugin { file_path: fleet::asset_root().to_string_lossy().into_owned(), ..default() }),
        )
        .add_plugins(net::NetPlugin)
        .insert_resource(ClearColor(Color::srgb(0.52, 0.70, 0.95)))
        .insert_resource(AmbientLight { color: Color::WHITE, brightness: 400.0 })
        // Météo par zones : vent qui forcit avec l'altitude + couche givrante.
        .insert_resource(Sim(
            Simulation::new(fleet::aircraft("C172"), dev_start_state())
                .with_weather(default_weather()),
        ))
        .insert_resource(dev_start_input())
        .insert_resource(GameClock::default())
        .insert_resource(Landing::default())
        .insert_resource(Ils::default())
        // Pas de simulation fixe (physique indépendante de la fréquence d'image).
        .insert_resource(Time::<Fixed>::from_hz(SIM_HZ))
        .init_resource::<FlightPose>()
        .init_resource::<SimVars>()
        .init_resource::<ModeleCourant>()
        // Commandes (touches, boutons, axes) lues dans controls.toml.
        .insert_resource(load_bindings())
        .add_event::<SimCommand>()
        // Pages (connexion, menus, formation, carnet…) : un état Bevy par page.
        .add_plugins(pages::PagesPlugin)
        // Ciel, brume, HDR, ombres, préréglages graphiques, compteur F3.
        .add_plugins(render::RenderPlugin)
        .add_audio_source::<EngineAudio>()
        .add_systems(
            Startup,
            (setup_world, setup_aircraft, setup_camera, setup_engine_audio, setup_instruments, dev_start_aircraft),
        )
        // Le HUD n'existe que pendant le vol (détruit en sortant de l'état).
        .add_systems(OnEnter(AppState::Flight), setup_hud)
        // Physique : pas fixe, UNIQUEMENT en vol (pause et menus = simulation figée).
        // Après chaque pas : toucher des roues, puis publication du bus de variables.
        .add_systems(
            FixedUpdate,
            (step_flight, detect_landing, publish_simvars).chain().run_if(in_state(AppState::Flight)),
        )
        // Chaque image : entrées → commandes, puis affichage (pose interpolée).
        .add_systems(
            Update,
            (
                (read_input, dev_hold_controls, apply_commands).chain(),
                (
                    update_aircraft,
                    update_camera,
                    update_daynight,
                    update_instruments,
                    update_attitude,
                    update_nav_lights,
                    update_papi,
                    update_hud,
                )
                    .chain(),
            )
                .chain()
                .run_if(in_state(AppState::Flight)),
        )
        // Modèle 3D de l'avion choisi + animation des gouvernes et de l'hélice.
        .add_systems(Update, (sync_aircraft_model, bind_animated_parts, animate_aircraft).chain())
        // Toujours actifs : coupent le son et les instruments hors du vol.
        .add_systems(Update, (update_engine_audio, update_panel_power))
        .run();
}
