//! Contact au sol, objets solides et accidents de l'avion du joueur.
//!
//! - **Roues sur la surface visible** : la physique (`fdm`) roule sur le relief
//!   lisse (`world::ground_height`), mais l'affichage pose des surfaces au-dessus :
//!   revêtements de l'aérodrome (+0,17 à +0,21 m), photo HD drapée (+0,6/0,7 m,
//!   sur un maillage triangulé qui s'écarte jusqu'à ~1 m du relief lisse),
//!   chaussées (+0,95 m). L'écart sous l'avion est ajouté à la pose affichée
//!   (`FlightPose::rehausse`, lissé, effacé entre 3 et 15 m de haut).
//! - **Objets solides** : toute entité marquée [`Solide`] (bâtiments des chunks
//!   OSM, monuments dont l'aérogare de Maya-Maya, bâtiments de l'aérodrome,
//!   aéroclub, murs de clôture, arbres) voit ses triangles tramés en tâche de
//!   fond dans une grille de 1 m : par case, la plus basse et la plus haute
//!   surface. L'avion est résumé à une trentaine de points (roues, hélice,
//!   ailes, fuselage, empennage) testés à chaque pas de physique ; les avions du
//!   trafic sont des pavés orientés.
//! - **Accident** : choc contre un objet, aile / hélice / fuselage au sol,
//!   retournement, atterrissage trop dur, amerrissage → simulation figée,
//!   bandeau « ACCIDENT », bruit de choc, mot de l'instructeur, débriefing en
//!   vol encadré ; Entrée : repartir du point de départ.

use std::collections::HashMap;
use std::time::Duration;

use bevy::audio::{AddAudioSource, Decodable, PlaybackMode, Source, Volume};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::mesh::{PrimitiveTopology, VertexAttributeValues};
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::flight::{FlightInput, FlightPose, Landing, Sim};
use crate::pages::AppState;

pub(crate) struct CollisionPlugin;

impl Plugin for CollisionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Solides>()
            .init_resource::<Crash>()
            .add_audio_source::<ChocAudio>()
            .add_systems(Update, collecter_solides)
            .add_systems(OnEnter(AppState::Flight), spawn_bandeau)
            .add_systems(
                Update,
                maj_rehausse
                    .before(crate::aircraft_view::update_aircraft)
                    .before(crate::camera::update_camera)
                    .run_if(in_state(AppState::Flight)),
            )
            .add_systems(Update, (noter_depart, reagir_crash, captures_dev).chain().run_if(in_state(AppState::Flight)));
    }
}

// ===========================================================================
// Surface visible sous l'avion.
// ===========================================================================

/// Altitude (m) de la surface AFFICHÉE en (nord, est) : revêtements de
/// l'aérodrome, chaussée, photo HD drapée, sinon maillage du relief.
pub(crate) fn sol_visible(north: f32, east: f32, hd: &crate::hd::HdSol, taille_chunk: f32, reseau: &crate::trafic::Reseau) -> f32 {
    use crate::aerodrome as ad;
    if ad::sur_revetement(north, east, 0.0) {
        // Piste à +4 cm (prolongements d'arrêt +3,5 cm), voies +1,5 cm, aires +0 :
        // au-dessus de la racine de l'aérodrome posée à `REVETEMENT`.
        let (a, l) = ad::ned_to_rwy(north, east);
        let dessus = if l.abs() < ad::rwy_width() / 2.0 && a.abs() < ad::rwy_len() / 2.0 {
            0.04
        } else if l.abs() < ad::rwy_width() / 2.0 && a.abs() < ad::rwy_len() / 2.0 + 60.0 {
            0.035
        } else {
            0.015
        };
        return crate::world::field_elev() + ad::REVETEMENT + dessus;
    }
    let photo = hd.hauteur_photo(north, east, taille_chunk);
    if ad::airfield_distance(north, east) > 0.0 && reseau.sur_chaussee(Vec2::new(east, north), 0.0) {
        return crate::rues::hauteur_chaussee(north, east).max(photo.unwrap_or(f32::MIN));
    }
    photo.unwrap_or_else(|| crate::world::terrain_mesh_height(north, east))
}

/// Relèvement d'affichage visé (m) pour un avion dont le CG est à `alt` (m)
/// au-dessus d'un sol physique `sol` et d'une surface visible `visible` :
/// entier roues au sol, nul au-dessus de 15 m.
pub(crate) fn rehausse_visee(alt: f32, sol: f32, visible: f32) -> f32 {
    let roues = alt - sol - 1.5;
    (visible - sol) * (1.0 - ((roues - 3.0) / 12.0).clamp(0.0, 1.0))
}

/// Pose les roues sur la surface visible (voir l'en-tête du module).
#[allow(clippy::too_many_arguments)]
pub(crate) fn maj_rehausse(
    time: Res<Time>,
    sim: Res<Sim>,
    hd: Res<crate::hd::HdSol>,
    carte: Res<crate::carte::Carte>,
    reseau: Res<crate::trafic::Reseau>,
    mut pose: ResMut<FlightPose>,
) {
    let st = &sim.0.state;
    let (n, e) = (st.position.x, st.position.y);
    let sol = crate::world::ground_height(n, e);
    // Sur l'eau, la physique porte l'avion à la surface : rien à relever.
    let cible = if sol > crate::world::terrain_height(n, e) + 0.01 {
        0.0
    } else {
        rehausse_visee(st.altitude(), sol, sol_visible(n, e, &hd, carte.region.taille_chunk_m, &reseau))
    };
    let ecart = cible - pose.rehausse;
    // Lissé (bord de chaussée, de piste) ; saut franc après une téléportation.
    let pas = 1.5 * time.delta_secs();
    pose.rehausse = if ecart.abs() > 3.0 { cible } else { pose.rehausse + ecart.clamp(-pas, pas) };
}

