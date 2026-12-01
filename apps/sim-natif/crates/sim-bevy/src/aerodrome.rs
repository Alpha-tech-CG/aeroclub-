//! Aérodrome FCBB — Brazzaville Maya-Maya.
//!
//! Piste 05/23 aux dimensions réelles : 3 300 m × 45 m, revêtue, orientée au
//! 050° / 230° (sources : Wikipedia « Maya-Maya Airport », SKYbrary FCBB,
//! airport-data.com). L'ancienne piste sert aujourd'hui de taxiway : on la
//! représente par un taxiway parallèle. La disposition des bâtiments
//! (aérogare, tour, hangars) est simplifiée, pas un relevé.
//!
//! Repère « piste » utilisé ici : `along` (m) le long de l'axe, compté depuis le
//! centre de la piste, positif vers le seuil 23 (donc dans le sens d'un
//! atterrissage en 05) ; `lat` (m) à droite d'un pilote qui atterrit en 05.
//! Dans Bevy (x Est, y haut, z Sud), le parent de l'aérodrome est tourné de
//! 180° − 50° autour de Y : son +Z local = `along`, son +X local = −`lat`
//! (`at()` et `Quads::rect` font la conversion).
//!
//! Le terrain est à l'élévation réelle, 319 m / 1 048 ft (`field_elev()`) : au
//! sol, l'altimètre calé au QNH affiche ≈ 1 050 ft, comme à Brazzaville.

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::decor::Textures;
use crate::world::field_elev;
use crate::Sim;

/// Cap de la piste principale de la région active (« 05 » à FCBB), degrés vrais.
pub(crate) fn rwy_hdg_deg() -> f32 {
    crate::region::r().piste.cap_deg
}
/// Longueur et largeur de la piste principale (m).
pub(crate) fn rwy_len() -> f32 {
    crate::region::r().piste.longueur
}
pub(crate) fn rwy_width() -> f32 {
    crate::region::r().piste.largeur
}
/// Position du seuil « 05 » (extrémité amont du cap) sur l'axe (m depuis le centre).
pub(crate) fn thr05() -> f32 {
    -rwy_len() / 2.0
}
/// Point de visée (marques de point d'aiming) : 400 m après le seuil.
pub(crate) const AIM_FROM_THR: f32 = 400.0;
/// Zone de toucher visée sur l'axe (m depuis le centre).
pub(crate) fn td_along() -> f32 {
    thr05() + AIM_FROM_THR
}
/// Pente de descente nominale (degrés).
pub(crate) const GS_DEG: f32 = 3.0;
/// Centre de la piste par rapport à l'origine de la région, en m vers le Nord
/// et l'Est. FCBB : mesuré sur l'imagerie 30 cm (axe OSM cap 050,07° décalé de
/// 2 m à gauche d'après les bandes de bord, seuils à ±1 646 m du centre).
pub(crate) fn rwy_center_n() -> f32 {
    crate::region::r().piste.centre_n
}
pub(crate) fn rwy_center_e() -> f32 {
    crate::region::r().piste.centre_e
}

/// Piste principale d'une région (region.json « piste », sinon déduite de la
/// première piste d'aerodrome.json).
#[derive(serde::Deserialize, Clone, Debug)]
pub(crate) struct PisteRegion {
    pub(crate) cap_deg: f32,
    pub(crate) longueur: f32,
    pub(crate) largeur: f32,
    pub(crate) centre_n: f32,
    pub(crate) centre_e: f32,
    /// Numéros officiels (« 14 », « 32 »), le plus petit d'abord.
    #[serde(default)]
    pub(crate) numeros: Option<[String; 2]>,
}

/// « 14/32 » → ["14", "32"], le plus petit d'abord ; None si ce n'est pas une
/// désignation de piste à deux chiffres.
pub(crate) fn lire_numeros(r: &str) -> Option<[String; 2]> {
    let (a, b) = r.split_once('/')?;
    let (x, y): (u8, u8) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    if !(1..=36).contains(&x) || !(1..=36).contains(&y) || x.abs_diff(y) != 18 {
        return None;
    }
    let (x, y) = (x.min(y), x.max(y));
    Some([format!("{x:02}"), format!("{y:02}")])
}

impl PisteRegion {
    /// Depuis l'axe OSM (points est, nord) : extrémités, cap de l'extrémité au
    /// plus petit QFU (« 05 » plutôt que « 23 »).
    pub(crate) fn depuis_axe(axe: &[[f32; 2]], largeur: f32) -> Option<Self> {
        let (a, b) = (*axe.first()?, *axe.last()?);
        let (de, dn) = (b[0] - a[0], b[1] - a[1]);
        let longueur = (de * de + dn * dn).sqrt();
        if longueur < 100.0 {
            return None;
        }
        let mut cap = de.atan2(dn).to_degrees().rem_euclid(360.0);
        if cap >= 180.0 {
            cap -= 180.0;
        }
        Some(Self { cap_deg: cap, longueur, largeur, centre_n: (a[1] + b[1]) / 2.0, centre_e: (a[0] + b[0]) / 2.0, numeros: None })
    }
}

fn hdg_rad() -> f32 {
    rwy_hdg_deg().to_radians()
}

/// Direction (nord, est) → (along, lat) : rotation seule (vitesses, vecteurs).
pub(crate) fn ned_dir_to_rwy(north: f32, east: f32) -> (f32, f32) {
    let (s, c) = hdg_rad().sin_cos();
    (north * c + east * s, -north * s + east * c)
}

/// Direction (along, lat) → (nord, est) : rotation seule.
pub(crate) fn rwy_dir_to_ned(along: f32, lat: f32) -> (f32, f32) {
    let (s, c) = hdg_rad().sin_cos();
    (along * c - lat * s, along * s + lat * c)
}

/// Position (nord, est) → (along, lat), depuis le centre de la piste.
pub(crate) fn ned_to_rwy(north: f32, east: f32) -> (f32, f32) {
    ned_dir_to_rwy(north - rwy_center_n(), east - rwy_center_e())
}

/// Position (along, lat) → (nord, est).
pub(crate) fn rwy_to_ned(along: f32, lat: f32) -> (f32, f32) {
    let (n, e) = rwy_dir_to_ned(along, lat);
    (n + rwy_center_n(), e + rwy_center_e())
}

/// Distance (m) au « terrain d'aviation » : 0 sur la piste, le taxiway,
/// l'aire de trafic et les bâtiments ; croît en s'en éloignant. Sert à aplanir
/// le relief (physique ET affichage) et à écarter les arbres.
pub(crate) fn airfield_distance(north: f32, east: f32) -> f32 {
    let (along, lat) = ned_to_rwy(north, east);
    let dx = (along.abs() - (rwy_len() / 2.0 + 150.0)).max(0.0);
    // De lat = -360 (aire nord-ouest) à lat = +740 (derrière l'aérogare, sud-est).
    let dy = ((lat - 190.0).abs() - 550.0).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

/// Vrai si le point est dans une trouée d'approche/décollage (pas d'arbres).
pub(crate) fn in_approach_funnel(north: f32, east: f32) -> bool {
    let (along, lat) = ned_to_rwy(north, east);
    let beyond = along.abs() - rwy_len() / 2.0;
    (0.0..4000.0).contains(&beyond) && lat.abs() < 150.0 + beyond * 0.15
}

/// Transformation dans le repère local de l'aérodrome à partir de (lat, y, along).
fn at(lat: f32, y: f32, along: f32) -> Transform {
    Transform::from_xyz(-lat, y, along)
}

/// Orientation de l'avion (repère avion → NED) pour un cap donné, ailes à plat.
fn yaw(hdg_deg: f32) -> Quat {
    Quat::from_rotation_z(hdg_deg.to_radians())
}

// ---------------------------------------------------------------------------
// Piste en service : 05 ou 23 selon le vent.
// ---------------------------------------------------------------------------
/// Sens de piste en service. Les deux sens partagent le même ruban : la 23 est
/// la 05 vue à l'envers, d'où le repère « local » (along, lat) × signe.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Piste {
    #[default]
    P05,
    P23,
}

