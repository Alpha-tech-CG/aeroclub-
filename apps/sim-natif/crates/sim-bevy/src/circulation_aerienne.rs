//! Trafic aérien de Maya-Maya : des Diam's PI 01 roulent, attendent au point
//! d'arrêt, décollent, font le tour de piste, arrivent de l'extérieur et
//! repartent. Trois sortes de vols :
//!
//! - **tours de piste** (TN-AEB, TN-AEC, TN-AEG) : circuits avec touché ;
//! - **vol local** (TN-AEA) : parking → roulage → point d'arrêt → décollage →
//!   circuit → atterrissage → dégagement → roulage retour → parking ;
//! - **voyageurs** (TN-AED, TN-AEE, TN-AEF) : arrivée de l'extérieur (entrée à
//!   45° en vent arrière) → atterrissage → parking → départ → sortie de zone,
//!   puis retour quelques minutes plus tard.
//!
//! Règles partagées avec l'élève : on attend au point d'arrêt tant que la
//! piste est occupée ou qu'un avion est en courte finale ; en finale, on remet
//! les gaz si la piste n'est pas libre ; en fin de vent arrière, on fait un
//! 360° s'il y a déjà quelqu'un en étape de base ou en finale ; au sol, on
//! s'arrête derrière l'avion qui précède (l'élève compris). `EtatTrafic`
//! résume tout cela pour la Tour (`radio.rs`).
//!
//! Trajectoires scriptées dans le repère piste (along, lat) sur les vrais
//! taxiways d'OSM, vitesses et pentes réalistes ; pas de moteur de vol.

use bevy::prelude::*;

use crate::aerodrome::{approach05, ned_to_rwy, rwy_dir_to_ned, rwy_to_ned, rwy_len, thr05};
use crate::flight::Sim;
use crate::world::field_elev;

/// Point de trajectoire : repère piste (m), hauteur au-dessus du terrain (m),
/// vitesse (kt) en ce point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct P {
    pub(crate) a: f32,
    pub(crate) l: f32,
    pub(crate) h: f32,
    pub(crate) kt: f32,
}

const fn p(a: f32, l: f32, h: f32, kt: f32) -> P {
    P { a, l, h, kt }
}

/// Tour de piste main gauche (piste 05) à 1 000 ft sol, de la fin de montée
/// initiale jusqu'au début de la finale. Indices : 0-2 montée et vent
/// traversier, 3-6 vent arrière, 7-9 étape de base, 10 début de finale.
const CIRCUIT: &[P] = &[
    p(700.0, 0.0, 250.0, 75.0),
    p(1100.0, -150.0, 290.0, 80.0),
    p(1250.0, -500.0, 305.0, 85.0),
    p(1150.0, -1000.0, 305.0, 90.0),
    p(500.0, -1100.0, 305.0, 95.0),
    p(-1000.0, -1100.0, 305.0, 95.0),
    p(-2600.0, -1100.0, 300.0, 90.0),
    p(-3100.0, -1000.0, 250.0, 80.0),
    p(-3450.0, -650.0, 190.0, 75.0),
    p(-3500.0, -250.0, 140.0, 72.0),
    p(-3350.0, 0.0, 110.0, 70.0),
];
/// Indice du point du circuit où commence l'étape de base.
const DEBUT_BASE: usize = 6;
/// Finale (plan de 3°) jusqu'au toucher des roues.
const FINALE: &[P] = &[p(-3350.0, 0.0, 110.0, 70.0), p(-1646.0, 0.0, 15.0, 65.0), p(-1246.0, 0.0, 0.0, 58.0)];
/// Point d'arrêt A1 (seuil 05) → alignement.
pub(crate) const ALIGNEMENT: &[P] = &[p(-1637.0, 92.0, 0.0, 4.0), p(-1637.0, 44.0, 0.0, 8.0), p(-1615.0, 8.0, 0.0, 8.0), p(-1595.0, 0.0, 0.0, 4.0)];
/// Décollage depuis l'alignement jusqu'au début du circuit.
const DECOLLAGE: &[P] = &[p(-1595.0, 0.0, 0.0, 4.0), p(-1200.0, 0.0, 0.0, 58.0), p(-1050.0, 0.0, 8.0, 65.0), p(-300.0, 0.0, 120.0, 72.0), p(700.0, 0.0, 250.0, 75.0)];
/// Sortie de zone après le décollage (dans l'axe, vers le nord-est).
const SORTIE: &[P] = &[p(700.0, 0.0, 250.0, 75.0), p(3000.0, 200.0, 550.0, 95.0), p(6500.0, 900.0, 760.0, 105.0), p(10_000.0, 1800.0, 800.0, 110.0)];
/// Arrivée de l'extérieur : entrée à 45° dans la vent arrière.
const ARRIVEE: &[P] = &[p(3500.0, -8000.0, 760.0, 110.0), p(1200.0, -3200.0, 450.0, 100.0), p(0.0, -1100.0, 305.0, 95.0), p(-1000.0, -1100.0, 305.0, 95.0)];
/// Toucher puis redécollage (touch-and-go).
const TOUCHE: &[P] = &[p(-1246.0, 0.0, 0.0, 58.0), p(-700.0, 0.0, 0.0, 55.0), p(-500.0, 0.0, 5.0, 62.0), p(200.0, 0.0, 110.0, 72.0), p(700.0, 0.0, 250.0, 75.0)];
/// Atterrissage complet, dégagement par la bretelle A3 (+691 m).
const DEGAGEMENT: &[P] = &[
    p(-1246.0, 0.0, 0.0, 58.0),
    p(-400.0, 0.0, 0.0, 30.0),
    p(450.0, 0.0, 0.0, 15.0),
    p(652.0, 2.0, 0.0, 10.0),
    p(692.0, 50.0, 0.0, 10.0),
    p(691.0, 92.0, 0.0, 8.0),
    p(691.0, 212.0, 0.0, 12.0),
];
/// Remise de gaz en finale : on remonte dans l'axe et on refait le circuit.
const REMISE_GAZ: &[P] = &[p(-1700.0, 0.0, 60.0, 70.0), p(-300.0, 0.0, 180.0, 75.0), p(700.0, 0.0, 250.0, 75.0)];

