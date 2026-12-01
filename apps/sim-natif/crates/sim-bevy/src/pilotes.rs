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
    let femme = femme_choisie(femme);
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

/// Choix des Paramètres, ou `ACADEMIE_PILOTE=homme|femme` (outil de dev).
pub(crate) fn femme_choisie(femme: bool) -> bool {
    match std::env::var("ACADEMIE_PILOTE").as_deref() {
        Ok("femme") => true,
        Ok("homme") => false,
        _ => femme,
    }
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

// ===========================================================================
// Personnages du jeu : les mêmes deux modèles pour toutes les personnes de
// l'aérodrome (passagers, agents de piste, mécaniciens, pompiste). Personne
// n'est assis dans l'avion (choix de l'utilisateur, 2026-12-01).
//
// - Foule : version allégée `pilote_*_foule.glb` (~4 000 triangles, textures
//   1024², `tools/blender/pilotes_foule.py`), sans ombre portée, dessinée
//   jusqu'à `PORTEE_FOULE` m ; au-delà une silhouette de trois blocs, et
//   l'animation est arrêtée (son coût CPU dépend du nombre de squelettes).
// - Tenues : `tenue.wgsl` reteint chemise, pantalon et peau d'après leur
//   couleur dans l'unique texture : une seule texture par modèle.
// - Repli (version distribuée, sans `assets/dev-only/`) : silhouettes simples.
// ===========================================================================

use bevy::pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::render::view::VisibilityRange;

/// Distance (m) jusqu'à laquelle la foule est dessinée en modèle 3D.
const PORTEE_FOULE: f32 = 150.0;
/// Fondu modèle ↔ silhouette (m).
const FONDU: f32 = 15.0;
/// Silhouettes de blocs jusqu'à cette distance (m).
const PORTEE_SILHOUETTE: f32 = 500.0;

pub(crate) type MatTenue = ExtendedMaterial<StandardMaterial, TeinteTenue>;

const SHADER_TENUE: Handle<Shader> = Handle::weak_from_u128(0x3c51_88d2_6a0e_4f7b_9e13_b4c2_70a9_d615);

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct TeinteTenue {
    #[uniform(100)]
    haut: Vec4,
    #[uniform(101)]
    bas: Vec4,
    #[uniform(102)]
    peau: Vec4,
}

impl MaterialExtension for TeinteTenue {
    fn fragment_shader() -> ShaderRef {
        SHADER_TENUE.into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        SHADER_TENUE.into()
    }
}

/// Ce que porte une personne : couleurs (sRGB) du haut et du bas, `None` =
/// uniforme d'origine (chemise blanche, pantalon marine) ; facteur de peau.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Tenue {
    pub(crate) haut: Option<[f32; 3]>,
    pub(crate) bas: Option<[f32; 3]>,
    pub(crate) peau: f32,
}

impl Tenue {
    pub(crate) const UNIFORME: Tenue = Tenue { haut: None, bas: None, peau: 1.0 };
    /// Agent de piste / pompiste : gilet orange, pantalon marine.
    pub(crate) const GILET: Tenue = Tenue { haut: Some([1.0, 0.42, 0.04]), bas: None, peau: 1.0 };
    /// Mécanicien : combinaison bleu roi.
    pub(crate) const COMBINAISON: Tenue = Tenue { haut: Some([0.12, 0.25, 0.55]), bas: Some([0.12, 0.25, 0.55]), peau: 1.0 };

    /// Tenue de ville tirée au hasard (`a`, `b`, `c` dans [0, 1)).
    pub(crate) fn civile(a: f32, b: f32, c: f32) -> Tenue {
        const HAUTS: [[f32; 3]; 12] = [
            [0.85, 0.30, 0.10], [0.95, 0.75, 0.10], [0.10, 0.45, 0.75], [0.15, 0.60, 0.30], [0.75, 0.10, 0.35],
            [0.95, 0.95, 0.95], [0.55, 0.20, 0.60], [0.20, 0.25, 0.45], [0.90, 0.50, 0.65], [0.30, 0.70, 0.75],
            [0.85, 0.85, 0.80], [0.60, 0.15, 0.12],
        ];
        const BAS: [[f32; 3]; 6] = [[0.12, 0.12, 0.15], [0.20, 0.22, 0.30], [0.35, 0.30, 0.22], [0.08, 0.08, 0.08], [0.55, 0.50, 0.40], [0.80, 0.78, 0.72]];
        let i = |x: f32, n: usize| ((x * n as f32) as usize).min(n - 1);
        Tenue { haut: Some(HAUTS[i(a, HAUTS.len())]), bas: Some(BAS[i(b, BAS.len())]), peau: 0.8 + 0.45 * c }
    }

