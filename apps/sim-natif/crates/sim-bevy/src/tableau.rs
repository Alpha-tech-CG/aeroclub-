//! Tableau de bord « vitrine » : la cinématique de Maya-Maya (décollages et
//! atterrissages, `cinematique.rs`) occupe tout le fond, les informations du
//! pilote flottent par-dessus en cartes claires, et le pilote lui-même, en
//! uniforme, se tient au premier plan à droite (`personnage.rs`).
//!
//! Palette : bleu marine, blanc et or. Cotes en px logiques (page à
//! l'échelle 0,8, voir `dashboard::shell_ui_scale`).

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::career::{civil_from_days, today_epoch_day, Career};
use crate::dashboard::{dyn_text, icon, text, DashAction, DashArt, Dyn, Fonts, Hover, LevelFill, SearchBox, SearchClair, SearchResults, SearchText, GOLD, GOLD_HOVER, PAGE};
use crate::net;
use crate::pages::AppState;

// ---------------------------------------------------------------------------
// Palette claire (cartes) — le marine et l'or viennent de `dashboard`.
// ---------------------------------------------------------------------------
pub(crate) const CLAIR: Color = Color::srgb(0.957, 0.962, 0.972);
pub(crate) const PUCE: Color = Color::srgb(0.878, 0.894, 0.925);
pub(crate) const ENCRE: Color = Color::srgb(0.043, 0.090, 0.188);
pub(crate) const GRIS: Color = Color::srgb(0.43, 0.47, 0.56);
const MARINE_CARTE: Color = Color::srgb(0.055, 0.105, 0.215);
const BLANC: Color = Color::srgb(0.98, 0.985, 0.995);

/// Mode cinéma : les cartes s'effacent, il ne reste que la vidéo.
#[derive(Resource, Default)]
pub(crate) struct ModeCinema(pub(crate) bool);

/// Tout ce qui s'efface en mode cinéma.
#[derive(Component)]
pub(crate) struct CartesTableau;

pub(crate) struct TableauPlugin;

impl Plugin for TableauPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModeCinema>()
            .add_systems(OnEnter(AppState::MainMenu), |mut m: ResMut<ModeCinema>| m.0 = false)
            .add_systems(Update, mode_cinema.run_if(in_state(AppState::MainMenu)));
    }
}

pub(crate) fn mode_cinema(
    keys: Res<ButtonInput<KeyCode>>,
    souris: Res<ButtonInput<MouseButton>>,
    mut mode: ResMut<ModeCinema>,
    mut q: Query<&mut Visibility, With<CartesTableau>>,
    mut entre: Local<bool>,
) {
    // Sortie du mode cinéma : n'importe quelle touche ou un clic (pas celui qui l'a ouvert).
    if mode.0 && *entre && (keys.get_just_pressed().next().is_some() || souris.just_pressed(MouseButton::Left)) {
        mode.0 = false;
    }
    *entre = mode.0;
    let v = if mode.0 { Visibility::Hidden } else { Visibility::Inherited };
    for mut vis in &mut q {
        vis.set_if_neq(v);
    }
}

// ---------------------------------------------------------------------------
// Briques.
// ---------------------------------------------------------------------------
fn place(left: Option<f32>, top: Option<f32>, right: Option<f32>, bottom: Option<f32>) -> Node {
    let px = |v: Option<f32>| v.map(Val::Px).unwrap_or(Val::Auto);
    Node { position_type: PositionType::Absolute, left: px(left), top: px(top), right: px(right), bottom: px(bottom), ..default() }
}

/// Carte claire arrondie.
fn carte(node: Node) -> (Node, BackgroundColor, BorderRadius) {
    (node, BackgroundColor(CLAIR.with_alpha(0.95)), BorderRadius::all(Val::Px(28.0)))
}

/// Pastille ronde avec une icône.
fn puce(p: &mut ChildBuilder, img: Handle<Image>, taille: f32, fond: Color, teinte: Color) {
    p.spawn((
        Node {
            width: Val::Px(taille),
            height: Val::Px(taille),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(fond),
        BorderRadius::MAX,
    ))
    .with_children(|c| icon(c, img, taille * 0.46, teinte));
}

/// Onglet en pilule (or = actif).
fn onglet(p: &mut ChildBuilder, f: &Fonts, label: &str, actif: bool) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(22.0), Val::Px(9.0)), ..default() },
        BackgroundColor(if actif { GOLD } else { PUCE }),
        BorderRadius::MAX,
    ))
    .with_children(|o| text(o, label, f.b(17.0), if actif { ENCRE } else { GRIS }));
}

