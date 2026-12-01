//! Visite prévol (« walk-around ») : avant chaque vol, le pilote fait le tour
//! de l'avion dans l'ordre du manuel du C172 (cabine, empennage, aile droite,
//! nez, aile gauche), puis monte à bord.
//!
//! - La caméra se place devant chaque zone ; un repère clignote sur l'avion :
//!   un clic dessus (ou le bouton « Inspecter ») vérifie la zone.
//! - Des **anomalies** sont tirées au hasard (cache Pitot oublié, eau dans un
//!   réservoir, huile basse, carburant bas). Chacune se corrige par une action
//!   (retirer, purger, compléter, faire le plein).
//! - Ignorée, une anomalie a ses conséquences en vol : badin à zéro, moteur qui
//!   tousse puis s'arrête tant que le réservoir pollué alimente le moteur,
//!   huile trop chaude et pression basse.
//!
//! Outils de dev : `ACADEMIE_PREVOL=1` lance la visite au démarrage,
//! `ACADEMIE_PREVOL_ETAPE=n` choisit l'étape, `ACADEMIE_PREVOL_ANOMALIES=pitot,eau_g,eau_d,huile,carburant`
//! impose les anomalies.

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::aircraft_view::AircraftRoot;
use crate::flight::{FlightInput, Sim};
use crate::instruments::Avionique;
use crate::pages::{AppState, UiFonts};

pub(crate) struct PrevolPlugin;

impl Plugin for PrevolPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Prevol::depuis_env())
            .add_systems(Startup, carburant_initial)
            .add_systems(OnEnter(AppState::Flight), spawn_ui)
            .add_systems(
                Update,
                (assurer_objets, maj_objets, boutons, maj_ui, consequences)
                    .chain()
                    .run_if(in_state(AppState::Flight)),
            )
            .add_systems(Update, animer_gouvernes.after(crate::input::read_input).before(crate::aircraft_view::animate_aircraft));
    }
}

// ---------------------------------------------------------------------------
// Étapes et anomalies.
// ---------------------------------------------------------------------------
/// Gouverne à faire bouger pendant l'inspection d'une étape.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Gouverne {
    Aucune,
    Ailerons,
    Empennage,
}

/// Une zone de la visite : point inspecté et position de la caméra (repère
/// avion : x droite, y haut, nez vers −z), points à vérifier.
pub(crate) struct Etape {
    pub(crate) titre: &'static str,
    point: Vec3,
    camera: Vec3,
    pub(crate) points: &'static [&'static str],
    gouverne: Gouverne,
}

