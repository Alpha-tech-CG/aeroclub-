//! Tableau de bord du jeu — design du tableau de bord web « Alpha Academy »,
//! contenu adapté à l'Académie de Pilotage Virtuelle (APV).
//!
//! Même disposition, mêmes couleurs, mêmes polices que la page web :
//!   - barre latérale d'icônes (navigation) + barre du haut (recherche,
//!     notifications, langue, thème, pilote, Quitter) ;
//!   - bandeau profil (avatar, base, crédits, rang, heures de vol, licence,
//!     missions, récence des atterrissages, barre de niveau) ;
//!   - carte « Parcours », prochains vols, quiz ;
//!   - activité · XP (12 derniers jours), radar des compétences de pilotage ;
//!   - Module en cours, Annonces ;
//!   - bouton de discussion flottant.
//!
//! Utilisable à la souris (clics, survol, molette). Les valeurs viennent de la
//! carrière du pilote (`career.rs`) et de la session backend (`net.rs`).
//! Les images sont générées par `tools/gen_dashboard_assets.py`.

use bevy::app::AppExit;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::window::PrimaryWindow;

use crate::career::{civil_from_days, today_epoch_day, Career};
use crate::net;
use crate::pages::{self, AppState, UiFonts};

// ---------------------------------------------------------------------------
// Palette (mesurée sur les captures du tableau de bord web).
// ---------------------------------------------------------------------------
const PAGE: Color = Color::srgb(0.043, 0.090, 0.188); // #0b1730
const PANEL: Color = Color::srgb(0.071, 0.129, 0.247); // #12213f
const LINE: Color = Color::srgb(0.122, 0.196, 0.376); // #1f3260
const INPUT: Color = Color::srgb(0.059, 0.110, 0.220); // #0f1c38
const TRACK: Color = Color::srgb(0.141, 0.184, 0.271); // #242f45
const GOLD: Color = Color::srgb(0.831, 0.686, 0.216); // #d4af37
const GOLD_HOVER: Color = Color::srgb(0.878, 0.749, 0.310);
const GOLD_SOFT: Color = Color::srgb(0.953, 0.831, 0.478); // #f3d47a
const GOLD_DIM: Color = Color::srgb(0.396, 0.361, 0.200); // #655c33 (or à 40 %)
const GOLD_FAINT: Color = Color::srgb(0.239, 0.255, 0.239); // #3d413d (or à 20 % sur panneau)
const ACTIVE_BG: Color = Color::srgb(0.176, 0.208, 0.243); // #2d353e
const HOVER_BG: Color = Color::srgb(0.106, 0.165, 0.290);
const WHITE: Color = Color::srgb(0.953, 0.961, 0.980); // #f3f5fa
const SOFT: Color = Color::srgb(0.773, 0.804, 0.878); // #c5cde0
const MUTED: Color = Color::srgb(0.663, 0.706, 0.800); // #a9b4cc
const DIM: Color = Color::srgb(0.553, 0.600, 0.714); // #8d99b6
const FAINT: Color = Color::srgb(0.447, 0.510, 0.639); // #7282a3
const GREEN: Color = Color::srgb(0.133, 0.773, 0.369); // #22c55e
const RED: Color = Color::srgb(0.937, 0.267, 0.267); // #ef4444
const RED_BG: Color = Color::srgb(0.165, 0.118, 0.200); // #2a1e33
const GREEN_BG: Color = Color::srgb(0.059, 0.192, 0.204); // vert à 15 % sur le fond
const AMBER: Color = Color::srgb(0.961, 0.620, 0.043); // #f59e0b
const AMBER_BG: Color = Color::srgb(0.239, 0.212, 0.200);
const PILL: Color = Color::srgb(0.122, 0.176, 0.302);
const INK: Color = Color::srgb(0.043, 0.090, 0.188);

const SIDEBAR_W: f32 = 80.0;
const TOPBAR_H: f32 = 76.0;

// ---------------------------------------------------------------------------
// Ressources : images (embarquées) et polices.
// ---------------------------------------------------------------------------
macro_rules! ui_png {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../assets/ui/", $name, ".png")).as_slice())
    };
}

const PNGS: &[(&str, &[u8])] = &[
    ui_png!("icon_house"),
    ui_png!("icon_book"),
    ui_png!("icon_route"),
    ui_png!("icon_square_check"),
    ui_png!("icon_calendar"),
    ui_png!("icon_user_check"),
    ui_png!("icon_file"),
    ui_png!("icon_award"),
    ui_png!("icon_users"),
    ui_png!("icon_life_buoy"),
    ui_png!("icon_star"),
    ui_png!("icon_search"),
    ui_png!("icon_bell"),
    ui_png!("icon_globe"),
    ui_png!("icon_sun"),
    ui_png!("icon_message"),
    ui_png!("holy_graph"),
    ui_png!("radar"),
    ui_png!("rank_orb"),
    ui_png!("avatar"),
    ui_png!("emoji_pin"),
    ui_png!("emoji_megaphone"),
    ui_png!("icon_plane"),
    ui_png!("emoji_relieved"),
];

#[derive(Resource)]
struct DashArt {
    images: Vec<(&'static str, Handle<Image>)>,
    semi: Handle<Font>,
    mono: Handle<Font>,
}

impl DashArt {
    fn img(&self, name: &str) -> Handle<Image> {
        self.images
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, h)| h.clone())
            .unwrap_or_default()
    }
}

/// Polices de la page : Inter (normal / semi-gras) et JetBrains Mono.
#[derive(Clone)]
struct Fonts {
    reg: Handle<Font>,
    semi: Handle<Font>,
    mono: Handle<Font>,
}

impl Fonts {
    fn r(&self, size: f32) -> TextFont {
        TextFont { font: self.reg.clone(), font_size: size, ..default() }
    }
    fn b(&self, size: f32) -> TextFont {
        TextFont { font: self.semi.clone(), font_size: size, ..default() }
    }
    fn m(&self, size: f32) -> TextFont {
        TextFont { font: self.mono.clone(), font_size: size, ..default() }
    }
}

