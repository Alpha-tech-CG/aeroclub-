//! Région de Brazzaville : fleuve Congo, Pool Malebo, Brazzaville et Kinshasa.
//!
//! - L'eau vient d'OpenStreetMap (© contributeurs OpenStreetMap, ODbL 1.0) :
//!   `tools/gen_region.py` en tire une grille de distance signée au rivage
//!   (`assets/regions/brazzaville/eau.bin`, 800 × 600 mailles de 60 m),
//!   embarquée dans le binaire : la physique et l'affichage lisent la même.
//! - Les villes procédurales (densité autour de centres réels) servent de fond
//!   partout ; là où un chunk OSM est chargé (`carte.rs`), la tuile s'efface
//!   au profit des vrais bâtiments et routes. Monuments : `carte.rs`.
//!
//! Repère : mètres depuis l'aérodrome FCBB (nord, est), comme `fdm`.

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::aerodrome::{airfield_distance, in_approach_funnel};
use crate::world::{smoothstep, terrain_height};

// ---------------------------------------------------------------------------
// Région active (monde « Congo continu », docs/monde-congo.md).
// ---------------------------------------------------------------------------
// Chaque ville est une région : `assets/regions/<id>/region.json` (origine,
// altitude du terrain, niveau et grille de l'eau, centres urbains). Le repère
// du jeu (nord, est en mètres, comme `fdm`) part de l'origine de la région
// ACTIVE ; on change de région (et donc d'origine) sans recompiler. Chaque
// région n'est lue qu'une fois puis gardée en mémoire (`&'static`), ce qui rend
// la lecture gratuite dans les boucles chaudes (relief, physique).

use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Mutex;

/// Centre urbain : position réelle (lat, lon), rayon (m), densité au centre.
#[derive(serde::Deserialize, Clone, Debug)]
pub(crate) struct Centre {
    lat: f64,
    lon: f64,
    rayon: f32,
    densite: f32,
}

#[derive(serde::Deserialize, Clone, Debug)]
struct OrigineJson {
    latitude: f64,
    longitude: f64,
    altitude: f32,
}

#[derive(serde::Deserialize, Clone, Debug)]
struct EauJson {
    fichier: String,
    est0: f32,
    nord0: f32,
    cellule: f32,
    nx: usize,
    ny: usize,
}

#[derive(serde::Deserialize, Clone, Debug)]
struct RegionJson {
    id: String,
    nom: String,
    origine: OrigineJson,
    #[serde(default)]
    aeroport_principal: String,
    #[serde(default)]
    niveau_eau_m: f32,
    eau: Option<EauJson>,
    #[serde(default)]
    centres_urbains: Vec<Centre>,
    #[serde(default)]
    centres_affaires: Vec<(f64, f64)>,
    /// Piste principale mesurée (sinon déduite d'aerodrome.json).
    piste: Option<crate::aerodrome::PisteRegion>,
    /// Disposition de l'aérodrome (sinon déduite).
    disposition: Option<crate::aerodrome::Disposition>,
    /// Indicatif des organismes (« Brazzaville » → « Brazzaville Tour »).
    #[serde(default)]
    indicatif_atc: String,
    /// Nom usuel du terrain (« Maya-Maya »).
    #[serde(default)]
    nom_terrain: String,
    /// Couleur de l'eau (sRGB) : fleuve limoneux par défaut, océan plus bleu.
    #[serde(default = "eau_fleuve")]
    couleur_eau: [f32; 3],
}

fn eau_fleuve() -> [f32; 3] {
    [0.26, 0.27, 0.20]
}

/// Données d'une région chargée.
pub(crate) struct Region {
    pub(crate) id: String,
    pub(crate) nom: String,
    /// Indicatif OACI de l'aérodrome principal (« FCBB »).
    pub(crate) oaci: String,
    /// Indicatif des organismes de contrôle (« Brazzaville »).
    pub(crate) atc: String,
    /// Nom usuel du terrain (« Maya-Maya »).
    pub(crate) terrain: String,
    tour: String,
    sol: String,
    /// Couleur de l'eau (sRGB).
    pub(crate) couleur_eau: [f32; 3],
    pub(crate) lat0: f64,
    pub(crate) lon0: f64,
    /// Altitude de l'aérodrome principal (m) : plateau du relief procédural.
    pub(crate) elev: f32,
    /// Niveau de l'eau (fleuve, mer) en m.
    pub(crate) niveau_eau: f32,
    eau: Vec<u8>,
    e0: f32,
    n0: f32,
    cell: f32,
    nx: usize,
    ny: usize,
    centres: Vec<Centre>,
    centres_affaires: Vec<(f64, f64)>,
    /// Piste principale de l'aérodrome de la région.
    pub(crate) piste: crate::aerodrome::PisteRegion,
    /// Pistes, voies de circulation et aires (OSM, `tools/aerodrome_osm.py`).
    pub(crate) aerodrome: crate::aerodrome::Geometrie,
    /// Parking de l'aéroclub, points d'arrêt, tour, hangars, pompiers.
    pub(crate) disposition: crate::aerodrome::Disposition,
    /// Réseau routier (`routes.bin`, `tools/routes_region.py`), vide si absent.
    pub(crate) routes: Vec<u8>,
    /// Marchés (`marches.json`, `tools/marches_region.py`).
    pub(crate) marches: String,
    /// Relief réel (`mnt.bin`, `tools/mnt_region.py`, Copernicus DEM) ; sans
    /// lui, relief procédural autour de l'altitude du terrain.
    pub(crate) mnt: Option<Mnt>,
    /// Surface locale de l'eau (rivières en pente).
    pub(crate) surface: Option<SurfaceEau>,
}

/// Grille d'altitudes (m), rangées du Sud au Nord, en m depuis l'origine.
pub(crate) struct Mnt {
    e0: f32,
    n0: f32,
    pas: f32,
    nx: usize,
    ny: usize,
    h: Vec<f32>,
}

