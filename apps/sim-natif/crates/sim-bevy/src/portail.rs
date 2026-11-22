//! Portail d'entrée du jeu : page d'**accueil** puis **connexion** /
//! **création de compte**, sur le modèle des pages web « APV Flight Academy ».
//!
//! Utilisable à la souris (boutons, champs cliquables) ou au clavier. Le
//! visuel est la photo de cockpit des pages web (voir assets/images/README.md).
//! Inscription complète + confirmation par code (e-mail ou SMS).

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::net;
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

// ---------------------------------------------------------------------------
// Formulaires : champs, ressources et composants.
// ---------------------------------------------------------------------------
/// Champs des formulaires de compte. `Channel` et `Consent` ne sont pas des
/// zones de texte mais font partie de l'ordre de tabulation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum F {
    Email,
    Password,
    First,
    Last,
    Phone,
    Birth,
    Address,
    Confirm,
    Code,
    Channel,
    Consent,
}

const N_FIELDS: usize = 11;

impl F {
    fn idx(self) -> usize {
        self as usize
    }

    fn is_text(self) -> bool {
        !matches!(self, F::Channel | F::Consent)
    }

    fn label(self) -> &'static str {
        match self {
            F::Email => "E-MAIL",
            F::Password => "MOT DE PASSE",
            F::First => "PRÉNOM",
            F::Last => "NOM",
            F::Phone => "TÉLÉPHONE",
            F::Birth => "DATE DE NAISSANCE",
            F::Address => "ADRESSE",
            F::Confirm => "CONFIRMER LE MOT DE PASSE",
            F::Code => "CODE DE CONFIRMATION",
            F::Channel => "RECEVOIR LE CODE PAR",
            F::Consent => "",
        }
    }

    /// Nom lisible dans les messages d'erreur.
    fn name(self) -> &'static str {
        match self {
            F::Email => "E-mail",
            F::Password => "Mot de passe",
            F::First => "Prénom",
            F::Last => "Nom",
            F::Phone => "Téléphone",
            F::Birth => "Date de naissance",
            F::Address => "Adresse",
            F::Confirm => "Confirmation du mot de passe",
            F::Code => "Code",
            _ => "",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            F::Email => "vous@exemple.cg",
            F::Password => "8 caractères minimum",
            F::First => "Jean",
            F::Last => "Mabiala",
            F::Phone => "+242 06 123 45 67",
            F::Birth => "JJ/MM/AAAA",
            F::Address => "N°, rue, quartier, ville",
            F::Confirm => "Retapez le mot de passe",
            F::Code => "_ _ _ _ _ _",
            _ => "",
        }
    }

    /// Nombre de caractères visibles dans la case (au-delà : « …fin du texte »).
    fn visible(self) -> usize {
        match self {
            F::Address => 46,
            F::Birth => 12,
            F::Email | F::Password => 44,
            _ => 28,
        }
    }

    fn secret(self) -> bool {
        matches!(self, F::Password | F::Confirm)
    }
}

/// Saisie en cours (conservée d'une page à l'autre : l'e-mail tapé à
/// l'inscription pré-remplit la connexion).
#[derive(Resource)]
struct AuthForm {
    values: [String; N_FIELDS],
    focus: F,
    local_error: String,
    /// Vrai après un envoi depuis la page courante (n'affiche pas les messages
    /// d'une page précédente).
    submitted: bool,
    sms: bool,
    consent: bool,
}

impl Default for AuthForm {
    fn default() -> Self {
        Self {
            values: Default::default(),
            focus: F::Email,
            local_error: String::new(),
            submitted: false,
            sms: false,
            consent: false,
        }
    }
}

impl AuthForm {
    fn get(&self, f: F) -> &str {
        &self.values[f.idx()]
    }

    fn set(&mut self, f: F, v: String) {
        self.values[f.idx()] = v;
    }
}

/// Ordre de tabulation des champs selon la page.
fn order(state: AppState) -> &'static [F] {
    match state {
        AppState::Login => &[F::Email, F::Password],
        AppState::Register => &[
            F::First,
            F::Last,
            F::Email,
            F::Phone,
            F::Birth,
            F::Address,
            F::Password,
            F::Confirm,
            F::Channel,
            F::Consent,
        ],
        AppState::Verify => &[F::Code],
        _ => &[],
    }
}

/// Ce que déclenche un bouton (clic) ou son raccourci clavier.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    GoLogin,
    GoRegister,
    Guest,
    Home,
    Submit,
    Focus(F),
    SetSms(bool),
    ToggleConsent,
    Resend,
    SwitchChannel,
}