pub(crate) const ETAPES: [Etape; 9] = [
    Etape {
        titre: "Cabine",
        point: Vec3::new(-0.62, 0.15, -0.10),
        camera: Vec3::new(-2.8, 0.35, -0.9),
        points: &[
            "Documents de bord à bord, verrou de commandes retiré",
            "Magnétos sur OFF, clé retirée",
            "Master ON : jauges carburant, volets sortis — puis master OFF",
            "Robinet carburant sur BOTH",
        ],
        gouverne: Gouverne::Aucune,
    },
    Etape {
        titre: "Empennage",
        point: Vec3::new(0.0, 0.30, 5.0),
        camera: Vec3::new(-3.2, 0.7, 2.8),
        points: &["Amarrage de queue retiré", "Gouvernes de profondeur et de direction libres, charnières", "Feu arrière, antennes"],
        gouverne: Gouverne::Empennage,
    },
    Etape {
        titre: "Aile droite — bord de fuite",
        point: Vec3::new(4.0, 0.60, 0.90),
        camera: Vec3::new(1.6, 0.6, 3.6),
        points: &["Volet : fixation et jeu", "Aileron libre, charnières et goupilles"],
        gouverne: Gouverne::Ailerons,
    },
    Etape {
        titre: "Aile droite — réservoir et roue",
        point: Vec3::new(2.6, 0.70, 0.0),
        camera: Vec3::new(1.4, 1.5, 2.0),
        points: &["Quantité de carburant vue dans le réservoir", "Bouchon fermé", "Purge du réservoir : ni eau ni sédiments", "Pneu droit gonflé, carénage"],
        gouverne: Gouverne::Aucune,
    },
    Etape {
        titre: "Nez",
        point: Vec3::new(0.0, -0.25, -2.3),
        camera: Vec3::new(1.9, 0.5, -2.7),
        points: &[
            "Niveau d'huile (5 à 8 qt)",
            "Purge du filtre carburant",
            "Hélice et cône : ni entaille ni jeu",
            "Entrées d'air dégagées",
            "Train avant : amortisseur, pneu",
            "Pare-brise propre",
        ],
        gouverne: Gouverne::Aucune,
    },
    Etape {
        titre: "Aile gauche — réservoir et roue",
        point: Vec3::new(-2.6, 0.70, 0.0),
        camera: Vec3::new(-1.4, 1.5, 2.0),
        points: &["Quantité de carburant vue dans le réservoir", "Bouchon fermé", "Purge du réservoir : ni eau ni sédiments", "Pneu gauche gonflé, carénage"],
        gouverne: Gouverne::Aucune,
    },
    Etape {
        titre: "Aile gauche — bord d'attaque",
        point: Vec3::new(-2.2, 0.46, -0.30),
        camera: Vec3::new(-0.9, -0.15, -2.3),
        points: &["Tube Pitot dégagé", "Avertisseur de décrochage", "Mise à l'air libre du réservoir", "Bord d'attaque, feux de bout d'aile"],
        gouverne: Gouverne::Aucune,
    },
    Etape {
        titre: "Aile gauche — bord de fuite",
        point: Vec3::new(-4.0, 0.60, 0.90),
        camera: Vec3::new(-1.6, 0.6, 3.6),
        points: &["Volet : fixation et jeu", "Aileron libre, charnières et goupilles"],
        gouverne: Gouverne::Ailerons,
    },
    Etape {
        titre: "Briefing",
        point: Vec3::new(0.0, 0.3, 0.3),
        camera: Vec3::new(-6.0, 2.6, -6.5),
        points: &["Météo, piste en service, vent", "Plan de vol, carburant nécessaire", "Procédure en cas de panne au décollage"],
        gouverne: Gouverne::Aucune,
    },
];

/// Index des étapes qui portent une anomalie.
const ETAPE_RESERVOIR_D: usize = 3;
const ETAPE_NEZ: usize = 4;
const ETAPE_RESERVOIR_G: usize = 5;
const ETAPE_PITOT: usize = 6;
const ETAPE_BRIEFING: usize = 8;

/// Litres par réservoir quand le carburant est bas.
const CARBURANT_BAS_L: f32 = 22.0;
/// Purges à faire avant que le prélèvement soit propre.
const PURGES_EAU: u8 = 2;
/// Secondes de moteur alimenté par un réservoir pollué avant les ratés, puis
/// avant l'arrêt.
const EAU_RATES_S: f32 = 45.0;
const EAU_ARRET_S: f32 = 110.0;

/// État de la visite (et des anomalies, qui restent actives en vol).
#[derive(Resource)]
pub(crate) struct Prevol {
    pub(crate) actif: bool,
    pub(crate) etape: usize,
    pub(crate) inspectee: [bool; 9],
    /// Cache rouge encore sur le tube Pitot.
    pub(crate) cache_pitot: bool,
    /// Purges restant à faire par réservoir (gauche, droite) : eau dans le carburant.
    pub(crate) eau: [u8; 2],
    pub(crate) huile_basse: bool,
    pub(crate) carburant_bas: bool,
    /// Anomalies présentes au début de la visite (pour le briefing).
    anomalies_initiales: Vec<&'static str>,
    /// Animation des gouvernes en cours (s restantes).
    anim: f32,
    /// Temps de fonctionnement sur un réservoir pollué (conséquences en vol).
    temps_eau: f32,
    /// Vrai si l'eau a dégradé la puissance (pour la rendre une fois purgé).
    eau_actif: bool,
}

impl Default for Prevol {
    fn default() -> Self {
        Self {
            actif: false,
            etape: 0,
            inspectee: [false; 9],
            cache_pitot: false,
            eau: [0, 0],
            huile_basse: false,
            carburant_bas: false,
            anomalies_initiales: Vec::new(),
            anim: 0.0,
            temps_eau: 0.0,
            eau_actif: false,
        }
    }
}

