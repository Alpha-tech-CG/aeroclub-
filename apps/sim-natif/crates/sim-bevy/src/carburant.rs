//! Carburant payant (cahier des charges, §7.1–7.2) : le plein se paie en
//! crédits de carrière, au sol, avion arrêté.
//!
//! - Prix : 0,85 crédit par litre d'Avgas.
//! - Pas assez de crédits : on achète ce qu'on peut payer ; si l'avion reste
//!   sous le minimum pour voler, l'école avance le complément (assistance),
//!   pour ne jamais bloquer le joueur.
//! - Minimum pour décoller : 45 L (1 h de vol + 30 min de réserve) ; la visite
//!   prévol refuse de monter à bord en dessous.
//! - Panne sèche puis arrêt au sol : frais de remorquage.

use bevy::prelude::*;

use crate::career::Career;
use crate::flight::Sim;
use crate::input::SimCommand;
use crate::pages::{AppState, UiFonts};

/// Prix de l'Avgas (crédits par litre).
pub(crate) const PRIX_AVGAS: f32 = 0.85;
/// Carburant minimum à bord pour partir (L) : 1 h à ~30 L/h + 30 min de réserve.
pub(crate) const MINIMUM_VOL_L: f32 = 45.0;
/// Frais de remorquage après une panne sèche (crédits).
pub(crate) const FRAIS_REMORQUAGE: u32 = 150;

pub(crate) struct CarburantPlugin;

impl Plugin for CarburantPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Annonce>()
            .add_systems(OnEnter(AppState::Flight), spawn_annonce)
            .add_systems(Update, (plein_clavier, remorquage, maj_annonce).run_if(in_state(AppState::Flight)));
    }
}

/// Résultat d'un achat de carburant.
#[derive(Debug, PartialEq)]
pub(crate) struct Achat {
    /// Litres payés par le pilote.
    pub(crate) litres: f32,
    /// Crédits débités.
    pub(crate) cout: u32,
    /// Litres avancés par l'école (pilote sans crédits suffisants).
    pub(crate) offerts: f32,
}

/// Calcule un plein : `credits` disponibles, carburant à bord et capacité (L).
pub(crate) fn calculer_plein(credits: u32, a_bord: f32, capacite: f32) -> Achat {
    let manque = (capacite - a_bord).max(0.0);
    let cout_total = (manque * PRIX_AVGAS).ceil() as u32;
    let (litres, cout) = if credits >= cout_total {
        (manque, cout_total)
    } else {
        // On achète ce qu'on peut payer (litres entiers).
        let l = (credits as f32 / PRIX_AVGAS).floor().min(manque);
        (l, (l * PRIX_AVGAS).ceil() as u32)
    };
    // Assistance de l'école : de quoi atteindre le minimum pour voler.
    let offerts = (MINIMUM_VOL_L - (a_bord + litres)).clamp(0.0, (manque - litres).max(0.0));
    Achat { litres, cout: cout.min(credits), offerts }
}

/// Fait le plein en payant : met à jour les réservoirs et les crédits.
pub(crate) fn faire_le_plein(sim: &mut fdm::Simulation, career: &mut Career) -> Achat {
    let achat = calculer_plein(career.credits, sim.fuel_l(), sim.aircraft.fuel_capacity_l);
    remplir(sim, achat.litres + achat.offerts);
    career.credits -= achat.cout;
    career.enregistrer();
    achat
}

/// Ajoute `litres` en remplissant les deux réservoirs selon ce qui leur manque.
fn remplir(sim: &mut fdm::Simulation, litres: f32) {
    let moitie = sim.aircraft.fuel_capacity_l / 2.0;
    let [g, d] = sim.fuel_tanks;
    let (mg, md) = ((moitie - g).max(0.0), (moitie - d).max(0.0));
    let manque = mg + md;
    if manque <= 0.0 || litres <= 0.0 {
        return;
    }
    let k = (litres / manque).min(1.0);
    sim.set_tanks(g + mg * k, d + md * k);
}

/// Texte de confirmation d'un achat.
pub(crate) fn message(a: &Achat, credits_restants: u32) -> String {
    if a.litres <= 0.0 && a.offerts <= 0.0 {
        return "Réservoirs déjà pleins".into();
    }
    let mut s = format!("Avitaillement : {:.0} L pour {} crédits (reste {} cr)", a.litres, a.cout, credits_restants);
    if a.offerts > 0.0 {
        s += &format!(" · {:.0} L avancés par l'école (crédits insuffisants)", a.offerts);
    }
    s
}

// ---------------------------------------------------------------------------
// Annonce à l'écran (avitaillement, remorquage).
// ---------------------------------------------------------------------------
#[derive(Resource, Default)]
pub(crate) struct Annonce {
    texte: String,
    reste: f32,
}

