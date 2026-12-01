//! Commandes du cockpit du C172S, cliquables (et au clavier) et animées selon
//! leur course réelle : clé de magnétos avec démarreur, master BAT / ALT,
//! master avionique, bascules (pompe, feux, réchauffage Pitot), gaz, mixture,
//! volets à crans avec aiguille de position, roue et index de trim, frein de
//! parking, coupe-carburant, sélecteur carburant, air statique de secours,
//! chauffage / air cabine, rhéostats, verrou de commandes, pare-soleil,
//! aérateurs, plafonnier, poignées de porte, ceintures ; palonniers et freins
//! animés. Check-list jouable : `checklist.rs` (F1).
//!
//! Les pièces sont des objets nommés `cmd_…` (cliquables) et `anim_…` (animés)
//! des modèles Blender (`tools/blender/cockpit_c172.py`) : on les repère par
//! leur nom au chargement, on y accroche les clics (bevy_picking) et on les
//! anime selon l'état de la simulation. Survoler une commande affiche son nom
//! et son état. L'origine de chaque pièce est son axe (pivot) réel.

use bevy::picking::events::{Down, Out, Over, Pointer, Up};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use fdm::{FuelSelector, Magnetos};

use crate::cockpit::CockpitRoot;
use crate::flight::{FlightInput, Sim};
use crate::pages::AppState;

mod checklist;
pub(crate) use checklist::Checklist;

//// Commande du tableau, selon le nom de l'objet 3D.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Commande {
    Magnetos,
    Bat,
    Alt,
    Avionique,
    Pompe,
    Balise,
    Phare,
    Roulage,
    Nav,
    Strobe,
    Pitot,
    Mixture,
    Coupe,
    Selecteur,
    Gaz,
    Volets,
    Trim,
    FreinParking,
    AirStatique,
    Chauffage,
    AirCabine,
    EclairageTableau,
    EclairageRadio,
    Blocage,
    PareSoleil(Cote),
    Aerateur(Cote),
    Plafonnier,
    Porte(Cote),
    Ceinture(Cote),
}

/// Côté gauche (pilote) ou droit (instructeur).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cote {
    G,
    D,
}

impl Cote {
    fn depuis(s: &str) -> Option<Self> {
        match s {
            "g" => Some(Cote::G),
            "d" => Some(Cote::D),
            _ => None,
        }
    }
    fn i(self) -> usize {
        match self {
            Cote::G => 0,
            Cote::D => 1,
        }
    }
    fn nom(self) -> &'static str {
        match self {
            Cote::G => "gauche",
            Cote::D => "droit",
        }
    }
}

/// Pièce animée non cliquable (suit une commande ou l'état de l'avion).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anime {
    /// Aiguille de position réelle des volets.
    AiguilleVolets,
    /// Index de la roue de trim.
    IndexTrim,
    /// Bras de palonnier (place, pédale).
    Palonnier(Cote, Cote),
    /// Haut de pédale (frein), enfant du bras.
    Frein,
    /// Sangle de ceinture bouclée (visible si bouclée).
    Sangle(Cote),
    /// Sangle pendante (visible si débouclée).
    Pendante(Cote),
}

impl Anime {
    fn depuis_nom(nom: &str) -> Option<Self> {
        let n = nom.strip_prefix("anim_")?;
        let n = n.split('.').next().unwrap_or(n);
        let morceaux: Vec<&str> = n.split('_').collect();
        Some(match morceaux[..] {
            ["volets", "aiguille"] => Anime::AiguilleVolets,
            ["trim", "index"] => Anime::IndexTrim,
            ["pal", p, c] => Anime::Palonnier(Cote::depuis(p)?, Cote::depuis(c)?),
            ["frein", _, _] => Anime::Frein,
            ["sangle", c] => Anime::Sangle(Cote::depuis(c)?),
            ["pendante", c] => Anime::Pendante(Cote::depuis(c)?),
            _ => return None,
        })
    }
}

impl Commande {
    fn depuis_nom(nom: &str) -> Option<(Self, bool)> {
        // (commande, pièce animée ?) — le socle de la clé ne bouge pas.
        let n = nom.strip_prefix("cmd_")?;
        let n = n.split('.').next().unwrap_or(n);
        let cote = |prefixe: &str| n.strip_prefix(prefixe).and_then(Cote::depuis);
        if let Some(c) = cote("pare_soleil_") {
            return Some((Commande::PareSoleil(c), true));
        }
        if let Some(c) = cote("aerateur_") {
            return Some((Commande::Aerateur(c), true));
        }
        if let Some(c) = cote("porte_") {
            return Some((Commande::Porte(c), true));
        }
        if let Some(c) = cote("ceinture_") {
            return Some((Commande::Ceinture(c), false));
        }
        Some(match n {
            "magnetos" => (Commande::Magnetos, true),
            "magnetos_socle" => (Commande::Magnetos, false),
            "bat" => (Commande::Bat, true),
            "alt" => (Commande::Alt, true),
            "avionique" => (Commande::Avionique, true),
            "pompe" => (Commande::Pompe, true),
            "balise" => (Commande::Balise, true),
            "phare" => (Commande::Phare, true),
            "roulage" => (Commande::Roulage, true),
            "nav" => (Commande::Nav, true),
            "strobe" => (Commande::Strobe, true),
            "pitot" => (Commande::Pitot, true),
            "mixture" | "mixture_tige" => (Commande::Mixture, true),
            "coupe" => (Commande::Coupe, true),
            "selecteur" => (Commande::Selecteur, true),
            "gaz" => (Commande::Gaz, true),
            "volets" => (Commande::Volets, true),
            "trim" => (Commande::Trim, true),
            "frein_parking" => (Commande::FreinParking, true),
            "air_statique" => (Commande::AirStatique, true),
            "chauffage" => (Commande::Chauffage, true),
            "air_cabine" => (Commande::AirCabine, true),
            "eclairage_tableau" => (Commande::EclairageTableau, true),
            "eclairage_radio" => (Commande::EclairageRadio, true),
            "blocage" | "blocage_texte" => (Commande::Blocage, true),
            "plafonnier" => (Commande::Plafonnier, false),
            _ => return None,
        })
    }

