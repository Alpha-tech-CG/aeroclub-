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
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::window::PrimaryWindow;

use crate::career::{relative_day, short_day, Career, LaunchRequest, PlannedFlight};
use crate::net;
use crate::pages::{self, AppState, UiFonts};

// ---------------------------------------------------------------------------
// Palette (mesurée sur les captures du tableau de bord web).
// ---------------------------------------------------------------------------
pub(crate) const PAGE: Color = Color::srgb(0.043, 0.090, 0.188); // #0b1730
pub(crate) const PANEL: Color = Color::srgb(0.071, 0.129, 0.247); // #12213f
pub(crate) const LINE: Color = Color::srgb(0.122, 0.196, 0.376); // #1f3260
pub(crate) const INPUT: Color = Color::srgb(0.059, 0.110, 0.220); // #0f1c38
pub(crate) const TRACK: Color = Color::srgb(0.141, 0.184, 0.271); // #242f45
pub(crate) const GOLD: Color = Color::srgb(0.831, 0.686, 0.216); // #d4af37
pub(crate) const GOLD_HOVER: Color = Color::srgb(0.878, 0.749, 0.310);
pub(crate) const ACTIVE_BG: Color = Color::srgb(0.176, 0.208, 0.243); // #2d353e
pub(crate) const HOVER_BG: Color = Color::srgb(0.106, 0.165, 0.290);
pub(crate) const WHITE: Color = Color::srgb(0.953, 0.961, 0.980); // #f3f5fa
pub(crate) const SOFT: Color = Color::srgb(0.773, 0.804, 0.878); // #c5cde0
pub(crate) const MUTED: Color = Color::srgb(0.663, 0.706, 0.800); // #a9b4cc
pub(crate) const FAINT: Color = Color::srgb(0.447, 0.510, 0.639); // #7282a3
pub(crate) const GREEN: Color = Color::srgb(0.133, 0.773, 0.369); // #22c55e
pub(crate) const RED: Color = Color::srgb(0.937, 0.267, 0.267); // #ef4444
pub(crate) const RED_BG: Color = Color::srgb(0.165, 0.118, 0.200); // #2a1e33
pub(crate) const GREEN_BG: Color = Color::srgb(0.059, 0.192, 0.204); // vert à 15 % sur le fond
pub(crate) const AMBER: Color = Color::srgb(0.961, 0.620, 0.043); // #f59e0b
pub(crate) const AMBER_BG: Color = Color::srgb(0.239, 0.212, 0.200);
pub(crate) const PILL: Color = Color::srgb(0.122, 0.176, 0.302);
pub(crate) const INK: Color = Color::srgb(0.043, 0.090, 0.188);

pub(crate) const SIDEBAR_W: f32 = 300.0;
pub(crate) const TOPBAR_H: f32 = 76.0;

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
pub(crate) struct DashArt {
    images: Vec<(&'static str, Handle<Image>)>,
    semi: Handle<Font>,
    mono: Handle<Font>,
}

impl DashArt {
    pub(crate) fn img(&self, name: &str) -> Handle<Image> {
        self.images
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, h)| h.clone())
            .unwrap_or_default()
    }
}

/// Polices de la page : Inter (normal / semi-gras) et JetBrains Mono.
#[derive(Clone)]
pub(crate) struct Fonts {
    pub(crate) reg: Handle<Font>,
    pub(crate) semi: Handle<Font>,
    pub(crate) mono: Handle<Font>,
}

impl Fonts {
    pub(crate) fn r(&self, size: f32) -> TextFont {
        TextFont { font: self.reg.clone(), font_size: size, ..default() }
    }
    pub(crate) fn b(&self, size: f32) -> TextFont {
        TextFont { font: self.semi.clone(), font_size: size, ..default() }
    }
    pub(crate) fn m(&self, size: f32) -> TextFont {
        TextFont { font: self.mono.clone(), font_size: size, ..default() }
    }
}

// ---------------------------------------------------------------------------
// Composants.
// ---------------------------------------------------------------------------
/// Ce que fait un élément cliquable.
#[derive(Component, Clone, Copy)]
pub(crate) enum DashAction {
    Go(AppState),
    /// Lancer le n-ième vol planifié (liste `Career::upcoming`).
    Launch(usize),
    /// Annuler le n-ième vol planifié.
    Cancel(usize),
    /// Ouvrir la n-ième leçon (et démarrer son quiz si `true`).
    Lesson(usize, bool),
    /// Clic dans le champ de recherche.
    FocusSearch,
    /// Action propre à une page (voir `screens::Act`).
    Screen(crate::screens::Act),
    /// « Quitter » : déconnexion (ou fermeture du jeu en mode invité).
    Quit,
    /// Tableau de bord : effacer les cartes pour ne garder que la cinématique.
    Cinema,
    /// Élément décoratif (pas encore de page derrière).
    Nothing,
}

