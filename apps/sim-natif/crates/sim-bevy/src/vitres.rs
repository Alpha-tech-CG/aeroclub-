//! Vitres transparentes de l'avion du joueur, vu de l'extérieur.
//!
//! Le modèle extérieur du PI 01 (`aircraft/C172/exterieur.glb`) a des vitres
//! opaques presque noires. On les rend transparentes (verre teinté) sur
//! l'avion du joueur seulement : les avions du trafic n'ont pas d'intérieur
//! (leur matériau partagé reste opaque).
//!
//! Vue de dehors, la cabine du cockpit (`CockpitRoot`) est masquée : on pose
//! donc dans l'avion une copie des sièges et de la planche de bord (mêmes
//! fichiers que `cockpit::ConfigCabine`), visible seulement en
//! vue extérieure, pour qu'on ne voie pas une coque vide par les vitres.

use bevy::gltf::GltfMaterialName;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::aircraft_view::{AircraftRoot, ModeleCourant};

/// Opacité du verre teinté (0 = invisible, 1 = opaque).
const OPACITE: f32 = 0.28;

pub(crate) struct VitresPlugin;

impl Plugin for VitresPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (vitres_transparentes, interieur_vu_dehors, montrer_interieur));
    }
}

/// Copie de la cabine posée dans l'avion pour la vue extérieure.
#[derive(Component)]
struct InterieurExterieur;

/// Verre teinté transparent pour les vitres de l'avion du joueur.
fn vitres_transparentes(
    mut commands: Commands,
    q: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    parents: Query<&Parent>,
    avion: Query<(), With<AircraftRoot>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut verre: Local<Option<Handle<StandardMaterial>>>,
) {
    for (e, nom, mat) in &q {
        if nom.0 != "vitre" || !parents.iter_ancestors(e).any(|a| avion.contains(a)) {
            continue;
        }
        let Some(source) = materials.get(&mat.0).cloned() else { continue };
        if source.alpha_mode != AlphaMode::Opaque {
            continue; // déjà transparente (PI 02)
        }
        let h = verre
            .get_or_insert_with(|| {
                let mut m = source;
                m.base_color = Color::srgba(0.05, 0.07, 0.09, OPACITE);
                m.alpha_mode = AlphaMode::Blend;
                m.perceptual_roughness = 0.05;
                m.reflectance = 0.6;
                materials.add(m)
            })
            .clone();
        commands.entity(e).try_insert((MeshMaterial3d(h), NotShadowCaster));
    }
}

/// À chaque changement d'avion : pose sa cabine (planche, sièges).
fn interieur_vu_dehors(
    mut commands: Commands,
    assets: Res<AssetServer>,
    courant: Res<ModeleCourant>,
    avion: Query<Entity, With<AircraftRoot>>,
    anciens: Query<Entity, With<InterieurExterieur>>,
    mut fait: Local<String>,
) {
    if courant.code.is_empty() || *fait == courant.code {
        return;
    }
    let Ok(avion) = avion.get_single() else { return };
    *fait = courant.code.clone();
    for e in &anciens {
        commands.entity(e).despawn_recursive();
    }
    let c = crate::cockpit::ConfigCabine::pour(&courant.code);
    let scene = |f: &str| SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(f.to_string())));
    let racine = commands
        .spawn((InterieurExterieur, Transform::default(), Visibility::Hidden, Name::new("Cabine vue de dehors")))
        .with_children(|p| {
            // Pas l'habitacle (parois vues de l'intérieur) : il dépasse de la
            // coque par endroits ; la coque extérieure en tient lieu.
            let planche = Transform::from_translation(Vec3::from_array(c.decalage)).with_scale(Vec3::splat(c.echelle));
            for f in [&c.tableau, &c.meubles] {
                if !f.is_empty() {
                    p.spawn((scene(f), planche));
                }
            }
        })
        .id();
    commands.entity(avion).add_child(racine);
}

/// La copie n'est montrée qu'en vue extérieure (en vue cockpit, la vraie
/// cabine est là).
fn montrer_interieur(input: Res<crate::flight::FlightInput>, mut q: Query<&mut Visibility, With<InterieurExterieur>>) {
    let v = if input.cockpit_view { Visibility::Hidden } else { Visibility::Inherited };
    for mut vis in &mut q {
        vis.set_if_neq(v);
    }
}
