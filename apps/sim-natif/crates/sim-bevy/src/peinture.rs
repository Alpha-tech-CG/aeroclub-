//! Peinture des avions (extérieur) : vernis brillant + usure d'un avion
//! d'école (poussière, suie d'échappement, coulures), calculée dans
//! `peinture.wgsl` sans texture (le modèle maison n'a pas d'UV).
//!
//! Le matériau glTF « peinture » des avions est remplacé, à son apparition,
//! par ce matériau étendu (un par matériau source, partagé entre les avions
//! du même modèle). Le cockpit n'est pas touché.
//!
//! En préréglage Bas (sans ombres), une ombre douce est posée au sol sous
//! l'avion du joueur : sinon il semble flotter au-dessus du parking.

use bevy::gltf::GltfMaterialName;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderRef, TextureDimension, TextureFormat};

use crate::cockpit::{CockpitRoot, Yoke};

pub(crate) type MatPeinture = ExtendedMaterial<StandardMaterial, Usure>;

const SHADER: Handle<Shader> = Handle::weak_from_u128(0x7e2a_51c0_d4b8_49f3_8a61_0c9e_25d7_b384);

/// Usure d'un avion d'école (0 neuf .. 1 très utilisé).
const USURE: f32 = 1.0;

/// `ACADEMIE_USURE=x` : autre intensité (essais, captures).
fn usure() -> f32 {
    std::env::var("ACADEMIE_USURE").ok().and_then(|v| v.parse().ok()).unwrap_or(USURE)
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Usure {
    /// x : intensité de l'usure.
    #[uniform(100)]
    pub(crate) params: Vec4,
    /// Monde → repère du modèle de CET avion (mis à jour à chaque image).
    #[uniform(101)]
    pub(crate) modele_depuis_monde: Mat4,
}

impl MaterialExtension for Usure {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(crate) struct PeinturePlugin;

impl Plugin for PeinturePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(&SHADER, Shader::from_wgsl(include_str!("peinture.wgsl"), "peinture.wgsl"));
        app.add_plugins(MaterialPlugin::<MatPeinture>::default())
            .init_resource::<PeinturesAvions>()
            .add_systems(Update, (habiller_avions, suivre_avions, ombre_douce));
    }
}

/// Vernis d'avion : la couleur de la livrée (celle du glTF : blanc cassé du
/// PI 01, bleu marine du PI 02…) brillante sous une couche transparente.
pub(crate) fn vernis(mut base: StandardMaterial) -> StandardMaterial {
    base.perceptual_roughness = 0.32;
    base.reflectance = 0.5;
    base.clearcoat = 1.0;
    base.clearcoat_perceptual_roughness = 0.07;
    base
}

/// Peinture de chaque avion : (racine de la scène glTF, matériau). Un matériau
/// par avion, car le shader a besoin du repère de CET avion.
#[derive(Resource, Default)]
struct PeinturesAvions(Vec<(Entity, Handle<MatPeinture>)>);