    /// Clé du matériau partagé.
    fn cle(&self) -> u64 {
        let q = |x: f32| (x.clamp(0.0, 2.0) * 63.0) as u64;
        let c = |o: Option<[f32; 3]>| o.map(|c| 1 + q(c[0]) + (q(c[1]) << 7) + (q(c[2]) << 14)).unwrap_or(0);
        c(self.haut) ^ (c(self.bas) << 21) ^ (q(self.peau) << 42)
    }

    fn teinte(&self) -> TeinteTenue {
        let v = |o: Option<[f32; 3]>| match o {
            Some(c) => Color::srgb(c[0], c[1], c[2]).to_linear().to_vec3().extend(1.0),
            None => Vec4::ZERO,
        };
        TeinteTenue { haut: v(self.haut), bas: v(self.bas), peau: Vec4::new(self.peau, 0.15, 0.0, 0.0) }
    }

    /// Couleurs (haut, bas, peau) des silhouettes de blocs.
    fn couleurs(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let p = 0.32 * self.peau;
        (self.haut.unwrap_or([0.92, 0.92, 0.92]), self.bas.unwrap_or([0.08, 0.10, 0.20]), [p, p * 0.62, p * 0.4])
    }
}

/// Ce que fait la personne (animation jouée).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Geste {
    Repos,
    Marche,
}

/// Une personne. L'entité regarde vers −Z (comme `look_to`), pieds à
/// l'origine. Le modèle (ou la silhouette) est créé en enfant.
#[derive(Component, Clone, Debug)]
pub(crate) struct Humain {
    pub(crate) femme: bool,
    /// Modèle allégé, sans ombre, silhouette au loin.
    pub(crate) foule: bool,
    pub(crate) tenue: Tenue,
    pub(crate) geste: Geste,
    /// Vitesse de l'animation (1 = normale).
    pub(crate) vitesse: f32,
    /// Instant de départ dans l'animation (s), pour désynchroniser la foule.
    pub(crate) phase: f32,
}

impl Humain {
    pub(crate) fn foule(femme: bool, tenue: Tenue) -> Self {
        Humain { femme, foule: true, tenue, geste: Geste::Repos, vitesse: 1.0, phase: 0.0 }
    }
}

/// État interne : lecteur d'animation trouvé, geste joué, animation coupée au loin.
#[derive(Component, Default)]
pub(crate) struct Incarne {
    joueur: Option<Entity>,
    joue: Option<Geste>,
    gele: bool,
}

/// Modèle chargé : scène, graphe d'animation (repos, marche), échelle.
#[derive(Clone)]
struct Corps {
    scene: Handle<Scene>,
    graphe: Handle<AnimationGraph>,
    noeuds: [AnimationNodeIndex; 2],
    echelle: f32,
}

#[derive(Resource)]
pub(crate) struct Humains {
    /// [homme, femme] × [complet, foule] ; `None` = repli silhouettes.
    corps: [[Option<Corps>; 2]; 2],
    cube: Handle<Mesh>,
    tete: Handle<Mesh>,
    blocs: HashMap<u64, [Handle<StandardMaterial>; 3]>,
    tenues: HashMap<(AssetId<StandardMaterial>, u64), Handle<MatTenue>>,
}

