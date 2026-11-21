//! Entrées (engine/input) : clavier et manette → commandes de vol.
//!
//! Toutes les affectations (touches, boutons, axes, zone morte, courbe) sont
//! lues dans `controls.toml`, dans le dossier de sauvegarde du jeu
//! (`%APPDATA%/academie-pilotage/controls.toml`). Le fichier est créé avec les
//! valeurs par défaut au premier lancement : le joueur peut le modifier sans
//! toucher au code. Une entrée inconnue ou absente reprend sa valeur par défaut.
//!
//! Les axes (tangage, roulis, lacet, gaz) sont écrits dans `FlightInput` ; les
//! actions ponctuelles (volets, train, plein, panne…) partent en événements
//! `SimCommand`, appliqués au modèle de vol par `flight::apply_commands`.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::flight::FlightInput;

// ---------------------------------------------------------------------------
// Actions et commandes.
// ---------------------------------------------------------------------------
/// Action ponctuelle du pilote, appliquée à la simulation par `flight.rs`.
#[derive(Event, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SimCommand {
    FlapsCycle,
    GearToggle,
    ParkingToggle,
    ViewCockpit,
    ViewExterior,
    ViewToggle,
    ViewSatellite,
    LandingLights,
    Refuel,
    FuelSelectorCycle,
    PoiInfo,
    EngineToggle,
    IcingToggle,
    Deice,
    MasterToggle,
    MasterBat,
    MasterAlt,
    Avionics,
    FuelPump,
    FuelShutoff,
    MagnetosNext,
    MagnetosPrev,
    Beacon,
    TaxiLight,
    NavLights,
    Strobes,
    PitotHeat,
    /// Recaler le conservateur de cap sur le compas.
    DgSync,
    /// Panne (ou réparation) de la pompe à vide : entraînement.
    VacuumFailure,
    /// Se pencher vers le tableau (zoom sur les instruments) / revenir.
    PanelZoom,
    /// Carte mobile (GPS) : rayon 6 / 12 / 25 km puis fermée.
    CarteVol,
    /// Carte d'approche : auto (près de l'aérodrome) → forcée → éteinte.
    CarteApproche,
    /// Profil vertical du terrain devant l'avion + alerte relief (TAWS).
    ProfilVertical,
    /// Rejeu de la trace du vol : ouvre / ferme la fenêtre de rejeu.
    Rejeu,
    /// Rejeu : lecture / pause.
    RejeuPause,
}

/// Actions affectables à une touche ou un bouton.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Cabrer,
    Piquer,
    RoulisGauche,
    RoulisDroite,
    LacetGauche,
    LacetDroite,
    GazPlus,
    GazMoins,
    TrimCabreur,
    TrimPiqueur,
    QnhPlus,
    QnhMoins,
    ObsPlus,
    ObsMoins,
    CapPlus,
    CapMoins,
    AdfPlus,
    AdfMoins,
    MixtureRiche,
    MixturePauvre,
    Command(SimCommand),
}