/// Couleurs de fond au repos / au survol.
#[derive(Component, Clone, Copy)]
pub(crate) struct Hover {
    pub(crate) base: Color,
    pub(crate) hover: Color,
}

/// Info-bulle d'un bouton de la barre latérale (affichée au survol).
#[derive(Component)]
struct Tooltip;

/// Zone qui défile à la molette.
#[derive(Component)]
struct DashScroll;

/// Remplissage de la barre de niveau.
#[derive(Component)]
pub(crate) struct LevelFill;

/// Contenu de la carte « Prochains vols » (reconstruit quand la liste change).
#[derive(Component)]
pub(crate) struct UpcomingList;

/// Contenu de la carte « Quiz » (reconstruit quand la liste change).
#[derive(Component)]
struct QuizList;

/// État de la recherche de la barre du haut.
#[derive(Resource, Default)]
pub(crate) struct SearchState {
    pub(crate) focused: bool,
    query: String,
    /// Premier résultat (ouvert par Entrée).
    first: Option<DashAction>,
    /// Action à exécuter (posée par Entrée, exécutée par `dash_clicks`).
    pending: Option<DashAction>,
}

#[derive(Component)]
pub(crate) struct SearchBox;

#[derive(Component)]
pub(crate) struct SearchText;

/// Champ de recherche sur fond clair (texte marine).
#[derive(Component)]
pub(crate) struct SearchClair;

#[derive(Component)]
pub(crate) struct SearchResults;

/// Texte dynamique (valeur lue dans la carrière / la session).
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum Dyn {
    HeaderName,
    HeaderLicence,
    Credits,
    Rank,
    Hours,
    Licence,
    Missions,
    Recency,
    Level,
    LevelPct,
    Notifs,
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
                    // Avatar : la photo du joueur si elle est fournie.
                    let img = if *name == "avatar" { custom_avatar().unwrap_or(img) } else { img };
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
            .init_resource::<SearchState>()
            .add_systems(Startup, maximize_window)
            .add_systems(OnEnter(AppState::MainMenu), enter_dashboard)
            // Pages « coque » à l'échelle 0,8 (cotes relevées à 125 %), les autres à 1.
            .add_systems(Update, shell_ui_scale)
            // Capture de dev : fonctionne sur n'importe quelle page.
            .add_systems(Update, dev_capture)
            .add_systems(
                Update,
                // `dash_lists` APRÈS la reconstruction des pages : sinon il remplit
                // une liste que la page vient de supprimer (plantage de Planifier).
                (search_input, dash_clicks, dash_hover, dash_tooltips, dash_scroll, dash_values, dash_lists.after(crate::screens::ReconstructionPages), search_view)
                    .run_if(any_with_component::<ShellRoot>),
            );
    }
}

