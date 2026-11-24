//! Circulation routière : voitures, taxis et minibus roulant sur les vraies
//! routes de Brazzaville (OpenStreetMap, `tools/routes_region.py` →
//! `assets/regions/brazzaville/routes.bin`).
//!
//! Simulation légère, centrée sur la caméra : un réservoir de véhicules est
//! réparti sur les routes à moins de `RAYON` m ; un véhicule qui sort du rayon
//! est replacé ailleurs autour de la caméra. Ils roulent à droite, à la vitesse
//! de leur classe de route, enchaînent les voies aux carrefours (extrémités
//! communes) et font demi-tour en cul-de-sac. Le nombre de véhicules suit
//! l'heure (heures de pointe, nuit calme) et les phares s'allument la nuit.
//! Tout est masqué au-dessus de `PLAFOND` m sol (trop petits pour être vus).

use std::collections::HashMap;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::camera::ChaseCam;
use crate::world::{terrain_mesh_height, GameClock};

/// Réseau routier de la région active (`routes.bin`).
pub(crate) fn routes() -> &'static [u8] {
    &crate::region::r().routes
}

/// Véhicules au maximum (heure de pointe).
const N_MAX: usize = 1500;
/// Rayon (m) autour de la caméra où circulent les véhicules.
const RAYON: f32 = 1500.0;
/// Au-dessus de cette hauteur sol (m), la circulation est masquée.
const PLAFOND: f32 = 1200.0;
/// Maille de l'index spatial (m).
const MAILLE: f32 = 300.0;

#[derive(Clone)]
pub(crate) struct Voie {
    pub(crate) classe: u8,
    sens_unique: bool,
    /// Tronçon de rond-point (sens giratoire : celui des points).
    pub(crate) giratoire: bool,
    /// Goudronnée (sinon piste en terre) : même règle que le rendu.
    pub(crate) goudronnee: bool,
    /// N° du nom dans `Reseau::noms` (`SANS_NOM` : sans nom).
    pub(crate) nom: u32,
    /// Largeur de la chaussée (m), comme le rendu (osm_vers_glb.py).
    pub(crate) largeur: f32,
    /// Emprise (m) d'une limite de parcelle à l'autre : ~10 m pour une ruelle,
    /// 18 à 24 m pour une avenue. Murs et maisons restent dehors.
    pub(crate) emprise: f32,
    pub(crate) pts: Vec<Vec2>, // (est, nord)
    cum: Vec<f32>,             // abscisse curviligne cumulée
}

/// Classe des ruelles de desserte (`service`) : GPS seulement, pas de circulation.
pub(crate) const DESSERTE: u8 = 4;

/// Largeur de chaussée et emprise (m) par classe (anciens formats sans largeur).
fn largeurs_classe(classe: u8) -> (f32, f32) {
    [(14.0, 22.0), (11.0, 18.0), (8.0, 14.0), (6.0, 10.0), (4.0, 7.0)][classe.min(4) as usize]
}

pub(crate) const SANS_NOM: u32 = u32::MAX;

impl Voie {
    pub(crate) fn longueur(&self) -> f32 {
        *self.cum.last().unwrap_or(&0.0)
    }

    /// Point et direction (unitaire) à l'abscisse `s`.
    pub(crate) fn point(&self, s: f32) -> (Vec2, Vec2) {
        let s = s.clamp(0.0, self.longueur());
        let i = match self.cum.binary_search_by(|c| c.total_cmp(&s)) {
            Ok(i) => i.min(self.pts.len() - 2),
            Err(i) => (i.max(1) - 1).min(self.pts.len() - 2),
        };
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        let l = (self.cum[i + 1] - self.cum[i]).max(1e-3);
        let t = ((s - self.cum[i]) / l).clamp(0.0, 1.0);
        (a + (b - a) * t, (b - a).normalize_or(Vec2::X))
    }

    /// Vitesse de croisière (m/s) selon la classe ; plus lente sur la terre.
    fn vitesse(&self) -> f32 {
        [15.0, 12.5, 10.0, 7.0, 4.0][self.classe.min(4) as usize] * if self.goudronnee { 1.0 } else { 0.8 }
    }
}

/// Lit `routes.bin` (format décrit dans `tools/routes_region.py`) : voies et
/// table des noms. « ROU3 » ; « ROU2 » (sans largeurs) et l'ancien « ROUT »
/// (sans noms, sans revêtement ni ronds-points) restent lisibles.
pub(crate) fn lire_reseau(b: &[u8]) -> (Vec<Voie>, Vec<String>) {
    let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let f32_at = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    if b.len() < 8 {
        return (Vec::new(), Vec::new());
    }
    let v3 = &b[..4] == b"ROU3";
    let v2 = v3 || &b[..4] == b"ROU2";
    if !v2 && &b[..4] != b"ROUT" {
        return (Vec::new(), Vec::new());
    }
    let mut o = 4;
    let mut noms = Vec::new();
    if v2 {
        let n = u32_at(o) as usize;
        o += 4;
        for _ in 0..n {
            let l = u16_at(o);
            noms.push(String::from_utf8_lossy(&b[o + 2..o + 2 + l]).into_owned());
            o += 2 + l;
        }
    }
    let n = u32_at(o) as usize;
    o += 4;
    let mut voies = Vec::with_capacity(n);
    for _ in 0..n {
        let classe = b[o];
        let (mut largeur, mut emprise) = largeurs_classe(classe);
        let drapeaux_v3 = b[o + 1];
        if v3 {
            // Largeur et emprise (dm) entre les drapeaux et le nom.
            (largeur, emprise) = (b[o + 2] as f32 / 10.0, b[o + 3] as f32 / 10.0);
            o += 2;
        }
        let (drapeaux, nom, np) = if v3 {
            (drapeaux_v3, u32_at(o + 2), u16_at(o + 6))
        } else if v2 {
            (b[o + 1], u32_at(o + 2), u16_at(o + 6))
        } else {
            ((b[o + 1] != 0) as u8 | 4 * (b[o] <= 2) as u8, SANS_NOM, u16_at(o + 2))
        };
        o += if v2 { 8 } else { 4 };
        let pts = (0..np).map(|k| Vec2::new(f32_at(o + 8 * k), f32_at(o + 8 * k + 4))).collect();
        o += 8 * np;
        let mut v = Voie::nouvelle(classe, drapeaux & 1 != 0, pts);
        v.giratoire = drapeaux & 2 != 0;
        v.goudronnee = drapeaux & 4 != 0;
        v.nom = nom;
        (v.largeur, v.emprise) = (largeur, emprise);
        voies.push(v);
    }
    (voies, noms)
}

