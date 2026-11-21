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
            HudPanneau,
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
/// Panneau du HUD (déplacé quand la carte d'approche occupe son coin).
#[derive(Component)]
pub(crate) struct HudPanneau;

/// Le HUD se replie (6 lignes) et se range à droite de la carte d'approche
/// quand elle est affichée : sinon les deux panneaux s'écrivent l'un sur l'autre.
pub(crate) fn placer_hud(
    carte: Query<&Visibility, With<crate::carte_approche::Racine>>,
    mut panneau: Query<&mut Node, With<HudPanneau>>,
) {
    let carte_visible = carte.iter().any(|v| *v != Visibility::Hidden);
    for mut n in &mut panneau {
        let (gauche, haut) = if carte_visible { (crate::carte_approche::LARGEUR + 28.0, 52.0) } else { (12.0, 12.0) };
        if n.left != Val::Px(gauche) {
            n.left = Val::Px(gauche);
            n.top = Val::Px(haut);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_hud(
    carte: Query<&Visibility, With<crate::carte_approche::Racine>>,
    vars: Res<SimVars>,
    clock: Res<GameClock>,
    ils: Res<Ils>,
    sel: Res<pages::Selection>,
    route: Res<crate::plan_vol::RouteActive>,
    sim: Res<crate::flight::Sim>,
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
    // Navigation : prochain point de la route déposée (cap magnétique, distance, temps).
    let p = sim.0.state.position;
    let nav_line = match route.guidage([p.x, p.y]) {
        Some((nom, rv, d)) => {
            let kt = v("avion.vitesse_air").max(40.0) as f32;
            let cm = (rv - crate::plan_vol::DECLINAISON_DEG).rem_euclid(360.0);
            format!("\nVers      {nom}\n          Rm {cm:03.0}°  {d:.1} NM  {:.0} min", d / kt * 60.0)
        }
        None => String::new(),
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
{}{}{}{}{}{}{}{}{}{}{}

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
        nav_line,
        wind_line,
        fuel_line,
        moteur_line,
        ice_line,
        elec_line,
        trim_line,
        ge_line,
    );
    // Carte d'approche affichée : version repliée (l'essentiel du pilotage).
    let txt = if carte.iter().any(|v| *v != Visibility::Hidden) {
        format!(
            "Vitesse   {:>5.0} kt
Altitude  {:>5.0} ft
Vario     {:>5.0} ft/min
Cap       {:>5.0} °
Inclin.   {:>5.1} °
{}",
            v("avion.vitesse_air"),
            v("avion.altitude_indiquee"),
            v("avion.vario"),
            v("avion.cap"),
            v("avion.inclinaison"),
            etat
        )
    } else {
        txt
    };
    for mut text in &mut q {
        if text.0 != txt {
            text.0 = txt.clone();
        }
    }
}