impl Mnt {
    /// Format « MNT1 » (voir tools/mnt_region.py).
    fn lire(b: &[u8]) -> Option<Self> {
        if b.len() < 24 || &b[..4] != b"MNT1" {
            return None;
        }
        let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let (nx, ny) = (u(4) as usize, u(8) as usize);
        if b.len() != 24 + nx * ny * 4 || nx < 2 || ny < 2 {
            return None;
        }
        let h = b[24..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        Some(Self { e0: f(12), n0: f(16), pas: f(20), nx, ny, h })
    }

    /// Altitude bilinéaire ; None hors de la grille.
    pub(crate) fn altitude(&self, north: f32, east: f32) -> Option<f32> {
        let x = (east - self.e0) / self.pas;
        let y = (north - self.n0) / self.pas;
        if x < 0.0 || y < 0.0 || x > (self.nx - 1) as f32 || y > (self.ny - 1) as f32 {
            return None;
        }
        let (i, j) = ((x as usize).min(self.nx - 2), (y as usize).min(self.ny - 2));
        let (fx, fy) = (x - i as f32, y - j as f32);
        let g = |i: usize, j: usize| self.h[j * self.nx + i];
        let a = g(i, j) + (g(i + 1, j) - g(i, j)) * fx;
        let b = g(i, j + 1) + (g(i + 1, j + 1) - g(i, j + 1)) * fx;
        Some(a + (b - a) * fy)
    }
}

/// Relief réel de la région active au point (nord, est), s'il existe.
pub(crate) fn mnt(north: f32, east: f32) -> Option<f32> {
    r().mnt.as_ref()?.altitude(north, east)
}

/// Relief de tout le Congo (`regions/congo/mnt_national.bin`,
/// `tools/mnt_national.py`) : grille géographique, sert entre les villes.
pub(crate) struct MntNational {
    lon0: f64,
    lat0: f64,
    pas: f64,
    nlon: usize,
    nlat: usize,
    h: Vec<i16>,
}

impl MntNational {
    fn lire(b: &[u8]) -> Option<Self> {
        if b.len() < 36 || &b[..4] != b"MNG1" {
            return None;
        }
        let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        let d = |i: usize| f64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        let (nlon, nlat) = (u(4), u(8));
        if b.len() != 36 + nlon * nlat * 2 || nlon < 2 || nlat < 2 {
            return None;
        }
        let h = b[36..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        Some(Self { lon0: d(12), lat0: d(20), pas: d(28), nlon, nlat, h })
    }

    /// Altitude bilinéaire (m) ; None hors de la grille.
    pub(crate) fn altitude(&self, lat: f64, lon: f64) -> Option<f32> {
        let x = (lon - self.lon0) / self.pas;
        let y = (lat - self.lat0) / self.pas;
        if x < 0.0 || y < 0.0 || x > (self.nlon - 1) as f64 || y > (self.nlat - 1) as f64 {
            return None;
        }
        let (i, j) = ((x as usize).min(self.nlon - 2), (y as usize).min(self.nlat - 2));
        let (fx, fy) = ((x - i as f64) as f32, (y - j as f64) as f32);
        let g = |i: usize, j: usize| self.h[j * self.nlon + i] as f32;
        let a = g(i, j) + (g(i + 1, j) - g(i, j)) * fx;
        let b = g(i, j + 1) + (g(i + 1, j + 1) - g(i, j + 1)) * fx;
        Some(a + (b - a) * fy)
    }
}

/// Surface de l'eau par blocs (~1 km) : une rivière descend, un seul niveau par
/// région noyait les terres plus basses et coupait les vallées. Lue sur le relief
/// réel aux cellules d'eau ; les blocs sans eau prennent la valeur de l'eau la
/// plus proche (elle ne sert qu'à l'interpolation : l'eau n'est dessinée que
/// sur les cellules d'eau).
pub(crate) struct SurfaceEau {
    e0: f32,
    n0: f32,
    pas: f32,
    nx: usize,
    ny: usize,
    h: Vec<f32>,
}

/// Cellules de la grille d'eau par bloc de surface.
const BLOC_EAU: usize = 16;

impl SurfaceEau {
    fn calculer(eau: &[u8], e0: f32, n0: f32, cell: f32, nx: usize, ny: usize, mnt: Option<&Mnt>) -> Option<Self> {
        let mnt = mnt?;
        if nx == 0 || ny == 0 {
            return None;
        }
        let (bx, by) = (nx / BLOC_EAU + 1, ny / BLOC_EAU + 1);
        let mut par_bloc: Vec<Vec<f32>> = vec![Vec::new(); bx * by];
        for j in 0..ny {
            for i in 0..nx {
                if (eau[j * nx + i] as f32) * 8.0 - 500.0 < 0.0 {
                    let (e, n) = (e0 + (i as f32 + 0.5) * cell, n0 + (j as f32 + 0.5) * cell);
                    if let Some(h) = mnt.altitude(n, e) {
                        par_bloc[(j / BLOC_EAU) * bx + i / BLOC_EAU].push(h.max(0.0));
                    }
                }
            }
        }
        let mut h = vec![f32::NAN; bx * by];
        let mut file = std::collections::VecDeque::new();
        for (k, v) in par_bloc.iter_mut().enumerate() {
            if !v.is_empty() {
                // Bas de la distribution : les rives et la canopée tirent vers le haut.
                let rang = v.len() * 3 / 10;
                let (_, x, _) = v.select_nth_unstable_by(rang, |a, b| a.total_cmp(b));
                h[k] = *x;
                file.push_back(k);
            }
        }
        if file.is_empty() {
            return None;
        }
        while let Some(k) = file.pop_front() {
            let (i, j) = (k % bx, k / bx);
            for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (i as i32 + di, j as i32 + dj);
                if a >= 0 && b >= 0 && (a as usize) < bx && (b as usize) < by {
                    let q = b as usize * bx + a as usize;
                    if h[q].is_nan() {
                        h[q] = h[k];
                        file.push_back(q);
                    }
                }
            }
        }
        Some(Self { e0, n0, pas: cell * BLOC_EAU as f32, nx: bx, ny: by, h })
    }