/// Outil de développement : `ACADEMIE_CAPTURE=chemin.png` enregistre une
/// capture du tableau de bord puis ferme le jeu ; `ACADEMIE_SCROLL=px` fait
/// défiler la page avant la capture ; `ACADEMIE_SEARCH=texte` pré-remplit la
/// recherche. Sans ces variables : ne fait rien.
fn dev_capture(
    mut frame: Local<u32>,
    mut commands: Commands,
    mut scroll: Query<&mut ScrollPosition, With<DashScroll>>,
    mut search: ResMut<SearchState>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok(path) = std::env::var("ACADEMIE_CAPTURE") else { return };
    *frame += 1;
    if *frame == 20 {
        let y = std::env::var("ACADEMIE_SCROLL").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        for mut sp in &mut scroll {
            sp.offset_y = y;
        }
        // `ACADEMIE_SEARCH=texte` : champ de recherche pré-rempli (capture de la liste).
        if let Ok(q) = std::env::var("ACADEMIE_SEARCH") {
            search.focused = true;
            search.query = q;
        }
    }
    // `ACADEMIE_CAPTURE_TRAME=n` : image à capturer (défaut 90).
    let trame = std::env::var("ACADEMIE_CAPTURE_TRAME").ok().and_then(|v| v.parse().ok()).unwrap_or(90u32);
    if *frame == trame {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if *frame == trame + 70 {
        exit.send(AppExit::Success);
    }
}

/// Échelle de l'interface (0,8 sur les pages « coque », 1 ailleurs). Les cotes de ce fichier ont été relevées en
/// pixels physiques sur des captures prises à 125 % : ×0,8 (4/5) les ramène en
/// pixels CSS, donc à la taille exacte de la page web, quel que soit l'écran.
/// Les autres pages (portail, vol, pause) restent à 1.
fn shell_ui_scale(
    shell: Query<Has<Vitrine>, With<ShellRoot>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
) {
    let want = match shell.get_single() {
        Err(_) => 1.0,
        // Tableau de bord « vitrine » : maquette de 2240 × 1160, ajustée à la fenêtre.
        Ok(true) => window.get_single().map_or(0.8, |w| (w.width() / 2240.0).min(w.height() / 1160.0)),
        Ok(false) => 0.8,
    };
    if scale.0 != want {
        scale.0 = want;
    }
}

/// Photo du joueur : `<dossier de sauvegarde>/academie-pilotage/avatar.png`
/// (même dossier que `career.json`), recadrée au centre en carré et découpée
/// en disque. `None` si le fichier est absent ou illisible.
fn custom_avatar() -> Option<Image> {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let path = crate::career::data_dir().join("avatar.png");
    let bytes = std::fs::read(&path).ok()?;
    let img = match Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    ) {
        Ok(i) => i,
        Err(e) => {
            warn!("avatar {} illisible (PNG attendu) : {e}", path.display());
            return None;
        }
    };
    if img.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb {
        warn!("avatar {} : format non pris en charge", path.display());
        return None;
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let n = w.min(h);
    let (ox, oy) = ((w - n) / 2, (h - n) / 2);
    let r = n as f32 / 2.0;
    let mut data = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let src = ((y + oy) * w + (x + ox)) * 4;
            let dst = (y * n + x) * 4;
            data[dst..dst + 4].copy_from_slice(&img.data[src..src + 4]);
            // Bord du disque adouci sur un pixel.
            let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
            let a = (r - d + 0.5).clamp(0.0, 1.0);
            data[dst + 3] = (data[dst + 3] as f32 * a).round() as u8;
        }
    }
    info!("avatar personnalisé chargé : {}", path.display());
    Some(Image::new(
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ))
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
pub(crate) fn text(p: &mut ChildBuilder, s: &str, font: TextFont, color: Color) {
    p.spawn((Text::new(s), font, TextColor(color)));
}

pub(crate) fn dyn_text(p: &mut ChildBuilder, d: Dyn, font: TextFont, color: Color) {
    p.spawn((Text::new(""), font, TextColor(color), d));
}

pub(crate) fn icon(p: &mut ChildBuilder, img: Handle<Image>, size: f32, color: Color) {
    p.spawn((
        Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() },
        ImageNode::new(img).with_color(color),
    ));
}

pub(crate) fn image(p: &mut ChildBuilder, img: Handle<Image>, w: f32, h: f32) {
    p.spawn((
        Node { width: Val::Px(w), height: Val::Px(h), flex_shrink: 0.0, ..default() },
        ImageNode::new(img),
    ));
}

