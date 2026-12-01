//! Carte jouable : régions, zones, points d'intérêt (POI), chunks OSM avec LOD,
//! monuments et progression par phases.
//!
//! Données (toutes locales → jeu hors ligne) dans `assets/regions/` :
//! - `<région>/region.json`, `zones.json`, `pois.json` (formats décrits par
//!   `assets/regions/schemas/*.schema.json`) ; `progression.json` (5 phases) ;
//! - `<région>/chunks/<cx>_<cy>/lod{0,1,2}.glb` : bâtiments, routes, zones et
//!   arbres tirés d'OpenStreetMap par `tools/blender/osm_vers_glb.py` ;
//! - `monuments/<id>.glb` : monuments modélisés à part (sinon forme simple).
//!
//! Les fichiers sur disque priment ; à défaut, les JSON embarqués dans le
//! binaire servent (le jeu démarre toujours). Seule Brazzaville est jouable
//! pour l'instant ; Pointe-Noire a ses données mais pas encore son monde.
//!
//! Chunks : carrés de `taille_chunk_m` (3 km) du repère local (Est, Nord) ;
//! LOD choisi selon la distance à la caméra (avec hystérésis), chunk retiré
//! au-delà de la dernière distance (culling par distance ; le moteur fait en
//! plus le culling par frustum de chaque maillage). Un chunk OSM chargé masque
//! la tuile de ville procédurale correspondante (`region.rs`).

use std::collections::{HashMap, HashSet};

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::camera::ChaseCam;
use crate::career::Career;
use crate::flight::Sim;
use crate::input::SimCommand;
use crate::pages::AppState;
use crate::region::{geo_to_local, TuileProcedurale};
use crate::world::terrain_height;

/// Région dont le monde est construit (repère d'origine FCBB).
/// Région jouable : la région active (`region::r`).
pub(crate) fn region_jouable() -> &'static str {
    &crate::region::r().id
}

/// Distances (m) des niveaux de détail : LOD 0 < 1,2 km < LOD 1 < 3,5 km < LOD 2 < 10 km
/// (réglées par la mesure des images/s sur GPU intégré, voir docs/carte-regions.md).
pub(crate) const LOD_DIST: [f32; 3] = [1200.0, 3500.0, 10000.0];
/// Marge pour ne pas basculer sans cesse entre deux LOD (m).
const HYSTERESIS: f32 = 300.0;

