//! Générique de démarrage (GAME_DESIGN §3.1) : logo, cinématique à
//! Maya-Maya au lever du soleil (`cinematique.rs` : décollages et
//! atterrissages sur la 05), puis l'écran-titre avec « Se connecter », « Créer un
//! compte », « Jouer hors ligne », la version du jeu et l'état des données
//! locales.
//!
//! Toute touche ou un clic passe la cinématique (le décor continue de vivre
//! derrière le menu). `ACADEMIE_PAGE=accueil` démarre directement sur le
//! portail ; `ACADEMIE_GENERIQUE_T=s` fige le temps du générique (captures).

use bevy::prelude::*;

use crate::pages::{AppState, UiFonts};

pub(crate) struct GeneriquePlugin;

impl Plugin for GeneriquePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Generique>()
            .add_systems(OnEnter(AppState::Generique), entrer)
            .add_systems(
                Update,
                (horloge, passer, actions, fondus, chargement, pause_avion)
                    .chain()
                    .run_if(in_state(AppState::Generique)),
            );
    }
}

/// Le décor 3D (chunks de la ville, arbres, trafic) vit en vol, pendant le
/// générique et derrière le tableau de bord.
pub(crate) fn scene_3d(state: Res<State<AppState>>) -> bool {
    *state.get() == AppState::Flight || crate::cinematique::fond_video(*state.get())
}

/// L'avion attend au seuil tant que le logo est affiché.
fn pause_avion(g: Res<Generique>, mut c: ResMut<crate::cinematique::Cinematique>) {
    c.en_pause = g.t < AVION_T0;
}

// ---------------------------------------------------------------------------
// Chronologie (s depuis le lancement).
// ---------------------------------------------------------------------------
/// Logo du studio : apparition, disparition.
const LOGO_IN: (f32, f32) = (0.3, 1.3);
const LOGO_OUT: (f32, f32) = (2.7, 3.4);
/// Le noir se lève sur la scène 3D.
const VOILE_OUT: (f32, f32) = (3.2, 4.8);
/// Titre puis boutons.
const TITRE_IN: (f32, f32) = (6.5, 8.0);
const MENU_IN: (f32, f32) = (8.0, 9.0);
/// Où « passer » amène le temps.
const SAUT: f32 = 7.2;
/// L'avion part quand le noir se lève.
const AVION_T0: f32 = 3.2;

#[derive(Resource, Default)]
pub(crate) struct Generique {
    t: f32,
}

#[derive(Component)]
struct Fondu {
    entree: Option<(f32, f32)>,
    sortie: Option<(f32, f32)>,
    max: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Bouton {
    Connexion,
    Compte,
    HorsLigne,
}

#[derive(Component)]
struct Chargement;

fn rampe(t: f32, (a, b): (f32, f32)) -> f32 {
    crate::world::smoothstep(a, b, t)
}

fn alpha(f: &Fondu, t: f32) -> f32 {
    let a = f.entree.map_or(1.0, |e| rampe(t, e));
    let b = f.sortie.map_or(1.0, |s| 1.0 - rampe(t, s));
    a * b * f.max
}

// ---------------------------------------------------------------------------
// Entrée / sortie.
// ---------------------------------------------------------------------------
fn entrer(mut commands: Commands, fonts: Res<UiFonts>, mut g: ResMut<Generique>) {
    *g = Generique::default();
    if let Some(t) = std::env::var("ACADEMIE_GENERIQUE_T").ok().and_then(|v| v.parse().ok()) {
        g.t = t;
    }

    let f = &*fonts;
    let tf = |s: f32| TextFont { font: f.ui.clone(), font_size: s, ..default() };
    let plein = || Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        top: Val::Px(0.0),
        bottom: Val::Px(0.0),
        ..default()
    };
    let blanc = Color::srgb(0.97, 0.98, 1.0);
    let ciel = Color::srgb(0.22, 0.74, 0.97);
    let gris = Color::srgb(0.70, 0.75, 0.82);

    commands
        .spawn((plein(), StateScoped(AppState::Generique)))
        .with_children(|r| {
            // Bandes « cinéma » haut et bas.
            for haut in [true, false] {
                let mut n = Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), height: Val::Percent(9.0), ..default() };
                if haut {
                    n.top = Val::Px(0.0);
                } else {
                    n.bottom = Val::Px(0.0);
                }
                r.spawn((n, BackgroundColor(Color::BLACK)));
            }

