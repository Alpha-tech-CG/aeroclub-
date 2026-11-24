//! Commandes du tableau inférieur et du piédestal, cliquables dans le cockpit
//! (et au clavier) : clé de magnétos avec démarreur, master BAT / ALT, master
//! avionique, pompe, feux (anticollision, atterrissage, roulage, navigation,
//! strobes), réchauffage Pitot, mixture, coupe-carburant, sélecteur carburant.
//!
//! Les pièces sont des objets nommés `cmd_…` du modèle Blender
//! (`tools/blender/cockpit_c172.py`) : on les repère par leur nom au
//! chargement, on y accroche les clics (bevy_picking) et on les anime selon
//! l'état de la simulation. Survoler une commande affiche son nom et son état.

use bevy::picking::events::{Down, Out, Over, Pointer, Up};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use fdm::{FuelSelector, Magnetos};

use crate::cockpit::CockpitRoot;
use crate::flight::{FlightInput, Sim};
use crate::pages::AppState;

/// Commande du tableau, selon le nom de l'objet 3D.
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
}

impl Commande {
    fn depuis_nom(nom: &str) -> Option<(Self, bool)> {
        // (commande, pièce animée ?) — le socle de la clé ne bouge pas.
        let n = nom.strip_prefix("cmd_")?;
        let n = n.split('.').next().unwrap_or(n);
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
            _ => return None,
        })
    }

    fn nom(self) -> &'static str {
        match self {
            Commande::Magnetos => "Clé de magnétos",
            Commande::Bat => "Master BAT (batterie)",
            Commande::Alt => "Master ALT (alternateur)",
            Commande::Avionique => "Master avionique",
            Commande::Pompe => "Pompe carburant auxiliaire",
            Commande::Balise => "Feu anticollision (BCN)",
            Commande::Phare => "Phare d'atterrissage (LAND)",
            Commande::Roulage => "Phare de roulage (TAXI)",
            Commande::Nav => "Feux de navigation (NAV)",
            Commande::Strobe => "Feux à éclats (STROBE)",
            Commande::Pitot => "Réchauffage Pitot",
            Commande::Mixture => "Mixture",
            Commande::Coupe => "Robinet coupe-carburant",
            Commande::Selecteur => "Sélecteur carburant",
        }
    }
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

/// État lisible d'une commande.
fn etat(c: Commande, sim: &fdm::Simulation, input: &FlightInput) -> String {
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
    }
}

