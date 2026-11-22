//! Trajet du pilote, « façon GTA » : de chez lui (Poto-Poto) à l'aéroclub de
//! Maya-Maya avant le vol, et retour après.
//!
//! - **À pied** (troisième personne) : ZQSD / WASD ou flèches, Maj pour
//!   courir, clic droit maintenu + souris pour tourner la caméra.
//! - **En voiture** : sa berline garée dans sa rue ; mêmes touches (accélérer,
//!   freiner / reculer, tourner), Espace pour freiner fort.
//! - **E** : monter dans la voiture / en descendre, commencer la visite
//!   prévol devant l'avion, rentrer chez soi. **Tab** : sauter le trajet.
//! - **GPS** : itinéraire calculé sur les vraies rues (OpenStreetMap, A*),
//!   ruban au sol, distance restante et prochain virage ; recalcul si l'on
//!   s'écarte de la route.
//!
//! Aller : au début d'un vol de carrière (visite prévol prévue), l'avion est
//! garé devant l'aéroclub, moteur froid ; la visite commence quand le pilote
//! arrive à l'avion. Retour : avion arrêté devant l'aéroclub, moteur coupé,
//! **E** fait descendre le pilote, qui rentre chez lui (fin de journée).
//! Outils de dev : `ACADEMIE_TRAJET=aller|retour` lance le trajet au démarrage
//! du vol ; `ACADEMIE_SANS_TRAJET=1` le désactive.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::time::Duration;

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::camera::ChaseCam;
use crate::flight::{FlightInput, Sim};
use crate::pages::AppState;
use crate::trafic::Reseau;

pub(crate) struct TrajetPlugin;

impl Plugin for TrajetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Trajet>()
            .init_resource::<MursProches>()
            .add_systems(OnEnter(AppState::Flight), demarrer_au_vol)
            .add_systems(OnExit(AppState::Flight), arreter)
            .add_systems(
                Update,
                (piloter, poser, guider, retour_possible)
                    .chain()
                    .run_if(in_state(AppState::Flight)),
            )
            .add_systems(Update, camera_trajet.after(crate::camera::update_camera).run_if(in_state(AppState::Flight)))
            .add_systems(PostUpdate, masquer_tableau_de_bord.before(bevy::render::view::VisibilitySystems::VisibilityPropagate))
            .add_systems(Update, brancher_animations);
    }
}

