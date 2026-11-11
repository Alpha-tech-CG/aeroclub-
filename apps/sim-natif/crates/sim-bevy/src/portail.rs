//! Portail d'entrée du jeu : page d'**accueil** puis **connexion** /
//! **création de compte**, sur le modèle des pages web « APV Flight Academy ».
//!
//! Utilisable à la souris (boutons, champs cliquables) ou au clavier.
//! Le visuel (ciel de crépuscule + piste en perspective) est dessiné en
//! interface, sans aucune image externe : zéro question de licence.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::net::{self, AuthMode};
use crate::pages::{AppState, UiFonts};

// ---------------------------------------------------------------------------
// Palette (reprise des pages web : bleu nuit, bleu ciel, orange).
// ---------------------------------------------------------------------------
const P_BG: Color = Color::srgb(0.012, 0.027, 0.071);
const P_CARD: Color = Color::srgb(0.043, 0.075, 0.169);
const P_BORDER: Color = Color::srgb(0.118, 0.161, 0.231);
const P_INPUT: Color = Color::srgb(0.01, 0.025, 0.065);
const WHITE: Color = Color::srgb(0.97, 0.98, 1.0);
const SLATE: Color = Color::srgb(0.58, 0.64, 0.72);
const SLATE_DIM: Color = Color::srgb(0.36, 0.42, 0.52);
const SKY: Color = Color::srgb(0.22, 0.74, 0.97);
const SKY_BTN: Color = Color::srgb(0.055, 0.60, 0.88);
const SKY_BTN_HOVER: Color = Color::srgb(0.10, 0.68, 0.96);
const ORANGE: Color = Color::srgb(0.976, 0.451, 0.086);
const ORANGE_HOVER: Color = Color::srgb(1.0, 0.56, 0.20);
const EMERALD: Color = Color::srgb(0.204, 0.827, 0.6);
const AMBER: Color = Color::srgb(0.98, 0.75, 0.14);
const RED_TXT: Color = Color::srgb(0.99, 0.62, 0.62);

const USER_MAX: usize = 40;
const PASS_MAX: usize = 100;

// ---------------------------------------------------------------------------
// Ressources et composants.
// ---------------------------------------------------------------------------
#[derive(Resource, Default)]
struct AuthForm {
    username: String,
    password: String,
    field: usize, // 0 = identifiant, 1 = mot de passe
    local_error: String,
    submitted: bool,
}

/// Ce que déclenche un bouton (clic) ou son raccourci clavier.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    GoLogin,
    GoRegister,
    Guest,
    Home,
    Submit,
    Focus(usize),
}

/// Couleurs d'un bouton au repos / au survol.
#[derive(Component)]
struct BtnStyle {
    base: Color,
    hover: Color,
}

#[derive(Component)]
struct FieldBox(usize);

#[derive(Component)]
struct FieldText(usize);

#[derive(Component)]
struct FormStatus;

#[derive(Component)]
struct SubmitLabel;

/// Pastille d'état du serveur (texte + point coloré).
#[derive(Component)]
struct NetPillText;

#[derive(Component)]
struct NetPillDot;

#[derive(Component)]
struct NetPillBox;

pub struct PortailPlugin;

impl Plugin for PortailPlugin {
    fn build(&self, app: &mut App) {
        // Visuels préparés dès la construction : l'accueil (état initial) est
        // créé avant le Startup.
        build_art(app);
        app.init_resource::<AuthForm>()
            .add_systems(OnEnter(AppState::Accueil), enter_accueil)
            .add_systems(
                OnEnter(AppState::Login),
                |c: Commands, f: Res<UiFonts>, a: Res<PortalArt>, form: ResMut<AuthForm>| {
                    enter_auth(c, f, a, form, AuthMode::Login)
                },
            )
            .add_systems(
                OnEnter(AppState::Register),
                |c: Commands, f: Res<UiFonts>, a: Res<PortalArt>, form: ResMut<AuthForm>| {
                    enter_auth(c, f, a, form, AuthMode::Register)
                },
            )
            .add_systems(PostUpdate, fit_cover.after(bevy::ui::UiSystem::Layout))
            // Toujours actifs : boutons (coût nul sans interface) et lecture
            // clavier (vide la file même hors page → pas de frappe fantôme).
            .add_systems(Update, (button_visuals, button_actions, auth_keyboard))
            .add_systems(Update, accueil_keys.run_if(in_state(AppState::Accueil)))
            .add_systems(
                Update,
                update_auth_page.run_if(in_state(AppState::Login).or(in_state(AppState::Register))),
            )
            .add_systems(Update, update_net_pill);
    }
}