// ---------------------------------------------------------------------------
// Composants.
// ---------------------------------------------------------------------------
/// Ce que fait un élément cliquable.
#[derive(Component, Clone, Copy)]
enum DashAction {
    Go(AppState),
    /// « Quitter » : déconnexion (ou fermeture du jeu en mode invité).
    Quit,
    /// Élément décoratif (pas encore de page derrière).
    Nothing,
}

/// Couleurs de fond au repos / au survol.
#[derive(Component, Clone, Copy)]
struct Hover {
    base: Color,
    hover: Color,
}

/// Info-bulle d'un bouton de la barre latérale (affichée au survol).
#[derive(Component)]
struct Tooltip;

/// Zone qui défile à la molette.
#[derive(Component)]
struct DashScroll;

/// Remplissage de la barre de niveau.
#[derive(Component)]
struct LevelFill;

/// Pastille « Récence » (rouge tant qu'il manque des atterrissages, verte sinon).
#[derive(Component)]
struct RecencyPill;

/// Point coloré de la pastille de récence.
#[derive(Component)]
struct RecencyDot;

/// Texte dynamique (valeur lue dans la carrière / la session).
#[derive(Component, Clone, Copy, PartialEq)]
enum Dyn {
    HeaderName,
    HeaderLicence,
    Name,
    Credits,
    Rank,
    Hours,
    Licence,
    Missions,
    Recency,
    Level,
    LevelPct,
    Notifs,
    CountMissions,
    CountLicences,
    CountFlights,
    ModuleBadge,
    ModuleCategory,
    ModuleTitle,
}

// ---------------------------------------------------------------------------
// Plugin.
// ---------------------------------------------------------------------------
pub struct DashboardPlugin;

impl Plugin for DashboardPlugin {
    fn build(&self, app: &mut App) {
        let images: Vec<(&'static str, Handle<Image>)> = {
            let mut assets = app.world_mut().resource_mut::<Assets<Image>>();
            PNGS.iter()
                .map(|(name, bytes)| {
                    let img = Image::from_buffer(
                        bytes,
                        ImageType::Extension("png"),
                        CompressedImageFormats::NONE,
                        true,
                        ImageSampler::linear(),
                        RenderAssetUsages::RENDER_WORLD,
                    )
                    .unwrap_or_else(|e| panic!("image {name} illisible : {e}"));
                    (*name, assets.add(img))
                })
                .collect()
        };
        let (semi, mono) = {
            let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
            let semi = Font::try_from_bytes(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").to_vec())
                .expect("police Inter SemiBold invalide");
            let mono = Font::try_from_bytes(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").to_vec())
                .expect("police JetBrains Mono invalide");
            (fonts.add(semi), fonts.add(mono))
        };
        app.insert_resource(DashArt { images, semi, mono })
            .add_systems(Startup, maximize_window)
            .add_systems(OnEnter(AppState::MainMenu), (enter_dashboard, set_ui_scale::<4>))
            .add_systems(OnExit(AppState::MainMenu), set_ui_scale::<5>)
            .add_systems(
                Update,
                (dash_clicks, dash_hover, dash_tooltips, dash_scroll, dash_values, dev_capture)
                    .run_if(in_state(AppState::MainMenu)),
            );
    }
}

/// Outil de développement : `ACADEMIE_CAPTURE=chemin.png` enregistre une
/// capture du tableau de bord puis ferme le jeu ; `ACADEMIE_SCROLL=px` fait
/// défiler la page avant la capture. Sans ces variables : ne fait rien.
fn dev_capture(
    mut frame: Local<u32>,
    mut commands: Commands,
    mut scroll: Query<&mut ScrollPosition, With<DashScroll>>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok(path) = std::env::var("ACADEMIE_CAPTURE") else { return };
    *frame += 1;
    if *frame == 20 {
        let y = std::env::var("ACADEMIE_SCROLL").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        for mut sp in &mut scroll {
            sp.offset_y = y;
        }
    }
    if *frame == 90 {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if *frame == 160 {
        exit.send(AppExit::Success);
    }
}

/// Échelle de l'interface = N/5. Les cotes de ce fichier ont été relevées en
/// pixels physiques sur des captures prises à 125 % : ×0,8 (4/5) les ramène en
/// pixels CSS, donc à la taille exacte de la page web, quel que soit l'écran.
/// On revient à 1 (5/5) en quittant le tableau de bord.
fn set_ui_scale<const N: u32>(mut scale: ResMut<UiScale>) {
    scale.0 = N as f32 / 5.0;
}

/// Fenêtre agrandie au lancement : le tableau de bord a la place d'une page web.
fn maximize_window(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    for mut w in &mut windows {
        w.set_maximized(true);
    }
}

// ---------------------------------------------------------------------------
// Petites briques de construction.
// ---------------------------------------------------------------------------
fn text(p: &mut ChildBuilder, s: &str, font: TextFont, color: Color) {
    p.spawn((Text::new(s), font, TextColor(color)));
}

fn dyn_text(p: &mut ChildBuilder, d: Dyn, font: TextFont, color: Color) {
    p.spawn((Text::new(""), font, TextColor(color), d));
}

fn icon(p: &mut ChildBuilder, img: Handle<Image>, size: f32, color: Color) {
    p.spawn((
        Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() },
        ImageNode::new(img).with_color(color),
    ));
}

fn image(p: &mut ChildBuilder, img: Handle<Image>, w: f32, h: f32) {
    p.spawn((
        Node { width: Val::Px(w), height: Val::Px(h), flex_shrink: 0.0, ..default() },
        ImageNode::new(img),
    ));
}

/// Carte standard (fond panneau, liseré, coins arrondis).
fn card(padding: UiRect) -> (Node, BackgroundColor, BorderColor, BorderRadius) {
    (
        Node {
            flex_direction: FlexDirection::Column,
            padding,
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor(LINE),
        BorderRadius::all(Val::Px(16.0)),
    )
}

/// Titre de section en capitales + lien optionnel à droite.
fn section_header(p: &mut ChildBuilder, f: &Fonts, title: &str, link: Option<(&str, DashAction)>) {
    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        margin: UiRect::bottom(Val::Px(12.0)),
        ..default()
    })
    .with_children(|r| {
        text(r, title, f.b(15.0), SOFT);
        if let Some((label, action)) = link {
            r.spawn((Button, Node::default(), BackgroundColor(Color::NONE), action))
                .with_children(|b| text(b, label, f.b(15.0), GOLD));
        }
    });
}

fn pill_dot(p: &mut ChildBuilder, size: f32, color: Color) {
    p.spawn((
        Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() },
        BackgroundColor(color),
        BorderRadius::MAX,
    ));
}