impl Prevol {
    /// Visite lancée au démarrage (dev) si `ACADEMIE_PREVOL` est défini.
    fn depuis_env() -> Self {
        let mut p = Self::default();
        if std::env::var("ACADEMIE_PREVOL").is_ok() {
            let liste = std::env::var("ACADEMIE_PREVOL_ANOMALIES").ok();
            let graine = graine_temps();
            p.nouvelle_visite(graine);
            if let Some(l) = liste {
                p.imposer(&l);
            }
            p.etape = std::env::var("ACADEMIE_PREVOL_ETAPE").ok().and_then(|v| v.parse().ok()).unwrap_or(0).min(ETAPES.len() - 1);
        }
        p
    }

    /// Nouvelle visite : anomalies tirées au hasard (0 à 2) selon la graine.
    pub(crate) fn nouvelle_visite(&mut self, graine: u64) {
        *self = Self { actif: true, ..Self::default() };
        let mut g = graine | 1;
        let mut tirage = || {
            // xorshift64
            g ^= g << 13;
            g ^= g >> 7;
            g ^= g << 17;
            (g % 1000) as f32 / 1000.0
        };
        let n = match tirage() {
            x if x < 0.2 => 0,
            x if x < 0.75 => 1,
            _ => 2,
        };
        let mut pool = vec!["pitot", "eau_g", "eau_d", "huile", "carburant"];
        let mut choisies = Vec::new();
        for _ in 0..n {
            let i = ((tirage() * pool.len() as f32) as usize).min(pool.len() - 1);
            choisies.push(pool.remove(i));
        }
        self.imposer(&choisies.join(","));
    }

    /// Remplace les anomalies par la liste donnée (noms séparés par des virgules).
    fn imposer(&mut self, liste: &str) {
        self.cache_pitot = false;
        self.eau = [0, 0];
        self.huile_basse = false;
        self.carburant_bas = false;
        self.anomalies_initiales.clear();
        for a in liste.split(',').map(str::trim) {
            match a {
                "pitot" => self.cache_pitot = true,
                "eau_g" => self.eau[0] = PURGES_EAU,
                "eau_d" => self.eau[1] = PURGES_EAU,
                "huile" => self.huile_basse = true,
                "carburant" => self.carburant_bas = true,
                _ => continue,
            }
            self.anomalies_initiales.push(nom_anomalie(a));
        }
    }

    pub(crate) fn etape(&self) -> &'static Etape {
        &ETAPES[self.etape]
    }

    /// Anomalies encore présentes (pour le briefing et le débriefing).
    pub(crate) fn restantes(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.cache_pitot {
            v.push(nom_anomalie("pitot"));
        }
        if self.eau[0] > 0 {
            v.push(nom_anomalie("eau_g"));
        }
        if self.eau[1] > 0 {
            v.push(nom_anomalie("eau_d"));
        }
        if self.huile_basse {
            v.push(nom_anomalie("huile"));
        }
        if self.carburant_bas {
            v.push(nom_anomalie("carburant"));
        }
        v
    }

    /// Constatations de l'étape courante une fois inspectée : (texte, action
    /// corrective éventuelle).
    pub(crate) fn constat(&self, sim: &fdm::Simulation) -> Vec<(String, Option<Action>)> {
        let mut v = Vec::new();
        let tanks = sim.fuel_tanks;
        let reservoir = |cote: usize, v: &mut Vec<(String, Option<Action>)>| {
            let l = tanks[cote];
            if self.carburant_bas {
                v.push((format!("⚠ Carburant bas : environ {l:.0} L dans ce réservoir"), Some(Action::FairePlein)));
            } else {
                v.push((format!("✓ Carburant : environ {l:.0} L"), None));
            }
            if self.eau[cote] > 0 {
                v.push(("⚠ Eau au fond du prélèvement (bulles claires sous l'essence bleue)".into(), Some(Action::Purger(cote))));
            } else {
                v.push(("✓ Prélèvement propre, essence bleue (100LL)".into(), None));
            }
        };
        match self.etape {
            ETAPE_RESERVOIR_D => reservoir(1, &mut v),
            ETAPE_RESERVOIR_G => reservoir(0, &mut v),
            ETAPE_NEZ => {
                if self.huile_basse {
                    v.push(("⚠ Huile : 4 qt à la jauge (minimum 5)".into(), Some(Action::CompleterHuile)));
                } else {
                    v.push(("✓ Huile : 7 qt".into(), None));
                }
            }
            ETAPE_PITOT => {
                if self.cache_pitot {
                    v.push(("⚠ Le cache rouge est encore sur le tube Pitot".into(), Some(Action::RetirerCache)));
                } else {
                    v.push(("✓ Tube Pitot dégagé".into(), None));
                }
            }
            ETAPE_BRIEFING => {
                let a_bord = sim.fuel_l();
                if a_bord < crate::carburant::MINIMUM_VOL_L {
                    v.push((
                        format!("⚠ Carburant insuffisant : {a_bord:.0} L à bord (minimum {:.0} L) — pas de départ", crate::carburant::MINIMUM_VOL_L),
                        Some(Action::FairePlein),
                    ));
                } else {
                    v.push((format!("✓ Carburant : {a_bord:.0} L à bord"), None));
                }
                let r: Vec<_> = self.restantes().into_iter().filter(|a| *a != nom_anomalie("carburant")).collect();
                if r.is_empty() && a_bord >= crate::carburant::MINIMUM_VOL_L {
                    v.push(("✓ Avion prêt pour le vol".into(), None));
                } else {
                    for a in r {
                        v.push((format!("⚠ Non corrigé : {a}"), None));
                    }
                }
            }
            _ => {}
        }
        if v.is_empty() {
            v.push(("✓ Rien à signaler".into(), None));
        }
        v
    }

    /// Applique une action corrective.
    pub(crate) fn agir(&mut self, a: Action, sim: &mut fdm::Simulation) {
        match a {
            Action::RetirerCache => self.cache_pitot = false,
            Action::Purger(c) => self.eau[c] = self.eau[c].saturating_sub(1),
            Action::CompleterHuile => self.huile_basse = false,
            // Le plein lui-même (payant) est fait par `carburant::faire_le_plein`.
            Action::FairePlein => self.carburant_bas = sim.fuel_l() < crate::carburant::MINIMUM_VOL_L,
        }
    }

    /// Inspecte l'étape courante (et lance l'animation des gouvernes).
    pub(crate) fn inspecter(&mut self) {
        debug!("prévol : étape {} inspectée", self.etape);
        self.inspectee[self.etape] = true;
        if self.etape().gouverne != Gouverne::Aucune {
            self.anim = 3.0;
        }
    }
}