// ---------------------------------------------------------------------------
// Petits constructeurs d'interface.
// ---------------------------------------------------------------------------
fn tf(fonts: &UiFonts, size: f32) -> TextFont {
    TextFont { font: fonts.ui.clone(), font_size: size, ..default() }
}

/// Police à chasse fixe (FiraMono, police par défaut) pour les codes METAR.
fn mono(size: f32) -> TextFont {
    TextFont { font_size: size, ..default() }
}

fn dot(p: &mut ChildBuilder, size: f32, color: Color) {
    p.spawn((
        Node { width: Val::Px(size), height: Val::Px(size), ..default() },
        BackgroundColor(color),
        BorderRadius::MAX,
    ));
}

/// Bouton plein ou à contour. `outline` = transparent avec bordure.
fn button(
    p: &mut ChildBuilder,
    fonts: &UiFonts,
    label: &str,
    action: Action,
    (base, hover, text): (Color, Color, Color),
    outline: bool,
    size: f32,
    pad: (f32, f32),
) {
    p.spawn((
        Button,
        Node {
            padding: UiRect::axes(Val::Px(pad.0), Val::Px(pad.1)),
            border: UiRect::all(Val::Px(if outline { 1.0 } else { 0.0 })),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(base),
        BorderColor(if outline { Color::srgb(0.23, 0.27, 0.33) } else { Color::NONE }),
        BorderRadius::all(Val::Px(10.0)),
        BtnStyle { base, hover },
        action,
    ))
    .with_children(|b| {
        b.spawn((Text::new(label), tf(fonts, size), TextColor(text)));
    });
}

const FILLED_ORANGE: (Color, Color, Color) = (ORANGE, ORANGE_HOVER, Color::srgb(0.12, 0.05, 0.0));
const FILLED_SKY: (Color, Color, Color) = (SKY_BTN, SKY_BTN_HOVER, WHITE);
const GHOST: (Color, Color, Color) = (Color::NONE, Color::srgba(1.0, 1.0, 1.0, 0.06), WHITE);

/// Logo « APV » + nom de l'académie + badge BRAZZAVILLE.
fn brand(p: &mut ChildBuilder, fonts: &UiFonts) {
    p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..default() })
        .with_children(|row| {
            row.spawn((
                Node {
                    width: Val::Px(42.0),
                    height: Val::Px(42.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(SKY_BTN),
                BorderRadius::all(Val::Px(11.0)),
            ))
            .with_children(|l| {
                l.spawn((Text::new("APV"), tf(fonts, 14.0), TextColor(WHITE)));
            });
            row.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                c.spawn((Text::new("APV FLIGHT ACADEMY"), tf(fonts, 17.0), TextColor(WHITE)));
                c.spawn((Text::new("Académie de Pilotage Virtuelle"), tf(fonts, 12.0), TextColor(SLATE)));
            });
            row.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    margin: UiRect::left(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(SKY.with_alpha(0.10)),
                BorderColor(SKY.with_alpha(0.35)),
                BorderRadius::all(Val::Px(6.0)),
            ))
            .with_children(|b| {
                b.spawn((Text::new("BRAZZAVILLE"), mono(11.0), TextColor(SKY)));
            });
        });
}

/// Pastille arrondie : point coloré + texte (mono).
fn pill(p: &mut ChildBuilder, text: &str, color: Color, dynamic: bool) {
    let mut e = p.spawn((
        Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(color.with_alpha(0.10)),
        BorderColor(color.with_alpha(0.32)),
        BorderRadius::MAX,
    ));
    if dynamic {
        e.insert(NetPillBox);
    }
    e.with_children(|r| {
        if dynamic {
            r.spawn((
                Node { width: Val::Px(8.0), height: Val::Px(8.0), ..default() },
                BackgroundColor(color),
                BorderRadius::MAX,
                NetPillDot,
            ));
            r.spawn((Text::new(text), mono(12.0), TextColor(color), NetPillText));
        } else {
            dot(r, 8.0, color);
            r.spawn((Text::new(text), mono(12.0), TextColor(color)));
        }
    });
}