// ===========================================================================
// Objets solides : grille des hauteurs tramée depuis les maillages.
// ===========================================================================

/// Racine d'objets FIXES que l'avion ne traverse pas : tous les maillages
/// descendants sont tramés (sauf filtre par nom).
#[derive(Component, Clone)]
pub(crate) struct Solide {
    /// Ce que l'on percute, pour le message d'accident (« un bâtiment »…).
    pub(crate) quoi: String,
    /// Seuls les maillages dont l'entité ou un parent porte un nom commençant
    /// par l'un de ces préfixes ; vide = tous.
    pub(crate) noms: &'static [&'static str],
    /// Ignoré tant que la racine est masquée (monuments des zones verrouillées).
    pub(crate) visible_seulement: bool,
}

impl Solide {
    pub(crate) fn new(quoi: impl Into<String>) -> Self {
        Self { quoi: quoi.into(), noms: &[], visible_seulement: false }
    }
}

/// Côté d'une case de la grille (m).
const CASE: f32 = 1.0;
/// Cases par côté de tuile.
const TUILE: i32 = 16;
const N_TUILE: usize = (TUILE * TUILE) as usize;

fn coder_bas(h: f32) -> u32 {
    ((h + 200.0) * 10.0).floor().clamp(1.0, 65535.0) as u32
}
fn coder_haut(h: f32) -> u32 {
    ((h + 200.0) * 10.0).ceil().clamp(1.0, 65535.0) as u32
}
fn decoder(c: u32) -> f32 {
    c as f32 / 10.0 - 200.0
}

/// Grille creuse (est, nord) des hauteurs occupées : par case de 1 m, la plus
/// basse et la plus haute surface (dm, codées sur 16 bits chacune ; 0 = vide).
#[derive(Default)]
pub(crate) struct Grille {
    tuiles: HashMap<(i32, i32), Box<[u32; N_TUILE]>>,
    min: Vec2,
    max: Vec2,
}

impl Grille {
    fn marquer(&mut self, e: f32, n: f32, h: f32) {
        if !(e.is_finite() && n.is_finite() && h.is_finite()) {
            return;
        }
        let (ix, iy) = ((e / CASE).floor() as i32, (n / CASE).floor() as i32);
        let t = self.tuiles.entry((ix.div_euclid(TUILE), iy.div_euclid(TUILE))).or_insert_with(|| Box::new([0; N_TUILE]));
        let i = (iy.rem_euclid(TUILE) * TUILE + ix.rem_euclid(TUILE)) as usize;
        let (b, hh) = (coder_bas(h), coder_haut(h));
        let v = t[i];
        t[i] = if v == 0 { b << 16 | hh } else { (v >> 16).min(b) << 16 | (v & 0xffff).max(hh) };
    }

    /// Trame un triangle (sommets en (est, nord, altitude)) : cases dont le
    /// centre est dedans (altitude du plan) + cases traversées par ses arêtes
    /// (les murs, verticaux, n'ont que leurs arêtes en plan).
    pub(crate) fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let (ab, ac) = (b - a, c - a);
        let aire = ab.x * ac.y - ab.y * ac.x;
        if aire.abs() > 1e-4 {
            let (x0, x1) = (a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x));
            let (y0, y1) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
            let (i0, i1) = ((x0 / CASE - 0.5).ceil() as i32, (x1 / CASE - 0.5).floor() as i32);
            let (j0, j1) = ((y0 / CASE - 0.5).ceil() as i32, (y1 / CASE - 0.5).floor() as i32);
            // Garde-fou : un plan géant (sol d'un modèle) ne remplit pas la mémoire.
            if (i1 - i0 + 1) as i64 * (j1 - j0 + 1) as i64 <= 1_000_000 {
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let p = Vec2::new((i as f32 + 0.5) * CASE, (j as f32 + 0.5) * CASE);
                        let ap = p - a.truncate();
                        let u = (ap.x * ac.y - ap.y * ac.x) / aire;
                        let v = (ab.x * ap.y - ab.y * ap.x) / aire;
                        if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001 {
                            self.marquer(p.x, p.y, a.z + ab.z * u + ac.z * v);
                        }
                    }
                }
            }
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let k = (p.truncate().distance(q.truncate()) / (CASE * 0.5)).ceil().clamp(1.0, 20_000.0) as i32;
            for s in 0..=k {
                let m = p.lerp(q, s as f32 / k as f32);
                self.marquer(m.x, m.y, m.z);
            }
        }
    }

    /// Calcule l'emprise (après tramage).
    fn finir(&mut self) {
        let (mut lo, mut hi) = (IVec2::MAX, IVec2::MIN);
        for &(x, y) in self.tuiles.keys() {
            lo = lo.min(IVec2::new(x, y));
            hi = hi.max(IVec2::new(x, y));
        }
        let t = TUILE as f32 * CASE;
        self.min = lo.as_vec2() * t;
        self.max = (hi + IVec2::ONE).as_vec2() * t;
    }

    /// (plus basse, plus haute) surface de la case (est, nord), si occupée.
    pub(crate) fn case(&self, e: f32, n: f32) -> Option<(f32, f32)> {
        if self.tuiles.is_empty() || e < self.min.x || n < self.min.y || e >= self.max.x || n >= self.max.y {
            return None;
        }
        let (ix, iy) = ((e / CASE).floor() as i32, (n / CASE).floor() as i32);
        let t = self.tuiles.get(&(ix.div_euclid(TUILE), iy.div_euclid(TUILE)))?;
        let v = t[(iy.rem_euclid(TUILE) * TUILE + ix.rem_euclid(TUILE)) as usize];
        (v != 0).then(|| (decoder(v >> 16), decoder(v & 0xffff)))
    }

    /// Mémoire occupée (octets), pour le journal.
    pub(crate) fn octets(&self) -> usize {
        self.tuiles.len() * (N_TUILE * 4 + 32)
    }
}

