//! Rejeu de la trace du vol (comme Air Navigation Pro) : la position de l'avion
//! est enregistrée tout au long du vol ; la touche W ouvre une fenêtre qui
//! rejoue la trace sur une carte (trajectoire colorée par l'altitude, piste et
//! CTR de Maya-Maya en repère), avec un marqueur mobile et une barre de temps.
//!
//! Touche W : ouvrir / fermer le rejeu. Touche D : lecture / pause.

use bevy::prelude::*;

use crate::aerodrome::{rwy_to_ned, thr05};
use crate::carte_nav::{image, Toile, Vue};
use crate::flight::Sim;
use crate::input::SimCommand;
use crate::pages::{AppState, UiFonts};
use crate::plan_vol::CTR_RAYON_M;

/// Un point de la trace.
#[derive(Clone, Copy)]
struct Echantillon {
    n: f32,
    e: f32,
    alt: f32,
    trk: f32,
    t: f32,
}

/// Intervalle d'enregistrement (s) et nombre maximal de points gardés.
const INTERVALLE: f32 = 0.5;
const MAX_POINTS: usize = 4000;
/// Durée d'un rejeu complet (s) : le vol entier défile en ce temps.
const DUREE_REJEU: f32 = 30.0;
/// Taille de l'image du rejeu (px) ; la barre de temps occupe le bas.
const MW: u32 = 540;
const MH: u32 = 384;
const BAS_TIMELINE: f32 = 18.0;

pub(crate) struct RejeuPlugin;

impl Plugin for RejeuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TraceVol>()
            .insert_resource(Rejeu::default())
            .add_systems(OnEnter(AppState::Flight), (spawn, reset_trace))
            .add_systems(Update, (enregistrer, touche, maj).chain().run_if(in_state(AppState::Flight)));
    }
}

#[derive(Resource, Default)]
struct TraceVol {
    points: Vec<Echantillon>,
    accum: f32,
    horloge: f32,
}

#[derive(Resource)]
struct Rejeu {
    ouvert: bool,
    lecture: bool,
    /// Avancement du rejeu (0..1).
    f: f32,
    image: Handle<Image>,
    timer: Timer,
}

impl Default for Rejeu {
    fn default() -> Self {
        Self { ouvert: false, lecture: true, f: 0.0, image: Handle::default(), timer: Timer::from_seconds(0.1, TimerMode::Repeating) }
    }
}

#[derive(Component)]
struct Racine;
#[derive(Component)]
struct Bandeau;
#[derive(Component)]
struct Vignette;

fn vue() -> Vue {
    Vue { e0: 0.0, e1: 1.0, n0: 0.0, n1: 1.0, w: MW, h: MH }
}

fn reset_trace(mut trace: ResMut<TraceVol>) {
    trace.points.clear();
    trace.accum = 0.0;
    trace.horloge = 0.0;
}

fn spawn(mut commands: Commands, fonts: Res<UiFonts>, mut rejeu: ResMut<Rejeu>, mut images: ResMut<Assets<Image>>) {
    rejeu.image = images.add(image(&vue(), vec![0; (MW * MH * 4) as usize]));
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(50.0),
                left: Val::Percent(50.0),
                margin: UiRect { left: Val::Px(-(MW as f32) / 2.0), top: Val::Px(-(MH as f32) / 2.0 - 16.0), ..default() },
                width: Val::Px(MW as f32),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor(Color::srgb(0.14, 0.14, 0.16)),
            BackgroundColor(Color::srgb(0.05, 0.06, 0.08)),
            Visibility::Hidden,
            StateScoped(AppState::Flight),
            Racine,
        ))
        .with_children(|r| {
            r.spawn((
                Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)), ..default() },
                Text::new(""),
                police(13.0),
                TextColor(Color::srgb(0.85, 0.92, 1.0)),
                Bandeau,
            ));
            r.spawn((Node { width: Val::Px(MW as f32), height: Val::Px(MH as f32), ..default() }, ImageNode::new(rejeu.image.clone()), Vignette));
        });
}