// ---------------------------------------------------------------------------
// Visuel : photo de cockpit (celle des pages web), recadrée « object-cover »,
// avec un voile sombre pour la lisibilité et des coins arrondis.
// ---------------------------------------------------------------------------
/// Photo embarquée dans le binaire (convertie en PNG : Bevy lit le PNG sans
/// dépendance supplémentaire). Source : apps/web/public/images/cockpit.jpeg.
const COCKPIT_PNG: &[u8] = include_bytes!("../assets/images/cockpit.png");

/// Visuels du portail, préparés une fois au lancement.
#[derive(Resource)]
struct PortalArt {
    photo: Handle<Image>,
    photo_size: Vec2,
    shade_left: Handle<Image>,
    shade_bottom: Handle<Image>,
    /// Quart de disque « inversé » (couleur du fond hors du coin arrondi).
    corner: Handle<Image>,
}

/// Image recadrée pour couvrir son nœud sans déformation, centrée sur `focus`
/// (0..1 dans la photo) — équivalent du `object-cover` CSS.
#[derive(Component)]
struct Cover {
    focus: Vec2,
}

fn rgba_image(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let k = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Dégradé d'opacité du fond `P_BG` (1 pixel d'épaisseur, étiré à l'affichage).
fn shade_image(horizontal: bool, alpha: impl Fn(f32) -> f32) -> Image {
    const N: u32 = 256;
    let mut data = Vec::with_capacity(N as usize * 4);
    for i in 0..N {
        let t = (i as f32 + 0.5) / N as f32;
        data.extend_from_slice(&[3, 7, 18, (alpha(t).clamp(0.0, 1.0) * 255.0).round() as u8]);
    }
    if horizontal {
        rgba_image(N, 1, data)
    } else {
        rgba_image(1, N, data)
    }
}

/// Coin arrondi haut-gauche : opaque (couleur du fond) hors du quart de cercle.
fn corner_image() -> Image {
    const R: u32 = 64;
    let mut data = Vec::with_capacity((R * R * 4) as usize);
    for y in 0..R {
        for x in 0..R {
            let d = ((R as f32 - x as f32 - 0.5).powi(2) + (R as f32 - y as f32 - 0.5).powi(2)).sqrt();
            let a = (d - R as f32 + 0.5).clamp(0.0, 1.0);
            data.extend_from_slice(&[3, 7, 18, (a * 255.0).round() as u8]);
        }
    }
    rgba_image(R, R, data)
}

fn build_art(app: &mut App) {
    let photo = Image::from_buffer(
        COCKPIT_PNG,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("photo cockpit illisible");
    let photo_size = photo.size().as_vec2();
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let art = PortalArt {
        photo: images.add(photo),
        photo_size,
        // Comme sur le web : bg-gradient-to-r from-90% via-90% to-35%.
        shade_left: images.add(shade_image(true, |t| 0.95 - 0.60 * smooth(0.0, 1.0, t))),
        // Comme sur le web : bg-gradient-to-t from-100% via-40% to-0%.
        shade_bottom: images.add(shade_image(false, |t| {
            if t < 0.5 {
                0.40 * smooth(0.0, 0.5, t)
            } else {
                0.40 + 0.58 * smooth(0.5, 1.0, t)
            }
        })),
        corner: images.add(corner_image()),
    };
    app.insert_resource(art);
}

fn absolute_fill() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    }
}

/// Photo + voile + coins arrondis, en fond du parent.
/// `corners` : rayon (px) des coins haut-g, haut-d, bas-g, bas-d (0 = droit).
fn photo_backdrop(p: &mut ChildBuilder, art: &PortalArt, focus: Vec2, shade_left: bool, corners: [f32; 4]) {
    p.spawn((absolute_fill(), ImageNode::new(art.photo.clone()), Cover { focus }));
    let shade = if shade_left { art.shade_left.clone() } else { art.shade_bottom.clone() };
    p.spawn((absolute_fill(), ImageNode::new(shade)));
    for (i, r) in corners.into_iter().enumerate() {
        if r <= 0.0 {
            continue;
        }
        let (right, bottom) = (i % 2 == 1, i >= 2);
        let mut node = Node {
            position_type: PositionType::Absolute,
            width: Val::Px(r),
            height: Val::Px(r),
            ..default()
        };
        if right {
            node.right = Val::Px(0.0);
        } else {
            node.left = Val::Px(0.0);
        }
        if bottom {
            node.bottom = Val::Px(0.0);
        } else {
            node.top = Val::Px(0.0);
        }
        let mut img = ImageNode::new(art.corner.clone());
        img.flip_x = right;
        img.flip_y = bottom;
        p.spawn((node, img));
    }
}