/// Copie des sommets d'un maillage (tramée en tâche de fond).
struct Morceau {
    pos: Vec<[f32; 3]>,
    idx: Option<Vec<u32>>,
    monde: Affine3A,
}

fn tramer(morceaux: Vec<Morceau>) -> Grille {
    let mut g = Grille::default();
    for m in morceaux {
        // Repère Bevy (x Est, y haut, z Sud) → (est, nord, altitude).
        let w: Vec<Vec3> = m
            .pos
            .iter()
            .map(|p| {
                let q = m.monde.transform_point3(Vec3::from_array(*p));
                Vec3::new(q.x, -q.z, q.y)
            })
            .collect();
        match &m.idx {
            Some(idx) => {
                for t in idx.chunks_exact(3) {
                    if let (Some(a), Some(b), Some(c)) = (w.get(t[0] as usize), w.get(t[1] as usize), w.get(t[2] as usize)) {
                        g.triangle(*a, *b, *c);
                    }
                }
            }
            None => {
                for t in w.chunks_exact(3) {
                    g.triangle(t[0], t[1], t[2]);
                }
            }
        }
    }
    g.finir();
    g
}

/// Grilles des objets solides présents, par racine [`Solide`].
#[derive(Resource, Default)]
pub(crate) struct Solides {
    /// Maillages apparus à l'image précédente (lus une fois leur position propagée).
    a_lire: Vec<(Entity, u8)>,
    /// Morceaux reçus par racine, et images écoulées sans nouveau morceau.
    attente: HashMap<Entity, (Vec<Morceau>, u8)>,
    taches: Vec<(Entity, Task<Grille>)>,
    pub(crate) grilles: Vec<(Entity, Grille)>,
}

/// Repère les maillages des racines [`Solide`] et trame leurs triangles.
#[allow(clippy::too_many_arguments)]
fn collecter_solides(
    mut s: ResMut<Solides>,
    time: Res<Time>,
    nouveaux: Query<Entity, Added<Mesh3d>>,
    maillages: Query<(&Mesh3d, &GlobalTransform)>,
    parents: Query<&Parent>,
    racines: Query<&Solide>,
    noms: Query<&Name>,
    meshes: Res<Assets<Mesh>>,
    mut minuterie: Local<f32>,
) {
    if detection_coupee() {
        return;
    }
    let s = &mut *s;
    // 1) Maillages de l'image précédente (leur GlobalTransform est maintenant à jour).
    let mut recus: Vec<Entity> = Vec::new();
    for (e, essais) in std::mem::take(&mut s.a_lire) {
        let Ok((m, gt)) = maillages.get(e) else { continue };
        let mut racine = None;
        let mut c = e;
        for _ in 0..32 {
            if let Ok(so) = racines.get(c) {
                racine = Some((c, so));
                break;
            }
            match parents.get(c) {
                Ok(p) => c = p.get(),
                Err(_) => break,
            }
        }
        let Some((r, so)) = racine else { continue };
        if !so.noms.is_empty() {
            let mut c = e;
            let mut garde = false;
            for _ in 0..32 {
                if noms.get(c).is_ok_and(|n| so.noms.iter().any(|p| n.as_str().starts_with(p))) {
                    garde = true;
                    break;
                }
                if c == r {
                    break;
                }
                match parents.get(c) {
                    Ok(p) => c = p.get(),
                    Err(_) => break,
                }
            }
            if !garde {
                continue;
            }
        }
        let Some(mesh) = meshes.get(&m.0) else {
            if essais < 120 {
                s.a_lire.push((e, essais + 1));
            }
            continue;
        };
        if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
            continue;
        }
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
        let idx = mesh.indices().map(|i| i.iter().map(|k| k as u32).collect());
        s.attente.entry(r).or_default().0.push(Morceau { pos: pos.clone(), idx, monde: gt.affine() });
        recus.push(r);
    }
    for e in &nouveaux {
        s.a_lire.push((e, 0));
    }
    // 2) Racine complète (3 images sans nouveau maillage) → tramage en tâche de fond.
    let pool = AsyncComputeTaskPool::get();
    let pretes: Vec<Entity> = s
        .attente
        .iter_mut()
        .filter_map(|(r, (_, calme))| {
            if recus.contains(r) {
                *calme = 0;
            } else {
                *calme += 1;
            }
            (*calme >= 3).then_some(*r)
        })
        .collect();
    for r in pretes {
        if let Some((morceaux, _)) = s.attente.remove(&r) {
            s.taches.push((r, pool.spawn(async move { tramer(morceaux) })));
        }
    }
    // 3) Tramages finis.
    let mut i = 0;
    while i < s.taches.len() {
        if let Some(g) = block_on(future::poll_once(&mut s.taches[i].1)) {
            let (r, _) = s.taches.swap_remove(i);
            if std::env::var("ACADEMIE_COLLISION_JOURNAL").is_ok() {
                info!("solide {r:?} : {} Ko, {:?} → {:?}", g.octets() / 1024, g.min, g.max);
            }
            s.grilles.push((r, g));
        } else {
            i += 1;
        }
    }
    // 4) Racines disparues (chunk retiré, bascule de région) : grilles libérées.
    *minuterie -= time.delta_secs();
    if *minuterie <= 0.0 {
        *minuterie = 1.0;
        s.grilles.retain(|(r, _)| racines.get(*r).is_ok());
        s.attente.retain(|r, _| racines.get(*r).is_ok());
    }
}