/// (nom dans le fichier, action, touche par défaut, bouton manette par défaut).
const ACTIONS: &[(&str, Action, &str, &str)] = &[
    ("cabrer", Action::Cabrer, "ArrowDown", ""),
    ("piquer", Action::Piquer, "ArrowUp", ""),
    ("roulis_gauche", Action::RoulisGauche, "ArrowLeft", ""),
    ("roulis_droite", Action::RoulisDroite, "ArrowRight", ""),
    ("palonnier_gauche", Action::LacetGauche, "KeyQ", ""),
    ("palonnier_droite", Action::LacetDroite, "KeyE", ""),
    ("gaz_plus", Action::GazPlus, "KeyZ", "RightTrigger2"),
    ("gaz_moins", Action::GazMoins, "KeyX", "LeftTrigger2"),
    ("trim_cabreur", Action::TrimCabreur, "BracketRight", "DPadDown"),
    ("trim_piqueur", Action::TrimPiqueur, "BracketLeft", "DPadUp"),
    ("qnh_plus", Action::QnhPlus, "Period", ""),
    ("qnh_moins", Action::QnhMoins, "Comma", ""),
    ("obs_plus", Action::ObsPlus, "Quote", ""),
    ("obs_moins", Action::ObsMoins, "Semicolon", ""),
    ("repere_cap_plus", Action::CapPlus, "Equal", ""),
    ("repere_cap_moins", Action::CapMoins, "Minus", ""),
    ("adf_rose_plus", Action::AdfPlus, "Digit0", ""),
    ("adf_rose_moins", Action::AdfMoins, "Digit9", ""),
    ("volets", Action::Command(SimCommand::FlapsCycle), "KeyF", "East"),
    ("train", Action::Command(SimCommand::GearToggle), "KeyG", "West"),
    ("frein_parking", Action::Command(SimCommand::ParkingToggle), "Space", "Select"),
    ("vue_cockpit", Action::Command(SimCommand::ViewCockpit), "KeyC", ""),
    ("vue_exterieure", Action::Command(SimCommand::ViewExterior), "KeyV", ""),
    ("changer_vue", Action::Command(SimCommand::ViewToggle), "", "South"),
    ("vue_satellite", Action::Command(SimCommand::ViewSatellite), "KeyB", ""),
    ("phares", Action::Command(SimCommand::LandingLights), "KeyL", ""),
    ("plein", Action::Command(SimCommand::Refuel), "KeyR", ""),
    ("selecteur_carburant", Action::Command(SimCommand::FuelSelectorCycle), "KeyT", ""),
    ("infos_lieu", Action::Command(SimCommand::PoiInfo), "KeyP", ""),
    ("panne_moteur", Action::Command(SimCommand::EngineToggle), "KeyK", ""),
    ("givrage", Action::Command(SimCommand::IcingToggle), "KeyI", ""),
    ("degivrage", Action::Command(SimCommand::Deice), "KeyH", ""),
    ("master", Action::Command(SimCommand::MasterToggle), "KeyM", "North"),
    ("magnetos_moins", Action::Command(SimCommand::MagnetosPrev), "Digit1", ""),
    ("magnetos_plus_demarreur", Action::Command(SimCommand::MagnetosNext), "Digit2", ""),
    ("mixture_pauvre", Action::MixturePauvre, "Digit3", ""),
    ("mixture_riche", Action::MixtureRiche, "Digit4", ""),
    ("master_bat", Action::Command(SimCommand::MasterBat), "Digit5", ""),
    ("master_alt", Action::Command(SimCommand::MasterAlt), "Digit6", ""),
    ("master_avionique", Action::Command(SimCommand::Avionics), "Digit7", ""),
    ("pompe_carburant", Action::Command(SimCommand::FuelPump), "Digit8", ""),
    ("coupe_carburant", Action::Command(SimCommand::FuelShutoff), "KeyU", ""),
    ("feu_anticollision", Action::Command(SimCommand::Beacon), "F5", ""),
    ("feux_navigation", Action::Command(SimCommand::NavLights), "F6", ""),
    ("feux_strobe", Action::Command(SimCommand::Strobes), "F7", ""),
    ("phare_roulage", Action::Command(SimCommand::TaxiLight), "F8", ""),
    ("rechauffage_pitot", Action::Command(SimCommand::PitotHeat), "F9", ""),
    ("recaler_conservateur", Action::Command(SimCommand::DgSync), "KeyJ", ""),
    ("panne_depression", Action::Command(SimCommand::VacuumFailure), "KeyN", ""),
    ("zoom_tableau", Action::Command(SimCommand::PanelZoom), "KeyO", ""),
    ("carte_mobile", Action::Command(SimCommand::CarteVol), "KeyY", ""),
    ("carte_approche", Action::Command(SimCommand::CarteApproche), "KeyA", ""),
    ("profil_vertical", Action::Command(SimCommand::ProfilVertical), "KeyS", ""),
    ("rejeu_trace", Action::Command(SimCommand::Rejeu), "KeyW", ""),
    ("rejeu_lecture", Action::Command(SimCommand::RejeuPause), "KeyD", ""),
];