    fn nom(self) -> String {
        match self {
            Commande::Magnetos => "Clé de magnétos".into(),
            Commande::Bat => "Master BAT (batterie)".into(),
            Commande::Alt => "Master ALT (alternateur)".into(),
            Commande::Avionique => "Master avionique (BUS 1 / BUS 2)".into(),
            Commande::Pompe => "Pompe carburant électrique (FUEL PUMP)".into(),
            Commande::Balise => "Feu anticollision (BCN)".into(),
            Commande::Phare => "Phare d'atterrissage (LAND)".into(),
            Commande::Roulage => "Phare de roulage (TAXI)".into(),
            Commande::Nav => "Feux de navigation (NAV)".into(),
            Commande::Strobe => "Feux à éclats (STROBE)".into(),
            Commande::Pitot => "Réchauffage Pitot".into(),
            Commande::Mixture => "Mixture".into(),
            Commande::Coupe => "Robinet coupe-carburant (FUEL SHUTOFF)".into(),
            Commande::Selecteur => "Sélecteur carburant".into(),
            Commande::Gaz => "Manette des gaz".into(),
            Commande::Volets => "Levier de volets".into(),
            Commande::Trim => "Roue de compensateur (trim)".into(),
            Commande::FreinParking => "Frein de parking".into(),
            Commande::AirStatique => "Prise statique de secours (ALT STATIC AIR)".into(),
            Commande::Chauffage => "Chauffage cabine (CABIN HT)".into(),
            Commande::AirCabine => "Air cabine (CABIN AIR)".into(),
            Commande::EclairageTableau => "Éclairage du tableau (PANEL)".into(),
            Commande::EclairageRadio => "Éclairage des radios (RADIO)".into(),
            Commande::Blocage => "Verrou de commandes".into(),
            Commande::PareSoleil(c) => format!("Pare-soleil {}", c.nom()),
            Commande::Aerateur(c) => format!("Aérateur {}", c.nom()),
            Commande::Plafonnier => "Plafonnier".into(),
            Commande::Porte(c) => format!("Porte {}", if c == Cote::G { "gauche (pilote)" } else { "droite" }),
            Commande::Ceinture(c) => format!("Ceinture du siège {}", if c == Cote::G { "pilote" } else { "droit" }),
        }
    }
}

/// État des commandes de cabine qui ne sont ni dans `fdm` ni dans `FlightInput`.
#[derive(Resource, Clone, Debug, PartialEq)]
pub(crate) struct EtatCabine {
    /// Verrou de commandes en place (manches bloqués au neutre).
    pub(crate) blocage: bool,
    /// Portes fermées et verrouillées [gauche, droite].
    pub(crate) portes: [bool; 2],
    /// Ceintures bouclées [pilote, instructeur].
    pub(crate) ceintures: [bool; 2],
    pub(crate) pare_soleil: [bool; 2],
    pub(crate) aerateurs: [bool; 2],
    pub(crate) plafonnier: bool,
    /// Crans 0 (enfoncé) à 2 (tiré à fond).
    pub(crate) chauffage: u8,
    pub(crate) air_cabine: u8,
    pub(crate) air_statique: bool,
    /// Rhéostats 0..1.
    pub(crate) eclairage_tableau: f32,
    pub(crate) eclairage_radio: f32,
    /// Position réelle des volets (suit le levier en ~8 s de 0 à 30°).
    pub(crate) volets_reels: f32,
}

impl Default for EtatCabine {
    fn default() -> Self {
        Self {
            blocage: false,
            portes: [true; 2],
            ceintures: [true; 2],
            pare_soleil: [false; 2],
            aerateurs: [false; 2],
            plafonnier: false,
            chauffage: 0,
            air_cabine: 0,
            air_statique: false,
            eclairage_tableau: 0.6,
            eclairage_radio: 0.6,
            volets_reels: 0.0,
        }
    }
}

impl EtatCabine {
    /// Avion garé : verrou de commandes posé, portes ouvertes, ceintures défaites.
    pub(crate) fn garee() -> Self {
        Self { blocage: true, portes: [false; 2], ceintures: [false; 2], ..Self::default() }
    }
    fn depuis_env() -> Self {
        if std::env::var("ACADEMIE_FROID").is_ok() || std::env::var("ACADEMIE_PREVOL").is_ok() {
            Self::garee()
        } else {
            Self::default()
        }
    }
}

