//! Carte d'approche automatique (comme Air Navigation Pro) : quand l'avion
//! arrive près de Maya-Maya et se rapproche de la piste 05, la carte d'approche
//! ILS Z RWY 05 (dessinée par `ils.rs`) s'affiche toute seule dans un panneau,
//! avec l'avion reporté en direct sur la vue en plan et un bandeau de guidage
//! (distance au seuil, écart au localizer, position sur le plan de descente).
//!
//! Touche A : auto (par défaut) → forcée (toujours visible) → éteinte.

use bevy::prelude::*;

use crate::aerodrome::{self, approach05};
use crate::carte_nav::Cartes;
use crate::flight::Sim;
use crate::input::SimCommand;
use crate::pages::{AppState, UiFonts};
use crate::world::field_elev;

const FT_PAR_M: f32 = 3.280_84;
const M_PAR_NM: f32 = 1852.0;

/// Taille d'affichage de la plaque (px). La plaque ILS fait 1000 × 1560.
const H_PLAQUE: f32 = 624.0;
const W_PLAQUE: f32 = H_PLAQUE * crate::ils::W as f32 / crate::ils::H as f32;
/// Largeur du panneau (px), pour ranger le HUD à côté.
pub(crate) const LARGEUR: f32 = W_PLAQUE + 20.0;

pub(crate) struct CarteApprochePlugin;

impl Plugin for CarteApprochePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(CarteApproche::default())
            .add_systems(OnEnter(AppState::Flight), spawn)
            .add_systems(Update, (touche, maj).chain().run_if(in_state(AppState::Flight)));
    }
}

/// Mode d'affichage de la carte d'approche.
#[derive(Clone, Copy, PartialEq, Default)]
enum Mode {
    /// S'affiche toute seule près de l'aérodrome (défaut).
    #[default]
    Auto,
    /// Toujours visible (le pilote l'a forcée).
    Forcee,
    /// Jamais visible.
    Eteinte,
}

impl Mode {
    fn suivant(self) -> Self {
        match self {
            Mode::Auto => Mode::Forcee,
            Mode::Forcee => Mode::Eteinte,
            Mode::Eteinte => Mode::Auto,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Mode::Auto => "AUTO",
            Mode::Forcee => "FORCÉE",
            Mode::Eteinte => "éteinte",
        }
    }
}

#[derive(Resource, Default)]
struct CarteApproche {
    mode: Mode,
}

/// Panneau de la carte d'approche (sa visibilité guide la place du HUD).
#[derive(Component)]
pub(crate) struct Racine;
#[derive(Component)]
struct Titre;
#[derive(Component)]
struct Guidage;
#[derive(Component)]
struct Avion;

fn spawn(mut commands: Commands, fonts: Res<UiFonts>, mut cartes: ResMut<Cartes>, mut images: ResMut<Assets<Image>>) {
    cartes.preparer(&mut images);
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(16.0),
                width: Val::Px(W_PLAQUE),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor(Color::srgb(0.12, 0.12, 0.14)),
            BackgroundColor(Color::srgb(0.06, 0.07, 0.09)),
            Visibility::Hidden,
            StateScoped(AppState::Flight),
            Racine,
        ))
        .with_children(|r| {
            r.spawn((
                Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), ..default() },
                Text::new(""),
                police(13.0),
                TextColor(Color::srgb(0.95, 0.95, 0.80)),
                Titre,
            ));
            r.spawn((
                Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)), ..default() },
                Text::new(""),
                police(14.0),
                TextColor(Color::srgb(0.85, 1.0, 0.85)),
                Guidage,
            ));
            // Plaque ILS, avec l'avion reporté sur la vue en plan.
            r.spawn((Node { width: Val::Px(W_PLAQUE), height: Val::Px(H_PLAQUE), ..default() }, ImageNode::new(cartes.ils.clone())))
                .with_children(|c| {
                    c.spawn((
                        Node { position_type: PositionType::Absolute, ..default() },
                        Text::new("✈"),
                        police(20.0),
                        TextColor(Color::srgb(0.90, 0.10, 0.60)),
                        Avion,
                    ));
                });
        });
}

fn touche(mut ev: EventReader<SimCommand>, mut c: ResMut<CarteApproche>) {
    for e in ev.read() {
        if *e == SimCommand::CarteApproche {
            c.mode = c.mode.suivant();
        }
    }
}

/// Flèche (8 directions) pour une route en degrés (nord vrai).
fn fleche(route: f32) -> &'static str {
    ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][(((route + 22.5).rem_euclid(360.0)) / 45.0) as usize % 8]
}

/// Condition d'affichage automatique : proche de Maya-Maya et en rapprochement.
fn condition_auto(sim: &Sim) -> bool {
    if sim.0.telemetry.on_ground {
        return false;
    }
    let s = &sim.0.state;
    let pos = s.position_arr();
    let app = approach05(pos[0], pos[1], s.altitude());
    let agl_ft = (s.altitude() - field_elev()) * FT_PAR_M;
    let a_portee = app.to_td < 46_000.0 && app.to_td > -2_000.0 && app.lat.abs() < 9_000.0 && agl_ft < 6_000.0;
    // Vitesse projetée le long de l'axe, positive vers le seuil 23 (= on atterrit en 05).
    let v = s.velocity;
    let (va, _) = aerodrome::ned_dir_to_rwy(v.x, v.y);
    let rapproche = va > 10.0;
    let en_finale = app.to_td < 11_000.0 && app.lat.abs() < 1_500.0;
    a_portee && (rapproche || en_finale)
}