/// Pièces d'un modèle qui viennent d'apparaître, avec leur matériau glTF.
type NouveauxMateriaux<'w, 's> = Query<'w, 's, (Entity, &'static GltfMaterialName, &'static MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>;

/// Racines du modèle de cockpit (ses matériaux ne sont pas touchés).
type RacinesCockpit<'w, 's> = Query<'w, 's, (), Or<(With<CockpitRoot>, With<Yoke>)>>;

/// Remplace la peinture des avions extérieurs par la peinture usée.
#[allow(clippy::too_many_arguments)]
fn habiller_avions(
    mut commands: Commands,
    nouveaux: NouveauxMateriaux,
    parents: Query<&Parent>,
    cockpit: RacinesCockpit,
    scenes: Query<(), With<SceneRoot>>,
    standard: Res<Assets<StandardMaterial>>,
    mut peintures: ResMut<Assets<MatPeinture>>,
    mut avions: ResMut<PeinturesAvions>,
) {
    for (e, nom, m) in &nouveaux {
        if nom.0 != "peinture" || parents.iter_ancestors(e).any(|a| cockpit.contains(a)) {
            continue;
        }
        // Racine de la scène glTF : son repère est celui du modèle.
        let Some(racine) = parents.iter_ancestors(e).find(|a| scenes.contains(*a)) else { continue };
        let h = match avions.0.iter().find(|(r, _)| *r == racine) {
            Some((_, h)) => h.clone(),
            None => {
                let Some(base) = standard.get(&m.0) else { continue };
                let h = peintures.add(ExtendedMaterial {
                    base: vernis(base.clone()),
                    extension: Usure { params: Vec4::new(usure(), 0.0, 0.0, 0.0), modele_depuis_monde: Mat4::IDENTITY },
                });
                avions.0.push((racine, h.clone()));
                h
            }
        };
        commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().try_insert(MeshMaterial3d(h));
    }
}

/// Chaque image : le repère de chaque avion pour son matériau (les avions
/// disparus sont oubliés).
fn suivre_avions(mut avions: ResMut<PeinturesAvions>, poses: Query<&GlobalTransform>, mut peintures: ResMut<Assets<MatPeinture>>) {
    avions.0.retain(|(racine, h)| {
        let Ok(g) = poses.get(*racine) else { return false };
        if let Some(m) = peintures.get_mut(h) {
            m.extension.modele_depuis_monde = g.compute_matrix().inverse();
        }
        true
    });
}

// ---------------------------------------------------------------------------
// Ombre douce (préréglage Bas).
// ---------------------------------------------------------------------------
#[derive(Component)]
struct OmbreDouce;

/// Tache sombre aux bords flous, allongée comme l'avion vu du dessus (ailes
/// larges, fuselage plus étroit vers la queue).
fn texture_ombre() -> Image {
    const N: u32 = 128;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for j in 0..N {
        for i in 0..N {
            let x = (i as f32 + 0.5) / N as f32 * 2.0 - 1.0; // envergure
            let z = (j as f32 + 0.5) / N as f32 * 2.0 - 1.0; // longueur (nez en −)
            // Aile : bande vers l'avant ; fuselage : bande centrale.
            let aile = (1.0 - (x.abs() / 0.98).powi(4)).max(0.0) * (1.0 - ((z + 0.25) / 0.22).powi(2)).max(0.0);
            let fuselage = (1.0 - (x / 0.16).powi(2)).max(0.0) * (1.0 - (z / 0.95).powi(4)).max(0.0);
            let empennage = (1.0 - (x / 0.36).powi(2)).max(0.0) * (1.0 - ((z - 0.82) / 0.1).powi(2)).max(0.0);
            let a = (aile.max(fuselage).max(empennage)).clamp(0.0, 1.0).powf(0.6);
            data.extend_from_slice(&[0, 0, 0, (a * 160.0) as u8]);
        }
    }
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD)
}

/// Pose l'ombre douce sous l'avion du joueur (Bas seulement) ; elle pâlit en
/// prenant de la hauteur et disparaît au-delà de 40 m.
#[allow(clippy::too_many_arguments)]
fn ombre_douce(
    mut commands: Commands,
    gfx: Res<crate::render::Graphics>,
    avion: Query<&GlobalTransform, With<crate::aircraft_view::AircraftRoot>>,
    mut ombre: Query<(&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), With<OmbreDouce>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(a) = avion.get_single() else { return };
    let Ok((mut t, mut v, mat)) = ombre.get_single_mut() else {
        let tex = images.add(texture_ombre());
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(1.0, 1.0))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::BLACK,
                base_color_texture: Some(tex),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            bevy::pbr::NotShadowReceiver,
            OmbreDouce,
            Name::new("Ombre douce"),
        ));
        return;
    };
    let p = a.translation();
    let sol = crate::world::terrain_mesh_height(-p.z, p.x) + crate::aircraft_view::rehausse_aerodrome(p);
    let hauteur = (p.y - sol - 1.5).max(0.0);
    let force = (1.0 - hauteur / 40.0).clamp(0.0, 1.0);
    let montrer = gfx.preset == crate::render::Preset::Bas && force > 0.01;
    v.set_if_neq(if montrer { Visibility::Inherited } else { Visibility::Hidden });
    if !montrer {
        return;
    }
    // Cap de l'avion (sans tangage ni roulis), ombre un peu étalée en hauteur.
    let avant = a.forward().as_vec3();
    let cap = (-avant.x).atan2(-avant.z);
    let etale = 1.0 + hauteur * 0.02;
    t.translation = Vec3::new(p.x, sol + 0.08, p.z);
    t.rotation = Quat::from_rotation_y(cap);
    t.scale = Vec3::new(11.5 * etale, 1.0, 8.6 * etale);
    if let Some(m) = materials.get_mut(&mat.0) {
        let c = Color::srgba(0.0, 0.0, 0.0, force);
        if m.base_color != c {
            m.base_color = c;
        }
    }
}