/// Demande venue de la visite prévol : 1 = cabine garée (verrou posé…),
/// 2 = cabine prête (moteur en marche), 3 = à bord pour la mise en route
/// (cabine garée, check-list ouverte après la visite).
static DEMANDE_CABINE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub(crate) fn demander_cabine_garee() {
    DEMANDE_CABINE.store(1, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn demander_cabine_prete() {
    DEMANDE_CABINE.store(2, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn demander_mise_en_route() {
    DEMANDE_CABINE.store(3, std::sync::atomic::Ordering::Relaxed);
}

/// Transformation d'origine (position « repos ») d'une pièce animée.
#[derive(Component)]
pub(crate) struct Repos(Transform);

/// Commande sous la souris (pour l'étiquette d'aide).
#[derive(Resource, Default)]
pub(crate) struct Survol(Option<Commande>);

#[derive(Component)]
struct EtiquetteSurvol;

fn on_off(b: bool) -> &'static str {
    if b { "ON" } else { "OFF" }
}

fn tire(c: u8) -> &'static str {
    match c {
        0 => "enfoncé (fermé)",
        1 => "tiré à moitié",
        _ => "tiré à fond",
    }
}

/// État lisible d'une commande.
fn etat(c: Commande, sim: &fdm::Simulation, input: &FlightInput, cab: &EtatCabine) -> String {
    match c {
        Commande::Magnetos => sim.magnetos.label().to_string(),
        Commande::Bat => on_off(sim.master_on).into(),
        Commande::Alt => on_off(sim.master_alt).into(),
        Commande::Avionique => on_off(sim.avionics_on).into(),
        Commande::Pompe => on_off(sim.fuel_pump).into(),
        Commande::Balise => on_off(input.feux.balise).into(),
        Commande::Phare => on_off(input.phares).into(),
        Commande::Roulage => on_off(input.feux.roulage).into(),
        Commande::Nav => on_off(input.feux.nav).into(),
        Commande::Strobe => on_off(input.feux.strobe).into(),
        Commande::Pitot => on_off(input.feux.pitot).into(),
        Commande::Mixture => {
            if sim.mixture <= fdm::MIXTURE_CUTOFF {
                "ÉTOUFFOIR".into()
            } else {
                format!("{:.0} %", sim.mixture * 100.0)
            }
        }
        Commande::Coupe => if sim.fuel_shutoff { "FERMÉ (tiré)".into() } else { "OUVERT".into() },
        Commande::Selecteur => sim.fuel_selector.label().to_string(),
        Commande::Gaz => format!("{:.0} %", input.throttle * 100.0),
        Commande::Volets => format!("{:.0}° (réels {:.0}°)", input.flaps * 30.0, cab.volets_reels * 30.0),
        Commande::Trim => {
            let t = sim.trim();
            if t.abs() < 0.1 {
                format!("position décollage ({:+.0} %)", t * 100.0)
            } else if t > 0.0 {
                format!("cabreur {:.0} %", t * 100.0)
            } else {
                format!("piqueur {:.0} %", -t * 100.0)
            }
        }
        Commande::FreinParking => if input.parking { "SERRÉ (tiré)".into() } else { "DESSERRÉ".into() },
        Commande::AirStatique => if cab.air_statique { "TIRÉE (secours)".into() } else { "ENFONCÉE (normale)".into() },
        Commande::Chauffage => tire(cab.chauffage).into(),
        Commande::AirCabine => tire(cab.air_cabine).into(),
        Commande::EclairageTableau => format!("{:.0} %", cab.eclairage_tableau * 100.0),
        Commande::EclairageRadio => format!("{:.0} %", cab.eclairage_radio * 100.0),
        Commande::Blocage => if cab.blocage { "EN PLACE — à retirer".into() } else { "retiré".into() },
        Commande::PareSoleil(c) => if cab.pare_soleil[c.i()] { "rabattu".into() } else { "relevé".into() },
        Commande::Aerateur(c) => if cab.aerateurs[c.i()] { "ouvert".into() } else { "fermé".into() },
        Commande::Plafonnier => on_off(cab.plafonnier).into(),
        Commande::Porte(c) => if cab.portes[c.i()] { "fermée, verrouillée".into() } else { "OUVERTE".into() },
        Commande::Ceinture(c) => if cab.ceintures[c.i()] { "bouclée".into() } else { "défaite".into() },
    }
}

/// Crans des volets du C172S : 0, 10, 20, 30°.
fn cran_volets(f: f32, plus: bool) -> f32 {
    let k = (f * 3.0).round();
    let k = if plus { (k + 1.0).min(3.0) } else { (k - 1.0).max(0.0) };
    k / 3.0
}

/// Action d'un clic (gauche) ; `arriere` = Maj enfoncée (cran précédent).
fn actionner(c: Commande, arriere: bool, sim: &mut fdm::Simulation, input: &mut FlightInput, cab: &mut EtatCabine) {
    let cran3 = |v: u8| if arriere { v.saturating_sub(1) } else { (v + 1) % 3 };
    let rheostat = |v: f32| {
        if arriere {
            (v - 0.2).max(0.0)
        } else if v >= 0.99 {
            0.0
        } else {
            (v + 0.2).min(1.0)
        }
    };
    match c {
        Commande::Magnetos => {
            sim.magnetos = if arriere { sim.magnetos.prev() } else { sim.magnetos.next() };
            input.demarreur_souris = sim.magnetos == Magnetos::Start;
        }
        Commande::Bat => {
            sim.master_on = !sim.master_on;
            // Comme sur l'avion : l'ALT ne s'enclenche pas sans la BAT.
            if !sim.master_on {
                sim.master_alt = false;
            }
        }
        Commande::Alt => {
            sim.master_alt = !sim.master_alt;
            if sim.master_alt {
                sim.master_on = true;
            }
        }
        Commande::Avionique => sim.avionics_on = !sim.avionics_on,
        Commande::Pompe => sim.fuel_pump = !sim.fuel_pump,
        Commande::Balise => input.feux.balise = !input.feux.balise,
        Commande::Phare => input.phares = !input.phares,
        Commande::Roulage => input.feux.roulage = !input.feux.roulage,
        Commande::Nav => input.feux.nav = !input.feux.nav,
        Commande::Strobe => input.feux.strobe = !input.feux.strobe,
        Commande::Pitot => input.feux.pitot = !input.feux.pitot,
        // Tirette : enfoncée (plein riche) ↔ tirée (étouffoir) ; réglage fin au clavier.
        Commande::Mixture => sim.set_mixture(if sim.mixture > 0.5 { 0.0 } else { 1.0 }),
        Commande::Coupe => sim.fuel_shutoff = !sim.fuel_shutoff,
        Commande::Selecteur => {
            sim.fuel_selector = if arriere { precedent(sim.fuel_selector) } else { sim.fuel_selector.next() };
        }
        Commande::Gaz => input.throttle = (input.throttle + if arriere { -0.1 } else { 0.1 }).clamp(0.0, 1.0),
        Commande::Volets => input.flaps = cran_volets(input.flaps, !arriere),
        Commande::Trim => sim.adjust_trim(if arriere { -0.05 } else { 0.05 }),
        Commande::FreinParking => input.parking = !input.parking,
        Commande::AirStatique => cab.air_statique = !cab.air_statique,
        Commande::Chauffage => cab.chauffage = cran3(cab.chauffage),
        Commande::AirCabine => cab.air_cabine = cran3(cab.air_cabine),
        Commande::EclairageTableau => cab.eclairage_tableau = rheostat(cab.eclairage_tableau),
        Commande::EclairageRadio => cab.eclairage_radio = rheostat(cab.eclairage_radio),
        Commande::Blocage => cab.blocage = false,
        Commande::PareSoleil(c) => cab.pare_soleil[c.i()] = !cab.pare_soleil[c.i()],
        Commande::Aerateur(c) => cab.aerateurs[c.i()] = !cab.aerateurs[c.i()],
        Commande::Plafonnier => cab.plafonnier = !cab.plafonnier,
        Commande::Porte(c) => cab.portes[c.i()] = !cab.portes[c.i()],
        Commande::Ceinture(c) => cab.ceintures[c.i()] = !cab.ceintures[c.i()],
    }
}

fn precedent(s: FuelSelector) -> FuelSelector {
    let mut p = s;
    for _ in 0..3 {
        p = p.next();
    }
    p
}

pub(crate) struct CommandesPlugin;

impl Plugin for CommandesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MeshPickingPlugin)
            .insert_resource(bevy::picking::mesh_picking::MeshPickingSettings { require_markers: true, ..default() })
            .init_resource::<Survol>()
            .insert_resource(EtatCabine::depuis_env())
            .add_plugins(checklist::ChecklistPlugin)
            .add_systems(OnEnter(AppState::Flight), spawn_etiquette)
            .add_systems(Update, (essai_dev, verrou_de_commandes).chain().after(crate::input::read_input))
            .add_systems(Update, (lier_commandes, rendre_cliquable, cabine_garee, animer_commandes, animer_pieces, plafonnier, maj_etiquette, clics_dev));
    }
}