/// Une case occupée bloque-t-elle le passage de `y0` à `y1` (altitudes, m),
/// au-dessus d'une surface visible `sol` ? Ce qui dépasse de moins de 0,5 m
/// (dalles, bordures) est franchissable ; ce qui commence à moins de 2,5 m du
/// sol est plein jusqu'au sol (murs, troncs) ; au-dessus, on passe dessous
/// (passerelles, ailes des avions garés, houppiers).
pub(crate) fn bloque(bas: f32, haut: f32, sol: f32, y0: f32, y1: f32) -> bool {
    if haut < sol + 0.5 {
        return false;
    }
    let bas = if bas < sol + 2.5 { f32::NEG_INFINITY } else { bas - 0.25 };
    y0.max(y1) >= bas && y0.min(y1) <= haut
}

// ===========================================================================
// Points de l'avion.
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Partie {
    Roue,
    Helice,
    AileGauche,
    AileDroite,
    Fuselage,
    Empennage,
}

impl Partie {
    fn nom(self) -> &'static str {
        match self {
            Partie::Roue => "le train",
            Partie::Helice => "l'hélice",
            Partie::AileGauche => "l'aile gauche",
            Partie::AileDroite => "l'aile droite",
            Partie::Fuselage => "le fuselage",
            Partie::Empennage => "l'empennage",
        }
    }
}

/// Points surveillés d'un C172 (repère avion de `fdm` : x avant, y droite,
/// z bas, depuis le CG ; roues à z = 1,5) et s'ils signalent un contact avec le
/// sol (la queue qui frotte n'est pas un accident). Les autres avions sont mis
/// à l'échelle de leur envergure ; les roues viennent de leur train.
const POINTS: &[([f32; 3], Partie, bool)] = &[
    // Hélice : moyeu et bouts de pale.
    ([2.6, 0.0, 0.0], Partie::Helice, true),
    ([2.55, 0.0, 0.95], Partie::Helice, true),
    ([2.55, 0.0, -0.95], Partie::Helice, true),
    ([2.55, -0.95, 0.0], Partie::Helice, true),
    ([2.55, 0.95, 0.0], Partie::Helice, true),
    // Aile haute : bord d'attaque, saumons, bord de fuite.
    ([0.6, -1.5, -0.6], Partie::AileGauche, true),
    ([0.6, -3.0, -0.6], Partie::AileGauche, true),
    ([0.6, -4.3, -0.6], Partie::AileGauche, true),
    ([0.55, -5.5, -0.6], Partie::AileGauche, true),
    ([-1.1, -5.5, -0.6], Partie::AileGauche, true),
    ([-1.1, -3.0, -0.6], Partie::AileGauche, true),
    ([0.6, 1.5, -0.6], Partie::AileDroite, true),
    ([0.6, 3.0, -0.6], Partie::AileDroite, true),
    ([0.6, 4.3, -0.6], Partie::AileDroite, true),
    ([0.55, 5.5, -0.6], Partie::AileDroite, true),
    ([-1.1, 5.5, -0.6], Partie::AileDroite, true),
    ([-1.1, 3.0, -0.6], Partie::AileDroite, true),
    // Fuselage : capot, ventre, flancs, toit.
    ([1.8, 0.0, 0.6], Partie::Fuselage, true),
    ([0.0, 0.0, 1.0], Partie::Fuselage, true),
    ([0.0, -0.6, 0.2], Partie::Fuselage, true),
    ([0.0, 0.6, 0.2], Partie::Fuselage, true),
    ([-0.5, 0.0, -0.8], Partie::Fuselage, true),
    ([-2.5, 0.0, 0.6], Partie::Fuselage, false),
    // Empennage : cône, plan fixe, sommet de dérive.
    ([-4.9, 0.0, 0.15], Partie::Empennage, false),
    ([-4.6, -1.75, 0.0], Partie::Empennage, true),
    ([-4.6, 1.75, 0.0], Partie::Empennage, true),
    ([-5.2, 0.0, -1.25], Partie::Empennage, true),
];