/// Visite lancée au démarrage (dev) : carburant bas appliqué aux réservoirs.
fn carburant_initial(p: Res<Prevol>, mut sim: ResMut<Sim>) {
    if p.actif && p.carburant_bas {
        sim.0.set_tanks(CARBURANT_BAS_L, CARBURANT_BAS_L);
    }
}

fn nom_anomalie(a: &str) -> &'static str {
    match a {
        "pitot" => "cache du tube Pitot",
        "eau_g" => "eau dans le réservoir gauche",
        "eau_d" => "eau dans le réservoir droit",
        "huile" => "niveau d'huile bas",
        _ => "carburant bas",
    }
}

fn graine_temps() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(12345)
}

/// Prépare l'avion pour la visite : moteur arrêté, tout coupé, frein serré,
/// vue extérieure ; applique le carburant bas éventuel.
pub(crate) fn preparer_visite(p: &mut Prevol, sim: &mut fdm::Simulation, input: &mut FlightInput, av: &mut Avionique) {
    p.nouvelle_visite(graine_temps());
    sim.cold_and_dark();
    // Avion garé : verrou de commandes posé, portes ouvertes, ceintures défaites.
    crate::commandes::demander_cabine_garee();
    if p.carburant_bas {
        sim.set_tanks(CARBURANT_BAS_L, CARBURANT_BAS_L);
    }
    input.feux = crate::flight::Feux::eteints();
    input.phares = false;
    input.parking = true;
    input.throttle = 0.0;
    input.cockpit_view = false;
    input.satellite_view = false;
    av.init = false;
}

/// Monte à bord : fin de la visite. `moteur` : moteur déjà en marche (départ
/// rapide) ; sinon avion froid, mise en route par le pilote.
pub(crate) fn monter_a_bord(p: &mut Prevol, sim: &mut fdm::Simulation, input: &mut FlightInput, av: &mut Avionique, moteur: bool) {
    p.actif = false;
    input.cockpit_view = true;
    if moteur {
        crate::commandes::demander_cabine_prete();
    } else {
        crate::commandes::demander_mise_en_route();
    }
    if moteur {
        sim.magnetos = fdm::Magnetos::Both;
        sim.set_mixture(1.0);
        sim.master_on = true;
        sim.master_alt = true;
        sim.avionics_on = true;
        sim.fuel_shutoff = false;
        sim.engine_running = true;
        input.feux = crate::flight::Feux::default();
        av.init = false;
    }
}