/// Seuls la caméra et les maillages du cockpit participent au pointage : le
/// décor (des milliers d'objets) ne coûte plus rien à chaque mouvement de souris.
fn rendre_cliquable(
    mut commands: Commands,
    nouveaux: Query<Entity, Added<Mesh3d>>,
    cameras: Query<Entity, (With<crate::camera::ChaseCam>, Without<bevy::picking::mesh_picking::RayCastPickable>)>,
    parents: Query<&Parent>,
    racines: Query<(), With<CockpitRoot>>,
) {
    for e in &cameras {
        commands.entity(e).insert(bevy::picking::mesh_picking::RayCastPickable);
    }
    for e in &nouveaux {
        if parents.iter_ancestors(e).any(|a| racines.contains(a)) {
            commands.entity(e).insert(bevy::picking::mesh_picking::RayCastPickable);
        }
    }
}

/// Repère les objets `cmd_…` (cliquables) et `anim_…` (animés) du cockpit dès
/// leur chargement et y accroche les clics et le survol.
fn lier_commandes(
    mut commands: Commands,
    noms: Query<(Entity, &Name, &Transform), Added<Name>>,
    parents: Query<&Parent>,
    racines: Query<(), With<CockpitRoot>>,
) {
    for (e, nom, tr) in &noms {
        let c = Commande::depuis_nom(nom.as_str());
        let a = Anime::depuis_nom(nom.as_str());
        if (c.is_none() && a.is_none()) || !parents.iter_ancestors(e).any(|p| racines.contains(p)) {
            continue;
        }
        let mut ec = commands.entity(e);
        if let Some(a) = a {
            ec.insert((a, Repos(*tr)));
        }
        if let Some((c, anime)) = c {
            ec.insert(c);
            if anime {
                ec.insert(Repos(*tr));
            }
            ec.observe(clic_bas).observe(clic_haut).observe(survol_entree).observe(survol_sortie);
        }
    }
}