/// Petite carte de chiffre (icône, libellé, valeur).
fn chiffre(p: &mut ChildBuilder, f: &Fonts, img: Handle<Image>, label: &str, d: Dyn) {
    p.spawn(carte(Node {
        width: Val::Px(300.0),
        height: Val::Px(126.0),
        align_items: AlignItems::Center,
        column_gap: Val::Px(18.0),
        padding: UiRect::horizontal(Val::Px(22.0)),
        ..default()
    }))
    .with_children(|c| {
        puce(c, img, 68.0, PUCE, ENCRE);
        c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|t| {
            text(t, label, f.r(17.0), GRIS);
            dyn_text(t, d, f.b(38.0), ENCRE);
        });
    });
}

/// Tuile cliquable de la grande carte.
fn tuile(p: &mut ChildBuilder, f: &Fonts, img: Handle<Image>, titre: &str, sous: Option<&str>, sous_dyn: Option<Dyn>, action: DashAction, doree: bool) {
    let (base, survol) = if doree { (GOLD, GOLD_HOVER) } else { (PUCE, Color::srgb(0.83, 0.85, 0.90)) };
    p.spawn((
        Button,
        Node {
            width: Val::Px(236.0),
            height: Val::Px(110.0),
            align_items: AlignItems::Center,
            column_gap: Val::Px(14.0),
            padding: UiRect::horizontal(Val::Px(16.0)),
            ..default()
        },
        BackgroundColor(base),
        BorderRadius::all(Val::Px(20.0)),
        Hover { base, hover: survol },
        action,
    ))
    .with_children(|t| {
        puce(t, img, 56.0, if doree { ENCRE } else { BLANC }, if doree { GOLD } else { ENCRE });
        t.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|c| {
            text(c, titre, f.b(20.0), ENCRE);
            if let Some(s) = sous {
                text(c, s, f.r(16.0), if doree { ENCRE } else { GRIS });
            }
            if let Some(d) = sous_dyn {
                dyn_text(c, d, f.r(16.0), GRIS);
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Page.
// ---------------------------------------------------------------------------
pub(crate) struct Donnees {
    pub(crate) competences: [f32; 5],
    pub(crate) lecons: usize,
    pub(crate) anneaux: [Handle<Image>; 3],
    pub(crate) anneaux_pct: [u32; 3],
    pub(crate) courbe: Handle<Image>,
    pub(crate) record: Option<(f32, f32, u32)>,
    pub(crate) jours: Vec<String>,
    pub(crate) degrade_haut: Handle<Image>,
    pub(crate) degrade_bas: Handle<Image>,
}

pub(crate) fn contenu(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, portrait: Handle<Image>, d: &Donnees) {
    // Voiles dégradés en haut et en bas : les textes blancs restent lisibles sur le ciel.
    c.spawn((
        Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), height: Val::Px(320.0), ..default() },
        ImageNode::new(d.degrade_haut.clone()),
        CartesTableau,
    ));
    c.spawn((
        Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0), height: Val::Px(460.0), ..default() },
        ImageNode::new(d.degrade_bas.clone()),
        CartesTableau,
    ));

    // --- Titre : la base et ses coordonnées. ---
    c.spawn((CartesTableau, Node {
        position_type: PositionType::Absolute,
        left: Val::Px(56.0),
        top: Val::Px(40.0),
        align_items: AlignItems::Center,
        column_gap: Val::Px(22.0),
        ..default()
    }))
    .with_children(|t| {
        puce(t, art.img("icon_plane"), 72.0, BLANC.with_alpha(0.92), ENCRE);
        text(t, "Maya-Maya", f.b(76.0), BLANC);
        t.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|g| {
            text(g, "FCBB · Brazzaville", f.b(17.0), GOLD);
            text(g, "4.2517° S", f.m(16.0), BLANC);
            text(g, "15.2531° E", f.m(16.0), BLANC);
        });
    });

    // --- En haut à droite : météo et base, mode cinéma. ---
    let (vent_dir, vent_kt) = crate::plan_vol::VENT;
    c.spawn((CartesTableau, Node {
        position_type: PositionType::Absolute,
        right: Val::Px(40.0),
        top: Val::Px(40.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::FlexEnd,
        row_gap: Val::Px(18.0),
        ..default()
    }))
    .with_children(|col| {
        col.spawn(Node { column_gap: Val::Px(18.0), ..default() }).with_children(|r| {
            for (img, label, valeur) in [
                ("icon_sun", "Vent · CAVOK", format!("{vent_dir:03.0}° / {vent_kt:.0} kt")),
                ("icon_globe", "Base", "Brazzaville".to_string()),
            ] {
                r.spawn(carte(Node {
                    height: Val::Px(112.0),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(16.0),
                    padding: UiRect { left: Val::Px(18.0), right: Val::Px(30.0), ..default() },
                    ..default()
                }))
                .with_children(|k| {
                    puce(k, art.img(img), 62.0, PUCE, ENCRE);
                    k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|t| {
                        text(t, label, f.r(16.0), GRIS);
                        text(t, &valeur, f.b(30.0), ENCRE);
                    });
                });
            }
        });
        col.spawn((
            Button,
            Node { padding: UiRect::axes(Val::Px(22.0), Val::Px(11.0)), column_gap: Val::Px(10.0), align_items: AlignItems::Center, ..default() },
            BackgroundColor(BLANC.with_alpha(0.85)),
            BorderRadius::MAX,
            Hover { base: BLANC.with_alpha(0.85), hover: BLANC },
            DashAction::Cinema,
        ))
        .with_children(|b| {
            icon(b, art.img("icon_star"), 20.0, ENCRE);
            text(b, "Mode cinéma", f.b(17.0), ENCRE);
        });
    });

    // --- Chiffres du pilote. ---
    c.spawn((CartesTableau, Node {
        position_type: PositionType::Absolute,
        left: Val::Px(56.0),
        top: Val::Px(172.0),
        column_gap: Val::Px(20.0),
        ..default()
    }))
    .with_children(|r| {
        chiffre(r, f, art.img("icon_plane"), "Heures de vol", Dyn::Hours);
        chiffre(r, f, art.img("icon_award"), "Crédits", Dyn::Credits);
        chiffre(r, f, art.img("icon_user_check"), "Rang", Dyn::Rank);
    });

    // --- Grande carte : avion, progression, activités. ---
    c.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(56.0),
            top: Val::Px(320.0),
            align_items: AlignItems::Center,
            column_gap: Val::Px(26.0),
            padding: UiRect::all(Val::Px(18.0)),
            ..default()
        },
        BackgroundColor(BLANC.with_alpha(0.97)),
        BorderRadius::all(Val::Px(28.0)),
        CartesTableau,
    ))
    .with_children(|k| {
        // Avion du pilote.
        k.spawn((
            Node {
                width: Val::Px(180.0),
                height: Val::Px(232.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(10.0),
                ..default()
            },
            BackgroundColor(ENCRE),
            BorderRadius::all(Val::Px(22.0)),
        ))
        .with_children(|a| {
            icon(a, art.img("icon_plane"), 92.0, GOLD);
            text(a, "Diam's PI 01", f.b(19.0), BLANC);
            text(a, "TN-APV · FCBB", f.m(15.0), Color::srgb(0.66, 0.72, 0.84));
        });
        // Progression.
        k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), width: Val::Px(200.0), ..default() }).with_children(|p| {
            p.spawn((
                Node { padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)), align_self: AlignSelf::FlexStart, ..default() },
                BackgroundColor(GOLD),
                BorderRadius::MAX,
            ))
            .with_children(|b| dyn_text(b, Dyn::Licence, f.b(16.0), ENCRE));
            dyn_text(p, Dyn::LevelPct, f.b(84.0), ENCRE);
            p.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|n| {
                text(n, "du niveau", f.r(18.0), GRIS);
                dyn_text(n, Dyn::Level, f.b(18.0), GRIS);
            });
            // Barre de niveau.
            p.spawn((Node { height: Val::Px(8.0), width: Val::Percent(100.0), ..default() }, BackgroundColor(PUCE), BorderRadius::MAX))
                .with_children(|b| {
                    b.spawn((Node { height: Val::Percent(100.0), width: Val::Percent(0.0), ..default() }, BackgroundColor(GOLD), BorderRadius::MAX, LevelFill));
                });
            dyn_text(p, Dyn::Recency, f.b(15.0), GRIS);
        });
        // Activités (2 × 2).
        k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() }).with_children(|g| {
            let lecons = format!("{} leçons", d.lecons);
            g.spawn(Node { column_gap: Val::Px(12.0), ..default() }).with_children(|r| {
                tuile(r, f, art.img("icon_book"), "Cours", Some(&lecons), None, DashAction::Go(AppState::Formation), false);
                tuile(r, f, art.img("icon_route"), "Vol encadré", None, Some(Dyn::Missions), DashAction::Go(AppState::Mission), false);
            });
            g.spawn(Node { column_gap: Val::Px(12.0), ..default() }).with_children(|r| {
                tuile(r, f, art.img("icon_star"), "Vol libre", Some("PI 01 · Maya-Maya"), None, DashAction::Go(AppState::Selection), false);
                tuile(r, f, art.img("icon_calendar"), "Planifier", Some("un vol"), None, DashAction::Go(AppState::Planner), true);
            });
        });
    });

    // --- Message du jour (à gauche du pilote). ---
    c.spawn((CartesTableau, Node {
        position_type: PositionType::Absolute,
        right: Val::Px(450.0),
        top: Val::Px(360.0),
        width: Val::Px(430.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(22.0),
        ..default()
    }))
    .with_children(|m| {
        text(m, &format!("Conditions idéales pour un tour de piste : vent {vent_dir:03.0}° / {vent_kt:.0} kt, CAVOK."), f.r(34.0), BLANC);
        m.spawn((
            Button,
            Node { padding: UiRect::axes(Val::Px(30.0), Val::Px(15.0)), align_self: AlignSelf::FlexStart, ..default() },
            BackgroundColor(GOLD),
            BorderRadius::MAX,
            Hover { base: GOLD, hover: GOLD_HOVER },
            DashAction::Go(AppState::Mission),
        ))
        .with_children(|b| text(b, "Voir le briefing", f.b(20.0), ENCRE));
    });

    // --- Le pilote, détouré, au premier plan. ---
    c.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(44.0),
            top: Val::Px(232.0),
            width: Val::Px(crate::personnage::PORTRAIT_W as f32 * 0.68),
            height: Val::Px(crate::personnage::PORTRAIT_H as f32 * 0.68),
            ..default()
        },
        ImageNode::new(portrait),
        CartesTableau,
    ));

    // --- Assistant (recherche : leçons, missions, pages). ---
    c.spawn((
        Button,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(40.0),
            top: Val::Px(714.0),
            width: Val::Px(620.0),
            height: Val::Px(72.0),
            align_items: AlignItems::Center,
            column_gap: Val::Px(14.0),
            padding: UiRect { left: Val::Px(12.0), right: Val::Px(12.0), ..default() },
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(BLANC.with_alpha(0.96)),
        BorderColor(Color::NONE),
        BorderRadius::MAX,
        DashAction::FocusSearch,
        SearchBox,
        CartesTableau,
    ))
    .with_children(|s| {
        puce(s, art.img("icon_star"), 54.0, PUCE, ENCRE);
        s.spawn(Node { flex_grow: 1.0, ..default() }).with_children(|t| {
            t.spawn((Text::new("Comment puis-je t'aider ?"), f.r(19.0), TextColor(GRIS), SearchText, SearchClair));
        });
        puce(s, art.img("icon_search"), 54.0, GOLD, ENCRE);
        puce(s, art.img("icon_message"), 54.0, BLANC, ENCRE);
        // Résultats au-dessus de la barre.
        s.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(84.0),
                left: Val::Px(0.0),
                width: Val::Px(620.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::all(Val::Px(8.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PAGE),
            BorderRadius::all(Val::Px(18.0)),
            GlobalZIndex(40),
            SearchResults,
        ));
    });

    // --- Trois cartes du bas. ---
    c.spawn((CartesTableau, Node {
        position_type: PositionType::Absolute,
        left: Val::Px(56.0),
        right: Val::Px(40.0),
        bottom: Val::Px(26.0),
        height: Val::Px(330.0),
        column_gap: Val::Px(24.0),
        ..default()
    }))
    .with_children(|bas| {
        competences(bas, f, d);
        progression(bas, f, art, d);
        activite(bas, f, d);
    });
}