fn charger_corps(assets: &AssetServer, graphs: &mut Assets<AnimationGraph>, femme: bool, foule: bool) -> Option<Corps> {
    let nom = if femme { "femme" } else { "homme" };
    let rel = format!("dev-only/tripo/pilotes/pilote_{nom}{}.glb", if foule { "_foule" } else { "" });
    let (noms, hauteur) = lire(&crate::fleet::asset_root().join(&rel), femme)?;
    let clips = [noms["idle"], noms["walk"]].map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(rel.clone())));
    let (graphe, n) = AnimationGraph::from_clips(clips);
    Some(Corps {
        scene: assets.load(GltfAssetLabel::Scene(0).from_asset(rel)),
        graphe: graphs.add(graphe),
        noeuds: [n[0], n[1]],
        echelle: taille(femme) / hauteur.max(0.1),
    })
}

pub(crate) struct HumainsPlugin;

impl Plugin for HumainsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(&SHADER_TENUE, Shader::from_wgsl(include_str!("tenue.wgsl"), "tenue.wgsl"));
        app.add_plugins(MaterialPlugin::<MatTenue>::default())
            .add_systems(PreStartup, preparer_humains)
            .add_systems(Update, (alignement_dev, incarner, habiller).chain())
            .add_systems(PostUpdate, (gestes, geler_au_loin).chain().before(bevy::app::Animation));
    }
}

fn preparer_humains(mut commands: Commands, assets: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut corps: [[Option<Corps>; 2]; 2] = Default::default();
    // `ACADEMIE_SANS=humains` : comme la version distribuée (mesures, essais).
    let sans = std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "humains");
    for (i, femme) in [false, true].into_iter().enumerate().filter(|_| !sans) {
        corps[i][0] = charger_corps(&assets, &mut graphs, femme, false);
        // Sans version allégée : le modèle complet sert aussi à la foule.
        corps[i][1] = charger_corps(&assets, &mut graphs, femme, true).or_else(|| corps[i][0].clone());
    }
    if corps.iter().flatten().all(Option::is_none) {
        info!("personnages : modèles dev-only absents, silhouettes simples (version distribuée)");
    } else {
        info!("personnages : pilotes Tripo (dev-only, NON distribuables) pour la foule et l'équipage");
    }
    commands.insert_resource(Humains {
        corps,
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        tete: meshes.add(Sphere::new(0.12).mesh().ico(1).expect("icosphère")),
        blocs: Default::default(),
        tenues: Default::default(),
    });
}

/// Silhouette de trois blocs (jambes, buste, tête), vue de loin ou en repli.
fn silhouette(p: &mut ChildBuilder, h: &mut Humains, materials: &mut Assets<StandardMaterial>, tenue: &Tenue, femme: bool, portee: Option<VisibilityRange>) {
    let [haut, bas, peau] = h
        .blocs
        .entry(tenue.cle())
        .or_insert_with(|| {
            let (a, b, c) = tenue.couleurs();
            [a, b, c].map(|c| materials.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.85, ..default() }))
        })
        .clone();
    let k = taille(femme) / 1.75;
    let b = |c: Vec3, s: Vec3| Transform::from_translation(c * k).with_scale(s * k);
    let mut pose = |m: Handle<Mesh>, mat: Handle<StandardMaterial>, t: Transform| {
        let mut e = p.spawn((Mesh3d(m), MeshMaterial3d(mat), t, NotShadowCaster));
        if let Some(r) = &portee {
            e.insert(r.clone());
        }
    };
    pose(h.cube.clone(), bas, b(Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.32, 0.84, 0.24)));
    pose(h.cube.clone(), haut, b(Vec3::new(0.0, 1.13, 0.0), Vec3::new(0.44, 0.6, 0.26)));
    pose(h.tete.clone(), peau, b(Vec3::new(0.0, 1.57, 0.0), Vec3::ONE));
}