impl Piste {
    /// Numéro de la piste (QFU arrondi à la dizaine : « 05 », « 23 », « 17 »…).
    pub(crate) fn numero(self) -> &'static str {
        // Le numéro officiel suit le cap MAGNÉTIQUE : on le préfère au cap vrai.
        if let Some(n) = &crate::region::r().piste.numeros {
            return if self == Piste::P05 { &n[0] } else { &n[1] };
        }
        qfu(self.cap())
    }
    /// +1 pour la 05, −1 pour la 23 (retournement du repère piste).
    pub(crate) fn signe(self) -> f32 {
        match self {
            Piste::P05 => 1.0,
            Piste::P23 => -1.0,
        }
    }
    /// Cap de la piste (°).
    pub(crate) fn cap(self) -> f32 {
        (rwy_hdg_deg() + if self == Piste::P23 { 180.0 } else { 0.0 }).rem_euclid(360.0)
    }
    /// Repère piste absolu (celui de la 05) → repère de cette piste, et retour
    /// (même opération : un demi-tour).
    pub(crate) fn local(self, along: f32, lat: f32) -> (f32, f32) {
        (along * self.signe(), lat * self.signe())
    }
    /// Position (nord, est) équivalente pour la géométrie de la 05 : permet
    /// d'utiliser `approach05` pour la 23.
    pub(crate) fn vers_05(self, north: f32, east: f32) -> (f32, f32) {
        let (a, l) = ned_to_rwy(north, east);
        let (a, l) = self.local(a, l);
        rwy_to_ned(a, l)
    }
}

/// Piste face au vent. Vent arrière toléré sur la 05 (piste équipée ILS)
/// jusqu'à 3 kt ; hystérésis pour ne pas basculer sans cesse.
pub(crate) fn piste_selon_vent(depuis_deg: f32, kt: f32, actuelle: Piste) -> Piste {
    let face_05 = kt * ((depuis_deg - rwy_hdg_deg()).to_radians()).cos();
    match actuelle {
        Piste::P05 if face_05 < -3.0 => Piste::P23,
        Piste::P23 if face_05 > 1.0 => Piste::P05,
        p => p,
    }
}

/// Choisit la piste en service d'après le vent de la météo (réelle ou
/// simulée). `ACADEMIE_PISTE=05|23` l'impose (essais).
pub(crate) fn choisir_piste(time: Res<Time>, meteo: Res<crate::meteo::Meteo>, am: Res<crate::career::ActiveMission>, mut piste: ResMut<Piste>) {
    // Essai : `ACADEMIE_PISTE_BASCULE=t` passe de la 05 à la 23 au bout de t secondes.
    if let Some(t) = std::env::var("ACADEMIE_PISTE_BASCULE").ok().and_then(|v| v.parse::<f32>().ok()) {
        let voulue = if time.elapsed_secs() > t { Piste::P23 } else { Piste::P05 };
        if *piste != voulue {
            info!("piste en service : {}", voulue.numero());
            *piste = voulue;
        }
        return;
    }
    let voulue = match std::env::var("ACADEMIE_PISTE").as_deref() {
        Ok("23") => Piste::P23,
        Ok("05") => Piste::P05,
        // Vol encadré : la piste prévue par la mission (05 par défaut).
        _ if am.active && !am.finished => am.idx.and_then(|i| crate::career::missions().get(i).map(|m| m.piste)).unwrap_or_default(),
        _ => {
            let (d, kt) = meteo.reglages().vent;
            piste_selon_vent(d, kt, *piste)
        }
    };
    if *piste != voulue {
        info!("piste en service : {}", voulue.numero());
        *piste = voulue;
    }
}

/// Avion aligné sur la piste en service, à 40 m du seuil, prêt à décoller.
pub(crate) fn runway_start_state_piste(piste: Piste) -> fdm::State {
    let mut s = fdm::State::on_ground();
    let (a, l) = piste.local(thr05() + 40.0, 0.0);
    let (n, e) = rwy_to_ned(a, l);
    s.position.x = n;
    s.position.y = e;
    s.position.z -= field_elev();
    s.orientation = yaw(piste.cap());
    s
}

/// Avion aligné sur la piste 05, à 40 m du seuil, prêt à décoller.
pub(crate) fn runway_start_state() -> fdm::State {
    let mut s = fdm::State::on_ground();
    let (n, e) = rwy_to_ned(thr05() + 40.0, 0.0);
    s.position.x = n;
    s.position.y = e;
    s.position.z -= field_elev();
    s.orientation = yaw(rwy_hdg_deg());
    s
}

/// Disposition d'un aérodrome, en repère piste (along, lat en m depuis le
/// centre de la piste principale) : region.json « disposition », sinon déduite
/// de la géométrie (`Disposition::deduite`).
#[derive(serde::Deserialize, Clone, Debug)]
pub(crate) struct Disposition {
    /// Places de parking de l'aéroclub (along, lat) : la 1re est celle de
    /// l'élève (nez vers la piste), les autres accueillent le trafic.
    pub(crate) places_parking: Vec<(f32, f32)>,
    /// Points d'arrêt (along, lat) : là où une bretelle rejoint la piste, à
    /// ~90 m de l'axe. On y attend l'autorisation de la Tour.
    pub(crate) points_arret: Vec<(f32, f32)>,
    /// Tour de contrôle (lat, along).
    pub(crate) tour: (f32, f32),
    /// Hangars de l'aéroclub : côté (lat) et positions le long de la piste.
    pub(crate) hangars: (f32, Vec<f32>),
    /// Caserne des pompiers (lat, along).
    pub(crate) pompiers: (f32, f32),
}