// ---------------------------------------------------------------------------
// Fichier de configuration.
// ---------------------------------------------------------------------------
#[derive(Deserialize, Default)]
#[serde(default)]
struct ControlsFile {
    clavier: BTreeMap<String, String>,
    manette: BTreeMap<String, String>,
    axes: AxesFile,
}

#[derive(Deserialize)]
#[serde(default)]
struct AxesFile {
    tangage: String,
    inverser_tangage: bool,
    roulis: String,
    inverser_roulis: bool,
    lacet: String,
    inverser_lacet: bool,
    zone_morte: f32,
    courbe: f32,
}

impl Default for AxesFile {
    fn default() -> Self {
        Self {
            tangage: "LeftStickY".into(),
            inverser_tangage: true, // stick poussé vers l'avant = piquer
            roulis: "LeftStickX".into(),
            inverser_roulis: false,
            lacet: "RightStickX".into(),
            inverser_lacet: false,
            zone_morte: 0.12,
            courbe: 1.4,
        }
    }
}

/// Affectations résolues (touches et boutons Bevy).
#[derive(Resource)]
pub(crate) struct Bindings {
    keys: Vec<(Action, KeyCode)>,
    buttons: Vec<(Action, GamepadButton)>,
    pitch: Option<(GamepadAxis, bool)>,
    roll: Option<(GamepadAxis, bool)>,
    yaw: Option<(GamepadAxis, bool)>,
    deadzone: f32,
    curve: f32,
}

fn key_from_name(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let k = match name {
        "ArrowUp" => ArrowUp,
        "ArrowDown" => ArrowDown,
        "ArrowLeft" => ArrowLeft,
        "ArrowRight" => ArrowRight,
        "Space" => Space,
        "Enter" => Enter,
        "Tab" => Tab,
        "Backspace" => Backspace,
        "Comma" => Comma,
        "Period" => Period,
        "Semicolon" => Semicolon,
        "Quote" => Quote,
        "Slash" => Slash,
        "Backslash" => Backslash,
        "Minus" => Minus,
        "Equal" => Equal,
        "BracketLeft" => BracketLeft,
        "BracketRight" => BracketRight,
        "ShiftLeft" => ShiftLeft,
        "ShiftRight" => ShiftRight,
        "ControlLeft" => ControlLeft,
        "ControlRight" => ControlRight,
        "AltLeft" => AltLeft,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "Home" => Home,
        "End" => End,
        "Insert" => Insert,
        "Delete" => Delete,
        _ => {
            if let Some(c) = name.strip_prefix("Key").filter(|c| c.len() == 1) {
                let i = (c.as_bytes()[0] as char).to_ascii_uppercase() as u8;
                if i.is_ascii_uppercase() {
                    return Some(
                        [
                            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP,
                            KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
                        ][(i - b'A') as usize],
                    );
                }
            }
            let digits = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
            let numpad = [Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9];
            let fkeys = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
            if let Some(n) = name.strip_prefix("Digit").and_then(|d| d.parse::<usize>().ok()) {
                return digits.get(n).copied();
            }
            if let Some(n) = name.strip_prefix("Numpad").and_then(|d| d.parse::<usize>().ok()) {
                return numpad.get(n).copied();
            }
            if let Some(n) = name.strip_prefix('F').and_then(|d| d.parse::<usize>().ok()) {
                return fkeys.get(n.wrapping_sub(1)).copied();
            }
            return None;
        }
    };
    Some(k)
}

fn button_from_name(name: &str) -> Option<GamepadButton> {
    use GamepadButton::*;
    Some(match name {
        "South" => South,
        "East" => East,
        "North" => North,
        "West" => West,
        "LeftTrigger" => LeftTrigger,
        "LeftTrigger2" => LeftTrigger2,
        "RightTrigger" => RightTrigger,
        "RightTrigger2" => RightTrigger2,
        "Select" => Select,
        "Start" => Start,
        "LeftThumb" => LeftThumb,
        "RightThumb" => RightThumb,
        "DPadUp" => DPadUp,
        "DPadDown" => DPadDown,
        "DPadLeft" => DPadLeft,
        "DPadRight" => DPadRight,
        _ => return None,
    })
}