/// Enregistre un point toutes les `INTERVALLE` secondes pendant le vol.
fn enregistrer(time: Res<Time>, sim: Res<Sim>, mut trace: ResMut<TraceVol>) {
    let dt = time.delta_secs();
    trace.horloge += dt;
    trace.accum += dt;
    if trace.accum < INTERVALLE {
        return;
    }
    trace.accum = 0.0;
    let st = &sim.0.state;
    let pos = st.position_arr();
    let v = st.velocity;
    let trk = v.y.atan2(v.x).to_degrees();
    let t = trace.horloge;
    trace.points.push(Echantillon { n: pos[0], e: pos[1], alt: st.altitude(), trk, t });
    if trace.points.len() > MAX_POINTS {
        trace.points.remove(0);
    }
}

fn touche(mut ev: EventReader<SimCommand>, mut rejeu: ResMut<Rejeu>) {
    for e in ev.read() {
        match e {
            SimCommand::Rejeu => {
                rejeu.ouvert = !rejeu.ouvert;
                if rejeu.ouvert {
                    rejeu.f = 0.0;
                    rejeu.lecture = true;
                }
            }
            SimCommand::RejeuPause => rejeu.lecture = !rejeu.lecture,
            _ => {}
        }
    }
}

fn fleche(route: f32) -> &'static str {
    ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][(((route + 22.5).rem_euclid(360.0)) / 45.0) as usize % 8]
}

