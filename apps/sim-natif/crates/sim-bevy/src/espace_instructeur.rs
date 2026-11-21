//! Espace instructeur : préparer des exercices sans toucher au code.
//!
//! - **Situations** (`situation.rs`) : liste des situations enregistrées (F10)
//!   ou livrées, avec leur consigne ; « Voler » lance un vol directement dans
//!   la situation.
//! - **Missions** (`missions_fichier.rs`) : le programme des vols encadrés.
//!   « Modifier » copie la mission dans le dossier de l'instructeur et l'ouvre
//!   dans l'éditeur de texte ; « Nouvelle mission » crée un modèle ;
//!   « Recharger » relit les fichiers et affiche les erreurs éventuelles.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::situation::Situation;

/// Situation à charger au début du prochain vol (posée par « Voler »).
#[derive(Resource, Default)]
pub(crate) struct SituationDemandee(pub(crate) Option<PathBuf>);

/// Une situation trouvée sur disque.
pub(crate) struct EntreeSituation {
    pub(crate) chemin: PathBuf,
    pub(crate) titre: String,
    pub(crate) consigne: String,
    pub(crate) livree: bool,
}

/// Situations : celles de l'instructeur (récentes d'abord), puis les livrées.
pub(crate) fn situations() -> Vec<EntreeSituation> {
    let mut out = Vec::new();
    for (dossier, livree) in [(crate::situation::dossier(), false), (crate::fleet::asset_root().join("situations"), true)] {
        let Ok(entrees) = std::fs::read_dir(&dossier) else { continue };
        let mut chemins: Vec<PathBuf> = entrees.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
        chemins.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
        for c in chemins {
            let Ok(s) = Situation::lire(&c) else { continue };
            let nom = c.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(EntreeSituation {
                titre: if s.titre.is_empty() { format!("Situation enregistrée ({nom})") } else { s.titre.clone() },
                consigne: s.consigne.clone(),
                chemin: c,
                livree,
            });
        }
    }
    out
}

/// Ouvre un fichier ou un dossier avec l'application du système (Bloc-notes,
/// Explorateur…).
pub(crate) fn ouvrir(chemin: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let cmd = if chemin.is_dir() { "explorer" } else { "notepad" };
        std::process::Command::new(cmd).arg(chemin).spawn().map(|_| ())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open").arg(chemin).spawn().map(|_| ())
    }
}

/// Fichier de l'instructeur pour la mission `id` (s'il existe).
pub(crate) fn fichier_instructeur(id: &str) -> Option<PathBuf> {
    let dossier = crate::career::dossier_missions();
    std::fs::read_dir(&dossier).ok()?.filter_map(|e| e.ok().map(|e| e.path())).find(|p| {
        p.extension().is_some_and(|x| x == "toml")
            && std::fs::read_to_string(p).ok().and_then(|t| crate::missions_fichier::lire(&t).ok()).is_some_and(|f| f.id == id)
    })
}

/// Copie la mission `i` du programme dans le dossier de l'instructeur (même
/// `id` : la copie remplace la mission livrée) et renvoie son chemin.
pub(crate) fn copier_pour_modifier(i: usize) -> Result<PathBuf, String> {
    let liste = crate::career::missions();
    let m = liste.get(i).ok_or("mission introuvable")?;
    if let Some(c) = fichier_instructeur(&m.id) {
        return Ok(c);
    }
    let ordre = ((i as u32) + 1) * 10;
    let f = crate::missions_fichier::MissionFichier::depuis_jeu(m, ordre);
    let texte = toml::to_string_pretty(&f).map_err(|e| e.to_string())?;
    let dossier = crate::career::dossier_missions();
    std::fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let chemin = dossier.join(format!("{ordre:03}_{}.toml", m.id));
    let entete = format!(
        "# Copie de l'instructeur du vol « {} ». Elle remplace la mission livrée de même id.\n# Format : voir assets/missions/LISEZMOI.md. Enregistrer, puis « Recharger » dans l'espace instructeur.\n\n",
        m.title
    );
    std::fs::write(&chemin, entete + &texte).map_err(|e| e.to_string())?;
    Ok(chemin)
}

/// Modèle de nouvelle mission (à la fin du programme).
pub(crate) fn nouvelle_mission() -> Result<PathBuf, String> {
    let dossier = crate::career::dossier_missions();
    std::fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let n = (1..1000).find(|k| !dossier.join(format!("900_ma-mission-{k}.toml")).exists()).unwrap_or(999);
    let chemin = dossier.join(format!("900_ma-mission-{n}.toml"));
    let texte = format!(
        r#"# Nouvelle mission — format : voir assets/missions/LISEZMOI.md.
# Enregistrer, puis « Recharger » dans l'espace instructeur.

id = "ma-mission-{n}"
ordre = 900
phase = "Exercice de l'instructeur"
titre = "Mon exercice"
briefing = "Décris ici l'exercice à l'élève."
theorie = "Rappel de cours"
cours = []
recompense_xp = 100
recompense_credits = 50

[[objectif]]
libelle = "Décoller"
type = "decoller"

[[objectif]]
libelle = "Palier à 2 000 ft (± 100 ft), 20 s"
type = "palier"
alt = 2000
tol = 100
s = 20

[[objectif]]
libelle = "Se poser en douceur (< 400 ft/min)"
type = "poser"
taux_max = 400
"#
    );
    std::fs::write(&chemin, texte).map_err(|e| e.to_string())?;
    Ok(chemin)
}

pub(crate) struct EspaceInstructeurPlugin;

impl Plugin for EspaceInstructeurPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SituationDemandee>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copie_et_modele_lisibles() {
        let dir = std::env::temp_dir().join(format!("apv-essai-instructeur-{}", std::process::id()));
        std::env::set_var("ACADEMIE_DONNEES", &dir);
        let c = copier_pour_modifier(0).unwrap();
        let t = std::fs::read_to_string(&c).unwrap();
        let f = crate::missions_fichier::lire(&t).unwrap();
        assert_eq!(f.id, crate::career::missions()[0].id);
        assert_eq!(fichier_instructeur(&f.id), Some(c));
        let n = nouvelle_mission().unwrap();
        assert!(crate::missions_fichier::lire(&std::fs::read_to_string(n).unwrap()).unwrap().vers_jeu().is_ok());
        let (_, erreurs) = crate::career::charger_missions();
        assert!(erreurs.is_empty(), "{erreurs:?}");
        std::env::remove_var("ACADEMIE_DONNEES");
        let _ = std::fs::remove_dir_all(dir);
    }
}