// ---------------------------------------------------------------------------
// Construction de la page.
// ---------------------------------------------------------------------------
fn enter_dashboard(
    mut commands: Commands,
    ui: Res<UiFonts>,
    art: Res<DashArt>,
    career: Res<Career>,
    session: Res<net::Session>,
    mut images: ResMut<Assets<Image>>,
) {
    let f = Fonts { reg: ui.ui.clone(), semi: art.semi.clone(), mono: art.mono.clone() };
    let radar_data = images.add(radar_data_image(skills(&career, session.syllabus_pct())));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(PAGE),
            StateScoped(AppState::MainMenu),
        ))
        .with_children(|root| {
            sidebar(root, &f, &art);
            root.spawn(Node {
                flex_grow: 1.0,
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|main| {
                topbar(main, &f, &art);
                main.spawn((
                    Node {
                        flex_grow: 1.0,
                        min_height: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    ScrollPosition::default(),
                    DashScroll,
                ))
                .with_children(|scroll| {
                    scroll
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            max_width: Val::Px(1448.0),
                            // Centré par marges automatiques (pas `align_items`, qui
                            // décale le contenu défilant).
                            margin: UiRect::horizontal(Val::Auto),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(26.0),
                            padding: UiRect { left: Val::Px(24.0), right: Val::Px(24.0), top: Val::Px(32.0), bottom: Val::Px(56.0) },
                            ..default()
                        })
                        .with_children(|c| {
                            hero(c, &f, &art);
                            holy_graph(c, &f, &art);
                            agenda_and_evals(c, &f, &art);
                            logtime_and_expertises(c, &f, &art, &career, radar_data.clone());
                            module_in_progress(c, &f);
                            announcements(c, &f, &art);
                        });
                });
            });

            // Bouton de discussion flottant.
            root.spawn((
                Button,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(30.0),
                    bottom: Val::Px(22.0),
                    width: Val::Px(70.0),
                    height: Val::Px(70.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(GOLD),
                BorderRadius::MAX,
                GlobalZIndex(20),
                Hover { base: GOLD, hover: GOLD_HOVER },
                DashAction::Nothing,
            ))
            .with_children(|b| icon(b, art.img("icon_message"), 28.0, INK));
        });
}