fn maj(
    time: Res<Time>,
    trace: Res<TraceVol>,
    mut rejeu: ResMut<Rejeu>,
    mut images: ResMut<Assets<Image>>,
    mut racine: Query<&mut Visibility, With<Racine>>,
    mut bandeau: Query<&mut Text, With<Bandeau>>,
) {
    for mut v in &mut racine {
        v.set_if_neq(if rejeu.ouvert { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !rejeu.ouvert {
        return;
    }
    if rejeu.lecture {
        rejeu.f = (rejeu.f + time.delta_secs() / DUREE_REJEU).fract();
    }
    rejeu.timer.tick(time.delta());
    if rejeu.timer.just_finished() || rejeu.lecture {
        dessiner(&trace, rejeu.f, &mut images, &rejeu.image);
    }
    // Bandeau : temps courant / total, état de lecture.
    let (tcur, ttot) = temps(&trace, rejeu.f);
    let etat = if rejeu.lecture { "▶ lecture" } else { "⏸ pause" };
    let s = if trace.points.len() < 2 {
        "REJEU — pas encore de trace (vole un peu puis rouvre)   ·   W fermer".to_string()
    } else {
        format!("REJEU DU VOL   {etat}   {}/{}   ·   W fermer · D lecture/pause", mmss(tcur), mmss(ttot))
    };
    for mut t in &mut bandeau {
        if t.0 != s {
            t.0 = s.clone();
        }
    }
}

/// Temps écoulé au point courant et temps total de la trace (s).
fn temps(trace: &TraceVol, f: f32) -> (f32, f32) {
    let p = &trace.points;
    if p.len() < 2 {
        return (0.0, 0.0);
    }
    let t0 = p.first().unwrap().t;
    let t1 = p.last().unwrap().t;
    (f * (t1 - t0), t1 - t0)
}

fn mmss(s: f32) -> String {
    let s = s.max(0.0) as i32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn dessiner(trace: &TraceVol, f: f32, images: &mut Assets<Image>, handle: &Handle<Image>) {
    let mut t = Toile::new(MW, MH);
    t.tout([0.05, 0.06, 0.08]);
    let pts = &trace.points;

    if pts.len() >= 2 {
        // Emprise : tous les points + l'origine (aérodrome), avec une marge.
        let (mut n0, mut n1, mut e0, mut e1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for p in pts {
            n0 = n0.min(p.n);
            n1 = n1.max(p.n);
            e0 = e0.min(p.e);
            e1 = e1.max(p.e);
        }
        let marge = ((n1 - n0).max(e1 - e0) * 0.1).max(500.0);
        n0 -= marge;
        n1 += marge;
        e0 -= marge;
        e1 += marge;
        // Échelle uniforme (nord en haut), carte centrée.
        let hw = MW as f32;
        let hh = MH as f32 - BAS_TIMELINE;
        let sc = (hw / (e1 - e0)).min(hh / (n1 - n0));
        let cx = (e0 + e1) / 2.0;
        let cy = (n0 + n1) / 2.0;
        let px = |n: f32, e: f32| Vec2::new(hw / 2.0 + (e - cx) * sc, hh / 2.0 - (n - cy) * sc);

        // CTR (cercle) et piste de Maya-Maya, en repère.
        let vor = crate::instruments::VOR_NE;
        t.cercle(px(vor[0], vor[1]), CTR_RAYON_M * sc, 1.2, [0.20, 0.30, 0.45], 1.0, true);
        let (an, ae) = rwy_to_ned(thr05(), 0.0);
        let (bn, be) = rwy_to_ned(-thr05(), 0.0);
        t.trait_(px(an, ae), px(bn, be), 3.0, [0.55, 0.55, 0.60], 1.0, None);

        // Trace colorée par l'altitude (vert bas → magenta haut).
        let (mut amin, mut amax) = (f32::MAX, f32::MIN);
        for p in pts {
            amin = amin.min(p.alt);
            amax = amax.max(p.alt);
        }
        let span = (amax - amin).max(1.0);
        for w in pts.windows(2) {
            let u = ((w[0].alt - amin) / span).clamp(0.0, 1.0);
            let col = [0.20 + 0.70 * u, 0.80 - 0.60 * u, 0.30 + 0.40 * u];
            t.trait_(px(w[0].n, w[0].e), px(w[1].n, w[1].e), 2.0, col, 1.0, None);
        }
        // Départ (vert) et fin (gris).
        t.disque(px(pts[0].n, pts[0].e), 4.0, [0.20, 0.90, 0.35], 1.0);
        t.disque(px(pts[pts.len() - 1].n, pts[pts.len() - 1].e), 3.5, [0.70, 0.70, 0.72], 1.0);
        // Marqueur mobile au point courant.
        let i = (f * (pts.len() - 1) as f32).round() as usize;
        let i = i.min(pts.len() - 1);
        let c = px(pts[i].n, pts[i].e);
        t.disque(c, 6.0, [0.95, 0.15, 0.60], 1.0);
        t.cercle(c, 8.0, 1.5, [1.0, 1.0, 1.0], 1.0, false);
        let _ = fleche(pts[i].trk); // (orientation indicative, marqueur rond)
    }

    // Barre de temps.
    let y = MH as f32 - BAS_TIMELINE / 2.0;
    t.trait_(Vec2::new(10.0, y), Vec2::new(MW as f32 - 10.0, y), 4.0, [0.20, 0.22, 0.26], 1.0, None);
    if pts.len() >= 2 {
        let x = 10.0 + (MW as f32 - 20.0) * f;
        t.trait_(Vec2::new(10.0, y), Vec2::new(x, y), 4.0, [0.30, 0.70, 0.95], 1.0, None);
        t.disque(Vec2::new(x, y), 5.0, [0.85, 0.92, 1.0], 1.0);
    }

    if let Some(img) = images.get_mut(handle) {
        img.data = t.octets();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmss_format() {
        assert_eq!(mmss(0.0), "0:00");
        assert_eq!(mmss(75.0), "1:15");
    }

    #[test]
    fn temps_proportionnel() {
        let mut trace = TraceVol::default();
        trace.points.push(Echantillon { n: 0.0, e: 0.0, alt: 300.0, trk: 0.0, t: 0.0 });
        trace.points.push(Echantillon { n: 100.0, e: 0.0, alt: 400.0, trk: 0.0, t: 120.0 });
        let (c, tot) = temps(&trace, 0.5);
        assert!((tot - 120.0).abs() < 1e-3 && (c - 60.0).abs() < 1e-3);
    }
}
