//! Cinématique de Maya-Maya : un C172 décolle de la piste 05, puis un autre
//! s'y pose, en boucle, filmés en plusieurs plans. Sert de fond vivant au
//! générique (`generique.rs`) et au tableau de bord (`dashboard.rs`).
//!
//! L'avion n'est pas simulé : sa trajectoire est scriptée (roulage, rotation,
//! montée à ~700 ft/min ; finale à 3°, arrondi, roulage) pour un rendu propre
//! à chaque passage.

use bevy::prelude::*;

use crate::aerodrome::{rwy_to_ned, AIM_FROM_THR, rwy_hdg_deg, thr05};
use crate::aircraft_view::AircraftRoot;
use crate::camera::ChaseCam;
use crate::flight::{ned_to_bevy, FlightInput};
use crate::pages::AppState;
use crate::world::{smoothstep, GameClock, field_elev};

pub(crate) struct CinematiquePlugin;

impl Plugin for CinematiquePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cinematique>()
            .add_systems(OnEnter(AppState::Generique), entrer)
            .add_systems(OnEnter(AppState::MainMenu), entrer)
            .add_systems(OnEnter(AppState::Formation), entrer)
            .add_systems(OnExit(AppState::Generique), sortir)
            .add_systems(OnExit(AppState::MainMenu), sortir)
            .add_systems(OnExit(AppState::Formation), sortir)
            .add_systems(
                Update,
                (heure_tableau.run_if(not(in_state(AppState::Generique))), crate::world::update_daynight, avion, camera)
                    .chain()
                    .run_if(active),
            );
    }
}

/// Heure du jour derrière le tableau de bord (matinée claire).
const HEURE_TABLEAU: f32 = 9.5;

/// États où la cinématique sert de fond : générique, tableau de bord, cours.
pub(crate) fn fond_video(s: AppState) -> bool {
    matches!(s, AppState::Generique | AppState::MainMenu | AppState::Formation)
}

fn active(state: Res<State<AppState>>) -> bool {
    fond_video(*state.get())
}