/// Carte standard (fond panneau, liseré, coins arrondis).
pub(crate) fn card(padding: UiRect) -> (Node, BackgroundColor, BorderColor, BorderRadius) {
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
pub(crate) fn section_header(p: &mut ChildBuilder, f: &Fonts, title: &str, link: Option<(&str, DashAction)>) {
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

pub(crate) fn pill_dot(p: &mut ChildBuilder, size: f32, color: Color) {
    p.spawn((
        Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() },
        BackgroundColor(color),
        BorderRadius::MAX,
    ));
}

// ---------------------------------------------------------------------------
// Construction de la page.
// ---------------------------------------------------------------------------
#[allow(clippy::too_many_arguments)]
fn enter_dashboard(
    mut commands: Commands,
    ui: Res<UiFonts>,
    art: Res<DashArt>,
    career: Res<Career>,
    session: Res<net::Session>,
    backend: Res<net::Backend>,
    mut images: ResMut<Assets<Image>>,
    mut search: ResMut<SearchState>,
    portrait: Res<crate::personnage::Portrait>,
) {
    *search = SearchState::default();
    let f = Fonts { reg: ui.ui.clone(), semi: art.semi.clone(), mono: art.mono.clone() };
    let lessons = pages::formation_lessons(&backend);
    let d = crate::tableau::donnees(&career, &lessons, skills(&career, session.syllabus_pct()), &mut images);
    // La cinématique de Maya-Maya sert de fond : pas de fond opaque ni de barre du haut.
    spawn_shell_vitrine(&mut commands, &f, &art, AppState::MainMenu, |c| {
        crate::tableau::contenu(c, &f, &art, portrait.image.clone(), &d);
    });
}

/// Racine d'une page « coque » (barre latérale + barre du haut + contenu défilant).
#[derive(Component)]
pub(crate) struct ShellRoot;

/// Coque « vitrine » (fond 3D, mise à l'échelle sur une maquette fixe).
#[derive(Component)]
pub(crate) struct Vitrine;

/// Polices de la page à partir des ressources (raccourci pour les autres modules).
pub(crate) fn fonts(ui: &UiFonts, art: &DashArt) -> Fonts {
    Fonts { reg: ui.ui.clone(), semi: art.semi.clone(), mono: art.mono.clone() }
}

/// Construit une page sur le modèle du site Alpha Academy : barre d'icônes à
/// gauche (l'entrée de `state` en surbrillance), barre du haut (recherche,
/// notifications, pilote), colonne centrale défilante où `content` ajoute ses
/// sections, et bouton de discussion flottant.
pub(crate) fn spawn_shell(
    commands: &mut Commands,
    f: &Fonts,
    art: &DashArt,
    state: AppState,
    content: impl FnOnce(&mut ChildBuilder),
) {
    coque(commands, f, art, state, false, content);
}

/// Fond d'une page « coque » : marine opaque, sauf là où la cinématique de
/// Maya-Maya passe derrière (page des cours) : voile marine translucide.
fn fond_coque(state: AppState) -> Color {
    if state == AppState::Formation {
        PAGE.with_alpha(0.58)
    } else {
        PAGE
    }
}

/// Coque « vitrine » : barre latérale seule, le reste de l'écran laisse voir
/// la scène 3D ; `content` place ses éléments en position absolue.
pub(crate) fn spawn_shell_vitrine(
    commands: &mut Commands,
    f: &Fonts,
    art: &DashArt,
    state: AppState,
    content: impl FnOnce(&mut ChildBuilder),
) {
    coque(commands, f, art, state, true, content);
}

fn coque(
    commands: &mut Commands,
    f: &Fonts,
    art: &DashArt,
    state: AppState,
    vitrine: bool,
    content: impl FnOnce(&mut ChildBuilder),
) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(if vitrine { Color::NONE } else { fond_coque(state) }),
            StateScoped(state),
            ShellRoot,
        ))
        .insert_if(Vitrine, || vitrine)
        // Dev : `ACADEMIE_SANS_UI=1` cache la page (captures de la scène 3D seule).
        .insert_if(Visibility::Hidden, || std::env::var("ACADEMIE_SANS_UI").is_ok())
        .with_children(|root| {
            sidebar(root, f, art, state);
            if vitrine {
                root.spawn(Node { flex_grow: 1.0, height: Val::Percent(100.0), ..default() }).with_children(content);
                return;
            }
            root.spawn(Node {
                flex_grow: 1.0,
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|main| {
                topbar(main, f, art);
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
                        .with_children(content);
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
/// Entrée de la barre latérale correspondant à une page.
fn nav_index(state: AppState) -> usize {
    match state {
        AppState::Formation => 1,
        AppState::Mission | AppState::Debrief => 2,
        AppState::Planner => 3,
        AppState::Selection => 4,
        AppState::Carnet => 5,
        AppState::Instructeur => 6,
        AppState::Options => 99,
        _ => 0,
    }
}

/// Barre latérale claire (blanc, marine, or) avec libellés, commune à toutes
/// les pages du jeu.
fn sidebar(root: &mut ChildBuilder, f: &Fonts, art: &DashArt, state: AppState) {
    use crate::tableau::{ENCRE, GRIS, PUCE};
    const FOND: Color = Color::srgb(0.965, 0.969, 0.978);
    let items: [(&str, &str, DashAction); 8] = [
        ("icon_house", "Tableau de bord", DashAction::Go(AppState::MainMenu)),
        ("icon_book", "Cours théoriques", DashAction::Go(AppState::Formation)),
        ("icon_route", "Vol encadré", DashAction::Go(AppState::Mission)),
        ("icon_calendar", "Planifier un vol", DashAction::Go(AppState::Planner)),
        ("icon_star", "Vol libre", DashAction::Go(AppState::Selection)),
        ("icon_file", "Carnet de vol", DashAction::Go(AppState::Carnet)),
        ("icon_users", "Espace instructeur", DashAction::Go(AppState::Instructeur)),
        ("icon_life_buoy", "Aide & commandes", DashAction::Go(AppState::Options)),
    ];
    let actif = nav_index(state);

    // Une ligne : pastille ronde + libellé (pastille marine et icône or si active).
    let ligne = |l: &mut ChildBuilder, img: &str, label: &str, action: DashAction, on: bool, extra: Option<Dyn>| {
        let base = if on { GOLD.with_alpha(0.16) } else { Color::NONE };
        l.spawn((
            Button,
            Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(16.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(base),
            BorderRadius::MAX,
            Hover { base, hover: if on { base } else { PUCE.with_alpha(0.6) } },
            action,
        ))
        .with_children(|b| {
            b.spawn((
                Node { width: Val::Px(50.0), height: Val::Px(50.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() },
                BackgroundColor(if on { ENCRE } else { PUCE }),
                BorderRadius::MAX,
            ))
            .with_children(|c| icon(c, art.img(img), 23.0, if on { GOLD } else { ENCRE }));
            text(b, label, if on { f.b(18.0) } else { f.r(18.0) }, if on { ENCRE } else { GRIS });
            if let Some(d) = extra {
                b.spawn((
                    Node { min_width: Val::Px(24.0), height: Val::Px(24.0), padding: UiRect::horizontal(Val::Px(6.0)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                    BackgroundColor(GOLD),
                    BorderRadius::MAX,
                ))
                .with_children(|n| dyn_text(n, d, f.b(13.0), ENCRE));
            }
        });
    };

    root.spawn((
        Node {
            width: Val::Px(SIDEBAR_W),
            height: Val::Percent(100.0),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            padding: UiRect { left: Val::Px(20.0), right: Val::Px(16.0), top: Val::Px(26.0), bottom: Val::Px(22.0) },
            row_gap: Val::Px(6.0),
            ..default()
        },
        BackgroundColor(FOND),
        GlobalZIndex(10),
    ))
    .with_children(|s| {
        // Logo.
        s.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(14.0), margin: UiRect::bottom(Val::Px(30.0)), ..default() })
            .with_children(|l| {
                l.spawn((
                    Node { width: Val::Px(56.0), height: Val::Px(56.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                    BackgroundColor(ENCRE),
                    BorderRadius::all(Val::Px(16.0)),
                ))
                .with_children(|c| icon(c, art.img("icon_plane"), 30.0, GOLD));
                l.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                    text(t, "APV Academy", f.b(25.0), ENCRE);
                    text(t, "Maya-Maya · FCBB", f.r(14.0), GRIS);
                });
            });
        for (i, (img, label, action)) in items.iter().enumerate() {
            ligne(s, img, label, *action, i == actif, None);
        }
        s.spawn(Node { flex_grow: 1.0, ..default() });
        ligne(s, "icon_bell", "Notifications", DashAction::Go(AppState::Mission), false, Some(Dyn::Notifs));
        ligne(s, "icon_users", "Paramètres", DashAction::Go(AppState::Options), actif == 99, None);
        // Pilote + Quitter.
        s.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(12.0), margin: UiRect::top(Val::Px(14.0)), padding: UiRect::left(Val::Px(6.0)), ..default() })
            .with_children(|p| {
                p.spawn((Node { width: Val::Px(50.0), height: Val::Px(50.0), overflow: Overflow::clip(), ..default() }, BorderRadius::MAX))
                    .with_children(|a| image(a, art.img("avatar"), 50.0, 50.0));
                p.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, ..default() }).with_children(|t| {
                    dyn_text(t, Dyn::HeaderName, f.b(16.0), ENCRE);
                    dyn_text(t, Dyn::HeaderLicence, f.r(14.0), GRIS);
                });
                p.spawn((Button, Node { padding: UiRect::all(Val::Px(6.0)), ..default() }, BackgroundColor(Color::NONE), DashAction::Quit))
                    .with_children(|q| text(q, "Quitter", f.b(14.0), GOLD_DIM_TEXT));
            });
    });
}

/// Or foncé lisible sur fond clair.
const GOLD_DIM_TEXT: Color = Color::srgb(0.62, 0.48, 0.08);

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
            Button,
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
            DashAction::FocusSearch,
            SearchBox,
        ))
        .with_children(|s| {
            icon(s, art.img("icon_search"), 18.0, FAINT);
            s.spawn((Text::new("Rechercher..."), f.r(17.0), TextColor(FAINT), SearchText));
            // Résultats (sous le champ, au-dessus de la page).
            s.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(48.0),
                    left: Val::Px(-1.0),
                    width: Val::Px(480.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(PAGE),
                BorderColor(LINE),
                BorderRadius::all(Val::Px(12.0)),
                GlobalZIndex(40),
                SearchResults,
            ));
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

// ---------------------------------------------------------------------------
// Systèmes.
// ---------------------------------------------------------------------------
#[allow(clippy::too_many_arguments)]
fn dash_clicks(
    q: Query<(&Interaction, &DashAction), Changed<Interaction>>,
    session: Res<net::Session>,
    backend: Res<net::Backend>,
    mut career: ResMut<Career>,
    mut launch: ResMut<LaunchRequest>,
    mut open: ResMut<pages::OpenLesson>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: EventWriter<AppExit>,
    mut search: ResMut<SearchState>,
    state: Res<State<AppState>>,
    mut acts: EventWriter<crate::screens::Act>,
    mut cinema: ResMut<crate::tableau::ModeCinema>,
) {
    let mut actions: Vec<DashAction> =
        q.iter().filter(|(i, _)| **i == Interaction::Pressed).map(|(_, a)| *a).collect();
    actions.extend(search.pending.take());
    for action in actions {
        // Tout clic hors du champ de recherche le referme.
        if !matches!(action, DashAction::FocusSearch) && search.focused {
            search.focused = false;
            search.query.clear();
        }
        match action {
            DashAction::FocusSearch => search.focused = true,
            DashAction::Cinema => cinema.0 = true,
            DashAction::Nothing => {}
            DashAction::Go(s) => {
                if *state.get() != s {
                    next.set(s);
                }
            }
            DashAction::Screen(a) => {
                acts.send(a);
            }
            DashAction::Launch(i) => {
                if let Some(p) = career.upcoming().get(i) {
                    launch.0 = Some(p.clone());
                }
            }
            DashAction::Cancel(i) => {
                if let Some(p) = career.upcoming().get(i).cloned() {
                    career.cancel_flight(&p);
                }
            }
            DashAction::Lesson(i, quiz) => {
                if let Some(l) = pages::formation_lessons(&backend).get(i) {
                    open.0 = Some((l.code.clone(), quiz));
                    next.set(AppState::Formation);
                }
            }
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
pub(crate) fn lesson_badge(lessons: &[net::LessonDto], idx: usize) -> String {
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
) {
    let name = if session.is_authed() {
        session.username().to_uppercase()
    } else {
        "INVITÉ".to_string()
    };
    let licence = career.licence().to_string();
    let lessons = pages::formation_lessons(&backend);
    let recent = career.recent_landings();
    let recency_ok = recent >= 3;

    for (d, mut t) in &mut texts {
        let v = match d {
            Dyn::HeaderName => name.clone(),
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
            Dyn::Notifs => (career.pending_missions() + pending_quizzes(&career, &lessons).len() + 1).to_string(),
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

    // Récence : rouge tant qu'il manque des atterrissages, verte sinon.
    let fg = if recency_ok { GREEN } else { RED };
    for (d, mut c) in &mut colors {
        if *d == Dyn::Recency && c.0 != fg {
            c.0 = fg;
        }
    }
}

// ---------------------------------------------------------------------------
// Radar des compétences : polygone calculé selon la progression.
// ---------------------------------------------------------------------------
/// Compétences (0..1) dans l'ordre des sommets : Décollage, Navigation,
/// Atterrissage, Météo, Procédures.
pub(crate) fn skills(career: &Career, syllabus_pct: Option<i32>) -> [f32; 5] {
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

// ---------------------------------------------------------------------------
// Quiz, leçon en cours, prochains vols.
// ---------------------------------------------------------------------------
/// Leçons dont le quiz n'est pas encore réussi (indices dans la liste des leçons).
pub(crate) fn pending_quizzes(career: &Career, lessons: &[net::LessonDto]) -> Vec<usize> {
    lessons
        .iter()
        .enumerate()
        .filter(|(_, l)| pages::quiz_len(&l.code) > 0 && !career.quiz_passed(&l.code))
        .map(|(i, _)| i)
        .collect()
}


/// Petit bouton : plein (or) ou discret (texte).
pub(crate) fn small_button(p: &mut ChildBuilder, f: &Fonts, label: &str, action: DashAction, primary: bool) {
    let (bg, hover, color) = if primary { (GOLD, GOLD_HOVER, INK) } else { (Color::NONE, HOVER_BG, MUTED) };
    p.spawn((
        Button,
        Node {
            padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(bg),
        BorderRadius::all(Val::Px(8.0)),
        Hover { base: bg, hover },
        action,
    ))
    .with_children(|b| text(b, label, f.b(15.0), color));
}

fn upcoming_rows(k: &mut ChildBuilder, f: &Fonts, upcoming: &[PlannedFlight]) {
    if upcoming.is_empty() {
        k.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(6.0),
            padding: UiRect::axes(Val::Px(20.0), Val::Px(14.0)),
            ..default()
        })
        .with_children(|t| {
            text(t, "Aucun vol planifié.", f.r(17.0), SOFT);
            small_button(t, f, "Planifier un vol", DashAction::Go(AppState::Planner), false);
        });
        return;
    }
    k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() })
        .with_children(|list| {
            for (i, p) in upcoming.iter().take(4).enumerate() {
                list.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(16.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(INPUT),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|row| {
                    // Bloc date.
                    row.spawn((
                        Node {
                            width: Val::Px(76.0),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::vertical(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(PAGE),
                        BorderRadius::all(Val::Px(10.0)),
                    ))
                    .with_children(|d| {
                        text(d, &short_day(p.day), f.b(13.0), GOLD);
                        text(d, &format!("{:02}:00", p.hour), f.m(16.0), WHITE);
                    });
                    // Titre + détail.
                    row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), flex_grow: 1.0, ..default() })
                        .with_children(|c| {
                            text(c, &p.title(), f.b(17.0), WHITE);
                            let kind = if p.is_mission() { "Mission encadrée" } else { "Vol libre" };
                            text(c, &format!("{} · {} · {}", relative_day(p.day), p.aircraft(), kind), f.r(14.0), MUTED);
                        });
                    small_button(row, f, "Lancer", DashAction::Launch(i), true);
                    small_button(row, f, "Annuler", DashAction::Cancel(i), false);
                });
            }
            if upcoming.len() > 4 {
                text(list, &format!("+ {} autres vols planifiés", upcoming.len() - 4), f.r(14.0), MUTED);
            }
        });
}

fn quiz_rows(k: &mut ChildBuilder, f: &Fonts, art: &DashArt, career: &Career, lessons: &[net::LessonDto], pending: &[usize]) {
    if pending.is_empty() {
        k.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(14.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(42.0)),
            ..default()
        })
        .with_children(|t| {
            image(t, art.img("emoji_relieved"), 46.0, 46.0);
            text(t, "Aucun quiz en attente.", f.r(17.0), SOFT);
        });
        return;
    }
    k.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() })
        .with_children(|list| {
            for &i in pending.iter().take(3) {
                let l = &lessons[i];
                list.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(INPUT),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|row| {
                    row.spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(PAGE),
                        BorderColor(LINE),
                        BorderRadius::all(Val::Px(6.0)),
                    ))
                    .with_children(|b| text(b, &lesson_badge(lessons, i), f.m(13.0), MUTED));
                    row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), flex_grow: 1.0, ..default() })
                        .with_children(|c| {
                            text(c, &l.title, f.b(15.0), WHITE);
                            let n = pages::quiz_len(&l.code);
                            let qs = if n > 1 { format!("{n} questions") } else { format!("{n} question") };
                            let detail = match career.quiz_score(&l.code) {
                                Some(s) => format!("{qs} · meilleur : {s} %"),
                                None => format!("{qs} · jamais passé"),
                            };
                            text(c, &detail, f.r(13.0), MUTED);
                        });
                    small_button(row, f, "Passer", DashAction::Lesson(i, true), true);
                });
            }
            if pending.len() > 3 {
                text(list, &format!("+ {} autres quiz", pending.len() - 3), f.r(14.0), MUTED);
            }
        });
}