// ---------------------------------------------------------------------------
// Formats JSON.
// ---------------------------------------------------------------------------
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Origine {
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
    pub(crate) altitude: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub(crate) struct RegionDef {
    pub(crate) id: String,
    pub(crate) nom: String,
    pub(crate) origine: Origine,
    pub(crate) taille_chunk_m: f32,
    pub(crate) niveau_eau_m: f32,
}

fn vrai() -> bool {
    true
}

// Champs du format complets (outils, futures pages) même si le jeu n'en lit qu'une partie.
#[allow(dead_code)]
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Poi {
    pub(crate) id: String,
    pub(crate) nom: String,
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
    pub(crate) altitude: Option<f32>,
    #[serde(default)]
    pub(crate) hauteur_m: Option<f32>,
    /// Orientation de l'axe long du monument (degrés depuis le Nord, sens horaire).
    #[serde(default)]
    pub(crate) cap_deg: f32,
    #[serde(default)]
    pub(crate) exclusion_m: Option<f32>,
    pub(crate) description: String,
    pub(crate) importance: u8,
    pub(crate) modele: Option<String>,
    pub(crate) zone: String,
    #[serde(default = "vrai")]
    pub(crate) interactif: bool,
    #[serde(default)]
    pub(crate) source: Option<String>,
}

#[derive(Deserialize)]
struct PoiFile {
    region: String,
    pois: Vec<Poi>,
}

// Champs du format complets (outils, futures pages) même si le jeu n'en lit qu'une partie.
#[allow(dead_code)]
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Zone {
    pub(crate) id: String,
    pub(crate) nom: String,
    /// [lat_min, lon_min, lat_max, lon_max]
    pub(crate) bbox: [f64; 4],
    pub(crate) niveau_detail: u8,
    pub(crate) terrain: String,
    pub(crate) densite_batiments: f32,
    pub(crate) densite_vegetation: f32,
    pub(crate) routes_principales: Vec<String>,
    pub(crate) phase: u8,
}

#[derive(Deserialize)]
struct ZoneFile {
    region: String,
    zones: Vec<Zone>,
}

// Champs du format complets (outils, futures pages) même si le jeu n'en lit qu'une partie.
#[allow(dead_code)]
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Phase {
    pub(crate) numero: u8,
    pub(crate) nom: String,
    pub(crate) region: String,
    pub(crate) xp_min: u32,
    pub(crate) missions: Vec<String>,
    pub(crate) zones: Vec<String>,
}

#[derive(Deserialize)]
struct ProgressionFile {
    phases: Vec<Phase>,
}

const EMB_REGION: &str = include_str!("../../../assets/regions/brazzaville/region.json");
const EMB_ZONES: &str = include_str!("../../../assets/regions/brazzaville/zones.json");
const EMB_POIS: &str = include_str!("../../../assets/regions/brazzaville/pois.json");
const EMB_PROGRESSION: &str = include_str!("../../../assets/regions/progression.json");

/// Lit `assets/<rel>` sur disque (pack téléchargé / mis à jour), sinon la
/// version embarquée dans le binaire.
fn lire<T: DeserializeOwned>(rel: &str, embarque: &str) -> T {
    let path = crate::fleet::asset_root().join(rel);
    if let Ok(txt) = std::fs::read_to_string(&path) {
        match serde_json::from_str(&txt) {
            Ok(v) => return v,
            Err(e) => warn!("{} illisible ({e}) : version embarquée utilisée", path.display()),
        }
    }
    serde_json::from_str(embarque).unwrap_or_else(|e| panic!("{rel} embarqué invalide : {e}"))
}

// ---------------------------------------------------------------------------
// État de la carte.
// ---------------------------------------------------------------------------
#[derive(Resource)]
pub(crate) struct Carte {
    pub(crate) region: RegionDef,
    pub(crate) pois: Vec<Poi>,
    pub(crate) zones: Vec<Zone>,
    pub(crate) phases: Vec<Phase>,
    /// Phase atteinte par l'élève (1..5).
    pub(crate) phase: u8,
    /// Chunks OSM présents sur disque : (cx, cy) → LOD disponibles (bits 0..2).
    pub(crate) chunks: HashMap<(i32, i32), u8>,
}

impl FromWorld for Carte {
    fn from_world(_: &mut World) -> Self {
        let r = region_jouable();
        // Les fichiers embarqués (secours hors disque) sont ceux de Brazzaville.
        let (emb_r, emb_z, emb_p) = if r == crate::region::REGION_DEFAUT {
            (EMB_REGION, EMB_ZONES, EMB_POIS)
        } else {
            (EMB_REGION, r#"{"region": "", "zones": []}"#, r#"{"region": "", "pois": []}"#)
        };
        let region: RegionDef = lire(&format!("regions/{r}/region.json"), emb_r);
        let zones: ZoneFile = lire(&format!("regions/{r}/zones.json"), emb_z);
        let pois: PoiFile = lire(&format!("regions/{r}/pois.json"), emb_p);
        let prog: ProgressionFile = lire("regions/progression.json", EMB_PROGRESSION);
        debug_assert!(zones.region.is_empty() || zones.region == region.id);
        debug_assert!(pois.region.is_empty() || pois.region == region.id);
        // Le monde est construit autour de FCBB (`region.rs`) : une origine ou un
        // niveau d'eau différents dans region.json décaleraient tout.
        let o = &region.origine;
        if (o.latitude - crate::region::r().lat0).abs() > 1e-6
            || (o.longitude - crate::region::r().lon0).abs() > 1e-6
            || (o.altitude - crate::world::field_elev()).abs() > 0.5
            || (region.niveau_eau_m - crate::region::niveau_eau()).abs() > 0.5
        {
            warn!("region.json : origine ou niveau d'eau différents du monde construit");
        }
        let chunks = scanner_chunks(&crate::fleet::asset_root().join("regions").join(r).join("chunks"));
        info!(
            "carte {} : {} zones, {} POI, {} chunk(s) OSM sur disque",
            region.nom,
            zones.zones.len(),
            pois.pois.len(),
            chunks.len()
        );
        Self { region, pois: pois.pois, zones: zones.zones, phases: prog.phases, phase: 1, chunks }
    }
}

/// Liste les dossiers `<cx>_<cy>` et les LOD présents.
fn scanner_chunks(dir: &std::path::Path) -> HashMap<(i32, i32), u8> {
    let mut out = HashMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((a, b)) = name.split_once('_') else { continue };
        let (Ok(cx), Ok(cy)) = (a.parse::<i32>(), b.parse::<i32>()) else { continue };
        let mut mask = 0u8;
        for lod in 0..3 {
            if e.path().join(format!("lod{lod}.glb")).is_file() {
                mask |= 1 << lod;
            }
        }
        if mask != 0 {
            out.insert((cx, cy), mask);
        }
    }
    out
}

impl Carte {
    pub(crate) fn zone(&self, id: &str) -> Option<&Zone> {
        self.zones.iter().find(|z| z.id == id)
    }

    /// Phase qui débloque une zone (progression.json prime sur zones.json).
    pub(crate) fn phase_de_zone(&self, id: &str) -> u8 {
        self.phases
            .iter()
            .find(|p| p.zones.iter().any(|z| z == id))
            .map(|p| p.numero)
            .or_else(|| self.zone(id).map(|z| z.phase))
            .unwrap_or(1)
    }

    pub(crate) fn zone_debloquee(&self, id: &str) -> bool {
        self.phase_de_zone(id) <= self.phase
    }

    fn taille(&self) -> f32 {
        self.region.taille_chunk_m
    }

    /// Rectangle local [est0, nord0, est1, nord1] d'une zone.
    fn rect(z: &Zone) -> [f32; 4] {
        let (n0, e0) = geo_to_local(z.bbox[0], z.bbox[1]);
        let (n1, e1) = geo_to_local(z.bbox[2], z.bbox[3]);
        [e0.min(e1), n0.min(n1), e0.max(e1), n0.max(n1)]
    }

    /// Un chunk OSM est affiché s'il touche une zone détaillée (niveau ≥ 2) débloquée.
    pub(crate) fn chunk_debloque(&self, cx: i32, cy: i32) -> bool {
        let t = self.taille();
        let (e0, n0, e1, n1) = (cx as f32 * t, cy as f32 * t, (cx + 1) as f32 * t, (cy + 1) as f32 * t);
        self.zones.iter().any(|z| {
            let r = Self::rect(z);
            z.niveau_detail >= 2 && self.zone_debloquee(&z.id) && r[0] < e1 && r[2] > e0 && r[1] < n1 && r[3] > n0
        })
    }
}

/// Phase atteinte : la plus haute dont l'XP ET les missions sont acquises.
pub(crate) fn phase_atteinte(phases: &[Phase], xp: u32, reussies: &[String]) -> u8 {
    phases
        .iter()
        .filter(|p| xp >= p.xp_min && p.missions.iter().all(|m| reussies.contains(m)))
        .map(|p| p.numero)
        .max()
        .unwrap_or(1)
        .max(1)
}

/// LOD voulu pour un chunk à la distance `d` (None = ne pas afficher), avec
/// hystérésis par rapport au LOD actuel.
pub(crate) fn lod_voulu(d: f32, actuel: Option<u8>) -> Option<u8> {
    let marge = |lod: usize| if actuel.is_some_and(|a| a as usize <= lod) { HYSTERESIS } else { 0.0 };
    (0..3).find(|&lod| d < LOD_DIST[lod] + marge(lod)).map(|l| l as u8)
}

/// Meilleur LOD disponible pour un LOD voulu (on dégrade, sinon on améliore).
fn lod_dispo(mask: u8, voulu: u8) -> Option<u8> {
    (voulu..3).chain((0..voulu).rev()).find(|l| mask & (1 << l) != 0)
}

// ---------------------------------------------------------------------------
// Progression et chunks.
// ---------------------------------------------------------------------------
/// Met à jour la phase atteinte quand la carrière change.
pub(crate) fn maj_progression(career: Option<Res<Career>>, mut carte: ResMut<Carte>) {
    let Some(c) = career else { return };
    if !c.is_changed() && !carte.is_added() {
        return;
    }
    let p = phase_atteinte(&carte.phases, c.xp, &c.completed);
    // Outil de dev (captures, démonstrations) : `ACADEMIE_PHASE=n` débloque jusqu'à la phase n.
    let p = std::env::var("ACADEMIE_PHASE").ok().and_then(|v| v.parse::<u8>().ok()).map_or(p, |d| p.max(d));
    // Le joueur basé ailleurs qu'à Brazzaville (Paramètres → Région de départ)
    // voit toute sa ville : les phases de SA région sont ouvertes.
    let ici = &crate::region::r().id;
    let p = if *ici != crate::region::REGION_DEFAUT {
        carte.phases.iter().filter(|ph| ph.region == *ici).map(|ph| ph.numero).fold(p, u8::max)
    } else {
        p
    };
    if carte.phase != p {
        info!("carte : phase {p} atteinte");
        carte.phase = p;
    }
}

struct ChunkCharge {
    entite: Entity,
    lod: u8,
}

/// Chunks affichés et entités en attente de retrait (on garde l'ancien LOD
/// le temps que le nouveau se charge, pour éviter un trou).
#[derive(Resource, Default)]
pub(crate) struct ChunksActifs {
    charges: HashMap<(i32, i32), ChunkCharge>,
    retraits: Vec<(Entity, f32)>,
}

// Champs du format complets (outils, futures pages) même si le jeu n'en lit qu'une partie.
#[allow(dead_code)]
#[derive(Component)]
pub(crate) struct ChunkOsm(pub(crate) i32, pub(crate) i32);

/// Niveau de détail du chunk chargé (les LOD 1 et 2 ne projettent pas d'ombre).
#[derive(Component)]
pub(crate) struct LodChunk(pub(crate) u8);

/// Marque déjà posée sur les maillages d'un chunk.
#[derive(Component)]
pub(crate) struct OmbreReglee;

/// Ombres du bâti des chunks : seulement le LOD 0 et seulement en préréglage
/// Haut (sur GPU intégré, ces centaines de milliers de triangles redessinés
/// dans chaque cascade d'ombre divisaient les images/s par deux).
pub(crate) fn ombres_chunks(
    gfx: Res<crate::render::Graphics>,
    mut commands: Commands,
    deja: Query<(Entity, &ParentLod), With<OmbreReglee>>,
    q: Query<(Entity, &Parent), (With<Mesh3d>, Without<OmbreReglee>)>,
    parents: Query<&Parent>,
    lods: Query<&LodChunk>,
) {
    // `try_insert` : le chunk a pu être déchargé (streaming) entre la requête
    // et l'application des commandes ; sans cela le jeu plantait en vol.
    for (e, p) in &q {
        let mut cur = p.get();
        let mut lod = None;
        for _ in 0..8 {
            if let Ok(l) = lods.get(cur) {
                lod = Some(l.0);
                break;
            }
            match parents.get(cur) {
                Ok(pp) => cur = pp.get(),
                Err(_) => break,
            }
        }
        if let Some(l) = lod {
            commands.entity(e).try_insert((OmbreReglee, ParentLod(l)));
            if !(l == 0 && gfx.preset >= crate::render::Preset::Haut) {
                commands.entity(e).try_insert(bevy::pbr::NotShadowCaster);
            }
        }
    }
    // Changement de préréglage : on réapplique aux maillages déjà classés.
    if gfx.is_changed() {
        for (e, l) in &deja {
            if l.0 == 0 && gfx.preset >= crate::render::Preset::Haut {
                commands.entity(e).remove::<bevy::pbr::NotShadowCaster>();
            } else {
                commands.entity(e).try_insert(bevy::pbr::NotShadowCaster);
            }
        }
    }
}

/// LOD du chunk auquel appartient un maillage (posé par `ombres_chunks`).
#[derive(Component)]
pub(crate) struct ParentLod(u8);

/// Charge / change de LOD / retire les chunks selon la position de la caméra.
#[allow(clippy::too_many_arguments)]
pub(crate) fn streamer_chunks(
    mut commands: Commands,
    time: Res<Time>,
    carte: Res<Carte>,
    assets: Res<AssetServer>,
    mut actifs: ResMut<ChunksActifs>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mut tuiles: Query<(&TuileProcedurale, &mut Visibility)>,
    mut minuterie: Local<f32>,
    gfx: Res<crate::render::Graphics>,
    mut en_cours: Local<Option<Handle<bevy::scene::Scene>>>,
) {
    let now = time.elapsed_secs();
    let portee = gfx.preset.portee();
    // Retraits différés.
    actifs.retraits.retain(|&(e, t)| {
        if now >= t {
            commands.entity(e).despawn_recursive();
            false
        } else {
            true
        }
    });
    *minuterie -= time.delta_secs();
    if *minuterie > 0.0 {
        return;
    }
    *minuterie = 0.25;
    let Ok(cam) = cam.get_single() else { return };
    let p = cam.translation();
    let (est, nord) = (p.x, -p.z);
    let t = carte.taille();
    let region = carte.region.id.clone();

    // Un seul quartier en chargement à la fois (jusqu'à 45 Mo chacun) : chargés
    // ensemble, ils arrivaient sur la carte graphique d'un bloc (~0,4 s figée).
    let libre = en_cours.as_ref().is_none_or(|h| !matches!(assets.get_load_state(h), Some(bevy::asset::LoadState::Loading) | Some(bevy::asset::LoadState::NotLoaded)));
    let mut candidats: Vec<(f32, i32, i32, u8)> = Vec::new();
    let mut vus = HashSet::new();
    for (&(cx, cy), &mask) in &carte.chunks {
        if !carte.chunk_debloque(cx, cy) {
            continue;
        }
        let (e0, n0) = (cx as f32 * t, cy as f32 * t);
        let dx = (e0 - est).max(est - (e0 + t)).max(0.0);
        let dy = (n0 - nord).max(nord - (n0 + t)).max(0.0);
        let d = (dx * dx + dy * dy).sqrt();
        let actuel = actifs.charges.get(&(cx, cy)).map(|c| c.lod);
        let Some(voulu) = lod_voulu(d / portee, actuel).and_then(|l| lod_dispo(mask, l)) else { continue };
        vus.insert((cx, cy));
        if actuel == Some(voulu) {
            continue;
        }
        candidats.push((d, cx, cy, voulu));
    }
    candidats.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, cx, cy, voulu) in candidats.iter().take(if libre { 1 } else { 0 }) {
        let (e0, n0) = (cx as f32 * t, cy as f32 * t);
        let path = format!("regions/{region}/chunks/{cx}_{cy}/lod{voulu}.glb");
        let scene: Handle<bevy::scene::Scene> = assets.load(GltfAssetLabel::Scene(0).from_asset(path));
        *en_cours = Some(scene.clone());
        let e = commands
            .spawn((crate::monde::Regional, 
                SceneRoot(scene),
                Transform::from_xyz(e0, 0.0, -n0),
                ChunkOsm(cx, cy),
                LodChunk(voulu),
                Name::new(format!("chunk {cx},{cy} LOD {voulu}")),
            ))
            .id();
        // Bâtiments du LOD 0 (autour de la caméra, donc de l'avion) : solides.
        if voulu == 0 {
            commands.entity(e).insert(crate::collision::Solide {
                noms: &["batiments", "maisons"],
                ..crate::collision::Solide::new("un bâtiment")
            });
        }
        if let Some(old) = actifs.charges.insert((cx, cy), ChunkCharge { entite: e, lod: voulu }) {
            actifs.retraits.push((old.entite, now + 1.5));
        }
    }
    // Chunks trop loin (ou verrouillés) : retirés.
    let partis: Vec<_> = actifs.charges.keys().filter(|k| !vus.contains(k)).copied().collect();
    for k in partis {
        if let Some(c) = actifs.charges.remove(&k) {
            actifs.retraits.push((c.entite, now));
        }
    }
    // La ville procédurale s'efface là où la vraie ville (OSM) est chargée.
    for (tuile, mut vis) in &mut tuiles {
        let v = if actifs.charges.contains_key(&(tuile.0, tuile.1)) { Visibility::Hidden } else { Visibility::Inherited };
        vis.set_if_neq(v);
    }
}