impl Disposition {
    /// Disposition par défaut : aéroclub sur la plus grande aire de trafic,
    /// points d'arrêt aux deux bouts et au milieu, du côté de l'aire.
    pub(crate) fn deduite(piste: &PisteRegion, geo: &Geometrie) -> Self {
        let h = piste.cap_deg.to_radians();
        let vers_piste = |e: f32, n: f32| {
            let (dn, de) = (n - piste.centre_n, e - piste.centre_e);
            (dn * h.cos() + de * h.sin(), -dn * h.sin() + de * h.cos())
        };
        let grande = geo.aires.iter().max_by(|a, b| aire_polygone_brut(&a.contour).total_cmp(&aire_polygone_brut(&b.contour)));
        let aire = grande.map(|a| {
            let n = a.contour.len().max(1) as f32;
            let (se, sn) = a.contour.iter().fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
            vers_piste(se / n, sn / n)
        });
        let demi = piste.longueur / 2.0;
        let (a0, l0) = aire.unwrap_or((-demi * 0.3, 150.0));
        let cote = if l0 >= 0.0 { 1.0 } else { -1.0 };
        let lp = l0.abs().max(piste.largeur / 2.0 + 80.0) * cote;
        // Places de parking DANS l'aire (points à 15 m au moins de ses bords),
        // alignées le long de la piste, la 1re au plus près du centre de l'aire.
        let mut places: Vec<(f32, f32)> = Vec::new();
        if let Some(a) = grande {
            let c: Vec<Vec2> = a.contour.iter().map(|p| Vec2::new(p[0], p[1])).collect();
            let (mn, mx) = c.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
            let mut dedans = Vec::new();
            let mut y = mn.y;
            while y <= mx.y {
                let mut x = mn.x;
                while x <= mx.x {
                    let p = Vec2::new(x, y);
                    if dans_polygone(&c, p) && distance_bord(&c, p) >= 15.0 {
                        dedans.push(vers_piste(x, y));
                    }
                    x += 8.0;
                }
                y += 8.0;
            }
            if let Some(&premier) = dedans.iter().min_by(|p, q| ((p.0 - a0).hypot(p.1 - l0)).total_cmp(&(q.0 - a0).hypot(q.1 - l0))) {
                places.push(premier);
                let mut rang: Vec<(f32, f32)> = dedans.iter().copied().filter(|q| (q.1 - premier.1).abs() < 5.0).collect();
                rang.sort_by(|p, q| (p.0 - premier.0).abs().total_cmp(&(q.0 - premier.0).abs()));
                for q in rang {
                    if places.len() >= 7 {
                        break;
                    }
                    if places.iter().all(|p| (p.0 - q.0).abs() >= 45.0) {
                        places.push(q);
                    }
                }
            }
        }
        if places.is_empty() {
            places = [0.0, -50.0, 50.0, -100.0, -150.0, -200.0, -250.0].iter().map(|d| (a0 - 60.0 + d, lp)).collect();
        }
        // Points d'arrêt : là où une voie de circulation croise la ligne à 90 m
        // de l'axe, du côté de l'aire, le long de la piste.
        let arret = cote * 90.0;
        let mut points_arret: Vec<(f32, f32)> = Vec::new();
        for v in &geo.voies {
            for w in v.axe.windows(2) {
                let (p, q) = (vers_piste(w[0][0], w[0][1]), vers_piste(w[1][0], w[1][1]));
                if (p.1 - arret) * (q.1 - arret) < 0.0 {
                    let t = (arret - p.1) / (q.1 - p.1);
                    let along = p.0 + (q.0 - p.0) * t;
                    if along.abs() < demi && points_arret.iter().all(|x| (x.0 - along).abs() > 60.0) {
                        points_arret.push((along, arret));
                    }
                }
            }
        }
        points_arret.sort_by(|a, b| a.0.total_cmp(&b.0));
        if points_arret.is_empty() {
            points_arret = vec![(-demi + 30.0, arret), (0.0, arret), (demi - 30.0, arret)];
        }
        Self {
            places_parking: places,
            points_arret,
            tour: (lp + cote * 60.0, a0 + 120.0),
            hangars: (lp + cote * 20.0, vec![a0 - 330.0, a0 - 390.0, a0 - 450.0]),
            pompiers: (lp + cote * 40.0, a0 + 300.0),
        }
    }
}

fn dans_polygone(c: &[Vec2], p: Vec2) -> bool {
    let mut dedans = false;
    for i in 0..c.len() {
        let (u, v) = (c[i], c[(i + 1) % c.len()]);
        if (u.y > p.y) != (v.y > p.y) && p.x < u.x + (p.y - u.y) / (v.y - u.y) * (v.x - u.x) {
            dedans = !dedans;
        }
    }
    dedans
}

fn distance_bord(c: &[Vec2], p: Vec2) -> f32 {
    (0..c.len())
        .map(|i| {
            let (u, v) = (c[i], c[(i + 1) % c.len()]);
            let uv = v - u;
            let t = ((p - u).dot(uv) / uv.length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(u + uv * t)
        })
        .fold(f32::MAX, f32::min)
}

fn aire_polygone_brut(c: &[[f32; 2]]) -> f32 {
    let n = c.len();
    (0..n).map(|i| c[i][0] * c[(i + 1) % n][1] - c[(i + 1) % n][0] * c[i][1]).sum::<f32>().abs() / 2.0
}

/// Disposition de l'aérodrome de la région active.
pub(crate) fn disposition() -> &'static Disposition {
    &crate::region::r().disposition
}
/// Places de parking (along, lat) ; la 1re est celle de l'élève.
pub(crate) fn places_parking() -> &'static [(f32, f32)] {
    &disposition().places_parking
}
/// Points d'arrêt (along, lat).
pub(crate) fn points_arret() -> &'static [(f32, f32)] {
    &disposition().points_arret
}

/// Hauteur des revêtements (piste, taxiways, aires) au-dessus du sol : la
/// photo aérienne est plaquée à +12–14 cm sur l'aérodrome et les cachait.
/// L'avion est relevé d'autant quand il roule (`aircraft_view::update_aircraft`).
pub(crate) const REVETEMENT: f32 = 0.17;

/// Avion garé devant l'aéroclub, nez vers la piste (départ « roulage et radio »).
pub(crate) fn parking_aeroclub_state() -> fdm::State {
    let mut s = fdm::State::on_ground();
    let (n, e) = rwy_to_ned(places_parking()[0].0, places_parking()[0].1);
    s.position.x = n;
    s.position.y = e;
    s.position.z -= field_elev();
    // Nez vers la piste : direction « lat décroissant » du repère piste.
    let (dn, de) = rwy_dir_to_ned(0.0, -1.0);
    s.orientation = Quat::from_rotation_z(de.atan2(dn));
    s
}

/// Avion en finale piste 05 : `dist` m avant le seuil, à `height` m au-dessus
/// de la piste, `speed` m/s.
pub(crate) fn final_approach_state(dist: f32, height: f32, speed: f32) -> fdm::State {
    let mut s = fdm::State::level_flight(field_elev() + height, speed);
    let (n, e) = rwy_to_ned(thr05() - dist, 0.0);
    s.position.x = n;
    s.position.y = e;
    s.orientation = yaw(rwy_hdg_deg());
    let (un, ue) = rwy_dir_to_ned(1.0, 0.0);
    s.velocity = Vec3::new(un * speed, ue * speed, 0.0);
    s
}

/// Avion en finale de la piste `piste` (même convention que `final_approach_state`).
pub(crate) fn final_approach_state_piste(piste: Piste, dist: f32, height: f32, speed: f32) -> fdm::State {
    let mut s = fdm::State::level_flight(field_elev() + height, speed);
    let (a, l) = piste.local(thr05() - dist, 0.0);
    let (n, e) = rwy_to_ned(a, l);
    s.position.x = n;
    s.position.y = e;
    s.orientation = yaw(piste.cap());
    let (un, ue) = rwy_dir_to_ned(piste.signe(), 0.0);
    s.velocity = Vec3::new(un * speed, ue * speed, 0.0);
    s
}

/// Géométrie d'approche vers la piste `piste` (pour la 23 : vue « retournée »
/// de la 05 ; le localizer reste celui de l'ILS 05, sans signification en 23).
pub(crate) fn approche(piste: Piste, north: f32, east: f32, alt: f32) -> Approach05 {
    let (n, e) = piste.vers_05(north, east);
    approach05(n, e, alt)
}