/// Crée le modèle (ou la silhouette) de chaque nouvelle personne.
fn incarner(mut commands: Commands, mut h: ResMut<Humains>, mut materials: ResMut<Assets<StandardMaterial>>, nouveaux: Query<(Entity, &Humain), Added<Humain>>) {
    for (e, hu) in &nouveaux {
        let corps = h.corps[hu.femme as usize][hu.foule as usize].clone();
        let h = &mut *h;
        commands.entity(e).insert(Incarne::default()).with_children(|p| match corps {
            Some(c) => {
                p.spawn((
                    SceneRoot(c.scene),
                    // Le modèle regarde vers +Z : demi-tour pour regarder vers −Z.
                    Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)).with_scale(Vec3::splat(c.echelle)),
                ));
                if hu.foule {
                    let loin = VisibilityRange { start_margin: PORTEE_FOULE..PORTEE_FOULE + FONDU, end_margin: PORTEE_SILHOUETTE..PORTEE_SILHOUETTE + 20.0, use_aabb: false };
                    silhouette(p, h, &mut materials, &hu.tenue, hu.femme, Some(loin));
                }
            }
            None => silhouette(p, h, &mut materials, &hu.tenue, hu.femme, None),
        });
    }
}

/// Une fois la scène chargée : animation, tenue, ombres et portée de la foule.
#[allow(clippy::too_many_arguments)]
fn habiller(
    mut commands: Commands,
    mut h: ResMut<Humains>,
    standards: Res<Assets<StandardMaterial>>,
    mut tenues: ResMut<Assets<MatTenue>>,
    joueurs: Query<Entity, Added<AnimationPlayer>>,
    mailles: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<bevy::render::mesh::skinning::SkinnedMesh>>,
    parents: Query<&Parent>,
    mut humains: Query<(&Humain, &mut Incarne)>,
) {
    for e in &joueurs {
        let Some(a) = parents.iter_ancestors(e).find(|a| humains.contains(*a)) else { continue };
        if let Ok((_, mut inc)) = humains.get_mut(a) {
            inc.joueur = Some(e);
            inc.joue = None;
        }
    }
    for (e, mat) in &mailles {
        let Some(a) = parents.iter_ancestors(e).find(|a| humains.contains(*a)) else { continue };
        let Ok((hu, _)) = humains.get(a) else { continue };
        let Some(source) = standards.get(&mat.0) else { continue };
        let cle = (mat.0.id(), hu.tenue.cle());
        let m = h.tenues.entry(cle).or_insert_with(|| tenues.add(ExtendedMaterial { base: source.clone(), extension: hu.tenue.teinte() })).clone();
        let mut c = commands.entity(e);
        c.remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(m));
        if hu.foule {
            c.insert((NotShadowCaster, VisibilityRange { start_margin: 0.0..0.0, end_margin: PORTEE_FOULE..PORTEE_FOULE + FONDU, use_aabb: false }));
        }
    }
}

/// Joue l'animation du geste en cours (au changement de geste).
fn gestes(mut commands: Commands, h: Res<Humains>, mut humains: Query<(&Humain, &mut Incarne)>, mut joueurs: Query<&mut AnimationPlayer>) {
    for (hu, mut inc) in &mut humains {
        let Some(j) = inc.joueur else { continue };
        if inc.joue == Some(hu.geste) || inc.gele {
            continue;
        }
        let Some(c) = &h.corps[hu.femme as usize][hu.foule as usize] else { continue };
        let Ok(mut p) = joueurs.get_mut(j) else { continue };
        let n = c.noeuds[hu.geste as usize];
        p.stop_all();
        p.play(n).repeat().set_speed(hu.vitesse).seek_to(hu.phase);
        commands.entity(j).insert(AnimationGraphHandle(c.graphe.clone()));
        inc.joue = Some(hu.geste);
    }
}