/// Voies seules (cartes, ILS…).
pub(crate) fn lire_routes(b: &[u8]) -> Vec<Voie> {
    lire_reseau(b).0
}

impl Voie {
    fn nouvelle(classe: u8, sens_unique: bool, pts: Vec<Vec2>) -> Self {
        let mut cum = vec![0.0];
        for k in 1..pts.len() {
            cum.push(cum[k - 1] + pts[k].distance(pts[k - 1]));
        }
        let (largeur, emprise) = largeurs_classe(classe);
        Self { classe, sens_unique, giratoire: false, goudronnee: classe <= 2, nom: SANS_NOM, largeur, emprise, pts, cum }
    }

    /// Morceau de cette voie (mêmes attributs) entre d'autres points.
    fn morceau(&self, pts: Vec<Vec2>) -> Self {
        Self { giratoire: self.giratoire, goudronnee: self.goudronnee, nom: self.nom, largeur: self.largeur, emprise: self.emprise, ..Self::nouvelle(self.classe, self.sens_unique, pts) }
    }
}

/// Le terrain de l'aéroport (pistes, herbe, aires) est clos : aucune voiture
/// n'y roule. On coupe les rues OSM qui le traversent ; leurs bouts deviennent
/// des culs-de-sac (même limite que les lampadaires, `eclairage.rs`).
fn hors_aerodrome(voies: Vec<Voie>) -> Vec<Voie> {
    // (Sauf la rue de ceinture qui dessert l'aéroclub, côté ville.)
    let dehors = |p: Vec2| {
        let (along, lat) = crate::aerodrome::ned_to_rwy(p.y, p.x);
        crate::aerodrome::airfield_distance(p.y, p.x) > 30.0 || crate::aeroclub::zone_acces(along, lat)
    };
    let mut out = Vec::with_capacity(voies.len());
    for v in voies {
        let mut morceau: Vec<Vec2> = Vec::new();
        for s in v.pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            // Segment gardé s'il reste entièrement dehors (sondé tous les 10 m).
            let n = (a.distance(b) / 10.0).ceil().max(1.0) as usize;
            if (0..=n).all(|i| dehors(a.lerp(b, i as f32 / n as f32))) {
                if morceau.is_empty() {
                    morceau.push(a);
                }
                morceau.push(b);
            } else if morceau.len() >= 2 {
                out.push(v.morceau(std::mem::take(&mut morceau)));
            } else {
                morceau.clear();
            }
        }
        if morceau.len() >= 2 {
            out.push(v.morceau(morceau));
        }
    }
    out
}

fn cle_noeud(p: Vec2) -> (i32, i32) {
    ((p.x * 2.0).round() as i32, (p.y * 2.0).round() as i32)
}

fn cle_maille(p: Vec2) -> (i32, i32) {
    ((p.x / MAILLE).floor() as i32, (p.y / MAILLE).floor() as i32)
}

/// Réseau routier + index (carrefours, mailles).
#[derive(Resource, Clone)]
pub(crate) struct Reseau {
    pub(crate) voies: std::sync::Arc<Vec<Voie>>,
    /// Noms des rues (OSM name=*, sinon ref=*).
    pub(crate) noms: std::sync::Arc<Vec<String>>,
    /// Extrémité de voie → (voie, extrémité 0 = début / 1 = fin).
    noeuds: std::sync::Arc<HashMap<(i32, i32), Vec<(u32, u8)>>>,
    mailles: std::sync::Arc<HashMap<(i32, i32), Vec<u32>>>,
    /// Carrefours : point partagé par plusieurs voies → (voie, n° du point).
    /// Les tracés OSM traversent souvent des carrefours sans s'y couper : c'est
    /// là que la circulation tourne.
    carrefours: std::sync::Arc<HashMap<(i32, i32), Vec<(u32, u32)>>>,
}

/// Réseaux préparés en arrière-plan pendant l'approche d'une ville.
static RESEAUX_PRETS: std::sync::Mutex<Vec<(String, Reseau)>> = std::sync::Mutex::new(Vec::new());

/// Prépare le réseau routier de `region` (fil à part).
pub(crate) fn precharger_reseau(region: &'static crate::region::Region) {
    let reseau = crate::region::avec_region(region, Reseau::default);
    crate::eclairage::precharger(region, &reseau);
    RESEAUX_PRETS.lock().unwrap_or_else(|e| e.into_inner()).push((region.id.clone(), reseau));
}

/// Réseau préparé pour `id` (les autres préparations sont oubliées).
pub(crate) fn prendre_reseau(id: &str) -> Option<Reseau> {
    let mut l = RESEAUX_PRETS.lock().unwrap_or_else(|e| e.into_inner());
    let r = l.iter().position(|(i, _)| i == id).map(|k| l.swap_remove(k).1);
    l.clear();
    r
}