/// Action corrective proposée par un bouton.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Action {
    RetirerCache,
    Purger(usize),
    CompleterHuile,
    FairePlein,
}

// ---------------------------------------------------------------------------
// Objets 3D : repère cliquable et cache Pitot.
// ---------------------------------------------------------------------------
#[derive(Component)]
struct Repere;

#[derive(Component)]
struct CachePitot;

fn assurer_objets(
    mut commands: Commands,
    racine: Query<Entity, With<AircraftRoot>>,
    existe: Query<(), With<Repere>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    if !existe.is_empty() {
        return;
    }
    let Ok(root) = racine.get_single() else { return };
    let jaune = mats.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.85, 0.1, 0.55),
        emissive: LinearRgba::rgb(4.0, 3.0, 0.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let rouge = mats.add(StandardMaterial { base_color: Color::srgb(0.85, 0.05, 0.04), perceptual_roughness: 0.6, ..default() });
    let repere = commands
        .spawn((Mesh3d(meshes.add(Sphere::new(0.13).mesh().uv(16, 10))), MeshMaterial3d(jaune), Transform::default(), Visibility::Hidden, NotShadowCaster, Repere, bevy::picking::mesh_picking::RayCastPickable))
        .observe(clic_repere)
        .id();
    // Cache Pitot : manchon rouge sur le tube et flamme « REMOVE BEFORE FLIGHT ».
    let cache = commands
        .spawn((Transform::from_xyz(-2.2, 0.46, -0.30), Visibility::Hidden, CachePitot))
        .with_children(|c| {
            c.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.022, 0.12))),
                MeshMaterial3d(rouge.clone()),
                Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            ));
            c.spawn((Mesh3d(meshes.add(Cuboid::new(0.006, 0.32, 0.05))), MeshMaterial3d(rouge), Transform::from_xyz(0.0, -0.17, 0.02)));
        })
        .id();
    commands.entity(root).add_children(&[repere, cache]);
}

fn maj_objets(
    p: Res<Prevol>,
    time: Res<Time>,
    input: Res<FlightInput>,
    mut repere: Query<(&mut Transform, &mut Visibility), (With<Repere>, Without<CachePitot>)>,
    mut cache: Query<&mut Visibility, (With<CachePitot>, Without<Repere>)>,
) {
    for (mut t, mut v) in &mut repere {
        let montrer = p.actif && !p.inspectee[p.etape] && p.etape != ETAPE_BRIEFING && !input.cockpit_view;
        v.set_if_neq(if montrer { Visibility::Inherited } else { Visibility::Hidden });
        t.translation = p.etape().point;
        let s = 1.0 + 0.25 * (time.elapsed_secs() * 5.0).sin();
        t.scale = Vec3::splat(s);
    }
    for mut v in &mut cache {
        v.set_if_neq(if p.cache_pitot { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn clic_repere(trigger: Trigger<Pointer<Click>>, mut p: ResMut<Prevol>) {
    if trigger.event().button == PointerButton::Primary && p.actif {
        p.inspecter();
    }
}

/// Fait bouger les gouvernes pendant leur inspection (manche actionné par le pilote).
fn animer_gouvernes(time: Res<Time>, mut p: ResMut<Prevol>, mut input: ResMut<FlightInput>) {
    if !p.actif || p.anim <= 0.0 {
        return;
    }
    p.anim = (p.anim - time.delta_secs()).max(0.0);
    let s = (p.anim * 3.0).sin() * (p.anim / 3.0).min(1.0).sqrt();
    match p.etape().gouverne {
        Gouverne::Ailerons => input.aileron = s,
        Gouverne::Empennage => {
            input.elevator = s;
            input.rudder = (p.anim * 2.2).cos() * (p.anim / 3.0).min(1.0).sqrt();
        }
        Gouverne::Aucune => {}
    }
}

/// Caméra de la visite : (position, cible) dans le repère monde.
pub(crate) fn vue_camera(p: &Prevol, pos: Vec3, rot: Quat) -> (Vec3, Vec3) {
    let e = p.etape();
    (pos + rot * (e.point + e.camera), pos + rot * e.point)
}

// ---------------------------------------------------------------------------
// Interface.
// ---------------------------------------------------------------------------
#[derive(Component)]
struct PrevolUi;

#[derive(Component)]
struct PrevolContenu;

#[derive(Component, Clone, Copy)]
enum Bouton {
    Inspecter,
    Agir(Action),
    Precedente,
    Suivante,
    Passer,
    BordFroid,
    BordMoteur,
}

fn spawn_ui(mut commands: Commands, p: Res<Prevol>) {
    if !p.actif {
        return;
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(18.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-330.0)),
                width: Val::Px(660.0),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.82)),
            BorderRadius::all(Val::Px(10.0)),
            StateScoped(AppState::Flight),
            PrevolUi,
        ))
        .with_children(|c| {
            c.spawn((Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }, PrevolContenu));
        });
}