/// Points de l'avion en (est, nord, altitude), avec leur partie et si un contact
/// avec le sol compte. Roues : à hauteur d'essieu (30 cm au-dessus du contact).
pub(crate) fn points_avion(st: &fdm::State, ac: &fdm::Aircraft) -> Vec<(Vec3, Partie, bool)> {
    let k = ac.wing_span / 10.9;
    let monde = |b: Vec3| {
        let p = st.position + st.orientation * b;
        Vec3::new(p.y, p.x, -p.z)
    };
    let mut v: Vec<(Vec3, Partie, bool)> = POINTS
        .iter()
        .map(|&(p, partie, sol)| (monde(Vec3::new(p[0] * k, p[1] * k, p[2])), partie, sol))
        .collect();
    for g in ac.gear {
        v.push((monde(g - Vec3::Z * 0.3), Partie::Roue, false));
    }
    v
}

/// Volumes d'un avion du trafic (repère Blender : X droite, Y avant, Z haut,
/// origine au CG) : centre, demi-côtés (= `trajet.rs`).
const VOLUMES_IA: [([f32; 3], [f32; 3]); 4] = [
    ([0.0, -0.28, 0.55], [5.6, 0.90, 0.25]),
    ([0.0, -1.15, -0.25], [0.6, 3.75, 0.75]),
    ([0.0, -4.55, -0.03], [1.75, 0.65, 0.12]),
    ([0.0, -4.45, 0.60], [0.15, 0.85, 0.65]),
];

/// Le point (repère Bevy) est-il dans l'avion du trafic posé en `t` ?
fn dans_avion_ia(t: &GlobalTransform, p: Vec3) -> bool {
    let l = t.affine().inverse().transform_point3(p);
    VOLUMES_IA.iter().any(|(c, d)| {
        let (c, d) = (Vec3::new(c[0], c[2], -c[1]), Vec3::new(d[0], d[2], d[1]));
        ((l - c).abs() - d).max_element() < 0.05
    })
}

/// Une partie de l'avion touche-t-elle le sol (physique) ? Sinon, l'avion
/// est-il retourné au sol ?
pub(crate) fn contact_sol(st: &fdm::State, ac: &fdm::Aircraft, au_sol: bool, sol: impl Fn(f32, f32) -> f32) -> Option<String> {
    for (p, partie, compte) in points_avion(st, ac) {
        if compte && p.z < sol(p.y, p.x) - 0.05 {
            return Some(format!("{} a touché le sol", majuscule(partie.nom())));
        }
    }
    if au_sol && (st.roll_deg().abs() > 60.0 || st.pitch_deg().abs() > 40.0) {
        return Some("l'avion s'est retourné".into());
    }
    None
}

/// Taux de chute (ft/min) au-delà duquel le train ne tient pas.
pub(crate) const CHUTE_CRASH_FPM: f32 = 1000.0;
/// Taux de chute (ft/min) d'un atterrissage dur (remarque de l'instructeur).
pub(crate) const CHUTE_DURE_FPM: f32 = 600.0;

fn minuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ===========================================================================
// Accident.
// ===========================================================================

#[derive(Resource, Default)]
pub(crate) struct Crash {
    pub(crate) actif: bool,
    pub(crate) raison: String,
    /// Secondes depuis l'accident.
    pub(crate) depuis: f32,
    nouveau: bool,
    /// Vol encadré interrompu : débriefing automatique.
    mission: bool,
    debrief_demande: bool,
    /// État au pas précédent (balayage des points entre deux pas).
    prec: Option<fdm::State>,
    au_sol: bool,
    en_l_air: f32,
    /// Point de départ du vol (Entrée : on y repart).
    depart: Option<fdm::State>,
}

/// Outils de capture qui figent l'avion n'importe où : pas d'accident.
fn detection_coupee() -> bool {
    static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *C.get_or_init(|| ["ACADEMIE_FIGE", "ACADEMIE_FIGER", "ACADEMIE_SANS_CRASH"].iter().any(|v| std::env::var(v).is_ok()))
}