/// Reconstruit les cartes « Prochains vols » et « Quiz » quand leur contenu change
/// (vol planifié, lancé ou annulé ; quiz réussi ; nouvelle page affichée).
#[allow(clippy::too_many_arguments)]
fn dash_lists(
    mut commands: Commands,
    career: Res<Career>,
    backend: Res<net::Backend>,
    ui: Res<UiFonts>,
    art: Res<DashArt>,
    up: Query<Entity, With<UpcomingList>>,
    quiz: Query<Entity, With<QuizList>>,
    mut signature: Local<String>,
) {
    let upcoming = career.upcoming();
    let lessons = pages::formation_lessons(&backend);
    let pending = pending_quizzes(&career, &lessons);
    let sig = format!(
        "{:?}{:?}{:?}{:?}{}",
        up.iter().collect::<Vec<_>>(),
        quiz.iter().collect::<Vec<_>>(),
        pending,
        career.quiz_best,
        upcoming.iter().map(|p| format!("{}/{}/{}", p.day, p.hour, p.title())).collect::<Vec<_>>().join("|"),
    );
    if *signature == sig {
        return;
    }
    *signature = sig;

    let f = Fonts { reg: ui.ui.clone(), semi: art.semi.clone(), mono: art.mono.clone() };
    for e in &up {
        commands.entity(e).despawn_descendants().with_children(|k| upcoming_rows(k, &f, &upcoming));
    }
    for e in &quiz {
        commands
            .entity(e)
            .despawn_descendants()
            .with_children(|k| quiz_rows(k, &f, &art, &career, &lessons, &pending));
    }
}

