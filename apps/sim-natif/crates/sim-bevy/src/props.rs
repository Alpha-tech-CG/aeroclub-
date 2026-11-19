//! Modèles de la ville modélisés dans Blender (`tools/blender/props_ville.py`
//! → `assets/props/ville.glb`) : véhicules de Brazzaville et lampadaire.
//!
//! Le GLB est découpé en pièces nommées « <modele>.<piece> » ; trafic et
//! éclairage récupèrent ces maillages par leur nom et y posent leurs propres
//! matériaux. Tant que le fichier n'est pas chargé (ou s'il manque), les
//! systèmes gardent leurs formes simples.

use bevy::gltf::{Gltf, GltfMesh};
use bevy::prelude::*;

pub(crate) const FICHIER: &str = "props/ville.glb";

#[derive(Resource)]
pub(crate) struct PropsVille(pub(crate) Handle<Gltf>);

/// Modèles IA de travail (`assets/dev-only/props/ia.glb`, `tools/blender/preparer_maisons.py`) :
/// « taxi » (taxi vert et blanc de Brazzaville). Dev seulement ; absent : modèles Blender.
pub(crate) const FICHIER_IA: &str = "dev-only/props/ia.glb";

#[derive(Resource)]
pub(crate) struct PropsIa(pub(crate) Handle<Gltf>);

/// Maillage et matériau d'origine d'un modèle IA (`nom`), une fois chargé.
pub(crate) fn modele_ia(
    ia: &PropsIa,
    gltfs: &Assets<Gltf>,
    gltf_meshes: &Assets<GltfMesh>,
    nom: &str,
) -> Option<(Handle<Mesh>, Handle<StandardMaterial>)> {
    let g = gltfs.get(&ia.0)?;
    let m = gltf_meshes.get(g.named_meshes.get(nom)?)?;
    let p = m.primitives.first()?;
    Some((p.mesh.clone(), p.material.clone()?))
}

pub(crate) fn charger_props(mut commands: Commands, assets: Res<AssetServer>) {
    if crate::fleet::asset_root().join(FICHIER_IA).is_file() {
        commands.insert_resource(PropsIa(assets.load(FICHIER_IA)));
    }
    if crate::fleet::asset_root().join(FICHIER).is_file() {
        commands.insert_resource(PropsVille(assets.load(FICHIER)));
    } else {
        warn!("{FICHIER} absent : véhicules et lampadaires en formes simples");
    }
}

/// Maillage de la pièce `nom` (« berline.carrosserie »…) si le GLB est chargé.
pub(crate) fn maillage(
    props: &PropsVille,
    gltfs: &Assets<Gltf>,
    gltf_meshes: &Assets<GltfMesh>,
    nom: &str,
) -> Option<Handle<Mesh>> {
    let g = gltfs.get(&props.0)?;
    let m = gltf_meshes.get(g.named_meshes.get(nom)?)?;
    m.primitives.first().map(|p| p.mesh.clone())
}

/// Le GLB est-il prêt (chargé avec ses maillages) ?
pub(crate) fn pret(props: &PropsVille, gltfs: &Assets<Gltf>) -> bool {
    gltfs.get(&props.0).is_some()
}

#[cfg(test)]
mod tests {
    /// Le GLB livré contient toutes les pièces attendues par trafic.rs et eclairage.rs.
    #[test]
    fn pieces_presentes_dans_ville_glb() {
        let b = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/props/ville.glb")).unwrap();
        assert_eq!(&b[..4], b"glTF");
        let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&b[20..20 + n]).unwrap();
        for m in ["berline", "minibus", "bus", "camion"] {
            for p in ["carrosserie", "deco", "vitres", "noir", "phares", "stops"] {
                assert!(json.contains(&format!("\"{m}.{p}\"")), "{m}.{p} manquant");
            }
        }
        assert!(json.contains("\"lampadaire.mat\"") && json.contains("\"lampadaire.lampe\""));
    }
}
