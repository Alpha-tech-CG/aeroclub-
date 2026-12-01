//! Maisons « type Brazzaville » au niveau du sol.
//!
//! Les chunks OSM ont des maisons-boîtes (bien vues d'avion). Près de la
//! caméra, chaque maison relevée par `tools/blender/osm_vers_glb.py --maisons`
//! (`assets/regions/<id>/maisons.bin`) reçoit un vrai modèle 3D tiré des
//! types de la ville (villas à toit orange ou rouge, maisons en tôle, petits
//! immeubles blancs…), mis à l'échelle de son emprise. Le travail se fait par
//! cellules de 250 m : dans une cellule proche, les maisons-boîtes du chunk
//! (objet « maisons_i_j ») sont masquées et les modèles posés à leur place.
//!
//! Modèles :
//! - `assets/maisons/congo.glb` (kit original, `tools/blender/maisons_congo.py`,
//!   distribué avec le jeu) : maisons et immeubles en VRAIES dimensions ; pour
//!   chaque emprise on prend le modèle le plus proche en longueur, largeur et
//!   hauteur (`maisons.bin`, hauteurs Open Buildings 2.5D), puis on l'étire
//!   légèrement pour coller à l'emprise (hauteur bornée à ±20 % : portes et
//!   fenêtres gardent leur taille) ;
//! - sinon `assets/dev-only/maisons/maisons.glb` (modèles Tripo, développement
//!   seulement, `tools/blender/preparer_maisons.py`), grand côté X = 1, mis à
//!   l'échelle sans déformation. Les arbres « arbre_k » viennent toujours de là.
//! Les instances partagent maillage et matériau : Bevy les regroupe.

use std::collections::{HashMap, HashSet};

use bevy::gltf::{Gltf, GltfMesh};
use bevy::prelude::*;

use bevy::render::mesh::MeshAabb;
use bevy::render::view::VisibilityRange;

use crate::camera::ChaseCam;
use crate::world::terrain_mesh_height;

const FICHIER_MODELES: &str = "dev-only/maisons/maisons.glb";
/// Kit de maisons originales (vraies dimensions, un seul matériau d'atlas).
const FICHIER_KIT: &str = "maisons/congo.glb";
/// Rayon (m) autour de la caméra où les maisons sont modélisées.
const RAYON: f32 = 650.0;
/// Au-dessus de cette hauteur sol (m), on garde les boîtes des chunks.
const PLAFOND: f32 = 450.0;
/// Cellule (m) : index spatial ET regroupement des maisons-boîtes des chunks
/// (objets « maisons_i_j », = CELLULE_MAISONS d'osm_vers_glb.py).
pub(crate) const MAILLE: f32 = 250.0;
/// Déplacement (m) de la caméra qui déclenche une mise à jour.
const PAS_MAJ: f32 = 40.0;
/// Créations au plus par image (pas d'à-coup).
const PAR_IMAGE: usize = 1500;
/// Distances (m) de passage détaillé → moyen → léger (maisons).
pub(crate) const PALIERS_MAISONS: [f32; 2] = [70.0, 200.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Maison {
    pub(crate) est: f32,
    pub(crate) nord: f32,
    pub(crate) long: f32,
    pub(crate) large: f32,
    pub(crate) angle: f32,
    pub(crate) base: f32,
    pub(crate) hauteur: f32,
    pub(crate) immeuble: bool,
    pub(crate) graine: u8,
}

/// Lit `maisons.bin` (format décrit dans `osm_vers_glb.py`, `ecrire_maisons`).
pub(crate) fn lire_maisons(b: &[u8]) -> Vec<Maison> {
    if b.len() < 8 || &b[..4] != b"MAIS" {
        return Vec::new();
    }
    let n = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    (0..n)
        .map(|i| 8 + 32 * i)
        .take_while(|o| o + 32 <= b.len())
        .map(|o| Maison {
            est: f(o),
            nord: f(o + 4),
            long: f(o + 8),
            large: f(o + 12),
            angle: f(o + 16),
            base: f(o + 20),
            hauteur: f(o + 24),
            immeuble: b[o + 28] == 1,
            graine: b[o + 29],
        })
        .collect()
}

fn cle(est: f32, nord: f32) -> (i32, i32) {
    ((est / MAILLE).floor() as i32, (nord / MAILLE).floor() as i32)
}

/// Un type de bâtiment : version détaillée, version légère, dimensions du
/// modèle normalisé (x = 1 le long du grand côté, y = hauteur, z = largeur).
#[derive(Clone)]
pub(crate) struct TypeMaison {
    pub(crate) pres: (Handle<Mesh>, Handle<StandardMaterial>),
    pub(crate) moyen: (Handle<Mesh>, Handle<StandardMaterial>),
    pub(crate) loin: (Handle<Mesh>, Handle<StandardMaterial>),
    pub(crate) dims: Vec3,
    /// Matériaux de toit repeints (tôle grise, tôle rouillée) ; vide : aucun.
    pub(crate) teintes: Vec<Handle<StandardMaterial>>,
    /// Boîtes englobantes des trois niveaux (sinon recalculées pour CHAQUE maison).
    pub(crate) boites: [bevy::render::primitives::Aabb; 3],
    /// Modèle du kit en vraies dimensions (sinon : modèle Tripo normalisé).
    pub(crate) kit: bool,
}

/// Teinte de toiture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Toit {
    /// Tôle galvanisée, grise et un peu bleutée.
    Gris,
    /// Vieille tôle rouillée, brun-rouge sombre.
    Rouille,
}