// ---------------------------------------------------------------------------
// Monuments.
// ---------------------------------------------------------------------------
#[derive(Component)]
pub(crate) struct Monument {
    zone: String,
}

/// Pièces d'un monument de remplacement : (taille, centre relatif, couleur, émissif).
fn forme_monument(kind: &str, h: f32) -> Vec<(Vec3, Vec3, [f32; 3])> {
    let blanc = [0.90, 0.89, 0.85];
    match kind {
        "tour" => vec![
            (Vec3::new(30.0, h, 30.0), Vec3::new(0.0, h / 2.0, 0.0), [0.30, 0.42, 0.52]),
            (Vec3::new(32.0, 1.5, 32.0), Vec3::new(0.0, h + 0.75, 0.0), blanc),
        ],
        // Toit bleu-vert : teinte de la basilique Sainte-Anne vue du ciel.
        "edifice_religieux" => vec![
            (Vec3::new(24.0, h * 0.45, 50.0), Vec3::new(0.0, h * 0.225, 0.0), blanc),
            (Vec3::new(26.0, 3.0, 52.0), Vec3::new(0.0, h * 0.45 + 1.5, 0.0), [0.17, 0.38, 0.50]),
            (Vec3::new(9.0, h, 9.0), Vec3::new(0.0, h / 2.0, -27.0), blanc),
            (Vec3::new(10.0, 4.0, 10.0), Vec3::new(0.0, h + 2.0, -27.0), [0.17, 0.38, 0.50]),
        ],
        "stade" => {
            let mut v = vec![(Vec3::new(110.0, 0.3, 70.0), Vec3::new(0.0, 0.15, 0.0), [0.30, 0.55, 0.25])];
            for k in 0..12 {
                let a = k as f32 / 12.0 * std::f32::consts::TAU;
                let c = Vec3::new(a.cos() * 85.0, h / 2.0, a.sin() * 62.0);
                v.push((Vec3::new(36.0, h, 14.0), c, [0.75, 0.75, 0.74]));
            }
            v
        }
        "monument" => vec![
            (Vec3::new(36.0, 3.0, 36.0), Vec3::new(0.0, 1.5, 0.0), [0.70, 0.68, 0.62]),
            (Vec3::new(16.0, h, 16.0), Vec3::new(0.0, h / 2.0 + 3.0, 0.0), blanc),
        ],
        "zone_industrielle" => vec![
            (Vec3::new(50.0, 12.0, 30.0), Vec3::new(0.0, 6.0, 0.0), [0.55, 0.56, 0.58]),
            (Vec3::new(4.0, h, 4.0), Vec3::new(20.0, h / 2.0, 10.0), [0.65, 0.30, 0.25]),
        ],
        _ => vec![(Vec3::new(50.0, h, 22.0), Vec3::new(0.0, h / 2.0, 0.0), [0.86, 0.82, 0.72])],
    }
}