// --- Barre latérale --------------------------------------------------------
fn sidebar(root: &mut ChildBuilder, f: &Fonts, art: &DashArt) {
    let items: [(&str, &str, DashAction); 11] = [
        ("icon_house", "Accueil", DashAction::Go(AppState::MainMenu)),
        ("icon_book", "Cours théoriques", DashAction::Go(AppState::Formation)),
        ("icon_route", "Vol encadré", DashAction::Go(AppState::Mission)),
        ("icon_square_check", "Quiz & évaluations", DashAction::Go(AppState::Formation)),
        ("icon_calendar", "Réserver un vol", DashAction::Go(AppState::Selection)),
        ("icon_user_check", "Progression", DashAction::Go(AppState::Carnet)),
        ("icon_file", "Carnet de vol", DashAction::Go(AppState::Carnet)),
        ("icon_award", "Missions & récompenses", DashAction::Go(AppState::Mission)),
        ("icon_users", "Compte", DashAction::Go(AppState::Options)),
        ("icon_life_buoy", "Aide & commandes", DashAction::Go(AppState::Options)),
        ("icon_star", "Vol libre", DashAction::Go(AppState::Selection)),
    ];

    root.spawn((
        Node {
            width: Val::Px(SIDEBAR_W),
            height: Val::Percent(100.0),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            border: UiRect::right(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor(LINE),
        GlobalZIndex(10),
    ))
    .with_children(|s| {
        // Logo « α ».
        s.spawn(Node {
            height: Val::Px(TOPBAR_H),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|top| {
            top.spawn((
                Node {
                    width: Val::Px(50.0),
                    height: Val::Px(50.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PAGE),
                BorderColor(GOLD),
                BorderRadius::all(Val::Px(12.0)),
            ))
            .with_children(|l| icon(l, art.img("icon_plane"), 26.0, GOLD));
        });

        s.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            margin: UiRect::top(Val::Px(6.0)),
            ..default()
        })
        .with_children(|list| {
            for (i, (img, tip, action)) in items.iter().enumerate() {
                let active = i == 0;
                let base = if active { ACTIVE_BG } else { Color::NONE };
                let tint = if active || *img == "icon_star" { GOLD } else { MUTED };
                list.spawn((
                    Button,
                    Node {
                        width: Val::Px(56.0),
                        height: Val::Px(56.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(base),
                    BorderRadius::all(Val::Px(14.0)),
                    Hover { base, hover: if active { ACTIVE_BG } else { HOVER_BG } },
                    *action,
                ))
                .with_children(|b| {
                    icon(b, art.img(img), 24.0, tint);
                    // Info-bulle (cachée tant que le bouton n'est pas survolé).
                    b.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(66.0),
                            top: Val::Px(13.0),
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                            display: Display::None,
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(PAGE),
                        BorderColor(LINE),
                        BorderRadius::all(Val::Px(8.0)),
                        GlobalZIndex(30),
                        Tooltip,
                    ))
                    .with_children(|t| text(t, tip, f.b(14.0), WHITE));
                });
            }
        });

        s.spawn(Node { flex_grow: 1.0, ..default() });
        s.spawn(Node { margin: UiRect::bottom(Val::Px(14.0)), ..default() })
            .with_children(|a| image(a, art.img("avatar"), 46.0, 46.0));
    });
}

// --- Barre du haut ---------------------------------------------------------
fn topbar(main: &mut ChildBuilder, f: &Fonts, art: &DashArt) {
    main.spawn((
        Node {
            height: Val::Px(TOPBAR_H),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            padding: UiRect { left: Val::Px(20.0), right: Val::Px(36.0), ..default() },
            border: UiRect::bottom(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(PAGE),
        BorderColor(LINE),
    ))
    .with_children(|bar| {
        // Recherche.
        bar.spawn((
            Node {
                width: Val::Px(400.0),
                height: Val::Px(42.0),
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                padding: UiRect::left(Val::Px(14.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(INPUT),
            BorderColor(LINE),
            BorderRadius::all(Val::Px(10.0)),
        ))
        .with_children(|s| {
            icon(s, art.img("icon_search"), 18.0, FAINT);
            text(s, "Rechercher...", f.r(17.0), FAINT);
        });

        bar.spawn(Node { flex_grow: 1.0, ..default() });

        // Notifications.
        bar.spawn(Node { margin: UiRect::right(Val::Px(26.0)), ..default() })
            .with_children(|b| {
                icon(b, art.img("icon_bell"), 23.0, MUTED);
                b.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(-9.0),
                        right: Val::Px(-10.0),
                        min_width: Val::Px(18.0),
                        height: Val::Px(18.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        padding: UiRect::horizontal(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(RED),
                    BorderRadius::MAX,
                ))
                .with_children(|n| dyn_text(n, Dyn::Notifs, f.b(11.0), WHITE));
            });

        // Langue.
        bar.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(7.0),
            margin: UiRect::right(Val::Px(18.0)),
            ..default()
        })
        .with_children(|l| {
            icon(l, art.img("icon_globe"), 21.0, MUTED);
            text(l, "FR", f.b(15.0), SOFT);
        });

        // Thème.
        bar.spawn((
            Button,
            Node {
                width: Val::Px(54.0),
                height: Val::Px(54.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.0)),
                margin: UiRect::right(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(PAGE),
            BorderColor(LINE),
            BorderRadius::all(Val::Px(10.0)),
            Hover { base: PAGE, hover: HOVER_BG },
            DashAction::Nothing,
        ))
        .with_children(|b| icon(b, art.img("icon_sun"), 20.0, MUTED));

        // Pilote.
        bar.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            margin: UiRect::right(Val::Px(10.0)),
            ..default()
        })
        .with_children(|n| {
            dyn_text(n, Dyn::HeaderName, f.b(15.0), WHITE);
            dyn_text(n, Dyn::HeaderLicence, f.r(15.0), SOFT);
        });
        image(bar, art.img("avatar"), 40.0, 40.0);

        // Quitter.
        bar.spawn((
            Button,
            Node { margin: UiRect::left(Val::Px(20.0)), ..default() },
            BackgroundColor(Color::NONE),
            DashAction::Quit,
        ))
        .with_children(|q| text(q, "Quitter", f.r(18.0), SOFT));
    });
}

// --- Bandeau profil --------------------------------------------------------
fn stat(p: &mut ChildBuilder, f: &Fonts, label: &str, value: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(10.0),
        min_width: Val::Px(105.0),
        ..default()
    })
    .with_children(|c| {
        text(c, label, f.b(12.0), DIM);
        c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), min_height: Val::Px(30.0), ..default() })
            .with_children(value);
    });
}