/// Part d'orange / rouge de tuile dans un pixel sRGB (0 = rien à repeindre) :
/// teinte entre −10° et 35°, assez saturée et pas trop sombre.
fn part_tuile(c: [f32; 3]) -> f32 {
    let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    if mx < 0.12 || mx - mn < 1e-3 || c[0] < mx {
        return 0.0;
    }
    let sat = (mx - mn) / mx;
    // Rouge dominant : teinte = 60° × (g − b) / (max − min).
    let h = 60.0 * (c[1] - c[2]) / (mx - mn);
    let dans = |x: f32, a: f32, b: f32| ((x - a) / b).clamp(0.0, 1.0);
    let w_h = if h < 0.0 { dans(h, -10.0, 6.0) } else { 1.0 - dans(h, 29.0, 6.0) };
    w_h * dans(sat, 0.28, 0.15)
}

/// Repeint un pixel de tuile en tôle (le détail de la texture est gardé par la luminance).
pub(crate) fn repeindre(c: [f32; 3], toit: Toit) -> [f32; 3] {
    let w = part_tuile(c);
    if w == 0.0 {
        return c;
    }
    let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let cible = match toit {
        Toit::Gris => {
            // Tôle patinée, gris moyen légèrement chaud (le ciel la bleuit déjà).
            let g = (0.16 + l * 0.7).min(0.7);
            [g * 1.02, g, g * 0.95]
        }
        Toit::Rouille => [l * 1.05 + 0.08, l * 0.62 + 0.03, l * 0.42 + 0.02],
    };
    [0, 1, 2].map(|k| c[k] + (cible[k] - c[k]) * w)
}

