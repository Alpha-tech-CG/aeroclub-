//! Personnage du joueur (GAME_DESIGN §3.2 « il voit son personnage ») : le
//! pilote en uniforme, détouré (fond transparent), posé au premier plan du
//! tableau de bord devant la cinématique de Maya-Maya. Il est au repos et
//! salue de la main toutes les ~9 s.
//!
//! Il vit sur sa propre couche de rendu (`COUCHE`) avec sa propre lumière :
//! la caméra principale ne le voit pas, la caméra « portrait » ne voit que lui.
//!
//! Modèles : pack Quaternius « Ultimate Modular Men » (CC0), recolorés par
//! `tools/personnages.py` → `assets/personnages/{pilote,eleve}.gltf`.

use std::time::Duration;

use bevy::prelude::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;

use crate::pages::AppState;

pub(crate) struct PersonnagePlugin;

impl Plugin for PersonnagePlugin {
    fn build(&self, app: &mut App) {
        let image = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            let mut img = Image::new_fill(
                Extent3d { width: PORTRAIT_W, height: PORTRAIT_H, depth_or_array_layers: 1 },
                TextureDimension::D2,
                &[0, 0, 0, 0],
                TextureFormat::Bgra8UnormSrgb,
                bevy::render::render_asset::RenderAssetUsages::default(),
            );
            img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
            images.add(img)
        };
        app.insert_resource(Portrait { image, graph: Handle::default(), repos: AnimationNodeIndex::new(0), salut: AnimationNodeIndex::new(0) })
            .add_systems(Startup, setup_personnage)
            .add_systems(Update, (couche_personnage, animer_personnage, filmer_personnage));
    }
}

/// Taille du portrait détouré (px), en hauteur comme une photo en pied.
pub(crate) const PORTRAIT_W: u32 = 560;
pub(crate) const PORTRAIT_H: u32 = 700;

/// Couche de rendu du personnage (la scène 3D est sur la couche 0).
const COUCHE: usize = 1;
/// Le personnage est posé à l'écart (seule sa caméra le voit).
const STUDIO: Vec3 = Vec3::new(0.0, 3000.0, 0.0);

/// Ordre des animations dans les fichiers produits par `tools/personnages.py`.
const ANIM_REPOS: usize = 0; // Idle
const ANIM_SALUT: usize = 5; // Wave

#[derive(Resource)]
pub(crate) struct Portrait {
    pub(crate) image: Handle<Image>,
    graph: Handle<AnimationGraph>,
    repos: AnimationNodeIndex,
    salut: AnimationNodeIndex,
}

#[derive(Component)]
struct Pilote;

#[derive(Component)]
struct CameraPortrait;

#[derive(Component)]
struct AnimationPilote;

fn setup_personnage(mut commands: Commands, assets: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, mut portrait: ResMut<Portrait>) {
    let fichier = "personnages/pilote.gltf";
    let (graph, noeuds) = AnimationGraph::from_clips([
        assets.load(GltfAssetLabel::Animation(ANIM_REPOS).from_asset(fichier)),
        assets.load(GltfAssetLabel::Animation(ANIM_SALUT).from_asset(fichier)),
    ]);
    portrait.graph = graphs.add(graph);
    portrait.repos = noeuds[0];
    portrait.salut = noeuds[1];

    // Tourné de trois quarts vers la caméra (placée côté +Z).
    commands.spawn((
        SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(fichier))),
        Transform::from_translation(STUDIO).with_rotation(Quat::from_rotation_y(-0.35)),
        Visibility::Hidden,
        RenderLayers::layer(COUCHE),
        Pilote,
    ));
    // Lumière de studio : soleil chaud de trois quarts + contre-jour bleuté.
    commands.spawn((
        DirectionalLight { illuminance: 9000.0, color: Color::srgb(1.0, 0.96, 0.90), shadows_enabled: false, ..default() },
        Transform::from_translation(STUDIO).looking_to(Vec3::new(0.6, -0.5, -0.8), Vec3::Y),
        RenderLayers::layer(COUCHE),
        LumierePortrait,
        Visibility::Hidden,
    ));
    commands.spawn((
        DirectionalLight { illuminance: 3500.0, color: Color::srgb(0.75, 0.85, 1.0), shadows_enabled: false, ..default() },
        Transform::from_translation(STUDIO).looking_to(Vec3::new(-0.7, -0.2, 0.9), Vec3::Y),
        RenderLayers::layer(COUCHE),
        LumierePortrait,
        Visibility::Hidden,
    ));
    commands.spawn((
        Camera3d::default(),
        Camera {
            target: RenderTarget::Image(portrait.image.clone().into()),
            order: -1,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection { fov: 30f32.to_radians(), ..default() }),
        // Des genoux à la tête, légère contre-plongée.
        Transform::from_translation(STUDIO + Vec3::new(0.0, 0.95, 3.6)).looking_at(STUDIO + Vec3::Y * 1.12, Vec3::Y),
        RenderLayers::layer(COUCHE),
        CameraPortrait,
    ));
}