impl Default for Reseau {
    fn default() -> Self {
        let (voies, noms) = lire_reseau(routes());
        let voies = hors_aerodrome(voies);
        let mut noeuds: HashMap<_, Vec<_>> = HashMap::new();
        let mut mailles: HashMap<_, Vec<u32>> = HashMap::new();
        for (i, v) in voies.iter().enumerate() {
            if v.pts.len() < 2 || v.longueur() < 5.0 {
                continue;
            }
            noeuds.entry(cle_noeud(v.pts[0])).or_default().push((i as u32, 0));
            noeuds.entry(cle_noeud(*v.pts.last().unwrap())).or_default().push((i as u32, 1));
            // Toutes les mailles que touche chaque tronçon (boîte englobante) :
            // un échantillonnage le long de la voie en oubliait (bouts de voie,
            // coins de maille), et la chaussée y devenait introuvable.
            let mut vues = std::collections::HashSet::new();
            for seg in v.pts.windows(2) {
                let (k0, k1) = (cle_maille(seg[0].min(seg[1]) - Vec2::ONE), cle_maille(seg[0].max(seg[1]) + Vec2::ONE));
                for x in k0.0..=k1.0 {
                    for y in k0.1..=k1.1 {
                        if vues.insert((x, y)) {
                            mailles.entry((x, y)).or_default().push(i as u32);
                        }
                    }
                }
            }
        }
        let mut par_point: HashMap<(i32, i32), Vec<(u32, u32)>> = HashMap::new();
        for (i, v) in voies.iter().enumerate() {
            if v.pts.len() < 2 || v.longueur() < 5.0 {
                continue;
            }
            for (k, p) in v.pts.iter().enumerate() {
                par_point.entry(cle_noeud(*p)).or_default().push((i as u32, k as u32));
            }
        }
        par_point.retain(|_, l| l.iter().any(|&(i, _)| i != l[0].0));
        info!("circulation : {} voies routières, {} carrefours", voies.len(), par_point.len());
        use std::sync::Arc;
        Self { voies: Arc::new(voies), noms: Arc::new(noms), noeuds: Arc::new(noeuds), mailles: Arc::new(mailles), carrefours: Arc::new(par_point) }
    }
}

impl Voie {
    pub(crate) fn sens_unique(&self) -> bool {
        self.sens_unique
    }
}

impl Reseau {
    /// Nom de la voie `i` (None : sans nom).
    pub(crate) fn nom(&self, i: u32) -> Option<&str> {
        self.noms.get(self.voies.get(i as usize)?.nom as usize).map(String::as_str)
    }
}

/// Habillage d'un véhicule hors circulation (voiture du joueur).
pub(crate) fn habillage(modele: &'static str, peinture: Handle<StandardMaterial>, deco: Handle<StandardMaterial>) -> Habillage {
    Habillage { modele, peinture, deco }
}

impl Reseau {
    /// Point de chaussée le plus proche de `p` à moins de `rayon` m :
    /// (point, distance, n° de voie, direction de la voie).
    pub(crate) fn plus_proche(&self, p: Vec2, rayon: f32) -> Option<(Vec2, f32, u32, Vec2)> {
        let (k0, k1) = (cle_maille(p - Vec2::splat(rayon)), cle_maille(p + Vec2::splat(rayon)));
        let mut best: Option<(Vec2, f32, u32, Vec2)> = None;
        let mut vues = std::collections::HashSet::new();
        for kx in k0.0..=k1.0 {
            for ky in k0.1..=k1.1 {
                for &i in self.mailles.get(&(kx, ky)).map(|l| l.as_slice()).unwrap_or(&[]) {
                    if !vues.insert(i) {
                        continue;
                    }
                    for s in self.voies[i as usize].pts.windows(2) {
                        let (a, b) = (s[0], s[1]);
                        let ab = b - a;
                        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                        let q = a + ab * t;
                        let d = q.distance(p);
                        if d <= rayon && best.is_none_or(|x| d < x.1) {
                            best = Some((q, d, i, ab.normalize_or(Vec2::X)));
                        }
                    }
                }
            }
        }
        best
    }