/// Roulage du parking au point d'arrêt A1 (aire → B → B1 → A → A1).
pub(crate) fn roulage_aller(place: (f32, f32)) -> Vec<P> {
    vec![
        p(place.0, place.1 - 2.0, 0.0, 3.0),
        p(place.0, 440.0, 0.0, 12.0),
        p(-852.0, 435.0, 0.0, 14.0),
        p(-852.0, 212.0, 0.0, 14.0),
        p(-1386.0, 212.0, 0.0, 15.0),
        p(-1582.0, 212.0, 0.0, 12.0),
        p(-1637.0, 167.0, 0.0, 10.0),
        p(-1637.0, 92.0, 0.0, 3.0),
    ]
}

/// Roulage retour de A3 au parking (A → B2 → B → aire).
fn roulage_retour(place: (f32, f32)) -> Vec<P> {
    vec![
        p(691.0, 212.0, 0.0, 12.0),
        p(-226.0, 212.0, 0.0, 15.0),
        p(-226.0, 400.0, 0.0, 12.0),
        p(-230.0, 435.0, 0.0, 10.0),
        p(place.0, 440.0, 0.0, 8.0),
        p(place.0, place.1 - 2.0, 0.0, 3.0),
    ]
}

// ---------------------------------------------------------------------------
// Piste 23 : les trajectoires en vol sont celles de la 05 retournées (demi-tour
// autour du centre de piste) ; au sol, roulage propre (le taxiway parallèle
// s'arrête à A3 : on remonte la piste jusqu'au seuil 23).
// ---------------------------------------------------------------------------
use crate::aerodrome::Piste;

/// Route de la 05 → route équivalente pour la piste `piste`.
fn pour(piste: Piste, r: &[P]) -> Vec<P> {
    r.iter()
        .map(|q| {
            let (a, l) = piste.local(q.a, q.l);
            P { a, l, ..*q }
        })
        .collect()
}

/// Roulage du parking au point d'arrêt A3 (aire → B1 → B → A3), pour la 23.
pub(crate) fn roulage_aller_23(place: (f32, f32)) -> Vec<P> {
    vec![
        p(place.0, place.1 - 2.0, 0.0, 3.0),
        p(place.0, 440.0, 0.0, 12.0),
        p(-230.0, 435.0, 0.0, 12.0),
        p(-226.0, 400.0, 0.0, 12.0),
        p(-226.0, 212.0, 0.0, 14.0),
        p(691.0, 212.0, 0.0, 15.0),
        p(691.0, 167.0, 0.0, 10.0),
        p(691.0, 92.0, 0.0, 3.0),
    ]
}

/// A3 → remontée de piste jusqu'au seuil 23, demi-tour, alignement.
pub(crate) const ALIGNEMENT_23: &[P] = &[
    p(691.0, 92.0, 0.0, 4.0),
    p(691.0, 44.0, 0.0, 8.0),
    p(712.0, 8.0, 0.0, 8.0),
    p(780.0, 0.0, 0.0, 12.0),
    p(1520.0, 0.0, 0.0, 12.0),
    p(1585.0, 12.0, 0.0, 6.0),
    p(1620.0, 0.0, 0.0, 4.0),
    p(1600.0, -10.0, 0.0, 4.0),
    p(1595.0, 0.0, 0.0, 4.0),
];

/// Atterrissage complet sur la 23, dégagement par la bretelle B2 (−226 m).
const DEGAGEMENT_23: &[P] = &[
    p(1246.0, 0.0, 0.0, 58.0),
    p(400.0, 0.0, 0.0, 30.0),
    p(-120.0, 0.0, 0.0, 15.0),
    p(-190.0, 2.0, 0.0, 10.0),
    p(-226.0, 50.0, 0.0, 10.0),
    p(-226.0, 92.0, 0.0, 8.0),
    p(-226.0, 212.0, 0.0, 12.0),
];

/// Roulage retour de B2 au parking (pour la 23).
fn roulage_retour_23(place: (f32, f32)) -> Vec<P> {
    vec![
        p(-226.0, 212.0, 0.0, 12.0),
        p(-226.0, 400.0, 0.0, 12.0),
        p(-230.0, 435.0, 0.0, 10.0),
        p(place.0, 440.0, 0.0, 8.0),
        p(place.0, place.1 - 2.0, 0.0, 3.0),
    ]
}

/// Nouvelle route quand la piste en service change : en vol, rejoindre la vent
/// arrière de la nouvelle piste ; au point d'arrêt ou au roulage aller, rouler
/// (par le taxiway B) vers le point d'arrêt de la nouvelle piste. Les autres
/// (parking, roulage retour, sortie, absents, atterrissage en cours) continuent.
fn rejoindre(pi: Piste, av: &AvionIA) -> Option<(Vec<P>, Phase)> {
    let q = av.pos;
    match av.phase {
        Phase::Circuit | Phase::Espacement | Phase::Arrivee | Phase::RemiseGaz => {
            // Entrée à 45° dans la vent arrière, puis le reste du circuit.
            let c = pour(pi, &CIRCUIT[4..]);
            let (a, l) = pi.local(q.a, q.l);
            let mut r = vec![q];
            if l > -600.0 {
                // Du mauvais côté : on contourne par le travers du terrain.
                let (ea, el) = pi.local(a.clamp(-1_500.0, 1_500.0), -2_200.0);
                r.push(P { a: ea, l: el, h: q.h.max(250.0), kt: 95.0 });
            }
            r.extend(c);
            Some((r, Phase::Circuit))
        }
        Phase::Finale if q.h > 30.0 => {
            let mut r = vec![q];
            r.extend(pour(pi, &CIRCUIT[4..]));
            Some((r, Phase::Circuit))
        }
        Phase::PointArret | Phase::RoulageAller if q.h < 1.0 => {
            let cible = if pi == Piste::P23 { (691.0, 92.0) } else { (-1637.0, 92.0) };
            if (q.a - cible.0).abs() < 1.0 && (q.l - cible.1).abs() < 3.0 {
                return None;
            }
            let r = vec![p(q.a, q.l, 0.0, 3.0), p(q.a, 212.0, 0.0, 12.0), p(cible.0, 212.0, 0.0, 15.0), p(cible.0, 167.0, 0.0, 10.0), p(cible.0, cible.1, 0.0, 3.0)];
            Some((r, Phase::RoulageAller))
        }
        _ => None,
    }
}

