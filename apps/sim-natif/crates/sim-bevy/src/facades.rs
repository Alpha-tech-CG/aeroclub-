//! Façades des bâtiments OSM : les murs (« mur_k » = maisons, « facade_k » =
//! immeubles) reçoivent une texture d'étage (fenêtres, enduit, soubassement)
//! lue avec leur 2e jeu d'UV (u = travée de 3 m, v = étage de 3,2 m, posés par
//! `tools/blender/osm_vers_glb.py`), teintée par la couleur d'origine du mur.

use std::collections::HashMap;

use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;

use crate::decor::Textures;

/// Maillage déjà traité (mur texturé ou autre).
#[derive(Component)]
pub(crate) struct FacadeFaite;

/// Matériaux de façade partagés, par nom de matériau glTF.
#[derive(Resource, Default)]
pub(crate) struct Facades(HashMap<String, Handle<StandardMaterial>>);

/// Type de façade selon le nom du matériau du mur.
pub(crate) fn type_facade(nom: &str) -> Option<bool> {
    if nom.starts_with("mur_") {
        Some(false) // maison
    } else if nom.starts_with("facade_") {
        Some(true) // immeuble
    } else {
        None
    }
}

pub(crate) fn appliquer_facades(
    mut commands: Commands,
    tex: Res<Textures>,
    mut cache: ResMut<Facades>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>), Without<FacadeFaite>>,
) {
    for (e, nom, mut mat) in &mut q {
        commands.entity(e).insert(FacadeFaite);
        let Some(immeuble) = type_facade(&nom.0) else { continue };
        let h = if let Some(h) = cache.0.get(&nom.0) {
            h.clone()
        } else {
            let teinte = materials.get(&mat.0).map(|m| m.base_color).unwrap_or(Color::WHITE);
            let h = materials.add(StandardMaterial {
                base_color: teinte,
                base_color_texture: Some(if immeuble { tex.facade_immeuble.clone() } else { tex.facade_maison.clone() }),
                base_color_channel: bevy::pbr::UvChannel::Uv1,
                // Fenêtres allumées : intensité réglée par `eclairer_facades`.
                emissive_texture: Some(if immeuble { tex.facade_immeuble_nuit.clone() } else { tex.facade_maison_nuit.clone() }),
                emissive_channel: bevy::pbr::UvChannel::Uv1,
                emissive: LinearRgba::BLACK,
                // Les UV comptent en travées/étages ; la texture en couvre 8 × 8.
                uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(1.0 / crate::decor::FACADE_ATLAS as f32)),
                perceptual_roughness: 0.85,
                ..default()
            });
            cache.0.insert(nom.0.clone(), h.clone());
            h
        };
        mat.0 = h;
    }
}

/// Allume les fenêtres au crépuscule (intensité selon la nuit).
pub(crate) fn eclairer_facades(
    clock: Res<crate::world::GameClock>,
    cache: Res<Facades>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut avant: Local<f32>,
) {
    let n = crate::world::nuit(clock.hours);
    if (n - *avant).abs() < 0.02 && !cache.is_changed() {
        return;
    }
    *avant = n;
    for h in cache.0.values() {
        if let Some(m) = materials.get_mut(h) {
            m.emissive = LinearRgba::rgb(3.0 * n, 3.0 * n, 3.0 * n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_murs() {
        assert_eq!(type_facade("mur_3"), Some(false));
        assert_eq!(type_facade("facade_1"), Some(true));
        assert_eq!(type_facade("toit_rouille@1_2"), None);
    }
}