    /// `p` est-il sur la chaussée d'une voie (à moins de largeur / 2 + `marge` de son axe) ?
    pub(crate) fn sur_chaussee(&self, p: Vec2, marge: f32) -> bool {
        let (k0, k1) = (cle_maille(p - Vec2::splat(12.0)), cle_maille(p + Vec2::splat(12.0)));
        let mut vues = std::collections::HashSet::new();
        for x in k0.0..=k1.0 {
            for y in k0.1..=k1.1 {
                for &i in self.mailles.get(&(x, y)).map(|l| l.as_slice()).unwrap_or(&[]) {
                    if !vues.insert(i) {
                        continue;
                    }
                    let v = &self.voies[i as usize];
                    let r = v.largeur / 2.0 + marge;
                    for s in v.pts.windows(2) {
                        let (a, b) = (s[0], s[1]);
                        let ab = b - a;
                        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                        if (a + ab * t).distance(p) < r {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// Tronçons d'axe (a, b, demi-emprise) des voies passant à moins de ~`r` m de `p`.
    pub(crate) fn troncons_pres(&self, p: Vec2, r: f32) -> Vec<(Vec2, Vec2, f32)> {
        let (k0, k1) = (cle_maille(p - Vec2::splat(r)), cle_maille(p + Vec2::splat(r)));
        let mut vues = std::collections::HashSet::new();
        let mut out = Vec::new();
        for x in k0.0..=k1.0 {
            for y in k0.1..=k1.1 {
                for &i in self.mailles.get(&(x, y)).map(|l| l.as_slice()).unwrap_or(&[]) {
                    if !vues.insert(i) {
                        continue;
                    }
                    let v = &self.voies[i as usize];
                    let demi = v.emprise / 2.0;
                    for s in v.pts.windows(2) {
                        let (a, b) = (s[0], s[1]);
                        let m = r + demi;
                        if p.x < a.x.min(b.x) - m || p.x > a.x.max(b.x) + m || p.y < a.y.min(b.y) - m || p.y > a.y.max(b.y) + m {
                            continue;
                        }
                        out.push((a, b, demi));
                    }
                }
            }
        }
        out
    }

    /// Point de chaussée le plus proche de `p` à moins de `rayon` m :
    /// (point, distance, classe, direction de la voie).
    pub(crate) fn voie_proche(&self, p: Vec2, rayon: f32) -> Option<(Vec2, f32, u8, Vec2)> {
        self.plus_proche(p, rayon).map(|(q, d, i, dir)| (q, d, self.voies[i as usize].classe, dir))
    }
}

/// Générateur pseudo-aléatoire de la circulation.
#[derive(Resource)]
pub(crate) struct Alea(u64);

impl Default for Alea {
    fn default() -> Self {
        Self(0x7AF1_C0DE)
    }
}

impl Alea {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

#[derive(Component)]
pub(crate) struct Vehicule {
    voie: u32,
    s: f32,
    sens: f32,
    /// Vitesse de croisière (m/s) sur la voie.
    vitesse: f32,
    /// Vitesse réelle (m/s) : freine derrière un autre véhicule.
    v_act: f32,
    /// Demi-longueur (m) du véhicule.
    demi_long: f32,
    place: bool,
}

/// Position (est, nord), direction et demi-longueur des véhicules de la
/// circulation, mises à jour à chaque image : la voiture du joueur les heurte.
#[derive(Resource, Default)]
pub(crate) struct Circulation(pub(crate) Vec<(Vec2, Vec2, f32)>);

/// Voiture du joueur (position, direction, demi-longueur) : la circulation
/// s'arrête derrière elle.
#[derive(Resource, Default)]
pub(crate) struct VoitureJoueur(pub(crate) Option<(Vec2, Vec2, f32)>);

/// Distance (m) d'arrêt derrière un véhicule (pare-chocs à pare-chocs).
const DISTANCE_ARRET: f32 = 2.5;
/// Distance (m) à partir de laquelle on ralentit.
const DISTANCE_LIBRE: f32 = 14.0;

/// Demi-longueur (m) d'un modèle de véhicule.
fn demi_longueur(modele: &str) -> f32 {
    match modele {
        "bus" | "camion" => 4.3,
        "minibus" => 2.6,
        _ => 2.2,
    }
}

/// Un véhicule en `p` (direction `d`, demi-longueur `l`) barre-t-il la route
/// du véhicule en `q` (direction `dq`, demi-longueur `lq`) ? Distance libre
/// pare-chocs à pare-chocs devant lui, sinon `None`.
pub(crate) fn devant(q: Vec2, dq: Vec2, lq: f32, p: Vec2, d: Vec2, l: f32) -> Option<f32> {
    let r = p - q;
    let along = r.dot(dq);
    if along <= 0.0 {
        return None;
    }
    // Largeur occupée par l'autre en travers de notre route (selon son orientation).
    let lat_autre = 0.95 + l * d.perp_dot(dq).abs();
    if r.perp_dot(dq).abs() > 0.95 + lat_autre {
        return None;
    }
    let gap = along - lq - l * d.dot(dq).abs() - 0.95 * d.perp_dot(dq).abs();
    (gap < DISTANCE_LIBRE).then_some(gap.max(0.0))
}

#[derive(Component)]
pub(crate) struct RacineTrafic;

/// Véhicule en attente de son modèle Blender (`props/ville.glb`).
#[derive(Component)]
pub(crate) struct Habillage {
    modele: &'static str,
    peinture: Handle<StandardMaterial>,
    deco: Handle<StandardMaterial>,
}

/// Matériaux communs (feux allumés la nuit).
#[derive(Resource)]
pub(crate) struct Feux {
    phares: Handle<StandardMaterial>,
    stops: Handle<StandardMaterial>,
    vitres: Handle<StandardMaterial>,
    pneus: Handle<StandardMaterial>,
}

fn ia_present(modele: &str, taxi: &Option<(Handle<Mesh>, Handle<StandardMaterial>)>) -> bool {
    modele == "taxi" && taxi.is_some()
}

/// Type de véhicule tiré au hasard (r dans 0..1) : parc de Brazzaville —
/// autobus, camions, minibus « foula-foula » blancs à bande verte, taxis
/// verts à toit blanc, voitures particulières.
pub(crate) fn type_vehicule(r: f32) -> &'static str {
    match r {
        r if r < 0.03 => "bus",
        r if r < 0.08 => "camion",
        r if r < 0.22 => "minibus",
        r if r < 0.50 => "taxi",
        _ => "berline",
    }
}

/// Habille les véhicules avec les modèles Blender dès que le GLB est chargé.
pub(crate) fn habiller_vehicules(
    mut commands: Commands,
    props: Option<Res<crate::props::PropsVille>>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    gltf_meshes: Res<Assets<bevy::gltf::GltfMesh>>,
    feux: Option<Res<Feux>>,
    ia: Option<Res<crate::props::PropsIa>>,
    q: Query<(Entity, &Habillage)>,
) {
    let (Some(props), Some(feux)) = (props, feux) else { return };
    if q.is_empty() || !crate::props::pret(&props, &gltfs) {
        return;
    }
    // Le taxi IA (s'il est livré) doit être chargé avant d'habiller.
    if ia.as_ref().is_some_and(|ia| gltfs.get(&ia.0).is_none()) {
        return;
    }
    let taxi_ia = ia.as_ref().and_then(|ia| crate::props::modele_ia(ia, &gltfs, &gltf_meshes, "taxi"));
    let mut n = 0;
    for (e, h) in &q {
        let pieces = [
            ("carrosserie", h.peinture.clone()),
            ("deco", h.deco.clone()),
            ("vitres", feux.vitres.clone()),
            ("noir", feux.pneus.clone()),
            ("phares", feux.phares.clone()),
            ("stops", feux.stops.clone()),
        ];
        commands.entity(e).remove::<Habillage>().with_children(|p| {
            // Taxi de Brazzaville modélisé (IA) : caisse entière, feux du modèle Blender.
            let (modele, ia) = match (h.modele, &taxi_ia) {
                ("taxi", Some(t)) => ("berline", Some(t.clone())),
                ("taxi", None) => ("berline", None),
                (m, _) => (m, None),
            };
            if let Some((m, mat)) = ia {
                p.spawn((Mesh3d(m), MeshMaterial3d(mat), NotShadowCaster));
            }
            for (piece, mat) in pieces {
                if ia_present(h.modele, &taxi_ia) && !matches!(piece, "phares" | "stops") {
                    continue;
                }
                if let Some(m) = crate::props::maillage(&props, &gltfs, &gltf_meshes, &format!("{modele}.{piece}")) {
                    p.spawn((Mesh3d(m), MeshMaterial3d(mat), NotShadowCaster));
                }
            }
        });
        n += 1;
    }
    info!("circulation : {n} véhicules habillés (modèles Blender)");
}

/// Part de la flotte en circulation selon l'heure (0..1).
pub(crate) fn densite(h: f32) -> f32 {
    match h {
        h if h < 5.0 => 0.12,
        h if h < 6.5 => 0.35,
        h if h < 9.5 => 1.0,
        h if h < 16.5 => 0.7,
        h if h < 19.5 => 1.0,
        h if h < 22.0 => 0.5,
        _ => 0.2,
    }
}

fn nuit(h: f32) -> bool {
    !(6.3..18.4).contains(&h)
}

/// Crée la flotte (masquée et non placée tant qu'on n'a pas vu la caméra).
pub(crate) fn setup_trafic(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut alea: ResMut<Alea>,
) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let peinture = |m: &mut Assets<StandardMaterial>, c: [f32; 3]| {
        m.add(StandardMaterial {
            base_color: Color::srgb(c[0], c[1], c[2]),
            perceptual_roughness: 0.35,
            metallic: 0.4,
            ..default()
        })
    };
    // Couleurs : taxis verts, blanc, gris, noir, rouge, bleu ; minibus blancs.
    let couleurs = [
        ([0.12, 0.55, 0.25], 22.0),
        ([0.92, 0.92, 0.90], 26.0),
        ([0.60, 0.61, 0.63], 16.0),
        ([0.08, 0.08, 0.09], 12.0),
        ([0.62, 0.10, 0.08], 8.0),
        ([0.12, 0.22, 0.48], 8.0),
        ([0.80, 0.68, 0.22], 8.0),
    ];
    let mats: Vec<_> = couleurs.iter().map(|(c, _)| peinture(&mut materials, *c)).collect();
    let tot: f32 = couleurs.iter().map(|(_, w)| w).sum();
    let vitres = materials.add(StandardMaterial { base_color: Color::srgb(0.06, 0.08, 0.10), perceptual_roughness: 0.1, ..default() });
    let pneus = materials.add(StandardMaterial { base_color: Color::srgb(0.03, 0.03, 0.03), perceptual_roughness: 0.9, ..default() });
    let phares = materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.9, 0.8), ..default() });
    let stops = materials.add(StandardMaterial { base_color: Color::srgb(0.5, 0.05, 0.03), ..default() });
    commands.insert_resource(Feux { phares: phares.clone(), stops: stops.clone(), vitres: vitres.clone(), pneus: pneus.clone() });

    let racine = commands.spawn((RacineTrafic, Transform::default(), Visibility::Hidden, Name::new("Circulation"))).id();
    // Modèles Blender si le GLB est livré (habillés par `habiller_vehicules`), sinon boîtes.
    if crate::fleet::asset_root().join(crate::props::FICHIER).is_file() {
        let vert = peinture(&mut materials, [0.10, 0.52, 0.24]);
        let blanc = mats[1].clone();
        for _ in 0..N_MAX {
            let t = type_vehicule(alea.f());
            let mut x = alea.f() * tot;
            let mut k = 0;
            while k < couleurs.len() - 1 && x > couleurs[k].1 {
                x -= couleurs[k].1;
                k += 1;
            }
            let (modele, peint, deco) = match t {
                "bus" | "minibus" => (t, blanc.clone(), vert.clone()),
                "taxi" => ("taxi", vert.clone(), blanc.clone()),
                "camion" => (t, mats[k].clone(), mats[2].clone()),
                _ => ("berline", mats[k].clone(), mats[k].clone()),
            };
            let v = commands
                .spawn((
                    Vehicule { voie: 0, s: 0.0, sens: 1.0, vitesse: 0.0, v_act: 0.0, demi_long: demi_longueur(modele), place: false },
                    Habillage { modele, peinture: peint, deco },
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            commands.entity(racine).add_child(v);
        }
        return;
    }
    for _ in 0..N_MAX {
        let r = alea.f();
        // 15 % de minibus / camionnettes, 5 % de camions, le reste en voitures.
        let (long, larg, haut, cabine) = if r < 0.05 {
            (8.5, 2.4, 3.0, false)
        } else if r < 0.20 {
            (5.2, 2.0, 2.2, false)
        } else {
            (4.3, 1.8, 0.75, true)
        };
        let mut x = alea.f() * tot;
        let mut k = 0;
        while k < couleurs.len() - 1 && x > couleurs[k].1 {
            x -= couleurs[k].1;
            k += 1;
        }
        let corps = if long > 6.0 { mats[1].clone() } else { mats[k].clone() };
        let v = commands
            .spawn((
                Vehicule { voie: 0, s: 0.0, sens: 1.0, vitesse: 0.0, v_act: 0.0, demi_long: long / 2.0, place: false },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|p| {
                let b = |c: Vec3, s: Vec3| Transform::from_translation(c).with_scale(s);
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(pneus.clone()), b(Vec3::new(0.0, 0.25, 0.0), Vec3::new(larg - 0.1, 0.5, long - 0.6)), NotShadowCaster));
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(corps.clone()), b(Vec3::new(0.0, 0.35 + haut / 2.0, 0.0), Vec3::new(larg, haut, long)), NotShadowCaster));
                if cabine {
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(vitres.clone()), b(Vec3::new(0.0, 1.38, 0.25), Vec3::new(larg - 0.2, 0.55, 2.1)), NotShadowCaster));
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(corps.clone()), b(Vec3::new(0.0, 1.68, 0.3), Vec3::new(larg - 0.25, 0.08, 1.8)), NotShadowCaster));
                }
                // Avant du modèle = −Z.
                for sx in [-1.0, 1.0] {
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(phares.clone()), b(Vec3::new(sx * (larg / 2.0 - 0.3), 0.75, -long / 2.0), Vec3::new(0.3, 0.15, 0.05)), NotShadowCaster));
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(stops.clone()), b(Vec3::new(sx * (larg / 2.0 - 0.3), 0.8, long / 2.0), Vec3::new(0.3, 0.15, 0.05)), NotShadowCaster));
                }
            })
            .id();
        commands.entity(racine).add_child(v);
    }
}