fn axis_from_name(name: &str) -> Option<GamepadAxis> {
    use GamepadAxis::*;
    Some(match name {
        "LeftStickX" => LeftStickX,
        "LeftStickY" => LeftStickY,
        "RightStickX" => RightStickX,
        "RightStickY" => RightStickY,
        "LeftZ" => LeftZ,
        "RightZ" => RightZ,
        _ => return None,
    })
}

/// Texte du fichier par défaut (écrit au premier lancement, commenté).
fn default_file_text() -> String {
    let mut s = String::from(
        "# Commandes de l'Académie de Pilotage — modifie ce fichier puis relance le jeu.\n\
         # Une ligne absente ou un nom inconnu reprend la valeur par défaut. \"\" = aucune touche.\n\
         #\n\
         # Touches : KeyA..KeyZ, Digit0..Digit9, Numpad0..Numpad9, F1..F12, ArrowUp, ArrowDown,\n\
         #   ArrowLeft, ArrowRight, Space, Enter, Tab, Comma, Period, Semicolon, Slash, Minus, Equal,\n\
         #   BracketLeft, BracketRight, ShiftLeft, ControlLeft, PageUp, PageDown, Home, End.\n\
         # Boutons de manette : South (A / croix), East (B / rond), West (X / carré), North (Y / triangle),\n\
         #   LeftTrigger, RightTrigger (gâchettes hautes), LeftTrigger2, RightTrigger2 (gâchettes),\n\
         #   Select, Start, LeftThumb, RightThumb, DPadUp, DPadDown, DPadLeft, DPadRight.\n\
         # Axes : LeftStickX, LeftStickY, RightStickX, RightStickY, LeftZ, RightZ.\n\
         # (Échap et Start ouvrent toujours la pause.)\n\n[clavier]\n",
    );
    for (name, _, key, _) in ACTIONS {
        s.push_str(&format!("{name} = \"{key}\"\n"));
    }
    s.push_str("\n[manette]\n");
    for (name, _, _, pad) in ACTIONS {
        s.push_str(&format!("{name} = \"{pad}\"\n"));
    }
    let a = AxesFile::default();
    s.push_str(&format!(
        "\n[axes]\ntangage = \"{}\"\ninverser_tangage = {}\nroulis = \"{}\"\ninverser_roulis = {}\n\
         lacet = \"{}\"\ninverser_lacet = {}\n# Zone morte des sticks (0..0,5) et courbe de réponse (1 = linéaire, 2 = très douce au centre).\n\
         zone_morte = {}\ncourbe = {}\n",
        a.tangage, a.inverser_tangage, a.roulis, a.inverser_roulis, a.lacet, a.inverser_lacet, a.zone_morte, a.courbe
    ));
    s
}

/// Construit les affectations à partir du texte du fichier (ou des défauts).
fn resolve(file: &ControlsFile) -> Bindings {
    let mut keys = Vec::new();
    let mut buttons = Vec::new();
    for (name, action, key_default, pad_default) in ACTIONS {
        let key_name = file.clavier.get(*name).map(String::as_str).unwrap_or(key_default);
        if !key_name.is_empty() {
            match key_from_name(key_name).or_else(|| key_from_name(key_default)) {
                Some(k) => keys.push((*action, k)),
                None => warn!("controls.toml : touche inconnue « {key_name} » pour {name}"),
            }
        }
        let pad_name = file.manette.get(*name).map(String::as_str).unwrap_or(pad_default);
        if !pad_name.is_empty() {
            match button_from_name(pad_name).or_else(|| button_from_name(pad_default)) {
                Some(b) => buttons.push((*action, b)),
                None => warn!("controls.toml : bouton inconnu « {pad_name} » pour {name}"),
            }
        }
    }
    let a = &file.axes;
    Bindings {
        keys,
        buttons,
        pitch: axis_from_name(&a.tangage).map(|x| (x, a.inverser_tangage)),
        roll: axis_from_name(&a.roulis).map(|x| (x, a.inverser_roulis)),
        yaw: axis_from_name(&a.lacet).map(|x| (x, a.inverser_lacet)),
        deadzone: a.zone_morte.clamp(0.0, 0.5),
        curve: a.courbe.clamp(1.0, 3.0),
    }
}