fn entete(p: &mut ChildBuilder, f: &Fonts, titre: &str, sous: &str, clair: bool, droite: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node { align_items: AlignItems::FlexStart, justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|t| {
            text(t, titre, f.b(24.0), if clair { ENCRE } else { BLANC });
            text(t, sous, f.r(16.0), if clair { GRIS } else { Color::srgb(0.66, 0.72, 0.84) });
        });
        r.spawn(Node { column_gap: Val::Px(8.0), ..default() }).with_children(droite);
    });
}

fn colonne<'a>(p: &'a mut ChildBuilder, fond: Color) -> EntityCommands<'a> {
    p.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(14.0),
            padding: UiRect::all(Val::Px(24.0)),
            ..default()
        },
        BackgroundColor(fond),
        BorderRadius::all(Val::Px(28.0)),
    ))
}

/// Compétences : barres segmentées comme une jauge (sur 100).
fn competences(p: &mut ChildBuilder, f: &Fonts, d: &Donnees) {
    colonne(p, CLAIR.with_alpha(0.97)).with_children(|k| {
        entete(k, f, "Compétences", "D'après tes vols et tes quiz", true, |o| {
            onglet(o, f, "Analyse", true);
            onglet(o, f, "Historique", false);
        });
        for (nom, i) in [("Décollage", 0), ("Navigation", 1), ("Atterrissage", 2)] {
            let v = (d.competences[i] * 100.0).round() as u32;
            k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|l| {
                l.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                    text(r, nom, f.r(20.0), ENCRE);
                    r.spawn(Node::default()).with_children(|n| {
                        text(n, &v.to_string(), f.b(20.0), ENCRE);
                        text(n, "/100", f.r(20.0), GRIS);
                    });
                });
                l.spawn(Node { column_gap: Val::Px(6.0), height: Val::Px(6.0), ..default() }).with_children(|b| {
                    for s in 0..10 {
                        let plein = (s as u32) * 10 < v;
                        b.spawn((
                            Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() },
                            BackgroundColor(if plein { ENCRE } else { PUCE }),
                            BorderRadius::MAX,
                        ));
                    }
                });
            });
        }
    });
}