fn hero(c: &mut ChildBuilder, f: &Fonts, art: &DashArt) {
    // Liseré bleu 1 px tout autour, puis bordure or (5 px à gauche, 3 px en haut).
    c.spawn((
        Node { border: UiRect::all(Val::Px(1.0)), flex_shrink: 0.0, ..default() },
        BackgroundColor(PAGE),
        BorderColor(LINE),
        BorderRadius::all(Val::Px(16.0)),
    ))
    .with_children(|outer| {
        outer
            .spawn((
                Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(26.0),
                    padding: UiRect { left: Val::Px(32.0), right: Val::Px(40.0), top: Val::Px(26.0), bottom: Val::Px(26.0) },
                    border: UiRect { left: Val::Px(5.0), top: Val::Px(3.0), ..default() },
                    ..default()
                },
                BorderColor(GOLD),
                BorderRadius::all(Val::Px(15.0)),
            ))
            .with_children(|h| {
                // Identité.
                h.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(16.0), ..default() })
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                width: Val::Px(104.0),
                                height: Val::Px(104.0),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                flex_shrink: 0.0,
                                ..default()
                            },
                            BackgroundColor(PANEL),
                            BorderRadius::all(Val::Px(22.0)),
                        ))
                        .with_children(|a| image(a, art.img("avatar"), 92.0, 92.0));

                        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), ..default() })
                            .with_children(|col| {
                                dyn_text(col, Dyn::Name, f.b(30.0), WHITE);
                                col.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() })
                                    .with_children(|st| {
                                        pill_dot(st, 8.0, GREEN);
                                        text(st, "Disponible", f.r(17.0), SOFT);
                                        st.spawn((
                                            Node {
                                                align_items: AlignItems::Center,
                                                column_gap: Val::Px(7.0),
                                                padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                                                margin: UiRect::left(Val::Px(4.0)),
                                                ..default()
                                            },
                                            BackgroundColor(PILL),
                                            BorderRadius::MAX,
                                        ))
                                        .with_children(|pl| {
                                            pill_dot(pl, 6.0, DIM);
                                            text(pl, "Base FCBB · Maya-Maya", f.b(14.0), SOFT);
                                        });
                                    });
                            });
                    });

                // Statistiques.
                h.spawn(Node { column_gap: Val::Px(40.0), row_gap: Val::Px(16.0), flex_wrap: FlexWrap::Wrap, ..default() })
                    .with_children(|row| {
                        stat(row, f, "CRÉDITS", |v| dyn_text(v, Dyn::Credits, f.b(22.0), GOLD));
                        stat(row, f, "RANG", |v| {
                            image(v, art.img("rank_orb"), 22.0, 22.0);
                            dyn_text(v, Dyn::Rank, f.b(22.0), GOLD_SOFT);
                        });
                        stat(row, f, "HEURES DE VOL", |v| dyn_text(v, Dyn::Hours, f.b(22.0), GOLD));
                        stat(row, f, "LICENCE", |v| dyn_text(v, Dyn::Licence, f.b(22.0), WHITE));
                        stat(row, f, "MISSIONS", |v| dyn_text(v, Dyn::Missions, f.b(22.0), WHITE));
                        stat(row, f, "RÉCENCE", |v| {
                            v.spawn((
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(8.0),
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(RED_BG),
                                BorderRadius::MAX,
                                RecencyPill,
                            ))
                            .with_children(|pl| {
                                pl.spawn((
                                    Node { width: Val::Px(6.0), height: Val::Px(6.0), ..default() },
                                    BackgroundColor(RED),
                                    BorderRadius::MAX,
                                    RecencyDot,
                                ));
                                dyn_text(pl, Dyn::Recency, f.b(15.0), RED);
                            });
                        });
                    });

                // Niveau.
                h.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(9.0), ..default() })
                    .with_children(|lv| {
                        lv.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() })
                            .with_children(|r| {
                                r.spawn(Node::default()).with_children(|l| {
                                    text(l, "niveau ", f.m(14.0), MUTED);
                                    dyn_text(l, Dyn::Level, f.m(14.0), GOLD);
                                });
                                dyn_text(r, Dyn::LevelPct, f.m(14.0), MUTED);
                            });
                        lv.spawn((
                            Node { width: Val::Percent(100.0), height: Val::Px(10.0), ..default() },
                            BackgroundColor(TRACK),
                            BorderRadius::all(Val::Px(5.0)),
                        ))
                        .with_children(|t| {
                            t.spawn((
                                Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
                                BackgroundColor(GOLD),
                                BorderRadius::all(Val::Px(5.0)),
                                LevelFill,
                            ));
                        });
                    });
            });
    });
}

// --- Holy Graph ------------------------------------------------------------
fn holy_graph(c: &mut ChildBuilder, f: &Fonts, art: &DashArt) {
    c.spawn((
        Node {
            align_items: AlignItems::Center,
            padding: UiRect { left: Val::Px(26.0), right: Val::Px(36.0), top: Val::Px(26.0), bottom: Val::Px(26.0) },
            border: UiRect::all(Val::Px(1.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(PAGE),
        BorderColor(GOLD_DIM),
        BorderRadius::all(Val::Px(16.0)),
    ))
    .with_children(|card| {
        card.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), flex_grow: 1.0, ..default() })
            .with_children(|col| {
                text(col, "PARCOURS", f.b(12.0), GOLD);
                text(col, "Ta carte de progression", f.b(26.0), WHITE);
                text(
                    col,
                    "Suis ton parcours de pilote, du premier tour de piste à l'approche de précision, et les missions qui t'attendent.",
                    f.r(17.0),
                    MUTED,
                );
                col.spawn((Button, Node { margin: UiRect::top(Val::Px(4.0)), ..default() }, BackgroundColor(Color::NONE), DashAction::Go(AppState::Mission)))
                    .with_children(|b| {
                        b.spawn((Text::new("Voir les missions "), f.b(17.0), TextColor(GOLD)))
                            .with_children(|t| {
                                t.spawn((TextSpan::new("→"), f.r(17.0), TextColor(GOLD)));
                            });
                    });
            });
        image(card, art.img("holy_graph"), 120.0, 110.0);
    });
}

// --- Agenda + Évaluations --------------------------------------------------
fn agenda_and_evals(c: &mut ChildBuilder, f: &Fonts, art: &DashArt) {
    c.spawn(Node { column_gap: Val::Px(27.0), align_items: AlignItems::FlexStart, flex_shrink: 0.0, ..default() })
        .with_children(|row| {
            row.spawn(Node { flex_grow: 2.0, flex_basis: Val::Px(0.0), flex_direction: FlexDirection::Column, ..default() })
                .with_children(|col| {
                    section_header(col, f, "PROCHAINS VOLS", Some(("Réserver", DashAction::Go(AppState::Selection))));
                    col.spawn(card(UiRect::all(Val::Px(30.0)))).with_children(|k| {
                        k.spawn(Node { justify_content: JustifyContent::Center, ..default() })
                            .with_children(|t| text(t, "Aucun vol planifié.", f.r(17.0), SOFT));
                    });
                });
            row.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), flex_direction: FlexDirection::Column, ..default() })
                .with_children(|col| {
                    section_header(col, f, "QUIZ", Some(("Tout voir", DashAction::Go(AppState::Formation))));
                    col.spawn(card(UiRect::axes(Val::Px(20.0), Val::Px(52.0)))).with_children(|k| {
                        k.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(14.0),
                            ..default()
                        })
                        .with_children(|t| {
                            image(t, art.img("emoji_relieved"), 46.0, 46.0);
                            text(t, "Aucun quiz en attente.", f.r(17.0), SOFT);
                        });
                    });
                });
        });
}