/// Place les monuments : modèle GLB s'il existe (modélisé à part), sinon forme simple.
pub(crate) fn placer_monuments(
    mut commands: Commands,
    carte: Res<Carte>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let balise = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.1, 0.05),
        emissive: LinearRgba::rgb(8.0, 0.4, 0.2),
        ..default()
    });
    let mut n_modeles = 0;
    let mut n_formes = 0;
    for poi in &carte.pois {
        let Some(h) = poi.hauteur_m else { continue };
        let (n, e) = geo_to_local(poi.latitude, poi.longitude);
        // Altitude imposée (tablier d'un pont…) sinon sol du jeu.
        let sol = poi.altitude.unwrap_or_else(|| terrain_height(n, e));
        // Axe long du modèle (+Y Blender = Nord = −Z Bevy) tourné vers `cap_deg`.
        let mut ent = commands.spawn((
            Transform::from_xyz(e, sol, -n).with_rotation(Quat::from_rotation_y(-poi.cap_deg.to_radians())),
            Visibility::Hidden,
            Monument { zone: poi.zone.clone() },
            Name::new(poi.nom.clone()),
            crate::collision::Solide { visible_seulement: true, ..crate::collision::Solide::new(poi.nom.clone()) },
        ));
        // Modèle de travail (ex. généré par IA, licence non commerciale) dans
        // assets/dev-only/ : prioritaire, jamais versionné ni distribué.
        let fichier = poi.modele.as_ref().and_then(|m| {
            let dev = format!("dev-only/{m}");
            if crate::fleet::asset_root().join(&dev).is_file() {
                info!("monument {} : modèle de travail {dev} (développement seulement)", poi.nom);
                Some(dev)
            } else {
                crate::fleet::asset_root().join(m).is_file().then(|| m.clone())
            }
        });
        if let Some(m) = fichier {
            ent.insert(SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(m))));
            n_modeles += 1;
        } else {
            let pieces = forme_monument(&poi.kind, h);
            ent.with_children(|p| {
                for (taille, centre, c) in pieces {
                    let mat = materials.add(StandardMaterial {
                        base_color: Color::srgb(c[0], c[1], c[2]),
                        perceptual_roughness: 0.6,
                        ..default()
                    });
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(mat), Transform::from_translation(centre).with_scale(taille)));
                }
                // Feu d'obstacle sur les édifices hauts (> 60 m).
                if h > 60.0 {
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(balise.clone()), Transform::from_xyz(0.0, h + 3.0, 0.0).with_scale(Vec3::splat(1.2)), NotShadowCaster));
                }
            });
            n_formes += 1;
        }
    }
    info!("monuments : {n_modeles} modèle(s) GLB, {n_formes} forme(s) simple(s)");
}