// ---------------------------------------------------------------------------
// Recherche : leçons, missions et pages du jeu.
// ---------------------------------------------------------------------------
/// Minuscules sans accents (« Décollage » → « decollage »).
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

/// Résultats : (type, libellé, action), au plus 7.
fn search_results(query: &str, career: &Career, lessons: &[net::LessonDto]) -> Vec<(&'static str, String, DashAction)> {
    let q = fold(query.trim());
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, l) in lessons.iter().enumerate() {
        let module = pages::module_label(&l.module).to_string();
        if fold(&l.title).contains(&q) || fold(&module).contains(&q) || fold(&l.code).contains(&q) {
            out.push(("Leçon", format!("{} · {}", l.title, module), DashAction::Lesson(i, false)));
        }
    }
    for (_, title) in career.mission_list() {
        if fold(&title).contains(&q) || "mission".contains(&q) {
            out.push(("Mission", title, DashAction::Go(AppState::Mission)));
        }
    }
    let pages: [(&str, AppState); 7] = [
        ("Cours théoriques", AppState::Formation),
        ("Missions · vol encadré", AppState::Mission),
        ("Planifier un vol", AppState::Planner),
        ("Vol libre", AppState::Selection),
        ("Carnet de vol", AppState::Carnet),
        ("Options et commandes", AppState::Options),
        ("Espace instructeur", AppState::Instructeur),
    ];
    for (title, state) in pages {
        if fold(title).contains(&q) {
            out.push(("Page", title.to_string(), DashAction::Go(state)));
        }
    }
    out.truncate(7);
    out
}