/// Ajuste le recadrage des photos à la taille réelle de leur nœud.
fn fit_cover(art: Res<PortalArt>, mut q: Query<(&ComputedNode, &Cover, &mut ImageNode)>) {
    for (computed, cover, mut img) in &mut q {
        let size = computed.size();
        if size.x <= 0.0 || size.y <= 0.0 {
            continue;
        }
        let src = art.photo_size;
        let aspect = size.x / size.y;
        let crop = if src.x / src.y > aspect {
            Vec2::new(src.y * aspect, src.y)
        } else {
            Vec2::new(src.x, src.x / aspect)
        };
        let center = (cover.focus * src).clamp(crop / 2.0, src - crop / 2.0);
        let rect = Rect::from_center_size(center, crop);
        if img.rect != Some(rect) {
            img.rect = Some(rect);
        }
    }
}

/// Racine de page : plein écran, opaque, colonne centrée.
fn page_root(commands: &mut Commands, state: AppState) -> Entity {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(28.0), Val::Px(18.0)),
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(P_BG),
            StateScoped(state),
        ))
        .id()
}

fn card_node() -> (BackgroundColor, BorderColor, BorderRadius) {
    (BackgroundColor(P_CARD), BorderColor(P_BORDER), BorderRadius::all(Val::Px(16.0)))
}

const MAX_W: f32 = 1180.0;

// ---------------------------------------------------------------------------
// Page : Accueil.
// ---------------------------------------------------------------------------
fn enter_accueil(mut commands: Commands, fonts: Res<UiFonts>, art: Res<PortalArt>) {
    let f = &*fonts;
    let root = page_root(&mut commands, AppState::Accueil);
    commands.entity(root).with_children(|page| {
        // Bandeau d'état station.
        page.spawn(Node {
            width: Val::Percent(100.0),
            max_width: Val::Px(MAX_W),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|bar| {
            pill(bar, "STATION MAYA-MAYA (FCBB)", EMERALD, false);
            bar.spawn((
                Text::new("QNH 1013 hPa · VENT 230/06 kt · CAVOK · PISTE 23"),
                mono(12.0),
                TextColor(SLATE),
            ));
        });

        // En-tête : marque + boutons de compte.
        page.spawn((
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(MAX_W),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(20.0), Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            card_node(),
        ))
        .with_children(|h| {
            brand(h, f);
            h.spawn(Node { column_gap: Val::Px(10.0), ..default() }).with_children(|b| {
                button(b, f, "Connexion", Action::GoLogin, GHOST, true, 15.0, (18.0, 9.0));
                button(b, f, "Créer un compte", Action::GoRegister, FILLED_SKY, false, 15.0, (18.0, 9.0));
            });
        });

        // Héros.
        page.spawn((
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(MAX_W),
                flex_grow: 1.0,
                min_height: Val::Px(330.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(48.0), Val::Px(30.0)),
                ..default()
            },
            BorderRadius::all(Val::Px(20.0)),
        ))
        .with_children(|hero| {
            photo_backdrop(hero, &art, Vec2::new(0.5, 0.42), true, [20.0; 4]);
            hero.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                max_width: Val::Px(640.0),
                ..default()
            })
            .with_children(|c| {
                c.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                        align_self: AlignSelf::FlexStart,
                        ..default()
                    },
                    BackgroundColor(SKY.with_alpha(0.12)),
                    BorderRadius::all(Val::Px(6.0)),
                ))
                .with_children(|b| {
                    b.spawn((Text::new("Brazzaville · Maya-Maya"), tf(f, 13.0), TextColor(SKY)));
                });
                c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                    t.spawn((Text::new("Apprenez à piloter,"), tf(f, 50.0), TextColor(WHITE)));
                    t.spawn((Text::new("depuis votre ordinateur."), tf(f, 50.0), TextColor(SKY)));
                });
                c.spawn((
                    Text::new(
                        "Cours en salle de classe, quiz de validation, vols sur simulateur \
                         et carnet de vol : toute votre formation au même endroit.",
                    ),
                    tf(f, 17.0),
                    TextColor(Color::srgb(0.80, 0.84, 0.90)),
                ));
                c.spawn(Node { column_gap: Val::Px(12.0), margin: UiRect::top(Val::Px(6.0)), ..default() })
                    .with_children(|b| {
                        button(b, f, "Commencer gratuitement", Action::GoRegister, FILLED_ORANGE, false, 16.0, (22.0, 12.0));
                        button(b, f, "J'ai déjà un compte", Action::GoLogin, GHOST, true, 16.0, (22.0, 12.0));
                    });
                c.spawn((
                    Button,
                    Node {
                        padding: UiRect::vertical(Val::Px(2.0)),
                        align_self: AlignSelf::FlexStart,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BtnStyle { base: Color::NONE, hover: Color::NONE },
                    Action::Guest,
                ))
                .with_children(|g| {
                    g.spawn((Text::new("Continuer en invité (G) →"), tf(f, 14.0), TextColor(SLATE)));
                });
            });
        });

        // Chiffres clés (tous vrais pour ce simulateur).
        page.spawn(Node {
            width: Val::Percent(100.0),
            max_width: Val::Px(MAX_W),
            column_gap: Val::Px(12.0),
            ..default()
        })
        .with_children(|row| {
            for (value, label) in [
                ("3 avions", "Cessna 172 · PA-28 · DA40"),
                ("6 DDL", "Modèle de vol physique, testé"),
                ("Quiz 70 %", "Seuil de validation de chaque leçon"),
                ("Piste 23", "FCBB · Brazzaville Maya-Maya"),
            ] {
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(3.0),
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(12.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    card_node(),
                ))
                .with_children(|c| {
                    c.spawn((Text::new(value), tf(f, 22.0), TextColor(WHITE)));
                    c.spawn((Text::new(label), tf(f, 13.0), TextColor(SLATE)));
                });
            }
        });

        // Mention légale + raccourcis.
        page.spawn(Node {
            width: Val::Percent(100.0),
            max_width: Val::Px(MAX_W),
            justify_content: JustifyContent::SpaceBetween,
            column_gap: Val::Px(20.0),
            ..default()
        })
        .with_children(|r| {
            r.spawn((
                Text::new(
                    "Ce simulateur prépare au pilotage mais ne constitue pas une formation certifiée. \
                     Les heures sur simulateur ne comptent pas pour une licence PPL/LAPL.",
                ),
                tf(f, 12.0),
                TextColor(SLATE_DIM),
                Node { max_width: Val::Px(760.0), ..default() },
            ));
            r.spawn((
                Text::new("Entrée : connexion · N : nouveau compte · G : invité"),
                tf(f, 12.0),
                TextColor(SLATE_DIM),
            ));
        });
    });
}