/// Monuments visibles seulement dans les zones débloquées.
pub(crate) fn visibilite_monuments(carte: Res<Carte>, mut q: Query<(&Monument, &mut Visibility)>) {
    if !carte.is_changed() {
        return;
    }
    for (m, mut v) in &mut q {
        v.set_if_neq(if carte.zone_debloquee(&m.zone) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

// ---------------------------------------------------------------------------
// POI interactifs : le plus proche s'affiche en haut de l'écran ; P = infos.
// ---------------------------------------------------------------------------
#[derive(Resource, Default)]
pub(crate) struct PoiProche {
    pub(crate) index: Option<usize>,
    pub(crate) distance_m: f32,
    pub(crate) cap_deg: f32,
    pub(crate) infos: bool,
}

#[derive(Component)]
pub(crate) struct PoiTexte;

/// Panneau POI (détruit en quittant le vol, comme le HUD).
pub(crate) fn spawn_panneau_poi(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-280.0)),
                width: Val::Px(560.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.62)),
            BorderRadius::all(Val::Px(10.0)),
            Visibility::Hidden,
            PoiTexte,
            StateScoped(AppState::Flight),
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), TextFont { font_size: 14.0, ..default() }, TextColor(Color::srgb(0.92, 0.95, 0.98))));
        });
}