fn clic_bas(
    trigger: Trigger<Pointer<Down>>,
    q: Query<&Commande>,
    keys: Res<ButtonInput<KeyCode>>,
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
    mut cab: ResMut<EtatCabine>,
) {
    if trigger.event().button != PointerButton::Primary {
        return;
    }
    let Ok(c) = q.get(trigger.entity()) else { return };
    let arriere = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    actionner(*c, arriere, &mut sim.0, &mut input, &mut cab);
}

/// Clé lâchée sur START : elle revient sur BOTH (position à ressort).
fn clic_haut(trigger: Trigger<Pointer<Up>>, mut input: ResMut<FlightInput>) {
    if trigger.event().button == PointerButton::Primary {
        input.demarreur_souris = false;
    }
}

fn survol_entree(trigger: Trigger<Pointer<Over>>, q: Query<&Commande>, mut survol: ResMut<Survol>) {
    if let Ok(c) = q.get(trigger.entity()) {
        debug!("survol : {c:?}");
        survol.0 = Some(*c);
    }
}

fn survol_sortie(trigger: Trigger<Pointer<Out>>, q: Query<&Commande>, mut survol: ResMut<Survol>) {
    if q.get(trigger.entity()).ok().copied() == survol.0 {
        debug!("fin de survol : {:?}", survol.0);
        survol.0 = None;
    }
}

/// Visite prévol / avion froid : cabine « garée » (verrou posé, portes et
/// ceintures défaites).
fn cabine_garee(mut cab: ResMut<EtatCabine>, mut cl: ResMut<Checklist>) {
    match DEMANDE_CABINE.swap(0, std::sync::atomic::Ordering::Relaxed) {
        1 => *cab = EtatCabine::garee(),
        2 => *cab = EtatCabine::default(),
        3 => {
            // Après la visite : check-list ouverte, visite prévol cochée.
            cl.visible = true;
            cl.courant = 1;
            cl.memo = Default::default();
        }
        _ => {}
    }
}

/// Verrou de commandes en place : les manches restent au neutre (la goupille
/// traverse la colonne du manche gauche, les deux manches sont liés).
fn verrou_de_commandes(cab: Res<EtatCabine>, mut input: ResMut<FlightInput>) {
    if cab.blocage && (input.elevator != 0.0 || input.aileron != 0.0) {
        input.elevator = 0.0;
        input.aileron = 0.0;
    }
}

/// Outil de capture : `ACADEMIE_COMMANDES_ESSAI=1` met toutes les commandes en
/// butée (manches cabré à fond et tourné à droite, pied droit, plein gaz,
/// mixture étouffoir, volets 30°, trim cabreur, frein, pare-soleil, aérateurs,
/// portes ouvertes, ceintures défaites, plafonnier…) pour vérifier les courses.
fn essai_dev(mut fait: Local<bool>, mut sim: ResMut<Sim>, mut input: ResMut<FlightInput>, mut cab: ResMut<EtatCabine>) {
    static ESSAI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ESSAI.get_or_init(|| std::env::var("ACADEMIE_COMMANDES_ESSAI").is_ok()) {
        return;
    }
    input.elevator = 1.0;
    input.aileron = 1.0;
    input.rudder = 1.0;
    input.throttle = 1.0;
    input.flaps = 1.0;
    input.parking = true;
    if !*fait {
        *fait = true;
        let s = &mut sim.0;
        s.set_trim(1.0);
        s.set_mixture(0.0);
        s.fuel_selector = FuelSelector::Left;
        s.magnetos = Magnetos::Right;
        s.master_on = true;
        s.master_alt = false;
        s.fuel_pump = true;
        input.feux.pitot = true;
        input.phares = true;
        *cab = EtatCabine {
            blocage: false,
            portes: [false; 2],
            ceintures: [false; 2],
            pare_soleil: [true; 2],
            aerateurs: [true; 2],
            plafonnier: true,
            chauffage: 2,
            air_cabine: 1,
            air_statique: true,
            eclairage_tableau: 1.0,
            eclairage_radio: 0.0,
            volets_reels: 1.0,
        };
    }
}

/// Courses réelles (repère du tableau, m / rad) des commandes animées.
pub(crate) mod course {
    /// Gaz et mixture : course de la tige (enfoncé = plein gaz / plein riche).
    pub(crate) const GAZ: f32 = 0.06;
    pub(crate) const MIXTURE: f32 = 0.06;
    /// Levier de volets : 3 cm par cran de 10°.
    pub(crate) const VOLETS: f32 = 0.09;
    /// Roue de trim : ±1,25 tour de butée à butée depuis le neutre.
    pub(crate) const TRIM_TOURS: f32 = 1.25;
    /// Index de trim : ±3,5 cm.
    pub(crate) const TRIM_INDEX: f32 = 0.035;
    /// Frein de parking : tiré de 5 cm et tourné d'un quart de tour.
    pub(crate) const FREIN_PARKING: f32 = 0.05;
    /// Palonnier : ±0,33 rad autour du pied (≈ ±6 cm à la pédale).
    pub(crate) const PALONNIER: f32 = 0.33;
    /// Pédale de frein basculée.
    pub(crate) const FREIN: f32 = 0.28;
    /// Volets : 30° en ~8 s (moteur électrique du C172).
    pub(crate) const VOLETS_PAR_S: f32 = 1.0 / 8.0;
}