// --- Logtime · XP + Expertises ---------------------------------------------
fn logtime_and_expertises(c: &mut ChildBuilder, f: &Fonts, art: &DashArt, career: &Career, radar_data: Handle<Image>) {
    let today = today_epoch_day();
    let days: Vec<i64> = (0..12).map(|i| today - 11 + i).collect();
    let xp: Vec<u32> = days.iter().map(|d| career.xp_on(*d)).collect();
    let max = xp.iter().copied().max().unwrap_or(0).max(1) as f32;

    c.spawn(Node { column_gap: Val::Px(27.0), align_items: AlignItems::FlexStart, flex_shrink: 0.0, ..default() })
        .with_children(|row| {
            // Logtime · XP.
            row.spawn(Node { flex_grow: 2.0, flex_basis: Val::Px(0.0), flex_direction: FlexDirection::Column, ..default() })
                .with_children(|col| {
                    section_header(col, f, "ACTIVITÉ · XP", None);
                    col.spawn(card(UiRect { left: Val::Px(20.0), right: Val::Px(20.0), top: Val::Px(24.0), bottom: Val::Px(20.0) }))
                        .with_children(|k| {
                            // Barres.
                            k.spawn(Node {
                                height: Val::Px(132.0),
                                align_items: AlignItems::FlexEnd,
                                column_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|bars| {
                                for v in &xp {
                                    let (h, color) = if *v == 0 {
                                        (4.0, GOLD_FAINT)
                                    } else {
                                        (4.0 + 124.0 * (*v as f32 / max), GOLD)
                                    };
                                    bars.spawn((
                                        Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), height: Val::Px(h), ..default() },
                                        BackgroundColor(color),
                                        BorderRadius::top(Val::Px(3.0)),
                                    ));
                                }
                            });
                            // Jours.
                            k.spawn(Node { column_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(8.0)), ..default() })
                                .with_children(|labels| {
                                    for d in &days {
                                        let (_, _, day) = civil_from_days(*d);
                                        labels
                                            .spawn(Node {
                                                flex_grow: 1.0,
                                                flex_basis: Val::Px(0.0),
                                                justify_content: JustifyContent::Center,
                                                ..default()
                                            })
                                            .with_children(|l| text(l, &day.to_string(), f.r(11.0), FAINT));
                                    }
                                });
                            k.spawn(Node { justify_content: JustifyContent::Center, margin: UiRect::top(Val::Px(16.0)), ..default() })
                                .with_children(|t| text(t, "XP gagnés · 12 derniers jours", f.r(15.0), SOFT));
                        });
                });

            // Expertises.
            row.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), flex_direction: FlexDirection::Column, ..default() })
                .with_children(|col| {
                    section_header(col, f, "COMPÉTENCES", None);
                    col.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect { left: Val::Px(20.0), right: Val::Px(20.0), top: Val::Px(39.0), bottom: Val::Px(22.0) },
                            border: UiRect::all(Val::Px(1.0)),
                            // Comme le web : un libellé trop long est rogné au bord de
                            // la carte (et pas au bord du contenu).
                            overflow: Overflow::clip(),
                            overflow_clip_margin: OverflowClipMargin::padding_box(),
                            ..default()
                        },
                        BackgroundColor(PANEL),
                        BorderColor(LINE),
                        BorderRadius::all(Val::Px(16.0)),
                    ))
                    .with_children(|k| {
                        radar(k, f, art, radar_data);
                        k.spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceAround,
                            margin: UiRect::top(Val::Px(35.0)),
                            ..default()
                        })
                        .with_children(|counts| {
                            for (d, label, color) in [
                                (Dyn::CountMissions, "Missions", GREEN),
                                (Dyn::CountLicences, "Licences", GOLD),
                                (Dyn::CountFlights, "Vols", GOLD_SOFT),
                            ] {
                                counts
                                    .spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: Val::Px(4.0),
                                        ..default()
                                    })
                                    .with_children(|c| {
                                        dyn_text(c, d, f.b(22.0), color);
                                        text(c, label, f.r(16.0), SOFT);
                                    });
                            }
                        });
                    });
                });
        });
}

/// Radar des expertises : grille (image) + libellés placés aux sommets.
fn radar(k: &mut ChildBuilder, f: &Fonts, art: &DashArt, data: Handle<Image>) {
    // Repère de l'image : 320 × 260, centre (160, 128), rayon 102.
    k.spawn(Node { width: Val::Px(320.0), height: Val::Px(260.0), flex_shrink: 0.0, ..default() })
        .with_children(|r| {
            let fill = || Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            };
            r.spawn((fill(), ImageNode::new(art.img("radar"))));
            // Polygone des compétences du pilote, par-dessus la grille.
            r.spawn((fill(), ImageNode::new(data)));
            // Sommets (centre 160,128 ; rayon 102) : haut (160,26), droite
            // (257,96), bas-droite (220,210), bas-gauche (100,210), gauche (63,96).
            // (libellé, gauche, haut, largeur, alignement)
            let labels: [(&str, f32, f32, f32, JustifyContent); 5] = [
                ("Décollage", 110.0, -6.0, 100.0, JustifyContent::Center),
                ("Navigation", 248.0, 87.0, 120.0, JustifyContent::FlexStart),
                ("Atterrissage", 175.0, 222.0, 120.0, JustifyContent::Center),
                ("Météo", 34.0, 222.0, 100.0, JustifyContent::Center),
                ("Procédures", -60.0, 87.0, 120.0, JustifyContent::FlexEnd),
            ];
            for (label, left, top, width, justify) in labels {
                r.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    top: Val::Px(top),
                    width: Val::Px(width),
                    justify_content: justify,
                    ..default()
                })
                .with_children(|t| text(t, label, f.r(14.0), SOFT));
            }
        });
}