/// Détecte les accidents après chaque pas de physique (planifié dans
/// `FixedUpdate`, juste après `step_flight`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn detecter_crash(
    time: Res<Time>,
    mut sim: ResMut<Sim>,
    mut crash: ResMut<Crash>,
    solides: Res<Solides>,
    racines: Query<(&Solide, &InheritedVisibility)>,
    ia: Query<(&GlobalTransform, &InheritedVisibility, &crate::circulation_aerienne::AvionIA)>,
    hd: Res<crate::hd::HdSol>,
    carte: Res<crate::carte::Carte>,
    reseau: Res<crate::trafic::Reseau>,
    mut am: ResMut<crate::career::ActiveMission>,
    mut ins: ResMut<crate::instructeur::Instructeur>,
) {
    if crash.actif || detection_coupee() {
        return;
    }
    let st = sim.0.state;
    let au_sol = sim.0.telemetry.on_ground;
    let prec = crash.prec.replace(st);
    // Premier pas, ou téléportation (nouveau vol, situation) : rien à balayer.
    let Some(prec) = prec.filter(|p| p.position.distance(st.position) < 50.0) else {
        crash.au_sol = au_sol;
        crash.en_l_air = 0.0;
        return;
    };
    let mut raison: Option<String> = None;

    // 1) Prise de terrain : taux de chute au premier contact des roues.
    if au_sol && !crash.au_sol && crash.en_l_air > 1.0 {
        let chute = -st.vertical_speed() * 196.850_4;
        if chute >= CHUTE_CRASH_FPM {
            raison = Some(format!("Atterrissage trop dur ({chute:.0} ft/min) : train arraché"));
        } else if chute >= CHUTE_DURE_FPM {
            ins.annoncer(&format!("Atterrissage dur : {chute:.0} pieds par minute. Arrondis plus tôt et plus doucement, le train n'aime pas ça."));
        }
    }
    crash.en_l_air = if au_sol { 0.0 } else { crash.en_l_air + time.delta_secs() };
    crash.au_sol = au_sol;

    // 2) Roues dans l'eau.
    let (n, e) = (st.position.x, st.position.y);
    if raison.is_none() && au_sol && crate::world::ground_height(n, e) > crate::world::terrain_height(n, e) + 0.01 {
        raison = Some("Amerrissage : l'avion a capoté dans l'eau".into());
    }

    // 3) Aile, hélice ou fuselage au sol ; retournement.
    if raison.is_none() {
        raison = contact_sol(&st, &sim.0.aircraft, au_sol, crate::world::ground_height);
    }

    // 4) Objets solides et avions du trafic, balayés depuis le pas précédent.
    if raison.is_none() {
        let avant = points_avion(&prec, &sim.0.aircraft);
        let t = carte.region.taille_chunk_m;
        'points: for ((p, partie, _), (q, _, _)) in points_avion(&st, &sim.0.aircraft).into_iter().zip(avant) {
            let mut sol = None;
            for (r, g) in &solides.grilles {
                let Some((bas, haut)) = g.case(p.x, p.y) else { continue };
                let s = *sol.get_or_insert_with(|| sol_visible(p.y, p.x, &hd, t, &reseau));
                if !bloque(bas, haut, s, q.z, p.z) {
                    continue;
                }
                let Ok((so, vis)) = racines.get(*r) else { continue };
                if so.visible_seulement && !vis.get() {
                    continue;
                }
                raison = Some(format!("{} a percuté {}", majuscule(partie.nom()), so.quoi));
                break 'points;
            }
            let pb = Vec3::new(p.x, p.z, -p.y);
            for (gt, vu, avion) in &ia {
                if vu.get() && dans_avion_ia(gt, pb) {
                    raison = Some(format!("{} a percuté l'avion {}", majuscule(partie.nom()), avion.indicatif));
                    break 'points;
                }
            }
        }
    }

    let Some(raison) = raison else { return };
    warn!("ACCIDENT : {raison}");
    crash.actif = true;
    crash.nouveau = true;
    crash.depuis = 0.0;
    crash.debrief_demande = false;
    crash.raison = raison.clone();
    // Avion immobilisé, moteur arrêté (le son s'éteint), plus de vent relatif.
    sim.0.fail_engine();
    sim.0.state.velocity = Vec3::ZERO;
    sim.0.state.ang_vel = Vec3::ZERO;
    sim.0.telemetry.airspeed = 0.0;
    crash.mission = am.active && !am.finished && am.idx.is_some();
    if crash.mission {
        crate::career::accident_mission(&mut am, &raison);
    }
    ins.alerter(&format!("Accident : {}. On coupe tout : mixture, magnétos, carburant, master, et on évacue. On en reparle au débriefing.", minuscule(&raison)));
}

/// Point de départ du vol : noté en entrant en vol (pas en sortant de la pause).
fn noter_depart(mut ev: EventReader<StateTransitionEvent<AppState>>, sim: Res<Sim>, mut crash: ResMut<Crash>) {
    for e in ev.read() {
        if e.entered == Some(AppState::Flight) && e.exited != Some(AppState::Pause) {
            // Nouveau vol (après un débriefing d'accident aussi) : on repart à neuf.
            *crash = Crash { depart: Some(sim.0.state), ..default() };
        }
    }
    if crash.depart.is_none() {
        crash.depart = Some(sim.0.state);
    }
}

#[derive(Component)]
struct Bandeau;
#[derive(Component)]
struct BandeauRaison;
#[derive(Component)]
struct BandeauAide;

fn spawn_bandeau(mut commands: Commands, fonts: Res<crate::pages::UiFonts>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(22.0),
                left: Val::Percent(0.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(10.0),
                padding: UiRect::axes(Val::Px(16.0), Val::Px(22.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.25, 0.01, 0.01, 0.78)),
            GlobalZIndex(50),
            Visibility::Hidden,
            StateScoped(AppState::Flight),
            Bandeau,
        ))
        .with_children(|b| {
            b.spawn((Text::new("ACCIDENT"), TextFont { font: fonts.ui.clone(), font_size: 64.0, ..default() }, TextColor(Color::srgb(1.0, 0.32, 0.25))));
            b.spawn((
                Text::new(""),
                TextFont { font: fonts.ui.clone(), font_size: 26.0, ..default() },
                TextColor(Color::srgb(0.98, 0.96, 0.94)),
                TextLayout::new_with_justify(JustifyText::Center),
                BandeauRaison,
            ));
            b.spawn((
                Text::new(""),
                TextFont { font: fonts.ui.clone(), font_size: 17.0, ..default() },
                TextColor(Color::srgb(0.85, 0.80, 0.78)),
                BandeauAide,
            ));
        });
}