/// Positions des pièces selon l'état : bascules, clé tournée, tirettes tirées,
/// sélecteur tourné, gaz, volets, trim, frein, pare-soleil, portes…
fn animer_commandes(
    sim: Res<Sim>,
    input: Res<FlightInput>,
    cab: Res<EtatCabine>,
    mut q: Query<(&Commande, &Repos, &mut Transform, &mut Visibility)>,
) {
    let s = &sim.0;
    for (c, repos, mut t, mut vis) in &mut q {
        let r = repos.0;
        let mut n = r;
        // Bascule du C172S : haut enfoncé (ON) ou bas enfoncé (OFF).
        let bascule = |on: bool| {
            let mut n = r;
            n.rotation = Quat::from_rotation_x(if on { -0.2 } else { 0.2 }) * r.rotation;
            n
        };
        // Tirette : tirée vers le pilote (+Z) de `d` m.
        let tiree = |d: f32| Transform { translation: r.translation + Vec3::Z * d, ..r };
        let tourne = |axe: Quat| Transform { rotation: axe * r.rotation, ..r };
        match c {
            Commande::Pompe => n = bascule(s.fuel_pump),
            Commande::Balise => n = bascule(input.feux.balise),
            Commande::Phare => n = bascule(input.phares),
            Commande::Roulage => n = bascule(input.feux.roulage),
            Commande::Nav => n = bascule(input.feux.nav),
            Commande::Strobe => n = bascule(input.feux.strobe),
            Commande::Pitot => n = bascule(input.feux.pitot),
            Commande::Bat => n = bascule(s.master_on),
            Commande::Alt => n = bascule(s.master_alt),
            Commande::Avionique => n = bascule(s.avionics_on),
            // Clé : OFF à gauche … START à droite (vue du pilote, sens horaire).
            Commande::Magnetos => {
                let a = match s.magnetos {
                    Magnetos::Off => 60.0_f32,
                    Magnetos::Right => 30.0,
                    Magnetos::Left => 0.0,
                    Magnetos::Both => -30.0,
                    Magnetos::Start => -62.0,
                };
                n = tourne(Quat::from_rotation_z(a.to_radians()));
            }
            Commande::Mixture => n = tiree(course::MIXTURE * (1.0 - s.mixture)),
            Commande::Gaz => n = tiree(course::GAZ * (1.0 - input.throttle)),
            Commande::Coupe => n = tiree(if s.fuel_shutoff { 0.03 } else { 0.0 }),
            // Poignée en flèche : vers l'avant = BOTH, à gauche = LEFT, à droite = RIGHT, vers l'arrière = OFF.
            Commande::Selecteur => {
                let a = match s.fuel_selector {
                    FuelSelector::Left => 90.0_f32,
                    FuelSelector::Both => 0.0,
                    FuelSelector::Right => -90.0,
                    FuelSelector::Off => 180.0,
                };
                n = tourne(Quat::from_rotation_y(a.to_radians()));
            }
            Commande::Volets => n.translation = r.translation - Vec3::Y * course::VOLETS * input.flaps,
            // Trim cabreur = roue roulée vers le pilote (haut de la roue vers +Z).
            Commande::Trim => n = tourne(Quat::from_rotation_x(s.trim() * course::TRIM_TOURS * std::f32::consts::TAU)),
            Commande::FreinParking => {
                if input.parking {
                    n = Transform {
                        translation: r.translation + Vec3::Z * course::FREIN_PARKING,
                        rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) * r.rotation,
                        ..r
                    };
                }
            }
            Commande::AirStatique => n = tiree(if cab.air_statique { 0.015 } else { 0.0 }),
            Commande::Chauffage => n = tiree(0.02 * cab.chauffage as f32),
            Commande::AirCabine => n = tiree(0.02 * cab.air_cabine as f32),
            // Rhéostat : de la butée gauche (éteint) à 270° dans le sens horaire.
            Commande::EclairageTableau => n = tourne(Quat::from_rotation_z((135.0 - 270.0 * cab.eclairage_tableau).to_radians())),
            Commande::EclairageRadio => n = tourne(Quat::from_rotation_z((135.0 - 270.0 * cab.eclairage_radio).to_radians())),
            Commande::Blocage => {
                vis.set_if_neq(if cab.blocage { Visibility::Inherited } else { Visibility::Hidden });
            }
            // Pare-soleil rabattu de 75° autour de sa charnière avant.
            Commande::PareSoleil(k) => n = tourne(Quat::from_rotation_x(if cab.pare_soleil[k.i()] { 1.3 } else { 0.0 })),
            // Aérateur tiré de 3 cm vers le bas.
            Commande::Aerateur(k) => n.translation = r.translation - Vec3::Y * if cab.aerateurs[k.i()] { 0.03 } else { 0.0 },
            // Poignée de porte : à l'horizontale verrouillée, relevée de 70° ouverte.
            Commande::Porte(k) => n = tourne(Quat::from_rotation_x(if cab.portes[k.i()] { 0.0 } else { -1.2 })),
            Commande::Plafonnier | Commande::Ceinture(_) => {}
        }
        if *t != n {
            *t = n;
        }
    }
}