#[allow(clippy::too_many_arguments)]
fn maj_ui(
    mut commands: Commands,
    p: Res<Prevol>,
    sim: Res<Sim>,
    fonts: Res<UiFonts>,
    contenu: Query<Entity, With<PrevolContenu>>,
    mut racine: Query<&mut Visibility, With<PrevolUi>>,
    mut construit: Local<bool>,
) {
    for mut v in &mut racine {
        v.set_if_neq(if p.actif { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Ok(boite) = contenu.get_single() else {
        *construit = false;
        return;
    };
    if !p.actif || (*construit && !p.is_changed()) {
        return;
    }
    *construit = true;
    commands.entity(boite).despawn_descendants();
    let e = p.etape();
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    let blanc = TextColor(Color::srgb(0.93, 0.95, 0.98));
    let gris = TextColor(Color::srgb(0.68, 0.72, 0.78));
    let inspectee = p.inspectee[p.etape] || p.etape == ETAPE_BRIEFING;
    let constats = if inspectee { p.constat(&sim.0) } else { Vec::new() };
    commands.entity(boite).with_children(|c| {
        c.spawn((Text::new(format!("VISITE PRÉVOL  ·  {}/{}  ·  {}", p.etape + 1, ETAPES.len(), e.titre)), police(18.0), TextColor(Color::srgb(1.0, 0.86, 0.35))));
        for l in e.points {
            let coche = if inspectee { "✓" } else { "•" };
            c.spawn((Text::new(format!("{coche} {l}")), police(14.0), if inspectee { blanc } else { gris }));
        }
        if !inspectee {
            c.spawn((Text::new("Cliquez sur le repère jaune de l'avion, ou sur « Inspecter »."), police(13.0), gris));
        }
        let mut actions = Vec::new();
        for (texte, a) in &constats {
            let couleur = if texte.starts_with('⚠') { TextColor(Color::srgb(1.0, 0.62, 0.3)) } else { TextColor(Color::srgb(0.55, 0.9, 0.6)) };
            c.spawn((Text::new(texte.clone()), police(14.0), couleur));
            if let Some(a) = a {
                actions.push(*a);
            }
        }
        c.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(6.0)), flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(6.0), ..default() })
            .with_children(|r| {
                if p.etape > 0 {
                    bouton(r, &fonts, "◀ Précédente", Bouton::Precedente, false);
                }
                if !inspectee {
                    bouton(r, &fonts, "Inspecter", Bouton::Inspecter, true);
                }
                for a in actions {
                    let t = match a {
                        Action::RetirerCache => "Retirer le cache",
                        Action::Purger(_) => "Purger",
                        Action::CompleterHuile => "Compléter l'huile",
                        Action::FairePlein => "Faire le plein",
                    };
                    bouton(r, &fonts, t, Bouton::Agir(a), true);
                }
                if p.etape == ETAPE_BRIEFING {
                    // Pas de départ sans le carburant minimum (cahier des charges §7.2).
                    if sim.0.fuel_l() >= crate::carburant::MINIMUM_VOL_L {
                        bouton(r, &fonts, "Monter à bord (mise en route)", Bouton::BordFroid, true);
                        bouton(r, &fonts, "Monter à bord, moteur en marche", Bouton::BordMoteur, false);
                    }
                } else {
                    bouton(r, &fonts, "Suivante ▶", Bouton::Suivante, inspectee);
                    bouton(r, &fonts, "Passer la visite", Bouton::Passer, false);
                }
            });
    });
}

