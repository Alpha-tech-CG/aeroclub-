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
mod generique;
mod tableau;
mod graphe_modules;
mod aeroclub;
mod cinematique;
mod personnage;
mod pages;
mod career;
mod dashboard;
mod flight;
mod world;
mod aerodrome;
mod decor;
mod cockpit;
mod region;
mod relief_lointain;
mod transition;
mod monde;
mod convoyage;
mod foret;
mod sol_national;
mod sol_envoi;
mod villes;
mod pilote_auto;
mod carte;
mod hd;
mod trafic;
mod facades;
mod pietons;
mod pilotes;
mod vitres;
mod arbres;
mod eclairage;
mod props;
mod rues;
mod maisons;
mod murs;
mod ronds_points;
mod passants;
mod trajet;
mod balisage;
mod aircraft_view;
mod camera;
mod input;
mod hud;
mod audio;
mod instruments;
mod simvars;
mod fleet;
mod ciel_env;
mod commandes;
mod prevol;
mod carburant;
mod instructeur;
mod plan_vol;
mod carte_nav;
mod atlas;
mod ils;
mod carte_vol;
mod carte_approche;
mod profil_vertical;
mod rejeu;
mod gps;
mod marque;
mod meteo;
mod atmosphere;
mod peinture;
mod pluie_vitre;
mod eau;
mod herbe;
mod aire_trafic;
mod citerne;
mod ressenti;
mod demo;
mod metar;
mod atis;
mod missions_fichier;
mod espace_instructeur;
mod reveil;
mod situation;
mod alarmes;
mod voix_radio;
mod voix;
mod circulation_aerienne;
mod collision;
mod panneaux;
mod radio;
mod salle_cours;
mod materiaux;
mod sol_detail;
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
use aerodrome::{setup_aerodrome, update_papi};
use decor::{setup_decor, Textures};
use cockpit::{setup_cockpit, update_cockpit, update_head_look, HeadLook};

// Réexports utilisés par les autres modules (`crate::Sim`, `crate::GameClock`…).
pub(crate) use flight::{default_weather, FlightInput, Landing, Sim};
pub(crate) use world::GameClock;