/// Pièces animées non cliquables : aiguille des volets, index de trim,
/// palonniers et freins, sangles de ceinture.
fn animer_pieces(
    time: Res<Time>,
    sim: Res<Sim>,
    input: Res<FlightInput>,
    mut cab: ResMut<EtatCabine>,
    mut q: Query<(&Anime, &Repos, &mut Transform, &mut Visibility)>,
) {
    // Les volets électriques suivent le levier à vitesse constante.
    let dt = time.delta_secs().min(0.1);
    let ecart = input.flaps - cab.volets_reels;
    if ecart.abs() > 1e-4 {
        let pas = course::VOLETS_PAR_S * dt;
        cab.volets_reels += ecart.clamp(-pas, pas);
    }
    let frein = if input.parking { 1.0 } else { 0.0 };
    for (a, repos, mut t, mut vis) in &mut q {
        let r = repos.0;
        let mut n = r;
        match a {
            Anime::AiguilleVolets => n.translation = r.translation - Vec3::Y * course::VOLETS * cab.volets_reels,
            // Cabreur : l'index descend vers « NOSE UP ».
            Anime::IndexTrim => n.translation = r.translation - Vec3::Y * course::TRIM_INDEX * sim.0.trim(),
            // Pied droit (palonnier > 0) : pédale droite vers l'avant (−Z), gauche vers l'arrière.
            Anime::Palonnier(_, pedale) => {
                let s = if *pedale == Cote::D { -1.0 } else { 1.0 };
                n.rotation = Quat::from_rotation_x(s * course::PALONNIER * input.rudder) * r.rotation;
            }
            // Frein : haut de la pédale basculé vers l'avant.
            Anime::Frein => n.rotation = Quat::from_rotation_x(-course::FREIN * frein) * r.rotation,
            Anime::Sangle(c) => {
                vis.set_if_neq(if cab.ceintures[c.i()] { Visibility::Inherited } else { Visibility::Hidden });
            }
            Anime::Pendante(c) => {
                vis.set_if_neq(if cab.ceintures[c.i()] { Visibility::Hidden } else { Visibility::Inherited });
            }
        }
        if *t != n {
            *t = n;
        }
    }
}

/// Lumière du plafonnier (dans la cabine, au-dessus des sièges avant).
#[derive(Component)]
struct LumierePlafonnier;

fn plafonnier(
    mut commands: Commands,
    cab: Res<EtatCabine>,
    racine: Query<Entity, With<CockpitRoot>>,
    mut lumiere: Query<&mut Visibility, With<LumierePlafonnier>>,
) {
    let voulu = if cab.plafonnier { Visibility::Inherited } else { Visibility::Hidden };
    if let Ok(mut v) = lumiere.get_single_mut() {
        v.set_if_neq(voulu);
        return;
    }
    let Ok(r) = racine.get_single() else { return };
    let d = crate::cockpit::oeil();
    let l = commands
        .spawn((
            PointLight { color: Color::srgb(1.0, 0.86, 0.62), intensity: 800.0, range: 2.5, shadows_enabled: false, ..default() },
            Transform::from_translation(d + Vec3::new(0.28, 0.22, 0.15)),
            voulu,
            LumierePlafonnier,
        ))
        .id();
    commands.entity(r).add_child(l);
}

fn spawn_etiquette(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 16.0, ..default() },
        TextColor(Color::srgb(1.0, 0.92, 0.6)),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(70.0),
            left: Val::Percent(38.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
            ..default()
        },
        Visibility::Hidden,
        StateScoped(AppState::Flight),
        EtiquetteSurvol,
    ));
}