/// Couleurs d'un bouton au repos / au survol.
#[derive(Component)]
struct BtnStyle {
    base: Color,
    hover: Color,
}

#[derive(Component)]
struct FieldBox(F);

#[derive(Component)]
struct FieldText(F);

#[derive(Component)]
struct FormStatus;

#[derive(Component)]
struct SubmitLabel;

/// Bouton « E-mail » (false) / « SMS » (true) du choix du canal.
#[derive(Component)]
struct ChannelBtn(bool);

/// Case à cocher du consentement (le carré intérieur s'allume si coché).
#[derive(Component)]
struct ConsentTick;

/// Texte d'information de la page de confirmation (où le code a été envoyé).
#[derive(Component)]
struct VerifyInfo;

/// Libellé du lien « Recevoir par SMS / par e-mail ».
#[derive(Component)]
struct SwitchLabel;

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
        let auth_pages = in_state(AppState::Login)
            .or(in_state(AppState::Register))
            .or(in_state(AppState::Verify));
        app.init_resource::<AuthForm>()
            .add_systems(OnEnter(AppState::Accueil), enter_accueil)
            .add_systems(OnEnter(AppState::Login), enter_login)
            .add_systems(OnEnter(AppState::Register), enter_register)
            .add_systems(OnEnter(AppState::Verify), enter_verify)
            .add_systems(PostUpdate, fit_cover.after(bevy::ui::UiSystem::Layout))
            // Toujours actifs : boutons (coût nul sans interface) et lecture
            // clavier (vide la file même hors page → pas de frappe fantôme).
            .add_systems(Update, (button_visuals, button_actions, auth_keyboard).chain())
            .add_systems(Update, accueil_keys.run_if(in_state(AppState::Accueil)))
            .add_systems(Update, (update_fields, update_toggles, update_auth_status).run_if(auth_pages))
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
                ("1 avion maison", "Diam's PI 01"),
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
// Pages : Connexion / Création de compte / Confirmation par code.
// Carte scindée : photo à gauche, formulaire à droite.
// ---------------------------------------------------------------------------
/// En-tête compact (marque + retour à l'accueil) et carte scindée. Renvoie
/// rien : `form` construit la colonne de droite.
fn auth_shell(
    commands: &mut Commands,
    f: &UiFonts,
    art: &PortalArt,
    state: AppState,
    photo_pct: f32,
    hint: Option<&str>,
    form: impl FnOnce(&mut ChildBuilder),
) {
    let root = page_root(commands, state);
    commands.entity(root).with_children(|page| {
        page.spawn((
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(MAX_W),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(20.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            card_node(),
        ))
        .with_children(|h| {
            brand(h, f);
            button(h, f, "← Accueil", Action::Home, GHOST, true, 15.0, (16.0, 8.0));
        });

        page.spawn((
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(if state == AppState::Register { MAX_W } else { 1080.0 }),
                flex_grow: 1.0,
                max_height: Val::Px(if state == AppState::Register { 760.0 } else { 580.0 }),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            card_node(),
        ))
        .with_children(|card| {
            // Gauche : photo + promesse.
            card.spawn(Node {
                width: Val::Percent(photo_pct),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                padding: UiRect::all(Val::Px(28.0)),
                row_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|l| {
                photo_backdrop(l, art, Vec2::new(0.50, 0.42), false, [15.0, 0.0, 15.0, 0.0]);
                l.spawn(Node::default()).with_children(|r| pill(r, "", EMERALD, true));
                l.spawn((Text::new("Votre cockpit, où que vous soyez."), tf(f, 26.0), TextColor(WHITE)));
                l.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(7.0), ..default() })
                    .with_children(|ul| {
                        for item in [
                            "Cours théoriques et quiz, même hors ligne",
                            "Diam's PI 01, notre avion école, au modèle de vol 6 DDL",
                            "Carnet de vol et progression enregistrés",
                        ] {
                            ul.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), ..default() })
                                .with_children(|li| {
                                    dot(li, 7.0, SKY);
                                    li.spawn((Text::new(item), tf(f, 14.0), TextColor(Color::srgb(0.88, 0.91, 0.95))));
                                });
                        }
                    });
                l.spawn((Text::new(crate::fleet::AVERTISSEMENT_COURT), tf(f, 12.0), TextColor(Color::srgb(0.72, 0.76, 0.82))));
            });
            // Droite : formulaire.
            card.spawn(Node {
                width: Val::Percent(100.0 - photo_pct),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(40.0), Val::Px(22.0)),
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(form);
        });

        if let Some(hint) = hint {
            page.spawn((Text::new(hint), tf(f, 12.0), TextColor(SLATE_DIM)));
        }
    });
}