/// Géométrie d'approche vers la piste 05 vue depuis un point (nord, est, altitude).
pub(crate) struct Approach05 {
    /// Distance horizontale à la zone de toucher (m), > 0 avant celle-ci.
    pub(crate) to_td: f32,
    /// Écart latéral à l'axe (m), > 0 à droite.
    pub(crate) lat: f32,
    /// Distance à l'antenne du localizer (au-delà du seuil 23) (m).
    pub(crate) to_loc: f32,
    /// Angle de descente vu depuis la zone de toucher (degrés).
    pub(crate) slope_deg: f32,
}

/// `alt` : altitude vraie de l'avion (m, au-dessus de la mer).
pub(crate) fn approach05(north: f32, east: f32, alt: f32) -> Approach05 {
    let height = alt - field_elev();
    let (along, lat) = ned_to_rwy(north, east);
    let to_td = td_along() - along;
    let to_loc = (rwy_len() / 2.0 + 300.0) - along;
    Approach05 { to_td, lat, to_loc, slope_deg: height.atan2(to_td.max(1.0)).to_degrees() }
}

/// Écart angulaire (degrés, signé) entre deux caps.
pub(crate) fn heading_delta(a: f32, b: f32) -> f32 {
    (a - b + 540.0).rem_euclid(360.0) - 180.0
}

// ---------------------------------------------------------------------------
// Maillages : rectangles plats regroupés en un seul maillage par matériau.
// ---------------------------------------------------------------------------

/// Accumulateur de rectangles horizontaux (repère local de l'aérodrome).
#[derive(Default)]
struct Quads {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Quads {
    /// Rectangle centré en (`lat`, `along`), largeur `w` (X) × longueur `l` (Z),
    /// à la hauteur `y`. Les UV suivent les coordonnées monde / `tile`.
    fn rect(&mut self, lat: f32, along: f32, w: f32, l: f32, y: f32, tile: f32) {
        let i0 = self.pos.len() as u32;
        let lat = -lat; // +X local = gauche (voir l'en-tête du module)
        let (x0, x1, z0, z1) = (lat - w / 2.0, lat + w / 2.0, along - l / 2.0, along + l / 2.0);
        for (x, z) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
            self.pos.push([x, y, z]);
            self.uv.push([x / tile, z / tile]);
        }
        // Sens anti-horaire vu du dessus (normale +Y).
        self.idx.extend_from_slice(&[i0, i0 + 2, i0 + 1, i0, i0 + 3, i0 + 2]);
    }

    fn mesh(self) -> Mesh {
        let n = self.pos.len();
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n]);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_indices(Indices::U32(self.idx));
        m
    }
}

/// Repère d'une extrémité de piste : `x` à droite du pilote qui atterrit, `z`
/// compté depuis le seuil vers l'intérieur de la piste.
#[derive(Clone, Copy)]
struct End {
    thr: f32,
    dir: f32,
}

impl End {
    fn rect(&self, q: &mut Quads, x: f32, z: f32, w: f32, l: f32, y: f32) {
        q.rect(self.dir * x, self.thr + self.dir * z, w, l, y, 1.0);
    }
}

/// Chiffre en 7 segments (9 m de haut) peint sur la piste. `cx` : centre du
/// chiffre, `z0` : bas du chiffre (côté seuil).
/// Désignation d'une piste de cap `cap` (°) : « 01 » à « 36 ».
pub(crate) fn qfu(cap: f32) -> &'static str {
    const N: [&str; 36] = [
        "36", "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25",
        "26", "27", "28", "29", "30", "31", "32", "33", "34", "35",
    ];
    let k = (cap.rem_euclid(360.0) / 10.0).round() as usize % 36;
    N[k]
}

/// Chiffres peints au seuil de la piste `p`.
fn chiffres(p: Piste) -> [u8; 2] {
    let n = p.numero().as_bytes();
    [n[0] - b'0', n[1] - b'0']
}

/// Segments allumés d'un chiffre (afficheur à 7 segments : a haut, b haut
/// droit, c bas droit, d bas, e bas gauche, f haut gauche, g milieu).
fn segments_chiffre(d: u8) -> &'static [char] {
    match d {
        0 => &['a', 'b', 'c', 'd', 'e', 'f'],
        1 => &['b', 'c'],
        2 => &['a', 'b', 'g', 'e', 'd'],
        3 => &['a', 'b', 'g', 'c', 'd'],
        4 => &['f', 'g', 'b', 'c'],
        5 => &['a', 'f', 'g', 'c', 'd'],
        6 => &['a', 'f', 'g', 'e', 'c', 'd'],
        7 => &['a', 'b', 'c'],
        9 => &['a', 'b', 'c', 'd', 'f', 'g'],
        _ => &['a', 'b', 'c', 'd', 'e', 'f', 'g'],
    }
}

#[test]
fn les_dix_chiffres_de_piste_sont_distincts() {
    let mut vus: Vec<Vec<char>> = (0..10u8)
        .map(|d| {
            let mut s = segments_chiffre(d).to_vec();
            s.sort();
            s
        })
        .collect();
    vus.sort();
    vus.dedup();
    assert_eq!(vus.len(), 10);
}

fn digit(q: &mut Quads, end: End, d: u8, cx: f32, z0: f32, y: f32) {
    const H: f32 = 9.0;
    const W: f32 = 3.6;
    const T: f32 = 0.8;
    for s in segments_chiffre(d) {
        let (x, z, w, l) = match s {
            'a' => (0.0, H - T / 2.0, W, T),
            'g' => (0.0, H / 2.0, W, T),
            'd' => (0.0, T / 2.0, W, T),
            'f' => (-W / 2.0 + T / 2.0, 3.0 * H / 4.0, T, H / 2.0),
            'b' => (W / 2.0 - T / 2.0, 3.0 * H / 4.0, T, H / 2.0),
            'e' => (-W / 2.0 + T / 2.0, H / 4.0, T, H / 2.0),
            _ => (W / 2.0 - T / 2.0, H / 4.0, T, H / 2.0), // 'c'
        };
        end.rect(q, cx + x, z0 + z, w, l, y);
    }
}

/// Marquages blancs OACI (Annexe 14) d'une piste de 45 m, aux deux extrémités.
fn runway_markings() -> Quads {
    let mut q = Quads::default();
    let y = 0.07;
    let half = rwy_width() / 2.0;
    let ends = [
        (End { thr: thr05(), dir: 1.0 }, chiffres(Piste::P05)),
        (End { thr: -thr05(), dir: -1.0 }, chiffres(Piste::P23)),
    ];
    for (end, num) in ends {
        // Seuil : 12 bandes (« touches de piano ») 30 m × 1,8 m, à 6 m du seuil.
        for k in 0..6 {
            let x = 2.7 + 3.6 * k as f32;
            for sx in [-1.0, 1.0] {
                end.rect(&mut q, sx * x, 6.0 + 15.0, 1.8, 30.0, y);
            }
        }
        // Numéro de piste (9 m de haut), 12 m après les bandes de seuil.
        digit(&mut q, end, num[0], -3.3, 48.0, y);
        digit(&mut q, end, num[1], 3.3, 48.0, y);
        // Marques de point de visée : 2 bandes 50 m × 8 m à 400 m du seuil.
        for sx in [-1.0, 1.0] {
            end.rect(&mut q, sx * 13.0, AIM_FROM_THR + 25.0, 8.0, 50.0, y);
        }
        // Zone de toucher : paires de 1 à 3 bandes (22,5 m × 3 m) tous les 150 m.
        for (z, n) in [(150.0, 3), (300.0, 3), (600.0, 2), (750.0, 1), (900.0, 1)] {
            for k in 0..n {
                let x = 9.0 + 1.5 + 4.5 * k as f32;
                for sx in [-1.0, 1.0] {
                    end.rect(&mut q, sx * x, z + 11.25, 3.0, 22.5, y);
                }
            }
        }
    }
    // Axe : traits de 30 m, intervalles de 20 m, 0,9 m de large.
    let start = thr05() + 69.0;
    let mut z = start;
    while z + 30.0 < -thr05() - 69.0 {
        q.rect(0.0, z + 15.0, 0.9, 30.0, y, 1.0);
        z += 50.0;
    }
    // Bandes latérales de bord de piste (0,9 m).
    for sx in [-1.0, 1.0] {
        q.rect(sx * (half - 0.45), 0.0, 0.9, rwy_len(), y, 1.0);
    }
    q
}