/// Bandeau, bruit du choc, débriefing (vol encadré) ou Entrée : on repart.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn reagir_crash(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    opts: Res<crate::pages::GameOptions>,
    mut crash: ResMut<Crash>,
    mut sim: ResMut<Sim>,
    mut input: ResMut<FlightInput>,
    mut landing: ResMut<Landing>,
    mut sons: ResMut<Assets<ChocAudio>>,
    mut next: ResMut<NextState<AppState>>,
    mut bandeau: Query<&mut Visibility, With<Bandeau>>,
    mut raison: Query<&mut Text, (With<BandeauRaison>, Without<BandeauAide>)>,
    mut aide: Query<&mut Text, (With<BandeauAide>, Without<BandeauRaison>)>,
) {
    for mut v in &mut bandeau {
        v.set_if_neq(if crash.actif { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !crash.actif {
        return;
    }
    crash.depuis += time.delta_secs();
    if crash.nouveau {
        crash.nouveau = false;
        if opts.sound_on {
            commands.spawn((AudioPlayer(sons.add(ChocAudio)), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::new(0.9), ..default() }));
        }
        for mut t in &mut raison {
            t.0 = majuscule(&crash.raison);
        }
        for mut t in &mut aide {
            t.0 = if crash.mission {
                "Vol encadré interrompu — débriefing dans quelques secondes".into()
            } else {
                "Entrée : repartir du point de départ   ·   Échap : menu".into()
            };
        }
    }
    if crash.mission {
        if crash.depuis > 4.5 && !crash.debrief_demande {
            crash.debrief_demande = true;
            next.set(AppState::Debrief);
        }
        return;
    }
    if keys.just_pressed(KeyCode::Enter) {
        if let Some(d) = crash.depart {
            sim.0.state = d;
        }
        sim.0.restart_engine();
        let au_sol = sim.0.state.velocity.length() < 1.0;
        if au_sol {
            input.throttle = 0.0;
            input.parking = true;
        }
        landing.prev_ground = au_sol;
        let depart = crash.depart;
        *crash = Crash { depart, ..default() };
        info!("accident : on repart du point de départ");
    }
}

/// Outil de capture : `ACADEMIE_CAPTURES=t1,t2,…` (s depuis l'entrée en vol)
/// et `ACADEMIE_CAPTURES_DOSSIER=…` : une capture à chaque instant, puis le jeu
/// se ferme (essais de roulage et de collision, sans le pilote de démo).
fn captures_dev(
    time: Res<Time>,
    mut t: Local<f32>,
    mut faites: Local<usize>,
    mut commands: Commands,
    crash: Res<Crash>,
    sim: Res<Sim>,
    pose: Res<FlightPose>,
    mut journal: Local<f32>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok(liste) = std::env::var("ACADEMIE_CAPTURES") else { return };
    *t += time.delta_secs();
    *journal -= time.delta_secs();
    if *journal <= 0.0 {
        *journal = 1.0;
        let st = &sim.0.state;
        info!(
            "essai t={:.1} s : sol={} v={:.1} m/s h={:.2} m relevé={:.2} m roulis={:.1} tangage={:.1} accident={}",
            *t,
            sim.0.telemetry.on_ground,
            st.velocity.length(),
            st.altitude() - crate::world::ground_height(st.position.x, st.position.y),
            pose.rehausse,
            st.roll_deg(),
            st.pitch_deg(),
            if crash.actif { crash.raison.as_str() } else { "non" }
        );
    }
    let instants: Vec<f32> = liste.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let dossier = std::env::var("ACADEMIE_CAPTURES_DOSSIER").unwrap_or_else(|_| ".".into());
    if let Some(&ti) = instants.get(*faites) {
        if *t >= ti {
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dossier}/cap_{:05.1}s.png", ti)));
            *faites += 1;
        }
    } else if instants.last().is_some_and(|&l| *t > l + 3.0) {
        exit.send(AppExit::Success);
    }
}

// ===========================================================================
// Bruit du choc : synthétisé (aucun fichier), ~2,4 s.
// ===========================================================================

#[derive(Asset, TypePath)]
pub(crate) struct ChocAudio;

pub(crate) struct ChocDecoder {
    n: u32,
    rng: u32,
    lp: f32,
    craque: f32,
}

impl ChocDecoder {
    fn alea(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    }
}

const CHOC_SR: u32 = 44_100;

impl Iterator for ChocDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.n >= CHOC_SR * 12 / 5 {
            return None;
        }
        let t = self.n as f32 / CHOC_SR as f32;
        self.n += 1;
        let b = self.alea();
        // Coup sourd (grave, très bref), fracas (bruit filtré qui s'éteint),
        // tôle qui craque (impulsions de plus en plus rares).
        self.lp += (b - self.lp) * 0.06;
        let sourd = (std::f32::consts::TAU * 46.0 * t).sin() * (-t * 7.0).exp() * 0.9;
        let fracas = self.lp * 4.0 * (-t * 2.2).exp() + b * 0.35 * (-t * 14.0).exp();
        if self.alea() > 0.9985 + t * 0.0004 {
            self.craque = 0.8 * (-t * 0.9).exp();
        }
        self.craque *= 0.993;
        let x = sourd + fracas + self.craque * b;
        Some(x.clamp(-1.0, 1.0))
    }
}

impl Source for ChocDecoder {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        CHOC_SR
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(2400))
    }
}