/// Frappe au clavier dans le champ de recherche (quand il a le focus).
fn search_input(mut events: EventReader<KeyboardInput>, mut search: ResMut<SearchState>) {
    for ev in events.read() {
        if !search.focused || ev.state != ButtonState::Pressed {
            continue;
        }
        match &ev.logical_key {
            Key::Character(c) if search.query.chars().count() < 40 => search.query.push_str(c.as_str()),
            Key::Space => search.query.push(' '),
            Key::Backspace => {
                search.query.pop();
            }
            Key::Escape => {
                search.query.clear();
                search.focused = false;
            }
            Key::Enter => search.pending = search.first,
            _ => {}
        }
    }
}

/// Affiche la saisie, le cadre actif et la liste des résultats.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn search_view(
    mut commands: Commands,
    mut search: ResMut<SearchState>,
    career: Res<Career>,
    backend: Res<net::Backend>,
    ui: Res<UiFonts>,
    art: Res<DashArt>,
    mut label: Query<(&mut Text, &mut TextColor, Has<SearchClair>), With<SearchText>>,
    mut frame: Query<(&mut BorderColor, Has<SearchClair>), With<SearchBox>>,
    mut panel: Query<(Entity, &mut Node), With<SearchResults>>,
    mut signature: Local<String>,
) {
    for (mut t, mut c, clair) in &mut label {
        let (shown, color) = if search.query.is_empty() {
            let p = match (search.focused, clair) {
                (true, _) => "Une leçon, une mission, une page…",
                (false, true) => "Comment puis-je t'aider ?",
                (false, false) => "Rechercher...",
            };
            (p.to_string(), if clair { crate::tableau::GRIS } else { FAINT })
        } else {
            (format!("{}|", search.query), if clair { crate::tableau::ENCRE } else { WHITE })
        };
        if t.0 != shown {
            t.0 = shown;
        }
        if c.0 != color {
            c.0 = color;
        }
    }
    for (mut b, clair) in &mut frame {
        let border = if search.focused { GOLD } else if clair { Color::NONE } else { LINE };
        if b.0 != border {
            b.0 = border;
        }
    }

    let lessons = pages::formation_lessons(&backend);
    let results = search_results(&search.query, &career, &lessons);
    search.first = results.first().map(|(_, _, a)| *a);

    let visible = search.focused && !search.query.trim().is_empty();
    let sig = format!("{:?}{}{}", panel.iter().map(|(e, _)| e).collect::<Vec<_>>(), visible, search.query);
    if *signature == sig {
        return;
    }
    *signature = sig;

    let f = Fonts { reg: ui.ui.clone(), semi: art.semi.clone(), mono: art.mono.clone() };
    for (e, mut node) in &mut panel {
        node.display = if visible { Display::Flex } else { Display::None };
        commands.entity(e).despawn_descendants().with_children(|list| {
            if results.is_empty() {
                list.spawn(Node { padding: UiRect::all(Val::Px(10.0)), ..default() })
                    .with_children(|t| text(t, "Aucun résultat.", f.r(15.0), MUTED));
            }
            for (i, (kind, title, action)) in results.iter().enumerate() {
                let base = if i == 0 { HOVER_BG } else { Color::NONE };
                list.spawn((
                    Button,
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(9.0)),
                        ..default()
                    },
                    BackgroundColor(base),
                    BorderRadius::all(Val::Px(8.0)),
                    Hover { base, hover: HOVER_BG },
                    *action,
                ))
                .with_children(|r| {
                    r.spawn(Node { width: Val::Px(62.0), flex_shrink: 0.0, ..default() })
                        .with_children(|k| text(k, kind, f.b(12.0), GOLD));
                    text(r, title, f.r(15.0), WHITE);
                });
            }
            if !results.is_empty() {
                list.spawn(Node { padding: UiRect::new(Val::Px(10.0), Val::Px(10.0), Val::Px(6.0), Val::Px(4.0)), ..default() })
                    .with_children(|t| text(t, "Entrée : ouvrir le premier résultat · Échap : fermer", f.r(12.0), FAINT));
            }
        });
    }
}