/// Titre de formulaire : sur-titre bleu, titre, sous-titre.
fn form_title(r: &mut ChildBuilder, f: &UiFonts, kicker: &str, title: &str, subtitle: &str, size: f32) {
    r.spawn((Text::new(kicker), tf(f, 13.0), TextColor(SKY)));
    r.spawn((Text::new(title), tf(f, size), TextColor(WHITE)));
    r.spawn((
        Text::new(subtitle),
        tf(f, 14.0),
        TextColor(SLATE),
        Node { margin: UiRect::bottom(Val::Px(8.0)), ..default() },
    ));
}

/// Un champ : libellé + case de saisie cliquable. `grow` = largeur relative
/// dans sa ligne.
fn field(p: &mut ChildBuilder, f: &UiFonts, id: F, grow: f32, height: f32, font: f32) {
    p.spawn(Node {
        flex_grow: grow,
        flex_basis: Val::Px(0.0),
        min_width: Val::Px(0.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(4.0),
        ..default()
    })
    .with_children(|c| {
        c.spawn((Text::new(id.label()), mono(11.0), TextColor(SLATE)));
        c.spawn((
            Button,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height),
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(14.0), Val::Px(0.0)),
                border: UiRect::all(Val::Px(1.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(P_INPUT),
            BorderColor(P_BORDER),
            BorderRadius::all(Val::Px(10.0)),
            BtnStyle { base: P_INPUT, hover: Color::srgb(0.02, 0.04, 0.09) },
            Action::Focus(id),
            FieldBox(id),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(""),
                tf(f, font),
                TextColor(WHITE),
                TextLayout::new_with_no_wrap(),
                FieldText(id),
            ));
        });
    });
}

fn row(p: &mut ChildBuilder, content: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node { column_gap: Val::Px(14.0), width: Val::Percent(100.0), ..default() })
        .with_children(content);
}

/// Ligne de message (erreur / information) sous le formulaire.
fn status_line(r: &mut ChildBuilder, f: &UiFonts) {
    r.spawn((
        Text::new(""),
        tf(f, 14.0),
        TextColor(RED_TXT),
        Node { min_height: Val::Px(20.0), margin: UiRect::top(Val::Px(4.0)), ..default() },
        FormStatus,
    ));
}

fn submit_button(r: &mut ChildBuilder, f: &UiFonts, label: &str) {
    r.spawn((
        Button,
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::vertical(Val::Px(12.0)),
            justify_content: JustifyContent::Center,
            margin: UiRect::top(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(SKY_BTN),
        BorderRadius::all(Val::Px(12.0)),
        BtnStyle { base: SKY_BTN, hover: SKY_BTN_HOVER },
        Action::Submit,
    ))
    .with_children(|b| {
        b.spawn((Text::new(label), tf(f, 16.0), TextColor(WHITE), SubmitLabel));
    });
}

/// Lien texte cliquable.
fn link(p: &mut ChildBuilder, f: &UiFonts, text: &str, action: Action, color: Color, size: f32) {
    p.spawn((
        Button,
        Node::default(),
        BackgroundColor(Color::NONE),
        BtnStyle { base: Color::NONE, hover: Color::NONE },
        action,
    ))
    .with_children(|a| {
        a.spawn((Text::new(text), tf(f, size), TextColor(color)));
    });
}

fn footer_links(r: &mut ChildBuilder, f: &UiFonts, question: &str, label: &str, action: Action) {
    r.spawn(Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: Val::Px(6.0),
        margin: UiRect::top(Val::Px(10.0)),
        ..default()
    })
    .with_children(|ft| {
        ft.spawn((Text::new(question), tf(f, 14.0), TextColor(SLATE)));
        link(ft, f, label, action, SKY, 14.0);
    });
    r.spawn(Node { align_self: AlignSelf::Center, margin: UiRect::top(Val::Px(2.0)), ..default() })
        .with_children(|g| link(g, f, "Continuer en invité", Action::Guest, SLATE_DIM, 13.0));
}

fn reset_page(form: &mut AuthForm, focus: F) {
    form.set(F::Password, String::new());
    form.set(F::Confirm, String::new());
    form.set(F::Code, String::new());
    form.focus = focus;
    form.local_error.clear();
    form.submitted = false;
}