fn accueil_keys(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<AppState>>) {
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        next.set(AppState::Login);
    } else if keys.just_pressed(KeyCode::KeyN) {
        next.set(AppState::Register);
    } else if keys.just_pressed(KeyCode::KeyG) {
        next.set(AppState::MainMenu);
    }
}

// ---------------------------------------------------------------------------
// Pages : Connexion / Création de compte (carte scindée visuel | formulaire).
// ---------------------------------------------------------------------------
fn enter_auth(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    art: Res<PortalArt>,
    mut form: ResMut<AuthForm>,
    mode: AuthMode,
) {
    form.password.clear();
    form.field = if form.username.is_empty() { 0 } else { 1 };
    form.local_error.clear();
    form.submitted = false;

    let f = &*fonts;
    let (state, kicker, title, subtitle, submit, footer_q, footer_link, footer_action) = match mode {
        AuthMode::Login => (
            AppState::Login,
            "Espace pilote",
            "Bon retour à bord",
            "Connectez-vous pour reprendre votre formation.",
            "Se connecter",
            "Pas encore de compte ?",
            "Créer un compte élève",
            Action::GoRegister,
        ),
        AuthMode::Register => (
            AppState::Register,
            "Nouvel élève",
            "Créez votre compte",
            "Quelques secondes pour commencer votre formation.",
            "Créer mon compte",
            "Déjà inscrit ?",
            "Se connecter",
            Action::GoLogin,
        ),
    };

    let root = page_root(&mut commands, state);
    commands.entity(root).with_children(|page| {
        // En-tête compact : marque + retour à l'accueil.
        page.spawn((
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(MAX_W),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(20.0), Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            card_node(),
        ))
        .with_children(|h| {
            brand(h, f);
            button(h, f, "← Accueil", Action::Home, GHOST, true, 15.0, (16.0, 8.0));
        });

        // Carte scindée.
        page.spawn((
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(1080.0),
                flex_grow: 1.0,
                max_height: Val::Px(580.0),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            card_node(),
        ))
        .with_children(|card| {
            // Gauche : visuel + promesse.
            card.spawn(Node {
                width: Val::Percent(50.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                padding: UiRect::all(Val::Px(32.0)),
                row_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|l| {
                // Recadrage centré sur la piste, comme le panneau web.
                photo_backdrop(l, &art, Vec2::new(0.50, 0.42), false, [15.0, 0.0, 15.0, 0.0]);
                l.spawn(Node::default()).with_children(|r| pill(r, "", EMERALD, true));
                l.spawn((Text::new("Votre cockpit, où que vous soyez."), tf(f, 28.0), TextColor(WHITE)));
                l.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() })
                    .with_children(|ul| {
                        for item in [
                            "Cours théoriques et quiz, même hors ligne",
                            "Cessna 172, PA-28 et DA40 au modèle de vol 6 DDL",
                            "Carnet de vol et progression enregistrés",
                        ] {
                            ul.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), ..default() })
                                .with_children(|li| {
                                    dot(li, 7.0, SKY);
                                    li.spawn((Text::new(item), tf(f, 15.0), TextColor(Color::srgb(0.88, 0.91, 0.95))));
                                });
                        }
                    });
            });

            // Droite : formulaire.
            card.spawn(Node {
                width: Val::Percent(50.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(44.0), Val::Px(30.0)),
                row_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|r| {
                r.spawn((Text::new(kicker), tf(f, 13.0), TextColor(SKY)));
                r.spawn((Text::new(title), tf(f, 32.0), TextColor(WHITE)));
                r.spawn((
                    Text::new(subtitle),
                    tf(f, 14.0),
                    TextColor(SLATE),
                    Node { margin: UiRect::bottom(Val::Px(14.0)), ..default() },
                ));
                let pass_label = match mode {
                    AuthMode::Login => "MOT DE PASSE",
                    AuthMode::Register => "MOT DE PASSE (8 CARACTÈRES MINIMUM)",
                };
                for (i, label) in [(0, "IDENTIFIANT"), (1, pass_label)] {
                    r.spawn((Text::new(label), mono(11.0), TextColor(SLATE)));
                    r.spawn((
                        Button,
                        Node {
                            width: Val::Percent(100.0),
                            // Hauteur fixe : un champ vide ne doit pas « sauter »
                            // au rythme du curseur clignotant.
                            height: Val::Px(50.0),
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(Val::Px(16.0), Val::Px(0.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            margin: UiRect::bottom(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(P_INPUT),
                        BorderColor(P_BORDER),
                        BorderRadius::all(Val::Px(12.0)),
                        BtnStyle { base: P_INPUT, hover: Color::srgb(0.02, 0.04, 0.09) },
                        Action::Focus(i),
                        FieldBox(i),
                    ))
                    .with_children(|b| {
                        b.spawn((Text::new(""), tf(f, 16.0), TextColor(WHITE), FieldText(i)));
                    });
                }
                r.spawn((
                    Text::new(""),
                    tf(f, 14.0),
                    TextColor(RED_TXT),
                    Node { min_height: Val::Px(20.0), ..default() },
                    FormStatus,
                ));
                r.spawn((
                    Button,
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::vertical(Val::Px(13.0)),
                        justify_content: JustifyContent::Center,
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(SKY_BTN),
                    BorderRadius::all(Val::Px(12.0)),
                    BtnStyle { base: SKY_BTN, hover: SKY_BTN_HOVER },
                    Action::Submit,
                ))
                .with_children(|b| {
                    b.spawn((Text::new(submit), tf(f, 16.0), TextColor(WHITE), SubmitLabel));
                });
                r.spawn(Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    margin: UiRect::top(Val::Px(14.0)),
                    ..default()
                })
                .with_children(|ft| {
                    ft.spawn((Text::new(footer_q), tf(f, 14.0), TextColor(SLATE)));
                    ft.spawn((
                        Button,
                        Node::default(),
                        BackgroundColor(Color::NONE),
                        BtnStyle { base: Color::NONE, hover: Color::NONE },
                        footer_action,
                    ))
                    .with_children(|a| {
                        a.spawn((Text::new(footer_link), tf(f, 14.0), TextColor(SKY)));
                    });
                });
                r.spawn((
                    Button,
                    Node { align_self: AlignSelf::Center, margin: UiRect::top(Val::Px(4.0)), ..default() },
                    BackgroundColor(Color::NONE),
                    BtnStyle { base: Color::NONE, hover: Color::NONE },
                    Action::Guest,
                ))
                .with_children(|a| {
                    a.spawn((Text::new("Continuer en invité"), tf(f, 13.0), TextColor(SLATE_DIM)));
                });
            });
        });

        page.spawn((
            Text::new("Tab : changer de champ · Entrée : valider · Échap : retour à l'accueil"),
            tf(f, 12.0),
            TextColor(SLATE_DIM),
        ));
    });
}

/// Valide localement puis lance la requête (connexion ou inscription).
fn submit(form: &mut AuthForm, session: &net::Session, mode: AuthMode) {
    form.local_error.clear();
    let user = form.username.trim().to_string();
    let n_user = user.chars().count();
    let n_pass = form.password.chars().count();
    let err = if user.is_empty() {
        Some("Saisissez votre identifiant.")
    } else if form.password.is_empty() {
        Some("Saisissez votre mot de passe.")
    } else if mode == AuthMode::Register && !(3..=USER_MAX).contains(&n_user) {
        Some("L'identifiant doit faire de 3 à 40 caractères.")
    } else if mode == AuthMode::Register && n_pass < 8 {
        Some("Le mot de passe doit faire au moins 8 caractères.")
    } else {
        None
    };
    if let Some(e) = err {
        form.local_error = e.to_string();
        return;
    }
    if session.auth_status() == net::AuthStatus::Pending {
        return;
    }
    form.submitted = true;
    match mode {
        AuthMode::Login => session.login(&user, &form.password),
        AuthMode::Register => session.register(&user, &form.password),
    }
}

fn current_mode(state: &AppState) -> Option<AuthMode> {
    match state {
        AppState::Login => Some(AuthMode::Login),
        AppState::Register => Some(AuthMode::Register),
        _ => None,
    }
}

/// Saisie au clavier. Lit TOUJOURS les évènements (même hors de ces pages),
/// sinon les touches tapées ailleurs (ex. « N » à l'accueil) seraient rejouées
/// dans le champ en arrivant sur la page.
fn auth_keyboard(
    mut events: EventReader<KeyboardInput>,
    state: Res<State<AppState>>,
    session: Res<net::Session>,
    mut form: ResMut<AuthForm>,
    mut next: ResMut<NextState<AppState>>,
) {
    let Some(mode) = current_mode(state.get()) else {
        events.clear();
        return;
    };
    for ev in events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        let field = form.field;
        match &ev.logical_key {
            Key::Enter => {
                if field == 0 && form.password.is_empty() && !form.username.is_empty() {
                    form.field = 1;
                } else {
                    submit(&mut form, &session, mode);
                }
            }
            Key::Escape => next.set(AppState::Accueil),
            Key::Tab | Key::ArrowDown | Key::ArrowUp => form.field = 1 - field,
            Key::Backspace => {
                if field == 0 {
                    form.username.pop();
                } else {
                    form.password.pop();
                }
            }
            Key::Space => push_char(&mut form, ' '),
            Key::Character(s) => {
                for c in s.chars().filter(|c| !c.is_control()) {
                    push_char(&mut form, c);
                }
            }
            _ => {}
        }
    }
}

