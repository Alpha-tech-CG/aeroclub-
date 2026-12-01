//! Avions de ligne garés et véhicules de l'aire de trafic, modélisés dans
//! Blender (`tools/blender/aire_trafic.py` → `assets/aire/aire.glb`) :
//! biréacteur moyen-courrier, turbopropulseur régional, avitailleur, citerne
//! AVGAS, tracteur de repoussage et sa barre, tapis à bagages, tracteur et
//! chariots, bus de piste, voiture « follow-me », véhicule incendie, groupe
//! de parc. Modèles originaux, sans marque.
//!
//! Chaque modèle a deux niveaux de détail (« <modele>.lod0 / .lod1 ») qui se
//! relaient selon la distance à la caméra (`VisibilityRange`) ; les matériaux
//! sont partagés entre tous les modèles (peu d'appels de dessin).
//!
//! Où les poser :
//! - repères « poste:<modele>:<n> » des scènes GLB (l'aérogare de Maya-Maya
//!   place ainsi ses avions à quai et leurs véhicules d'escale,
//!   `tools/blender/monuments.py`) : le modèle devient enfant du repère, donc
//!   du monument (collisions comprises) ;
//! - toute entité portant [`ModeleAire`] (camion-citerne de l'aéroclub…).

use bevy::gltf::{Gltf, GltfMesh};
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::view::VisibilityRange;

pub(crate) const FICHIER: &str = "aire/aire.glb";

#[derive(Resource)]
struct AireGlb(Handle<Gltf>);

/// Modèle de l'aire à habiller dès que le GLB est chargé : `nom` (« avitailleur »…),
/// `rotation` appliquée au modèle (repère Blender exporté : avant = +X).
#[derive(Component, Clone)]
pub(crate) struct ModeleAire {
    pub(crate) nom: String,
    pub(crate) rotation: Quat,
}

impl ModeleAire {
    /// Avant du modèle vers −Z (convention `look_to` des véhicules du jeu).
    pub(crate) fn avant_moins_z(nom: &str) -> Self {
        Self { nom: nom.into(), rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) }
    }
}

/// Distances de relève (m) : détaillé jusqu'à `.0`, simplifié jusqu'à `.1`.
pub(crate) fn portees(nom: &str) -> (f32, f32) {
    match nom {
        "moyen_courrier" | "regional" => (320.0, 4000.0),
        "bus_piste" | "avitailleur" | "pompiers" => (150.0, 1500.0),
        _ => (110.0, 1000.0),
    }
}

pub(crate) struct AireTraficPlugin;

impl Plugin for AireTraficPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, charger).add_systems(Update, (reperer_postes, habiller).chain());
    }
}

fn charger(mut commands: Commands, assets: Res<AssetServer>) {
    if crate::fleet::asset_root().join(FICHIER).is_file() {
        commands.insert_resource(AireGlb(assets.load(FICHIER)));
    } else {
        warn!("{FICHIER} absent : pas d'avions de ligne ni de véhicules d'escale");
    }
}

/// Nom de modèle d'un repère « poste:<modele>:<n> ».
pub(crate) fn modele_du_repere(nom: &str) -> Option<&str> {
    let reste = nom.strip_prefix("poste:")?;
    let m = reste.split(':').next()?;
    (!m.is_empty()).then_some(m)
}

fn reperer_postes(mut commands: Commands, nouveaux: Query<(Entity, &Name), Added<Name>>) {
    for (e, n) in &nouveaux {
        if let Some(m) = modele_du_repere(n.as_str()) {
            commands.entity(e).insert(ModeleAire { nom: m.to_string(), rotation: Quat::IDENTITY });
        }
    }
}

fn habiller(
    mut commands: Commands,
    aire: Option<Res<AireGlb>>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    a_faire: Query<(Entity, &ModeleAire)>,
    mut fait: Local<usize>,
) {
    let Some(aire) = aire else { return };
    if a_faire.is_empty() {
        return;
    }
    let Some(g) = gltfs.get(&aire.0) else { return };
    for (e, m) in &a_faire {
        let (d0, d1) = portees(&m.nom);
        let avion = matches!(m.nom.as_str(), "moyen_courrier" | "regional");
        let racine = commands.spawn((Transform::from_rotation(m.rotation), Visibility::Inherited, Name::new(format!("{}", m.nom)))).id();
        for (k, plage) in [(0.0, d0), (d0, d1)].into_iter().enumerate() {
            let Some(gm) = g.named_meshes.get(format!("{}.lod{k}", m.nom).as_str()).and_then(|h| gltf_meshes.get(h)) else {
                if k == 0 {
                    warn!("aire.glb : modèle {} introuvable", m.nom);
                }
                continue;
            };
            for p in &gm.primitives {
                let mut c = commands.spawn((
                    Mesh3d(p.mesh.clone()),
                    MeshMaterial3d(p.material.clone().unwrap_or_default()),
                    Transform::default(),
                    VisibilityRange::abrupt(plage.0, plage.1),
                ));
                // Ombres : avions aux deux niveaux, véhicules seulement de près.
                if k == 1 && !avion {
                    c.insert(NotShadowCaster);
                }
                let id = c.id();
                commands.entity(racine).add_child(id);
            }
        }
        commands.entity(e).remove::<ModeleAire>().add_child(racine);
        *fait += 1;
    }
    debug!("aire de trafic : {} modèle(s) posé(s)", *fait);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repere_de_poste() {
        assert_eq!(modele_du_repere("poste:moyen_courrier:3"), Some("moyen_courrier"));
        assert_eq!(modele_du_repere("poste:gpu"), Some("gpu"));
        assert_eq!(modele_du_repere("tunnel"), None);
        assert_eq!(modele_du_repere("poste::1"), None);
    }

    /// Le GLB livré contient les deux niveaux de chaque modèle, et l'aérogare
    /// de Maya-Maya ses repères de postes.
    #[test]
    fn modeles_et_postes_presents() {
        let json = |f: &str| {
            let b = std::fs::read(format!("{}/../../assets/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            assert_eq!(&b[..4], b"glTF");
            let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
            String::from_utf8(b[20..20 + n].to_vec()).unwrap()
        };
        let aire = json(FICHIER);
        for m in [
            "moyen_courrier", "regional", "avitailleur", "citerne_avgas", "tracteur_repoussage", "barre_remorquage", "tapis_bagages",
            "tracteur_bagages", "chariot_bagages", "bus_piste", "follow_me", "pompiers", "gpu",
        ] {
            for k in 0..2 {
                assert!(aire.contains(&format!("\"{m}.lod{k}\"")), "{m}.lod{k} manquant");
            }
        }
        let aerogare = json("monuments/aerogare-maya-maya.glb");
        for m in ["moyen_courrier", "regional", "tracteur_repoussage", "avitailleur", "bus_piste"] {
            assert!(aerogare.contains(&format!("\"poste:{m}:1\"")), "poste {m} manquant");
        }
    }
}