    /// Altitude de la surface de l'eau (bilinéaire entre les centres des blocs).
    fn altitude(&self, north: f32, east: f32) -> f32 {
        let x = ((east - self.e0) / self.pas - 0.5).clamp(0.0, (self.nx - 1) as f32);
        let y = ((north - self.n0) / self.pas - 0.5).clamp(0.0, (self.ny - 1) as f32);
        let (i, j) = ((x as usize).min(self.nx.saturating_sub(2)), (y as usize).min(self.ny.saturating_sub(2)));
        let (fx, fy) = (x - i as f32, y - j as f32);
        let g = |a: usize, b: usize| self.h[b.min(self.ny - 1) * self.nx + a.min(self.nx - 1)];
        let a = g(i, j) + (g(i + 1, j) - g(i, j)) * fx;
        let b = g(i, j + 1) + (g(i + 1, j + 1) - g(i, j + 1)) * fx;
        a + (b - a) * fy
    }
}

/// Maillage de l'eau de la région active : uniquement sur les vraies surfaces
/// d'eau (mailles de 120 m regroupées par rangée), à leur altitude locale.
pub(crate) fn maillage_eau() -> Option<Mesh> {
    let r = r();
    if r.nx < 2 {
        return None;
    }
    let pas_cellules = 2;
    let c = r.cell * pas_cellules as f32;
    let (mx, my) = (r.nx / pas_cellules, r.ny / pas_cellules);
    let eau_ici = |i: usize, j: usize| -> bool {
        (0..pas_cellules).any(|dj| (0..pas_cellules).any(|di| (r.eau[(j * pas_cellules + dj) * r.nx + i * pas_cellules + di] as f32) * 8.0 - 500.0 < 40.0))
    };
    let (mut pos, mut nor, mut uv, mut idx): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..my {
        let n0 = r.n0 + j as f32 * c;
        let mut i = 0;
        while i < mx {
            if !eau_ici(i, j) {
                i += 1;
                continue;
            }
            let debut = i;
            let e_debut = r.e0 + debut as f32 * c;
            let h_debut = niveau_eau_en(n0, e_debut);
            i += 1;
            // Une rangée plate (mer, lac) tient en un seul long quadrilatère.
            while i < mx && eau_ici(i, j) && (i - debut < 8 || (niveau_eau_en(n0, r.e0 + i as f32 * c) - h_debut).abs() < 0.05) {
                i += 1;
            }
            let (e0, e1, n1) = (e_debut, r.e0 + i as f32 * c, n0 + c);
            let k = pos.len() as u32;
            for (e, n) in [(e0, n0), (e1, n0), (e1, n1), (e0, n1)] {
                pos.push([e, niveau_eau_en(n, e), -n]);
                nor.push([0.0, 1.0, 0.0]);
                uv.push([e / 100.0, n / 100.0]);
            }
            idx.extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
        }
    }
    if idx.is_empty() {
        return None;
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

/// Relief national, lu une fois (None si le fichier n'est pas installé).
pub(crate) fn mnt_national() -> Option<&'static MntNational> {
    static M: std::sync::OnceLock<Option<MntNational>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let p = crate::fleet::asset_root().join("regions").join("congo").join("mnt_national.bin");
        let m = std::fs::read(&p).ok().and_then(|b| MntNational::lire(&b));
        if m.is_none() {
            info!("relief national absent ({}) : plateau hors des villes", p.display());
        }
        m
    })
    .as_ref()
}

/// Altitude du relief national au point (nord, est) de la région active.
pub(crate) fn relief_national(north: f32, east: f32) -> Option<f32> {
    let (lat, lon) = local_to_geo(north, east);
    mnt_national()?.altitude(lat, lon)
}

/// Le point est-il dans la grille d'eau détaillée de la région active ?
pub(crate) fn dans_region(north: f32, east: f32) -> bool {
    let (e, n) = (region_e(), region_n());
    east >= e[0] && east <= e[1] && north >= n[0] && north <= n[1]
}

/// Altitude de la surface de l'eau au point : locale dans la grille de la région
/// (une rivière descend), la mer (0 m) au-delà.
pub(crate) fn niveau_eau_en(north: f32, east: f32) -> f32 {
    if !dans_region(north, east) {
        return 0.0;
    }
    match &r().surface {
        Some(s) => s.altitude(north, east),
        None => niveau_eau(),
    }
}

/// Le point est-il sur une surface d'eau (grille de la région, ou mer au-delà) ?
pub(crate) fn sur_eau(north: f32, east: f32) -> bool {
    !dans_region(north, east) || shore_distance(north, east) < 0.0
}

impl Region {
    /// Étendue de la grille détaillée (est0, nord0, est1, nord1) en m.
    pub(crate) fn etendue(&self) -> (f32, f32, f32, f32) {
        (self.e0, self.n0, self.e0 + self.cell * self.nx as f32, self.n0 + self.cell * self.ny as f32)
    }