/// Distance (m) à la caméra en deçà de laquelle un véhicule n'apparaît ni ne
/// disparaît jamais (sauf au tout premier remplissage).
const HORS_DE_VUE: f32 = 180.0;

/// Place un véhicule sur une voie tirée au hasard près de `centre`, à plus de
/// `HORS_DE_VUE` m si `loin` (personne ne le voit apparaître).
fn placer(v: &mut Vehicule, reseau: &Reseau, alea: &mut Alea, centre: Vec2, loin: bool) -> bool {
    let r_min = if loin { HORS_DE_VUE / RAYON } else { 0.0 };
    for _ in 0..12 {
        let (r, a) = (RAYON * (r_min * r_min + (1.0 - r_min * r_min) * alea.f()).sqrt(), alea.f() * std::f32::consts::TAU);
        let p = centre + Vec2::new(a.cos(), a.sin()) * r;
        let Some(liste) = reseau.mailles.get(&cle_maille(p)) else { continue };
        let i = liste[(alea.f() * liste.len() as f32) as usize % liste.len()];
        let voie = &reseau.voies[i as usize];
        // Plus de trafic sur les grands axes ; aucun dans les ruelles de desserte.
        if voie.classe >= DESSERTE || alea.f() > [1.0, 0.85, 0.6, 0.35][voie.classe.min(3) as usize] {
            continue;
        }
        let s0 = alea.f() * voie.longueur();
        if loin && voie.point(s0).0.distance(centre) < HORS_DE_VUE {
            continue;
        }
        v.voie = i;
        v.s = s0;
        v.sens = if voie.sens_unique || alea.f() < 0.5 { 1.0 } else { -1.0 };
        v.vitesse = voie.vitesse() * (0.75 + 0.35 * alea.f());
        v.v_act = v.vitesse;
        v.place = true;
        return true;
    }
    false
}