/// Domicile du pilote : Poto-Poto, près de la Basilique Sainte-Anne.
const DOMICILE: (f64, f64) = (-4.2628, 15.2805);
/// Avion garé sur l'aire de trafic (goudron), à 15 m de son bord côté
/// aéroclub (repère piste : le long, latéral).
const AIRE_AVION: (f32, f32) = (-420.0, 590.0);
const MARCHE: f32 = 1.6;
const COURSE: f32 = 4.4;
const V_MAX: f32 = 22.0;
const V_MAX_HORS_ROUTE: f32 = 7.0;
/// Sur les pistes en terre (≈ 50 km/h).
const V_MAX_TERRE: f32 = 14.0;
const EMPATTEMENT: f32 = 2.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Phase {
    #[default]
    Inactif,
    APied,
    AuVolant,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sens {
    Aller,
    Retour,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Lieux {
    /// Porte de la maison, place de la voiture devant (et son cap).
    porte: Vec2,
    garage: (Vec2, f32),
    /// Parking de l'aéroclub (côté ville) et place de l'avion sur l'aire.
    parking: (Vec2, f32),
    avion: Vec2,
    /// Où le pilote monte et descend : côté gauche, juste derrière l'aile.
    porte_avion: Vec2,
}

/// Nez de l'avion garé (est, nord) : tourné vers la piste.
fn nez_gare() -> Vec2 {
    let (n, e) = crate::aerodrome::rwy_dir_to_ned(0.0, -1.0);
    Vec2::new(e, n)
}

/// Point de descente du pilote : 2,2 m à gauche de l'axe, 1,6 m derrière le
/// centre de gravité (hors de l'aile, devant la jambe du train).
fn sortie_avion(avion: Vec2, nez: Vec2) -> Vec2 {
    avion + nez.perp() * 2.2 - nez * 1.6
}

/// Point de l'itinéraire `l` m plus loin que la projection de `p` (autour du
/// point `progres`) : jamais en arrière, ne coupe pas les virages.
fn point_devant(route: &[Vec2], progres: usize, p: Vec2, l: f32) -> Vec2 {
    let n = route.len();
    let mut best = (f32::MAX, 0usize, route[0]);
    for i in progres.saturating_sub(2)..(progres + 2).min(n - 1) {
        let (a, b) = (route[i], route[i + 1]);
        let ab = b - a;
        let q = a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let d = q.distance(p);
        if d < best.0 {
            best = (d, i, q);
        }
    }
    let (_, mut i, mut pos) = best;
    let mut reste = l;
    while i + 1 < n {
        let seg = route[i + 1] - pos;
        let lg = seg.length();
        if reste <= lg {
            return pos + seg / lg.max(1e-6) * reste;
        }
        reste -= lg;
        i += 1;
        pos = route[i];
    }
    route[n - 1]
}

/// Cap (depuis le nord, sens horaire) pour regarder de `a` vers `b`.
fn cap_vers(a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    d.x.atan2(d.y)
}

#[derive(Resource, Default)]
pub(crate) struct Trajet {
    pub(crate) phase: Phase,
    sens: Option<Sens>,
    lieux: Option<Lieux>,
    pieton: Vec2,
    pieton_cap: f32,
    pieton_vitesse: f32,
    voiture: Vec2,
    voiture_cap: f32,
    voiture_vitesse: f32,
    braquage: f32,
    cam_lacet: f32,
    cam_site: f32,
    route: Vec<Vec2>,
    /// Voie de chaque tronçon de `route` (noms, ronds-points).
    route_voies: Vec<u32>,
    progres: usize,
    message: String,
    pieton_e: Option<Entity>,
    voiture_e: Option<Entity>,
    ruban_e: Option<Entity>,
    balise_e: Option<Entity>,
    texte_e: Option<Entity>,
    graphe: Option<Graphe>,
    /// L'avion a volé depuis l'aller (le retour ne se propose qu'après).
    vol_effectue: bool,
}

impl Trajet {
    pub(crate) fn actif(&self) -> bool {
        self.phase != Phase::Inactif
    }
}

/// Coordonnées (est, nord) → monde Bevy.
fn monde(p: Vec2, h: f32) -> Vec3 {
    Vec3::new(p.x, h, -p.y)
}

/// Direction (est, nord) d'un cap (radians, depuis le nord, sens horaire).
fn dir(cap: f32) -> Vec2 {
    Vec2::new(cap.sin(), cap.cos())
}

/// Hauteur du sol sous un point : chaussée OSM si l'on est sur une route,
/// sinon sol photo drapé.
fn sol(p: Vec2, reseau: &Reseau) -> (f32, bool) {
    if crate::aeroclub::sur_parking(p) {
        return (crate::rues::hauteur_chaussee(p.y, p.x) - 0.01, true);
    }
    if let Some((_, d, i, _)) = reseau.plus_proche(p, 12.0) {
        // Chaussée et trottoir.
        if d < reseau.voies[i as usize].largeur / 2.0 + 0.6 {
            return (crate::rues::hauteur_chaussee(p.y, p.x) + 0.01, true);
        }
    }
    (crate::world::terrain_mesh_height(p.y, p.x) + crate::hd::dessus_hd(p.y, p.x) + 0.02, false)
}

// ---------------------------------------------------------------------------
// Obstacles : maisons et avion garé (caméra, pilote et voiture)
// ---------------------------------------------------------------------------

/// Pavé tourné autour de la verticale (repère local : x droite, y haut, z arrière).
#[derive(Clone, Copy, Debug)]
struct Pave {
    centre: Vec3,
    rot: Quat,
    demi: Vec3,
}

impl Pave {
    fn local(&self, p: Vec3) -> Vec3 {
        self.rot.inverse() * (p - self.centre)
    }

    /// Fraction (0..1) du segment `a`→`b` où il entre dans le pavé grossi de
    /// `marge` ; `None` s'il ne le touche pas ou si `a` est déjà dedans.
    fn entree(&self, a: Vec3, b: Vec3, marge: f32) -> Option<f32> {
        let (o, d) = (self.local(a), self.rot.inverse() * (b - a));
        let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
        for k in 0..3 {
            let h = self.demi[k] + marge;
            if d[k].abs() < 1e-6 {
                if o[k].abs() > h {
                    return None;
                }
            } else {
                let (u, v) = ((-h - o[k]) / d[k], (h - o[k]) / d[k]);
                t0 = t0.max(u.min(v));
                t1 = t1.min(u.max(v));
                if t0 > t1 {
                    return None;
                }
            }
        }
        (t0 > 0.0).then_some(t0)
    }

    /// Le pavé barre-t-il le passage à hauteur d'homme ?
    fn au_sol(&self, sol: f32) -> bool {
        self.centre.y - self.demi.y < sol + 1.65 && self.centre.y + self.demi.y > sol + 0.1
    }
}

/// Volumes de l'avion (repère du modèle Blender : X droite, Y avant, Z haut,
/// origine au centre de gravité, roues à Z = −1,5) : centre, demi-côtés.
/// L'aile en premier (la caméra passe dessous quand le pilote y est).
const VOLUMES_AVION: [([f32; 3], [f32; 3]); 4] = [
    ([0.0, -0.28, 0.55], [5.6, 0.90, 0.25]),  // aile (intrados à 1,8 m du sol : profil NACA 2412)
    ([0.0, -1.15, -0.25], [0.6, 3.75, 0.75]), // fuselage, capot, hélice
    ([0.0, -4.55, -0.03], [1.75, 0.65, 0.12]), // plan fixe
    ([0.0, -4.45, 0.60], [0.15, 0.85, 0.65]), // dérive
];

fn paves_avion(s: &fdm::State) -> [Pave; 4] {
    let av = s.orientation * Vec3::X;
    let nez = Vec2::new(av.y, av.x).normalize_or(nez_gare());
    let rot = Quat::from_rotation_y((-nez.x).atan2(nez.y));
    let cg = monde(Vec2::new(s.position.y, s.position.x), -s.position.z);
    VOLUMES_AVION.map(|(c, d)| Pave { centre: cg + rot * Vec3::new(c[0], c[2], -c[1]), rot, demi: Vec3::new(d[0], d[2], d[1]) })
}

/// Maison `n` : emprise du modèle posé (relevé OSM tant qu'il n'est pas chargé).
fn pave_maison(v: &crate::maisons::MaisonsVille, n: u32) -> Pave {
    let m = v.maison(n);
    let (l, w) = v.empreinte(n).map_or((m.long / 2.0, m.large / 2.0), |e| (e.l, e.w_));
    Pave { centre: Vec3::new(m.est, m.base + m.hauteur / 2.0, -m.nord), rot: Quat::from_rotation_y(m.angle), demi: Vec3::new(l, m.hauteur / 2.0, w) }
}

/// Bâtiment de l'aéroclub.
fn pave_aeroclub() -> Pave {
    let (c, u, l, w, h) = crate::aeroclub::emprise();
    let sol = crate::world::terrain_height(c.y, c.x);
    Pave { centre: Vec3::new(c.x, sol + h / 2.0, -c.y), rot: Quat::from_rotation_y(u.y.atan2(u.x)), demi: Vec3::new(l, h / 2.0, w) }
}

/// À pied : le chemin vers `but` passe-t-il à travers le bâtiment de
/// l'aéroclub ? Alors on vise d'abord le coin (à 3 m) qui fait le plus court
/// détour.
fn contourner(p: Vec2, but: Vec2) -> Vec2 {
    let b = pave_aeroclub();
    // (Le pilote reste à 0,35 m des murs : il part toujours de l'extérieur de la marge.)
    let coupe = |a: Vec2, c: Vec2| b.entree(monde(a, b.centre.y), monde(c, b.centre.y), 0.3).is_some();
    if !coupe(p, but) {
        return but;
    }
    let mut meilleur = (f32::MAX, but);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let w = b.centre + b.rot * Vec3::new(sx * (b.demi.x + 3.0), 0.0, sz * (b.demi.z + 3.0));
        let c = Vec2::new(w.x, -w.z);
        if coupe(p, c) {
            continue;
        }
        let d = p.distance(c) + c.distance(but);
        if d < meilleur.0 {
            meilleur = (d, c);
        }
    }
    meilleur.1
}

/// Mur de clôture (ou portail) de `a` à `b`, de `bas` à `haut`.
fn pave_mur(p: &crate::murs::Piece, bas: f32, haut: f32) -> Pave {
    let (m, d) = ((p.a + p.b) / 2.0, p.b - p.a);
    Pave {
        centre: Vec3::new(m.x, (bas + haut) / 2.0, -m.y),
        rot: Quat::from_rotation_y(d.y.atan2(d.x)),
        demi: Vec3::new(d.length() / 2.0, (haut - bas) / 2.0, p.epais / 2.0),
    }
}

/// Murs de clôture déjà calculés, par maison (les mêmes que ceux affichés).
#[derive(Resource, Default)]
struct MursProches(HashMap<u32, Vec<Pave>>);

/// L'avion, les maisons et leurs clôtures proches de `p` (à ~`r` m).
fn obstacles(s: &fdm::State, maisons: Option<&crate::maisons::MaisonsVille>, reseau: &Reseau, murs: &mut MursProches, p: Vec2, r: f32) -> Vec<Pave> {
    let mut v = paves_avion(s).to_vec();
    v.push(pave_aeroclub());
    let Some(m) = maisons else { return v };
    for n in m.autour(p, r + 25.0) {
        v.push(pave_maison(m, n));
        if !m.pret() {
            continue;
        }
        let liste = murs.0.entry(n).or_insert_with(|| crate::murs::murs_de(m, reseau, n).iter().map(|(q, bas, haut)| pave_mur(q, *bas, *haut)).collect());
        v.extend(liste.iter().filter(|o| Vec2::new(o.centre.x, -o.centre.z).distance(p) < r + o.demi.x + 1.0));
    }
    v
}

/// Repousse hors des obstacles (à hauteur d'homme) un disque de rayon `r`.
/// Seulement au contact (pénétration < r + 0,8 m) : un disque déjà loin
/// dedans (emprise qui déborde sur la rue) n'est pas téléporté de l'autre côté.
fn repousser(mut p: Vec2, r: f32, sol: f32, obs: &[Pave]) -> Vec2 {
    for _ in 0..2 {
        for o in obs.iter().filter(|o| o.au_sol(sol)) {
            let l = o.local(monde(p, o.centre.y));
            let (px, pz) = (o.demi.x + r - l.x.abs(), o.demi.z + r - l.z.abs());
            if px <= 0.0 || pz <= 0.0 || px.min(pz) > r + 0.8 {
                continue;
            }
            let l = if px < pz { Vec3::new(l.x.signum() * (o.demi.x + r), 0.0, l.z) } else { Vec3::new(l.x, 0.0, l.z.signum() * (o.demi.z + r)) };
            let w = o.centre + o.rot * l;
            p = Vec2::new(w.x, -w.z);
        }
    }
    p
}

/// Caméra qui ne traverse ni l'aile, ni le fuselage, ni les murs : sous l'aile,
/// elle reste sous l'intrados ; ailleurs elle s'approche de la cible.
fn eviter(cible: Vec3, mut cam: Vec3, obs: &[Pave], dist_min: f32) -> Vec3 {
    let mut sous_aile = false;
    if let Some(aile) = obs.first() {
        let (a, b) = (aile.local(cible), aile.local(cam));
        let bas = -aile.demi.y;
        if a.y < bas && b.y > bas - 0.15 {
            let x = a.lerp(b, ((bas - a.y) / (b.y - a.y)).clamp(0.0, 1.0));
            if x.x.abs() < aile.demi.x + 0.3 && x.z.abs() < aile.demi.z + 0.3 {
                cam.y -= b.y - (bas - 0.15);
                sous_aile = true;
            }
        }
    }
    // (Redescendue sous l'aile, la caméra n'a plus à s'en écarter.)
    let t = obs.iter().skip(sous_aile as usize).filter_map(|o| o.entree(cible, cam, 0.25)).fold(1.0_f32, f32::min);
    if t < 1.0 {
        let l = cam.distance(cible).max(1e-3);
        cam = cible + (cam - cible) * (t - 0.2 / l).max(dist_min / l).min(1.0);
    }
    cam
}

// ---------------------------------------------------------------------------
// Lieux et itinéraire
// ---------------------------------------------------------------------------
fn calculer_lieux(maisons: &crate::maisons::MaisonsVille, reseau: &Reseau) -> Option<Lieux> {
    let (n, e) = crate::region::geo_to_local(DOMICILE.0, DOMICILE.1);
    let cible = Vec2::new(e, n);
    // Une vraie maison du relevé OSM, au bord d'une rue de quartier.
    let mut meilleure: Option<(f32, Vec2, Vec2, Vec2)> = None;
    for k in maisons.autour(cible, 350.0) {
        let m = maisons.maison(k);
        if m.immeuble {
            continue;
        }
        let c = Vec2::new(m.est, m.nord);
        let Some((q, d, classe, sens)) = reseau.voie_proche(c, 30.0) else { continue };
        if classe < 2 || d < 6.0 {
            continue;
        }
        let score = c.distance(cible) + d * 3.0;
        if meilleure.is_none_or(|b| score < b.0) {
            meilleure = Some((score, c, q, sens));
        }
    }
    let (_, maison, rue, sens) = meilleure?;
    let vers_rue = (rue - maison).normalize_or(Vec2::X);
    // Porte sur le trottoir devant le portail ; voiture dans la rue, côté maison.
    let porte = rue - vers_rue * 3.5;
    let garage = rue - vers_rue * 1.2;
    // Parking juste derrière l'aéroclub (côté ville) : le GPS suit les rues
    // jusqu'au bout, puis guide sur les derniers mètres.
    let ned = |a: f32, l: f32| {
        let (n, e) = crate::aerodrome::rwy_to_ned(a, l);
        Vec2::new(e, n)
    };
    let (parking, nez_voiture) = crate::aeroclub::place_voiture();
    Some(Lieux {
        porte,
        garage: (garage, pdir_vers_cap(sens)),
        parking: (parking, pdir_vers_cap(nez_voiture)),
        avion: ned(AIRE_AVION.0, AIRE_AVION.1),
        porte_avion: sortie_avion(ned(AIRE_AVION.0, AIRE_AVION.1), nez_gare()),
    })
}

fn pdir_vers_cap(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

/// Graphe routier : sommets = points des voies OSM (fusionnés au demi-mètre :
/// les rues se croisent sur des points communs), arêtes le long des voies.
/// Pas de voie (départ et arrivée hors des rues).
const SANS_VOIE: u32 = u32::MAX;

/// Itinéraire : points, et pour chaque tronçon `pts[i]` → `pts[i + 1]` la
/// voie suivie (`SANS_VOIE` hors des rues).
#[derive(Default, Clone, Debug)]
pub(crate) struct Itineraire {
    pub(crate) pts: Vec<Vec2>,
    pub(crate) voies: Vec<u32>,
}

impl Itineraire {
    /// Ajoute un point, atteint par la voie `voie` (points confondus ignorés).
    fn ajouter(&mut self, p: Vec2, voie: u32) {
        if self.pts.last().is_some_and(|l| l.distance(p) <= 0.5) {
            return;
        }
        if !self.pts.is_empty() {
            self.voies.push(voie);
        }
        self.pts.push(p);
    }
}

#[derive(Clone, Copy, Debug)]
struct Arete {
    vers: u32,
    cout: f32,
    voie: u32,
    /// Dans le sens de circulation (faux : contresens d'un sens unique).
    permis: bool,
}

pub(crate) struct Graphe {
    pos: Vec<Vec2>,
    adj: Vec<Vec<Arete>>,
    index: HashMap<(i32, i32), u32>,
}

/// Points de voie confondus au demi-mètre près : même carrefour.
fn cle_noeud(p: Vec2) -> (i32, i32) {
    ((p.x * 2.0).round() as i32, (p.y * 2.0).round() as i32)
}

fn graphe(reseau: &Reseau) -> Graphe {
    let mut g = Graphe { pos: Vec::new(), adj: Vec::new(), index: HashMap::new() };
    for (iv, v) in reseau.voies.iter().enumerate() {
        // Préférence pour les grands axes et le goudron (les pistes en terre
        // sont lentes) ; contresens fortement pénalisé, quasi interdit dans
        // un rond-point.
        let f = [1.0, 1.05, 1.15, 1.35, 1.8][v.classe.min(4) as usize] * if v.goudronnee { 1.0 } else { 1.3 };
        let contre = if v.giratoire { 40.0 } else if v.sens_unique() { 6.0 } else { 1.0 };
        let ids: Vec<u32> = v.pts.iter().map(|&p| g.noeud_ou_nouveau(p)).collect();
        for w in ids.windows(2) {
            let l = g.pos[w[0] as usize].distance(g.pos[w[1] as usize]) * f;
            g.adj[w[0] as usize].push(Arete { vers: w[1], cout: l, voie: iv as u32, permis: true });
            g.adj[w[1] as usize].push(Arete { vers: w[0], cout: l * contre, voie: iv as u32, permis: !v.sens_unique() });
        }
    }
    g
}

impl Graphe {
    fn noeud_ou_nouveau(&mut self, p: Vec2) -> u32 {
        let (pos, adj) = (&mut self.pos, &mut self.adj);
        *self.index.entry(cle_noeud(p)).or_insert_with(|| {
            pos.push(p);
            adj.push(Vec::new());
            (pos.len() - 1) as u32
        })
    }

    /// Carrefour (nœud du graphe) exactement en `p`.
    fn noeud(&self, p: Vec2) -> Option<u32> {
        self.index.get(&cle_noeud(p)).copied().filter(|&i| self.pos[i as usize].distance(p) < 0.01)
    }

    /// En `p` (sur un rond-point), une rue part-elle de l'anneau dans le bon sens ?
    fn sortie_possible(&self, p: Vec2, giratoire: impl Fn(u32) -> bool) -> bool {
        self.noeud(p).is_some_and(|n| self.adj[n as usize].iter().any(|a| a.permis && !giratoire(a.voie)))
    }

    /// Tronçon le plus proche de `p` : ses deux bouts, le point projeté et sa voie.
    fn arete_proche(&self, p: Vec2) -> (u32, u32, Vec2, u32) {
        let mut best = (f32::MAX, 0u32, 0u32, p, SANS_VOIE);
        for (i, a) in self.pos.iter().enumerate() {
            for e in &self.adj[i] {
                if (e.vers as usize) < i {
                    continue;
                }
                let b = self.pos[e.vers as usize];
                let ab = b - *a;
                let t = ((p - *a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let q = *a + ab * t;
                let d = q.distance_squared(p);
                if d < best.0 {
                    best = (d, i as u32, e.vers, q, e.voie);
                }
            }
        }
        (best.1, best.2, best.3, best.4)
    }

    /// Plus court chemin (A*) entre deux points quelconques.
    pub(crate) fn itineraire(&self, a: Vec2, b: Vec2) -> Itineraire {
        #[derive(PartialEq)]
        struct N(f32, u32);
        impl Eq for N {}
        impl PartialOrd for N {
            fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
                Some(self.cmp(o))
            }
        }
        impl Ord for N {
            fn cmp(&self, o: &Self) -> Ordering {
                o.0.total_cmp(&self.0)
            }
        }
        // Départ et arrivée sur le tronçon le plus proche (dans un sens ou
        // dans l'autre), pas au carrefour le plus proche : on ne fait pas
        // demi-tour pour aller chercher un carrefour derrière soi.
        let (s0, s1, qa, va) = self.arete_proche(a);
        let (t0, t1, qb, vb) = self.arete_proche(b);
        let mut it = Itineraire::default();
        it.ajouter(a, SANS_VOIE);
        it.ajouter(qa, SANS_VOIE);
        if (s0, s1) == (t0, t1) {
            it.ajouter(qb, va);
            it.ajouter(b, SANS_VOIE);
            return it;
        }
        let n = self.pos.len();
        let (mut g, mut prec, mut par) = (vec![f32::MAX; n], vec![u32::MAX; n], vec![SANS_VOIE; n]);
        let mut file = BinaryHeap::new();
        for s in [s0, s1] {
            g[s as usize] = qa.distance(self.pos[s as usize]);
            par[s as usize] = va;
            file.push(N(g[s as usize] + self.pos[s as usize].distance(qb), s));
        }
        let mut meilleur = (f32::MAX, u32::MAX);
        while let Some(N(f, u)) = file.pop() {
            if f >= meilleur.0 {
                break;
            }
            let gu = g[u as usize];
            if u == t0 || u == t1 {
                let total = gu + self.pos[u as usize].distance(qb);
                if total < meilleur.0 {
                    meilleur = (total, u);
                }
            }
            for e in &self.adj[u as usize] {
                let nv = gu + e.cout;
                if nv < g[e.vers as usize] {
                    g[e.vers as usize] = nv;
                    prec[e.vers as usize] = u;
                    par[e.vers as usize] = e.voie;
                    file.push(N(nv + self.pos[e.vers as usize].distance(qb), e.vers));
                }
            }
        }
        if meilleur.1 == u32::MAX {
            return Itineraire { pts: vec![a, b], voies: vec![SANS_VOIE] };
        }
        let mut noeuds = Vec::new();
        let mut u = meilleur.1;
        while u != u32::MAX {
            noeuds.push((self.pos[u as usize], par[u as usize]));
            u = prec[u as usize];
        }
        for (p, voie) in noeuds.into_iter().rev() {
            it.ajouter(p, voie);
        }
        it.ajouter(qb, vb);
        it.ajouter(b, SANS_VOIE);
        it
    }
}

/// « 1re », « 2e »…
fn ordinal(n: usize) -> String {
    if n == 1 { "1re".into() } else { format!("{n}e") }
}

/// Nom de rue précédé de son article : « l'avenue de la Paix », « la rue
/// Mbaka », « le boulevard … » (sinon le nom tel quel, ex. « RN1 »).
fn avec_article(nom: &str) -> String {
    let premier = nom.split_whitespace().next().unwrap_or("");
    let reste = &nom[premier.len()..];
    let m = premier.to_lowercase();
    let article = match m.as_str() {
        "avenue" | "allée" | "impasse" | "esplanade" => "l'",
        "rue" | "route" | "place" | "corniche" | "promenade" | "voie" => "la ",
        "boulevard" | "pont" | "chemin" | "rond-point" | "quai" => "le ",
        _ => return nom.to_string(),
    };
    format!("{article}{m}{reste}")
}

/// Prochaine consigne du GPS dans les 600 m : (distance, texte). Un
/// rond-point donne le numéro de la sortie (comptée sur l'anneau, dans le
/// sens giratoire) ; un changement de direction de plus de 35°, le côté et
/// la rue prise. `anneau(i)` : le tronçon i est sur un rond-point ;
/// `nom(i)` : nom de sa rue ; `sortie(p)` : une rue quitte l'anneau en `p`.
fn consigne<'a>(
    route: &[Vec2],
    i0: usize,
    p: Vec2,
    anneau: impl Fn(usize) -> bool,
    nom: impl Fn(usize) -> Option<&'a str>,
    sortie: impl Fn(Vec2) -> bool,
) -> Option<(f32, String)> {
    // Sorties de l'anneau, du point i + 1 jusqu'à celle de l'itinéraire
    // (comprise) : (nombre, tronçon de sortie).
    let sorties = |i: usize| {
        let (mut n, mut j) = (0, i + 1);
        while j < route.len() {
            if sortie(route[j]) {
                n += 1;
            }
            if !anneau(j) {
                break;
            }
            j += 1;
        }
        (n.max(1), j)
    };
    let vers = |j: usize| nom(j).map(|nm| format!(" ({nm})")).unwrap_or_default();
    // Déjà sur l'anneau : les sorties qui restent.
    if anneau(i0) {
        let (n, j) = sorties(i0);
        let quelle = if n == 1 { "prochaine".to_string() } else { ordinal(n) };
        return Some((0.0, format!("prenez la {quelle} sortie{}", vers(j))));
    }
    let mut d = route.get(i0 + 1)?.distance(p);
    for i in i0 + 1..route.len().saturating_sub(1) {
        if anneau(i) && !anneau(i - 1) {
            let (n, j) = sorties(i);
            return Some((d, format!("au rond-point, prenez la {} sortie{}", ordinal(n), vers(j))));
        }
        // (Le premier tronçon relie la voiture à la rue : pas un virage.)
        if !anneau(i) && i >= 2 {
            let a = (route[i] - route[i - 1]).normalize_or_zero();
            let b = (route[i + 1] - route[i]).normalize_or_zero();
            let angle = a.perp_dot(b).atan2(a.dot(b));
            if angle.abs() > 35f32.to_radians() && route[i].distance(route[i + 1]) > 4.0 {
                let mut t = format!("tournez à {}", if angle > 0.0 { "gauche" } else { "droite" });
                if let Some(nm) = nom(i).filter(|nm| Some(*nm) != nom(i - 1)) {
                    t += &format!(" sur {}", avec_article(nm));
                }
                return Some((d, t));
            }
        }
        d += route[i].distance(route[i + 1]);
        if d > 600.0 {
            break;
        }
    }
    None
}

/// Tronçon de l'itinéraire sous `p`, autour du point `progres`.
fn troncon_courant(route: &[Vec2], progres: usize, p: Vec2) -> usize {
    let n = route.len();
    if n < 2 {
        return 0;
    }
    (progres.saturating_sub(1)..(progres + 1).min(n - 1))
        .min_by(|&i, &j| distance_route(&route[i..i + 2], p).total_cmp(&distance_route(&route[j..j + 2], p)))
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Démarrage / arrêt
// ---------------------------------------------------------------------------
#[derive(Component)]
struct Pieton;

#[derive(Component)]
struct VoitureJoueur;

#[derive(Component)]
struct RubanGps;

#[derive(Component)]
struct BaliseBut;

#[derive(Component)]
struct TexteGps;

#[derive(Resource)]
struct AnimsPilote {
    graphe: Handle<AnimationGraph>,
    repos: AnimationNodeIndex,
    marche: AnimationNodeIndex,
    course: AnimationNodeIndex,
}

#[allow(clippy::too_many_arguments)]
fn demarrer_au_vol(
    mut commands: Commands,
    mut t: ResMut<Trajet>,
    mut prevol: ResMut<crate::prevol::Prevol>,
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
    maisons: Option<Res<crate::maisons::MaisonsVille>>,
    reseau: Res<Reseau>,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut av: ResMut<crate::instruments::Avionique>,
    career: Res<crate::career::Career>,
) {
    // Retour de pause : le trajet (ou le vol) reprend où il en était.
    if std::env::var("ACADEMIE_SANS_TRAJET").is_ok() || t.sens.is_some() {
        return;
    }
    let dev = std::env::var("ACADEMIE_TRAJET").ok();
    // Le trajet en ville est mis de côté (demande du 2026-11-20 : on garde le
    // vol). Il ne se lance plus qu'avec `ACADEMIE_TRAJET=aller|retour`.
    let sens = match dev.as_deref() {
        Some("retour") => Sens::Retour,
        Some(_) => Sens::Aller,
        None => return,
    };
    // (Démarrage direct en vol : le relevé n'est pas encore chargé, on le lit.)
    let lieux = match &maisons {
        Some(m) => calculer_lieux(m, &reseau),
        None => calculer_lieux(&crate::maisons::MaisonsVille::depuis_fichier(), &reseau),
    };
    let Some(lieux) = lieux else {
        warn!("trajet : domicile ou parking introuvable");
        return;
    };
    if t.graphe.is_none() {
        let debut = std::time::Instant::now();
        t.graphe = Some(graphe(&reseau));
        info!("trajet : graphe routier en {:?}", debut.elapsed());
    }
    // Avion garé devant l'aéroclub, nez vers la piste, moteur froid.
    garer_avion(&mut sim.0, lieux.avion);
    input.cockpit_view = false;
    input.satellite_view = false;
    if sens == Sens::Aller {
        // La visite commencera à l'arrivée à l'avion.
        if dev.is_some() {
            crate::prevol::preparer_visite(&mut prevol, &mut sim.0, &mut input, &mut av);
        }
        prevol.actif = false;
    }
    if t.voiture_e.is_none() {
        // Pilote choisi dans les Paramètres (homme ou femme).
        let pilote = crate::pilotes::modele(career.pilote_femme);
        let (graph, n) = AnimationGraph::from_clips([
            assets.load(GltfAssetLabel::Animation(pilote.repos).from_asset(pilote.chemin.clone())),
            assets.load(GltfAssetLabel::Animation(pilote.marche).from_asset(pilote.chemin.clone())),
            assets.load(GltfAssetLabel::Animation(pilote.course).from_asset(pilote.chemin.clone())),
        ]);
        commands.insert_resource(AnimsPilote { graphe: graphs.add(graph), repos: n[0], marche: n[1], course: n[2] });
        // Berline du pilote (modèle Blender des véhicules de la ville), bleu nuit.
        let peinture = materials.add(StandardMaterial { base_color: Color::srgb(0.05, 0.10, 0.22), metallic: 0.6, perceptual_roughness: 0.3, ..default() });
        let deco = materials.add(StandardMaterial { base_color: Color::srgb(0.75, 0.76, 0.78), metallic: 0.9, perceptual_roughness: 0.25, ..default() });
        let v = commands.spawn((Transform::default(), Visibility::default(), VoitureJoueur, crate::trafic::habillage("berline", peinture, deco), Name::new("Voiture du pilote"))).id();
        t.voiture_e = Some(v);
        let p = commands
            .spawn((
                SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(pilote.chemin.clone()))),
                Transform::from_scale(Vec3::splat(pilote.echelle)),
                Visibility::default(),
                Pieton,
                Name::new("Pilote"),
            ))
            .id();
        t.pieton_e = Some(p);
        let ruban = materials.add(StandardMaterial {
            base_color: Color::srgba(0.15, 0.85, 1.0, 0.55),
            emissive: LinearRgba::rgb(0.1, 0.9, 1.4),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        let r = commands.spawn((Mesh3d(meshes.add(maillage_ruban(&[Vec2::ZERO, Vec2::new(0.01, 0.0)], &reseau))), MeshMaterial3d(ruban.clone()), NotShadowCaster, RubanGps, Visibility::Hidden,
            // Le maillage est remplacé à chaque itinéraire : sa boîte englobante
            // (calculée une fois) ne suivrait pas, le ruban serait jugé hors champ.
            bevy::render::view::NoFrustumCulling)).id();
        t.ruban_e = Some(r);
        let b = commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.9, 0.08))), MeshMaterial3d(ruban), NotShadowCaster, BaliseBut, Transform::default())).id();
        t.balise_e = Some(b);
        let txt = commands
            .spawn((
                Node { position_type: PositionType::Absolute, top: Val::Px(70.0), left: Val::Percent(30.0), width: Val::Percent(40.0), justify_content: JustifyContent::Center, padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)), ..default() },
                BackgroundColor(Color::srgba(0.02, 0.05, 0.12, 0.72)),
                BorderRadius::all(Val::Px(12.0)),
                Text::new(""),
                TextFont { font_size: 18.0, ..default() },
                TextColor(Color::srgb(0.93, 0.96, 1.0)),
                TextLayout::new_with_justify(JustifyText::Center),
                TexteGps,
            ))
            .id();
        t.texte_e = Some(txt);
    }
    t.lieux = Some(lieux);
    t.sens = Some(sens);
    match sens {
        Sens::Aller => {
            t.pieton = lieux.porte;
            t.voiture = lieux.garage.0;
            t.voiture_cap = lieux.garage.1;
            // Voiture garée dans le sens du départ.
            if let Some(g) = &t.graphe {
                let r = g.itineraire(lieux.garage.0, lieux.parking.0);
                if let Some(q) = r.pts.iter().find(|q| q.distance(lieux.garage.0) > 4.0) {
                    t.voiture_cap = cap_vers(lieux.garage.0, *q);
                }
            }
        }
        Sens::Retour => {
            t.pieton = lieux.porte_avion;
            t.voiture = lieux.parking.0;
            t.voiture_cap = lieux.parking.1;
        }
    }
    // Outil de dev (captures) : `ACADEMIE_TRAJET_ETAPE=parking` commence
    // l'aller à pied, voiture garée au parking de l'aéroclub.
    if sens == Sens::Aller && std::env::var("ACADEMIE_TRAJET_ETAPE").as_deref() == Ok("parking") {
        t.voiture = lieux.parking.0;
        t.voiture_cap = lieux.parking.1;
        t.pieton = lieux.parking.0 + dir(lieux.parking.1).perp() * 1.6;
    }
    t.voiture_vitesse = 0.0;
    // Le pilote regarde vers la voiture. Devant la maison, la caméra regarde
    // le long de la rue (derrière lui, il y a le mur) ; à l'aéroport, elle
    // est derrière lui.
    t.pieton_cap = cap_vers(t.pieton, t.voiture);
    t.cam_lacet = if sens == Sens::Aller { t.voiture_cap } else { t.pieton_cap };
    t.cam_site = -0.22;
    t.route.clear();
    t.route_voies.clear();
    t.vol_effectue = false;
    t.phase = Phase::APied;
    info!("trajet {:?} : domicile {:?}, parking {:?}", sens, lieux.porte, lieux.parking.0);
}