/// Les maillages chargés depuis le glTF héritent de la couche du personnage.
fn couche_personnage(
    mut commands: Commands,
    nouveaux: Query<Entity, (Added<Mesh3d>, Without<RenderLayers>)>,
    parents: Query<&Parent>,
    pilote: Query<(), With<Pilote>>,
) {
    for e in &nouveaux {
        if parents.iter_ancestors(e).any(|a| pilote.contains(a)) {
            commands.entity(e).insert(RenderLayers::layer(COUCHE));
        }
    }
}

/// Repos en boucle ; un salut de la main toutes les ~9 s.
#[allow(clippy::too_many_arguments)]
fn animer_personnage(
    mut commands: Commands,
    time: Res<Time>,
    portrait: Res<Portrait>,
    mut nouveaux: Query<(Entity, &mut AnimationPlayer), Without<AnimationTransitions>>,
    mut joueurs: Query<(&mut AnimationPlayer, &mut AnimationTransitions), With<AnimationPilote>>,
    parents: Query<&Parent>,
    pilote: Query<(), With<Pilote>>,
    mut minuterie: Local<f32>,
) {
    for (e, mut player) in &mut nouveaux {
        // Seulement l'animateur du pilote (pas celui des avions).
        if !parents.iter_ancestors(e).any(|a| pilote.contains(a)) {
            continue;
        }
        let mut transitions = AnimationTransitions::new();
        transitions.play(&mut player, portrait.repos, Duration::ZERO).repeat();
        commands.entity(e).insert((AnimationGraphHandle(portrait.graph.clone()), transitions, AnimationPilote));
    }
    *minuterie += time.delta_secs();
    for (mut player, mut transitions) in &mut joueurs {
        let salue = player.animation(portrait.salut).is_some_and(|a| !a.is_finished());
        if *minuterie > 9.0 {
            *minuterie = 0.0;
            transitions.play(&mut player, portrait.salut, Duration::from_millis(350));
        } else if !salue && player.animation(portrait.repos).is_none() {
            transitions.play(&mut player, portrait.repos, Duration::from_millis(400)).repeat();
        }
    }
}

/// Le pilote n'est filmé que sur le tableau de bord.
/// Lumières du studio du portrait. Bevy les compte dans la diffusion de la
/// brume de TOUTES les vues (sans regarder les calques) : on les éteint
/// hors du tableau de bord, sinon l'horizon du vol prend un liseré bleuté.
#[derive(Component)]
struct LumierePortrait;

#[allow(clippy::type_complexity)]
fn filmer_personnage(
    mut commands: Commands,
    state: Res<State<AppState>>,
    ciel: Query<&EnvironmentMapLight, With<crate::camera::ChaseCam>>,
    mut pilote: Query<&mut Visibility, Or<(With<Pilote>, With<LumierePortrait>)>>,
    mut camera: Query<(Entity, &mut Camera, Option<&EnvironmentMapLight>), With<CameraPortrait>>,
) {
    let actif = *state.get() == AppState::MainMenu;
    for mut v in &mut pilote {
        v.set_if_neq(if actif { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Ok((e, mut cam, env)) = camera.get_single_mut() else { return };
    if cam.is_active != actif {
        cam.is_active = actif;
    }
    // Lumière du ciel (reflets, ombres douces) comme la scène principale.
    if let (None, Ok(c)) = (env, ciel.get_single()) {
        commands.entity(e).insert(c.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animations_dans_l_ordre_attendu() {
        let chemin = crate::fleet::asset_root().join("personnages/pilote.gltf");
        let texte = std::fs::read_to_string(&chemin).expect("pilote.gltf (lancer tools/personnages.py)");
        let g: serde_json::Value = serde_json::from_str(&texte).unwrap();
        let noms: Vec<&str> = g["animations"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
        assert_eq!(noms[ANIM_REPOS], "Idle");
        assert_eq!(noms[ANIM_SALUT], "Wave");
    }
}