fn push_char(form: &mut AuthForm, c: char) {
    form.local_error.clear();
    if form.field == 0 {
        if form.username.chars().count() < USER_MAX && !(c == ' ' && form.username.is_empty()) {
            form.username.push(c);
        }
    } else if form.password.chars().count() < PASS_MAX {
        form.password.push(c);
    }
}

fn button_visuals(mut q: Query<(&Interaction, &BtnStyle, &mut BackgroundColor), Changed<Interaction>>) {
    for (i, style, mut bg) in &mut q {
        bg.0 = match i {
            Interaction::Hovered | Interaction::Pressed => style.hover,
            Interaction::None => style.base,
        };
    }
}

fn button_actions(
    q: Query<(&Interaction, &Action), Changed<Interaction>>,
    state: Res<State<AppState>>,
    session: Res<net::Session>,
    mut form: ResMut<AuthForm>,
    mut next: ResMut<NextState<AppState>>,
) {
    for (i, action) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match *action {
            Action::GoLogin => next.set(AppState::Login),
            Action::GoRegister => next.set(AppState::Register),
            Action::Guest => next.set(AppState::MainMenu),
            Action::Home => next.set(AppState::Accueil),
            Action::Focus(n) => form.field = n,
            Action::Submit => {
                if let Some(mode) = current_mode(state.get()) {
                    submit(&mut form, &session, mode);
                }
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_auth_page(
    time: Res<Time>,
    session: Res<net::Session>,
    form: Res<AuthForm>,
    mut next: ResMut<NextState<AppState>>,
    mut fields: Query<(&FieldText, &mut Text, &mut TextColor), (Without<FormStatus>, Without<SubmitLabel>)>,
    mut boxes: Query<(&FieldBox, &mut BorderColor)>,
    mut status: Query<(&mut Text, &mut TextColor), (With<FormStatus>, Without<FieldText>, Without<SubmitLabel>)>,
    mut submit_label: Query<&mut Text, (With<SubmitLabel>, Without<FieldText>, Without<FormStatus>)>,
    state: Res<State<AppState>>,
) {
    let auth = session.auth_status();
    if form.submitted && auth == net::AuthStatus::Ok {
        next.set(AppState::MainMenu);
        return;
    }
    let caret = if (time.elapsed_secs() * 1.8) as i64 % 2 == 0 { "|" } else { "" };
    let register = *state.get() == AppState::Register;
    for (FieldText(i), mut text, mut color) in &mut fields {
        let focused = form.field == *i;
        let value = if *i == 0 { form.username.clone() } else { "•".repeat(form.password.chars().count()) };
        let (s, c) = if value.is_empty() && !focused {
            let ph = match (*i, register) {
                (0, _) => "ex. pilote.brazza",
                (_, true) => "8 caractères minimum",
                _ => "••••••••",
            };
            (ph.to_string(), SLATE_DIM)
        } else if focused {
            (format!("{value}{caret}"), WHITE)
        } else {
            (value, WHITE)
        };
        if text.0 != s {
            text.0 = s;
        }
        if color.0 != c {
            color.0 = c;
        }
    }
    for (FieldBox(i), mut border) in &mut boxes {
        let c = if form.field == *i { SKY } else { P_BORDER };
        if border.0 != c {
            border.0 = c;
        }
    }
    let (msg, c) = if !form.local_error.is_empty() {
        (form.local_error.clone(), RED_TXT)
    } else if form.submitted {
        match auth {
            net::AuthStatus::Pending => ("Connexion au serveur…".to_string(), SKY),
            net::AuthStatus::Failed => (session.auth_error(), RED_TXT),
            _ => (String::new(), SLATE),
        }
    } else {
        (String::new(), SLATE)
    };
    for (mut text, mut color) in &mut status {
        if text.0 != msg {
            text.0 = msg.clone();
        }
        if color.0 != c {
            color.0 = c;
        }
    }
    let pending = form.submitted && auth == net::AuthStatus::Pending;
    let label = match (pending, register) {
        (true, _) => "Patientez…",
        (false, true) => "Créer mon compte",
        (false, false) => "Se connecter",
    };
    for mut t in &mut submit_label {
        if t.0 != label {
            t.0 = label.to_string();
        }
    }
}

/// Pastille « serveur » : reflète l'état réel du backend.
fn update_net_pill(
    backend: Res<net::Backend>,
    mut texts: Query<(&mut Text, &mut TextColor), With<NetPillText>>,
    mut dots: Query<&mut BackgroundColor, (With<NetPillDot>, Without<NetPillBox>)>,
    mut boxes: Query<(&mut BackgroundColor, &mut BorderColor), (With<NetPillBox>, Without<NetPillDot>)>,
) {
    if texts.is_empty() {
        return;
    }
    let (s, c) = match &backend.status {
        net::BackendStatus::Connecting => ("CONNEXION AU SERVEUR…", AMBER),
        net::BackendStatus::Online(_) => ("SERVEUR EN LIGNE · FCBB", EMERALD),
        net::BackendStatus::Offline(_) => ("HORS LIGNE · MODE INVITÉ POSSIBLE", AMBER),
    };
    for (mut t, mut col) in &mut texts {
        if t.0 != s {
            t.0 = s.to_string();
        }
        if col.0 != c {
            col.0 = c;
        }
    }
    for mut bg in &mut dots {
        if bg.0 != c {
            bg.0 = c;
        }
    }
    for (mut bg, mut border) in &mut boxes {
        let (b, o) = (c.with_alpha(0.10), c.with_alpha(0.32));
        if bg.0 != b {
            bg.0 = b;
        }
        if border.0 != o {
            border.0 = o;
        }
    }
}