/// Marquages jaunes au sol : points d'arrêt (deux lignes pleines côté
/// taxiway, deux pointillées côté piste, sur toute la largeur de la bretelle)
/// et places de parking (ligne d'entrée depuis le taxiway + barre d'arrêt).
fn marquages_sol() -> Quads {
    let mut q = Quads::default();
    let y = 0.035; // au-dessus des taxiways (+0,015) et de leur axe (+0,03)
    for &(along, lat) in points_arret() {
        let s = lat.signum(); // vers le taxiway
        for k in 0..4 {
            // Lignes de 15 cm espacées de 15 cm ; k = 0, 1 pleines (côté taxiway).
            let l = lat + s * (0.45 - k as f32 * 0.3);
            if k < 2 {
                q.rect(l, along, 0.15, 21.0, y, 1.0);
            } else {
                let mut a = along - 10.5;
                while a + 1.0 <= along + 10.5 {
                    q.rect(l, a + 0.5, 0.15, 1.0, y, 1.0);
                    a += 2.0;
                }
            }
        }
    }
    // Places de parking : ligne d'entrée depuis le taxiway (lat 435), barre
    // d'arrêt en T à l'endroit où s'arrête la roue avant.
    for &(along, lat) in places_parking() {
        let (debut, fin) = (435.0, lat - 2.0);
        q.rect((debut + fin) / 2.0, along, fin - debut, 0.3, y, 1.0);
        q.rect(fin - 2.0, along, 0.4, 3.0, y, 1.0);
    }
    q
}

/// Feu PAPI : blanc si l'angle de descente vu de l'avion dépasse `angle`,
/// rouge sinon. Deux blancs + deux rouges = sur le plan de 3°.
#[derive(Component)]
pub(crate) struct Papi {
    pub(crate) angle: f32,
    /// PAPI de la piste 23 (à gauche en approche 23).
    pub(crate) piste23: bool,
}

/// Angle de descente (°) vu depuis le point de toucher de la piste 05
/// (`piste23 = false`) ou 23, et vrai si l'avion est devant ce PAPI (côté approche).
pub(crate) fn pente_papi(north: f32, east: f32, alt: f32, piste23: bool) -> (f32, bool) {
    let (along, _) = ned_to_rwy(north, east);
    let d = if piste23 { along + td_along() } else { td_along() - along };
    ((alt - field_elev()).atan2(d.max(1.0)).to_degrees(), d > 0.0)
}

/// Revêtements de l'aérodrome (matériau, couleur, rugosité et réflectance
/// d'origine) et leur humidité actuelle.
#[derive(Resource)]
pub(crate) struct Revetements {
    liste: Vec<(Handle<StandardMaterial>, Color, f32, f32)>,
    /// 0 sec .. 1 détrempé.
    pub(crate) humidite: f32,
    appliquee: f32,
}

/// Humidité visée et vitesse (par seconde) : sous la pluie la piste se mouille
/// en une minute ; après l'averse elle sèche en quelques minutes (plus vite
/// en plein soleil l'après-midi).
pub(crate) fn evolution_humidite(h: f32, pluie: bool, soleil: f32, dt: f32) -> f32 {
    if pluie {
        (h + dt / 60.0).min(1.0)
    } else {
        (h - dt * (1.0 + 2.0 * soleil.clamp(0.0, 1.0)) / 600.0).max(0.0)
    }
}

/// Asphalte mouillé : plus sombre, presque lisse et réfléchissant (le ciel et
/// les feux s'y reflètent), comme une vraie piste après l'averse.
pub(crate) fn mouiller_pistes(
    time: Res<Time>,
    meteo: Res<crate::meteo::Meteo>,
    clock: Res<crate::world::GameClock>,
    rev: Option<ResMut<Revetements>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(mut rev) = rev else { return };
    let pluie = meteo.reglages().pluie || std::env::var("ACADEMIE_PISTE_MOUILLEE").is_ok();
    let (_, elev) = crate::world::soleil(clock.hours);
    rev.humidite = evolution_humidite(rev.humidite, pluie, elev, time.delta_secs());
    if std::env::var("ACADEMIE_PISTE_MOUILLEE").is_ok() {
        rev.humidite = 1.0;
    }
    let w = rev.humidite;
    if (w - rev.appliquee).abs() < 0.01 {
        return;
    }
    rev.appliquee = w;
    for (h, couleur, rugosite, reflectance) in &rev.liste {
        if let Some(m) = materials.get_mut(h) {
            let c = couleur.to_linear();
            let f = 1.0 - 0.45 * w;
            m.base_color = Color::LinearRgba(LinearRgba::new(c.red * f, c.green * f, c.blue * f, c.alpha));
            m.perceptual_roughness = rugosite + (0.10 - rugosite) * w;
            m.reflectance = reflectance + (0.6 - reflectance) * w;
        }
    }
}