// ---------------------------------------------------------------------------
// Application.
// ---------------------------------------------------------------------------
fn main() {
    // Outil : `sim-bevy --exporter-relief fichier.bin` écrit le relief de la
    // région (pour le script Blender) puis quitte, sans ouvrir de fenêtre.
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--exporter-relief") {
        let path = args.get(i + 1).map(String::as_str).unwrap_or("relief.bin");
        match world::export_relief(path) {
            Ok(()) => println!("relief écrit : {path}"),
            Err(e) => eprintln!("relief : {e}"),
        }
        return;
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Académie de Pilotage — Simulateur (Bevy/wgpu)".into(),
                        // `ACADEMIE_FENETRE=LxH` (mesures de performance).
                        resolution: std::env::var("ACADEMIE_FENETRE")
                            .ok()
                            .and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))))
                            .unwrap_or((1280.0, 760.0))
                            .into(),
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
        .insert_resource(Sim({
            let mut s = Simulation::new(fleet::aircraft("C172"), dev_start_state()).with_weather(default_weather());
            // `ACADEMIE_FROID=1` : avion « froid et sombre » (mise en route complète) ;
            // `ACADEMIE_PREVOL=1` : visite prévol au démarrage (avion froid aussi).
            if std::env::var("ACADEMIE_FROID").is_ok() || std::env::var("ACADEMIE_PREVOL").is_ok() {
                s.cold_and_dark();
            }
            s
        }))
        .insert_resource(dev_start_input())
        .insert_resource(GameClock::default())
        .insert_resource(Landing::default())
        .insert_resource(Ils::default())
        .init_resource::<instruments::Avionique>()
        .insert_resource(plan_vol::RouteActive::depuis_env())
        // Pas de simulation fixe (physique indépendante de la fréquence d'image).
        .insert_resource(Time::<Fixed>::from_hz(SIM_HZ))
        .init_resource::<FlightPose>()
        .init_resource::<Textures>()
        .init_resource::<instruments::PanelImage>()
        .init_resource::<HeadLook>()
        .init_resource::<cockpit::VueSatellite>()
        .init_resource::<carte::Carte>()
        .init_resource::<carte::ChunksActifs>()
        .init_resource::<carte::PoiProche>()
        .init_resource::<hd::HdSol>()
        .init_resource::<trafic::Reseau>()
        .init_resource::<trafic::Circulation>()
        .init_resource::<trafic::VoitureJoueur>()
        .init_resource::<trafic::Alea>()
        .init_resource::<facades::Facades>()
        .init_resource::<rues::TexturesRues>()
        .init_resource::<rues::MateriauxRues>()
        .init_resource::<murs::MursVille>()
        .init_resource::<arbres::Arbres>()
        .init_resource::<SimVars>()
        .init_resource::<ModeleCourant>()
        // Commandes (touches, boutons, axes) lues dans controls.toml.
        .insert_resource(load_bindings())
        .add_event::<SimCommand>()
        // Pages (connexion, menus, formation, carnet…) : un état Bevy par page.
        .add_plugins(pages::PagesPlugin)
        .add_plugins(generique::GeneriquePlugin)
        .add_plugins(cinematique::CinematiquePlugin)
        .add_plugins(tableau::TableauPlugin)
        .add_plugins(aeroclub::AeroclubPlugin)
        .add_plugins(personnage::PersonnagePlugin)
        .add_plugins(pilotes::HumainsPlugin)
        .add_plugins(vitres::VitresPlugin)
        .add_plugins(trajet::TrajetPlugin)
        // Ciel, brume, HDR, ombres, préréglages graphiques, compteur F3.
        .add_plugins(sol_detail::SolDetailPlugin)
        .add_plugins(atmosphere::AtmospherePlugin)
        .add_plugins(peinture::PeinturePlugin)
        .add_plugins(pluie_vitre::PluieVitrePlugin)
        .add_plugins(eau::EauPlugin)
        .add_plugins(relief_lointain::ReliefLointainPlugin)
        .add_plugins(transition::TransitionPlugin)
        .add_plugins(convoyage::ConvoyagePlugin)
        .add_plugins(foret::ForetPlugin)
        .add_plugins(sol_envoi::SolEnvoiPlugin)
        .add_plugins(villes::VillesPlugin)
        .add_plugins(pilote_auto::PilotePlugin)
        .add_plugins(herbe::HerbePlugin)
        .add_plugins(aire_trafic::AireTraficPlugin)
        .add_plugins(citerne::CiternePlugin)
        .add_plugins(ressenti::RessentiPlugin)
        .add_plugins(demo::DemoPlugin)
        .add_plugins(metar::MetarPlugin)
        .add_plugins(espace_instructeur::EspaceInstructeurPlugin)
        .add_plugins(reveil::ReveilPlugin)
        .add_plugins(commandes::CommandesPlugin)
        .add_plugins(prevol::PrevolPlugin)
        .add_plugins(carburant::CarburantPlugin)
        .add_plugins(instructeur::InstructeurPlugin)
        .add_plugins(carte_vol::CarteVolPlugin)
        .add_plugins(carte_approche::CarteApprochePlugin)
        .add_plugins(profil_vertical::ProfilVerticalPlugin)
        .add_plugins(rejeu::RejeuPlugin)
        .add_plugins(gps::GpsPlugin)
        .add_plugins(marque::MarquePlugin)
        .add_plugins(meteo::MeteoPlugin)
        .add_plugins(situation::SituationPlugin)
        .add_plugins(alarmes::AlarmesPlugin)
        .add_plugins(voix_radio::VoixRadioPlugin)
        .add_plugins(voix::VoixPlugin)
        .add_plugins(circulation_aerienne::CirculationAeriennePlugin)
        .add_plugins(collision::CollisionPlugin)
        .add_plugins(panneaux::PanneauxPlugin)
        .add_plugins(radio::RadioPlugin)
        .add_plugins(salle_cours::SalleCoursPlugin)
        .add_plugins(render::RenderPlugin)
        .add_audio_source::<EngineAudio>()
        .add_audio_source::<audio::BruitAudio>()
        .add_systems(
            Startup,
            (setup_world, props::charger_props, setup_aircraft, setup_camera, setup_engine_audio, audio::setup_trafic_audio, audio::setup_bruits, setup_instruments, setup_cockpit, dev_start_aircraft),
        )
        // Le HUD n'existe que pendant le vol (détruit en sortant de l'état).
        .add_systems(OnEnter(AppState::Flight), (setup_hud, instruments::spawn_panel_overlay, carte::spawn_panneau_poi))
        // Physique : pas fixe, UNIQUEMENT en vol (pause et menus = simulation figée).
        // Après chaque pas : toucher des roues, puis publication du bus de variables.
        .add_systems(
            FixedUpdate,
            // Après un accident (`collision.rs`), l'avion reste figé là où il s'est arrêté.
            (step_flight.run_if(|c: Res<collision::Crash>| !c.actif), collision::detecter_crash, detect_landing, publish_simvars)
                .chain()
                .run_if(in_state(AppState::Flight)),
        )
        // Chaque image : entrées → commandes, puis affichage (pose interpolée).
        .add_systems(
            Update,
            (
                // À pied ou au volant (trajet), le clavier ne commande pas l'avion.
                (read_input, dev_hold_controls, apply_commands).chain().run_if(|t: Res<trajet::Trajet>| !t.actif()),
                (
                    update_aircraft,
                    update_head_look,
                    cockpit::zoom_satellite,
                    cockpit::adapter_cabine,
                    update_cockpit,
                    cockpit::vitres_sans_ombre,
                    materiaux::habiller_cockpit,
                    update_camera,
                    update_daynight,
                    update_instruments,
                    update_attitude,
                    update_nav_lights,
                    update_papi,
                    plan_vol::suivre_route,
                    update_hud,
                    hud::placer_hud,
                )
                    .chain(),
            )
                .chain()
                .run_if(in_state(AppState::Flight)),
        )
        // Modèle 3D de l'avion choisi + animation des gouvernes et de l'hélice.
        .add_systems(Update, (sync_aircraft_model, bind_animated_parts, animate_aircraft).chain())
        .add_systems(Update, (aircraft_view::masquer_pieces_dev, aircraft_view::marquer_pieces_cockpit, aircraft_view::masquer_en_cockpit).chain())
        // Toujours actifs : coupent le son et les instruments hors du vol.
        .add_systems(Update, (update_engine_audio, audio::update_trafic_audio, audio::update_bruits, update_panel_power))
        // Carte : progression, monuments, chunks OSM (LOD) et POI interactifs.
        .add_systems(Update, (carte::maj_progression, carte::visibilite_monuments).chain())
        .add_systems(Update, carte::ombres_chunks)
        .add_systems(Update, masquer_ui_vol_dev.run_if(in_state(pages::AppState::Flight)))
        // Monde régional (relief, aérodrome, ville…) : planning rejoué à chaque bascule de région.
        .init_schedule(monde::ConstruireMonde)
        .add_systems(
            monde::ConstruireMonde,
            (
                world::setup_relief,
                setup_aerodrome,
                setup_decor,
                region::setup_region,
                carte::placer_monuments,
                maisons::charger_maisons,
                trafic::setup_trafic,
                pietons::setup_pietons,
                eclairage::setup_eclairage.run_if(|g: Res<monde::Generation>| g.0 == 0),
                balisage::setup_balisage,
                ronds_points::setup_ronds_points.run_if(|g: Res<monde::Generation>| g.0 == 0),
                passants::setup_passants,
            ),
        )
        .init_resource::<monde::BasculeDemandee>()
        .init_resource::<monde::Generation>()
        .init_resource::<monde::Prebati>()
        .init_resource::<monde::EtapesBascule>()
        .init_resource::<monde::ARetirer>()
        .init_resource::<monde::ALiberer>()
        .add_systems(Update, (monde::etapes_differees, monde::vider_retraits, monde::liberer_assets, carte_nav::finir_cartes))
        .add_systems(PostStartup, monde::construire_au_demarrage.before(render::setup_render))
        .add_systems(Update, monde::basculer.run_if(|b: Res<monde::BasculeDemandee>| b.0.is_some()))
        .add_systems(Update, (world::construire_relief_progressif, region::construire_ville_progressive))
        .add_systems(Update, (passants::maj_passants.after(update_camera).run_if(generique::scene_3d), passants::habiller_passants))
        .add_systems(Update, (eclairage::maj_eclairage, eclairage::poser_mats, trafic::habiller_vehicules, rues::texturer_rues, maisons::maj_maisons, maisons::masquer_boites, murs::maj_murs))
        .add_systems(Update, (balisage::maj_balisage, balisage::maj_bidir).after(update_camera))
        .add_systems(Update, (carte::streamer_chunks, carte::maj_poi).run_if(generique::scene_3d).run_if(|| !std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "chunks")))
        // Imagerie HD (dev) : sol drapé et toits, par chunk proche.
        .add_systems(Update, (hd::maj_hd, hd::classer_toits, hd::toits_hd, facades::appliquer_facades, facades::eclairer_facades).chain().run_if(in_state(AppState::Flight)).run_if(|| !std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "hd")))
        // Circulation sur les vraies routes (OSM), autour de la caméra.
        .add_systems(Update, trafic::maj_trafic.after(update_camera).run_if(generique::scene_3d).run_if(|| !std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "trafic")))
        .add_systems(Update, pietons::maj_pietons.after(update_camera).run_if(generique::scene_3d).run_if(|| !std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "pietons")))
        // Arbres réels (détectés sur l'imagerie, dev) autour de la caméra.
        .add_systems(Update, decor::portee_arbres)
        .add_systems(Update, aerodrome::mouiller_pistes)
        .init_resource::<aerodrome::Piste>()
        .add_systems(Update, aerodrome::choisir_piste.before(radio::RadioMaj))
        .add_systems(Update, arbres::maj_arbres.run_if(generique::scene_3d).run_if(|| !std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "arbres")))
        .run();
}

/// Dev : `ACADEMIE_SANS_UI=1` en vol cache tous les panneaux à l'écran (HUD, radio,
/// messages) pour des captures « propres » de la scène ; les écrans rendus dans le
/// cockpit (GPS, instruments, qui ont une `TargetCamera`) restent affichés.
fn masquer_ui_vol_dev(mut q: Query<&mut Visibility, (With<Node>, Without<Parent>, Without<TargetCamera>)>, actif: Local<Option<bool>>) {
    let mut actif = actif;
    if !*actif.get_or_insert_with(|| std::env::var("ACADEMIE_SANS_UI").is_ok()) {
        return;
    }
    for mut v in &mut q {
        v.set_if_neq(Visibility::Hidden);
    }
}