/// 360° par la droite (rayon 700 m) depuis le point `c` de la vent arrière,
/// du côté extérieur du circuit (lat plus négatif), puis retour au même point.
fn orbite(c: P) -> Vec<P> {
    let r = 700.0;
    let centre = (c.a, c.l - r);
    (0..=12)
        .map(|k| {
            let ang = k as f32 / 12.0 * std::f32::consts::TAU;
            p(centre.0 - r * ang.sin(), centre.1 + r * ang.cos(), c.h, c.kt)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    /// Tours de piste avec touché.
    Piste,
    /// Vol local depuis le parking.
    Local,
    /// Arrive de l'extérieur, se pose, se gare, repart hors de la zone.
    Voyage,
}

/// Ce que fait l'avion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    Parking,
    RoulageAller,
    PointArret,
    Alignement,
    Decollage,
    Circuit,
    Espacement,
    Finale,
    Toucher,
    Degagement,
    RoulageRetour,
    RemiseGaz,
    SortieZone,
    Absent,
    Arrivee,
}

#[derive(Component)]
pub(crate) struct AvionIA {
    pub(crate) indicatif: &'static str,
    mode: Mode,
    place: (f32, f32),
    pub(crate) phase: Phase,
    route: Vec<P>,
    /// Segment en cours et distance parcourue sur ce segment (m).
    seg: usize,
    fait: f32,
    attente: f32,
    cap: f32,
    incl: f32,
    /// Pente de la trajectoire (°, + en montée) et assiette affichée (°, lissée).
    pente: f32,
    assiette: f32,
    pub(crate) pos: P,
    annonce_vent_arriere: bool,
    espacement_vu: bool,
    /// Indice du dernier point d'alignement (avant la course au décollage).
    fin_alignement: usize,
}

impl AvionIA {
    /// Place de parking (along, lat) de cet avion.
    pub(crate) fn place(&self) -> (f32, f32) {
        self.place
    }
}

/// Racine de la scène 3D d'un avion du trafic (pour `marque.rs` : logo).
#[derive(Component)]
pub(crate) struct SceneIA;

/// Résumé du trafic pour la Tour.
#[derive(Resource, Default, Debug, Clone)]
pub(crate) struct EtatTrafic {
    /// Un avion du trafic occupe (ou s'apprête à occuper) la piste.
    pub(crate) piste_occupee: Option<&'static str>,
    /// Avion du trafic le plus proche en finale : indicatif, distance au seuil (m).
    pub(crate) en_finale: Option<(&'static str, f32)>,
    /// Avions du trafic en étape de base ou en finale (devant l'élève).
    pub(crate) devant: u32,
    /// Avion qui attend au point d'arrêt.
    pub(crate) au_point_arret: Option<&'static str>,
}

/// Piste réservée par un avion du trafic (alignement, décollage, atterrissage).
#[derive(Resource, Default)]
struct Reservation(Option<Entity>);

pub(crate) struct CirculationAeriennePlugin;

impl Plugin for CirculationAeriennePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EtatTrafic>()
            .init_resource::<Reservation>()
            .add_systems(crate::monde::ConstruireMonde, creer_trafic)
            .add_systems(Update, (avancer_trafic, preparer_scenes, portee_ia));
    }
}

fn creer_trafic(mut commands: Commands, assets: Res<AssetServer>) {
    if std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "avions") {
        return;
    }
    // Trajectoires (finale, alignement, bretelles, roulage par A/B) relevées sur
    // la piste de Maya-Maya : ailleurs, pas de trafic tant qu'elles ne sont pas
    // calculées pour chaque aérodrome (étape M5 de docs/monde-congo.md).
    if crate::region::r().id != crate::region::REGION_DEFAUT {
        info!("trafic aérien : pas encore de trajectoires pour {}", crate::region::r().oaci);
        return;
    }
    let Some(spec) = crate::fleet::modele("C172") else { return };
    let pl = crate::aerodrome::places_parking();
    // (indicatif, mode, place, phase de départ, indice de départ dans la route, attente s)
    let avions = [
        ("TN-AEA", Mode::Local, pl[1], Phase::Parking, 0usize, 40.0),
        ("TN-AEB", Mode::Piste, pl[2], Phase::Circuit, 2, 0.0),
        ("TN-AEC", Mode::Piste, pl[3], Phase::Circuit, 8, 0.0),
        ("TN-AEG", Mode::Piste, pl[3], Phase::Circuit, 5, 0.0),
        ("TN-AED", Mode::Voyage, pl[4], Phase::Arrivee, 0, 0.0),
        ("TN-AEE", Mode::Voyage, pl[5], Phase::Parking, 0, 150.0),
        ("TN-AEF", Mode::Voyage, pl[6], Phase::Absent, 0, 240.0),
    ];
    for (indicatif, mode, place, phase, depart, attente) in avions {
        let route = match phase {
            Phase::Circuit => CIRCUIT.to_vec(),
            Phase::Arrivee => ARRIVEE.to_vec(),
            _ => vec![p(place.0, place.1 - 2.0, 0.0, 0.0)],
        };
        let i = depart.min(route.len().saturating_sub(2));
        let avion = AvionIA {
            indicatif,
            mode,
            place,
            phase,
            pos: route[i],
            route,
            seg: i,
            fait: 0.0,
            attente,
            cap: 230.0,
            incl: 0.0,
            pente: 0.0,
            assiette: 0.0,
            annonce_vent_arriere: false,
            espacement_vu: false,
            fin_alignement: ALIGNEMENT.len() - 1,
        };
        let vis = if phase == Phase::Absent { Visibility::Hidden } else { Visibility::Inherited };
        commands
            .spawn((Transform::default(), vis, avion, Name::new(indicatif)))
            .with_children(|c| {
                c.spawn((SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(spec.fichier.clone()))), Transform::default(), SceneIA));
            });
    }
}

/// Hauteur du centre de gravité au-dessus du sol, roues posées (m).
fn hauteur_cg() -> f32 {
    fdm::State::on_ground().altitude()
}

fn v3(q: P) -> Vec3 {
    Vec3::new(q.a, q.l, q.h)
}

/// Inclinaison des virages du trafic (°).
const INCLINAISON_VIRAGE: f32 = 25.0;