fn bouton(r: &mut ChildBuilder, fonts: &UiFonts, texte: &str, b: Bouton, principal: bool) {
    let fond = if principal { Color::srgb(0.85, 0.62, 0.12) } else { Color::srgba(1.0, 1.0, 1.0, 0.12) };
    let encre = if principal { Color::srgb(0.08, 0.06, 0.02) } else { Color::srgb(0.92, 0.94, 0.97) };
    r.spawn((
        Button,
        Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), ..default() },
        BackgroundColor(fond),
        BorderRadius::all(Val::Px(6.0)),
        b,
    ))
    .with_children(|t| {
        t.spawn((Text::new(texte), TextFont { font: fonts.ui.clone(), font_size: 14.0, ..default() }, TextColor(encre)));
    });
}

#[allow(clippy::too_many_arguments)]
fn boutons(
    q: Query<(&Interaction, &Bouton), Changed<Interaction>>,
    mut p: ResMut<Prevol>,
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
    mut av: ResMut<Avionique>,
    mut career: ResMut<crate::career::Career>,
    mut annonce: ResMut<crate::carburant::Annonce>,
) {
    let assez = |sim: &fdm::Simulation| sim.fuel_l() >= crate::carburant::MINIMUM_VOL_L;
    for (i, b) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        debug!("prévol : bouton {:?}", std::mem::discriminant(b));
        match *b {
            Bouton::Inspecter => p.inspecter(),
            Bouton::Agir(Action::FairePlein) => {
                let achat = crate::carburant::faire_le_plein(&mut sim.0, &mut career);
                annonce.dire(crate::carburant::message(&achat, career.credits));
                p.agir(Action::FairePlein, &mut sim.0);
            }
            Bouton::Agir(a) => p.agir(a, &mut sim.0),
            Bouton::Precedente => p.etape = p.etape.saturating_sub(1),
            Bouton::Suivante => p.etape = (p.etape + 1).min(ETAPES.len() - 1),
            // Sans visite : on monte à bord, moteur en marche (anomalies non vues) ;
            // sans le carburant minimum, on va au briefing pour faire le plein.
            Bouton::Passer if !assez(&sim.0) => p.etape = ETAPE_BRIEFING,
            Bouton::Passer => monter_a_bord(&mut p, &mut sim.0, &mut input, &mut av, true),
            Bouton::BordFroid => monter_a_bord(&mut p, &mut sim.0, &mut input, &mut av, false),
            Bouton::BordMoteur => monter_a_bord(&mut p, &mut sim.0, &mut input, &mut av, true),
        }
    }
}

// ---------------------------------------------------------------------------
// Conséquences en vol des anomalies non corrigées.
// ---------------------------------------------------------------------------
fn consequences(time: Res<Time>, mut p: ResMut<Prevol>, mut sim: ResMut<Sim>, mut av: ResMut<Avionique>) {
    // Cache Pitot : le badin reste à zéro ; huile basse : chaude, pression faible.
    av.cache_pitot = p.cache_pitot;
    av.huile_basse = p.huile_basse;
    if p.actif {
        return;
    }
    // Eau : le moteur tousse puis s'arrête tant qu'il est alimenté par un
    // réservoir pollué (remède : sélecteur sur le réservoir propre).
    let sel = sim.0.fuel_selector;
    let alimente = |cote: usize| match sel {
        fdm::FuelSelector::Both => true,
        fdm::FuelSelector::Left => cote == 0,
        fdm::FuelSelector::Right => cote == 1,
        fdm::FuelSelector::Off => false,
    };
    let pollue = (0..2).any(|c| p.eau[c] > 0 && alimente(c));
    if pollue && sim.0.engine_running {
        let dt = time.delta_secs();
        p.temps_eau += dt;
        let puissance = puissance_eau(p.temps_eau, time.elapsed_secs());
        if let Some(pw) = puissance {
            sim.0.set_engine_power(pw);
            p.eau_actif = true;
        }
    } else if p.eau_actif && !pollue {
        // Plus d'eau dans l'alimentation : le moteur retrouve sa puissance.
        sim.0.set_engine_power(1.0);
        p.eau_actif = false;
        p.temps_eau = 0.0;
    }
}