/// Le tableau de bord garde la même lumière tant qu'on y reste.
fn heure_tableau(mut c: ResMut<GameClock>) {
    c.hours = HEURE_TABLEAU;
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Scene {
    #[default]
    Decollage,
    Atterrissage,
}

#[derive(Resource, Default)]
pub(crate) struct Cinematique {
    /// Avion immobile au seuil (logo du générique).
    pub(crate) en_pause: bool,
    pub(crate) scene: Scene,
    /// Temps depuis le début de la scène (s).
    pub(crate) s: f32,
    /// Position sur l'axe (m depuis le centre de piste), hauteur (m sol), vitesse (m/s).
    along: f32,
    h: f32,
    v: f32,
    /// Abscisse du décollage / du toucher (placement des caméras fixes).
    repere: Option<f32>,
    /// Instant du toucher (s).
    toucher: Option<f32>,
    lisse: Option<Vec3>,
    /// Gaz d'avant la cinématique (rendus en sortie).
    gaz: Option<f32>,
    heure: Option<f32>,
}

/// Vitesse de rotation (m/s, ≈ 55 kt) et accélération au roulage (m/s²).
const VR: f32 = 28.0;
const ACCEL: f32 = 2.6;
/// Fin de la scène de décollage (s) : l'avion est haut, on passe à l'atterrissage.
const FIN_DECOLLAGE: f32 = VR / ACCEL + 26.0;
/// Début de la finale : distance avant le point visé (m) ; pente 3°.
const FINALE_M: f32 = 1700.0;
const PENTE: f32 = 0.0524;
/// Hauteur d'arrondi (m).
const ARRONDI_M: f32 = 9.0;

impl Cinematique {
    /// Régime moteur affiché (0..1) : l'avion scripté n'est pas simulé, son
    /// hélice suit la scène (plein gaz au décollage, réduit en finale).
    pub(crate) fn regime(&self) -> f32 {
        match self.scene {
            _ if self.en_pause => 0.3,
            Scene::Decollage => 1.0,
            Scene::Atterrissage if self.toucher.is_some() => 0.3,
            Scene::Atterrissage => 0.55,
        }
    }

    fn depart(&mut self, scene: Scene) {
        self.scene = scene;
        self.s = 0.0;
        self.repere = None;
        self.toucher = None;
        self.lisse = None;
        match scene {
            Scene::Decollage => {
                self.along = thr05() + 40.0;
                self.h = 0.0;
                self.v = 0.0;
            }
            Scene::Atterrissage => {
                let vise = thr05() + AIM_FROM_THR;
                self.along = vise - FINALE_M;
                self.h = FINALE_M * PENTE;
                self.v = 33.0;
            }
        }
    }

    /// Avance l'avion de `dt` secondes ; renvoie l'assiette (rad).
    fn avancer(&mut self, dt: f32) -> f32 {
        self.s += dt;
        match self.scene {
            Scene::Decollage => {
                let tr = VR / ACCEL;
                self.v = if self.s < tr { ACCEL * self.s } else { (VR + 0.8 * (self.s - tr)).min(36.0) };
                let vz = 3.6 * smoothstep(tr + 0.8, tr + 4.0, self.s);
                self.along += self.v * dt;
                self.h += vz * dt;
                if self.h > 0.5 && self.repere.is_none() {
                    self.repere = Some(self.along);
                }
                if self.s > FIN_DECOLLAGE {
                    self.depart(Scene::Atterrissage);
                }
                8f32.to_radians() * smoothstep(tr - 0.3, tr + 1.5, self.s)
            }
            Scene::Atterrissage => {
                let vise = thr05() + AIM_FROM_THR;
                if let Some(t0) = self.toucher {
                    // Roulage : freinage jusqu'à 8 m/s, puis nouvelle boucle.
                    self.v = (self.v - 2.2 * dt).max(8.0);
                    self.along += self.v * dt;
                    if self.s > t0 + 13.0 {
                        self.depart(Scene::Decollage);
                    }
                    5f32.to_radians() * (1.0 - smoothstep(t0, t0 + 2.5, self.s))
                } else if self.h > ARRONDI_M && self.repere.is_none() {
                    // Finale sur le plan à 3°.
                    self.along += self.v * dt;
                    self.h = ((vise - self.along) * PENTE).max(ARRONDI_M - 0.01);
                    2f32.to_radians()
                } else {
                    // Arrondi : la descente ralentit, l'avion se cabre et touche.
                    self.repere.get_or_insert(self.along);
                    self.v = (self.v - 1.0 * dt).max(28.0);
                    self.along += self.v * dt;
                    self.h -= (0.45 * self.h + 0.25) * dt;
                    if self.h <= 0.0 {
                        self.h = 0.0;
                        self.toucher = Some(self.s);
                    }
                    (2.0 + 4.0 * (1.0 - self.h / ARRONDI_M).clamp(0.0, 1.0)).to_radians()
                }
            }
        }
    }
}

/// Point (le long de l'axe, latéral, hauteur sol) → repère Bevy.
pub(crate) fn monde(along: f32, lat: f32, h: f32) -> Vec3 {
    let (n, e) = rwy_to_ned(along, lat);
    ned_to_bevy([n, e, -(field_elev() + h)])
}

/// Hauteur du centre de gravité au-dessus du sol, avion posé.
fn hauteur_train() -> f32 {
    -fdm::State::on_ground().position.z
}

fn entrer(state: Res<State<AppState>>, mut c: ResMut<Cinematique>, mut input: ResMut<FlightInput>, mut clock: ResMut<GameClock>) {
    c.gaz.get_or_insert(input.throttle);
    c.heure.get_or_insert(clock.hours);
    input.throttle = 1.0;
    // Lever du soleil pour le générique, matinée claire au tableau de bord.
    clock.hours = if *state.get() == AppState::Generique { 6.35 } else { HEURE_TABLEAU };
    if c.s == 0.0 {
        c.depart(Scene::Decollage);
    }
}

#[allow(clippy::too_many_arguments)]
fn sortir(
    mut transitions: EventReader<StateTransitionEvent<AppState>>,
    mut c: ResMut<Cinematique>,
    mut input: ResMut<FlightInput>,
    mut clock: ResMut<GameClock>,
    sim: Res<crate::flight::Sim>,
    pose: Res<crate::flight::FlightPose>,
    mut avion: Query<&mut Transform, With<AircraftRoot>>,
    mut cam: Query<&mut Projection, With<ChaseCam>>,
) {
    // Du générique au tableau de bord, la cinématique continue sans coupure.
    let vers = transitions.read().last().and_then(|t| t.entered);
    if vers.is_some_and(fond_video) {
        return;
    }
    if let Some(g) = c.gaz.take() {
        input.throttle = g;
    }
    if let Some(h) = c.heure.take() {
        clock.hours = h;
    }
    // L'avion revient là où la simulation le place.
    let (pos, rot) = pose.render(&sim, 1.0);
    for mut t in &mut avion {
        t.translation = pos;
        t.rotation = rot;
    }
    for mut p in &mut cam {
        *p = Projection::Perspective(PerspectiveProjection::default());
    }
}

fn avion(time: Res<Time>, mut c: ResMut<Cinematique>, mut q: Query<&mut Transform, With<AircraftRoot>>) {
    let assiette = if c.en_pause {
        c.depart(Scene::Decollage);
        0.0
    } else {
        c.avancer(time.delta_secs().min(0.1))
    };
    let cap = rwy_hdg_deg().to_radians();
    let (sh, ch) = cap.sin_cos();
    let (sp, cp) = assiette.sin_cos();
    let avant = ned_to_bevy([ch * cp, sh * cp, -sp]);
    let haut = ned_to_bevy([ch * sp, sh * sp, -cp]);
    let pos = monde(c.along, 0.0, hauteur_train() + c.h);
    for mut t in &mut q {
        t.translation = pos;
        t.rotation = Transform::IDENTITY.looking_to(avant, haut).rotation;
    }
}

fn camera(
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut c: ResMut<Cinematique>,
    avion: Query<&Transform, (With<AircraftRoot>, Without<ChaseCam>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<ChaseCam>>,
) {
    let Ok(a) = avion.get_single() else { return };
    let Ok((mut t, mut proj)) = cam.get_single_mut() else { return };
    let p = a.translation;
    let s = c.s;
    // Page des cours : la caméra montre l'aérogare et l'aéroclub (les avions
    // continuent de décoller et d'atterrir derrière).
    if *state.get() == AppState::Formation {
        let (pos, cible, fov) = plan_aerogare(time.elapsed_secs());
        *t = Transform::from_translation(pos).looking_at(cible, Vec3::Y);
        let fov = fov.to_radians();
        if !matches!(&*proj, Projection::Perspective(pp) if (pp.fov - fov).abs() < 1e-3) {
            *proj = Projection::Perspective(PerspectiveProjection { fov, ..default() });
        }
        c.lisse = None;
        return;
    }
    let (pos, fov, suivi): (Vec3, f32, bool) = match c.scene {
        Scene::Decollage => {
            let tr = VR / ACCEL;
            if s < 5.5 {
                // 1. Plan large au ras de la piste, l'avion aligné.
                (monde(thr05() + 260.0, -32.0, 2.2), 38.0, false)
            } else if s < tr + 5.0 {
                // 2. Travelling le long de l'avion (roulage, rotation).
                (monde(c.along - 16.0, 17.0, 2.0 + 0.6 * c.h), 50.0, true)
            } else if s < tr + 17.0 {
                // 3. Caméra au sol en bout de piste : l'avion monte et passe.
                let a0 = c.repere.unwrap_or(c.along);
                (monde(a0 + 820.0, 70.0, 4.0), 30.0, false)
            } else {
                // 4. Orbite lente autour de l'avion en montée.
                let ang = 0.10 * (s - tr - 17.0) + 2.4;
                (p + Vec3::new(ang.cos() * 38.0, 5.0, ang.sin() * 38.0), 46.0, true)
            }
        }
        Scene::Atterrissage => {
            let vise = thr05() + AIM_FROM_THR;
            match c.toucher {
                // 3. Roulage : travelling latéral.
                Some(t0) if s > t0 + 2.5 => (monde(c.along - 12.0, -22.0, 2.6), 44.0, true),
                // 2. Caméra fixe près de la zone de toucher.
                _ if s > 9.0 => (monde(vise + 150.0, 48.0, 2.4), 30.0, false),
                // 1. Poursuite derrière, en finale.
                _ => (monde(c.along - 34.0, -14.0, c.h + 6.0), 44.0, true),
            }
        }
    };
    // Plans suivis lissés ; les plans fixes coupent net.
    let pos = if suivi {
        let k = 1.0 - (-6.0 * time.delta_secs()).exp();
        let l = c.lisse.map_or(pos, |l| l.lerp(pos, k));
        c.lisse = Some(l);
        l
    } else {
        c.lisse = None;
        pos
    };
    *t = Transform::from_translation(pos).looking_at(p + Vec3::Y * 0.8, Vec3::Y);
    let fov = fov.to_radians();
    if !matches!(&*proj, Projection::Perspective(pp) if (pp.fov - fov).abs() < 1e-3) {
        *proj = Projection::Perspective(PerspectiveProjection { fov, ..default() });
    }
}

/// Plans sur l'aérogare et l'aéroclub (cycle de 60 s) : approche lente de la
/// façade de l'aéroclub (enseigne lisible), puis plan large depuis l'aire de
/// trafic avec l'aéroclub, la tour et l'aérogare ensemble.
/// Renvoie (caméra, point visé, champ en degrés).
/// Dev : `ACADEMIE_PLAN_T=s` fige le temps du plan (captures).
pub(crate) fn plan_aerogare(t: f32) -> (Vec3, Vec3, f32) {
    use crate::aeroclub::{aeroclub, aerogare};
    let t = std::env::var("ACADEMIE_PLAN_T").ok().and_then(|v| v.parse().ok()).unwrap_or(t);
    let u = t.rem_euclid(60.0);
    let (ca, cl) = aeroclub();
    if u < 30.0 {
        // Approche de l'aéroclub, de trois quarts, au ras du sol.
        let k = smoothstep(0.0, 30.0, u);
        let d = 150.0 - 75.0 * k;
        let pos = monde(ca - 0.45 * d, cl - d, 3.5 + 2.0 * k);
        (pos, monde(ca - 4.0, cl, 7.5), 40.0)
    } else {
        // Plan large : aéroclub à gauche, tour au centre, aérogare à droite ;
        // lente dérive latérale.
        let k = smoothstep(30.0, 60.0, u);
        let milieu = 0.5 * (ca + aerogare().0);
        let pos = monde(milieu + 120.0 - 70.0 * k, 530.0, 12.0);
        (pos, monde(milieu + 90.0 - 40.0 * k, 700.0, 12.0), 66.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decollage_puis_atterrissage_en_boucle() {
        let mut c = Cinematique::default();
        c.depart(Scene::Decollage);
        let dt = 1.0 / 30.0;
        let mut monte = false;
        while c.scene == Scene::Decollage {
            c.avancer(dt);
            monte |= c.h > 60.0;
            assert!(c.s < 120.0);
        }
        assert!(monte, "l'avion doit monter avant la coupe");
        // Finale puis toucher près du point visé, puis retour au décollage.
        let vise = thr05() + AIM_FROM_THR;
        let mut toucher = None;
        while c.scene == Scene::Atterrissage {
            c.avancer(dt);
            if c.toucher.is_some() && toucher.is_none() {
                toucher = Some(c.along);
            }
            assert!(c.h >= 0.0 && c.s < 200.0);
        }
        let x = toucher.expect("l'avion doit toucher");
        assert!((x - vise).abs() < 450.0, "toucher à {} m du point visé", x - vise);
        assert_eq!(c.scene, Scene::Decollage);
    }
}