impl Decodable for ChocAudio {
    type DecoderItem = f32;
    type Decoder = ChocDecoder;
    fn decoder(&self) -> Self::Decoder {
        ChocDecoder { n: 0, rng: 0x2545_f491, lp: 0.0, craque: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pavé (est, nord, altitude) en 12 triangles.
    fn pave(g: &mut Grille, min: Vec3, max: Vec3) {
        let c = |i: u8| Vec3::new(if i & 1 == 0 { min.x } else { max.x }, if i & 2 == 0 { min.y } else { max.y }, if i & 4 == 0 { min.z } else { max.z });
        let faces = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];
        for f in faces {
            g.triangle(c(f[0]), c(f[1]), c(f[2]));
            g.triangle(c(f[0]), c(f[2]), c(f[3]));
        }
    }

    #[test]
    fn grille_d_un_batiment() {
        let mut g = Grille::default();
        pave(&mut g, Vec3::new(10.0, 20.0, 300.0), Vec3::new(30.0, 32.0, 309.0));
        g.finir();
        // Dedans : du sol au toit (arrondi au dm).
        let (bas, haut) = g.case(20.2, 25.7).expect("case du bâtiment");
        assert!((bas - 300.0).abs() < 0.11 && (haut - 309.0).abs() < 0.11, "{bas} {haut}");
        // À 2 m du mur : libre ; contre le mur : occupé.
        assert!(g.case(32.0 + 2.0, 25.0).is_none());
        assert!(g.case(29.6, 25.0).is_some());
        assert!(g.case(-50.0, 25.0).is_none());
    }

    #[test]
    fn un_mur_vertical_est_trame() {
        let mut g = Grille::default();
        // Mur de 20 m le long de l'Est, 2 m de haut : triangles verticaux.
        let (a, b) = (Vec3::new(0.0, 5.0, 100.0), Vec3::new(20.0, 5.0, 100.0));
        g.triangle(a, b, b + Vec3::Z * 2.0);
        g.triangle(a, b + Vec3::Z * 2.0, a + Vec3::Z * 2.0);
        g.finir();
        let (bas, haut) = g.case(10.0, 5.2).expect("mur");
        assert!(bas <= 100.0 && haut >= 102.0);
        assert!(g.case(10.0, 7.5).is_none());
    }

    #[test]
    fn regles_de_passage() {
        // Bâtiment de 9 m posé au sol (sol visible 300) : bloque à 2 m, 5 m, 8 m.
        assert!(bloque(299.8, 309.0, 300.0, 302.0, 302.0));
        assert!(bloque(299.8, 309.0, 300.0, 308.0, 308.0));
        assert!(!bloque(299.8, 309.0, 300.0, 310.0, 310.0));
        // Dalle, bordure : franchissables.
        assert!(!bloque(300.0, 300.3, 300.0, 300.2, 300.2));
        // Passerelle de 4 à 6 m : on passe dessous, pas dedans.
        assert!(!bloque(304.0, 306.0, 300.0, 302.7, 302.7));
        assert!(bloque(304.0, 306.0, 300.0, 305.0, 305.0));
        // Toit fin (seule la toiture tramée) traversé entre deux pas.
        assert!(bloque(309.0, 309.0, 300.0, 309.4, 308.8));
    }

    #[test]
    fn au_sol_a_plat_pas_d_accident() {
        let ac = fdm::Aircraft::cessna_172();
        let st = fdm::State::on_ground();
        assert_eq!(contact_sol(&st, &ac, true, |_, _| 0.0), None);
        // Assiette de rotation (10°) : la queue ne compte pas, pas d'accident.
        let mut s = st;
        s.orientation = Quat::from_rotation_y(10f32.to_radians());
        assert_eq!(contact_sol(&s, &ac, true, |_, _| 0.0), None);
    }

    #[test]
    fn aile_au_sol_et_retournement() {
        let ac = fdm::Aircraft::cessna_172();
        let mut st = fdm::State::on_ground();
        // Inclinaison de 30° au sol : le saumon touche.
        st.orientation = Quat::from_rotation_x(30f32.to_radians());
        let r = contact_sol(&st, &ac, true, |_, _| 0.0).expect("aile au sol");
        assert!(r.contains("aile"), "{r}");
        // Sur le dos, à 3 m : le toit touche.
        let mut dos = fdm::State::on_ground();
        dos.orientation = Quat::from_rotation_x(std::f32::consts::PI);
        dos.position.z = -1.0;
        assert!(contact_sol(&dos, &ac, false, |_, _| 0.0).is_some());
    }

    #[test]
    fn rehausse_entiere_au_sol_nulle_en_l_air() {
        // Roues au sol (CG à 1,5 m), photo à +0,7 m : relevé de 0,7 m.
        assert!((rehausse_visee(301.5, 300.0, 300.7) - 0.7).abs() < 1e-4);
        assert_eq!(rehausse_visee(330.0, 300.0, 300.7), 0.0);
    }

    #[test]
    fn avion_du_trafic_plein() {
        let t = GlobalTransform::from(Transform::from_xyz(100.0, 301.5, -200.0));
        assert!(dans_avion_ia(&t, Vec3::new(100.0, 301.5, -200.0)));
        // Bout d'aile à 5 m sur le côté, à 0,5 m au-dessus du CG.
        assert!(dans_avion_ia(&t, Vec3::new(105.0, 302.05, -200.0)));
        assert!(!dans_avion_ia(&t, Vec3::new(108.0, 301.5, -200.0)));
    }

    #[test]
    fn choc_audio_fini() {
        let n = ChocAudio.decoder().count();
        assert_eq!(n as u32, CHOC_SR * 12 / 5);
    }
}
