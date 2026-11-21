//! Pluie sur le pare-brise (vue cockpit) : une pellicule transparente posée
//! sur le pare-brise du modèle extérieur (même forme, même place), dessinée des
//! deux côtés, où `pluie_vitre.wgsl` fait perler, glisser puis filer les
//! gouttes selon la vitesse. Visible seulement sous la pluie et en cockpit.

use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::MeshVertexBufferLayoutRef;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderRef, SpecializedMeshPipelineError};

use crate::flight::{FlightInput, Sim};

const SHADER: Handle<Shader> = Handle::weak_from_u128(0x2b9f_0e64_71ac_4d15_b3e8_96c2_5f1a_d702);

pub(crate) use uniforme::PluieUniforme;

mod uniforme {
    // Fonctions de contrôle générées par `ShaderType`, jamais appelées.
    #![allow(dead_code)]
    use bevy::prelude::*;

    #[derive(Clone, Copy, Debug, Default, bevy::render::render_resource::ShaderType)]
    pub(crate) struct PluieUniforme {
        /// x : intensité, y : vitesse-air (kt), z : temps (s).
        pub(crate) params: Vec4,
        pub(crate) modele_depuis_monde: Mat4,
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub(crate) struct MatPluie {
    #[uniform(0)]
    pub(crate) u: PluieUniforme,
}

impl Material for MatPluie {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) struct PluieVitrePlugin;

impl Plugin for PluieVitrePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(&SHADER, Shader::from_wgsl(include_str!("pluie_vitre.wgsl"), "pluie_vitre.wgsl"));
        app.add_plugins(MaterialPlugin::<MatPluie>::default()).add_systems(Update, (poser_pellicule, maj_pluie));
    }
}

/// Pellicule de pluie (une par pare-brise de l'avion du joueur).
#[derive(Component)]
struct Pellicule {
    /// Racine de la scène de l'avion (son repère).
    racine: Entity,
}

/// Quand le pare-brise de l'avion du joueur apparaît : on lui ajoute la pellicule.
#[allow(clippy::too_many_arguments)]
fn poser_pellicule(
    mut commands: Commands,
    nouveaux: Query<(Entity, &Name, &Mesh3d), Added<Name>>,
    parents: Query<&Parent>,
    joueur: Query<(), With<crate::aircraft_view::AircraftRoot>>,
    scenes: Query<(), With<SceneRoot>>,
    mut mats: ResMut<Assets<MatPluie>>,
) {
    for (e, n, mesh) in &nouveaux {
        if !n.as_str().starts_with("pare_brise") {
            continue;
        }
        if !parents.iter_ancestors(e).any(|a| joueur.contains(a)) {
            continue;
        }
        let Some(racine) = parents.iter_ancestors(e).find(|a| scenes.contains(*a)) else { continue };
        let pellicule = commands
            .spawn((
                Mesh3d(mesh.0.clone()),
                MeshMaterial3d(mats.add(MatPluie::default())),
                // Un rien vers l'intérieur pour ne pas se battre avec la vitre.
                Transform::from_scale(Vec3::splat(0.995)),
                Visibility::Hidden,
                NotShadowCaster,
                NotShadowReceiver,
                Pellicule { racine },
                Name::new("Pluie sur le pare-brise"),
            ))
            .id();
        commands.entity(e).add_child(pellicule);
    }
}

/// Intensité, vitesse et repère : la pluie ne se voit qu'en cockpit, sous la pluie.
#[allow(clippy::too_many_arguments)]
fn maj_pluie(
    time: Res<Time>,
    meteo: Res<crate::meteo::Meteo>,
    input: Res<FlightInput>,
    sim: Res<Sim>,
    poses: Query<&GlobalTransform>,
    mut q: Query<(&Pellicule, &MeshMaterial3d<MatPluie>, &mut Visibility)>,
    mut mats: ResMut<Assets<MatPluie>>,
    mut intensite: Local<f32>,
) {
    let pleut = meteo.ciel.reglages().pluie || std::env::var("ACADEMIE_PLUIE_VITRE").is_ok();
    // L'eau arrive et s'en va progressivement (essuyée par le vent après l'averse).
    let cible = if pleut { 1.0 } else { 0.0 };
    let dt = time.delta_secs();
    *intensite += (cible - *intensite) * (dt * if pleut { 0.4 } else { 0.08 }).min(1.0);
    let kt = sim.0.telemetry.airspeed * 1.943_84;
    for (p, m, mut v) in &mut q {
        let montrer = input.cockpit_view && *intensite > 0.01;
        v.set_if_neq(if montrer { Visibility::Inherited } else { Visibility::Hidden });
        if !montrer {
            continue;
        }
        let Ok(g) = poses.get(p.racine) else { continue };
        if let Some(mat) = mats.get_mut(&m.0) {
            mat.u = PluieUniforme { params: Vec4::new(*intensite, kt, time.elapsed_secs(), 0.0), modele_depuis_monde: g.compute_matrix().inverse() };
        }
    }
}
