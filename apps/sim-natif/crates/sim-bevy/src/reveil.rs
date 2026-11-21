//! Séquence « réveil » (GAME_DESIGN §5.1, version « côté vol ») : à la
//! première arrivée sur le tableau de bord de la session, le pilote ouvre les
//! yeux (paupières qui clignent sur la cinématique de Maya-Maya), puis regarde
//! son téléphone : heure de Brazzaville, météo du terrain (METAR) et planning
//! du jour (cours à suivre, vol encadré suivant). « C'est parti » (ou Entrée,
//! Espace, un clic) découvre le tableau de bord.
//!
//! Le trajet à pied ou en voiture (`trajet.rs`) reste mis de côté : on garde
//! le côté vol. Dev : `ACADEMIE_REVEIL=1` force la séquence (même avec
//! `ACADEMIE_PAGE`), `ACADEMIE_SANS_REVEIL=1` la retire, `ACADEMIE_REVEIL_T=s`
//! fige son temps (captures).

use bevy::prelude::*;

use crate::career::{civil_from_days, Career};
use crate::pages::{AppState, UiFonts};

pub(crate) struct ReveilPlugin;

impl Plugin for ReveilPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Reveil>()
            .add_systems(OnEnter(AppState::MainMenu), entrer)
            .add_systems(Update, (horloge, paupieres, telephone, fermer).chain().before(crate::tableau::mode_cinema).run_if(in_state(AppState::MainMenu)));
    }
}

/// Paupières : ouverture partielle, clignement, ouverture complète.
const OUVRE_1: (f32, f32) = (0.6, 1.4);
const FERME: (f32, f32) = (1.7, 2.0);
const OUVRE_2: (f32, f32) = (2.3, 3.4);
/// Le téléphone monte, puis le bouton répond.
const TEL_IN: (f32, f32) = (3.6, 4.4);
/// Fondu de sortie (après le choix).
const SORTIE: f32 = 0.6;

#[derive(Resource, Default)]
pub(crate) struct Reveil {
    /// Déjà joué pendant cette session.
    fait: bool,
    actif: bool,
    t: f32,
    /// Temps écoulé depuis « C'est parti » (`None` = pas encore).
    sortie: Option<f32>,
}

#[derive(Component)]
struct RacineReveil;
#[derive(Component)]
struct Paupiere;
#[derive(Component)]
struct Voile;
#[derive(Component)]
struct Telephone;
#[derive(Component)]
struct Partir;

fn rampe(t: f32, (a, b): (f32, f32)) -> f32 {
    crate::world::smoothstep(a, b, t)
}

/// Ouverture des yeux (0 fermés, 1 grands ouverts) au temps `t`.
fn ouverture(t: f32) -> f32 {
    let premier = 0.35 * rampe(t, OUVRE_1);
    let clin = 1.0 - rampe(t, FERME);
    let second = rampe(t, OUVRE_2);
    (premier * clin).max(second)
}

/// Heure et minute de Brazzaville (UTC+1, pas d'heure d'été) et jour (epoch).
fn heure_brazzaville() -> (i64, u32, u32) {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + 3_600;
    (s.div_euclid(86_400), (s.rem_euclid(86_400) / 3_600) as u32, (s.rem_euclid(3_600) / 60) as u32)
}

const JOURS: [&str; 7] = ["jeudi", "vendredi", "samedi", "dimanche", "lundi", "mardi", "mercredi"];
const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

/// Planning du jour : leçons à réussir avant le vol suivant, puis ce vol.
fn planning(career: &Career, lecons: &[crate::net::LessonDto]) -> Vec<(String, String)> {
    let titre = |code: &str| lecons.iter().find(|l| l.code == code).map(|l| l.title.clone()).unwrap_or_else(|| code.to_string());
    let missions = crate::career::missions();
    let Some(m) = missions.iter().find(|m| !career.has_completed(&m.id)) else {
        return vec![("Vol libre".into(), "Programme terminé : choisis ta destination.".into())];
    };
    let mut out: Vec<(String, String)> = m
        .cours
        .iter()
        .filter(|c| crate::pages::quiz_len(c) > 0 && !career.quiz_passed(c))
        .take(2)
        .map(|c| ("Cours en salle".to_string(), titre(c)))
        .collect();
    out.push(("Vol encadré".into(), format!("{} · {}", m.phase, m.title)));
    out
}