/// Carrefour franchi entre les abscisses `s0` et `s1` de la voie `iv` (sens
/// `sens`) : la voiture y prend parfois une autre rue (toujours, si la sienne
/// s'arrête là). Renvoie (voie, abscisse, sens) de la rue prise, ou `None`
/// pour continuer tout droit.
fn carrefour_franchi(reseau: &Reseau, iv: u32, s0: f32, s1: f32, sens: f32, alea: &mut Alea) -> Option<(u32, f32, f32)> {
    let voie = &reseau.voies[iv as usize];
    let n = voie.pts.len();
    let (lo, hi) = if sens > 0.0 { (s0, s1) } else { (s1, s0) };
    let mut ks: Vec<usize> = (0..n).filter(|&k| voie.cum[k] > lo && voie.cum[k] <= hi).collect();
    if sens < 0.0 {
        ks.reverse();
    }
    for k in ks {
        let Some(liste) = reseau.carrefours.get(&cle_noeud(voie.pts[k])) else { continue };
        let entree = if sens > 0.0 { voie.pts[k] - voie.pts[k.saturating_sub(1)] } else { voie.pts[k] - voie.pts[(k + 1).min(n - 1)] };
        let entree = entree.normalize_or_zero();
        let mut choix: Vec<(u32, f32, f32)> = Vec::new();
        for &(j, kj) in liste {
            let w = &reseau.voies[j as usize];
            if j == iv || w.classe >= DESSERTE {
                continue;
            }
            let kj = kj as usize;
            let mut essai = |vers: usize, sj: f32| {
                let d = (w.pts[vers] - w.pts[kj]).normalize_or_zero();
                // Pas de demi-tour sur place.
                if d.dot(entree) > -0.7 {
                    choix.push((j, w.cum[kj], sj));
                }
            };
            if kj + 1 < w.pts.len() {
                essai(kj + 1, 1.0);
            }
            if kj > 0 && !w.sens_unique {
                essai(kj - 1, -1.0);
            }
        }
        if choix.is_empty() {
            continue;
        }
        let continue_possible = if sens > 0.0 { k + 1 < n } else { k > 0 };
        if continue_possible && alea.f() > 0.4 {
            continue;
        }
        return Some(choix[(alea.f() * choix.len() as f32) as usize % choix.len()]);
    }
    None
}

/// Décalage (m) vers la droite du sens de marche : on roule au milieu de sa
/// demi-chaussée (au milieu sur un sens unique ou un rond-point).
fn ecart_voie(voie: &Voie) -> f32 {
    if voie.sens_unique {
        0.0
    } else {
        voie.largeur / 4.0
    }
}

