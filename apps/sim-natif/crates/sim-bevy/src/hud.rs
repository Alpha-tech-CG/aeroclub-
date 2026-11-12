//! HUD (engine/ui) : panneau texte des paramètres de vol.


use bevy::prelude::*;

use crate::{instruments::*, simvars::SimVars, world::*};
use crate::pages;
use crate::pages::AppState;

#[derive(Component)]
pub(crate) struct HudText;

// ---------------------------------------------------------------------------
// HUD (engine/ui).
// ---------------------------------------------------------------------------
/// Panneau HUD (police FiraMono : chiffres alignés). Lié à l'état Flight :
/// créé en entrant en vol, détruit en allant en pause ou au menu.
pub(crate) fn setup_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Px(12.0),
                padding: UiRect::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.62)),
            BorderRadius::all(Val::Px(10.0)),
            StateScoped(AppState::Flight),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont { font_size: 15.0, ..default() },
                TextColor(Color::srgb(0.92, 0.95, 0.98)),
                HudText,
            ));
        });
}

/// Texte du HUD, entièrement lu dans le bus de variables (`SimVars`) : plus
/// aucune conversion d'unités ici.
pub(crate) fn update_hud(
    vars: Res<SimVars>,
    clock: Res<GameClock>,
    ils: Res<Ils>,
    sel: Res<pages::Selection>,
    mut q: Query<&mut Text, With<HudText>>,
) {
    let v = |n: &str| vars.get(n);
    let f = |n: &str| vars.flag(n);

    let etat = if f("avion.decrochage") {
        "DÉCROCHAGE"
    } else if f("avion.au_sol") {
        "AU SOL"
    } else {
        "EN VOL"
    };

    let hh = clock.hours.floor();
    let mm = (clock.hours - hh) * 60.0;
    let sink = v("atterrissage.dernier_taux");
    let poser = if sink < 0.0 {
        "—".to_string()
    } else {
        let q = if sink < 200.0 {
            "en douceur"
        } else if sink < 500.0 {
            "correct"
        } else {
            "brutal !"
        };
        format!("{sink:.0} ft/min ({q})")
    };

    let ils_line = if ils.active {
        format!("
ILS       LOC {:+.1}  GS {:+.1}  dist {:.1} km", ils.dev_loc, ils.dev_gs, ils.dist_m / 1000.0)
    } else {
        String::new()
    };
    let vol_line = if !sel.chosen_aircraft.is_empty() {
        format!("
Vol       {} · {}", sel.chosen_aircraft, sel.chosen_scenario)
    } else {
        String::new()
    };
    let wind_line = format!("
Vent      {:03.0}° {:.0} kt", v("meteo.vent_direction"), v("meteo.vent_vitesse"));
    let fuel_line = format!(
        "
Carburant G {:.0} · D {:.0} L  [{}]{}",
        v("carburant.gauche"),
        v("carburant.droite"),
        crate::simvars::selector_label(v("carburant.selecteur")),
        if f("carburant.panne_seche") { "  PANNE SÈCHE" } else { "" }
    );
    let moteur_line = if v("moteur.puissance") <= 0.0 && !f("carburant.panne_seche") {
        "
Moteur    EN PANNE (K pour redémarrer)".to_string()
    } else {
        String::new()
    };
    let ice_line = if v("givre.quantite") > 1.0 || f("givre.conditions") {
        format!(
            "
Givre     {:>5.0} %{}",
            v("givre.quantite"),
            if f("givre.conditions") { "  conditions givrantes" } else { "" }
        )
    } else {
        String::new()
    };
    let elec_line = if !f("elec.sous_tension") {
        "
Élec.     HORS TENSION (M master)".to_string()
    } else {
        format!(
            "
Batterie  {:>5.0} %{}",
            v("elec.batterie"),
            if f("elec.alternateur") { "" } else { "  (sur batterie)" }
        )
    };
    let trim_line = format!("
Trim      {:>+5.0} %", v("commande.trim"));
    let ge_line = if v("avion.effet_de_sol") < 0.90 && !f("avion.au_sol") {
        "
Effet de sol actif".to_string()
    } else {
        String::new()
    };

    let txt = format!(
        "Heure     {:02.0}:{:02.0}
Vitesse   {:>5.0} kt
Altitude  {:>5.0} ft
QNH       {:>5.0} hPa
Vario     {:>5.0} ft/min
Cap       {:>5.0} °
Assiette  {:>5.1} °
Inclin.   {:>5.1} °
Gaz       {:>5.0} %
Volets    {:>5.0} %
Train     {}
Frein P.  {}
Poser     {}
{}{}{}{}{}{}{}{}{}{}

Échap : pause  ·  commandes : Options",
        hh,
        mm,
        v("avion.vitesse_air"),
        v("avion.altitude_indiquee"),
        v("altimetre.qnh"),
        v("avion.vario"),
        v("avion.cap"),
        v("avion.assiette"),
        v("avion.inclinaison"),
        v("commande.gaz"),
        v("commande.volets"),
        if f("commande.train_sorti") { "SORTI" } else { "RENTRÉ" },
        if f("commande.frein_parking") { "SERRÉ" } else { "relâché" },
        poser,
        etat,
        ils_line,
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
        if text.0 != txt {
            text.0 = txt.clone();
        }
    }
}