/// Progression : trois disques (cours, quiz, missions).
fn progression(p: &mut ChildBuilder, f: &Fonts, art: &DashArt, d: &Donnees) {
    colonne(p, MARINE_CARTE.with_alpha(0.96)).with_children(|k| {
        entete(k, f, "Progression", "Cursus de l'académie", false, |o| {
            o.spawn((
                Button,
                Node { width: Val::Px(52.0), height: Val::Px(52.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                BackgroundColor(GOLD),
                BorderRadius::MAX,
                Hover { base: GOLD, hover: GOLD_HOVER },
                DashAction::Go(AppState::Carnet),
            ))
            .with_children(|b| icon(b, art.img("icon_route"), 24.0, ENCRE));
        });
        k.spawn(Node { justify_content: JustifyContent::Center, margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|r| {
            for (i, nom) in ["Cours", "Quiz", "Missions"].iter().enumerate() {
                r.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.0),
                    margin: UiRect::left(Val::Px(if i == 0 { 0.0 } else { -26.0 })),
                    ..default()
                })
                .with_children(|c| {
                    c.spawn((
                        Node { width: Val::Px(162.0), height: Val::Px(162.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                        ImageNode::new(d.anneaux[i].clone()),
                    ))
                    .with_children(|a| text(a, &format!("{} %", d.anneaux_pct[i]), f.b(30.0), BLANC));
                    text(c, nom, f.r(17.0), Color::srgb(0.80, 0.84, 0.92));
                });
            }
        });
    });
}

/// Activité · XP : courbe des 12 derniers jours.
fn activite(p: &mut ChildBuilder, f: &Fonts, d: &Donnees) {
    colonne(p, CLAIR.with_alpha(0.97)).with_children(|k| {
        entete(k, f, "Activité · XP", "12 derniers jours", true, |o| {
            onglet(o, f, "12 jours", true);
            onglet(o, f, "30 jours", false);
        });
        k.spawn(Node { flex_grow: 1.0, margin: UiRect::horizontal(Val::Px(-24.0)), ..default() }).with_children(|z| {
            z.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, ImageNode::new(d.courbe.clone())));
            if let Some((x, y, xp)) = d.record {
                z.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(x * 100.0),
                        top: Val::Percent((y * 100.0 - 26.0).max(0.0)),
                        margin: UiRect::left(Val::Px(-70.0)),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(BLANC),
                    BorderRadius::all(Val::Px(10.0)),
                ))
                .with_children(|b| text(b, &format!("Record  {xp} XP"), f.b(16.0), ENCRE));
            } else {
                z.spawn(place(Some(24.0), Some(40.0), None, None))
                    .with_children(|t| text(t, "Pas encore d'XP : vole ou passe un quiz pour remplir la courbe.", f.r(17.0), GRIS));
            }
        });
        k.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
            for j in &d.jours {
                text(r, j, f.r(14.0), GRIS);
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Images (dessinées sur CPU, fond transparent).
// ---------------------------------------------------------------------------
fn image_rgba(w: u32, h: u32, px: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Dégradé vertical bleu marine (alpha `a0` en haut → `a1` en bas).
pub(crate) fn degrade(a0: f32, a1: f32) -> Image {
    let h = 128u32;
    let mut px = Vec::with_capacity((h * 4) as usize);
    for y in 0..h {
        let t = y as f32 / (h - 1) as f32;
        let a = a0 + (a1 - a0) * (t * t * (3.0 - 2.0 * t));
        px.extend_from_slice(&[6, 14, 34, (a.clamp(0.0, 1.0) * 255.0) as u8]);
    }
    image_rgba(1, h, px)
}

/// Les trois disques de progression : hachures dorées (secteur rempli),
/// pointillés dorés, courbes de niveau blanches.
pub(crate) fn anneau(style: usize, frac: f32) -> Image {
    let n = 256u32;
    let c = n as f32 / 2.0;
    let r = c - 3.0;
    let or = [212u8, 175, 55];
    let mut px = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = dx.hypot(dy);
            let bord = (r - d + 0.5).clamp(0.0, 1.0);
            if bord <= 0.0 {
                continue;
            }
            // Angle depuis le haut, sens horaire (0..1).
            let ang = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0);
            let (col, a): ([u8; 3], f32) = match style {
                0 => {
                    if ang <= frac {
                        let raie = ((x + y) % 14) < 6;
                        (or, if raie { 1.0 } else { 0.10 })
                    } else {
                        ([255, 255, 255], 0.14)
                    }
                }
                1 => {
                    let (gx, gy) = ((x % 11) as f32 - 5.0, (y % 11) as f32 - 5.0);
                    let point = gx.hypot(gy) < 2.4;
                    let dedans = ang <= frac.max(0.02);
                    (or, if point { if dedans { 1.0 } else { 0.35 } } else { 0.16 })
                }
                _ => {
                    let theta = dy.atan2(dx);
                    let v = d + 7.0 * (5.0 * theta).sin() * (d / r);
                    let ligne = v.rem_euclid(16.0) < 2.4;
                    ([255, 255, 255], if ligne { 0.35 + 0.65 * frac.max(0.15) } else { 0.04 })
                }
            };
            let i = ((y * n + x) * 4) as usize;
            px[i..i + 3].copy_from_slice(&col);
            px[i + 3] = (a * bord * 255.0) as u8;
        }
    }
    image_rgba(n, n, px)
}