/// Fait avancer la circulation et la place à l'écran.
#[allow(clippy::too_many_arguments)]
pub(crate) fn maj_trafic(
    time: Res<Time>,
    clock: Res<GameClock>,
    reseau: Res<Reseau>,
    feux: Option<Res<Feux>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut alea: ResMut<Alea>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mut racine: Query<&mut Visibility, (With<RacineTrafic>, Without<Vehicule>)>,
    mut q: Query<(&mut Vehicule, &mut Transform, &mut Visibility)>,
    mut nuit_avant: Local<Option<bool>>,
    mut circulation: ResMut<Circulation>,
    joueur: Res<VoitureJoueur>,
    mut rempli: Local<bool>,
) {
    let (Ok(cam), Ok(mut vis_racine)) = (cam.get_single(), racine.get_single_mut()) else { return };
    let c = cam.translation();
    let centre = Vec2::new(c.x, -c.z);
    let hauteur = c.y - terrain_mesh_height(centre.y, centre.x);
    if hauteur > PLAFOND || reseau.voies.is_empty() {
        vis_racine.set_if_neq(Visibility::Hidden);
        circulation.0.clear();
        return;
    }
    vis_racine.set_if_neq(Visibility::Inherited);

    // Phares et feux arrière la nuit.
    let n = nuit(clock.hours);
    if *nuit_avant != Some(n) {
        *nuit_avant = Some(n);
        if let Some(f) = feux {
            if let Some(m) = materials.get_mut(&f.phares) {
                m.emissive = if n { LinearRgba::rgb(40.0, 38.0, 30.0) } else { LinearRgba::BLACK };
            }
            if let Some(m) = materials.get_mut(&f.stops) {
                m.emissive = if n { LinearRgba::rgb(12.0, 0.5, 0.2) } else { LinearRgba::BLACK };
            }
        }
    }

    let actifs = (N_MAX as f32 * densite(clock.hours)) as usize;
    let dt = time.delta_secs().min(0.1);

    // Où est chacun en début d'image (index spatial en mailles de 16 m) : on
    // freine derrière le véhicule qui nous précède, aux carrefours comme dans
    // la file ; jamais deux véhicules l'un dans l'autre.
    const CASE: f32 = 16.0;
    let case = |p: Vec2| ((p.x / CASE).floor() as i32, (p.y / CASE).floor() as i32);
    let etat: Vec<Option<(Vec2, Vec2, f32)>> = q
        .iter()
        .enumerate()
        .map(|(k, (v, _, _))| {
            (k < actifs && v.place).then(|| {
                let voie = &reseau.voies[v.voie as usize];
                let (p, d) = voie.point(v.s);
                let dir = d * v.sens;
                (p + Vec2::new(dir.y, -dir.x) * ecart_voie(voie), dir, v.demi_long)
            })
        })
        .collect();
    let mut grille: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, e) in etat.iter().enumerate() {
        if let Some((p, _, _)) = e {
            grille.entry(case(*p)).or_default().push(k);
        }
    }
    let obstacle_devant = |k: usize| -> Option<f32> {
        let (q, dq, lq) = etat[k]?;
        let c = case(q);
        let mut gap: Option<f32> = joueur.0.and_then(|(p, d, l)| devant(q, dq, lq, p, d, l));
        for x in c.0 - 1..=c.0 + 1 {
            for y in c.1 - 1..=c.1 + 1 {
                for &j in grille.get(&(x, y)).map(|l| l.as_slice()).unwrap_or(&[]) {
                    if j == k {
                        continue;
                    }
                    let (p, d, l) = etat[j].unwrap();
                    let Some(g) = devant(q, dq, lq, p, d, l) else { continue };
                    // Deux véhicules qui se barrent la route l'un l'autre
                    // (carrefour) : le plus petit numéro passe.
                    if j > k && devant(p, d, l, q, dq, lq).is_some() {
                        continue;
                    }
                    gap = Some(gap.map_or(g, |x: f32| x.min(g)));
                }
            }
        }
        gap
    };
    let gaps: Vec<Option<f32>> = (0..etat.len()).map(obstacle_devant).collect();
    circulation.0 = etat.iter().flatten().copied().collect();

    // Premier remplissage : partout ; ensuite, seulement hors de vue.
    let loin = *rempli;
    *rempli = true;
    let pres_camera = |v: &Vehicule| v.place && reseau.voies[v.voie as usize].point(v.s).0.distance(centre) < HORS_DE_VUE;
    for (k, (mut v, mut t, mut vis)) in q.iter_mut().enumerate() {
        // En trop (moins de circulation à cette heure) : retiré, mais pas sous
        // les yeux du joueur ; il finira sa route plus loin.
        if k >= actifs && !pres_camera(&v) {
            vis.set_if_neq(Visibility::Hidden);
            v.place = false;
            continue;
        }
        if !v.place && !placer(&mut v, &reseau, &mut alea, centre, loin) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        // Vitesse voulue : croisière, ou de quoi s'arrêter à `DISTANCE_ARRET`
        // derrière l'obstacle ; freinage franc, accélération douce.
        let voulue = match gaps.get(k).copied().flatten() {
            Some(g) => v.vitesse * ((g - DISTANCE_ARRET) / (DISTANCE_LIBRE - DISTANCE_ARRET)).clamp(0.0, 1.0),
            None => v.vitesse,
        };
        v.v_act = if voulue < v.v_act { (v.v_act - 9.0 * dt).max(voulue) } else { (v.v_act + 2.5 * dt).min(voulue) };
        // Avance ; à chaque carrefour franchi, tourne parfois dans une autre
        // rue ; au bout de la voie, enchaîne sur une voie voisine.
        let s_avant = v.s;
        v.s += v.v_act * v.sens * dt;
        if let Some((j, sj, sens)) = carrefour_franchi(&reseau, v.voie, s_avant, v.s, v.sens, &mut alea) {
            v.voie = j;
            v.s = sj + 0.01 * sens;
            v.sens = sens;
            v.vitesse = reseau.voies[j as usize].vitesse() * (0.75 + 0.35 * alea.f());
        }
        let l = reseau.voies[v.voie as usize].longueur();
        if v.s < 0.0 || v.s > l {
            let bout = if v.s > l { 1 } else { 0 };
            let voie = &reseau.voies[v.voie as usize];
            let p = if bout == 1 { *voie.pts.last().unwrap() } else { voie.pts[0] };
            let suites: Vec<_> = reseau
                .noeuds
                .get(&cle_noeud(p))
                .map(|l| {
                    l.iter()
                        .filter(|&&(i, e)| i != v.voie && !(reseau.voies[i as usize].sens_unique && e == 1) && reseau.voies[i as usize].classe < DESSERTE)
                        .copied()
                        .collect()
                })
                .unwrap_or_default();
            if suites.is_empty() {
                // Cul-de-sac : demi-tour (ou nouvelle place si sens unique,
                // hors de vue seulement : près du joueur, demi-tour aussi).
                if voie.sens_unique && !pres_camera(&v) {
                    v.place = false;
                    continue;
                }
                v.sens = -v.sens;
                v.s = v.s.clamp(0.0, l);
            } else {
                let (i, e) = suites[(alea.f() * suites.len() as f32) as usize % suites.len()];
                let nv = &reseau.voies[i as usize];
                v.voie = i;
                v.sens = if e == 0 { 1.0 } else { -1.0 };
                v.s = if e == 0 { 0.0 } else { nv.longueur() };
                v.vitesse = nv.vitesse() * (0.75 + 0.35 * alea.f());
            }
        }
        let voie = &reseau.voies[v.voie as usize];
        let (p, d) = voie.point(v.s);
        let dir = d * v.sens;
        if p.distance(centre) > RAYON * 1.1 {
            v.place = false;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        // On roule à droite : décalage vers la droite du sens de marche.
        let droite = Vec2::new(dir.y, -dir.x);
        let q = p + droite * ecart_voie(voie);
        // Sur la chaussée OSM (posée au-dessus du sol photo, cf. rues.rs).
        let h = crate::rues::hauteur_chaussee(q.y, q.x) + 0.01;
        t.translation = Vec3::new(q.x, h, -q.y);
        t.look_to(Vec3::new(dir.x, 0.0, -dir.y), Vec3::Y);
        vis.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_tourne_aux_carrefours() {
        let r = Reseau::default();
        assert!(r.carrefours.len() > 1000, "{}", r.carrefours.len());
        // Une rue à double sens traversée en son milieu par une autre rue où
        // l'on peut tourner (pas une desserte, qui n'est jamais prise) : en la
        // parcourant plusieurs fois, on tourne parfois, pas toujours.
        // Clés triées : le carrefour choisi est le même à chaque exécution
        // (l'ordre d'une HashMap change d'un lancement à l'autre).
        let mut cles: Vec<_> = r.carrefours.keys().copied().collect();
        cles.sort();
        let traversee = |&(i, k): &(u32, u32)| {
            let v = &r.voies[i as usize];
            k > 0 && (k as usize) + 1 < v.pts.len() && v.classe < DESSERTE && !v.sens_unique
        };
        let (cle, i, k) = cles
            .iter()
            .find_map(|c| {
                let liste = &r.carrefours[c];
                let &(i, k) = liste.iter().find(|e| traversee(e))?;
                let autre = liste.iter().any(|&(j, kj)| {
                    let w = &r.voies[j as usize];
                    j != i && w.classe < DESSERTE && w.pts.len() >= 2 && ((kj as usize) + 1 < w.pts.len() || !w.sens_unique)
                });
                autre.then_some((*c, i, k))
            })
            .unwrap();
        let s = r.voies[i as usize].cum[k as usize];
        let mut alea = Alea::default();
        let tours = (0..50).filter(|_| carrefour_franchi(&r, i, s - 1.0, s + 1.0, 1.0, &mut alea).is_some()).count();
        assert!(tours > 5 && tours < 45, "{tours} / 50 à {cle:?}");
    }

    #[test]
    fn reseau_de_brazzaville_lisible() {
        let voies = lire_routes(routes());
        assert!(voies.len() > 1000, "{}", voies.len());
        let km: f32 = voies.iter().map(|v| v.longueur()).sum::<f32>() / 1000.0;
        assert!(km > 500.0, "{km} km");
        // Des grands axes existent.
        assert!(voies.iter().any(|v| v.classe == 0));
    }

    #[test]
    fn noms_ronds_points_et_revetement() {
        let (voies, noms) = lire_reseau(routes());
        assert!(noms.len() > 300 && noms.iter().any(|n| n.starts_with("Avenue")), "{}", noms.len());
        assert!(voies.iter().filter(|v| v.nom != SANS_NOM).all(|v| (v.nom as usize) < noms.len()));
        // Ronds-points : toujours à sens unique ; les anneaux fermés tournent
        // dans le sens inverse des aiguilles d'une montre (on roule à droite).
        let giratoires: Vec<&Voie> = voies.iter().filter(|v| v.giratoire).collect();
        assert!(giratoires.len() > 20 && giratoires.iter().all(|v| v.sens_unique));
        for v in giratoires.iter().filter(|v| v.pts.len() > 3 && v.pts[0].distance(*v.pts.last().unwrap()) < 0.5) {
            let aire: f32 = v.pts.windows(2).map(|w| w[0].perp_dot(w[1])).sum();
            assert!(aire > 0.0, "{:?}", v.pts[0]);
        }
        // Goudron : presque tous les grands axes ; des rues de quartier en terre.
        let axes = voies.iter().filter(|v| v.classe == 0).count();
        assert!(voies.iter().filter(|v| v.classe == 0 && v.goudronnee).count() * 10 > axes * 9);
        assert!(voies.iter().any(|v| v.classe == 3 && !v.goudronnee));
    }

    #[test]
    fn aucune_voiture_sur_le_terrain_d_aviation() {
        let brut = lire_routes(routes());
        let voies = hors_aerodrome(lire_routes(routes()));
        // Les rues hors de l'aéroport restent : on ne perd que quelques km.
        let km = |v: &[Voie]| v.iter().map(|v| v.longueur()).sum::<f32>() / 1000.0;
        assert!(km(&voies) > 0.97 * km(&brut), "{} / {} km", km(&voies), km(&brut));
        for v in &voies {
            let mut s = 0.0;
            while s <= v.longueur() {
                let (p, _) = v.point(s);
                let (along, lat) = crate::aerodrome::ned_to_rwy(p.y, p.x);
                // (Sauf la rue de ceinture qui dessert l'aéroclub.)
                assert!(crate::aerodrome::airfield_distance(p.y, p.x) > 29.0 || crate::aeroclub::zone_acces(along, lat), "{p:?}");
                s += 5.0;
            }
        }
    }

    #[test]
    fn interpolation_le_long_d_une_voie() {
        let v = Voie::nouvelle(3, false, vec![Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)]);
        let (p, d) = v.point(15.0);
        assert!((p - Vec2::new(10.0, 5.0)).length() < 1e-4);
        assert!((d - Vec2::Y).length() < 1e-4);
        let (p, _) = v.point(99.0);
        assert!((p - Vec2::new(10.0, 10.0)).length() < 1e-4);
    }

    #[test]
    fn plus_de_trafic_aux_heures_de_pointe() {
        assert!(densite(8.0) > densite(13.0));
        assert!(densite(13.0) > densite(2.0));
        assert!(nuit(21.0) && !nuit(12.0));
    }
}
