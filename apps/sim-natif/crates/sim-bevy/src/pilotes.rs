//! Pilotes réalistes du joueur (trajet maison ↔ aéroport) : un homme et une
//! femme, personnes FICTIVES générées par IA sur Tripo (image décrite par un
//! texte → 3D → retopologie à ~18 000 triangles → squelette Mixamo →
//! animations idle / walk / run / sit « sur place »). Ils sont dans
//! `assets/dev-only/tripo/pilotes/` (offre Tripo : non distribuables en
//! l'état). Sans eux, on retombe sur le pilote Quaternius (CC0).
//!
//! L'ordre des animations varie d'un export Tripo à l'autre : on les retrouve
//! par leur nom dans le JSON du GLB, et la taille réelle (Tripo normalise le
//! modèle à ~1 m) est rétablie par une échelle.

use std::collections::HashMap;
use std::path::Path;

/// Modèle du pilote et ce qu'il faut pour l'animer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ModelePilote {
    /// Chemin dans les assets du jeu.
    pub(crate) chemin: String,
    /// Échelle à appliquer pour la taille réelle.
    pub(crate) echelle: f32,
    /// N° des animations repos, marche, course dans le fichier.
    pub(crate) repos: usize,
    pub(crate) marche: usize,
    pub(crate) course: usize,
}

/// Pilote Quaternius (CC0, `tools/personnages.py`) : Idle 0, Run 3, Walk 4.
fn quaternius() -> ModelePilote {
    ModelePilote { chemin: "personnages/pilote.gltf".into(), echelle: 1.0, repos: 0, marche: 4, course: 3 }
}

/// Taille (m) des pilotes : homme 1,78 m, femme 1,68 m.
fn taille(femme: bool) -> f32 {
    if femme {
        1.68
    } else {
        1.78
    }
}

/// Pilote du joueur (`femme` : choix des Paramètres ; outil de dev :
/// `ACADEMIE_PILOTE=homme|femme` l'impose sans toucher à la sauvegarde).
pub(crate) fn modele(femme: bool) -> ModelePilote {
    let femme = match std::env::var("ACADEMIE_PILOTE").as_deref() {
        Ok("femme") => true,
        Ok("homme") => false,
        _ => femme,
    };
    let rel = format!("dev-only/tripo/pilotes/pilote_{}.glb", if femme { "femme" } else { "homme" });
    lire(&crate::fleet::asset_root().join(&rel), femme)
        .map(|(noms, hauteur)| ModelePilote {
            chemin: rel,
            echelle: taille(femme) / hauteur.max(0.1),
            repos: noms["idle"],
            marche: noms["walk"],
            course: noms["run"],
        })
        .unwrap_or_else(quaternius)
}

/// (n° de chaque animation par nom, hauteur du maillage) d'un GLB, s'il a
/// bien les animations idle, walk et run.
fn lire(chemin: &Path, _femme: bool) -> Option<(HashMap<String, usize>, f32)> {
    let b = std::fs::read(chemin).ok()?;
    lire_glb(&b)
}

fn lire_glb(b: &[u8]) -> Option<(HashMap<String, usize>, f32)> {
    if b.len() < 20 || &b[..4] != b"glTF" {
        return None;
    }
    let n = u32::from_le_bytes(b[12..16].try_into().ok()?) as usize;
    let j: serde_json::Value = serde_json::from_slice(b.get(20..20 + n)?).ok()?;
    let noms: HashMap<String, usize> = j["animations"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, a)| Some((a["name"].as_str()?.to_lowercase(), i)))
        .collect();
    if !["idle", "walk", "run"].iter().all(|k| noms.contains_key(*k)) {
        return None;
    }
    // Hauteur : étendue verticale (y) du maillage au repos.
    let mut bas = f32::MAX;
    let mut haut = f32::MIN;
    for m in j["meshes"].as_array()? {
        for p in m["primitives"].as_array()? {
            let a = &j["accessors"][p["attributes"]["POSITION"].as_u64()? as usize];
            bas = bas.min(a["min"][1].as_f64()? as f32);
            haut = haut.max(a["max"][1].as_f64()? as f32);
        }
    }
    (haut > bas).then_some((noms, haut - bas))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animations_par_nom_et_taille_reelle() {
        // GLB minimal : JSON seul, animations dans le désordre (comme Tripo).
        let json = br#"{"animations":[{"name":"run"},{"name":"walk"},{"name":"sit"},{"name":"idle"}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
            "accessors":[{"min":[-0.2,0.0,-0.1],"max":[0.2,0.98,0.1]}]}"#;
        let mut b = b"glTF".to_vec();
        b.extend_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&(json.len() as u32).to_le_bytes());
        b.extend_from_slice(b"JSON");
        b.extend_from_slice(json);
        let (noms, h) = lire_glb(&b).unwrap();
        assert_eq!((noms["idle"], noms["walk"], noms["run"]), (3, 1, 0));
        assert!((h - 0.98).abs() < 1e-4);
    }

    #[test]
    fn pilotes_du_jeu() {
        for femme in [false, true] {
            let m = modele(femme);
            // Modèle Tripo s'il est là (dev), sinon Quaternius ; jamais plus de 2 m.
            if m.chemin.contains("tripo") {
                assert!(m.echelle > 1.0 && m.echelle < 2.5, "{m:?}");
                let mut n = [m.repos, m.marche, m.course];
                n.sort();
                assert!(n[0] != n[1] && n[1] != n[2]);
            } else {
                assert_eq!(m, quaternius());
            }
        }
    }
}