fn maj_etiquette(
    survol: Res<Survol>,
    sim: Res<Sim>,
    input: Res<FlightInput>,
    cab: Res<EtatCabine>,
    mut q: Query<(&mut Text, &mut Visibility), With<EtiquetteSurvol>>,
) {
    for (mut t, mut v) in &mut q {
        match survol.0 {
            Some(c) if input.cockpit_view => {
                let aide = match c {
                    Commande::Magnetos => "  (clic : cran suivant, maintenir sur START ; Maj+clic : précédent)",
                    Commande::Selecteur => "  (clic : suivant ; Maj+clic : précédent)",
                    Commande::Mixture => "  (clic : riche / étouffoir ; 3 / 4 : réglage fin)",
                    Commande::Gaz => "  (clic : +10 % ; Maj+clic : −10 %)",
                    Commande::Volets => "  (clic : cran suivant vers 30° ; Maj+clic : rentrer d'un cran)",
                    Commande::Trim => "  (clic : cabreur ; Maj+clic : piqueur)",
                    Commande::Chauffage | Commande::AirCabine => "  (clic : tirer d'un cran ; Maj+clic : repousser)",
                    Commande::EclairageTableau | Commande::EclairageRadio => "  (clic : plus fort ; Maj+clic : moins)",
                    Commande::Blocage => "  (clic : retirer la goupille)",
                    _ => "  (clic)",
                };
                let txt = format!("{} : {}{}", c.nom(), etat(c, &sim.0, &input, &cab), aide);
                if t.0 != txt {
                    t.0 = txt;
                }
                v.set_if_neq(Visibility::Inherited);
            }
            _ => {
                v.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Outil de dev : `ACADEMIE_CLICS="x,y;x,y,n;…"` simule des clics gauches de
/// souris (px physiques de la fenêtre), en passant par bevy_picking comme une
/// vraie souris ; `n` = nombre d'images bouton tenu (défaut 2). Un clic toutes
/// les 20 images à partir de l'image 150. Sert à tester la mise en route.
fn clics_dev(
    mut etat: Local<(u32, usize, Option<Vec<(Vec2, u32)>>)>,
    fenetres: Query<(Entity, &Window), With<bevy::window::PrimaryWindow>>,
    mut ev: EventWriter<bevy::picking::pointer::PointerInput>,
) {
    use bevy::picking::pointer::{Location, PointerAction, PointerId, PointerInput, PressDirection};
    use bevy::render::camera::NormalizedRenderTarget;
    use bevy::window::WindowRef;
    let (image, idx, liste) = &mut *etat;
    if liste.is_none() {
        let Ok(v) = std::env::var("ACADEMIE_CLICS") else { return };
        *liste = Some(
            v.split(';')
                .filter_map(|c| {
                    let n: Vec<f32> = c.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    (n.len() >= 2).then(|| (Vec2::new(n[0], n[1]), n.get(2).map(|h| *h as u32).unwrap_or(2)))
                })
                .collect(),
        );
    }
    let Some(liste) = liste.as_ref() else { return };
    let Ok((fe, w)) = fenetres.get_single() else { return };
    *image += 1;
    let Some(&(pos, tenu)) = liste.get(*idx) else { return };
    // Début de ce clic : image 150 + somme des durées précédentes.
    let debut = 150 + liste[..*idx].iter().map(|(_, t)| 20 + t).sum::<u32>();
    let Some(cible) = WindowRef::Primary.normalize(Some(fe)) else { return };
    let loc = Location { target: NormalizedRenderTarget::Window(cible), position: pos / w.scale_factor() };
    let action = match *image {
        i if i == debut => PointerAction::Moved { delta: Vec2::ZERO },
        i if i == debut + 5 => PointerAction::Pressed { direction: PressDirection::Down, button: PointerButton::Primary },
        i if i == debut + 5 + tenu => {
            *idx += 1;
            PointerAction::Pressed { direction: PressDirection::Up, button: PointerButton::Primary }
        }
        _ => return,
    };
    ev.send(PointerInput::new(PointerId::Mouse, loc, action));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_des_objets_blender() {
        assert_eq!(Commande::depuis_nom("cmd_bat"), Some((Commande::Bat, true)));
        assert_eq!(Commande::depuis_nom("cmd_avionique.001"), Some((Commande::Avionique, true)));
        assert_eq!(Commande::depuis_nom("cmd_magnetos_socle"), Some((Commande::Magnetos, false)));
        assert_eq!(Commande::depuis_nom("Cube.012"), None);
        assert_eq!(Commande::depuis_nom("cmd_pare_soleil_d"), Some((Commande::PareSoleil(Cote::D), true)));
        assert_eq!(Commande::depuis_nom("cmd_blocage_texte.001"), Some((Commande::Blocage, true)));
        assert_eq!(Commande::depuis_nom("cmd_frein_parking"), Some((Commande::FreinParking, true)));
        assert_eq!(Anime::depuis_nom("anim_pal_g_d"), Some(Anime::Palonnier(Cote::G, Cote::D)));
        assert_eq!(Anime::depuis_nom("anim_sangle_g.002"), Some(Anime::Sangle(Cote::G)));
        assert_eq!(Anime::depuis_nom("anim_frein_d_g"), Some(Anime::Frein));
    }

    #[test]
    fn courses_reelles_des_manches_et_des_volets() {
        // Manche : tiré de 9 cm à fond, poussé de 7,5 cm, ±90° en roulis.
        let (r, q) = crate::cockpit::pose_manche(1.0, 1.0);
        assert!((r - 0.09).abs() < 1e-6);
        assert!((q.to_euler(EulerRot::ZYX).0 + std::f32::consts::FRAC_PI_2).abs() < 1e-4, "volant à droite = sens horaire");
        assert!((crate::cockpit::pose_manche(-1.0, 0.0).0 + 0.075).abs() < 1e-6);
        // Volets : 4 crans (0, 10, 20, 30°).
        let mut f = 0.0;
        let mut vus = vec![];
        for _ in 0..4 {
            f = cran_volets(f, true);
            vus.push((f * 30.0).round() as i32);
        }
        assert_eq!(vus, [10, 20, 30, 30]);
        assert_eq!((cran_volets(1.0, false) * 30.0).round() as i32, 20);
    }

    #[test]
    fn verrou_bloque_les_manches() {
        let mut app = App::new();
        app.insert_resource(EtatCabine::garee());
        app.insert_resource(FlightInput { elevator: 0.8, aileron: -0.5, ..FlightInput::default() });
        app.add_systems(Update, verrou_de_commandes);
        app.update();
        let i = app.world().resource::<FlightInput>();
        assert_eq!((i.elevator, i.aileron), (0.0, 0.0));
    }

    #[test]
    fn alt_impose_la_bat() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        let mut input = FlightInput::default();
        sim.cold_and_dark();
        let mut cab = EtatCabine::default();
        actionner(Commande::Alt, false, &mut sim, &mut input, &mut cab);
        assert!(sim.master_alt && sim.master_on);
        actionner(Commande::Bat, false, &mut sim, &mut input, &mut cab);
        assert!(!sim.master_on && !sim.master_alt);
    }

    #[test]
    fn cle_jusqu_au_demarreur_et_retour() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        let mut input = FlightInput::default();
        sim.cold_and_dark();
        let mut cab = EtatCabine::default();
        for _ in 0..4 {
            actionner(Commande::Magnetos, false, &mut sim, &mut input, &mut cab);
        }
        assert_eq!(sim.magnetos, Magnetos::Start);
        assert!(input.demarreur_souris);
        actionner(Commande::Magnetos, true, &mut sim, &mut input, &mut cab);
        assert_eq!(sim.magnetos, Magnetos::Both);
    }
}