/// Choisit le POI le plus pertinent à proximité de l'avion.
pub(crate) fn chercher_poi(pois: &[Poi], nord: f32, est: f32) -> Option<(usize, f32, f32)> {
    pois.iter()
        .enumerate()
        .filter(|(_, p)| p.interactif)
        .filter_map(|(i, p)| {
            let (pn, pe) = geo_to_local(p.latitude, p.longitude);
            let d = ((pn - nord).powi(2) + (pe - est).powi(2)).sqrt();
            let portee = 1500.0 + p.importance as f32 * 700.0;
            (d < portee).then(|| {
                let cap = (pe - est).atan2(pn - nord).to_degrees().rem_euclid(360.0);
                (i, d, cap, d / (1.0 + 0.5 * p.importance as f32))
            })
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(i, d, cap, _)| (i, d, cap))
}

pub(crate) fn maj_poi(
    sim: Res<Sim>,
    carte: Res<Carte>,
    mut proche: ResMut<PoiProche>,
    mut cmds: EventReader<SimCommand>,
    mut panneau: Query<(&mut Visibility, &Children), With<PoiTexte>>,
    mut textes: Query<&mut Text>,
) {
    for c in cmds.read() {
        if *c == SimCommand::PoiInfo {
            proche.infos = !proche.infos;
        }
    }
    let pos = sim.0.state.position_arr();
    match chercher_poi(&carte.pois, pos[0], pos[1]) {
        Some((i, d, cap)) => {
            proche.index = Some(i);
            proche.distance_m = d;
            proche.cap_deg = cap;
        }
        None => proche.index = None,
    }
    let Ok((mut vis, enfants)) = panneau.get_single_mut() else { return };
    let Some(i) = proche.index else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    vis.set_if_neq(Visibility::Inherited);
    let poi = &carte.pois[i];
    let mut s = format!("{}  ·  {:.1} km au {:03.0}°", poi.nom, proche.distance_m / 1000.0, proche.cap_deg);
    let ph = carte.phase_de_zone(&poi.zone);
    if ph > carte.phase {
        if let Some(p) = carte.phases.iter().find(|p| p.numero == ph) {
            s += &format!("\nZone verrouillée — phase {} « {} » : {} XP", p.numero, p.nom, p.xp_min);
            if !p.missions.is_empty() {
                s += &format!(" + missions {}", p.missions.join(", "));
            }
        }
    } else if proche.infos {
        let zone = carte.zone(&poi.zone).map(|z| z.nom.as_str()).unwrap_or("");
        s += &format!("\n{}\nZone : {zone}", poi.description);
    } else {
        s += "   (P : infos)";
    }
    for e in enfants.iter() {
        if let Ok(mut t) = textes.get_mut(*e) {
            if t.0 != s {
                t.0 = s.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNR_REGION: &str = include_str!("../../../assets/regions/pointe-noire/region.json");
    const PNR_ZONES: &str = include_str!("../../../assets/regions/pointe-noire/zones.json");
    const PNR_POIS: &str = include_str!("../../../assets/regions/pointe-noire/pois.json");

    fn verifier(region: &str, zones: &str, pois: &str) {
        let r: RegionDef = serde_json::from_str(region).unwrap();
        let z: ZoneFile = serde_json::from_str(zones).unwrap();
        let p: PoiFile = serde_json::from_str(pois).unwrap();
        assert_eq!(z.region, r.id);
        assert_eq!(p.region, r.id);
        let ids: HashSet<_> = z.zones.iter().map(|z| z.id.as_str()).collect();
        assert_eq!(ids.len(), z.zones.len(), "{} : ids de zones en double", r.id);
        let mut vus = HashSet::new();
        for poi in &p.pois {
            assert!(vus.insert(poi.id.as_str()), "POI en double : {}", poi.id);
            assert!(ids.contains(poi.zone.as_str()), "{} : zone inconnue {}", poi.id, poi.zone);
            assert!((1..=5).contains(&poi.importance), "{}", poi.id);
            assert!(poi.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{}", poi.id);
        }
        for zo in &z.zones {
            assert!(zo.bbox[0] < zo.bbox[2] && zo.bbox[1] < zo.bbox[3], "bbox de {}", zo.id);
            assert!((0.0..=1.0).contains(&zo.densite_batiments) && (0.0..=1.0).contains(&zo.densite_vegetation));
            assert!((1..=5).contains(&zo.phase));
        }
    }

    #[test]
    fn donnees_brazzaville_et_pointe_noire_valides() {
        verifier(EMB_REGION, EMB_ZONES, EMB_POIS);
        verifier(PNR_REGION, PNR_ZONES, PNR_POIS);
    }

    #[test]
    fn origine_de_la_region_identique_au_monde() {
        let r: RegionDef = serde_json::from_str(EMB_REGION).unwrap();
        assert_eq!(r.origine.latitude, crate::region::r().lat0);
        assert_eq!(r.origine.longitude, crate::region::r().lon0);
        assert_eq!(r.origine.altitude, crate::world::field_elev());
        assert_eq!(r.niveau_eau_m, crate::region::niveau_eau());
    }

    #[test]
    fn progression_par_phases() {
        let p: ProgressionFile = serde_json::from_str(EMB_PROGRESSION).unwrap();
        assert_eq!(p.phases.len(), 5);
        assert_eq!(phase_atteinte(&p.phases, 0, &[]), 1);
        // XP suffisante mais mission manquante : pas de phase 2.
        assert_eq!(phase_atteinte(&p.phases, 700, &[]), 1);
        assert_eq!(phase_atteinte(&p.phases, 700, &["circuit".into()]), 2);
        let toutes = ["circuit".to_string(), "montee".into(), "approche".into()];
        assert_eq!(phase_atteinte(&p.phases, 5000, &toutes), 5);
        // Toutes les zones des phases existent dans les fichiers de zones.
        let zb: ZoneFile = serde_json::from_str(EMB_ZONES).unwrap();
        let zp: ZoneFile = serde_json::from_str(PNR_ZONES).unwrap();
        let ids: HashSet<_> = zb.zones.iter().chain(zp.zones.iter()).map(|z| z.id.clone()).collect();
        for ph in &p.phases {
            for z in &ph.zones {
                assert!(ids.contains(z), "phase {} : zone inconnue {z}", ph.numero);
            }
        }
    }

    #[test]
    fn lod_avec_hysteresis() {
        assert_eq!(lod_voulu(1000.0, None), Some(0));
        assert_eq!(lod_voulu(3000.0, None), Some(1));
        assert_eq!(lod_voulu(9_000.0, None), Some(2));
        assert_eq!(lod_voulu(20_000.0, None), None);
        // Juste au-delà du seuil : on garde le LOD fin déjà chargé.
        assert_eq!(lod_voulu(1300.0, Some(0)), Some(0));
        assert_eq!(lod_voulu(1600.0, Some(0)), Some(1));
        // LOD manquant : on prend le plus proche disponible.
        assert_eq!(lod_dispo(0b100, 0), Some(2));
        assert_eq!(lod_dispo(0b001, 2), Some(0));
    }

    #[test]
    fn poi_le_plus_proche() {
        let p: PoiFile = serde_json::from_str(EMB_POIS).unwrap();
        // Au-dessus de la basilique Sainte-Anne.
        let b = p.pois.iter().find(|x| x.id == "basilique-sainte-anne").unwrap();
        let (n, e) = geo_to_local(b.latitude, b.longitude);
        let (i, d, _) = chercher_poi(&p.pois, n, e).unwrap();
        assert_eq!(p.pois[i].id, "basilique-sainte-anne");
        assert!(d < 1.0);
        // Loin de tout : rien.
        assert!(chercher_poi(&p.pois, 60_000.0, 60_000.0).is_none());
    }
}