/// Courbe d'XP lissée (aire grise, trait marine, record marqué).
/// Renvoie l'image et la position (fractions) du record s'il y en a un.
pub(crate) fn courbe_xp(xp: &[u32]) -> (Image, Option<(f32, f32, u32)>) {
    let (w, h) = (900u32, 220u32);
    let max = xp.iter().copied().max().unwrap_or(0);
    let haut = (max.max(1) as f32) * 1.25;
    let n = xp.len().max(2);
    let pt = |i: usize| -> Vec2 {
        let x = i as f32 / (n - 1) as f32 * (w as f32 - 1.0);
        let y = h as f32 - 12.0 - (xp.get(i).copied().unwrap_or(0) as f32 / haut) * (h as f32 - 40.0);
        Vec2::new(x, y)
    };
    // Catmull-Rom : y(x) pour chaque colonne.
    let mut ys = vec![0f32; w as usize];
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (pt(i.saturating_sub(1)), pt(i), pt(i + 1), pt((i + 2).min(n - 1)));
        for k in 0..=64 {
            let t = k as f32 / 64.0;
            let t2 = t * t;
            let q = 0.5 * ((2.0 * p1) + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t2 * t);
            let xi = (q.x.round() as i32).clamp(0, w as i32 - 1) as usize;
            ys[xi] = q.y;
        }
    }
    for x in 1..w as usize {
        if ys[x] == 0.0 {
            ys[x] = ys[x - 1];
        }
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    for x in 0..w as usize {
        for y in 0..h as usize {
            let yf = y as f32 + 0.5;
            let i = (y * w as usize + x) * 4;
            let dist = (yf - ys[x]).abs();
            if dist < 1.8 {
                px[i..i + 4].copy_from_slice(&[11, 23, 48, 255]);
            } else if yf > ys[x] {
                let a = 0.22 + 0.25 * (1.0 - (yf - ys[x]) / h as f32);
                px[i..i + 4].copy_from_slice(&[11, 23, 48, (a * 255.0) as u8]);
            }
        }
    }
    let record = (max > 0).then(|| {
        let i = xp.iter().position(|v| *v == max).unwrap_or(0);
        let p = pt(i);
        // Trait vertical pointillé + point.
        for y in (p.y as usize)..h as usize {
            if (y / 5) % 2 == 0 {
                for dx in 0..2 {
                    let x = (p.x as usize + dx).min(w as usize - 1);
                    let j = (y * w as usize + x) * 4;
                    px[j..j + 4].copy_from_slice(&[11, 23, 48, 200]);
                }
            }
        }
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if Vec2::new(x as f32, y as f32).distance(p) < 7.0 {
                    let j = (y as usize * w as usize + x as usize) * 4;
                    px[j..j + 4].copy_from_slice(&[11, 23, 48, 255]);
                }
            }
        }
        (p.x / w as f32, p.y / h as f32, max)
    });
    (image_rgba(w, h, px), record)
}