/// Météo du terrain en une ligne (METAR reçu), sinon `None`.
fn meteo(recu: &crate::metar::MetarRecu) -> Option<String> {
    let m = recu.0.lock().ok()?.clone()?;
    let vent = match m.vent_dir {
        _ if m.vent_kt < 1.0 => "vent calme".to_string(),
        Some(d) => format!("vent {:03.0}° {:.0} kt", d, m.vent_kt),
        None => format!("vent variable {:.0} kt", m.vent_kt),
    };
    let temp = m.temp_c.map(|t| format!("{t:.0} °C · ")).unwrap_or_default();
    let ciel = if m.phenomenes.iter().any(|p| p.contains("TS")) {
        " · orages"
    } else if m.phenomenes.iter().any(|p| p.contains("RA")) {
        " · pluie"
    } else {
        ""
    };
    Some(format!("Maya-Maya · {temp}{vent}{ciel}"))
}

fn doit_jouer(r: &Reveil) -> bool {
    if r.fait || std::env::var("ACADEMIE_SANS_REVEIL").is_ok() {
        return false;
    }
    std::env::var("ACADEMIE_REVEIL").is_ok() || std::env::var("ACADEMIE_PAGE").is_err()
}

fn entrer(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    career: Res<Career>,
    backend: Res<crate::net::Backend>,
    recu: Res<crate::metar::MetarRecu>,
    mut r: ResMut<Reveil>,
) {
    if !doit_jouer(&r) {
        return;
    }
    *r = Reveil { fait: true, actif: true, t: std::env::var("ACADEMIE_REVEIL_T").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0), sortie: None };
    let tf = |s: f32| TextFont { font: fonts.ui.clone(), font_size: s, ..default() };
    let blanc = Color::srgb(0.97, 0.98, 1.0);
    let gris = Color::srgb(0.62, 0.66, 0.74);
    let or = Color::srgb(0.93, 0.75, 0.35);
    let (jour, h, mi) = heure_brazzaville();
    let (_, mois, j) = civil_from_days(jour);
    let date = format!("{} {j} {}", JOURS[jour.rem_euclid(7) as usize], MOIS[(mois as usize).clamp(1, 12) - 1]);
    let lecons = crate::pages::formation_lessons(&backend);
    let plan = planning(&career, &lecons);
    let meteo = meteo(&recu).unwrap_or_else(|| "Maya-Maya · météo à consulter avant le vol".into());

    commands
        .spawn((
            RacineReveil,
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), ..default() },
            GlobalZIndex(100),
            StateScoped(AppState::MainMenu),
            Interaction::None,
        ))
        .with_children(|c| {
            // Brume chaude du réveil, puis la vue s'éclaircit.
            c.spawn((
                Voile,
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), ..default() },
                BackgroundColor(Color::srgba(0.10, 0.07, 0.05, 0.85)),
            ));
            for haut in [true, false] {
                let mut n = Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), height: Val::Percent(51.0), ..default() };
                if haut {
                    n.top = Val::Px(0.0);
                } else {
                    n.bottom = Val::Px(0.0);
                }
                c.spawn((Paupiere, n, BackgroundColor(Color::BLACK)));
            }
            // Le téléphone, en bas à droite (il monte depuis le bas de l'écran).
            c.spawn((
                Telephone,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Percent(8.0),
                    bottom: Val::Px(-700.0),
                    width: Val::Px(340.0),
                    height: Val::Px(620.0),
                    padding: UiRect::axes(Val::Px(26.0), Val::Px(30.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    border: UiRect::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.07, 0.14, 0.96)),
                BorderColor(Color::srgb(0.16, 0.18, 0.22)),
                BorderRadius::all(Val::Px(42.0)),
            ))
            .with_children(|t| {
                t.spawn((Text::new(format!("{h:02}:{mi:02}")), tf(64.0), TextColor(blanc)));
                t.spawn((Text::new(date), tf(17.0), TextColor(gris)));
                t.spawn((Text::new(meteo), tf(14.0), TextColor(Color::srgb(0.55, 0.80, 0.98))));
                t.spawn(Node { height: Val::Px(14.0), ..default() });
                t.spawn((Text::new("AUJOURD'HUI À L'ACADÉMIE"), tf(13.0), TextColor(or)));
                for (quoi, titre) in &plan {
                    t.spawn((
                        Node { flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(12.0)), row_gap: Val::Px(3.0), ..default() },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.07)),
                        BorderRadius::all(Val::Px(14.0)),
                    ))
                    .with_children(|k| {
                        k.spawn((Text::new(quoi.clone()), tf(12.0), TextColor(gris)));
                        k.spawn((Text::new(titre.clone()), tf(16.0), TextColor(blanc)));
                    });
                }
                t.spawn(Node { flex_grow: 1.0, ..default() });
                t.spawn((
                    Partir,
                    Button,
                    Node { height: Val::Px(52.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    BackgroundColor(or),
                    BorderRadius::all(Val::Px(26.0)),
                ))
                .with_children(|b| {
                    b.spawn((Text::new("C'est parti"), tf(18.0), TextColor(Color::srgb(0.05, 0.08, 0.16))));
                });
            });
        });
}