/// Demi-longueur (m) du virage arrondi au point intérieur `i` de la route :
/// rayon d'un virage coordonné à la vitesse du point (V² / g·tan φ), quelques
/// mètres au roulage, multiplié par tan(θ/2) pour un changement de cap θ.
/// En vol, un minimum adoucit aussi les cassures de pente.
fn arrondi(r: &[P], i: usize) -> f32 {
    if i == 0 || i + 1 >= r.len() {
        return 0.0;
    }
    let (a, b, c) = (v3(r[i - 1]), v3(r[i]), v3(r[i + 1]));
    let (l_in, l_out) = ((b - a).length(), (c - b).length());
    let (u_in, u_out) = (Vec2::new(b.x - a.x, b.y - a.y), Vec2::new(c.x - b.x, c.y - b.y));
    let theta = match (u_in.try_normalize(), u_out.try_normalize()) {
        (Some(x), Some(y)) => x.dot(y).clamp(-1.0, 1.0).acos(),
        _ => 0.0,
    };
    let v = r[i].kt * 0.514_44;
    let en_vol = r[i].h > 15.0;
    let rayon = if en_vol { v * v / (9.81 * INCLINAISON_VIRAGE.to_radians().tan()) } else { 6.0 };
    let mut d = rayon * (theta / 2.0).min(1.3).tan();
    if en_vol {
        d = d.max(l_in.min(l_out).min(500.0) * 0.3);
    }
    d.min(0.45 * l_in.min(l_out))
}

/// Point et direction sur le segment `seg` à `fait` m de son début. Près d'un
/// point intérieur, l'avion suit une courbe (Bézier quadratique, contrôle au
/// coin) au lieu de l'angle vif : il anticipe le virage et la mise en palier
/// comme un pilote, et reste du côté intérieur (jamais d'écart vers l'extérieur).
fn courbe(r: &[P], seg: usize, fait: f32) -> (Vec3, Vec3) {
    let (a, b) = (v3(r[seg]), v3(r[seg + 1]));
    let long = (b - a).length().max(0.01);
    let u = (b - a) / long;
    let bezier = |i: usize, d: f32, t: f32| {
        let c = v3(r[i]);
        let entree = c - (c - v3(r[i - 1])).normalize_or_zero() * d;
        let sortie = c + (v3(r[i + 1]) - c).normalize_or_zero() * d;
        let pos = entree * (1.0 - t) * (1.0 - t) + c * 2.0 * t * (1.0 - t) + sortie * t * t;
        let der = (c - entree) * 2.0 * (1.0 - t) + (sortie - c) * 2.0 * t;
        (pos, der)
    };
    let d0 = arrondi(r, seg);
    if d0 > 0.0 && fait < d0 {
        return bezier(seg, d0, (d0 + fait) / (2.0 * d0));
    }
    let d1 = arrondi(r, seg + 1);
    if d1 > 0.0 && fait > long - d1 {
        return bezier(seg + 1, d1, (fait - (long - d1)) / (2.0 * d1));
    }
    (a + u * fait, u)
}

/// Avance le long de la route : renvoie la position, la direction (repère
/// piste) et vrai quand la route est finie. `dt = 0` : immobile.
fn avancer(av: &mut AvionIA, dt: f32) -> (P, Vec2, bool) {
    let r = &av.route;
    if r.len() < 2 {
        return (r[0], Vec2::Y, true);
    }
    let mut seg = av.seg.min(r.len() - 2);
    let mut fait = av.fait;
    loop {
        let (a, b) = (r[seg], r[seg + 1]);
        let long = (v3(b) - v3(a)).length().max(0.01);
        let f = (fait / long).clamp(0.0, 1.0);
        let kt = a.kt + (b.kt - a.kt) * f;
        if dt > 0.0 {
            fait += kt.max(2.0) * 0.514_44 * dt;
        }
        if fait < long {
            av.seg = seg;
            av.fait = fait;
            let (pos, der) = courbe(r, seg, fait);
            let horiz = Vec2::new(der.x, der.y);
            av.pente = der.z.atan2(horiz.length().max(1e-3)).to_degrees();
            let q = P { a: pos.x, l: pos.y, h: pos.z.max(0.0), kt };
            let corde = Vec2::new(b.a - a.a, b.l - a.l).normalize_or(Vec2::X);
            return (q, horiz.try_normalize().unwrap_or(corde), false);
        }
        fait -= long;
        seg += 1;
        if seg + 1 >= r.len() {
            av.seg = r.len() - 2;
            av.fait = 0.0;
            av.pente = 0.0;
            let d = Vec2::new(b.a - a.a, b.l - a.l).normalize_or(Vec2::X);
            return (b, d, true);
        }
    }
}

/// Vrai si un avion au sol est sur la piste.
fn sur_piste(q: &P) -> bool {
    q.h < 3.0 && q.l.abs() < 30.0 && q.a.abs() < rwy_len() / 2.0 + 60.0
}

/// En étape de base ou en finale (prioritaire pour l'atterrissage).
fn en_base_ou_finale(av: &AvionIA) -> bool {
    av.phase == Phase::Finale || av.phase == Phase::Circuit && av.seg >= DEBUT_BASE
}

/// Nouvelle route.
fn nouvelle(av: &mut AvionIA, route: Vec<P>, phase: Phase) {
    av.route = route;
    av.seg = 0;
    av.fait = 0.0;
    av.phase = phase;
}