    /// « Brazzaville Tour ».
    pub(crate) fn nom_tour(&'static self) -> &'static str {
        &self.tour
    }
    /// « Brazzaville Sol ».
    pub(crate) fn nom_sol(&'static self) -> &'static str {
        &self.sol
    }
    /// En-tête de l'ATIS : « Brazzaville Maya-Maya ».
    pub(crate) fn atis_entete(&self) -> String {
        if self.terrain.is_empty() { self.atc.clone() } else { format!("{} {}", self.atc, self.terrain) }
    }

    /// Fichier de la région sur le disque (`assets/regions/<id>/<nom>`).
    pub(crate) fn fichier(&self, nom: &str) -> std::path::PathBuf {
        crate::fleet::asset_root().join("regions").join(&self.id).join(nom)
    }
}

const EMB_BZV_REGION: &str = include_str!("../../../assets/regions/brazzaville/region.json");
static EMB_BZV_EAU: &[u8] = include_bytes!("../../../assets/regions/brazzaville/eau.bin");
const EMB_BZV_AERODROME: &str = include_str!("../../../assets/regions/brazzaville/aerodrome.json");
static EMB_BZV_ROUTES: &[u8] = include_bytes!("../../../assets/regions/brazzaville/routes.bin");
const EMB_BZV_MARCHES: &str = include_str!("../../../assets/regions/brazzaville/marches.json");

/// Région de départ par défaut.
pub(crate) const REGION_DEFAUT: &str = "brazzaville";

static ACTIVE: AtomicPtr<Region> = AtomicPtr::new(std::ptr::null_mut());
static CHARGEES: Mutex<Vec<&'static Region>> = Mutex::new(Vec::new());

fn construire(j: RegionJson, eau_octets: Option<Vec<u8>>, aerodrome: crate::aerodrome::Geometrie, routes: Vec<u8>, marches: String, mnt: Option<Mnt>) -> Region {
    let (eau, e0, n0, cell, nx, ny) = match (j.eau, eau_octets) {
        (Some(e), Some(b)) if b.len() == e.nx * e.ny => (b, e.est0, e.nord0, e.cellule, e.nx, e.ny),
        (Some(e), Some(b)) => {
            warn!("région {} : {} ne fait pas {} × {} octets ({}) — eau ignorée", j.id, e.fichier, e.nx, e.ny, b.len());
            (Vec::new(), 0.0, 0.0, 1.0, 0, 0)
        }
        _ => (Vec::new(), 0.0, 0.0, 1.0, 0, 0),
    };
    let piste = j
        .piste
        .clone()
        .or_else(|| {
            // La plus longue des pistes valides (OSM contient parfois des pistes
            // fermées en surface, ou de longueur nulle).
            aerodrome
                .pistes
                .iter()
                .filter_map(|p| {
                    let mut x = crate::aerodrome::PisteRegion::depuis_axe(&p.axe, p.largeur)?;
                    x.numeros = crate::aerodrome::lire_numeros(&p.reference);
                    Some(x)
                })
                .max_by(|a, b| a.longueur.total_cmp(&b.longueur))
        })
        .unwrap_or_else(|| {
            warn!("région {} : aucune piste connue, piste N-S de 2 000 m à l'origine", j.id);
            crate::aerodrome::PisteRegion { cap_deg: 0.0, longueur: 2000.0, largeur: 30.0, centre_n: 0.0, centre_e: 0.0, numeros: None }
        });
    let atc = if j.indicatif_atc.is_empty() { j.nom.clone() } else { j.indicatif_atc.clone() };
    let disposition = j.disposition.clone().unwrap_or_else(|| crate::aerodrome::Disposition::deduite(&piste, &aerodrome));
    let surface = SurfaceEau::calculer(&eau, e0, n0, cell, nx, ny, mnt.as_ref());
    Region {
        surface,
        mnt,
        disposition,
        piste,
        aerodrome,
        routes,
        marches,
        id: j.id,
        nom: j.nom,
        oaci: j.aeroport_principal,
        couleur_eau: j.couleur_eau,
        tour: format!("{atc} Tour"),
        sol: format!("{atc} Sol"),
        atc,
        terrain: j.nom_terrain,
        lat0: j.origine.latitude,
        lon0: j.origine.longitude,
        elev: j.origine.altitude,
        niveau_eau: j.niveau_eau_m,
        eau,
        e0,
        n0,
        cell,
        nx,
        ny,
        centres: j.centres_urbains,
        centres_affaires: j.centres_affaires,
    }
}

/// Lit une région sur le disque (`assets/regions/<id>/`), Brazzaville en
/// secours depuis le binaire.
fn lire_region(id: &str) -> Option<Region> {
    let dir = crate::fleet::asset_root().join("regions").join(id);
    let texte = std::fs::read_to_string(dir.join("region.json")).ok();
    let texte = match (texte, id) {
        (Some(t), _) => t,
        (None, REGION_DEFAUT) => EMB_BZV_REGION.to_string(),
        (None, _) => return None,
    };
    let j: RegionJson = match serde_json::from_str(&texte) {
        Ok(j) => j,
        Err(e) => {
            warn!("regions/{id}/region.json illisible : {e}");
            return None;
        }
    };
    let eau = j
        .eau
        .as_ref()
        .and_then(|e| std::fs::read(dir.join(&e.fichier)).ok())
        .or_else(|| (id == REGION_DEFAUT).then(|| EMB_BZV_EAU.to_vec()));
    let aero_txt = std::fs::read_to_string(dir.join("aerodrome.json")).ok().or_else(|| (id == REGION_DEFAUT).then(|| EMB_BZV_AERODROME.to_string()));
    let aerodrome = match aero_txt.map(|t| serde_json::from_str(&t)) {
        Some(Ok(g)) => g,
        Some(Err(e)) => {
            warn!("regions/{id}/aerodrome.json illisible : {e}");
            Default::default()
        }
        None => Default::default(),
    };
    let bzv = id == REGION_DEFAUT;
    let routes = std::fs::read(dir.join("routes.bin")).ok().or_else(|| bzv.then(|| EMB_BZV_ROUTES.to_vec())).unwrap_or_default();
    let marches = std::fs::read_to_string(dir.join("marches.json"))
        .ok()
        .or_else(|| bzv.then(|| EMB_BZV_MARCHES.to_string()))
        .unwrap_or_else(|| r#"{"marches": []}"#.to_string());
    let mnt = std::fs::read(dir.join("mnt.bin")).ok().and_then(|b| {
        let m = Mnt::lire(&b);
        if m.is_none() {
            warn!("regions/{id}/mnt.bin illisible : relief procédural");
        }
        m
    });
    Some(construire(j, eau, aerodrome, routes, marches, mnt))
}

/// Région chargée (lue une fois, gardée en mémoire).
pub(crate) fn region(id: &str) -> Option<&'static Region> {
    let mut c = CHARGEES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = c.iter().find(|r| r.id == id) {
        return Some(*r);
    }
    let r: &'static Region = Box::leak(Box::new(lire_region(id)?));
    c.push(r);
    Some(r)
}

thread_local! {
    /// Région vue par CE fil de calcul (préparation de la ville suivante).
    static REGION_DU_FIL: std::cell::Cell<*const Region> = const { std::cell::Cell::new(std::ptr::null()) };
}

/// Exécute `f` comme si `region` était active, pour ce fil seulement : le reste
/// du jeu continue de voir la région en cours.
pub(crate) fn avec_region<T>(region: &'static Region, f: impl FnOnce() -> T) -> T {
    let avant = REGION_DU_FIL.with(|c| c.replace(region as *const Region));
    let sortie = f();
    REGION_DU_FIL.with(|c| c.set(avant));
    sortie
}

/// Région déjà lue (sans rien lire sur le disque) : pour le fil principal.
pub(crate) fn region_chargee(id: &str) -> Option<&'static Region> {
    CHARGEES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|r| r.id == id).copied()
}

/// Rend `id` active : le repère du jeu part de son origine. Faux si la région
/// est introuvable (la région active ne change pas).
pub(crate) fn activer(id: &str) -> bool {
    match region(id) {
        Some(r) => {
            ACTIVE.store(r as *const Region as *mut Region, Ordering::Release);
            true
        }
        None => false,
    }
}

/// Région active (Brazzaville tant qu'aucune autre n'a été activée ;
/// `ACADEMIE_REGION=<id>` choisit celle du démarrage).
pub(crate) fn r() -> &'static Region {
    let force = REGION_DU_FIL.with(|c| c.get());
    if !force.is_null() {
        // SAFETY : posé par `avec_region` depuis une région `Box::leak`.
        return unsafe { &*force };
    }
    let p = ACTIVE.load(Ordering::Acquire);
    if !p.is_null() {
        // SAFETY : les régions sont `Box::leak` (jamais libérées).
        return unsafe { &*p };
    }
    let depart = region_au_lancement();
    if !activer(&depart) {
        warn!("région « {depart} » introuvable : Brazzaville");
        activer(REGION_DEFAUT);
    }
    // SAFETY : idem, `activer` vient de poser une région `Box::leak`.
    unsafe { &*ACTIVE.load(Ordering::Acquire) }
}