// --- Module en cours -------------------------------------------------------
fn module_in_progress(c: &mut ChildBuilder, f: &Fonts) {
    c.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, ..default() })
        .with_children(|col| {
            section_header(col, f, "LEÇON EN COURS", Some(("Voir le programme", DashAction::Go(AppState::Formation))));
            col.spawn((
                Node {
                    align_items: AlignItems::FlexStart,
                    justify_content: JustifyContent::SpaceBetween,
                    padding: UiRect { left: Val::Px(26.0), right: Val::Px(26.0), top: Val::Px(26.0), bottom: Val::Px(24.0) },
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor(LINE),
                BorderRadius::all(Val::Px(16.0)),
            ))
            .with_children(|k| {
                k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(14.0), ..default() })
                    .with_children(|left| {
                        left.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), ..default() })
                            .with_children(|r| {
                                r.spawn((
                                    Node {
                                        padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(INPUT),
                                    BorderColor(LINE),
                                    BorderRadius::all(Val::Px(6.0)),
                                ))
                                .with_children(|b| dyn_text(b, Dyn::ModuleBadge, f.m(15.0), MUTED));
                                dyn_text(r, Dyn::ModuleCategory, f.r(15.0), SOFT);
                            });
                        dyn_text(left, Dyn::ModuleTitle, f.b(25.0), WHITE);
                        left.spawn(Node::default()).with_children(|w| {
                            w.spawn((
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(8.0),
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(AMBER_BG),
                                BorderRadius::MAX,
                            ))
                            .with_children(|p| {
                                pill_dot(p, 6.0, AMBER);
                                text(p, "En cours", f.b(15.0), AMBER);
                            });
                        });
                    });

                k.spawn((
                    Button,
                    Node {
                        height: Val::Px(55.0),
                        padding: UiRect::horizontal(Val::Px(20.0)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(GOLD),
                    BorderRadius::all(Val::Px(8.0)),
                    Hover { base: GOLD, hover: GOLD_HOVER },
                    DashAction::Go(AppState::Formation),
                ))
                .with_children(|b| {
                    b.spawn((Text::new("Continuer "), f.b(18.0), TextColor(INK))).with_children(|t| {
                        t.spawn((TextSpan::new("→"), f.r(18.0), TextColor(INK)));
                    });
                });
            });
        });
}

// --- Annonces --------------------------------------------------------------
fn announcements(c: &mut ChildBuilder, f: &Fonts, art: &DashArt) {
    c.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, ..default() })
        .with_children(|col| {
            col.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), margin: UiRect::bottom(Val::Px(12.0)), ..default() })
                .with_children(|h| {
                    image(h, art.img("emoji_megaphone"), 17.0, 17.0);
                    text(h, "ANNONCES", f.b(15.0), SOFT);
                });
            col.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect { left: Val::Px(22.0), right: Val::Px(22.0), top: Val::Px(24.0), bottom: Val::Px(20.0) },
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor(GOLD),
                BorderRadius::all(Val::Px(16.0)),
            ))
            .with_children(|k| {
                k.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() })
                    .with_children(|t| {
                        image(t, art.img("emoji_pin"), 22.0, 22.0);
                        text(t, "Bienvenue à l'Académie de Pilotage Virtuelle", f.b(21.0), WHITE);
                        icon(t, art.img("icon_plane"), 20.0, GOLD);
                    });
                text(
                    k,
                    "Les vols encadrés sont ouverts : commence par le « Premier tour de piste », puis valide le quiz « Portance et décrochage ».",
                    f.r(18.0),
                    SOFT,
                );
                text(k, "Équipe pédagogique APV · base de Brazzaville (FCBB)", f.r(15.0), DIM);
            });
        });
}

// ---------------------------------------------------------------------------
// Systèmes.
// ---------------------------------------------------------------------------
fn dash_clicks(
    q: Query<(&Interaction, &DashAction), Changed<Interaction>>,
    session: Res<net::Session>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: EventWriter<AppExit>,
) {
    for (i, action) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match *action {
            DashAction::Go(AppState::MainMenu) | DashAction::Nothing => {}
            DashAction::Go(s) => next.set(s),
            DashAction::Quit => {
                if session.is_authed() {
                    session.logout();
                    next.set(AppState::Accueil);
                } else {
                    exit.send(AppExit::Success);
                }
            }
        }
    }
}

fn dash_hover(mut q: Query<(&Interaction, &Hover, &mut BackgroundColor), Changed<Interaction>>) {
    for (i, h, mut bg) in &mut q {
        bg.0 = match i {
            Interaction::Hovered | Interaction::Pressed => h.hover,
            Interaction::None => h.base,
        };
    }
}

fn dash_tooltips(
    buttons: Query<(&Interaction, &Children), Changed<Interaction>>,
    mut tips: Query<&mut Node, With<Tooltip>>,
) {
    for (i, children) in &buttons {
        for child in children.iter() {
            if let Ok(mut node) = tips.get_mut(*child) {
                node.display = if *i == Interaction::None { Display::None } else { Display::Flex };
            }
        }
    }
}

fn dash_scroll(mut wheel: EventReader<MouseWheel>, mut q: Query<&mut ScrollPosition, With<DashScroll>>) {
    let mut dy = 0.0;
    for e in wheel.read() {
        dy += match e.unit {
            MouseScrollUnit::Line => e.y * 56.0,
            MouseScrollUnit::Pixel => e.y,
        };
    }
    if dy == 0.0 {
        return;
    }
    for mut sp in &mut q {
        // La mise en page limite ensuite le défilement à la hauteur du contenu.
        sp.offset_y = (sp.offset_y - dy).max(0.0);
    }
}

/// Code court d'une leçon, façon « PL01 » : 2 lettres du module + rang.
fn lesson_badge(lessons: &[net::LessonDto], idx: usize) -> String {
    let Some(l) = lessons.get(idx) else { return "—".into() };
    let letters: String = l
        .module
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let rank = lessons[..=idx].iter().filter(|x| x.module == l.module).count();
    format!("{letters}{rank:02}")
}