            // Titre + boutons, à gauche (la scène reste visible à droite).
            r.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(6.0),
                top: Val::Percent(22.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|c| {
                let texte = |c: &mut ChildBuilder, s: &str, taille: f32, col: Color, quand: (f32, f32)| {
                    c.spawn((Text::new(s), tf(taille), TextColor(col.with_alpha(0.0)), Fondu { entree: Some(quand), sortie: None, max: 1.0 }));
                };
                texte(c, "APV FLIGHT ACADEMY", 18.0, ciel, TITRE_IN);
                texte(c, "Académie de", 58.0, blanc, TITRE_IN);
                texte(c, "Pilotage Virtuelle", 58.0, blanc, TITRE_IN);
                texte(c, "Brazzaville · Maya-Maya (FCBB)", 18.0, gris, TITRE_IN);
                c.spawn(Node { height: Val::Px(26.0), ..default() });
                for (b, label, plein_) in [
                    (Bouton::Connexion, "Se connecter", true),
                    (Bouton::Compte, "Créer un compte", false),
                    (Bouton::HorsLigne, "Jouer hors ligne", false),
                ] {
                    let fond = if plein_ { Color::srgb(0.055, 0.60, 0.88) } else { Color::srgba(0.02, 0.04, 0.10, 0.55) };
                    c.spawn((
                        Button,
                        Node {
                            width: Val::Px(300.0),
                            padding: UiRect::axes(Val::Px(22.0), Val::Px(13.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(fond.with_alpha(0.0)),
                        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
                        BorderRadius::all(Val::Px(10.0)),
                        Fondu { entree: Some(MENU_IN), sortie: None, max: fond.alpha() },
                        b,
                    ))
                    .with_children(|t| {
                        t.spawn((Text::new(label), tf(18.0), TextColor(blanc.with_alpha(0.0)), Fondu { entree: Some(MENU_IN), sortie: None, max: 1.0 }));
                    });
                }
                texte(c, "Entrée : se connecter · N : créer un compte · H : hors ligne", 13.0, gris, MENU_IN);
            });

            // Bas d'écran : données locales à gauche, version à droite.
            r.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Percent(6.0), bottom: Val::Percent(3.0), ..default() },
                Text::new("Chargement des données locales…"),
                tf(13.0),
                TextColor(gris.with_alpha(0.0)),
                Fondu { entree: Some(VOILE_OUT), sortie: None, max: 1.0 },
                Chargement,
            ));
            r.spawn((
                Node { position_type: PositionType::Absolute, right: Val::Percent(3.0), bottom: Val::Percent(3.0), ..default() },
                Text::new(format!("version {}", env!("CARGO_PKG_VERSION"))),
                tf(13.0),
                TextColor(gris.with_alpha(0.0)),
                Fondu { entree: Some(VOILE_OUT), sortie: None, max: 1.0 },
            ));