/// Région où commence le jeu : `ACADEMIE_REGION`, sinon le choix du joueur
/// (Paramètres → Région de départ, fichier `region_depart.txt`), sinon Brazzaville.
pub(crate) fn region_au_lancement() -> String {
    if let Ok(r) = std::env::var("ACADEMIE_REGION") {
        return r;
    }
    std::fs::read_to_string(crate::career::data_dir().join("region_depart.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| REGION_DEFAUT.to_string())
}

/// Région choisie pour le PROCHAIN lancement.
pub(crate) fn region_choisie() -> String {
    std::fs::read_to_string(crate::career::data_dir().join("region_depart.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| r().id.clone())
}

/// Enregistre la région du prochain lancement.
pub(crate) fn choisir_region_depart(id: &str) -> std::io::Result<()> {
    let d = crate::career::data_dir();
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join("region_depart.txt"), id)
}

/// En-tête d'une région installée : id, nom, origine (lat, lon).
#[derive(Clone, Debug)]
pub(crate) struct Entete {
    pub(crate) id: String,
    pub(crate) nom: String,
    pub(crate) lat0: f64,
    pub(crate) lon0: f64,
}

/// Régions jouables installées (un region.json avec sa grille d'eau), lues
/// une fois et SANS charger leurs données (eau, relief, routes) : la liste sert
/// aux Paramètres et, chaque seconde en vol, à la bascule de région.
pub(crate) fn entetes() -> &'static [Entete] {
    static E: std::sync::OnceLock<Vec<Entete>> = std::sync::OnceLock::new();
    E.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct J {
            id: String,
            nom: String,
            origine: OrigineJson,
        }
        let mut v: Vec<Entete> = std::fs::read_dir(crate::fleet::asset_root().join("regions"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join("eau.bin").is_file())
            .filter_map(|e| {
                let t = std::fs::read_to_string(e.path().join("region.json")).ok()?;
                let j: J = serde_json::from_str(&t).ok()?;
                Some(Entete { id: j.id, nom: j.nom, lat0: j.origine.latitude, lon0: j.origine.longitude })
            })
            .collect();
        if !v.iter().any(|x| x.id == REGION_DEFAUT) {
            let b = region(REGION_DEFAUT).expect("Brazzaville embarquée");
            v.push(Entete { id: b.id.clone(), nom: b.nom.clone(), lat0: b.lat0, lon0: b.lon0 });
        }
        v.sort_by_key(|x| (x.id != REGION_DEFAUT, x.id.clone()));
        v
    })
}

/// Régions jouables installées (id, nom).
pub(crate) fn regions_pretes() -> Vec<(String, String)> {
    entetes().iter().map(|e| (e.id.clone(), e.nom.clone())).collect()
}

/// Niveau du fleuve / de la mer de la région active (m).
pub(crate) fn niveau_eau() -> f32 {
    r().niveau_eau
}

/// Étendue du relief détaillé (m) : [ouest, est] — grille de l'eau de la région
/// active, à défaut 48 km autour de l'origine.
pub(crate) fn region_e() -> [f32; 2] {
    let r = r();
    if r.nx == 0 {
        [-24_000.0, 24_000.0]
    } else {
        [r.e0, r.e0 + r.cell * r.nx as f32]
    }
}

/// Étendue du relief détaillé (m) : [sud, nord].
pub(crate) fn region_n() -> [f32; 2] {
    let r = r();
    if r.ny == 0 {
        [-18_000.0, 18_000.0]
    } else {
        [r.n0, r.n0 + r.cell * r.ny as f32]
    }
}

/// (latitude, longitude) en degrés → (nord, est) en mètres depuis l'origine de
/// la région active.
pub(crate) fn geo_to_local(lat: f64, lon: f64) -> (f32, f32) {
    let r = r();
    let north = (lat - r.lat0) * 110_574.0;
    let east = (lon - r.lon0) * 111_320.0 * r.lat0.to_radians().cos();
    (north as f32, east as f32)
}

/// (nord, est) en mètres dans la région active → (latitude, longitude).
pub(crate) fn local_to_geo(north: f32, east: f32) -> (f64, f64) {
    let r = r();
    (r.lat0 + north as f64 / 110_574.0, r.lon0 + east as f64 / (111_320.0 * r.lat0.to_radians().cos()))
}

/// Distance signée au rivage (m) : > 0 sur terre, < 0 dans l'eau. Hors de la
/// grille (ou région sans eau) : terre lointaine.
pub(crate) fn shore_distance(north: f32, east: f32) -> f32 {
    let r = r();
    let x = (east - r.e0) / r.cell - 0.5;
    let y = (north - r.n0) / r.cell - 0.5;
    if r.nx < 2 || x < 0.0 || y < 0.0 || x >= (r.nx - 1) as f32 || y >= (r.ny - 1) as f32 {
        return 1540.0;
    }
    let g = |i: usize, j: usize| r.eau[j * r.nx + i] as f32 * 8.0 - 500.0;
    let (i, j) = (x as usize, y as usize);
    let (fx, fy) = (x - i as f32, y - j as f32);
    let a = g(i, j) + (g(i + 1, j) - g(i, j)) * fx;
    let b = g(i, j + 1) + (g(i + 1, j + 1) - g(i, j + 1)) * fx;
    a + (b - a) * fy
}

/// Rivage d'un relief RÉEL (falaises comprises) : le sol garde son altitude,
/// seulement relevé à 1 m au-dessus de l'eau sur la berge (60 m) et creusé
/// sous la surface dans l'eau.
pub(crate) fn avec_rivage(naturel: f32, north: f32, east: f32) -> f32 {
    let s = shore_distance(north, east);
    if s >= 60.0 {
        // Loin de l'eau : le vrai relief, vallées basses comprises.
        return naturel;
    }
    let eau = niveau_eau_en(north, east);
    if s >= 0.0 {
        // Berge juste au-dessus de l'eau, raccordée au relief sur 60 m.
        let berge = eau + 1.0;
        if naturel >= berge {
            naturel
        } else {
            berge + (naturel - berge) * smoothstep(0.0, 60.0, s)
        }
    } else {
        (eau - 2.0 - (-s).min(400.0) * 0.02).min(naturel)
    }
}

/// Applique le fleuve à une altitude « naturelle » : berges qui descendent sur
/// ~1,2 km jusqu'au niveau de l'eau, lit sous la surface.
pub(crate) fn with_river(natural: f32, north: f32, east: f32) -> f32 {
    let s = shore_distance(north, east);
    if s >= 0.0 {
        let shore = niveau_eau() + 1.0;
        shore + (natural - shore) * smoothstep(0.0, 1200.0, s)
    } else {
        niveau_eau() - 2.0 - (-s).min(400.0) * 0.02
    }
}

// ---------------------------------------------------------------------------
// Villes.
// ---------------------------------------------------------------------------

/// Tour Nabemba (Brazzaville) : 106 m (Wikipedia « Nabemba Tower ») — repère des tests.
#[cfg(test)]
pub(crate) const NABEMBA: (f64, f64, f32) = (-4.27212, 15.2891, 106.0);

fn hash(i: i32, j: i32, seed: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(374_761_393) ^ (j as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_215.0
}

/// Densité urbaine (0..1) : villes sur la terre ferme, hors aérodrome.
pub(crate) fn urban_density(north: f32, east: f32) -> f32 {
    if shore_distance(north, east) < 80.0 || airfield_distance(north, east) < 200.0 {
        return 0.0;
    }
    let mut d: f32 = 0.0;
    for c in &r().centres {
        let (cn, ce) = geo_to_local(c.lat, c.lon);
        let r = ((north - cn).powi(2) + (east - ce).powi(2)).sqrt() / c.rayon;
        if r < 1.0 {
            d = d.max(c.densite * (1.0 - r).powf(0.6));
        }
    }
    // Quartiers moins denses par endroits (parcs, ravins, terrains vagues).
    let (i, j) = ((east / 700.0).floor() as i32, (north / 700.0).floor() as i32);
    d * (0.55 + 0.45 * hash(i, j, 77))
}

fn near_business(north: f32, east: f32) -> f32 {
    r().centres_affaires
        .iter()
        .map(|&(lat, lon)| {
            let (cn, ce) = geo_to_local(lat, lon);
            1.0 - smoothstep(300.0, 1500.0, ((north - cn).powi(2) + (east - ce).powi(2)).sqrt())
        })
        .fold(0.0, f32::max)
}

/// Accumulateur de pavés colorés (murs + toit) en un seul maillage.
#[derive(Default)]
struct Blocks {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Blocks {
    /// Pavé posé au sol en `c` (coordonnées Bevy), tailles `s`, tourné de `yaw`.
    fn add(&mut self, c: Vec3, s: Vec3, yaw: f32, wall: [f32; 4], roof: [f32; 4]) {
        let r = Quat::from_rotation_y(yaw);
        let h = Vec3::new(s.x / 2.0, 0.0, s.z / 2.0);
        // 5 faces : toit + 4 murs (le dessous ne se voit jamais).
        let faces: [(Vec3, [Vec3; 4], [f32; 4]); 5] = [
            (Vec3::Y, [Vec3::new(-h.x, s.y, -h.z), Vec3::new(-h.x, s.y, h.z), Vec3::new(h.x, s.y, h.z), Vec3::new(h.x, s.y, -h.z)], roof),
            (Vec3::Z, [Vec3::new(-h.x, 0.0, h.z), Vec3::new(h.x, 0.0, h.z), Vec3::new(h.x, s.y, h.z), Vec3::new(-h.x, s.y, h.z)], wall),
            (Vec3::NEG_Z, [Vec3::new(h.x, 0.0, -h.z), Vec3::new(-h.x, 0.0, -h.z), Vec3::new(-h.x, s.y, -h.z), Vec3::new(h.x, s.y, -h.z)], wall),
            (Vec3::X, [Vec3::new(h.x, 0.0, h.z), Vec3::new(h.x, 0.0, -h.z), Vec3::new(h.x, s.y, -h.z), Vec3::new(h.x, s.y, h.z)], wall),
            (Vec3::NEG_X, [Vec3::new(-h.x, 0.0, -h.z), Vec3::new(-h.x, 0.0, h.z), Vec3::new(-h.x, s.y, h.z), Vec3::new(-h.x, s.y, -h.z)], wall),
        ];
        for (n, quad, color) in faces {
            let i0 = self.pos.len() as u32;
            let nn = r * n;
            for v in quad {
                self.pos.push((c + r * v).to_array());
                self.nor.push(nn.to_array());
                self.col.push(color);
            }
            self.idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Couleurs de murs (enduits clairs, pastels) et de toits (tôle rouillée, grise).
const WALLS: [[f32; 4]; 5] = [
    [0.86, 0.83, 0.76, 1.0],
    [0.80, 0.74, 0.62, 1.0],
    [0.74, 0.78, 0.80, 1.0],
    [0.88, 0.80, 0.70, 1.0],
    [0.70, 0.66, 0.60, 1.0],
];
const ROOFS: [[f32; 4]; 4] = [[0.52, 0.30, 0.20, 1.0], [0.45, 0.45, 0.46, 1.0], [0.60, 0.40, 0.28, 1.0], [0.36, 0.34, 0.33, 1.0]];

/// Taille d'une tuile de ville (m) = taille des chunks OSM (`carte.rs`) : un
/// maillage par tuile, masqué quand le chunk OSM correspondant est chargé.
const TILE: f32 = 3000.0;

/// Tuile de ville procédurale (cx, cy), même grille que les chunks OSM.
#[derive(Component)]
pub(crate) struct TuileProcedurale(pub(crate) i32, pub(crate) i32);
/// Pas de la grille de placement des bâtiments (m).
const LOT: f32 = 50.0;

/// Pavés d'une tuile de ville procédurale (cx, cy) ; None si elle est vide.
fn tuile_ville(tx: i32, ty: i32) -> Option<(Mesh, usize)> {
    let (e_min, n_min) = (tx as f32 * TILE, ty as f32 * TILE);
    let mut b = Blocks::default();
    let lots = (TILE / LOT) as i32;
    let mut count = 0usize;
    for lj in 0..lots {
        for li in 0..lots {
            let (gi, gj) = (tx * lots + li, ty * lots + lj);
            let east = e_min + (li as f32 + 0.2 + 0.6 * hash(gi, gj, 1)) * LOT;
            let north = n_min + (lj as f32 + 0.2 + 0.6 * hash(gi, gj, 2)) * LOT;
            let dens = urban_density(north, east);
            if dens <= 0.0 || hash(gi, gj, 3) > dens * 0.95 {
                continue;
            }
            let biz = near_business(north, east);
            // Quelques immeubles seulement (le Plateau compte peu de tours).
            let tall = hash(gi, gj, 4) < biz * 0.15;
            let mut h = if tall { 12.0 + 23.0 * hash(gi, gj, 5) } else { 3.5 + 4.0 * hash(gi, gj, 5) };
            if in_approach_funnel(north, east) {
                h = h.min(8.0);
            }
            let (w, d) = if tall {
                (18.0 + 14.0 * hash(gi, gj, 6), 18.0 + 14.0 * hash(gi, gj, 7))
            } else {
                (8.0 + 12.0 * hash(gi, gj, 6), 8.0 + 10.0 * hash(gi, gj, 7))
            };
            let ground = terrain_height(north, east);
            let yaw = (hash(gi, gj, 8) - 0.5) * 0.3;
            let wall = WALLS[(hash(gi, gj, 9) * WALLS.len() as f32) as usize % WALLS.len()];
            let roof = if tall { [0.55, 0.57, 0.60, 1.0] } else { ROOFS[(hash(gi, gj, 10) * ROOFS.len() as f32) as usize % ROOFS.len()] };
            b.add(Vec3::new(east, ground - 0.5, -north), Vec3::new(w, h + 0.5, d), yaw, wall, roof);
            count += 1;
        }
    }
    (!b.idx.is_empty()).then(|| (b.mesh(), count))
}

/// Tuiles de ville procédurale encore à construire (les plus proches en fin).
#[derive(Resource, Default)]
pub(crate) struct VilleEnAttente {
    tuiles: Vec<(i32, i32)>,
    mat: Handle<StandardMaterial>,
    /// Tuiles en calcul dans des fils à part.
    taches: Vec<bevy::tasks::Task<(i32, i32, Option<Mesh>)>>,
}

fn poser_tuile_ville(commands: &mut Commands, meshes: &mut Assets<Mesh>, mat: &Handle<StandardMaterial>, tx: i32, ty: i32) -> usize {
    let Some((m, n)) = tuile_ville(tx, ty) else { return 0 };
    poser_maillage_ville(commands, meshes, mat, tx, ty, m);
    n
}

fn poser_maillage_ville(commands: &mut Commands, meshes: &mut Assets<Mesh>, mat: &Handle<StandardMaterial>, tx: i32, ty: i32, m: Mesh) {
    commands.spawn((
        crate::monde::Regional,
        Mesh3d(meshes.add(m)),
        MeshMaterial3d(mat.clone()),
        NotShadowCaster,
        TuileProcedurale(tx, ty),
        Name::new("Ville procédurale"),
    ));
}

/// Construit quelques tuiles de ville procédurale en attente par image.
pub(crate) fn construire_ville_progressive(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, file: Option<ResMut<VilleEnAttente>>) {
    use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool};
    let Some(mut file) = file else { return };
    let f = &mut *file;
    let mat = f.mat.clone();
    let mut poses = 0;
    f.taches.retain_mut(|t| {
        if poses >= 3 {
            return true;
        }
        let Some((tx, ty, m)) = block_on(future::poll_once(t)) else { return true };
        if let Some(m) = m {
            poser_maillage_ville(&mut commands, &mut meshes, &mat, tx, ty, m);
            poses += 1;
        }
        false
    });
    let region = r();
    while f.taches.len() < 6 {
        let Some((tx, ty)) = f.tuiles.pop() else { break };
        f.taches.push(AsyncComputeTaskPool::get().spawn(async move { (tx, ty, avec_region(region, || tuile_ville(tx, ty)).map(|x| x.0)) }));
    }
}

/// Plans d'eau préparés pendant l'approche d'une ville.
static EAUX_PRETES: Mutex<Vec<(String, Option<Mesh>)>> = Mutex::new(Vec::new());

/// Prépare le maillage d'eau de `region` (fil à part).
pub(crate) fn precharger_eau(region: &'static Region) {
    let m = avec_region(region, maillage_eau);
    EAUX_PRETES.lock().unwrap_or_else(|e| e.into_inner()).push((region.id.clone(), m));
}

/// Maillage d'eau de la région active, préparé si possible.
fn eau_de_la_region() -> Option<Mesh> {
    let id = &r().id;
    let pret = {
        let mut l = EAUX_PRETES.lock().unwrap_or_else(|e| e.into_inner());
        let x = l.iter().position(|(i, _)| i == id).map(|k| l.swap_remove(k).1);
        l.clear();
        x
    };
    pret.unwrap_or_else(maillage_eau)
}

/// Construit la ville procédurale de la région (pavés regroupés par tuile) :
/// les tuiles à moins de 6 km de l'avion tout de suite, les autres au fil des
/// images (`construire_ville_progressive`).
pub(crate) fn setup_region(
    avion: Option<Res<crate::flight::Sim>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut eaux: ResMut<Assets<crate::eau::MatEau>>,
    generation: Res<crate::monde::Generation>,
    prebati: Res<crate::monde::Prebati>,
) {
    let city_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, ..default() });
    let (tx0, tx1) = ((region_e()[0] / TILE).floor() as i32, (region_e()[1] / TILE).ceil() as i32);
    let (ty0, ty1) = ((region_n()[0] / TILE).floor() as i32, (region_n()[1] / TILE).ceil() as i32);
    let mut count = 0usize;
    // Outil de dev : `ACADEMIE_VILLE_PROC=0` désactive la ville procédurale.
    let (ty0, ty1) = if std::env::var("ACADEMIE_VILLE_PROC").as_deref() == Ok("0") { (0, 0) } else { (ty0, ty1) };
    let (an, ae) = avion.map_or((0.0, 0.0), |s| (s.0.state.position.x, s.0.state.position.y));
    let mut file: Vec<(f32, i32, i32)> = Vec::new();
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let c = Vec2::new((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE);
            file.push((c.distance(Vec2::new(ae, an)), tx, ty));
        }
    }
    file.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut attente = VilleEnAttente { tuiles: Vec::new(), mat: city_mat.clone(), taches: Vec::new() };
    for (d, tx, ty) in file {
        // En vol (bascule), seul le tout proche est construit d'un bloc.
        if d < if generation.0 > 0 { 1_500.0 } else { 6_000.0 } {
            count += poser_tuile_ville(&mut commands, &mut meshes, &city_mat, tx, ty);
        } else {
            attente.tuiles.push((tx, ty));
        }
    }
    commands.insert_resource(attente);

    // (Les monuments, dont la tour Nabemba, sont placés par `carte.rs` d'après pois.json.)
    info!("région {} : {count} bâtiments procéduraux autour de l'avion, le reste au fil des images", r().nom);

    // Fleuve et Pool Malebo : un grand plan d'eau au niveau du fleuve ; le
    // relief le recouvre partout ailleurs.
    // Eau animée (vagues qui suivent le vent) : voir `eau.rs`.
    // Ville préparée à l'avance (`villes.rs`) : son eau est déjà là.
    let deja = generation.0 > 0 && prebati.0.as_deref() == Some(r().id.as_str());
    if let Some(m) = (!deja).then(eau_de_la_region).flatten() {
        let water = eaux.add(crate::eau::materiau_eau());
        commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(water), Transform::default(), NotShadowCaster, Name::new("Eau")));
    }
}