/// Construit l'aérodrome : chaussées, marquages, feux, PAPI, bâtiments.
pub(crate) fn setup_aerodrome(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    tex: Res<Textures>,
) {
    let mat = |m: &mut Assets<StandardMaterial>, c: Color, tex: Option<Handle<Image>>, rough: f32| {
        m.add(StandardMaterial {
            base_color: c,
            base_color_texture: tex,
            perceptual_roughness: rough,
            reflectance: 0.3,
            ..default()
        })
    };
    let asphalt = mat(&mut materials, Color::WHITE, Some(tex.asphalt.clone()), 0.92);
    let asphalt_old = mat(&mut materials, Color::srgb(1.08, 1.06, 1.02), Some(tex.asphalt.clone()), 0.95);
    // Béton des aires : grisé, sinon il se confond avec la latérite autour.
    let concrete = mat(&mut materials, Color::srgb(0.78, 0.79, 0.80), Some(tex.concrete.clone()), 0.9);
    let paint_white = mat(&mut materials, Color::srgb(0.93, 0.93, 0.92), None, 0.8);
    let paint_yellow = mat(&mut materials, Color::srgb(0.95, 0.75, 0.12), None, 0.8);
    // Revêtements qui se mouillent sous la pluie (`mouiller_pistes`).
    let revetements = [&asphalt, &asphalt_old, &concrete, &paint_white, &paint_yellow]
        .into_iter()
        .filter_map(|h| materials.get(h).map(|m| (h.clone(), m.base_color, m.perceptual_roughness, m.reflectance)))
        .collect();
    commands.insert_resource(Revetements { liste: revetements, humidite: 0.0, appliquee: -1.0 });

    let root = commands
        .spawn((
            Name::new(format!("Aérodrome {}", crate::region::r().oaci)),
            crate::collision::Solide::new("un bâtiment de l'aérodrome"),
            Transform::from_xyz(rwy_center_e(), field_elev() + REVETEMENT, -rwy_center_n())
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI - hdg_rad())),
            Visibility::default(),
        ))
        .id();

    // --- Chaussées (un maillage par matériau, sans ombre portée). ---
    let mut rwy = Quads::default();
    rwy.rect(0.0, 0.0, rwy_width(), rwy_len(), 0.04, 12.0);
    // Prolongements d'arrêt (60 m) en bout de piste.
    for s in [-1.0, 1.0] {
        rwy.rect(0.0, s * (rwy_len() / 2.0 + 30.0), rwy_width(), 60.0, 0.035, 12.0);
    }

    let white = runway_markings();
    let jaune_sol = marquages_sol();

    commands.entity(root).with_children(|p| {
        for (q, m) in [(rwy, &asphalt), (white, &paint_white), (jaune_sol, &paint_yellow)] {
            p.spawn((Mesh3d(meshes.add(q.mesh())), MeshMaterial3d(m.clone()), NotShadowCaster));
        }
    });

    // --- Voies de circulation et aires de trafic : géométrie OSM réelle. ---
    let geo = geometrie();
    let (twy, yellow, apron) = (maillage_voies(&geo, false), maillage_voies(&geo, true), maillage_aires(&geo));
    for (m, mat) in [(twy, &asphalt_old), (yellow, &paint_yellow), (apron, &concrete)] {
        commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, field_elev() + REVETEMENT, 0.0), NotShadowCaster));
    }

    // (Feux de piste, d'approche et de voies : `balisage.rs`.)

    // --- PAPI pistes 05 et 23 : 4 boîtiers à gauche de chaque piste, au droit
    // du point de visée. Le boîtier le plus proche de la piste a le calage le
    // plus haut (OACI). Gauche en 05 = lat négatif ; en 23 = lat positif.
    let papi_box = meshes.add(Cuboid::new(1.4, 0.7, 1.0));
    let papi_base = materials.add(StandardMaterial { base_color: Color::srgb(0.15, 0.15, 0.15), ..default() });
    let papi_foot = meshes.add(Cuboid::new(1.6, 0.4, 1.2));
    commands.entity(root).with_children(|p| {
        for piste23 in [false, true] {
            let (cote, along) = if piste23 { (1.0, -td_along()) } else { (-1.0, td_along()) };
            for (i, ang) in [3.5_f32, 3.17, 2.83, 2.5].into_iter().enumerate() {
                let lat = cote * (rwy_width() / 2.0 + 15.0 + i as f32 * 9.0);
                let m = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
                p.spawn((Mesh3d(papi_foot.clone()), MeshMaterial3d(papi_base.clone()), at(lat, 0.2, along)));
                p.spawn((Mesh3d(papi_box.clone()), MeshMaterial3d(m), at(lat, 0.75, along), Papi { angle: ang, piste23 }));
            }
        }
    });

    buildings(&mut commands, root, &mut meshes, &mut materials, &tex);
}

/// Géométrie OSM de l'aérodrome (`tools/aerodrome_osm.py`), en m (est, nord).
#[derive(serde::Deserialize)]
pub(crate) struct Voie {
    pub(crate) largeur: f32,
    pub(crate) axe: Vec<[f32; 2]>,
}

#[derive(serde::Deserialize)]
pub(crate) struct Aire {
    pub(crate) contour: Vec<[f32; 2]>,
}

#[derive(serde::Deserialize, Default)]
pub(crate) struct PisteOsm {
    #[serde(default, rename = "ref")]
    pub(crate) reference: String,
    pub(crate) largeur: f32,
    pub(crate) axe: Vec<[f32; 2]>,
}

#[derive(serde::Deserialize, Default)]
pub(crate) struct Geometrie {
    #[serde(default)]
    pub(crate) pistes: Vec<PisteOsm>,
    #[serde(default)]
    pub(crate) voies: Vec<Voie>,
    #[serde(default)]
    pub(crate) aires: Vec<Aire>,
}

/// Géométrie de l'aérodrome principal de la région active.
pub(crate) fn geometrie() -> &'static Geometrie {
    &crate::region::r().aerodrome
}

/// Le point (nord, est) est-il sur un revêtement de l'aérodrome (piste et
/// prolongements, taxiways, aires de trafic), à `marge` m près ?
pub(crate) fn sur_revetement(north: f32, east: f32, marge: f32) -> bool {
    let (along, lat) = ned_to_rwy(north, east);
    if along.abs() < rwy_len() / 2.0 + 60.0 + marge && lat.abs() < rwy_width() / 2.0 + marge {
        return true;
    }
    let g = geometrie();
    let p = Vec2::new(east, north);
    for v in &g.voies {
        for w in v.axe.windows(2) {
            let (a, b) = (Vec2::new(w[0][0], w[0][1]), Vec2::new(w[1][0], w[1][1]));
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            if p.distance(a + ab * t) < v.largeur / 2.0 + marge {
                return true;
            }
        }
    }
    g.aires.iter().any(|a| {
        // Point dans le polygone (règle pair-impair), contour élargi de la marge
        // en testant aussi la distance aux bords.
        let c: Vec<Vec2> = a.contour.iter().map(|q| Vec2::new(q[0], q[1])).collect();
        let mut dedans = false;
        for i in 0..c.len() {
            let (u, v) = (c[i], c[(i + 1) % c.len()]);
            if (u.y > p.y) != (v.y > p.y) && p.x < u.x + (p.y - u.y) / (v.y - u.y) * (v.x - u.x) {
                dedans = !dedans;
            }
            let uv = v - u;
            let t = ((p - u).dot(uv) / uv.length_squared().max(1e-6)).clamp(0.0, 1.0);
            if p.distance(u + uv * t) < marge {
                return true;
            }
        }
        dedans
    })
}

/// Aire de trafic principale (la plus grande) : centre (est, nord) et rayon équivalent.
pub(crate) fn aire_principale() -> (Vec2, f32) {
    let g = geometrie();
    g.aires
        .iter()
        .map(|a| {
            let pts: Vec<Vec2> = a.contour.iter().map(|p| Vec2::new(p[0], p[1])).collect();
            (pts.iter().copied().sum::<Vec2>() / pts.len() as f32, aire_polygone(&pts).abs())
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, a)| (c, (a / std::f32::consts::PI).sqrt()))
        .unwrap_or((Vec2::ZERO, 100.0))
}

fn aire_polygone(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() / 2.0
}