/// Action d'un clic (gauche) ; `arriere` = Maj enfoncée (cran précédent).
fn actionner(c: Commande, arriere: bool, sim: &mut fdm::Simulation, input: &mut FlightInput) {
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
            .add_systems(OnEnter(AppState::Flight), spawn_etiquette)
            .add_systems(Update, (lier_commandes, rendre_cliquable, animer_commandes, maj_etiquette, clics_dev));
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

/// Repère les objets `cmd_…` du cockpit dès leur chargement et y accroche les
/// clics et le survol.
fn lier_commandes(
    mut commands: Commands,
    noms: Query<(Entity, &Name, &Transform), Added<Name>>,
    parents: Query<&Parent>,
    racines: Query<(), With<CockpitRoot>>,
) {
    for (e, nom, tr) in &noms {
        let Some((c, anime)) = Commande::depuis_nom(nom.as_str()) else { continue };
        if !parents.iter_ancestors(e).any(|a| racines.contains(a)) {
            continue;
        }
        let mut ec = commands.entity(e);
        ec.insert(c);
        if anime {
            ec.insert(Repos(*tr));
        }
        ec.observe(clic_bas).observe(clic_haut).observe(survol_entree).observe(survol_sortie);
    }
}

fn clic_bas(
    trigger: Trigger<Pointer<Down>>,
    q: Query<&Commande>,
    keys: Res<ButtonInput<KeyCode>>,
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
) {
    if trigger.event().button != PointerButton::Primary {
        return;
    }
    let Ok(c) = q.get(trigger.entity()) else { return };
    let arriere = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    actionner(*c, arriere, &mut sim.0, &mut input);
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

/// Positions des pièces selon l'état : leviers levés / baissés, bascules,
/// clé tournée, tirettes tirées, sélecteur tourné.
fn animer_commandes(sim: Res<Sim>, input: Res<FlightInput>, mut q: Query<(&Commande, &Repos, &mut Transform)>) {
    let s = &sim.0;
    for (c, repos, mut t) in &mut q {
        let r = repos.0;
        let mut n = r;
        // Levier : pivote autour de son pied (au ras de l'embase), vers le haut si ON.
        let levier = |on: bool| {
            let mut n = r;
            if on {
                let rot = Quat::from_rotation_x(-0.75);
                let axe = r.rotation * Vec3::Y; // axe du cylindre
                let pied = r.translation - axe * 0.011 * axe.z.signum();
                n.rotation = rot * r.rotation;
                n.translation = pied + rot * (r.translation - pied);
            }
            n
        };
        // Bascule : le haut enfoncé (ON) ou le bas enfoncé (OFF).
        let bascule = |on: bool| {
            let mut n = r;
            n.rotation = Quat::from_rotation_x(if on { 0.22 } else { -0.22 }) * r.rotation;
            n
        };
        match c {
            Commande::Pompe => n = levier(s.fuel_pump),
            Commande::Balise => n = levier(input.feux.balise),
            Commande::Phare => n = levier(input.phares),
            Commande::Roulage => n = levier(input.feux.roulage),
            Commande::Nav => n = levier(input.feux.nav),
            Commande::Strobe => n = levier(input.feux.strobe),
            Commande::Pitot => n = levier(input.feux.pitot),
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
                    Magnetos::Start => -60.0,
                };
                n.rotation = Quat::from_rotation_z(a.to_radians()) * r.rotation;
            }
            Commande::Mixture => n.translation = r.translation + Vec3::Z * 0.045 * (1.0 - s.mixture),
            Commande::Coupe => n.translation = r.translation + Vec3::Z * if s.fuel_shutoff { 0.03 } else { 0.0 },
            Commande::Selecteur => {
                let a = match s.fuel_selector {
                    FuelSelector::Left => 90.0_f32,
                    FuelSelector::Both => 0.0,
                    FuelSelector::Right => -90.0,
                    FuelSelector::Off => 180.0,
                };
                n.rotation = Quat::from_rotation_y(a.to_radians()) * r.rotation;
            }
        }
        if *t != n {
            *t = n;
        }
    }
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
    mut q: Query<(&mut Text, &mut Visibility), With<EtiquetteSurvol>>,
) {
    for (mut t, mut v) in &mut q {
        match survol.0 {
            Some(c) if input.cockpit_view => {
                let aide = match c {
                    Commande::Magnetos => "  (clic : cran suivant, maintenir sur START ; Maj+clic : précédent)",
                    Commande::Selecteur => "  (clic : suivant ; Maj+clic : précédent)",
                    Commande::Mixture => "  (clic : riche / étouffoir ; 3 / 4 : réglage fin)",
                    _ => "  (clic)",
                };
                let txt = format!("{} : {}{}", c.nom(), etat(c, &sim.0, &input), aide);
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
    }

    #[test]
    fn alt_impose_la_bat() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        let mut input = FlightInput::default();
        sim.cold_and_dark();
        actionner(Commande::Alt, false, &mut sim, &mut input);
        assert!(sim.master_alt && sim.master_on);
        actionner(Commande::Bat, false, &mut sim, &mut input);
        assert!(!sim.master_on && !sim.master_alt);
    }

    #[test]
    fn cle_jusqu_au_demarreur_et_retour() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        let mut input = FlightInput::default();
        sim.cold_and_dark();
        for _ in 0..4 {
            actionner(Commande::Magnetos, false, &mut sim, &mut input);
        }
        assert_eq!(sim.magnetos, Magnetos::Start);
        assert!(input.demarreur_souris);
        actionner(Commande::Magnetos, true, &mut sim, &mut input);
        assert_eq!(sim.magnetos, Magnetos::Both);
    }
}