// ---------------------------------------------------------------------------
// Remappage depuis le jeu (page Paramètres) : lecture et écriture de
// `controls.toml` sans perdre les commentaires du joueur.
// ---------------------------------------------------------------------------
fn chemin_commandes() -> std::path::PathBuf {
    crate::career::data_dir().join("controls.toml")
}

fn texte_commandes() -> String {
    std::fs::read_to_string(chemin_commandes()).unwrap_or_else(|_| default_file_text())
}

/// Commandes affichées : (nom dans le fichier, libellé, touche, bouton) avec
/// les valeurs effectives (défaut si la ligne manque).
pub(crate) fn commandes_actuelles() -> Vec<(&'static str, String, String, String)> {
    let file: ControlsFile = toml::from_str(&texte_commandes()).unwrap_or_default();
    ACTIONS
        .iter()
        .map(|(name, _, key, pad)| {
            let k = file.clavier.get(*name).cloned().unwrap_or_else(|| key.to_string());
            let b = file.manette.get(*name).cloned().unwrap_or_else(|| pad.to_string());
            (*name, libelle(name), k, b)
        })
        .collect()
}

/// « palonnier_gauche » → « Palonnier gauche ».
pub(crate) fn libelle(name: &str) -> String {
    let s = name.replace('_', " ");
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Nom de fichier d'une touche (`KeyQ`, `F5`…) si le jeu sait la relire.
pub(crate) fn nom_touche(k: KeyCode) -> Option<String> {
    let n = format!("{k:?}");
    key_from_name(&n).map(|_| n)
}

/// Nom de fichier d'un bouton de manette si le jeu sait le relire.
pub(crate) fn nom_bouton(b: GamepadButton) -> Option<String> {
    let n = format!("{b:?}");
    button_from_name(&n).map(|_| n)
}

/// Remplace (ou ajoute) `nom = "valeur"` dans la section `[section]` du texte.
fn remplacer_ligne(texte: &str, section: &str, nom: &str, valeur: &str) -> String {
    let mut out = Vec::new();
    let mut dans = false;
    let mut fait = false;
    let entete = format!("[{section}]");
    for l in texte.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if dans && !fait {
                out.push(format!("{nom} = \"{valeur}\""));
                fait = true;
            }
            dans = t == entete;
        } else if dans && !fait && t.split('=').next().map(str::trim) == Some(nom) && !t.starts_with('#') {
            out.push(format!("{nom} = \"{valeur}\""));
            fait = true;
            continue;
        }
        out.push(l.to_string());
    }
    if !fait {
        if !dans {
            out.push(String::new());
            out.push(entete);
        }
        out.push(format!("{nom} = \"{valeur}\""));
    }
    out.join("\n") + "\n"
}

/// Affecte `valeur` à la commande `nom` (clavier ou manette). Si une autre
/// commande utilisait déjà cette touche, elle est libérée ; son nom est renvoyé.
pub(crate) fn affecter(manette: bool, nom: &str, valeur: &str) -> std::io::Result<Option<String>> {
    let section = if manette { "manette" } else { "clavier" };
    let mut texte = texte_commandes();
    let mut liberee = None;
    for (autre, _, k, b) in commandes_actuelles() {
        let v = if manette { b } else { k };
        if autre != nom && v == valeur {
            texte = remplacer_ligne(&texte, section, autre, "");
            liberee = Some(libelle(autre));
        }
    }
    texte = remplacer_ligne(&texte, section, nom, valeur);
    std::fs::create_dir_all(crate::career::data_dir())?;
    std::fs::write(chemin_commandes(), texte)?;
    Ok(liberee)
}