#[allow(clippy::too_many_arguments)]
fn avancer_trafic(
    time: Res<Time>,
    sim: Res<Sim>,
    piste: Res<crate::aerodrome::Piste>,
    in_flight: Res<crate::pages::InFlight>,
    mut res: ResMut<Reservation>,
    mut etat: ResMut<EtatTrafic>,
    mut radio: ResMut<crate::radio::Radio>,
    mut avions: Query<(Entity, &mut AvionIA, &mut Transform, &mut Visibility)>,
    mut piste_avant: Local<Option<Piste>>,
) {
    let tour_ = crate::region::r().nom_tour();
    let sol_ = crate::region::r().nom_sol();
    let dt = time.delta_secs().min(0.1);
    let pi = *piste;
    let num = pi.numero();
    // Changement de piste en service : chacun rejoint le circuit (ou le point
    // d'arrêt) de la nouvelle piste depuis là où il est.
    if piste_avant.is_some_and(|p| p != pi) || piste_avant.is_none() && pi != Piste::P05 {
        for (_, mut av, _, _) in &mut avions {
            if let Some((route, phase)) = rejoindre(pi, &av) {
                nouvelle(&mut av, route, phase);
            }
        }
    }
    *piste_avant = Some(pi);
    // L'élève : sur la piste au sol, en finale, et sa position au sol.
    let s = &sim.0.state;
    let (n, e) = (s.position.x, s.position.y);
    let (pa, pl) = ned_to_rwy(n, e);
    let au_sol = sim.0.telemetry.on_ground;
    let eleve_sur_piste = in_flight.0 && au_sol && pl.abs() < 30.0 && pa.abs() < rwy_len() / 2.0 + 60.0;
    let (n5, e5) = pi.vers_05(n, e);
    let app = approach05(n5, e5, s.altitude());
    let eleve_en_finale = in_flight.0 && !au_sol && (0.0..4_000.0).contains(&app.to_td) && app.lat.abs() < 300.0 && s.altitude() - field_elev() < 450.0;
    let eleve_sol = (in_flight.0 && au_sol).then_some(Vec2::new(pa, pl));

    // Photo du trafic avant de bouger (pour décider qui attend).
    let mut ia_sur_piste = None;
    let mut ia_finale: Option<(&'static str, f32)> = None;
    let mut devant = 0;
    let mut au_point = None;
    let mut au_sol_ia: Vec<(Entity, Vec2, Vec2)> = Vec::new();
    let mut base_finale: Vec<Entity> = Vec::new();
    for (ent, av, _, _) in &avions {
        if av.phase == Phase::Absent {
            continue;
        }
        if sur_piste(&av.pos) || matches!(av.phase, Phase::Alignement | Phase::Decollage) && av.pos.h < 30.0 {
            ia_sur_piste = Some(av.indicatif);
        }
        if av.phase == Phase::Finale {
            let d = thr05() - pi.local(av.pos.a, av.pos.l).0;
            if ia_finale.is_none_or(|(_, x)| d < x) {
                ia_finale = Some((av.indicatif, d));
            }
        }
        if en_base_ou_finale(&av) {
            devant += 1;
            base_finale.push(ent);
        }
        if av.phase == Phase::PointArret {
            au_point = Some(av.indicatif);
        }
        if av.pos.h < 1.0 && !sur_piste(&av.pos) {
            let ici = Vec2::new(av.pos.a, av.pos.l);
            let dir = av.route.get(av.seg + 1).map(|b| (Vec2::new(b.a, b.l) - ici).normalize_or(Vec2::ZERO)).unwrap_or(Vec2::ZERO);
            au_sol_ia.push((ent, ici, dir));
        }
    }
    *etat = EtatTrafic { piste_occupee: ia_sur_piste, en_finale: ia_finale, devant, au_point_arret: au_point };
    // La réservation se libère quand son avion a quitté la piste (en l'air ou dégagé).
    if let Some(r) = res.0 {
        let libre = avions
            .get(r)
            .map(|(_, av, _, _)| !(sur_piste(&av.pos) || matches!(av.phase, Phase::Alignement | Phase::Decollage | Phase::Finale | Phase::Toucher) && av.pos.h < 40.0))
            .unwrap_or(true);
        if libre {
            res.0 = None;
        }
    }

    // `ACADEMIE_TRAFIC_JOURNAL=1` : positions du trafic toutes les 10 s (essais).
    let journal = std::env::var("ACADEMIE_TRAFIC_JOURNAL").is_ok() && (time.elapsed_secs() / 10.0).floor() != ((time.elapsed_secs() - dt) / 10.0).floor();
    for (ent, mut av, mut t, mut vis) in &mut avions {
        let ind = av.indicatif;
        if journal && av.phase != Phase::Absent {
            info!("trafic {ind} : {:?} along {:.0} lat {:.0} h {:.0} cap {:.0}", av.phase, av.pos.a, av.pos.l, av.pos.h, av.cap);
        }
        // --- Phases d'attente. ---
        match av.phase {
            Phase::Absent => {
                av.attente -= dt;
                if av.attente > 0.0 {
                    continue;
                }
                nouvelle(&mut av, pour(pi, ARRIVEE), Phase::Arrivee);
                *vis = Visibility::Inherited;
                radio.trafic(
                    Some(format!("{tour_}, {ind}, Diam's PI 01, à 10 kilomètres, 2500 pieds, pour un atterrissage")),
                    format!("{ind}, intégrez vent arrière main gauche piste {num}, rappelez vent arrière."),
                );
            }
            Phase::Parking => {
                av.attente -= dt;
                if av.attente <= 0.0 {
                    let place = av.place;
                    if pi == Piste::P23 {
                        nouvelle(&mut av, roulage_aller_23(place), Phase::RoulageAller);
                        radio.trafic(None, format!("{ind}, {sol_}, roulez point d'arrêt A3 piste 23 via B2 et B, remontée de piste autorisée."));
                    } else {
                        nouvelle(&mut av, roulage_aller(place), Phase::RoulageAller);
                        radio.trafic(None, format!("{ind}, {sol_}, roulez point d'arrêt A1 piste 05 via B, B1 et A."));
                    }
                }
            }
            Phase::PointArret => {
                let piste_libre = !eleve_sur_piste && ia_sur_piste.is_none() && res.0.is_none_or(|r| r == ent);
                let finale_libre = !eleve_en_finale && ia_finale.is_none_or(|(_, d)| d > 4_000.0);
                av.attente += dt;
                if piste_libre && finale_libre && av.attente > 8.0 {
                    res.0 = Some(ent);
                    let (point, aligne) = if pi == Piste::P23 { ("A3", ALIGNEMENT_23) } else { ("A1", ALIGNEMENT) };
                    radio.trafic(Some(format!("{ind}, point d'arrêt {point}, prêt au départ")), format!("{ind}, alignez-vous piste {num}, autorisé décollage."));
                    av.fin_alignement = aligne.len() - 1;
                    nouvelle(&mut av, [aligne, &pour(pi, DECOLLAGE)[1..]].concat(), Phase::Alignement);
                }
            }
            _ => {}
        }
        if matches!(av.phase, Phase::Parking | Phase::PointArret) {
            poser(&mut av, &mut t, dt, None);
            continue;
        }
        // --- Courte finale : piste occupée → remise de gaz. ---
        if av.phase == Phase::Finale {
            let dist = thr05() - pi.local(av.pos.a, av.pos.l).0;
            let occupee = eleve_sur_piste || ia_sur_piste.is_some_and(|i| i != ind) || res.0.is_some_and(|r| r != ent);
            if dist < 1_500.0 && occupee {
                radio.trafic(Some(format!("{ind}, remise de gaz")), format!("{ind}, reçu, piste occupée, refaites un circuit."));
                let depuis = av.pos;
                nouvelle(&mut av, [&[depuis][..], &pour(pi, REMISE_GAZ)].concat(), Phase::RemiseGaz);
            } else if dist < 1_500.0 && res.0.is_none() {
                res.0 = Some(ent);
            }
        }
        // --- Espacement : en fin de vent arrière, 360° si la base ou la finale est prise. ---
        if av.phase == Phase::Circuit && av.seg == DEBUT_BASE - 1 && !av.espacement_vu {
            av.espacement_vu = true;
            let occupe = eleve_en_finale || base_finale.iter().any(|&o| o != ent);
            if occupe {
                radio.trafic(None, format!("{ind}, effectuez un 360 par la droite en vent arrière, trafic en finale."));
                let reste: Vec<P> = av.route[av.seg + 1..].to_vec();
                // L'orbite se construit dans le repère de la piste en service.
                let (a, l) = pi.local(av.pos.a, av.pos.l);
                let mut r = pour(pi, &orbite(P { a, l, ..av.pos }));
                r.extend(reste);
                nouvelle(&mut av, r, Phase::Espacement);
            }
        }
        // --- Au sol : on s'arrête derrière l'avion qui précède. ---
        let mut pas = dt;
        if av.pos.h < 1.0 && !sur_piste(&av.pos) {
            let ici = Vec2::new(av.pos.a, av.pos.l);
            let dir = av.route.get(av.seg + 1).map(|b| (Vec2::new(b.a, b.l) - ici).normalize_or(Vec2::ZERO)).unwrap_or(Vec2::ZERO);
            let gene = |autre: Vec2| {
                let d = autre - ici;
                d.length() < 45.0 && d.dot(dir) > 5.0
            };
            // Face à face (chacun voit l'autre devant, après un changement de
            // piste) : l'un des deux passe, sinon ils s'attendraient sans fin.
            let face_a_face = |autre: Vec2, sa_dir: Vec2| (ici - autre).dot(sa_dir) > 5.0;
            if au_sol_ia.iter().any(|&(o, q, d)| o != ent && gene(q) && !(face_a_face(q, d) && ent < o)) || eleve_sol.is_some_and(gene) {
                pas = 0.0;
            }
        }
        let (q, dir, fini) = avancer(&mut av, pas);
        av.pos = q;
        if av.phase == Phase::Alignement && av.seg >= av.fin_alignement {
            av.phase = Phase::Decollage;
        }
        let (qa, ql) = pi.local(q.a, q.l);
        if matches!(av.phase, Phase::Circuit | Phase::Arrivee) && !av.annonce_vent_arriere && ql < -900.0 && qa < 200.0 {
            av.annonce_vent_arriere = true;
            let quoi = if av.mode == Mode::Piste { "pour un touché" } else { "pour un complet" };
            let rang = if devant == 0 { "numéro 1".to_string() } else { format!("numéro {}", devant + 1) };
            radio.trafic(Some(format!("{ind}, vent arrière {num} {quoi}")), format!("{ind}, {rang}, rappelez en finale."));
        }
        if fini {
            let place = av.place;
            let (route, phase) = match av.phase {
                Phase::RoulageAller => (vec![q], Phase::PointArret),
                Phase::Alignement | Phase::Decollage if av.mode == Mode::Voyage => {
                    let ou = if pi == Piste::P23 { "sud-ouest" } else { "nord-est" };
                    radio.trafic(Some(format!("{ind}, quitte la zone par le {ou}, 2500 pieds")), format!("{ind}, reçu, au revoir."));
                    (pour(pi, SORTIE), Phase::SortieZone)
                }
                Phase::Alignement | Phase::Decollage | Phase::Toucher | Phase::RemiseGaz => (pour(pi, CIRCUIT), Phase::Circuit),
                Phase::Arrivee => {
                    let mut r = pour(pi, &CIRCUIT[5..]);
                    r.insert(0, q);
                    (r, Phase::Circuit)
                }
                Phase::Circuit | Phase::Espacement => {
                    let quoi = if av.mode == Mode::Piste { "touché" } else { "atterrissage" };
                    let occupee = eleve_sur_piste || ia_sur_piste.is_some_and(|i| i != ind);
                    let reponse = if occupee { format!("{ind}, continuez l'approche, piste occupée.") } else { format!("{ind}, piste {num}, autorisé {quoi}.") };
                    radio.trafic(Some(format!("{ind}, en finale {num}")), reponse);
                    av.annonce_vent_arriere = false;
                    av.espacement_vu = false;
                    (pour(pi, FINALE), Phase::Finale)
                }
                Phase::Finale if av.mode == Mode::Piste => (pour(pi, TOUCHE), Phase::Toucher),
                // Le dégagement dépend de la piste où l'avion s'est posé (dernier point de sa finale).
                Phase::Finale if q.a > 0.0 => (DEGAGEMENT_23.to_vec(), Phase::Degagement),
                Phase::Finale => (DEGAGEMENT.to_vec(), Phase::Degagement),
                Phase::Degagement if q.a < 0.0 => (roulage_retour_23(place), Phase::RoulageRetour),
                Phase::Degagement => (roulage_retour(place), Phase::RoulageRetour),
                Phase::RoulageRetour => (vec![q], Phase::Parking),
                Phase::SortieZone => (vec![q], Phase::Absent),
                Phase::Parking | Phase::PointArret | Phase::Absent => (vec![q], av.phase),
            };
            av.attente = match phase {
                Phase::Parking => 120.0,
                Phase::Absent => 200.0,
                _ => 0.0,
            };
            if phase == Phase::Absent {
                *vis = Visibility::Hidden;
            }
            nouvelle(&mut av, route, phase);
        }
        poser(&mut av, &mut t, dt, Some(dir));
    }
}

/// Incidence de vol (°) selon la vitesse : plus on vole lentement, plus
/// l'aile doit être cabrée pour porter (≈ 2° en croisière, ≈ 6° en finale).
fn incidence(kt: f32) -> f32 {
    (2.0 + (95.0 - kt) * 0.13).clamp(1.0, 8.0)
}

/// Place l'avion (position, cap lissé, inclinaison en virage, assiette).
fn poser(av: &mut AvionIA, t: &mut Transform, dt: f32, dir: Option<Vec2>) {
    let q = av.pos;
    let (n, e) = rwy_to_ned(q.a, q.l);
    let en_vol = q.h > 1.5;
    if let Some(d) = dir {
        let (dn, de) = rwy_dir_to_ned(d.x, d.y);
        let cible = de.atan2(dn).to_degrees();
        let ecart = crate::aerodrome::heading_delta(cible, av.cap);
        // La trajectoire est déjà arrondie : le nez la suit de près. Au sol on
        // pivote sur la roulette, en vol le taux reste celui d'un virage.
        let taux = if en_vol { 12.0 } else { 40.0 };
        let pas = ecart.clamp(-taux * dt, taux * dt);
        av.cap = (av.cap + pas).rem_euclid(360.0);
        // Virage coordonné : tan(inclinaison) = V·ω / g.
        let incl_cible = if q.h > 15.0 && dt > 0.0 {
            let omega = (pas / dt).to_radians();
            (q.kt * 0.514_44 * omega / 9.81).atan().to_degrees().clamp(-30.0, 30.0)
        } else {
            0.0
        };
        av.incl += (incl_cible - av.incl) * (dt * 1.5).min(1.0);
    }
    // Assiette = pente de la trajectoire + incidence ; au sol, à plat, nez levé
    // à la rotation ; arrondi juste avant le toucher.
    let assiette_cible = if en_vol {
        let arrondi = if q.h < 8.0 && av.pente < 0.0 { (8.0 - q.h) * 0.5 } else { 0.0 };
        av.pente + incidence(q.kt) + arrondi
    } else if q.kt > 50.0 {
        3.0
    } else {
        0.0
    };
    av.assiette += (assiette_cible - av.assiette) * (dt * 2.0).min(1.0);
    let sol = field_elev() + crate::aerodrome::REVETEMENT * (1.0 - ((q.h - 3.0) / 12.0).clamp(0.0, 1.0));
    let y = sol + q.h + hauteur_cg();
    t.translation = Vec3::new(e, y, -n);
    t.rotation = Quat::from_rotation_y(-av.cap.to_radians()) * Quat::from_rotation_x(av.assiette.to_radians()) * Quat::from_rotation_z(-av.incl.to_radians());
}

/// Dans les scènes du trafic : pale fixe et disque lent cachés, disque rapide
/// visible (moteur tournant).
/// Distance (m) au-delà de laquelle les petits détails des avions du trafic
/// (rivets, joints, lettres) ne sont plus dessinés : ils font un tiers des
/// triangles du modèle HD et sont invisibles à cette distance.
const PORTEE_DETAILS_IA: f32 = 150.0;
/// Distance (m) d'affichage d'un avion du trafic (× portée du préréglage).
const PORTEE_IA: f32 = 8_000.0;

fn detail_fin(nom: &str) -> bool {
    ["rivet", "joint", "lettre", "detail", "antenne", "vis_"].iter().any(|m| nom.contains(m))
}

/// Portée d'affichage des maillages des avions du trafic (posée à leur
/// apparition, puis à chaque changement de préréglage graphique).
fn portee_ia(
    mut commands: Commands,
    gfx: Res<crate::render::Graphics>,
    nouveaux: Query<Entity, Added<Mesh3d>>,
    tous: Query<Entity, With<Mesh3d>>,
    parents: Query<&Parent>,
    noms: Query<&Name>,
    scenes: Query<(), With<SceneIA>>,
) {
    let changement = gfx.is_changed();
    let fin = PORTEE_IA * gfx.preset.portee();
    let liste: Vec<Entity> = if changement { tous.iter().collect() } else { nouveaux.iter().collect() };
    for e in liste {
        if !parents.iter_ancestors(e).any(|a| scenes.contains(a)) {
            continue;
        }
        let fin_detail = std::iter::once(e).chain(parents.iter_ancestors(e).take(2)).filter_map(|a| noms.get(a).ok()).any(|n| detail_fin(n.as_str()));
        let d = if fin_detail { PORTEE_DETAILS_IA } else { fin };
        commands.entity(e).insert(bevy::render::view::VisibilityRange::abrupt(0.0, d));
    }
}

fn preparer_scenes(nouveaux: Query<(Entity, &Name), Added<Name>>, parents: Query<&Parent>, scenes: Query<(), With<SceneIA>>, mut vis: Query<&mut Visibility>) {
    for (e, n) in &nouveaux {
        if !matches!(n.as_str(), "helice" | "helice_lente") {
            continue;
        }
        if parents.iter_ancestors(e).any(|a| scenes.contains(a)) {
            if let Ok(mut v) = vis.get_mut(e) {
                *v = Visibility::Hidden;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avion(route: Vec<P>) -> AvionIA {
        AvionIA {
            indicatif: "T",
            mode: Mode::Local,
            place: (0.0, 0.0),
            phase: Phase::RoulageAller,
            pos: route[0],
            route,
            seg: 0,
            fait: 0.0,
            attente: 0.0,
            cap: 0.0,
            incl: 0.0,
            pente: 0.0,
            assiette: 0.0,
            annonce_vent_arriere: false,
            espacement_vu: false,
            fin_alignement: ALIGNEMENT.len() - 1,
        }
    }

    #[test]
    fn changement_de_piste_reoriente_le_trafic() {
        // En vent arrière 05 quand la 23 devient en service : passage par le
        // travers côté 23 (lat > 0), puis vent arrière 23.
        let mut av = avion(CIRCUIT.to_vec());
        av.phase = Phase::Circuit;
        av.pos = CIRCUIT[5];
        let (r, ph) = rejoindre(Piste::P23, &av).unwrap();
        assert_eq!(ph, Phase::Circuit);
        assert!(r[1].l > 2000.0, "contournement côté 23 : {:?}", r[1]);
        assert!((r.last().unwrap().a - 3350.0).abs() < 1.0);
        // Au point d'arrêt A1 : on roule vers A3.
        let mut av = avion(vec![p(-1637.0, 92.0, 0.0, 0.0)]);
        av.phase = Phase::PointArret;
        av.pos = p(-1637.0, 92.0, 0.0, 0.0);
        let (r, ph) = rejoindre(Piste::P23, &av).unwrap();
        assert_eq!(ph, Phase::RoulageAller);
        assert_eq!((r.last().unwrap().a, r.last().unwrap().l), (691.0, 92.0));
        // Déjà au bon point : rien.
        av.pos = p(691.0, 92.0, 0.0, 0.0);
        assert!(rejoindre(Piste::P23, &av).is_none());
    }

    #[test]
    fn routes_de_la_23() {
        // Circuit 23 : vent arrière du côté +lat (main gauche en 23), finale vers le seuil 23.
        let c = pour(Piste::P23, CIRCUIT);
        assert!(c[5].l > 800.0);
        let f = pour(Piste::P23, FINALE);
        assert!((f.last().unwrap().a - 1246.0).abs() < 1.0);
        // Roulage vers A3, alignement qui finit au seuil 23, décollage vers −along.
        let r = roulage_aller_23(crate::aerodrome::places_parking()[1]);
        assert_eq!((r.last().unwrap().a, r.last().unwrap().l), (ALIGNEMENT_23[0].a, ALIGNEMENT_23[0].l));
        let d = pour(Piste::P23, DECOLLAGE);
        assert_eq!((ALIGNEMENT_23.last().unwrap().a, ALIGNEMENT_23.last().unwrap().l), (d[0].a, d[0].l));
        assert!(d[2].a < d[0].a);
        // Dégagement 23 → roulage retour : continuité.
        let rr = roulage_retour_23(crate::aerodrome::places_parking()[1]);
        assert_eq!((DEGAGEMENT_23.last().unwrap().a, DEGAGEMENT_23.last().unwrap().l), (rr[0].a, rr[0].l));
        assert_eq!((pour(Piste::P23, FINALE).last().unwrap().a), DEGAGEMENT_23[0].a);
    }

    #[test]
    fn finale_sur_un_plan_de_trois_degres() {
        let (a, b) = (FINALE[0], FINALE[1]);
        let pente = ((a.h - b.h) / (b.a - a.a)).atan().to_degrees();
        assert!((2.6..3.6).contains(&pente), "pente {pente}");
    }

    #[test]
    fn circuit_main_gauche_a_1000_ft() {
        let va = CIRCUIT[5];
        assert!(va.l < -800.0 && (va.h * 3.28 - 1000.0).abs() < 60.0);
        let (c, f) = (CIRCUIT[CIRCUIT.len() - 1], FINALE[0]);
        assert!((c.a - f.a).abs() < 1.0 && (c.l - f.l).abs() < 1.0);
        // L'arrivée rejoint la vent arrière.
        let fin = ARRIVEE[ARRIVEE.len() - 1];
        assert!((fin.a - CIRCUIT[5].a).abs() < 1.0 && (fin.l - CIRCUIT[5].l).abs() < 1.0);
    }

    #[test]
    fn roulage_passe_par_le_point_arret() {
        let r = roulage_aller(crate::aerodrome::places_parking()[1]);
        let fin = r.last().unwrap();
        assert!(crate::aerodrome::points_arret().iter().any(|(a, l)| (fin.a - a).abs() < 1.0 && (fin.l - l).abs() < 3.0));
        assert_eq!((ALIGNEMENT[0].a, ALIGNEMENT[0].l), (fin.a, fin.l));
    }

    #[test]
    fn orbite_revient_au_point_de_depart() {
        let c = CIRCUIT[5];
        let o = orbite(c);
        let (debut, fin) = (o[0], o[o.len() - 1]);
        assert!((debut.a - c.a).abs() < 1.0 && (debut.l - c.l).abs() < 1.0);
        assert!((fin.a - c.a).abs() < 1.0 && (fin.l - c.l).abs() < 1.0);
        // Elle reste à l'extérieur du circuit (côté opposé à la piste).
        assert!(o.iter().all(|q| q.l <= c.l + 1.0));
    }

    #[test]
    fn virages_arrondis_cote_interieur() {
        // Virage à 90° à 90 kt : l'avion tourne avant le coin, côté intérieur.
        let r = vec![p(0.0, 0.0, 300.0, 90.0), p(2000.0, 0.0, 300.0, 90.0), p(2000.0, 2000.0, 300.0, 90.0)];
        let d = arrondi(&r, 1);
        assert!((380.0..560.0).contains(&d), "rayon ≈ 460 m : {d}");
        let (milieu, dir) = courbe(&r, 0, 2000.0 - 0.01);
        assert!(milieu.y > 50.0 && milieu.x < 2000.0, "coin coupé par l'intérieur : {milieu:?}");
        assert!(dir.x > 0.0 && dir.y > 0.0);
        // Continuité entre les deux segments, altitude conservée.
        let (fin0, _) = courbe(&r, 0, 2000.0 - 1e-3);
        let (deb1, _) = courbe(&r, 1, 1e-3);
        assert!((fin0 - deb1).length() < 0.5 && (milieu.z - 300.0).abs() < 1e-3);
        // Au roulage, le virage reste serré (on ne quitte pas le taxiway).
        let t = vec![p(0.0, 0.0, 0.0, 8.0), p(60.0, 0.0, 0.0, 8.0), p(60.0, 60.0, 0.0, 8.0)];
        assert!(arrondi(&t, 1) < 7.0);
    }

    #[test]
    fn assiette_de_finale_nez_legerement_haut() {
        // Finale à 3° et 65 kt : nez au-dessus de l'horizon, mais moins qu'en montée.
        let finale = -3.0 + incidence(65.0);
        let montee = 6.0 + incidence(75.0);
        assert!(finale > 0.0 && finale < montee);
    }

    #[test]
    fn avance_le_long_de_la_route_et_peut_s_arreter() {
        let mut av = avion(vec![p(0.0, 0.0, 0.0, 10.0), p(100.0, 0.0, 0.0, 10.0)]);
        let (q, _, fini) = avancer(&mut av, 10.0);
        assert!(!fini && (q.a - 51.4).abs() < 1.0);
        // Pas nul (avion arrêté derrière un autre) : il ne bouge pas.
        let (q2, _, _) = avancer(&mut av, 0.0);
        assert!((q2.a - q.a).abs() < 1e-3);
        let (_, _, fini) = avancer(&mut av, 20.0);
        assert!(fini);
    }
}