/// Outil de capture : `ACADEMIE_HUMAINS_ICI=1` aligne une rangée de
/// personnes (toutes les tenues, hommes et femmes, à l'arrêt puis en marche)
/// 12 m devant l'avion du joueur, tournées vers l'avant (captures : `ACADEMIE_ORBITE=180,8,22`).
fn alignement_dev(
    mut commands: Commands,
    avion: Query<&GlobalTransform, With<crate::aircraft_view::AircraftRoot>>,
    time: Res<Time>,
    mut fait: Local<u32>,
) {
    if *fait > 0 || std::env::var("ACADEMIE_HUMAINS_ICI").is_err() {
        return;
    }
    let Ok(a) = avion.get_single() else { return };
    // Attendre que l'avion soit posé à sa place (vol lancé).
    if time.elapsed_secs() < 6.0 || a.translation().length() < 50.0 {
        return;
    }
    *fait = 1;
    let avant = a.forward().as_vec3().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let cote = avant.cross(Vec3::Y);
    let tenues = [Tenue::UNIFORME, Tenue::GILET, Tenue::COMBINAISON, Tenue::civile(0.1, 0.2, 0.3), Tenue::civile(0.35, 0.9, 0.9), Tenue::civile(0.75, 0.5, 0.0), Tenue::civile(0.6, 0.05, 0.6), Tenue::civile(0.95, 0.7, 0.4)];
    for (i, tenue) in tenues.into_iter().enumerate() {
        let k = i as f32 - 3.5;
        let mut p = a.translation() + avant * 12.0 + cote * k * 1.4;
        p.y = crate::world::terrain_mesh_height(-p.z, p.x) + crate::aircraft_view::rehausse_aerodrome(p);
        let mut h = Humain { foule: i % 2 == 1, ..Humain::foule(i % 2 == 1, tenue) };
        h.geste = if i % 3 == 2 { Geste::Marche } else { Geste::Repos };
        h.phase = i as f32 * 0.7;
        commands.spawn((h, Transform::from_translation(p).looking_to(avant, Vec3::Y), Visibility::Inherited, Name::new("Personne (essai)")));
    }
}

/// Arrête l'animation de la foule hors de portée (au-delà, seule la
/// silhouette est dessinée) : `animate_targets` ignore un lecteur sans graphe.
fn geler_au_loin(mut commands: Commands, cam: Query<&GlobalTransform, With<crate::camera::ChaseCam>>, mut humains: Query<(&Humain, &mut Incarne, &GlobalTransform)>) {
    let Ok(cam) = cam.get_single() else { return };
    let c = cam.translation();
    for (hu, mut inc, t) in &mut humains {
        let Some(j) = inc.joueur else { continue };
        if !hu.foule {
            continue;
        }
        let loin = t.translation().distance(c) > PORTEE_FOULE + FONDU + 10.0;
        if loin && !inc.gele {
            commands.entity(j).remove::<AnimationGraphHandle>();
            inc.gele = true;
        } else if !loin && inc.gele {
            inc.gele = false;
            inc.joue = None; // `gestes` relance l'animation
        }
    }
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
    fn tenues_distinctes_et_teintes() {
        // Une clé par tenue (matériaux partagés) ; l'uniforme ne teint rien.
        let t = [Tenue::UNIFORME, Tenue::GILET, Tenue::COMBINAISON, Tenue::civile(0.0, 0.0, 0.0), Tenue::civile(0.99, 0.99, 0.99)];
        for (i, a) in t.iter().enumerate() {
            for b in &t[i + 1..] {
                assert_ne!(a.cle(), b.cle(), "{a:?} {b:?}");
            }
        }
        let u = Tenue::UNIFORME.teinte();
        assert_eq!((u.haut.w, u.bas.w), (0.0, 0.0));
        let g = Tenue::GILET.teinte();
        assert_eq!((g.haut.w, g.bas.w), (1.0, 0.0));
        // Peau des passants entre 0,8 et 1,25.
        assert!((0.8..=1.25).contains(&Tenue::civile(0.5, 0.5, 0.99).peau));
    }

    #[test]
    fn version_foule_allegee() {
        // Si les modèles dev-only sont là, la version foule existe et garde
        // repos + marche, avec la même taille.
        for femme in [false, true] {
            let nom = if femme { "femme" } else { "homme" };
            let dir = crate::fleet::asset_root().join("dev-only/tripo/pilotes");
            let (Some((_, h1)), Some((n2, h2))) = (lire(&dir.join(format!("pilote_{nom}.glb")), femme), lire(&dir.join(format!("pilote_{nom}_foule.glb")), femme)) else {
                continue;
            };
            assert!(n2.contains_key("idle") && n2.contains_key("walk"));
            assert!((h1 - h2).abs() < 0.03, "{h1} {h2}");
        }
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