/// Copie repeinte d'une texture RGBA 8 bits (None : format non géré).
fn texture_repeinte(img: &Image, toit: Toit) -> Option<Image> {
    use bevy::render::render_resource::TextureFormat;
    if !matches!(img.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm) || img.data.is_empty() || img.data.len() % 4 != 0 {
        return None;
    }
    let mut out = img.clone();
    for px in out.data.chunks_exact_mut(4) {
        let c = repeindre([px[0], px[1], px[2]].map(|x| x as f32 / 255.0), toit);
        for k in 0..3 {
            px[k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    Some(out)
}

/// Matériaux repeints d'un type (gris puis rouille).
fn teintes(mat: &Handle<StandardMaterial>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Vec<Handle<StandardMaterial>> {
    let Some(m) = materials.get(mat).cloned() else { return Vec::new() };
    let Some(img) = m.base_color_texture.as_ref().and_then(|t| images.get(t)).cloned() else { return Vec::new() };
    [Toit::Gris, Toit::Rouille]
        .into_iter()
        .filter_map(|t| {
            let tex = images.add(texture_repeinte(&img, t)?);
            Some(materials.add(StandardMaterial { base_color_texture: Some(tex), ..m.clone() }))
        })
        .collect()
}

/// Teinte d'une maison : 35 % d'origine, 40 % tôle grise, 25 % tôle rouillée.
fn teinte_de(n: u32, ty: &TypeMaison) -> Option<&Handle<StandardMaterial>> {
    let r = crate::decor::hash(n as i32, 11, 9_101);
    let i = if r < 0.35 {
        return None;
    } else if r < 0.75 {
        0
    } else {
        1
    };
    ty.teintes.get(i)
}

/// Écart (log) entre un modèle et une emprise : vraies dimensions (kit) ou
/// seulement la forme largeur / longueur (modèles normalisés).
fn ecart(d: Vec3, m: &Maison, kit: bool) -> f32 {
    if kit {
        let l = |a: f32, b: f32| (a.max(0.1) / b.max(0.1)).ln().abs();
        l(d.x, m.long) + l(d.z, m.large) + 1.5 * l(d.y, m.hauteur)
    } else {
        ((d.z / d.x).max(0.05) / (m.large / m.long).max(0.05)).ln().abs()
    }
}

/// Indice du type qui approche le mieux l'emprise ; la graine départage les
/// meilleurs (variété dans une rue de maisons pareilles), sans en prendre un
/// nettement moins bon.
pub(crate) fn choisir(dims: &[Vec3], m: &Maison, kit: bool) -> usize {
    let mut ordre: Vec<(usize, f32)> = (0..dims.len()).map(|i| (i, ecart(dims[i], m, kit))).collect();
    ordre.sort_by(|a, b| a.1.total_cmp(&b.1));
    let tolerance = if kit { 0.18 } else { f32::MAX };
    let proches = ordre.iter().take_while(|(_, e)| *e <= ordre[0].1 + tolerance).count();
    let n = proches.clamp(1, if kit { 3 } else { 2 });
    ordre[m.graine as usize % n].0
}

/// Transform d'une instance.
/// - Kit (vraies dimensions) : étiré exactement sur l'emprise au sol, hauteur
///   bornée (portes et fenêtres gardent une taille plausible) ; une maison sur
///   deux tournée d'un demi-tour (façade d'un côté ou de l'autre).
/// - Modèle normalisé : UNE seule échelle dans les trois directions (la forme
///   du modèle Tripo n'est jamais déformée), qui conserve la surface.
pub(crate) fn transform(m: &Maison, dims: Vec3, kit: bool) -> Transform {
    let t = Transform::from_xyz(m.est, m.base, -m.nord);
    if kit {
        let (b0, b1) = if m.immeuble { (0.8, 1.25) } else { (0.85, 1.2) };
        let sy = (m.hauteur / dims.y.max(0.1)).clamp(b0, b1);
        let demi_tour = if m.graine & 1 == 1 { std::f32::consts::PI } else { 0.0 };
        return t
            .with_rotation(Quat::from_rotation_y(m.angle + demi_tour))
            .with_scale(Vec3::new(m.long / dims.x.max(0.1), sy, m.large / dims.z.max(0.1)));
    }
    let s = ((m.long * m.large) / (dims.x * dims.z).max(1e-3)).sqrt().min(m.long * 1.2 / dims.x);
    t.with_rotation(Quat::from_rotation_y(m.angle)).with_scale(Vec3::splat(s))
}

/// Trois entités (détaillée, moyenne, légère) avec leurs plages de visibilité.
pub(crate) fn poser_niveaux(
    commands: &mut Commands,
    ty: &TypeMaison,
    tr: Transform,
    paliers: [f32; 2],
    ombre_loin: bool,
    teinte: Option<&Handle<StandardMaterial>>,
) -> [Entity; 3] {
    let mat = |m: &Handle<StandardMaterial>| MeshMaterial3d(teinte.unwrap_or(m).clone());
    let m = 10.0;
    let r = |a: f32, b: f32| VisibilityRange {
        start_margin: if a > 0.0 { a - m..a + m } else { 0.0..0.0 },
        end_margin: b - m..b + m,
        use_aabb: false,
    };
    let b = &ty.boites;
    let e0 = commands.spawn((crate::monde::Regional, Mesh3d(ty.pres.0.clone()), mat(&ty.pres.1), tr, r(0.0, paliers[0]), b[0], MaisonModele, Name::new("Maison proche"))).id();
    let e1 = commands.spawn((crate::monde::Regional, Mesh3d(ty.moyen.0.clone()), mat(&ty.moyen.1), tr, r(paliers[0], paliers[1]), b[1], MaisonModele, Name::new("Maison moyenne"))).id();
    let mut e2 = commands.spawn((crate::monde::Regional, Mesh3d(ty.loin.0.clone()), mat(&ty.loin.1), tr, r(paliers[1], 1.0e6), b[2], MaisonModele, Name::new("Maison lointaine")));
    if !ombre_loin {
        e2.insert(bevy::pbr::NotShadowCaster);
    }
    [e0, e1, e2.id()]
}

/// Emprise au sol d'un modèle posé : centre (est, nord), axes unitaires
/// (u = grand côté, w = travers) et demi-tailles réelles du modèle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Empreinte {
    pub(crate) c: Vec2,
    pub(crate) u: Vec2,
    pub(crate) w: Vec2,
    pub(crate) l: f32,
    pub(crate) w_: f32,
}

impl MaisonsVille {
    /// Relevé seul (sans modèles 3D), lu depuis `maisons.bin`.
    pub(crate) fn depuis_fichier() -> Self {
        let maisons = std::fs::read(crate::region::r().fichier("maisons.bin")).map(|b| lire_maisons(&b)).unwrap_or_default();
        let mut grille: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, m) in maisons.iter().enumerate() {
            grille.entry(cle(m.est, m.nord)).or_default().push(i as u32);
        }
        Self { maisons: std::sync::Arc::new(maisons), grille: std::sync::Arc::new(grille), ..default() }
    }

    pub(crate) fn est_vide(&self) -> bool {
        self.maisons.is_empty()
    }

    /// Modèles chargés.
    pub(crate) fn pret(&self) -> bool {
        self.types.is_some()
    }

    pub(crate) fn maison(&self, n: u32) -> &Maison {
        &self.maisons[n as usize]
    }

    /// Maisons d'une cellule de `MAILLE` m.
    pub(crate) fn dans_cellule(&self, c: (i32, i32)) -> &[u32] {
        self.grille.get(&c).map(|l| l.as_slice()).unwrap_or(&[])
    }

    /// Maisons dont le centre est à moins de `r` m de `p` (est, nord).
    pub(crate) fn autour(&self, p: Vec2, r: f32) -> impl Iterator<Item = u32> + '_ {
        let (k0, k1) = (cle(p.x - r, p.y - r), cle(p.x + r, p.y + r));
        (k0.0..=k1.0)
            .flat_map(move |i| (k0.1..=k1.1).map(move |j| (i, j)))
            .flat_map(move |c| self.dans_cellule(c).iter().copied())
            .filter(move |&n| {
                let m = &self.maisons[n as usize];
                Vec2::new(m.est, m.nord).distance(p) <= r
            })
    }

    /// Emprise réelle du modèle posé pour la maison `n` (même choix que `maj_maisons`).
    pub(crate) fn empreinte(&self, n: u32) -> Option<Empreinte> {
        let m = self.maisons.get(n as usize)?;
        let liste = &self.types.as_ref()?[m.immeuble as usize];
        let dims: Vec<Vec3> = liste.iter().map(|t| t.dims).collect();
        let kit = liste.first().is_some_and(|t| t.kit);
        let d = liste[choisir(&dims, m, kit)].dims;
        let s = transform(m, d, kit).scale;
        let (sa, ca) = m.angle.sin_cos();
        Some(Empreinte { c: Vec2::new(m.est, m.nord), u: Vec2::new(ca, sa), w: Vec2::new(-sa, ca), l: d.x * s.x / 2.0, w_: d.z * s.z / 2.0 })
    }
}

#[derive(Resource, Default, Clone)]
pub(crate) struct MaisonsVille {
    // Partagés (copie gratuite pour les fils de calcul).
    maisons: std::sync::Arc<Vec<Maison>>,
    grille: std::sync::Arc<HashMap<(i32, i32), Vec<u32>>>,
    gltf: Option<Handle<Gltf>>,
    /// Kit de maisons originales (`FICHIER_KIT`), prioritaire pour maisons et immeubles.
    kit: Option<Handle<Gltf>>,
    /// Types « maison » et « immeuble ».
    types: Option<[Vec<TypeMaison>; 2]>,
    /// Arbres modélisés (« arbre_k » : manguier, palmier…), hauteur 1.
    pub(crate) arbres: Vec<TypeMaison>,
    actives: HashMap<u32, [Entity; 3]>,
    /// Cellules modélisées (leurs boîtes sont masquées).
    cellules: HashSet<(i32, i32)>,
    centre: Option<Vec2>,
    a_creer: Vec<u32>,
}

#[derive(Component)]
pub(crate) struct MaisonModele;

/// Relevés de maisons préparés pendant l'approche d'une ville.
static RELEVES_PRETS: std::sync::Mutex<Vec<(String, MaisonsVille)>> = std::sync::Mutex::new(Vec::new());

/// Lit les maisons de `region` (fil à part).
pub(crate) fn precharger_maisons(region: &'static crate::region::Region) {
    let m = crate::region::avec_region(region, MaisonsVille::depuis_fichier);
    RELEVES_PRETS.lock().unwrap_or_else(|e| e.into_inner()).push((region.id.clone(), m));
}

fn releve_de_la_region() -> MaisonsVille {
    let id = &crate::region::r().id;
    let pret = {
        let mut l = RELEVES_PRETS.lock().unwrap_or_else(|e| e.into_inner());
        let x = l.iter().position(|(i, _)| i == id).map(|k| l.swap_remove(k).1);
        l.clear();
        x
    };
    pret.unwrap_or_else(MaisonsVille::depuis_fichier)
}

pub(crate) fn charger_maisons(mut commands: Commands, assets: Res<AssetServer>) {
    let racine = crate::fleet::asset_root();
    let releve = releve_de_la_region();
    let gltf = racine.join(FICHIER_MODELES).is_file().then(|| assets.load(FICHIER_MODELES));
    let kit = racine.join(FICHIER_KIT).is_file().then(|| assets.load(FICHIER_KIT));
    if (gltf.is_none() && kit.is_none()) || releve.est_vide() {
        info!("maisons modélisées : absentes ({} relevées, kit {}, modèles IA {})", releve.maisons.len(), kit.is_some(), gltf.is_some());
    }
    commands.insert_resource(MaisonsVille { gltf, kit, ..releve });
}

/// Récupère les types de maisons une fois les GLB chargés : maisons et
/// immeubles du kit s'il existe (sinon des modèles IA), arbres des modèles IA.
fn types_charges(
    v: &MaisonsVille,
    gltfs: &Assets<Gltf>,
    gltf_meshes: &Assets<GltfMesh>,
    meshes: &Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Option<([Vec<TypeMaison>; 2], Vec<TypeMaison>)> {
    let ia = match &v.gltf {
        Some(h) => Some(types_du_glb(gltfs.get(h)?, false, gltf_meshes, meshes, materials, images)?),
        None => None,
    };
    let kit = match &v.kit {
        Some(h) => Some(types_du_glb(gltfs.get(h)?, true, gltf_meshes, meshes, materials, images)?),
        None => None,
    };
    let mut t = match (kit, ia) {
        (Some([km, ki, _]), Some([_, _, ia])) => [km, ki, ia],
        (Some(k), None) => k,
        (None, Some(t)) => t,
        (None, None) => return None,
    };
    if t[0].is_empty() {
        return None;
    }
    if t[1].is_empty() {
        t[1] = t[0].clone();
    }
    info!(
        "maisons modélisées : {} types de maison ({} avec toits en tôle, kit {}), {} d'immeuble, {} d'arbre",
        t[0].len(),
        t[0].iter().filter(|t| !t.teintes.is_empty()).count(),
        t[0].first().is_some_and(|t| t.kit),
        t[1].len(),
        t[2].len()
    );
    let [m, i, a] = t;
    Some(([m, i], a))
}

/// Types « maison_k », « immeuble_k », « arbre_k » d'un GLB chargé.
fn types_du_glb(
    g: &Gltf,
    kit: bool,
    gltf_meshes: &Assets<GltfMesh>,
    meshes: &Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) -> Option<[Vec<TypeMaison>; 3]> {
    let piece = |nom: &str| -> Option<(Handle<Mesh>, Handle<StandardMaterial>)> {
        let m = gltf_meshes.get(g.named_meshes.get(nom)?)?;
        let p = m.primitives.first()?;
        Some((p.mesh.clone(), p.material.clone()?))
    };
    let mut t: [Vec<TypeMaison>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut noms: Vec<_> = g.named_meshes.keys().filter(|n| !n.ends_with("_loin") && !n.ends_with("_moyen")).cloned().collect();
    noms.sort();
    for nom in noms {
        let k = if nom.starts_with("maison_") {
            0
        } else if nom.starts_with("immeuble_") {
            1
        } else if nom.starts_with("arbre_") {
            2
        } else {
            continue;
        };
        let Some(pres) = piece(&nom) else { continue };
        let loin = piece(&format!("{nom}_loin")).unwrap_or_else(|| pres.clone());
        let moyen = piece(&format!("{nom}_moyen")).unwrap_or_else(|| loin.clone());
        let Some(aabb) = meshes.get(&pres.0).and_then(|m| m.compute_aabb()) else { return None };
        let dims = Vec3::from(aabb.half_extents) * 2.0;
        // Maisons IA : variantes de toit en tôle (les trois niveaux partagent le
        // matériau). Le kit a déjà ses tôles dans l'atlas.
        let teintes = if k == 0 && !kit { teintes(&pres.1, materials, images) } else { Vec::new() };
        let boite = |h: &Handle<Mesh>| meshes.get(h).and_then(|m| m.compute_aabb()).unwrap_or_default();
        let boites = [boite(&pres.0), boite(&moyen.0), boite(&loin.0)];
        t[k].push(TypeMaison { pres, moyen, loin, dims, teintes, boites, kit });
    }
    if kit {
        // Le kit partage un seul atlas : on lui donne ses mipmaps une fois
        // (sinon tôles et fenêtres scintillent et moirent au loin).
        let mut faits = HashSet::new();
        for ty in t.iter().flatten() {
            for (_, mat) in [&ty.pres, &ty.moyen, &ty.loin] {
                let Some(tex) = materials.get(mat).and_then(|m| m.base_color_texture.clone()) else { continue };
                if !faits.insert(tex.id()) {
                    continue;
                }
                // Image pas encore chargée : on réessaie à l'image suivante.
                let img = images.get(&tex)?;
                if let Some(avec) = atlas_avec_mipmaps(img) {
                    info!("atlas des maisons : {} niveaux de mipmaps", avec.texture_descriptor.mip_level_count);
                    images.insert(&tex, avec);
                }
            }
        }
    }
    Some(t)
}

/// Niveaux de mipmaps gardés pour l'atlas du kit : 2048 → 32 px (une case de
/// 256 px garde 4 px au plus petit niveau, les cases voisines ne se mélangent pas).
const MIPS_ATLAS: u32 = 7;

/// Copie de l'atlas avec sa chaîne de mipmaps (moyenne 2 × 2) et un filtrage
/// trilinéaire anisotrope ; `None` si l'image n'est pas en RGBA8.
fn atlas_avec_mipmaps(img: &Image) -> Option<Image> {
    use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
    use bevy::render::render_resource::TextureFormat;
    let img = if img.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb { img.clone() } else { img.convert(TextureFormat::Rgba8UnormSrgb)? };
    if img.texture_descriptor.mip_level_count > 1 {
        return None; // déjà fait
    }
    let (w, h) = (img.width(), img.height());
    let (data, niveaux) = crate::decor::mip_chain(&img.data, w, h);
    let niveaux = niveaux.min(MIPS_ATLAS);
    let mut taille = 0usize;
    let (mut lw, mut lh) = (w as usize, h as usize);
    for _ in 0..niveaux {
        taille += lw * lh * 4;
        (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
    }
    let mut out = img;
    out.data = data[..taille].to_vec();
    out.texture_descriptor.mip_level_count = niveaux;
    out.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    Some(out)
}

/// Cellule d'un objet « maisons_i_j » des chunks.
pub(crate) fn cellule_de_nom(nom: &str) -> Option<(i32, i32)> {
    let (i, j) = nom.strip_prefix("maisons_")?.split_once('_')?;
    Some((i.parse().ok()?, j.parse().ok()?))
}

/// Masque les maisons-boîtes des cellules modélisées (et réaffiche les autres).
pub(crate) fn masquer_boites(v: Res<MaisonsVille>, mut q: Query<(&Name, &mut Visibility)>) {
    for (nom, mut vis) in &mut q {
        let Some(c) = cellule_de_nom(nom.as_str()) else { continue };
        vis.set_if_neq(if v.cellules.contains(&c) { Visibility::Hidden } else { Visibility::Inherited });
    }
}

pub(crate) fn maj_maisons(
    mut commands: Commands,
    mut v: ResMut<MaisonsVille>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    meshes: Res<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mut memo: Local<Option<([Vec<TypeMaison>; 2], Vec<TypeMaison>)>>,
) {
    if v.maisons.is_empty() || (v.gltf.is_none() && v.kit.is_none()) {
        return;
    }
    if v.types.is_none() {
        // Mêmes modèles pour toutes les villes : calculés une seule fois (recolorer
        // les toits coûte ~400 ms, qu'on ne veut pas payer à chaque bascule).
        if memo.is_none() {
            let Some(t) = types_charges(&v, &gltfs, &gltf_meshes, &meshes, &mut materials, &mut images) else { return };
            *memo = Some(t);
        }
        if let Some((types, arbres)) = memo.as_ref() {
            v.types = Some(types.clone());
            v.arbres = arbres.clone();
        }
    }
    let Ok(cam) = cam.get_single() else { return };
    let c = cam.translation();
    let ici = Vec2::new(c.x, -c.z);
    let haut = c.y - terrain_mesh_height(ici.y, ici.x);

    // Trop haut : on rend tout (les boîtes des chunks suffisent).
    if haut > PLAFOND {
        if !v.actives.is_empty() {
            for (_, es) in v.actives.drain() {
                for e in es {
                    commands.entity(e).despawn();
                }
            }
            v.a_creer.clear();
            v.cellules.clear();
            v.centre = None;
        }
        return;
    }

    if v.centre.is_none_or(|p| p.distance(ici) > PAS_MAJ) {
        v.centre = Some(ici);
        let (k0, k1) = (cle(ici.x - RAYON, ici.y - RAYON), cle(ici.x + RAYON, ici.y + RAYON));
        let mut voulues = HashSet::new();
        let mut cellules = HashSet::new();
        for i in k0.0..=k1.0 {
            for j in k0.1..=k1.1 {
                let centre = Vec2::new((i as f32 + 0.5) * MAILLE, (j as f32 + 0.5) * MAILLE);
                if centre.distance(ici) > RAYON {
                    continue;
                }
                cellules.insert((i, j));
                voulues.extend(v.grille.get(&(i, j)).map(|l| l.as_slice()).unwrap_or(&[]).iter().copied());
            }
        }
        v.cellules = cellules;
        let parties: Vec<u32> = v.actives.keys().filter(|n| !voulues.contains(n)).copied().collect();
        for n in parties {
            if let Some(es) = v.actives.remove(&n) {
                for e in es {
                    commands.entity(e).despawn();
                }
            }
        }
        let mut a_creer: Vec<u32> = voulues.into_iter().filter(|n| !v.actives.contains_key(n)).collect();
        // Les plus proches d'abord.
        a_creer.sort_by(|a, b| {
            let d = |n: &u32| {
                let m = &v.maisons[*n as usize];
                Vec2::new(m.est, m.nord).distance_squared(ici)
            };
            d(b).total_cmp(&d(a))
        });
        v.a_creer = a_creer;
    }

    let types = v.types.clone().unwrap();
    for _ in 0..PAR_IMAGE {
        let Some(n) = v.a_creer.pop() else { break };
        let m = v.maisons[n as usize];
        let liste = &types[m.immeuble as usize];
        let dims: Vec<Vec3> = liste.iter().map(|t| t.dims).collect();
        let kit = liste.first().is_some_and(|t| t.kit);
        let ty = &liste[choisir(&dims, &m, kit)];
        let tr = transform(&m, ty.dims, kit);
        // Immeubles : hauts et vus de loin, la version légère les froisse ; on
        // garde la moyenne jusqu'au bout du rayon.
        let paliers = if m.immeuble { [PALIERS_MAISONS[0], 1.0e5] } else { PALIERS_MAISONS };
        let es = poser_niveaux(&mut commands, ty, tr, paliers, true, teinte_de(n, ty));
        v.actives.insert(n, es);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuiles_repeintes_murs_intacts() {
        let orange = [0.85, 0.40, 0.15];
        let g = repeindre(orange, Toit::Gris);
        assert!((g[0] - g[2]).abs() < 0.08 && (g[0] - g[1]).abs() < 0.05, "{g:?}");
        let r = repeindre(orange, Toit::Rouille);
        assert!(r[0] > r[1] && r[1] > r[2] && r[0] < 0.75, "{r:?}");
        // Mur crème, mur jaune ocre, vert, blanc : inchangés.
        for c in [[0.88, 0.82, 0.68], [0.85, 0.72, 0.30], [0.2, 0.5, 0.35], [0.95, 0.95, 0.95]] {
            assert_eq!(repeindre(c, Toit::Gris), c, "{c:?}");
        }
    }

    #[test]
    fn lecture_d_un_enregistrement() {
        let mut b = b"MAIS".to_vec();
        b.extend_from_slice(&1u32.to_le_bytes());
        for x in [100.0f32, -200.0, 12.0, 8.0, 0.5, 300.0, 7.5] {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b.extend_from_slice(&[1, 42, 0, 0]);
        let m = lire_maisons(&b);
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].est, m[0].nord, m[0].long, m[0].immeuble, m[0].graine), (100.0, -200.0, 12.0, true, 42));
    }

    #[test]
    fn noms_de_cellules() {
        assert_eq!(cellule_de_nom("maisons_12_-7"), Some((12, -7)));
        assert_eq!(cellule_de_nom("batiments"), None);
        assert_eq!(cellule_de_nom("maisons_x_1"), None);
    }

    #[test]
    fn instance_alignee_sur_l_emprise() {
        // Grand côté vers le nord-est (45°) : l'axe X du modèle doit pointer
        // vers (est, nord) = (1, 1)/√2, soit (x, z) = (0,707 ; −0,707) dans Bevy.
        let m = Maison { est: 0.0, nord: 0.0, long: 10.0, large: 6.0, angle: std::f32::consts::FRAC_PI_4, base: 0.0, hauteur: 5.0, immeuble: false, graine: 0 };
        let t = transform(&m, Vec3::new(1.0, 0.5, 0.6), false);
        let x = t.rotation * Vec3::X;
        assert!((x - Vec3::new(0.7071, 0.0, -0.7071)).length() < 1e-3, "{x:?}");
        // Pas de déformation : même échelle dans les trois directions.
        assert!((t.scale.x - t.scale.z).abs() < 1e-4 && (t.scale.x - t.scale.y).abs() < 1e-4);
        assert!((t.scale.x - 10.0).abs() < 0.01, "{:?}", t.scale);
    }

    #[test]
    fn modele_choisi_selon_la_forme() {
        let dims = [Vec3::new(1.0, 0.5, 0.9), Vec3::new(1.0, 0.4, 0.35), Vec3::new(1.0, 0.6, 0.6)];
        let mut m = Maison { est: 0.0, nord: 0.0, long: 20.0, large: 7.0, angle: 0.0, base: 0.0, hauteur: 4.0, immeuble: false, graine: 0 };
        assert_eq!(choisir(&dims, &m, false), 1); // emprise allongée → modèle allongé
        m.large = 18.0;
        assert_eq!(choisir(&dims, &m, false), 0); // emprise carrée → modèle carré
    }

    #[test]
    fn kit_choisi_selon_taille_et_hauteur() {
        // Vraies dimensions (x = long, y = haut, z = large).
        let dims = [Vec3::new(8.0, 4.0, 6.0), Vec3::new(8.0, 7.5, 6.0), Vec3::new(20.0, 4.5, 10.0)];
        let mut m = Maison { est: 0.0, nord: 0.0, long: 8.5, large: 6.2, angle: 0.0, base: 0.0, hauteur: 4.2, immeuble: false, graine: 0 };
        assert_eq!(choisir(&dims, &m, true), 0); // petite maison de plain-pied
        m.hauteur = 7.0;
        assert_eq!(choisir(&dims, &m, true), 1); // même emprise, à étage (2.5D)
        m.long = 19.0;
        m.large = 11.0;
        m.hauteur = 4.0;
        assert_eq!(choisir(&dims, &m, true), 2); // grande emprise : pas une petite maison géante
    }

    #[test]
    fn atlas_recoit_ses_mipmaps() {
        use bevy::render::render_asset::RenderAssetUsages;
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let img = Image::new(
            Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
            TextureDimension::D2,
            vec![200u8; 256 * 256 * 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let m = atlas_avec_mipmaps(&img).expect("RGBA8");
        // 256 → 4 px : 7 niveaux, pas plus.
        assert_eq!(m.texture_descriptor.mip_level_count, MIPS_ATLAS);
        let attendu: usize = (0..MIPS_ATLAS).map(|k| (256usize >> k).pow(2) * 4).sum();
        assert_eq!(m.data.len(), attendu);
        assert!(atlas_avec_mipmaps(&m).is_none(), "pas deux fois");
    }

    #[test]
    fn kit_etire_sur_l_emprise_hauteur_bornee() {
        let m = Maison { est: 0.0, nord: 0.0, long: 10.0, large: 7.0, angle: 0.0, base: 0.0, hauteur: 9.0, immeuble: false, graine: 0 };
        let t = transform(&m, Vec3::new(8.0, 4.0, 6.0), true);
        assert!((t.scale.x - 1.25).abs() < 1e-4 && (t.scale.z - 7.0 / 6.0).abs() < 1e-4, "{:?}", t.scale);
        assert!((t.scale.y - 1.2).abs() < 1e-4, "hauteur bornée : {:?}", t.scale);
    }

    #[test]
    fn releve_de_brazzaville_lisible() {
        let p = crate::fleet::asset_root().join("regions/brazzaville/maisons.bin");
        let Ok(b) = std::fs::read(p) else { return };
        let m = lire_maisons(&b);
        assert!(m.len() > 50_000, "{}", m.len());
        assert!(m.iter().all(|m| m.long >= m.large && m.hauteur > 2.0 && m.hauteur < 25.0));
    }
}