/// Remet toutes les commandes par défaut.
pub(crate) fn reinitialiser_commandes() -> std::io::Result<()> {
    std::fs::create_dir_all(crate::career::data_dir())?;
    std::fs::write(chemin_commandes(), default_file_text())
}

/// Charge `controls.toml` (et le crée avec les défauts s'il n'existe pas).
pub(crate) fn load_bindings() -> Bindings {
    let path = crate::career::data_dir().join("controls.toml");
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => {
            let t = default_file_text();
            let _ = std::fs::create_dir_all(crate::career::data_dir());
            if std::fs::write(&path, &t).is_ok() {
                info!("commandes par défaut écrites dans {}", path.display());
            }
            t
        }
    };
    let file: ControlsFile = toml::from_str(&text).unwrap_or_else(|e| {
        warn!("controls.toml illisible ({e}) : commandes par défaut");
        ControlsFile::default()
    });
    resolve(&file)
}

/// Fait passer les volets au cran suivant (0 → 0.5 → 1 → 0).
pub(crate) fn cycle_flaps(flaps: f32) -> f32 {
    match flaps {
        f if f < 0.25 => 0.5,
        f if f < 0.75 => 1.0,
        _ => 0.0,
    }
}

// ---------------------------------------------------------------------------
// Lecture des périphériques (chaque image).
// ---------------------------------------------------------------------------
pub(crate) fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    time: Res<Time>,
    bindings: Res<Bindings>,
    mut input: ResMut<FlightInput>,
    mut commands: EventWriter<SimCommand>,
) {
    let dt = time.delta_secs();
    let rate = 1.8 * dt;
    let approach = |v: f32, target: f32| -> f32 {
        if v < target {
            (v + rate).min(target)
        } else {
            (v - rate).max(target)
        }
    };

    let pad = gamepads.iter().next();
    // Action maintenue / déclenchée, au clavier ou à la manette.
    let held = |a: Action| {
        bindings.keys.iter().any(|(x, k)| *x == a && keys.pressed(*k))
            || pad.is_some_and(|g| bindings.buttons.iter().any(|(x, b)| *x == a && g.pressed(*b)))
    };
    let pressed: Vec<SimCommand> = ACTIONS
        .iter()
        .filter_map(|(_, a, _, _)| match a {
            Action::Command(c) => Some((*a, *c)),
            _ => None,
        })
        .filter(|(a, _)| {
            bindings.keys.iter().any(|(x, k)| x == a && keys.just_pressed(*k))
                || pad.is_some_and(|g| bindings.buttons.iter().any(|(x, b)| x == a && g.just_pressed(*b)))
        })
        .map(|(_, c)| c)
        .collect();

    let mut e_tgt = (held(Action::Cabrer) as i32 - held(Action::Piquer) as i32) as f32;
    let mut a_tgt = (held(Action::RoulisDroite) as i32 - held(Action::RoulisGauche) as i32) as f32;
    let mut r_tgt = (held(Action::LacetDroite) as i32 - held(Action::LacetGauche) as i32) as f32;

    // Manette : axes avec zone morte et courbe (plus douce au centre).
    if let Some(g) = pad {
        let shape = |v: f32| {
            let dz = bindings.deadzone;
            if v.abs() < dz {
                0.0
            } else {
                let x = (v.abs() - dz) / (1.0 - dz);
                v.signum() * x.powf(bindings.curve)
            }
        };
        let read = |ax: Option<(GamepadAxis, bool)>| {
            ax.map(|(a, inv)| {
                let v = shape(g.get(a).unwrap_or(0.0));
                if inv {
                    -v
                } else {
                    v
                }
            })
            .unwrap_or(0.0)
        };
        let (p, r, y) = (read(bindings.pitch), read(bindings.roll), read(bindings.yaw));
        if p != 0.0 {
            e_tgt = p;
        }
        if r != 0.0 {
            a_tgt = r;
        }
        if y != 0.0 {
            r_tgt = y;
        }
    }

    // Lissage vers la cible (ressenti « manche » au clavier).
    input.elevator = approach(input.elevator, e_tgt);
    input.aileron = approach(input.aileron, a_tgt);
    input.rudder = approach(input.rudder, r_tgt);
    if held(Action::GazPlus) {
        input.throttle = (input.throttle + 0.5 * dt).min(1.0);
    }
    if held(Action::GazMoins) {
        input.throttle = (input.throttle - 0.5 * dt).max(0.0);
    }
    // Commandes continues appliquées au pas fixe (trim, calage altimétrique).
    input.trim_cmd = (held(Action::TrimCabreur) as i32 - held(Action::TrimPiqueur) as i32) as f32;
    input.qnh_cmd = (held(Action::QnhPlus) as i32 - held(Action::QnhMoins) as i32) as f32;
    input.obs_cmd = (held(Action::ObsPlus) as i32 - held(Action::ObsMoins) as i32) as f32;
    input.bug_cmd = (held(Action::CapPlus) as i32 - held(Action::CapMoins) as i32) as f32;
    input.adf_cmd = (held(Action::AdfPlus) as i32 - held(Action::AdfMoins) as i32) as f32;
    input.mixture_cmd = (held(Action::MixtureRiche) as i32 - held(Action::MixturePauvre) as i32) as f32;
    input.demarreur = held(Action::Command(SimCommand::MagnetosNext));

    for c in pressed {
        commands.send(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichier_par_defaut_relu_a_l_identique() {
        let file: ControlsFile = toml::from_str(&default_file_text()).expect("TOML valide");
        let b = resolve(&file);
        assert!(b.keys.iter().any(|(a, k)| *a == Action::Command(SimCommand::FlapsCycle) && *k == KeyCode::KeyF));
        assert!(b.buttons.iter().any(|(a, k)| *a == Action::GazPlus && *k == GamepadButton::RightTrigger2));
        assert_eq!(b.pitch, Some((GamepadAxis::LeftStickY, true)));
    }

    #[test]
    fn remappage_garde_les_commentaires_et_libere_le_doublon() {
        let t = default_file_text();
        let t2 = remplacer_ligne(&t, "clavier", "volets", "KeyQ");
        assert!(t2.contains("volets = \"KeyQ\"") && t2.contains("# Commandes de l'Académie"));
        // La section manette n'est pas touchée.
        assert!(t2.contains("[manette]\n") && t2.matches("volets = ").count() == 2);
        let f: ControlsFile = toml::from_str(&t2).unwrap();
        assert_eq!(f.clavier.get("volets").map(String::as_str), Some("KeyQ"));
        // Ligne absente : ajoutée à la fin de sa section.
        let t3 = remplacer_ligne("[clavier]\n[manette]\n", "manette", "train", "West");
        assert!(t3.contains("[manette]\ntrain = \"West\""));
        assert_eq!(nom_touche(KeyCode::KeyQ).as_deref(), Some("KeyQ"));
        assert_eq!(nom_bouton(GamepadButton::South).as_deref(), Some("South"));
        assert_eq!(libelle("palonnier_gauche"), "Palonnier gauche");
    }

    #[test]
    fn touche_inconnue_reprend_le_defaut() {
        let file: ControlsFile = toml::from_str("[clavier]\nvolets = \"Banane\"\ntrain = \"KeyT\"\n").unwrap();
        let b = resolve(&file);
        assert!(b.keys.iter().any(|(a, k)| *a == Action::Command(SimCommand::FlapsCycle) && *k == KeyCode::KeyF));
        assert!(b.keys.iter().any(|(a, k)| *a == Action::Command(SimCommand::GearToggle) && *k == KeyCode::KeyT));
    }

    #[test]
    fn noms_de_touches() {
        assert_eq!(key_from_name("KeyQ"), Some(KeyCode::KeyQ));
        assert_eq!(key_from_name("Digit7"), Some(KeyCode::Digit7));
        assert_eq!(key_from_name("F12"), Some(KeyCode::F12));
        assert_eq!(key_from_name("Inconnue"), None);
    }
}