// --- Connexion -------------------------------------------------------------
fn enter_login(mut commands: Commands, fonts: Res<UiFonts>, art: Res<PortalArt>, mut form: ResMut<AuthForm>) {
    let focus = if form.get(F::Email).is_empty() { F::Email } else { F::Password };
    reset_page(&mut form, focus);
    let f = &*fonts;
    auth_shell(
        &mut commands,
        f,
        &art,
        AppState::Login,
        50.0,
        Some("Tab : changer de champ · Entrée : valider · Échap : retour à l'accueil"),
        |r| {
            form_title(r, f, "Espace pilote", "Bon retour à bord", "Connectez-vous pour reprendre votre formation.", 32.0);
            // Dans une ligne : en colonne, flex_grow étirerait la case en hauteur.
            row(r, |l| field(l, f, F::Email, 1.0, 50.0, 16.0));
            r.spawn(Node { height: Val::Px(6.0), ..default() });
            row(r, |l| field(l, f, F::Password, 1.0, 50.0, 16.0));
            status_line(r, f);
            submit_button(r, f, "Se connecter");
            footer_links(r, f, "Pas encore de compte ?", "Créer un compte élève", Action::GoRegister);
        },
    );
}

// --- Création de compte ----------------------------------------------------
fn enter_register(mut commands: Commands, fonts: Res<UiFonts>, art: Res<PortalArt>, mut form: ResMut<AuthForm>) {
    reset_page(&mut form, F::First);
    let f = &*fonts;
    let (h, s) = (40.0, 15.0);
    auth_shell(&mut commands, f, &art, AppState::Register, 32.0, None, |r| {
        form_title(r, f, "Nouvel élève", "Créez votre compte", "Un code de confirmation vous sera envoyé par e-mail ou SMS.", 26.0);
        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() })
            .with_children(|g| {
                row(g, |l| {
                    field(l, f, F::First, 1.0, h, s);
                    field(l, f, F::Last, 1.0, h, s);
                });
                row(g, |l| {
                    field(l, f, F::Email, 1.0, h, s);
                    field(l, f, F::Phone, 1.0, h, s);
                });
                row(g, |l| {
                    field(l, f, F::Birth, 0.55, h, s);
                    field(l, f, F::Address, 1.45, h, s);
                });
                row(g, |l| {
                    field(l, f, F::Password, 1.0, h, s);
                    field(l, f, F::Confirm, 1.0, h, s);
                });
                row(g, |l| {
                    // Choix du canal d'envoi du code.
                    l.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        },
                    ))
                    .with_children(|c| {
                        c.spawn((Text::new(F::Channel.label()), mono(11.0), TextColor(SLATE)));
                        c.spawn((
                            Node {
                                column_gap: Val::Px(8.0),
                                padding: UiRect::all(Val::Px(3.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BorderColor(Color::NONE),
                            BorderRadius::all(Val::Px(12.0)),
                            FieldBox(F::Channel),
                        ))
                        .with_children(|t| {
                            for (sms, label) in [(false, "E-mail"), (true, "SMS")] {
                                t.spawn((
                                    Button,
                                    Node {
                                        flex_grow: 1.0,
                                        height: Val::Px(36.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor(P_BORDER),
                                    BorderRadius::all(Val::Px(9.0)),
                                    BtnStyle { base: Color::NONE, hover: Color::srgba(1.0, 1.0, 1.0, 0.05) },
                                    Action::SetSms(sms),
                                    ChannelBtn(sms),
                                ))
                                .with_children(|b| {
                                    b.spawn((Text::new(label), tf(f, 15.0), TextColor(WHITE)));
                                });
                            }
                        });
                    });
                    // Consentement explicite (obligatoire).
                    l.spawn((
                        Button,
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(10.0),
                            padding: UiRect::all(Val::Px(6.0)),
                            margin: UiRect::top(Val::Px(14.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor(Color::NONE),
                        BorderRadius::all(Val::Px(10.0)),
                        BtnStyle { base: Color::NONE, hover: Color::srgba(1.0, 1.0, 1.0, 0.04) },
                        Action::ToggleConsent,
                        FieldBox(F::Consent),
                    ))
                    .with_children(|c| {
                        c.spawn((
                            Node {
                                width: Val::Px(20.0),
                                height: Val::Px(20.0),
                                min_width: Val::Px(20.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(2.0)),
                                ..default()
                            },
                            BorderColor(SKY),
                            BorderRadius::all(Val::Px(5.0)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Node { width: Val::Px(10.0), height: Val::Px(10.0), ..default() },
                                BackgroundColor(Color::NONE),
                                BorderRadius::all(Val::Px(2.0)),
                                ConsentTick,
                            ));
                        });
                        c.spawn((
                            Text::new(
                                "J'accepte que l'APV Flight Academy enregistre ces informations \
                                 pour gérer mon compte et ma formation.",
                            ),
                            tf(f, 13.0),
                            TextColor(Color::srgb(0.80, 0.84, 0.90)),
                        ));
                    });
                });
            });
        status_line(r, f);
        submit_button(r, f, "Créer mon compte");
        footer_links(r, f, "Déjà inscrit ?", "Se connecter", Action::GoLogin);
    });
}

// --- Confirmation par code -------------------------------------------------
fn enter_verify(mut commands: Commands, fonts: Res<UiFonts>, art: Res<PortalArt>, mut form: ResMut<AuthForm>) {
    reset_page(&mut form, F::Code);
    let f = &*fonts;
    auth_shell(
        &mut commands,
        f,
        &art,
        AppState::Verify,
        50.0,
        Some("Saisissez les 6 chiffres · Entrée : confirmer · Échap : retour à la connexion"),
        |r| {
            form_title(r, f, "Confirmation du compte", "Entrez votre code", "", 32.0);
            r.spawn((
                Text::new(""),
                tf(f, 15.0),
                TextColor(Color::srgb(0.85, 0.89, 0.94)),
                Node { margin: UiRect::bottom(Val::Px(10.0)), ..default() },
                VerifyInfo,
            ));
            row(r, |l| field(l, f, F::Code, 1.0, 64.0, 30.0));
            status_line(r, f);
            submit_button(r, f, "Confirmer mon compte");
            r.spawn(Node {
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(18.0),
                margin: UiRect::top(Val::Px(12.0)),
                ..default()
            })
            .with_children(|l| {
                link(l, f, "Renvoyer le code", Action::Resend, SKY, 14.0);
                l.spawn((
                    Button,
                    Node::default(),
                    BackgroundColor(Color::NONE),
                    BtnStyle { base: Color::NONE, hover: Color::NONE },
                    Action::SwitchChannel,
                ))
                .with_children(|a| {
                    a.spawn((Text::new(""), tf(f, 14.0), TextColor(SKY), SwitchLabel));
                });
            });
            r.spawn(Node { align_self: AlignSelf::Center, margin: UiRect::top(Val::Px(6.0)), ..default() })
                .with_children(|g| link(g, f, "← Retour à la connexion", Action::GoLogin, SLATE_DIM, 13.0));
        },
    );
}

// ---------------------------------------------------------------------------
// Logique des formulaires.
// ---------------------------------------------------------------------------
fn digits(s: &str) -> usize {
    s.chars().filter(|c| c.is_ascii_digit()).count()
}

/// « 12041998 » -> Some("1998-04-12") si la date existe et n'est pas future.
fn birth_iso(raw: &str) -> Option<String> {
    if raw.len() != 8 || !raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let d: u32 = raw[0..2].parse().ok()?;
    let m: u32 = raw[2..4].parse().ok()?;
    let y: i32 = raw[4..8].parse().ok()?;
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    let this_year = 1970
        + (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            / 31_556_952) as i32;
    if d == 0 || d > dim || !(1900..=this_year).contains(&y) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// Contrôle local avant envoi. Renvoie (champ fautif, message).
fn check_register(form: &AuthForm) -> Result<(), (F, &'static str)> {
    for f in [F::First, F::Last, F::Email, F::Phone, F::Birth, F::Address, F::Password, F::Confirm] {
        if form.get(f).trim().is_empty() {
            return Err((f, "")); // message construit avec le nom du champ
        }
    }
    let email = form.get(F::Email);
    let valid_email = email
        .split_once('@')
        .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.'));
    if !valid_email {
        return Err((F::Email, "Adresse e-mail invalide."));
    }
    if digits(form.get(F::Phone)) < 8 {
        return Err((F::Phone, "Numéro de téléphone invalide (indicatif conseillé, ex. +242…)."));
    }
    if birth_iso(form.get(F::Birth)).is_none() {
        return Err((F::Birth, "Date de naissance invalide (JJ/MM/AAAA)."));
    }
    if form.get(F::Password).chars().count() < 8 {
        return Err((F::Password, "Le mot de passe doit faire au moins 8 caractères."));
    }
    if form.get(F::Password) != form.get(F::Confirm) {
        return Err((F::Confirm, "Les mots de passe ne correspondent pas."));
    }
    if !form.consent {
        return Err((F::Consent, "Cochez la case de consentement pour créer votre compte."));
    }
    Ok(())
}

/// Valide puis envoie la demande de la page courante.
fn submit(form: &mut AuthForm, session: &net::Session, state: AppState) {
    form.local_error.clear();
    if session.auth_status() == net::AuthStatus::Pending {
        return;
    }
    match state {
        AppState::Login => {
            if form.get(F::Email).trim().is_empty() {
                form.focus = F::Email;
                form.local_error = "Saisissez votre e-mail.".into();
                return;
            }
            if form.get(F::Password).is_empty() {
                form.focus = F::Password;
                form.local_error = "Saisissez votre mot de passe.".into();
                return;
            }
            form.submitted = true;
            session.login(form.get(F::Email), form.get(F::Password));
        }
        AppState::Register => {
            if let Err((f, msg)) = check_register(form) {
                form.focus = f;
                form.local_error = if msg.is_empty() {
                    format!("Le champ « {} » est obligatoire.", f.name())
                } else {
                    msg.into()
                };
                return;
            }
            let data = net::RegisterData {
                first_name: form.get(F::First).trim().to_string(),
                last_name: form.get(F::Last).trim().to_string(),
                email: form.get(F::Email).trim().to_string(),
                phone: form.get(F::Phone).trim().to_string(),
                birth_date: birth_iso(form.get(F::Birth)).unwrap_or_default(),
                address: form.get(F::Address).trim().to_string(),
                password: form.get(F::Password).to_string(),
                password_confirm: form.get(F::Confirm).to_string(),
                channel: if form.sms { "SMS" } else { "EMAIL" }.to_string(),
                consent: form.consent,
            };
            form.submitted = true;
            session.register(data);
        }
        AppState::Verify => {
            let Some(p) = session.pending() else {
                form.local_error = "Aucun compte en attente : reconnectez-vous.".into();
                return;
            };
            if form.get(F::Code).len() != 6 {
                form.local_error = "Le code comporte 6 chiffres.".into();
                return;
            }
            form.submitted = true;
            session.verify(&p.email, form.get(F::Code));
        }
        _ => {}
    }
}

/// Le caractère est-il accepté dans ce champ ?
fn accept(f: F, cur: &str, c: char) -> bool {
    let n = cur.chars().count();
    match f {
        F::Email => !c.is_whitespace() && n < 200,
        F::Phone => (c.is_ascii_digit() || (c == '+' && n == 0) || (c == ' ' && n > 0)) && n < 20,
        F::Birth => c.is_ascii_digit() && n < 8,
        F::Code => c.is_ascii_digit() && n < 6,
        F::Password | F::Confirm => n < 100,
        F::First | F::Last => n < 80 && !(c == ' ' && n == 0),
        F::Address => n < 255 && !(c == ' ' && n == 0),
        F::Channel | F::Consent => false,
    }
}

/// Texte affiché dans la case (masqué, formaté, ou fin du texte si trop long).
fn display(f: F, v: &str) -> String {
    let s = match f {
        _ if f.secret() => "•".repeat(v.chars().count()),
        F::Birth => {
            let mut out = String::new();
            for (i, ch) in v.chars().enumerate() {
                if i == 2 || i == 4 {
                    out.push('/');
                }
                out.push(ch);
            }
            out
        }
        F::Code => {
            let mut out: Vec<String> = v.chars().map(|c| c.to_string()).collect();
            while out.len() < 6 {
                out.push("_".into());
            }
            out.join(" ")
        }
        _ => v.to_string(),
    };
    let n = s.chars().count();
    let max = f.visible();
    if f != F::Code && n > max {
        let tail: String = s.chars().skip(n - (max - 1)).collect();
        format!("…{tail}")
    } else {
        s
    }
}

fn move_focus(form: &mut AuthForm, state: AppState, delta: i32) {
    let ord = order(state);
    if ord.is_empty() {
        return;
    }
    let i = ord.iter().position(|f| *f == form.focus).unwrap_or(0) as i32;
    let n = ord.len() as i32;
    form.focus = ord[((i + delta).rem_euclid(n)) as usize];
}

fn is_auth_page(s: AppState) -> bool {
    matches!(s, AppState::Login | AppState::Register | AppState::Verify)
}

/// Saisie au clavier. Lit TOUJOURS les évènements (même hors de ces pages),
/// sinon les touches tapées ailleurs (ex. « N » à l'accueil) seraient rejouées
/// dans le champ en arrivant sur la page.
fn auth_keyboard(
    mut events: EventReader<KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    session: Res<net::Session>,
    mut form: ResMut<AuthForm>,
    mut next: ResMut<NextState<AppState>>,
) {
    let st = *state.get();
    if !is_auth_page(st) {
        events.clear();
        return;
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    for ev in events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        let f = form.focus;
        match &ev.logical_key {
            Key::Enter => match st {
                AppState::Register => {
                    // Va au premier champ vide, sinon envoie.
                    let empty = order(st).iter().copied().find(|x| x.is_text() && form.get(*x).is_empty());
                    match empty {
                        Some(e) => form.focus = e,
                        None => submit(&mut form, &session, st),
                    }
                }
                AppState::Login if f == F::Email && form.get(F::Password).is_empty() => form.focus = F::Password,
                _ => submit(&mut form, &session, st),
            },
            Key::Escape => next.set(if st == AppState::Verify { AppState::Login } else { AppState::Accueil }),
            Key::Tab => move_focus(&mut form, st, if shift { -1 } else { 1 }),
            Key::ArrowDown => move_focus(&mut form, st, 1),
            Key::ArrowUp => move_focus(&mut form, st, -1),
            Key::ArrowLeft if f == F::Channel => form.sms = false,
            Key::ArrowRight if f == F::Channel => form.sms = true,
            Key::Backspace if f.is_text() => {
                let mut v = form.get(f).to_string();
                v.pop();
                form.set(f, v);
                form.local_error.clear();
            }
            Key::Space => match f {
                F::Channel => form.sms = !form.sms,
                F::Consent => form.consent = !form.consent,
                _ => push_char(&mut form, ' '),
            },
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
    let f = form.focus;
    if !f.is_text() || !accept(f, form.get(f), c) {
        return;
    }
    let mut v = form.get(f).to_string();
    v.push(c);
    form.set(f, v);
    form.local_error.clear();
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
    let st = *state.get();
    for (i, action) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match *action {
            Action::GoLogin => next.set(AppState::Login),
            Action::GoRegister => next.set(AppState::Register),
            Action::Guest => next.set(AppState::MainMenu),
            Action::Home => next.set(AppState::Accueil),
            Action::Focus(f) => form.focus = f,
            Action::Submit => submit(&mut form, &session, st),
            Action::SetSms(v) => {
                form.sms = v;
                form.focus = F::Channel;
            }
            Action::ToggleConsent => {
                form.consent = !form.consent;
                form.focus = F::Consent;
                form.local_error.clear();
            }
            Action::Resend | Action::SwitchChannel => {
                if let Some(p) = session.pending() {
                    let ch = if *action == Action::SwitchChannel {
                        if p.channel == "SMS" { "EMAIL" } else { "SMS" }
                    } else {
                        p.channel.as_str()
                    };
                    form.local_error.clear();
                    form.submitted = true;
                    session.resend(&p.email, ch);
                }
            }
        }
    }
}

/// Contenu des cases (valeur, curseur clignotant, texte indicatif) et bordure
/// de la case active.
fn update_fields(
    time: Res<Time>,
    form: Res<AuthForm>,
    mut texts: Query<(&FieldText, &mut Text, &mut TextColor)>,
    mut boxes: Query<(&FieldBox, &mut BorderColor)>,
) {
    let caret = if (time.elapsed_secs() * 1.8) as i64 % 2 == 0 { "|" } else { "" };
    for (FieldText(f), mut text, mut color) in &mut texts {
        let focused = form.focus == *f;
        let value = form.get(*f);
        let (s, c) = if value.is_empty() && !focused {
            (f.placeholder().to_string(), SLATE_DIM)
        } else if focused && *f != F::Code {
            (format!("{}{caret}", display(*f, value)), WHITE)
        } else {
            (display(*f, value), WHITE)
        };
        if text.0 != s {
            text.0 = s;
        }
        if color.0 != c {
            color.0 = c;
        }
    }
    for (FieldBox(f), mut border) in &mut boxes {
        let c = match (form.focus == *f, f.is_text()) {
            (true, _) => SKY,
            (false, true) => P_BORDER,
            (false, false) => Color::NONE,
        };
        if border.0 != c {
            border.0 = c;
        }
    }
}

/// Boutons E-mail / SMS et case de consentement.
fn update_toggles(
    form: Res<AuthForm>,
    mut channels: Query<(&ChannelBtn, &Interaction, &mut BtnStyle, &mut BackgroundColor, &mut BorderColor)>,
    mut ticks: Query<&mut BackgroundColor, (With<ConsentTick>, Without<ChannelBtn>)>,
) {
    for (ChannelBtn(sms), inter, mut style, mut bg, mut border) in &mut channels {
        let selected = form.sms == *sms;
        let base = if selected { SKY.with_alpha(0.20) } else { Color::NONE };
        if style.base != base {
            style.base = base;
        }
        if *inter == Interaction::None && bg.0 != base {
            bg.0 = base;
        }
        let b = if selected { SKY } else { P_BORDER };
        if border.0 != b {
            border.0 = b;
        }
    }
    for mut bg in &mut ticks {
        let c = if form.consent { SKY } else { Color::NONE };
        if bg.0 != c {
            bg.0 = c;
        }
    }
}

/// Messages, libellés dynamiques et passage à la page suivante.
#[allow(clippy::type_complexity)]
fn update_auth_status(
    state: Res<State<AppState>>,
    session: Res<net::Session>,
    form: Res<AuthForm>,
    mut next: ResMut<NextState<AppState>>,
    mut status: Query<(&mut Text, &mut TextColor), (With<FormStatus>, Without<VerifyInfo>, Without<SubmitLabel>, Without<SwitchLabel>)>,
    mut submit_label: Query<&mut Text, (With<SubmitLabel>, Without<FormStatus>, Without<VerifyInfo>, Without<SwitchLabel>)>,
    mut info: Query<&mut Text, (With<VerifyInfo>, Without<FormStatus>, Without<SubmitLabel>, Without<SwitchLabel>)>,
    mut switch: Query<&mut Text, (With<SwitchLabel>, Without<FormStatus>, Without<SubmitLabel>, Without<VerifyInfo>)>,
) {
    let st = *state.get();
    let auth = session.auth_status();
    // Transitions (seulement en réponse à une action faite sur cette page).
    if form.submitted {
        match (st, auth) {
            (AppState::Login | AppState::Verify, net::AuthStatus::Ok) => {
                next.set(AppState::MainMenu);
                return;
            }
            (AppState::Login, net::AuthStatus::NeedsVerification)
            | (AppState::Register, net::AuthStatus::CodeSent) => {
                next.set(AppState::Verify);
                return;
            }
            _ => {}
        }
    }
    // Ligne de message.
    let server_msg = session.auth_message();
    let (msg, c) = if !form.local_error.is_empty() {
        (form.local_error.clone(), RED_TXT)
    } else {
        match auth {
            net::AuthStatus::Pending if form.submitted => ("Envoi au serveur…".to_string(), SKY),
            net::AuthStatus::Failed if form.submitted || st == AppState::Verify => (server_msg, RED_TXT),
            net::AuthStatus::CodeSent if st == AppState::Verify => (server_msg, EMERALD),
            net::AuthStatus::NeedsVerification if st == AppState::Verify => (server_msg, AMBER),
            _ => (String::new(), SLATE),
        }
    };
    for (mut t, mut col) in &mut status {
        if t.0 != msg {
            t.0 = msg.clone();
        }
        if col.0 != c {
            col.0 = c;
        }
    }
    // Bouton principal.
    let pending = form.submitted && auth == net::AuthStatus::Pending;
    let label = match (pending, st) {
        (true, _) => "Patientez…",
        (_, AppState::Register) => "Créer mon compte",
        (_, AppState::Verify) => "Confirmer mon compte",
        _ => "Se connecter",
    };
    for mut t in &mut submit_label {
        if t.0 != label {
            t.0 = label.to_string();
        }
    }
    // Page de confirmation : où le code a été envoyé.
    if st == AppState::Verify {
        let p = session.pending().unwrap_or_default();
        let s = if p.destination.is_empty() {
            "Votre compte n'est pas encore confirmé. Saisissez le code à 6 chiffres reçu \
             à l'inscription, ou demandez-en un nouveau."
                .to_string()
        } else {
            let how = if p.channel == "SMS" { "par SMS au" } else { "par e-mail à" };
            format!("Un code à 6 chiffres a été envoyé {how} {}. Il est valable 10 minutes.", p.destination)
        };
        for mut t in &mut info {
            if t.0 != s {
                t.0 = s.clone();
            }
        }
        let sw = if p.channel == "SMS" { "Recevoir par e-mail" } else { "Recevoir par SMS" };
        for mut t in &mut switch {
            if t.0 != sw {
                t.0 = sw.to_string();
            }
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