/// Avion arrêté sur l'aire devant l'aéroclub, nez vers la piste.
fn garer_avion(sim: &mut fdm::Simulation, p: Vec2) {
    let mut s = fdm::State::on_ground();
    s.position.x = p.y;
    s.position.y = p.x;
    s.position.z -= crate::world::field_elev();
    let nez = nez_gare();
    s.orientation = Quat::from_rotation_z(nez.x.atan2(nez.y));
    sim.state = s;
}

fn arreter(mut commands: Commands, etat: Res<State<AppState>>, mut t: ResMut<Trajet>, mut texte: Query<&mut Visibility, With<TexteGps>>) {
    if *etat.get() == AppState::Pause {
        for mut v in &mut texte {
            *v = Visibility::Hidden;
        }
        return;
    }
    for e in [t.pieton_e.take(), t.voiture_e.take(), t.ruban_e.take(), t.balise_e.take(), t.texte_e.take()].into_iter().flatten() {
        commands.entity(e).despawn_recursive();
    }
    t.phase = Phase::Inactif;
    t.sens = None;
}

// ---------------------------------------------------------------------------
// Commandes
// ---------------------------------------------------------------------------
#[allow(clippy::too_many_arguments)]
fn piloter(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    souris: Res<ButtonInput<MouseButton>>,
    mouvement: Res<AccumulatedMouseMotion>,
    reseau: Res<Reseau>,
    mut t: ResMut<Trajet>,
    mut prevol: ResMut<crate::prevol::Prevol>,
    mut next: ResMut<NextState<AppState>>,
    sim: Res<Sim>,
    maisons: Option<Res<crate::maisons::MaisonsVille>>,
    mut murs: ResMut<MursProches>,
    (circulation, mut joueur, mats): (Res<crate::trafic::Circulation>, ResMut<crate::trafic::VoitureJoueur>, Option<Res<crate::eclairage::PiedsLampadaires>>),
) {
    if !t.actif() {
        joueur.0 = None;
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let k = |c: &[KeyCode]| c.iter().any(|x| keys.pressed(*x));
    let mut avant = k(&[KeyCode::KeyW, KeyCode::ArrowUp]) as i32 as f32;
    let mut arriere = k(&[KeyCode::KeyS, KeyCode::ArrowDown]) as i32 as f32;
    let mut gauche = k(&[KeyCode::KeyA, KeyCode::ArrowLeft]) as i32 as f32;
    let mut droite = k(&[KeyCode::KeyD, KeyCode::ArrowRight]) as i32 as f32;
    // Outil de dev (captures) : `ACADEMIE_TRAJET_AUTO=1` marche et conduit seul.
    let auto = std::env::var("ACADEMIE_TRAJET_AUTO").is_ok();
    let mut e_auto = false;
    if auto {
        if let Some(b) = but_actuel(&t) {
            match t.phase {
                Phase::APied => {
                    t.cam_lacet = (b - t.pieton).x.atan2((b - t.pieton).y);
                    avant = if t.pieton.distance(b) > 1.0 { 1.0 } else { 0.0 };
                }
                Phase::AuVolant => {
                    // Point visé à 6-12 m devant, le long de l'itinéraire.
                    let devant = 6.0 + t.voiture_vitesse.max(0.0) * 0.5;
                    let mut vise = if t.route.len() > 1 { point_devant(&t.route, t.progres, t.voiture, devant) } else { b };
                    // On roule à droite : au milieu de sa demi-chaussée sur une rue
                    // à double sens (l'itinéraire suit l'axe de la rue).
                    if t.route.len() > 1 {
                        let i = troncon_courant(&t.route, t.progres, t.voiture);
                        if let Some(v) = t.route_voies.get(i).and_then(|&iv| reseau.voies.get(iv as usize)) {
                            if !v.sens_unique() && !v.giratoire {
                                let avant_vise = point_devant(&t.route, t.progres, t.voiture, (devant - 1.5).max(0.5));
                                let dir = (vise - avant_vise).normalize_or_zero();
                                vise += Vec2::new(dir.y, -dir.x) * v.largeur / 4.0;
                            }
                        }
                    }
                    let d = vise - t.voiture;
                    let ecart = (d.x.atan2(d.y) - t.voiture_cap + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    let pres = t.voiture.distance(b) < 18.0;
                    let v_voulue = if pres { 0.0 } else if ecart.abs() > 0.5 { 5.0 } else { 11.0 };
                    avant = (t.voiture_vitesse < v_voulue) as i32 as f32;
                    arriere = (t.voiture_vitesse > v_voulue + 2.0) as i32 as f32;
                    droite = (ecart * 2.5).clamp(0.0, 1.0);
                    gauche = (-ecart * 2.5).clamp(0.0, 1.0);
                }
                Phase::Inactif => {}
            }
        }
        let loin = t.phase == Phase::AuVolant && but_actuel(&t).is_some_and(|b| t.voiture.distance(b) > 20.0);
        // (À pied, voiture garée à destination : on ne remonte pas dedans.)
        let garee = t.lieux.zip(t.sens).is_some_and(|(l, s)| t.voiture.distance(if s == Sens::Aller { l.parking.0 } else { l.garage.0 }) < 30.0);
        let remonter = t.phase == Phase::APied && t.message.contains("voiture") && garee;
        e_auto = t.message.starts_with("E :") && !loin && !remonter;
    }
    if souris.pressed(MouseButton::Right) {
        t.cam_lacet += mouvement.delta.x * 0.004;
        t.cam_site = (t.cam_site - mouvement.delta.y * 0.003).clamp(-1.0, 0.35);
    }
    let Some(lieux) = t.lieux else { return };
    let sens = t.sens.unwrap_or(Sens::Aller);
    let e = keys.just_pressed(KeyCode::KeyE) || e_auto;
    // Tab : sauter le trajet.
    if keys.just_pressed(KeyCode::Tab) {
        match sens {
            Sens::Aller => {
                t.phase = Phase::Inactif;
                prevol.actif = true;
            }
            Sens::Retour => next.set(AppState::MainMenu),
        }
        return;
    }
    match t.phase {
        Phase::APied => {
            let course = k(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]) || auto;
            let f = dir(t.cam_lacet);
            let r = Vec2::new(f.y, -f.x);
            let m = f * (avant - arriere) + r * (droite - gauche);
            let v = if m.length() > 0.1 { if course { COURSE } else { MARCHE } } else { 0.0 };
            if v > 0.0 {
                let m = m.normalize();
                let cible = m.x.atan2(m.y);
                let d = (cible - t.pieton_cap + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                t.pieton_cap += d * (1.0 - (-10.0 * dt).exp());
                t.pieton = t.pieton + m * v * dt;
            }
            t.pieton_vitesse = v;
            let pres_voiture = t.pieton.distance(t.voiture) < 3.2;
            let but = match sens {
                Sens::Aller if t.voiture.distance(lieux.parking.0) < 30.0 => Some(lieux.porte_avion),
                Sens::Retour if t.voiture.distance(lieux.garage.0) < 30.0 => Some(lieux.porte),
                _ => None,
            };
            let au_but = but.is_some_and(|b| t.pieton.distance(b) < if sens == Sens::Aller { 3.5 } else { 2.5 });
            t.message = if au_but {
                match sens {
                    Sens::Aller => "E : commencer la visite prévol".into(),
                    Sens::Retour => "E : rentrer à la maison".into(),
                }
            } else if pres_voiture {
                "E : monter dans la voiture".into()
            } else {
                String::new()
            };
            if e && au_but {
                match sens {
                    Sens::Aller => {
                        t.phase = Phase::Inactif;
                        prevol.actif = true;
                    }
                    Sens::Retour => next.set(AppState::MainMenu),
                }
            } else if e && pres_voiture {
                t.phase = Phase::AuVolant;
                t.cam_lacet = t.voiture_cap;
            }
        }
        Phase::AuVolant => {
            let (_, sur_route) = sol(t.voiture, &reseau);
            // Sur les pistes en terre (rues de quartier), on roule moins vite.
            let terre = reseau.plus_proche(t.voiture, 8.0).is_some_and(|(_, _, i, _)| !reseau.voies[i as usize].goudronnee);
            let v_max = if !sur_route { V_MAX_HORS_ROUTE } else if terre { V_MAX_TERRE } else { V_MAX };
            let mut v = t.voiture_vitesse;
            let frein = k(&[KeyCode::Space]);
            let mut a = 0.0;
            if avant > 0.0 {
                a = if v < -0.3 { 9.0 } else { 3.4 * (1.0 - (v / v_max).clamp(0.0, 1.0)) };
            }
            if arriere > 0.0 {
                a = if v > 0.3 { -9.0 } else { -2.2 * (1.0 - (-v / 5.0).clamp(0.0, 1.0)) };
            }
            if frein {
                a = -v.signum() * 11.0;
            }
            if a == 0.0 {
                // Frein moteur et roulement.
                a = -v * 0.25 - v.signum() * 0.5;
            }
            let nv = v + a * dt;
            v = if v != 0.0 && nv.signum() != v.signum() && (avant + arriere == 0.0 || frein) { 0.0 } else { nv };
            if v > v_max {
                v -= 6.0 * dt;
            }
            t.voiture_vitesse = v;
            let max_braq = 0.62 / (1.0 + v.abs() / 10.0);
            let cible = (droite - gauche) * max_braq;
            t.braquage += (cible - t.braquage).clamp(-2.4 * dt, 2.4 * dt);
            let cap = t.voiture_cap + v / EMPATTEMENT * t.braquage.tan() * dt;
            t.voiture_cap = cap;
            t.voiture = t.voiture + dir(cap) * v * dt;
            t.message = if v.abs() < 1.0 { "E : descendre".into() } else { String::new() };
            if e && v.abs() < 1.0 {
                t.phase = Phase::APied;
                t.voiture_vitesse = 0.0;
                let gauche_voiture = Vec2::new(-dir(cap).y, dir(cap).x);
                t.pieton = t.voiture + gauche_voiture * 1.6;
                t.pieton_cap = cap;
            }
        }
        Phase::Inactif => {}
    }
    // Ni le pilote ni la voiture ne traversent les maisons ou l'avion.
    match t.phase {
        Phase::APied => {
            let obs = obstacles(&sim.0.state, maisons.as_deref(), &reseau, &mut murs, t.pieton, 3.0);
            t.pieton = repousser(t.pieton, 0.35, sol(t.pieton, &reseau).0, &obs);
        }
        // Partout (les maisons OSM ne débordent plus sur la chaussée,
        // tools/degager_rues.py, et les murs sont coupés hors des emprises) :
        // murs, maisons, avion, terre-pleins des ronds-points et circulation
        // arrêtent la voiture. Elle est vue comme trois disques le long de son axe.
        Phase::AuVolant => {
            let mut obs = obstacles(&sim.0.state, maisons.as_deref(), &reseau, &mut murs, t.voiture, 7.0);
            let h = sol(t.voiture, &reseau).0;
            for &(p, d, l) in circulation.0.iter().filter(|(p, _, _)| p.distance(t.voiture) < 15.0) {
                obs.push(Pave { centre: monde(p, h + 0.9), rot: Quat::from_rotation_y(d.y.atan2(d.x)), demi: Vec3::new(l, 0.9, 0.95) });
            }
            let mut iles = crate::ronds_points::iles_proches(t.voiture, 40.0);
            // Mâts des lampadaires (Ø 30 cm).
            if let Some(m) = &mats {
                iles.extend(m.0.iter().filter(|p| p.distance(t.voiture) < 8.0).map(|&p| (p, 0.15)));
            }
            let axe = dir(t.voiture_cap);
            let mut total = Vec2::ZERO;
            for _ in 0..2 {
                for k in [-1.35_f32, 0.0, 1.35] {
                    let c = t.voiture + total + axe * k;
                    let mut p = repousser(c, 0.95, h, &obs);
                    for &(centre, r) in &iles {
                        let d = p - centre;
                        if d.length() < r + 0.95 {
                            p = centre + d.normalize_or(Vec2::X) * (r + 0.95);
                        }
                    }
                    total += p - c;
                }
            }
            if total.length() > 0.01 {
                // Choc : de face, la voiture s'arrête ; en frottant, elle glisse le long du mur.
                let face = axe.dot(total.normalize()).abs();
                t.voiture_vitesse *= 1.0 - (face * 12.0 * dt).min(1.0);
            }
            t.voiture += total;
        }
        Phase::Inactif => {}
    }
    joueur.0 = Some((t.voiture, dir(t.voiture_cap), 2.2));
}

/// Place le pilote, la voiture et le repère du but dans le monde.
fn poser(
    reseau: Res<Reseau>,
    t: Res<Trajet>,
    anims: Option<Res<AnimsPilote>>,
    mut q: ParamSet<(
        Query<(&mut Transform, &mut Visibility), With<Pieton>>,
        Query<(&mut Transform, &mut Visibility), With<VoitureJoueur>>,
        Query<(&mut Transform, &mut Visibility), With<BaliseBut>>,
    )>,
    mut joueurs: Query<(&mut AnimationPlayer, &mut AnimationTransitions), With<AnimPieton>>,
) {
    let actif = t.actif();
    let a_pied = t.phase == Phase::APied;
    for (mut tr, mut vis) in &mut q.p0() {
        vis.set_if_neq(if a_pied { Visibility::Inherited } else { Visibility::Hidden });
        let (h, _) = sol(t.pieton, &reseau);
        tr.translation = monde(t.pieton, h);
        let d = dir(t.pieton_cap);
        tr.rotation = Quat::from_rotation_y(d.x.atan2(-d.y));
    }
    // La voiture reste garée (visible) même hors trajet, tant qu'elle existe.
    for (mut tr, mut vis) in &mut q.p1() {
        vis.set_if_neq(Visibility::Inherited);
        let d = dir(t.voiture_cap);
        let (h0, _) = sol(t.voiture - d * 1.3, &reseau);
        let (h1, _) = sol(t.voiture + d * 1.3, &reseau);
        tr.translation = monde(t.voiture, (h0 + h1) / 2.0);
        let avant = Vec3::new(d.x * 2.6, h1 - h0, -d.y * 2.6).normalize();
        tr.look_to(avant, Vec3::Y);
    }
    let but = but_actuel(&t);
    for (mut tr, mut vis) in &mut q.p2() {
        vis.set_if_neq(if actif && but.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(b) = but {
            let (h, _) = sol(b, &reseau);
            tr.translation = monde(b, h + 0.05);
        }
    }
    // Animations du pilote selon sa vitesse.
    if let Some(anims) = anims {
        let voulu = if t.pieton_vitesse > 3.0 { anims.course } else if t.pieton_vitesse > 0.1 { anims.marche } else { anims.repos };
        for (mut p, mut tr) in &mut joueurs {
            if p.animation(voulu).is_none() {
                tr.play(&mut p, voulu, Duration::from_millis(220)).repeat();
            }
        }
    }
}

#[derive(Component)]
struct AnimPieton;

/// But du moment : la voiture, la destination en voiture, puis l'avion ou la porte.
fn but_actuel(t: &Trajet) -> Option<Vec2> {
    let l = t.lieux?;
    let s = t.sens?;
    let arrivee = if s == Sens::Aller { l.parking.0 } else { l.garage.0 };
    match t.phase {
        Phase::AuVolant => Some(arrivee),
        // À pied, en contournant l'aéroclub s'il est sur le chemin.
        Phase::APied if t.voiture.distance(arrivee) < 30.0 => Some(contourner(t.pieton, if s == Sens::Aller { l.porte_avion } else { l.porte })),
        Phase::APied => Some(contourner(t.pieton, t.voiture)),
        Phase::Inactif => None,
    }
}

fn brancher_animations(
    mut commands: Commands,
    anims: Option<Res<AnimsPilote>>,
    mut nouveaux: Query<(Entity, &mut AnimationPlayer), Without<AnimationTransitions>>,
    parents: Query<&Parent>,
    pieton: Query<(), With<Pieton>>,
) {
    let Some(anims) = anims else { return };
    for (e, mut player) in &mut nouveaux {
        if !parents.iter_ancestors(e).any(|a| pieton.contains(a)) {
            continue;
        }
        let mut tr = AnimationTransitions::new();
        tr.play(&mut player, anims.repos, Duration::ZERO).repeat();
        commands.entity(e).insert((AnimationGraphHandle(anims.graphe.clone()), tr, AnimPieton));
    }
}

// ---------------------------------------------------------------------------
// GPS : itinéraire, ruban, consignes
// ---------------------------------------------------------------------------
fn guider(
    reseau: Res<Reseau>,
    mut t: ResMut<Trajet>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ruban: Query<(&Mesh3d, &mut Visibility), With<RubanGps>>,
    mut texte: Query<(&mut Text, &mut Visibility), (With<TexteGps>, Without<RubanGps>)>,
) {
    let Some(lieux) = t.lieux else { return };
    let au_volant = t.phase == Phase::AuVolant;
    let but = match t.sens {
        Some(Sens::Aller) => lieux.parking.0,
        _ => lieux.garage.0,
    };
    let nom_but = match t.sens {
        Some(Sens::Aller) => "Aéroport de Maya-Maya · aéroclub",
        _ => "Maison · Poto-Poto",
    };
    // Itinéraire : calculé au départ, recalculé si l'on s'en écarte.
    let mut nouveau = false;
    if au_volant {
        let ecart = distance_route(&t.route, t.voiture);
        if t.route.is_empty() || ecart > 45.0 {
            if let Some(g) = &t.graphe {
                let r = g.itineraire(t.voiture, but);
                t.route = r.pts;
                t.route_voies = r.voies;
                t.progres = 0;
                nouveau = true;
            }
        }
        // Avancement le long de la route.
        let n = t.route.len();
        let mut best = (f32::MAX, t.progres);
        for i in t.progres..(t.progres + 80).min(n) {
            let d = t.route[i].distance(t.voiture);
            if d < best.0 {
                best = (d, i);
            }
        }
        t.progres = best.1;
    }
    if nouveau {
        if let Ok((m, _)) = ruban.get_single() {
            if let Some(mesh) = meshes.get_mut(&m.0) {
                *mesh = maillage_ruban(&t.route, &reseau);
            }
        }
    }
    for (_, mut vis) in &mut ruban {
        vis.set_if_neq(if au_volant && !t.route.is_empty() { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Texte : but, distance restante, prochain virage, et l'action possible.
    let mut lignes = Vec::new();
    if t.actif() {
        if au_volant && t.route.len() > 1 {
            let reste: f32 = t.route[t.progres..].windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() + t.route[t.progres].distance(t.voiture);
            lignes.push(format!("GPS · {nom_but} · {}", distance_txt(reste)));
            let voie = |i: usize| t.route_voies.get(i).and_then(|&v| reseau.voies.get(v as usize));
            let nom = |i: usize| t.route_voies.get(i).and_then(|&v| reseau.nom(v));
            let i = troncon_courant(&t.route, t.progres, t.voiture);
            if let Some(nm) = nom(i) {
                lignes.push(nm.to_string());
            }
            let giratoire = |v: u32| reseau.voies.get(v as usize).is_some_and(|v| v.giratoire);
            let sortie = |p: Vec2| t.graphe.as_ref().is_some_and(|g| g.sortie_possible(p, giratoire));
            if let Some((d, c)) = consigne(&t.route, i, t.voiture, |k| voie(k).is_some_and(|v| v.giratoire), nom, sortie) {
                let c = if d < 15.0 { format!("Maintenant, {c}") } else { format!("Dans {}, {c}", distance_txt(d)) };
                lignes.push(c);
            }
            lignes.push(format!("{:.0} km/h", t.voiture_vitesse.abs() * 3.6));
        } else if t.phase == Phase::APied {
            lignes.push(match t.sens {
                Some(Sens::Aller) if t.voiture.distance(lieux.parking.0) < 30.0 => "Rejoignez l'avion devant l'aéroclub".into(),
                Some(Sens::Retour) if t.voiture.distance(lieux.garage.0) < 30.0 => "Rentrez à la maison".into(),
                _ => "Rejoignez votre voiture".into(),
            });
        }
        if !t.message.is_empty() {
            lignes.push(t.message.clone());
        }
        lignes.push("Tab : passer le trajet".into());
    }
    for (mut txt, mut vis) in &mut texte {
        let s = lignes.join("\n");
        if txt.0 != s {
            txt.0 = s;
        }
        vis.set_if_neq(if lignes.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    }
}

fn distance_txt(m: f32) -> String {
    if m >= 1000.0 {
        format!("{:.1} km", m / 1000.0).replace('.', ",")
    } else {
        format!("{:.0} m", (m / 10.0).round() * 10.0)
    }
}

fn distance_route(route: &[Vec2], p: Vec2) -> f32 {
    route
        .windows(2)
        .map(|w| {
            let ab = w[1] - w[0];
            let u = ((p - w[0]).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (w[0] + ab * u).distance(p)
        })
        .fold(f32::MAX, f32::min)
}

fn maillage_ruban(route: &[Vec2], reseau: &Reseau) -> Mesh {
    // Points tous les 3 m, ruban de 1,3 m posé sur la chaussée.
    let mut pts = Vec::new();
    for w in route.windows(2) {
        let n = (w[0].distance(w[1]) / 3.0).ceil().max(1.0) as usize;
        for k in 0..n {
            pts.push(w[0].lerp(w[1], k as f32 / n as f32));
        }
    }
    if let Some(&p) = route.last() {
        pts.push(p);
    }
    let mut pos = Vec::new();
    let mut idx = Vec::new();
    for (i, &p) in pts.iter().enumerate() {
        let d = pts.get(i + 1).map(|q| *q - p).or_else(|| (i > 0).then(|| p - pts[i - 1])).unwrap_or(Vec2::X).normalize_or(Vec2::X);
        let l = Vec2::new(-d.y, d.x) * 0.65;
        let _ = reseau;
        let h = crate::rues::hauteur_chaussee(p.y, p.x);
        pos.push(monde(p - l, h + 0.10).to_array());
        pos.push(monde(p + l, h + 0.10).to_array());
        if i + 1 < pts.len() {
            let b = (2 * i) as u32;
            idx.extend_from_slice(&[b, b + 2, b + 1, b + 1, b + 2, b + 3]);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(idx))
}

// ---------------------------------------------------------------------------
// Retour après le vol, caméra, écran
// ---------------------------------------------------------------------------
/// Avion arrêté devant l'aéroclub, moteur coupé : E fait descendre le pilote.
#[allow(clippy::too_many_arguments)]
fn retour_possible(
    keys: Res<ButtonInput<KeyCode>>,
    sim: Res<Sim>,
    prevol: Res<crate::prevol::Prevol>,
    mut t: ResMut<Trajet>,
    mut input: ResMut<FlightInput>,
    mut texte: Query<(&mut Text, &mut Visibility), With<TexteGps>>,
) {
    if t.actif() || prevol.actif || t.sens != Some(Sens::Aller) {
        return;
    }
    let Some(lieux) = t.lieux else { return };
    let s = &sim.0.state;
    let p = Vec2::new(s.position.y, s.position.x);
    if s.velocity.length() > 25.0 {
        t.vol_effectue = true;
    }
    let arrete = t.vol_effectue && s.velocity.length() < 0.5 && !sim.0.engine_running;
    let pres = p.distance(lieux.avion) < 150.0;
    let possible = arrete && pres;
    for (mut txt, mut vis) in &mut texte {
        if possible {
            let m = "E : descendre de l'avion et rentrer à la maison".to_string();
            if txt.0 != m {
                txt.0 = m;
            }
            vis.set_if_neq(Visibility::Inherited);
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
    if possible && keys.just_pressed(KeyCode::KeyE) {
        t.sens = Some(Sens::Retour);
        let av = s.orientation * Vec3::X;
        let nez = Vec2::new(av.y, av.x).normalize_or(nez_gare());
        t.pieton = sortie_avion(p, nez);
        t.pieton_cap = cap_vers(t.pieton, t.voiture);
        t.cam_lacet = t.pieton_cap;
        t.route.clear();
        t.route_voies.clear();
        t.phase = Phase::APied;
        input.cockpit_view = false;
    }
}

/// Caméra à la troisième personne : derrière le pilote, ou derrière la voiture.
fn camera_trajet(
    time: Res<Time>,
    souris: Res<ButtonInput<MouseButton>>,
    reseau: Res<Reseau>,
    mut t: ResMut<Trajet>,
    mut cam: Query<&mut Transform, With<ChaseCam>>,
    mut lisse: Local<Option<Vec3>>,
    sim: Res<Sim>,
    maisons: Option<Res<crate::maisons::MaisonsVille>>,
    mut murs: ResMut<MursProches>,
) {
    // (Outil de dev : la vue en orbite autour de l'avion garde la main.)
    if !t.actif() || std::env::var("ACADEMIE_ORBITE").is_ok() {
        *lisse = None;
        return;
    }
    let dt = time.delta_secs();
    let (cible, dist, hauteur) = match t.phase {
        Phase::AuVolant => {
            // La caméra revient d'elle-même derrière la voiture.
            if !souris.pressed(MouseButton::Right) {
                let d = (t.voiture_cap - t.cam_lacet + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                t.cam_lacet += d * (1.0 - (-2.5 * dt).exp());
                t.cam_site += (-0.20 - t.cam_site) * (1.0 - (-2.0 * dt).exp());
            }
            let (h, _) = sol(t.voiture, &reseau);
            (monde(t.voiture + dir(t.voiture_cap) * 1.5, h + 1.3), 7.5, 0.0)
        }
        _ => {
            let (h, _) = sol(t.pieton, &reseau);
            (monde(t.pieton, h + 1.55), 3.6, 0.0)
        }
    };
    let f = dir(t.cam_lacet);
    let (cs, sn) = (t.cam_site.cos(), t.cam_site.sin());
    let regard = Vec3::new(f.x * cs, sn, -f.y * cs);
    let mut pos = cible - regard * dist + Vec3::Y * hauteur;
    let p2 = Vec2::new(pos.x, -pos.z);
    let (hs, _) = sol(p2, &reseau);
    pos.y = pos.y.max(hs + 0.4);
    let k = 1.0 - (-12.0 * dt).exp();
    let p = lisse.map_or(pos, |l| l.lerp(pos, k));
    *lisse = Some(p);
    // (Après le lissage : la caméra ne passe jamais, même un instant, dans un mur.)
    let c2 = Vec2::new(cible.x, -cible.z);
    let obs = obstacles(&sim.0.state, maisons.as_deref(), &reseau, &mut murs, c2, dist + 2.0);
    let dist_min = if t.phase == Phase::AuVolant { 3.2 } else { 0.7 };
    let p = eviter(cible, p, &obs, dist_min);
    for mut tr in &mut cam {
        tr.translation = p;
        tr.look_at(cible, Vec3::Y);
    }
}

/// Pendant le trajet : pas de tableau de bord de vol à l'écran (rétabli après).
fn masquer_tableau_de_bord(
    t: Res<Trajet>,
    hud: Query<&Parent, With<crate::hud::HudText>>,
    panneaux: Query<Entity, Or<(With<crate::instruments::PanelOverlay>, With<crate::profil_vertical::Racine>)>>,
    mut vis: Query<&mut Visibility>,
    mut masque: Local<bool>,
) {
    let actif = t.actif();
    if !actif && !*masque {
        return;
    }
    let v = if actif { Visibility::Hidden } else { Visibility::Inherited };
    let cibles: Vec<Entity> = hud.iter().map(|p| p.get()).chain(panneaux.iter()).collect();
    for e in cibles {
        if let Ok(mut x) = vis.get_mut(e) {
            x.set_if_neq(v);
        }
    }
    *masque = actif;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(c: Vec3, demi: f32) -> Pave {
        Pave { centre: c, rot: Quat::IDENTITY, demi: Vec3::splat(demi) }
    }

    #[test]
    fn detour_autour_de_l_aeroclub() {
        let (c, u, l, w, _) = crate::aeroclub::emprise();
        // `n` : en s'éloignant de la piste (vers le parking).
        let n = -u.perp();
        // Derrière le bâtiment (parking) → devant (aire de trafic) : par un coin.
        let (p, but) = (c + n * (w + 8.0), c - n * (w + 40.0));
        let q = contourner(p, but);
        assert!(q != but && (q - c).dot(u).abs() > l, "{q:?}");
        // Chemin dégagé : tout droit.
        let a = c + u * (l + 10.0);
        assert_eq!(contourner(a + n * 20.0, a - n * 20.0), a - n * 20.0);
        // Parking sur l'aire de l'aéroclub, à côté de la rue de ceinture.
        let (pk, _) = crate::aeroclub::place_voiture();
        assert!(crate::aeroclub::sur_parking(pk));
        assert!((pk - c).dot(n) > w && (pk - c).dot(n) < w + 15.0);
    }

    #[test]
    fn point_devant_suit_l_itineraire() {
        let r = [Vec2::ZERO, Vec2::new(0.0, 10.0), Vec2::new(10.0, 10.0)];
        // Après le premier point, sans revenir en arrière.
        assert!(point_devant(&r, 1, Vec2::new(0.3, 4.0), 3.0).distance(Vec2::new(0.0, 7.0)) < 1e-3);
        // Dans le virage : on suit la seconde branche.
        assert!(point_devant(&r, 1, Vec2::new(0.0, 8.0), 5.0).distance(Vec2::new(3.0, 10.0)) < 1e-3);
        assert_eq!(point_devant(&r, 2, Vec2::new(9.0, 10.0), 5.0), Vec2::new(10.0, 10.0));
    }

    #[test]
    fn segment_et_pave() {
        let b = cube(Vec3::ZERO, 1.0);
        let t = b.entree(Vec3::new(-3.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0), 0.25).unwrap();
        assert!((t - 1.75 / 6.0).abs() < 1e-4, "{t}");
        assert!(b.entree(Vec3::new(-3.0, 2.0, 0.0), Vec3::new(3.0, 2.0, 0.0), 0.25).is_none());
        // Départ dedans : ignoré.
        assert!(b.entree(Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0), 0.25).is_none());
    }

    #[test]
    fn pilote_repousse_hors_d_un_mur() {
        let mur = Pave { centre: Vec3::new(0.0, 1.0, 0.0), rot: Quat::from_rotation_y(0.5), demi: Vec3::new(3.0, 1.2, 0.1) };
        let p = repousser(Vec2::new(0.05, 0.0), 0.35, 0.0, &[mur]);
        let l = mur.local(monde(p, 1.0));
        assert!(l.z.abs() >= 0.45 - 1e-3 && l.x.abs() < 3.0, "{l:?}");
        // Un pavé en hauteur (aile) ne gêne pas la marche.
        let aile = Pave { centre: Vec3::new(0.0, 2.0, 0.0), rot: Quat::IDENTITY, demi: Vec3::new(5.0, 0.3, 1.0) };
        assert_eq!(repousser(Vec2::ZERO, 0.35, 0.0, &[aile]), Vec2::ZERO);
    }

    #[test]
    fn camera_sous_l_aile_et_hors_du_fuselage() {
        let mut s = fdm::State::on_ground();
        s.orientation = Quat::IDENTITY; // nez au nord
        let obs = paves_avion(&s);
        let sol = -s.position.z - 1.5;
        // Aile : 1,8 m au-dessus du sol, dérive vers 2,7 m.
        assert!((obs[0].centre.y - obs[0].demi.y - sol - 1.8).abs() < 0.01);
        assert!((obs[3].centre.y + obs[3].demi.y - sol - 2.75).abs() < 0.05);
        // Pilote sous l'aile gauche, caméra plus haut vers l'arrière : redescend sous l'intrados.
        let cible = monde(Vec2::new(-2.5, 0.0), sol + 1.55);
        let cam = eviter(cible, cible + Vec3::new(0.0, 0.8, 3.5), &obs, 0.7);
        assert!(cam.y < sol + 1.8, "{cam:?}");
        // Caméra de l'autre côté du fuselage : elle s'arrête avant.
        let cible = monde(Vec2::new(-1.5, -1.0), sol + 1.0);
        let cam = eviter(cible, monde(Vec2::new(2.5, -1.0), sol + 1.0), &obs, 0.3);
        assert!(cam.x < -0.6, "{cam:?}");
    }

    #[test]
    fn avion_gare_sur_l_aire_et_porte_a_gauche() {
        let geo = crate::aerodrome::geometrie();
        let (n, e) = crate::aerodrome::rwy_to_ned(AIRE_AVION.0, AIRE_AVION.1);
        let p = Vec2::new(e, n);
        let dedans = |q: Vec2| {
            geo.aires.iter().any(|a| {
                let c: Vec<Vec2> = a.contour.iter().map(|x| Vec2::new(x[0], x[1])).collect();
                (0..c.len()).fold(false, |d, i| {
                    let (a, b) = (c[i], c[(i + 1) % c.len()]);
                    if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y) { !d } else { d }
                })
            })
        };
        // L'avion entier (11 m d'envergure) est sur le goudron.
        for d in [Vec2::ZERO, Vec2::new(6.0, 0.0), Vec2::new(-6.0, 0.0), Vec2::new(0.0, 6.0), Vec2::new(0.0, -6.0)] {
            assert!(dedans(p + d), "{:?}", p + d);
        }
        let nez = nez_gare();
        let porte = sortie_avion(p, nez);
        assert!((porte - p).dot(nez.perp()) > 2.0 && (porte - p).dot(nez) < -1.2);
    }

    #[test]
    fn virage_a_gauche_detecte() {
        // Départ garé à côté de la rue (premier tronçon : raccord, pas un virage).
        let route = vec![Vec2::new(1.2, 0.0), Vec2::new(0.0, 0.0), Vec2::new(0.0, 100.0), Vec2::new(-100.0, 100.0)];
        let noms = [None, Some("Rue Mbaka"), Some("Avenue de la Paix")];
        let nom = |i: usize| noms.get(i).copied().flatten();
        let (d, c) = consigne(&route, 0, Vec2::new(1.2, 0.0), |_| false, nom, |_| false).unwrap();
        assert!((d - 101.0).abs() < 1.0, "{d}");
        assert_eq!(c, "tournez à gauche sur l'avenue de la Paix");
        let (d, _) = consigne(&route, 1, Vec2::new(0.0, 10.0), |_| false, nom, |_| false).unwrap();
        assert!((d - 90.0).abs() < 1.0, "{d}");
    }

    #[test]
    fn sortie_de_rond_point_comptee() {
        // Entrée au sud d'un anneau (sens inverse des aiguilles d'une
        // montre) ; sorties possibles à l'est (1re) et au nord (2e, la nôtre).
        let route = vec![
            Vec2::new(0.0, -100.0),
            Vec2::new(0.0, -20.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(0.0, 20.0),
            Vec2::new(0.0, 100.0),
        ];
        let anneau = |i: usize| i == 1 || i == 2;
        let nom = |i: usize| if i == 3 { Some("Avenue Amilcar Cabral") } else { None };
        let sortie = |p: Vec2| p == Vec2::new(20.0, 0.0) || p == Vec2::new(0.0, 20.0);
        let (d, c) = consigne(&route, 0, Vec2::new(0.0, -90.0), anneau, nom, sortie).unwrap();
        assert!((d - 70.0).abs() < 0.1, "{d}");
        assert_eq!(c, "au rond-point, prenez la 2e sortie (Avenue Amilcar Cabral)");
        assert_eq!(avec_article("Rue Mbaka"), "la rue Mbaka");
        assert_eq!(avec_article("Boulevard Denis Sassou Nguesso"), "le boulevard Denis Sassou Nguesso");
        assert_eq!(avec_article("RN1"), "RN1");
    }

    #[test]
    fn itineraire_sur_un_petit_reseau() {
        // Carré de 100 m : de (0,0) à (100,100) en passant par un coin.
        let pos = vec![Vec2::ZERO, Vec2::new(100.0, 0.0), Vec2::new(100.0, 100.0), Vec2::new(0.0, 100.0)];
        let mut g = Graphe { pos: Vec::new(), adj: Vec::new(), index: HashMap::new() };
        for p in &pos {
            g.noeud_ou_nouveau(*p);
        }
        for (k, (a, b)) in [(0u32, 1u32), (1, 2), (2, 3), (3, 0)].into_iter().enumerate() {
            g.adj[a as usize].push(Arete { vers: b, cout: 100.0, voie: k as u32, permis: true });
            g.adj[b as usize].push(Arete { vers: a, cout: 100.0, voie: k as u32, permis: true });
        }
        let r = g.itineraire(Vec2::new(-1.0, 0.0), Vec2::new(101.0, 100.0));
        assert_eq!(r.pts.len(), 5, "{r:?}");
        assert_eq!(r.voies.len(), 4);
        assert!(r.pts[2] == Vec2::new(100.0, 0.0) || r.pts[2] == Vec2::new(0.0, 100.0));
        // Le tronçon du milieu suit une rue du carré, le dernier mène hors des rues.
        assert!(r.voies[2] < 4 && r.voies[3] == SANS_VOIE, "{r:?}");
    }

    #[test]
    fn domicile_et_parking_trouves_a_brazzaville() {
        let reseau = Reseau::default();
        let maisons = crate::maisons::MaisonsVille::depuis_fichier();
        assert!(!maisons.est_vide(), "maisons.bin (osm_vers_glb.py --maisons)");
        let Some(l) = calculer_lieux(&maisons, &reseau) else {
            panic!("lieux introuvables");
        };
        // Poto-Poto → Maya-Maya : quelques kilomètres.
        let d = l.garage.0.distance(l.parking.0);
        assert!(d > 1500.0 && d < 8000.0, "{d}");
        let g = graphe(&reseau);
        let r = g.itineraire(l.garage.0, l.parking.0);
        let long: f32 = r.pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!(r.pts.len() > 10 && long > d && long < 2.5 * d, "{} points, {long} m pour {d} m", r.pts.len());
        // Le GPS connaît les rues suivies : au moins une avec un nom.
        assert!(r.voies.iter().any(|&v| reseau.nom(v).is_some()));
    }
}