impl Annonce {
    pub(crate) fn dire(&mut self, t: impl Into<String>) {
        self.texte = t.into();
        self.reste = 7.0;
    }
}

#[derive(Component)]
struct AnnonceTexte;

fn spawn_annonce(mut commands: Commands, fonts: Res<UiFonts>) {
    commands.spawn((
        Text::new(""),
        TextFont { font: fonts.ui.clone(), font_size: 16.0, ..default() },
        TextColor(Color::srgb(1.0, 0.9, 0.55)),
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(70.0),
            left: Val::Percent(50.0),
            margin: UiRect::left(Val::Px(-300.0)),
            max_width: Val::Px(600.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
            ..default()
        },
        BorderRadius::all(Val::Px(8.0)),
        Visibility::Hidden,
        StateScoped(AppState::Flight),
        AnnonceTexte,
    ));
}

fn maj_annonce(time: Res<Time>, mut a: ResMut<Annonce>, mut q: Query<(&mut Text, &mut Visibility), With<AnnonceTexte>>) {
    a.reste = (a.reste - time.delta_secs()).max(0.0);
    for (mut t, mut v) in &mut q {
        if t.0 != a.texte {
            t.0 = a.texte.clone();
        }
        v.set_if_neq(if a.reste > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

// ---------------------------------------------------------------------------
// Plein au clavier (R) et remorquage.
// ---------------------------------------------------------------------------
fn plein_clavier(mut ev: EventReader<SimCommand>, mut sim: ResMut<Sim>, mut career: ResMut<Career>, mut annonce: ResMut<Annonce>) {
    for c in ev.read() {
        if *c != SimCommand::Refuel {
            continue;
        }
        let t = &sim.0.telemetry;
        if !t.on_ground || sim.0.state.velocity.length() > 1.0 {
            annonce.dire("Le plein se fait au sol, avion arrêté");
            continue;
        }
        if sim.0.engine_running {
            annonce.dire("Coupez le moteur avant l'avitaillement");
            continue;
        }
        let a = faire_le_plein(&mut sim.0, &mut career);
        let m = message(&a, career.credits);
        annonce.dire(m);
    }
}

/// Panne sèche suivie d'un arrêt au sol : remorquage facturé (une fois).
fn remorquage(
    sim: Res<Sim>,
    mut career: ResMut<Career>,
    mut annonce: ResMut<Annonce>,
    mut a_vole: Local<bool>,
    mut facture: Local<bool>,
) {
    let t = &sim.0.telemetry;
    if !t.on_ground {
        *a_vole = true;
        *facture = false;
        return;
    }
    if *a_vole && !*facture && t.out_of_fuel && sim.0.state.velocity.length() < 1.0 {
        *facture = true;
        *a_vole = false;
        let paye = FRAIS_REMORQUAGE.min(career.credits);
        career.credits -= paye;
        career.enregistrer();
        annonce.dire(format!("Panne sèche : remorquage facturé {paye} crédits (reste {} cr)", career.credits));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plein_complet_quand_on_peut_payer() {
        let a = calculer_plein(1000, 40.0, 201.0);
        assert_eq!(a, Achat { litres: 161.0, cout: 137, offerts: 0.0 });
    }

    #[test]
    fn achat_partiel_puis_assistance_jusqu_au_minimum() {
        // 10 crédits : 11 L achetés ; l'école complète jusqu'à 45 L.
        let a = calculer_plein(10, 20.0, 201.0);
        assert_eq!(a.litres, 11.0);
        assert!(a.cout <= 10);
        assert!((20.0 + a.litres + a.offerts - MINIMUM_VOL_L).abs() < 1e-3);
        // Assez de crédits pour dépasser le minimum : aucune avance.
        assert_eq!(calculer_plein(30, 20.0, 201.0).offerts, 0.0);
        // Réservoirs pleins : rien à payer.
        assert_eq!(calculer_plein(0, 201.0, 201.0), Achat { litres: 0.0, cout: 0, offerts: 0.0 });
    }

    #[test]
    fn remplissage_equilibre_les_reservoirs() {
        let mut sim = fdm::Simulation::new(fdm::Aircraft::cessna_172(), fdm::State::on_ground());
        sim.set_tanks(10.0, 40.0);
        remplir(&mut sim, 1000.0);
        let moitie = sim.aircraft.fuel_capacity_l / 2.0;
        assert!((sim.fuel_tanks[0] - moitie).abs() < 1e-3 && (sim.fuel_tanks[1] - moitie).abs() < 1e-3);
        sim.set_tanks(10.0, 40.0);
        remplir(&mut sim, 30.0);
        assert!((sim.fuel_l() - 80.0).abs() < 1e-3);
    }
}