/// Triangulation par oreilles d'un polygone simple (indices dans `p`).
pub(crate) fn trianguler(p: &[Vec2]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    if aire_polygone(p) < 0.0 {
        idx.reverse();
    }
    let mut out = Vec::new();
    let mut garde = 0;
    while idx.len() > 3 && garde < 10_000 {
        garde += 1;
        let n = idx.len();
        let mut coupe = false;
        for i in 0..n {
            let (a, b, c) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            if (p[b] - p[a]).perp_dot(p[c] - p[b]) <= 0.0 {
                continue; // sommet rentrant
            }
            let dedans = idx.iter().any(|&k| {
                if k == a || k == b || k == c {
                    return false;
                }
                let s = |u: Vec2, v: Vec2, w: Vec2| (v - u).perp_dot(w - u);
                // Un sommet SUR un bord compte comme dedans (sinon une oreille
                // peut enjamber un sommet rentrant aligné).
                s(p[a], p[b], p[k]) >= 0.0 && s(p[b], p[c], p[k]) >= 0.0 && s(p[c], p[a], p[k]) >= 0.0
            });
            if !dedans {
                out.push([a, b, c]);
                idx.remove(i);
                coupe = true;
                break;
            }
        }
        if !coupe {
            break; // polygone dégénéré : on s'arrête
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// Rubans des voies de circulation (ou leurs axes jaunes), en coordonnées
/// monde relatives à l'altitude du terrain.
fn maillage_voies(g: &Geometrie, axe_jaune: bool) -> Mesh {
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    for v in &g.voies {
        let (larg, y) = if axe_jaune { (0.3, 0.03) } else { (v.largeur, 0.015) };
        for w in v.axe.windows(2) {
            let (a, b) = (Vec2::new(w[0][0], w[0][1]), Vec2::new(w[1][0], w[1][1]));
            let l = a.distance(b);
            if l < 0.1 {
                continue;
            }
            let d = (b - a) / l;
            let n = Vec2::new(-d.y, d.x) * larg / 2.0;
            // Prolonge de la demi-largeur pour fermer les coudes.
            let (a, b) = if axe_jaune { (a, b) } else { (a - d * larg / 2.0, b + d * larg / 2.0) };
            let i0 = pos.len() as u32;
            for q in [a - n, b - n, b + n, a + n] {
                pos.push([q.x, y, -q.y]);
                uv.push([q.x / 12.0, q.y / 12.0]);
            }
            idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Aires de trafic (polygones OSM triangulés).
fn maillage_aires(g: &Geometrie) -> Mesh {
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    for a in &g.aires {
        let p: Vec<Vec2> = a.contour.iter().map(|q| Vec2::new(q[0], q[1])).collect();
        let i0 = pos.len() as u32;
        for q in &p {
            pos.push([q.x, 0.0, -q.y]);
            uv.push([q.x / 7.5, q.y / 7.5]);
        }
        for t in trianguler(&p) {
            // (est, nord) direct → (x, −z) : on inverse l'ordre pour une normale +Y.
            idx.extend_from_slice(&[i0 + t[0] as u32, i0 + t[2] as u32, i0 + t[1] as u32]);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Aérogare, tour de contrôle, hangars, manche à air, balisage d'obstacle.
fn buildings(
    commands: &mut Commands,
    root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    _tex: &Textures,
) {
    let m = |materials: &mut Assets<StandardMaterial>, c: Color, rough: f32, metal: f32| {
        materials.add(StandardMaterial { base_color: c, perceptual_roughness: rough, metallic: metal, ..default() })
    };
    let facade = m(materials, Color::srgb(0.86, 0.85, 0.82), 0.8, 0.0);
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.30, 0.38),
        perceptual_roughness: 0.08,
        metallic: 0.3,
        reflectance: 0.8,
        ..default()
    });
    let roof = m(materials, Color::srgb(0.78, 0.80, 0.82), 0.35, 0.7);
    let hangar = m(materials, Color::srgb(0.72, 0.74, 0.76), 0.45, 0.6);
    let door = m(materials, Color::srgb(0.30, 0.36, 0.42), 0.5, 0.5);
    let red = m(materials, Color::srgb(0.85, 0.12, 0.08), 0.6, 0.0);
    let white = m(materials, Color::srgb(0.95, 0.95, 0.95), 0.6, 0.0);
    let orange = m(materials, Color::srgb(0.98, 0.45, 0.08), 0.7, 0.0);
    let beacon = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.1, 0.05),
        emissive: LinearRgba::rgb(8.0, 0.4, 0.2),
        ..default()
    });

    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let cyl = meshes.add(Cylinder::new(1.0, 1.0));
    let boxed = |lat: f32, y0: f32, along: f32, w: f32, h: f32, l: f32| {
        at(lat, y0 + h / 2.0, along).with_scale(Vec3::new(w, h, l))
    };

    commands.entity(root).with_children(|p| {
        let mut part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
            p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t));
        };

        // (L'aérogare est un monument modélisé à part : pois.json « aerogare-maya-maya ».)

        // Tour de contrôle : fût, vigie vitrée, toit, feu d'obstacle.
        let (tl, ta) = disposition().tour;
        part(&cyl, &facade, at(tl, 16.0, ta).with_scale(Vec3::new(3.5, 32.0, 3.5)));
        part(&cyl, &facade, at(tl, 32.5, ta).with_scale(Vec3::new(6.5, 1.0, 6.5)));
        part(&cyl, &glass, at(tl, 35.5, ta).with_scale(Vec3::new(6.0, 5.0, 6.0)));
        part(&cyl, &roof, at(tl, 38.4, ta).with_scale(Vec3::new(7.0, 0.8, 7.0)));
        part(&cyl, &facade, at(tl, 40.0, ta).with_scale(Vec3::new(0.15, 2.4, 0.15)));
        part(&cube, &beacon, at(tl, 41.3, ta).with_scale(Vec3::splat(0.5)));
        // Bloc technique au pied de la tour.
        part(&cube, &facade, boxed(tl + 6.0, 0.0, ta, 22.0, 7.0, 30.0));

        // Hangars de l'aéroclub (aire nord-ouest) : toit en voûte = cylindre couché.
        let (lat_h, ref alongs) = disposition().hangars;
        for (i, &a) in alongs.iter().enumerate() {
            let lat = lat_h;
            let (w, l) = (40.0, 50.0 - i as f32 * 6.0);
            part(&cube, &hangar, boxed(lat, 0.0, a, l, 8.0, w));
            part(
                &cyl,
                &hangar,
                at(lat, 8.0, a)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(w * 0.32, l, w * 0.5)),
            );
            // Portes (côté aire, vers la piste).
            part(&cube, &door, boxed(lat + l / 2.0 + 0.05, 0.0, a, 0.2, 7.0, w * 0.85));
        }

        // Caserne pompiers + citerne, côté sud-est, à mi-piste.
        let (pl, pa) = disposition().pompiers;
        part(&cube, &red, boxed(pl, 0.0, pa, 30.0, 7.0, 45.0));
        part(&cube, &white, boxed(pl, 7.0, pa, 31.0, 0.6, 46.0));
        part(&cyl, &white, at(pl + 30.0, 5.0, pa + 60.0).with_scale(Vec3::new(6.0, 10.0, 6.0)));

        // Manche à air (près du seuil 05, à gauche) : mât + cône rayé.
        let (wl, wa) = (-75.0, thr05() + 300.0);
        part(&cyl, &white, at(wl, 3.0, wa).with_scale(Vec3::new(0.12, 6.0, 0.12)));
        for (k, mat) in [&orange, &white, &orange, &white, &orange].into_iter().enumerate() {
            let r = 0.45 - k as f32 * 0.05;
            part(
                &cyl,
                mat,
                at(wl + 0.4 + k as f32 * 0.7, 5.8, wa)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2 + 0.2))
                    .with_scale(Vec3::new(r, 0.7, r)),
            );
        }
    });
}