            // Noir d'ouverture, avec le logo du studio.
            r.spawn((
                plein(),
                BackgroundColor(Color::BLACK),
                Fondu { entree: None, sortie: Some(VOILE_OUT), max: 1.0 },
            ))
            .with_children(|v| {
                v.spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    ..default()
                })
                .with_children(|l| {
                    l.spawn((
                        Node { width: Val::Px(96.0), height: Val::Px(96.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                        BackgroundColor(Color::srgba(0.055, 0.60, 0.88, 0.0)),
                        BorderRadius::all(Val::Px(24.0)),
                        Fondu { entree: Some(LOGO_IN), sortie: Some(LOGO_OUT), max: 1.0 },
                    ))
                    .with_children(|b| {
                        b.spawn((Text::new("APV"), tf(34.0), TextColor(blanc.with_alpha(0.0)), Fondu { entree: Some(LOGO_IN), sortie: Some(LOGO_OUT), max: 1.0 }));
                    });
                    l.spawn((Text::new("APV FLIGHT ACADEMY"), tf(24.0), TextColor(blanc.with_alpha(0.0)), Fondu { entree: Some(LOGO_IN), sortie: Some(LOGO_OUT), max: 1.0 }));
                    l.spawn((Text::new("présente"), tf(15.0), TextColor(gris.with_alpha(0.0)), Fondu { entree: Some(LOGO_IN), sortie: Some(LOGO_OUT), max: 1.0 }));
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Temps, saut de la cinématique, boutons.
// ---------------------------------------------------------------------------
fn horloge(time: Res<Time>, mut g: ResMut<Generique>) {
    if std::env::var("ACADEMIE_GENERIQUE_T").is_err() {
        g.t += time.delta_secs();
    }
}

fn passer(keys: Res<ButtonInput<KeyCode>>, souris: Res<ButtonInput<MouseButton>>, mut g: ResMut<Generique>) {
    if g.t < SAUT && (keys.get_just_pressed().next().is_some() || souris.just_pressed(MouseButton::Left)) {
        // L'avion garde son propre temps : on saute le logo, pas son roulage.
        g.t = SAUT;
    }
}

#[allow(clippy::type_complexity)]
fn actions(
    g: Res<Generique>,
    keys: Res<ButtonInput<KeyCode>>,
    mut boutons: Query<(&Interaction, &Bouton, &mut BorderColor), Changed<Interaction>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let pret = g.t >= MENU_IN.0;
    for (i, b, mut bord) in &mut boutons {
        bord.0 = if *i == Interaction::Hovered && pret { Color::srgba(1.0, 1.0, 1.0, 0.7) } else { Color::srgba(1.0, 1.0, 1.0, 0.0) };
        if *i == Interaction::Pressed && pret {
            next.set(cible(*b));
        }
    }
    if !pret {
        return;
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        next.set(cible(Bouton::Connexion));
    } else if keys.just_pressed(KeyCode::KeyN) {
        next.set(cible(Bouton::Compte));
    } else if keys.just_pressed(KeyCode::KeyH) {
        next.set(cible(Bouton::HorsLigne));
    }
}

fn cible(b: Bouton) -> AppState {
    match b {
        Bouton::Connexion => AppState::Login,
        Bouton::Compte => AppState::Register,
        // Profil local : la carrière est sauvegardée sur ce PC.
        Bouton::HorsLigne => AppState::MainMenu,
    }
}

#[allow(clippy::type_complexity)]
fn fondus(g: Res<Generique>, mut q: Query<(&Fondu, Option<&mut TextColor>, Option<&mut BackgroundColor>, Has<Text>)>) {
    for (f, tc, bg, est_texte) in &mut q {
        let a = alpha(f, g.t);
        if let Some(mut c) = tc {
            if (c.0.alpha() - a).abs() > 1e-3 {
                c.0.set_alpha(a);
            }
        }
        // Un texte a aussi un fond (transparent) : on n'y touche pas.
        if let Some(mut c) = bg.filter(|_| !est_texte) {
            if (c.0.alpha() - a).abs() > 1e-3 {
                c.0.set_alpha(a);
            }
        }
    }
}

fn chargement(g: Res<Generique>, backend: Res<crate::net::Backend>, mut q: Query<&mut Text, With<Chargement>>, mut fait: Local<bool>) {
    if *fait || g.t < 5.5 {
        return;
    }
    *fait = true;
    let lecons = crate::pages::formation_lessons(&backend).len();
    let aerodromes = crate::atlas::donnees().aerodromes.len();
    for mut t in &mut q {
        t.0 = format!("Données locales prêtes · {lecons} leçons · {aerodromes} aérodromes d'Afrique centrale · carrière sur ce PC");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fondus_dans_l_ordre() {
        let logo = Fondu { entree: Some(LOGO_IN), sortie: Some(LOGO_OUT), max: 1.0 };
        assert_eq!(alpha(&logo, 0.0), 0.0);
        assert!(alpha(&logo, 2.0) > 0.99);
        assert_eq!(alpha(&logo, 4.0), 0.0);
        let voile = Fondu { entree: None, sortie: Some(VOILE_OUT), max: 1.0 };
        assert_eq!(alpha(&voile, 1.0), 1.0);
        assert_eq!(alpha(&voile, 6.0), 0.0);
        // Le saut arrive après le logo et avant que les boutons répondent.
        assert!(SAUT > LOGO_OUT.1 && SAUT < MENU_IN.0);
        assert_eq!(cible(Bouton::HorsLigne), AppState::MainMenu);
    }
}