fn dash_values(
    career: Res<Career>,
    session: Res<net::Session>,
    backend: Res<net::Backend>,
    mut texts: Query<(&Dyn, &mut Text)>,
    mut colors: Query<(&Dyn, &mut TextColor)>,
    mut fill: Query<&mut Node, With<LevelFill>>,
    mut pill: Query<&mut BackgroundColor, (With<RecencyPill>, Without<RecencyDot>)>,
    mut dot: Query<&mut BackgroundColor, (With<RecencyDot>, Without<RecencyPill>)>,
) {
    let name = if session.is_authed() {
        session.username().to_uppercase()
    } else {
        "INVITÉ".to_string()
    };
    let licence = career.licence().to_string();
    let lessons = pages::formation_lessons(&backend);
    let lesson = lessons.first();
    // Licences obtenues : LAPL à 1500 XP, PPL à 4000 XP (voir `Career::licence`).
    let licences = (career.xp >= 1500) as u32 + (career.xp >= 4000) as u32;
    let recent = career.recent_landings();
    let recency_ok = recent >= 3;

    for (d, mut t) in &mut texts {
        let v = match d {
            Dyn::HeaderName | Dyn::Name => name.clone(),
            Dyn::HeaderLicence | Dyn::Licence => licence.clone(),
            Dyn::Credits => format!("{} cr", career.credits),
            Dyn::Rank => career.rank().to_string(),
            Dyn::Hours => format!("{} h", pages::decimal(career.flight_minutes / 60.0, 1)),
            Dyn::Missions => format!("{} / {}", career.completed.len(), career.mission_total()),
            Dyn::Recency => {
                if recency_ok {
                    format!("Récence OK · {recent} atterrissages")
                } else {
                    format!("Récence : {recent}/3 atterrissages")
                }
            }
            Dyn::Level => career.level().to_string(),
            Dyn::LevelPct => format!("{}%", career.level_pct()),
            // Missions restantes + l'annonce de l'académie.
            Dyn::Notifs => (career.pending_missions() + 1).to_string(),
            Dyn::CountMissions => career.completed.len().to_string(),
            Dyn::CountLicences => licences.to_string(),
            Dyn::CountFlights => career.flights.to_string(),
            Dyn::ModuleBadge => lesson_badge(&lessons, 0),
            Dyn::ModuleCategory => lesson.map(|l| pages::module_label(&l.module).to_string()).unwrap_or_default(),
            Dyn::ModuleTitle => lesson.map(|l| l.title.clone()).unwrap_or_default(),
        };
        if t.0 != v {
            t.0 = v;
        }
    }

    let pct = career.level_pct() as f32;
    for mut n in &mut fill {
        if n.width != Val::Percent(pct) {
            n.width = Val::Percent(pct);
        }
    }

    // Couleurs de la pastille de récence.
    let (fg, bg) = if recency_ok { (GREEN, GREEN_BG) } else { (RED, RED_BG) };
    for (d, mut c) in &mut colors {
        if *d == Dyn::Recency && c.0 != fg {
            c.0 = fg;
        }
    }
    for mut b in &mut pill {
        if b.0 != bg {
            b.0 = bg;
        }
    }
    for mut b in &mut dot {
        if b.0 != fg {
            b.0 = fg;
        }
    }
}

// ---------------------------------------------------------------------------
// Radar des compétences : polygone calculé selon la progression.
// ---------------------------------------------------------------------------
/// Compétences (0..1) dans l'ordre des sommets : Décollage, Navigation,
/// Atterrissage, Météo, Procédures.
fn skills(career: &Career, syllabus_pct: Option<i32>) -> [f32; 5] {
    let done = |id: &str| if career.has_completed(id) { 1.0 } else { 0.0 };
    let theory = syllabus_pct.unwrap_or(0).clamp(0, 100) as f32 / 100.0;
    // Pratique : chaque mission réussie nourrit les compétences qu'elle travaille.
    let flights = (career.flights as f32 / 20.0).min(1.0);
    let raw = [
        0.45 * done("circuit") + 0.25 * done("montee") + 0.3 * flights,
        0.6 * done("montee") + 0.2 * done("approche") + 0.2 * theory,
        0.35 * done("circuit") + 0.45 * done("approche") + 0.2 * flights,
        0.3 * done("montee") + 0.7 * theory,
        0.2 * done("circuit") + 0.4 * done("approche") + 0.4 * theory,
    ];
    // Plancher : un petit pentagone reste visible au centre (comme sur le web).
    raw.map(|v| v.clamp(0.075, 1.0))
}

/// Dessine le polygone des compétences (fond transparent, même repère que
/// `radar.png` : 640 × 520, centre (320, 256), rayon 204).
fn radar_data_image(values: [f32; 5]) -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const W: usize = 640;
    const H: usize = 520;
    let (cx, cy, r) = (320.0_f32, 256.0_f32, 204.0_f32);
    let pts: Vec<Vec2> = values
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 5.0;
            Vec2::new(cx + v * r * a.cos(), cy + v * r * a.sin())
        })
        .collect();

    let inside = |p: Vec2| {
        let mut c = false;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                c = !c;
            }
        }
        c
    };
    let edge_dist = |p: Vec2| {
        (0..pts.len())
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                (a + ab * t).distance(p)
            })
            .fold(f32::MAX, f32::min)
    };

    let mut data = vec![0u8; W * H * 4];
    let (minx, maxx) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
    let (miny, maxy) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    let x0 = (minx - 6.0).max(0.0) as usize;
    let x1 = ((maxx + 6.0) as usize).min(W - 1);
    let y0 = (miny - 6.0).max(0.0) as usize;
    let y1 = ((maxy + 6.0) as usize).min(H - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            // Couverture du remplissage sur 4 sous-échantillons (anticrénelage).
            let mut cover = 0.0;
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                if inside(Vec2::new(x as f32 + dx, y as f32 + dy)) {
                    cover += 0.25;
                }
            }
            let stroke = (2.9 - edge_dist(Vec2::new(x as f32 + 0.5, y as f32 + 0.5))).clamp(0.0, 1.0);
            let a = (cover * 0.35_f32).max(stroke);
            if a > 0.0 {
                let i = (y * W + x) * 4;
                data[i..i + 4].copy_from_slice(&[212, 175, 55, (a * 255.0).round() as u8]);
            }
        }
    }
    Image::new(
        Extent3d { width: W as u32, height: H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