/// Met à jour la couleur des feux PAPI selon la pente vue de l'avion.
pub(crate) fn update_papi(
    sim: Res<Sim>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    q: Query<(&Papi, &MeshMaterial3d<StandardMaterial>)>,
) {
    let pos = sim.0.state.position_arr();
    for (papi, mat) in &q {
        let (pente, devant) = pente_papi(pos[0], pos[1], sim.0.state.altitude(), papi.piste23);
        if let Some(m) = materials.get_mut(&mat.0) {
            // Vu de dos (avion déjà passé), le PAPI ne montre rien.
            let c = if !devant {
                Color::srgb(0.08, 0.08, 0.08)
            } else if pente >= papi.angle {
                Color::WHITE
            } else {
                Color::srgb(1.0, 0.08, 0.05)
            };
            if m.base_color != c {
                m.base_color = c;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piste_face_au_vent_avec_hysteresis() {
        // Vent du 230° (sud-ouest) : 23.
        assert_eq!(piste_selon_vent(230.0, 8.0, Piste::P05), Piste::P23);
        // Vent arrière faible sur la 05 : on garde la 05 (ILS).
        assert_eq!(piste_selon_vent(230.0, 2.5, Piste::P05), Piste::P05);
        // Vent de travers pur : on ne bascule pas.
        assert_eq!(piste_selon_vent(140.0, 10.0, Piste::P23), Piste::P23);
        assert_eq!(piste_selon_vent(50.0, 6.0, Piste::P23), Piste::P05);
        // Le seuil 23 vu par la 23 est le seuil 05 vu par la 05.
        let (n, e) = rwy_to_ned(-thr05(), 0.0);
        let (n5, e5) = Piste::P23.vers_05(n, e);
        let (a, l) = ned_to_rwy(n5, e5);
        assert!((a - thr05()).abs() < 0.5 && l.abs() < 0.5);
        assert!((Piste::P23.cap() - 230.07).abs() < 0.01);
        // Finale 23 : 3 km avant le seuil 23, cap 230, l'approche 23 le voit à 3 km + 400 m.
        let s = final_approach_state_piste(Piste::P23, 3000.0, 160.0, 33.0);
        assert!(crate::aerodrome::heading_delta(s.heading_deg(), 230.07).abs() < 0.5);
        let a = approche(Piste::P23, s.position.x, s.position.y, s.altitude());
        assert!((a.to_td - 3400.0).abs() < 1.0 && a.lat.abs() < 0.5);
        // Elle vole vers le seuil 23.
        let (va, _) = ned_dir_to_rwy(s.velocity.x, s.velocity.y);
        assert!(va < 0.0);
    }

    #[test]
    fn piste_se_mouille_vite_et_seche_lentement() {
        let mut h = 0.0;
        for _ in 0..600 {
            h = evolution_humidite(h, true, 0.5, 0.1);
        }
        assert!(h > 0.99, "mouillée en une minute : {h}");
        for _ in 0..600 {
            h = evolution_humidite(h, false, 0.5, 0.1);
        }
        assert!(h > 0.7, "encore humide une minute après l'averse : {h}");
    }

    #[test]
    fn repere_piste_aller_retour() {
        for (n, e) in [(0.0, 0.0), (1000.0, -300.0), (-2500.0, 4000.0)] {
            let (a, l) = ned_to_rwy(n, e);
            let (n2, e2) = rwy_to_ned(a, l);
            assert!((n - n2).abs() < 1e-2 && (e - e2).abs() < 1e-2);
        }
        // Le seuil 23 est au nord-est de l'origine.
        let (n, e) = rwy_to_ned(-thr05(), 0.0);
        assert!(n > 0.0 && e > 0.0);
    }

    #[test]
    fn depart_aligne_au_cap_050() {
        let s = runway_start_state();
        assert!((s.heading_deg() - 50.0).abs() < 0.1, "{}", s.heading_deg());
        let p = s.position_arr();
        let (a, l) = ned_to_rwy(p[0], p[1]);
        assert!((a - (thr05() + 40.0)).abs() < 0.1 && l.abs() < 0.1);
    }

    #[test]
    fn finale_sur_le_plan_de_descente_en_vue() {
        let s = final_approach_state(2500.0, 150.0, 50.0);
        assert!((s.heading_deg() - 50.0).abs() < 0.1);
        let p = s.position_arr();
        let app = approach05(p[0], p[1], s.altitude());
        assert!((app.to_td - 2900.0).abs() < 0.5);
        assert!(app.lat.abs() < 0.1);
        // La vitesse est dans l'axe de la piste.
        let v = s.velocity;
        let (va, vl) = ned_dir_to_rwy(v.x, v.y);
        assert!((va - 50.0).abs() < 0.01 && vl.abs() < 0.01);
    }

    #[test]
    fn terrain_plat_sur_tout_l_aerodrome() {
        for (a, l) in [(0.0, 0.0), (thr05(), 0.0), (-thr05(), 0.0), (0.0, 238.0), (-640.0, 530.0), (-800.0, 700.0), (530.0, -270.0)] {
            let (n, e) = rwy_to_ned(a, l);
            assert_eq!(airfield_distance(n, e), 0.0, "({a}, {l})");
        }
        let (n, e) = rwy_to_ned(-4000.0, 0.0);
        assert!(airfield_distance(n, e) > 1000.0);
        assert!(in_approach_funnel(n, e));
    }

    #[test]
    fn piste_a_l_elevation_reelle() {
        use crate::world::terrain_height;
        for along in [thr05(), 0.0, -thr05()] {
            let (n, e) = rwy_to_ned(along, 0.0);
            assert_eq!(terrain_height(n, e), field_elev());
        }
        // Au départ, l'avion est posé (CG ≈ 1,5 m au-dessus de la piste).
        let s = runway_start_state();
        assert!((s.altitude() - field_elev() - 1.48).abs() < 0.01);
        // En finale, la hauteur est comptée au-dessus de la piste.
        let f = final_approach_state(2000.0, 150.0, 50.0);
        assert!((f.altitude() - field_elev() - 150.0).abs() < 0.01);
    }

    #[test]
    fn ecart_de_cap() {
        assert!((heading_delta(10.0, 350.0) - 20.0).abs() < 1e-4);
        assert!((heading_delta(230.0, 50.0).abs() - 180.0).abs() < 1e-4);
    }
}

#[cfg(test)]
mod tests_osm {
    use super::*;

    #[test]
    fn triangulation_d_un_polygone_concave() {
        // « L » : 6 sommets → 4 triangles, aire conservée.
        let p = [Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0), Vec2::new(2.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 2.0), Vec2::new(0.0, 2.0)];
        let t = trianguler(&p);
        assert_eq!(t.len(), 4);
        let a: f32 = t.iter().map(|t| aire_polygone(&[p[t[0]], p[t[1]], p[t[2]]]).abs()).sum();
        assert!((a - 3.0).abs() < 1e-4);
    }

    #[test]
    fn geometrie_osm_de_fcbb() {
        let g = geometrie();
        assert!(g.voies.len() > 10 && !g.aires.is_empty());
        // Toutes les aires de trafic sont sur l'aérodrome aplani.
        for a in &g.aires {
            for p in &a.contour {
                assert!(airfield_distance(p[1], p[0]) < 200.0, "{p:?}");
            }
        }
        // L'aire principale est au sud-est de la piste (côté aérogare).
        let (c, _) = aire_principale();
        assert!(ned_to_rwy(c.y, c.x).1 > 0.0);
    }
}