#[allow(clippy::type_complexity)]
fn maj(
    carte: Res<CarteApproche>,
    sim: Res<Sim>,
    piste: Res<crate::aerodrome::Piste>,
    mut racine: Query<&mut Visibility, (With<Racine>, Without<Avion>)>,
    mut titre: Query<&mut Text, (With<Titre>, Without<Guidage>, Without<Avion>)>,
    mut guidage: Query<(&mut Text, &mut TextColor), (With<Guidage>, Without<Titre>, Without<Avion>)>,
    mut avion: Query<(&mut Node, &mut Text, &mut Visibility), (With<Avion>, Without<Racine>, Without<Titre>, Without<Guidage>)>,
) {
    // `ACADEMIE_CARTE_APPROCHE=1` : plaque ouverte d'office (captures de test).
    let visible = std::env::var("ACADEMIE_CARTE_APPROCHE").is_ok() || match carte.mode {
        Mode::Eteinte => false,
        Mode::Forcee => true,
        // La plaque est celle de l'ILS 05 : en service 23 (approche à vue),
        // elle ne s'ouvre plus d'elle-même (touche A pour la forcer).
        Mode::Auto => *piste == crate::aerodrome::Piste::P05 && condition_auto(&sim),
    };
    for mut v in &mut racine {
        v.set_if_neq(if visible { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !visible {
        return;
    }

    let s = &sim.0.state;
    let pos = s.position_arr();
    let app = approach05(pos[0], pos[1], s.altitude());

    // Avion reporté sur la vue en plan de la plaque.
    let (frac, dedans) = crate::ils::plan_pos_frac(pos[0], pos[1]);
    let v = s.velocity;
    let trk = v.y.atan2(v.x).to_degrees();
    let gs_kt = v.x.hypot(v.y) * 1.943_84;
    for (mut n, mut t, mut vis) in &mut avion {
        vis.set_if_neq(if dedans { Visibility::Inherited } else { Visibility::Hidden });
        if dedans {
            n.left = Val::Px(frac.x * W_PLAQUE - 10.0);
            n.top = Val::Px(frac.y * H_PLAQUE - 12.0);
            let f = if gs_kt > 5.0 { fleche(trk) } else { "✈" };
            if t.0 != f {
                t.0 = f.into();
            }
        }
    }

    // Guidage : distance au seuil, écart au localizer, écart au plan de descente.
    let to_thr = app.to_td - aerodrome::AIM_FROM_THR;
    let d_nm = to_thr / M_PAR_NM;
    let dme = if d_nm > 0.05 { format!("D {d_nm:.1} NM au seuil") } else { format!("au seuil {}", aerodrome::Piste::P05.numero()) };
    let loc = if app.lat.abs() < 40.0 {
        "LOC : dans l'axe".into()
    } else if app.lat > 0.0 {
        format!("LOC : {:.0} m à droite → virer à gauche", app.lat)
    } else {
        format!("LOC : {:.0} m à gauche → virer à droite", -app.lat)
    };
    let alt_ft = sim.0.indicated_altitude() * FT_PAR_M;
    let (gs, haut) = if d_nm > 0.1 && d_nm < 13.0 {
        let plan = crate::ils::altitude_glide_ft(d_nm);
        let diff = alt_ft - plan;
        if diff.abs() < 60.0 {
            (format!("GS : sur le plan ({:.1}°)", crate::aerodrome::GS_DEG), 0.0)
        } else if diff > 0.0 {
            (format!("GS : {:.0} ft au-dessus du plan", diff), diff)
        } else {
            (format!("GS : {:.0} ft en dessous du plan", -diff), diff)
        }
    } else {
        (format!("pente vue {:.1}°", app.slope_deg), 0.0)
    };

    let aligne = app.lat.abs() < 150.0 && (trk - 50.0).abs() < 25.0;
    let col = if haut < -80.0 || (!aligne && d_nm < 6.0 && d_nm > 0.0) {
        Color::srgb(1.0, 0.55, 0.40)
    } else {
        Color::srgb(0.85, 1.0, 0.85)
    };
    for mut t in &mut titre {
        let r = crate::region::r();
        let s = format!("APPROCHE ILS Z RWY {} — {} {} [{}]  (touche A)", crate::aerodrome::Piste::P05.numero(), r.oaci, r.terrain, carte.mode.label());
        if t.0 != s {
            t.0 = s;
        }
    }
    for (mut t, mut c) in &mut guidage {
        let s = format!("{dme}   ·   {loc}\n{gs}");
        if t.0 != s {
            t.0 = s;
        }
        c.0 = col;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_en_finale_pas_au_sol() {
        // En finale piste 05, 4 km du seuil, 250 m sol, 50 m/s : la carte s'affiche.
        let s = Sim(fdm::Simulation::new(crate::fleet::aircraft("C172"), crate::aerodrome::final_approach_state(4000.0, 250.0, 50.0)));
        assert!(condition_auto(&s));
    }

    #[test]
    fn pas_auto_loin() {
        // Très loin (40 km à l'ouest, en palier haut) : pas d'affichage auto.
        let mut st = fdm::State::level_flight(field_elev() + 2500.0, 50.0);
        let (n, e) = crate::region::geo_to_local(-4.25, 14.90);
        st.position.x = n;
        st.position.y = e;
        let s = Sim(fdm::Simulation::new(crate::fleet::aircraft("C172"), st));
        assert!(!condition_auto(&s));
    }

    #[test]
    fn fleche_directions() {
        assert_eq!(fleche(50.0), "↗");
        assert_eq!(fleche(230.0), "↙");
    }
}