fn horloge(time: Res<Time>, mut r: ResMut<Reveil>, mut cinema: ResMut<crate::tableau::ModeCinema>) {
    if !r.actif {
        return;
    }
    // Les cartes du tableau de bord attendent la fin du réveil (seule la
    // scène et le téléphone sont visibles).
    let cache = r.sortie.is_none();
    if cinema.0 != cache {
        cinema.0 = cache;
    }
    if std::env::var("ACADEMIE_REVEIL_T").is_err() {
        r.t += time.delta_secs();
    }
    if let Some(s) = r.sortie.as_mut() {
        *s += time.delta_secs();
    }
}

fn paupieres(r: Res<Reveil>, mut q: Query<&mut Node, With<Paupiere>>, mut voile: Query<&mut BackgroundColor, With<Voile>>) {
    if !r.actif {
        return;
    }
    let o = ouverture(r.t);
    for mut n in &mut q {
        let h = Val::Percent(51.0 * (1.0 - o));
        if n.height != h {
            n.height = h;
        }
    }
    let flou = 0.85 * (1.0 - rampe(r.t, (2.3, 4.5))) + 0.25 * rampe(r.t, TEL_IN);
    let sortie = r.sortie.map_or(1.0, |s| 1.0 - (s / SORTIE).clamp(0.0, 1.0));
    for mut c in &mut voile {
        c.0.set_alpha(flou * sortie);
    }
}

fn telephone(r: Res<Reveil>, mut q: Query<&mut Node, With<Telephone>>) {
    if !r.actif {
        return;
    }
    let monte = rampe(r.t, TEL_IN);
    let descend = r.sortie.map_or(0.0, |s| (s / SORTIE).clamp(0.0, 1.0));
    let y = -700.0 + (700.0 + 60.0) * monte - 760.0 * descend * descend;
    for mut n in &mut q {
        n.bottom = Val::Px(y);
    }
}

fn fermer(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    souris: Res<ButtonInput<MouseButton>>,
    bouton: Query<&Interaction, (With<Partir>, Changed<Interaction>)>,
    racine: Query<Entity, With<RacineReveil>>,
    mut r: ResMut<Reveil>,
) {
    if !r.actif {
        return;
    }
    if let Some(s) = r.sortie {
        if s >= SORTIE {
            r.actif = false;
            for e in &racine {
                commands.entity(e).despawn_recursive();
            }
        }
        return;
    }
    let touche = keys.get_just_pressed().next().is_some() || souris.just_pressed(MouseButton::Left);
    if r.t < TEL_IN.1 {
        // Avant le téléphone : une touche saute le réveil jusqu'à lui.
        if touche && r.t > 0.3 {
            r.t = TEL_IN.1;
        }
        return;
    }
    let clic = bouton.iter().any(|i| *i == Interaction::Pressed);
    if clic || keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) || keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Escape) {
        r.sortie = Some(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yeux_qui_s_ouvrent() {
        assert_eq!(ouverture(0.0), 0.0);
        assert!((ouverture(1.5) - 0.35).abs() < 0.01);
        assert!(ouverture(2.1) < 0.05, "clignement");
        assert!(ouverture(4.0) > 0.99);
        assert!(TEL_IN.0 > OUVRE_2.1);
    }

    #[test]
    fn date_de_brazzaville() {
        // Le 1er janvier 1970 était un jeudi.
        assert_eq!(JOURS[0], "jeudi");
        let (j, h, m) = heure_brazzaville();
        assert!(j > 20_000 && h < 24 && m < 60);
    }

    #[test]
    fn planning_finit_par_un_vol() {
        let c = Career::default();
        let p = planning(&c, &crate::pages::fallback_lessons());
        assert_eq!(p.last().unwrap().0, "Vol encadré");
    }
}