/// Teinte du sol selon la région : sol urbain (latérite, toits, cours), berges vertes.
pub(crate) fn ground_tint(north: f32, east: f32, base: [f32; 4]) -> [f32; 4] {
    let s = shore_distance(north, east);
    let mut c = base;
    // Forêt-galerie / herbes hautes le long du fleuve.
    let green = 1.0 - smoothstep(0.0, 400.0, s.max(0.0));
    let g = [0.30, 0.42, 0.20];
    for k in 0..3 {
        c[k] += (g[k] - c[k]) * green * 0.7;
    }
    let u = urban_density(north, east);
    let city = [0.58, 0.46, 0.36];
    for k in 0..3 {
        c[k] += (city[k] - c[k]) * u.min(1.0) * 0.8;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grille_d_eau_complete() {
        let b = region(REGION_DEFAUT).unwrap();
        assert_eq!(b.eau.len(), b.nx * b.ny);
        assert_eq!((b.nx, b.ny), (800, 600));
        assert!((b.elev - 319.0).abs() < 0.1 && (b.niveau_eau - 271.0).abs() < 0.1);
        assert_eq!(b.centres.len(), 9);
    }

    #[test]
    fn aerodrome_sur_terre_fleuve_au_bord_de_brazzaville() {
        // FCBB est à ~4 km du fleuve, sur la terre ferme (la grille plafonne
        // la distance à 1 540 m).
        assert!(shore_distance(0.0, 0.0) >= 1500.0, "{}", shore_distance(0.0, 0.0));
        // La tour Nabemba est au bord du fleuve (quelques centaines de m).
        let (n, e) = geo_to_local(NABEMBA.0, NABEMBA.1);
        let s = shore_distance(n, e);
        assert!((0.0..1000.0).contains(&s), "Nabemba : {s}");
        // Entre Brazzaville et Kinshasa (Gombe), on traverse le fleuve.
        let (gn, ge) = geo_to_local(-4.3031, 15.3033);
        let mid = ((n + gn) / 2.0, (e + ge) / 2.0);
        assert!(shore_distance(mid.0, mid.1) < 0.0, "milieu du fleuve");
        // Le Pool Malebo (centre, Wikipedia) est de l'eau ou une île : on vérifie
        // un point en eau libre au sud de l'île Mbamou.
        let (pn, pe) = geo_to_local(-4.31, 15.42);
        assert!(shore_distance(pn, pe) < 0.0, "Pool Malebo");
    }

    #[test]
    fn amerrissage_a_la_surface_du_fleuve() {
        // Au milieu du fleuve : le lit est sous l'eau, mais la physique pose
        // l'avion à la surface.
        let (n, e) = geo_to_local(-4.31, 15.42);
        assert!(terrain_height(n, e) < niveau_eau_en(n, e));
        assert_eq!(crate::world::ground_height(n, e), niveau_eau_en(n, e));
        // À FCBB, la piste reste à l'élévation du terrain.
        assert_eq!(crate::world::ground_height(0.0, 0.0), crate::world::field_elev());
    }

    #[test]
    fn geo_vers_local() {
        let (n, e) = geo_to_local(r().lat0, r().lon0);
        assert!(n.abs() < 1e-3 && e.abs() < 1e-3);
        let (n, e) = geo_to_local(r().lat0 + 0.01, r().lon0 + 0.01);
        assert!((n - 1105.7).abs() < 1.0 && (e - 1110.1).abs() < 2.0, "{n} {e}");
    }

    #[test]
    fn villes_hors_eau_et_hors_aerodrome() {
        assert_eq!(urban_density(0.0, 0.0), 0.0);
        let (n, e) = geo_to_local(-4.27, 15.27);
        assert!(urban_density(n, e) > 0.2);
    }

    #[test]
    fn regions_chargees_sans_changer_la_region_active() {
        // Les tests tournent avec Brazzaville active ; on lit Pointe-Noire à part.
        let p = region("pointe-noire").expect("pointe-noire");
        assert_eq!(p.oaci, "FCPP");
        assert_eq!((p.nx, p.ny), (1000, 1000));
        assert_eq!(p.eau.len(), p.nx * p.ny);
        assert!(p.niveau_eau.abs() < 0.01);
        assert_eq!(p.nom_tour(), "Pointe-Noire Tour");
        // Relief réel : FCPP vers 15 m, plateau plus haut à l'est.
        let m = p.mnt.as_ref().expect("mnt.bin");
        let h0 = m.altitude(0.0, 0.0).unwrap();
        assert!((5.0..40.0).contains(&h0), "{h0}");
        // L'océan à 15 km à l'ouest de l'aéroport.
        let g = |n: f32, e: f32| {
            let (x, y) = ((e - p.e0) / p.cell, (n - p.n0) / p.cell);
            p.eau[y as usize * p.nx + x as usize] as f32 * 8.0 - 500.0
        };
        assert!(g(0.0, -15_000.0) < 0.0 && g(0.0, 3_000.0) > 0.0);
        assert_eq!(region(REGION_DEFAUT).unwrap().nom_tour(), "Brazzaville Tour");
    }

    #[test]
    fn une_riviere_descend_et_ne_noie_pas_la_vallee() {
        // Nkayi : l'eau de la Niari n'est pas à une seule altitude.
        let k = region("nkayi").expect("nkayi");
        let s = k.surface.as_ref().expect("surface");
        let (bas, haut) = s.h.iter().fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(haut - bas > 3.0, "{bas}…{haut}");
        // Pointe-Noire : la mer reste au niveau 0.
        let p = region("pointe-noire").unwrap().surface.as_ref().expect("surface");
        assert!(p.altitude(0.0, -15_000.0).abs() < 1.0);
    }

    #[test]
    fn numeros_officiels_de_piste() {
        use crate::aerodrome::lire_numeros;
        assert_eq!(lire_numeros("32/14"), Some(["14".to_string(), "32".to_string()]));
        assert_eq!(lire_numeros("05/23"), Some(["05".to_string(), "23".to_string()]));
        assert_eq!(lire_numeros("35-170"), None);
        assert_eq!(lire_numeros("14/30"), None);
        assert_eq!(region("dolisie").and_then(|d| d.piste.numeros.clone()), Some(["14".to_string(), "32".to_string()]));
    }

    #[test]
    fn numeros_de_piste_selon_le_cap() {
        use crate::aerodrome::qfu;
        assert_eq!(qfu(50.07), "05");
        assert_eq!(qfu(230.07), "23");
        assert_eq!(qfu(355.0), "36");
        assert_eq!(qfu(4.0), "36");
        assert_eq!(qfu(6.0), "01");
        assert_eq!(qfu(172.0), "17");
    }
}