/// Puissance disponible après `t` s d'alimentation en carburant pollué
/// (`None` : pas encore d'effet). Ratés irréguliers, puis arrêt.
pub(crate) fn puissance_eau(t: f32, horloge: f32) -> Option<f32> {
    if t < EAU_RATES_S {
        None
    } else if t < EAU_ARRET_S {
        let rate = ((horloge * 7.3).sin() * (horloge * 2.9).cos()).abs();
        Some(if rate > 0.75 { 0.15 } else { 0.85 })
    } else {
        Some(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c172() -> fdm::Simulation {
        fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground())
    }

    #[test]
    fn anomalies_tirees_au_hasard_et_bornees() {
        let mut vu = std::collections::HashSet::new();
        for graine in 1..400u64 {
            let mut p = Prevol::default();
            p.nouvelle_visite(graine * 7919);
            assert!(p.actif && p.etape == 0);
            let n = p.restantes().len();
            assert!(n <= 2, "graine {graine} : {n}");
            vu.insert(n);
        }
        assert!(vu.contains(&0) && vu.contains(&1) && vu.contains(&2), "{vu:?}");
    }

    #[test]
    fn chaque_anomalie_se_corrige() {
        let mut sim = c172();
        let mut p = Prevol::default();
        p.nouvelle_visite(1);
        p.imposer("pitot,eau_g,huile,carburant");
        sim.set_tanks(CARBURANT_BAS_L, CARBURANT_BAS_L);
        assert_eq!(p.restantes().len(), 4);
        p.agir(Action::RetirerCache, &mut sim);
        p.agir(Action::CompleterHuile, &mut sim);
        // Plein fait (par `carburant`) : l'anomalie disparaît.
        sim.refuel();
        p.agir(Action::FairePlein, &mut sim);
        // L'eau demande plusieurs purges.
        p.agir(Action::Purger(0), &mut sim);
        assert_eq!(p.restantes(), vec!["eau dans le réservoir gauche"]);
        p.agir(Action::Purger(0), &mut sim);
        assert!(p.restantes().is_empty());
    }

    #[test]
    fn constat_signale_l_anomalie_de_l_etape() {
        let sim = c172();
        let mut p = Prevol::default();
        p.nouvelle_visite(1);
        p.imposer("pitot");
        p.etape = ETAPE_PITOT;
        let c = p.constat(&sim);
        assert!(c.iter().any(|(t, a)| t.starts_with('⚠') && *a == Some(Action::RetirerCache)));
        p.etape = ETAPE_RESERVOIR_G;
        assert!(p.constat(&sim).iter().all(|(_, a)| a.is_none()));
        p.etape = ETAPE_BRIEFING;
        assert!(p.constat(&sim).iter().any(|(t, _)| t.contains("Pitot")));
        // Carburant sous le minimum : départ refusé, pas d'« avion prêt ».
        let mut bas = c172();
        bas.set_tanks(10.0, 10.0);
        p.imposer("");
        let c = p.constat(&bas);
        assert!(c.iter().any(|(t, a)| t.contains("insuffisant") && *a == Some(Action::FairePlein)));
        assert!(!c.iter().any(|(t, _)| t.contains("prêt")));
    }

    #[test]
    fn visite_puis_mise_en_route_ou_moteur_en_marche() {
        let mut sim = c172();
        let mut input = FlightInput::default();
        let mut av = Avionique::default();
        let mut p = Prevol::default();
        preparer_visite(&mut p, &mut sim, &mut input, &mut av);
        assert!(p.actif && !sim.engine_running && input.parking && !input.cockpit_view);
        monter_a_bord(&mut p, &mut sim, &mut input, &mut av, false);
        assert!(!p.actif && !sim.engine_running && input.cockpit_view);
        preparer_visite(&mut p, &mut sim, &mut input, &mut av);
        monter_a_bord(&mut p, &mut sim, &mut input, &mut av, true);
        assert!(sim.engine_running && sim.master_on && sim.avionics_on);
    }

    #[test]
    fn eau_rates_puis_arret() {
        assert_eq!(puissance_eau(10.0, 3.0), None);
        let pw: Vec<f32> = (0..200).map(|k| puissance_eau(60.0, k as f32 * 0.05).unwrap()).collect();
        assert!(pw.iter().any(|&x| x < 0.2) && pw.iter().any(|&x| x > 0.8), "ratés irréguliers");
        assert_eq!(puissance_eau(EAU_ARRET_S + 1.0, 0.0), Some(0.0));
    }
}