/// Prépare les données et images de la page.
pub(crate) fn donnees(career: &Career, lessons: &[net::LessonDto], competences: [f32; 5], images: &mut Assets<Image>) -> Donnees {
    let total = lessons.len().max(1);
    let reussies = lessons.iter().filter(|l| career.quiz_passed(&l.code)).count();
    let tentees: Vec<u32> = lessons.iter().filter_map(|l| career.quiz_score(&l.code)).collect();
    let moyenne = if tentees.is_empty() { 0 } else { tentees.iter().sum::<u32>() / tentees.len() as u32 };
    let missions = career.completed.len() as f32 / career.mission_total().max(1) as f32;
    let fr = [reussies as f32 / total as f32, moyenne as f32 / 100.0, missions];
    let pct = fr.map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u32);

    let today = today_epoch_day();
    let jours: Vec<i64> = (0..12).map(|i| today - 11 + i).collect();
    let xp: Vec<u32> = jours.iter().map(|d| career.xp_on(*d)).collect();
    let (courbe, record) = courbe_xp(&xp);
    Donnees {
        competences,
        lecons: lessons.len(),
        anneaux: [0, 1, 2].map(|i| images.add(anneau(i, fr[i]))),
        anneaux_pct: pct,
        courbe: images.add(courbe),
        record,
        jours: jours
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, d)| {
                let (_, m, j) = civil_from_days(*d);
                format!("{j:02}/{m:02}")
            })
            .collect(),
        degrade_haut: images.add(degrade(0.62, 0.0)),
        degrade_bas: images.add(degrade(0.0, 0.70)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_du_tableau() {
        let (img, record) = courbe_xp(&[0, 10, 40, 5, 0, 68, 20, 0, 0, 30, 0, 12]);
        assert_eq!(img.texture_descriptor.size.width, 900);
        let (x, y, xp) = record.unwrap();
        assert_eq!(xp, 68);
        assert!(x > 0.4 && x < 0.5 && y > 0.0 && y < 0.5);
        assert!(courbe_xp(&[0; 12]).1.is_none());
        for s in 0..3 {
            let a = anneau(s, 0.4);
            // Coins transparents, centre visible.
            assert_eq!(a.data[3], 0);
        }
    }
}
