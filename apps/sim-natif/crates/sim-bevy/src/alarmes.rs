//! Alarmes sonores du cockpit, synthétisées (aucun fichier son) :
//!
//! - **Avertisseur de décrochage** : le sifflement d'anche continu des avions
//!   légers, dès que l'incidence approche de l'incidence critique (il est
//!   pneumatique : il marche même sans électricité) ;
//! - **Survitesse** : claquements rapides au-delà de la Vne ;
//! - **Relief** (TAWS) : tonalité deux tons + voix « Relief ! Remontez ! » ;
//! - **Alerte générale** : carillon « ding-dong » + voix pour carburant bas,
//!   panne d'alternateur, batterie faible et panne moteur en vol.
//!
//! Chaque alarme est un flux infini joué en permanence à volume nul ; on monte
//! le volume quand la condition est vraie (pas de coupure ni de latence).

use std::io::Write as _;
use std::sync::Mutex;
use std::time::Duration;

use bevy::audio::{AddAudioSource, Decodable, PlaybackMode, Source, Volume};
use bevy::prelude::*;

use crate::flight::Sim;

const SR: u32 = 44_100;
/// Vitesse à ne jamais dépasser du Diam's PI 01 (kt, trait rouge).
pub(crate) const VNE_KT: f32 = 163.0;
/// L'avertisseur siffle à ~5 kt avant le décrochage : marge d'incidence (rad).
const MARGE_AVERTISSEUR: f32 = 0.045;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Genre {
    Decrochage,
    Survitesse,
    Relief,
    Carillon,
}

#[derive(Asset, TypePath)]
pub(crate) struct SonAlarme(Genre);

pub(crate) struct Generateur {
    genre: Genre,
    n: u64,
    rng: u32,
}

impl Generateur {
    fn bruit(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    }
}

/// Échantillon de l'alarme `g` au temps `t` (s) ; `b` = bruit blanc.
pub(crate) fn echantillon(g: Genre, t: f32, b: f32) -> f32 {
    use std::f32::consts::TAU;
    match g {
        Genre::Decrochage => {
            // Anche : son riche autour de 1,6 kHz, léger vibrato.
            let f = 1_600.0 + 25.0 * (TAU * 6.0 * t).sin();
            let p = TAU * f * t;
            0.30 * (p.sin() + 0.45 * (2.0 * p).sin() + 0.2 * (3.0 * p).sin()) / 1.65
        }
        Genre::Survitesse => {
            // Claquements : 12 par seconde, bref bruit filtré qui décroît.
            let ph = (t * 12.0).fract();
            0.55 * b * (-ph * 60.0).exp()
        }
        Genre::Relief => {
            // Deux tons alternés (800 / 1 000 Hz), 2 par seconde, avec silences.
            let ph = (t * 2.0).fract();
            let f = if (t * 2.0) as u64 % 2 == 0 { 800.0 } else { 1_000.0 };
            if ph < 0.4 { 0.28 * (TAU * f * t).sin().signum() * 0.6 } else { 0.0 }
        }
        Genre::Carillon => {
            // « Ding » (880 Hz) puis « dong » (660 Hz), répétés toutes les 4 s.
            let ph = t % 4.0;
            let ding = if ph < 1.2 { (TAU * 880.0 * t).sin() * (-ph * 4.0).exp() } else { 0.0 };
            let q = ph - 0.35;
            let dong = if (0.0..1.5).contains(&q) { (TAU * 660.0 * t).sin() * (-q * 3.0).exp() } else { 0.0 };
            0.35 * (ding + dong)
        }
    }
}

impl Iterator for Generateur {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let t = self.n as f32 / SR as f32;
        self.n = (self.n + 1) % (SR as u64 * 3_600);
        let b = self.bruit();
        Some(echantillon(self.genre, t, b).clamp(-1.0, 1.0))
    }
}

impl Source for Generateur {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        SR
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for SonAlarme {
    type DecoderItem = f32;
    type Decoder = Generateur;
    fn decoder(&self) -> Generateur {
        Generateur { genre: self.0, n: 0, rng: 0x5EED_1234 }
    }
}

#[derive(Component)]
struct Alarme(Genre);

/// Conditions d'alerte de l'image précédente (pour n'annoncer qu'une fois).
#[derive(Resource, Default)]
pub(crate) struct EtatAlarmes {
    pub(crate) actives: Vec<Genre>,
    /// Messages vocaux déjà dits (carburant, alternateur…) pendant ce vol.
    dites: Vec<&'static str>,
    relief_depuis: f32,
    voix: Option<Mutex<std::process::ChildStdin>>,
    voix_essayee: bool,
}

impl EtatAlarmes {
    fn parler(&mut self, texte: &str) {
        if std::env::var("ACADEMIE_VOIX").as_deref() == Ok("0") {
            return;
        }
        if !self.voix_essayee {
            self.voix_essayee = true;
            self.voix = crate::instructeur::lancer_voix().map(Mutex::new);
        }
        let mut perdu = false;
        if let Some(v) = &self.voix {
            if let Ok(mut w) = v.lock() {
                perdu = writeln!(w, "{texte}").and_then(|_| w.flush()).is_err();
            }
        }
        if perdu {
            self.voix = None;
        }
    }
}

pub(crate) struct AlarmesPlugin;

impl Plugin for AlarmesPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<SonAlarme>()
            .add_audio_source::<SonAlarme>()
            .init_resource::<EtatAlarmes>()
            .add_systems(Startup, lancer)
            .add_systems(Update, surveiller);
    }
}

fn lancer(mut commands: Commands, mut sons: ResMut<Assets<SonAlarme>>) {
    for g in [Genre::Decrochage, Genre::Survitesse, Genre::Relief, Genre::Carillon] {
        commands.spawn((
            AudioPlayer(sons.add(SonAlarme(g))),
            PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::new(0.0), ..default() },
            Alarme(g),
        ));
    }
}

/// Ce que les alarmes surveillent, extrait de la simulation.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Lecture {
    pub(crate) au_sol: bool,
    pub(crate) kt: f32,
    pub(crate) alpha: f32,
    pub(crate) alpha_crit: f32,
    pub(crate) carburant: f32,
    pub(crate) moteur: bool,
    pub(crate) alternateur: bool,
    pub(crate) bus: bool,
    pub(crate) batterie: f32,
    pub(crate) relief: u8,
}

/// Alarmes sonores à faire entendre, et messages vocaux associés.
pub(crate) fn alarmes(l: &Lecture) -> (Vec<Genre>, Vec<&'static str>) {
    let mut sons = Vec::new();
    let mut voix = Vec::new();
    let en_vol = !l.au_sol;
    if en_vol && l.kt > 30.0 && l.alpha > l.alpha_crit - MARGE_AVERTISSEUR {
        sons.push(Genre::Decrochage);
    }
    if l.kt > VNE_KT {
        sons.push(Genre::Survitesse);
    }
    if en_vol && l.relief >= 2 {
        sons.push(Genre::Relief);
        voix.push("Relief ! Relief ! Remontez !");
    }
    if en_vol && !l.moteur {
        voix.push("Panne moteur. Vitesse de plané : soixante-huit nœuds.");
    }
    if l.carburant < 0.12 && l.moteur {
        voix.push("Carburant bas.");
    }
    if l.moteur && l.bus && !l.alternateur {
        voix.push("Panne d'alternateur.");
    }
    if l.bus && l.batterie < 0.2 {
        voix.push("Batterie faible.");
    }
    if voix.iter().any(|v| !v.starts_with("Relief")) {
        sons.push(Genre::Carillon);
    }
    (sons, voix)
}

#[allow(clippy::too_many_arguments)]
fn surveiller(
    time: Res<Time>,
    sim: Res<Sim>,
    in_flight: Res<crate::pages::InFlight>,
    opts: Res<crate::pages::GameOptions>,
    prevol: Res<crate::prevol::Prevol>,
    pv: Option<Res<crate::profil_vertical::ProfilVertical>>,
    mut etat: ResMut<EtatAlarmes>,
    sinks: Query<(&Alarme, &AudioSink)>,
) {
    let s = &sim.0;
    let t = &s.telemetry;
    let l = Lecture {
        au_sol: t.on_ground,
        kt: t.airspeed * 1.943_84,
        alpha: t.alpha,
        alpha_crit: s.aircraft.alpha_stall,
        carburant: s.fuel_fraction(),
        moteur: t.engine_running,
        alternateur: t.alternator_on,
        bus: t.electrical_on,
        batterie: t.battery,
        relief: pv.map_or(0, |p| p.niveau_alerte()),
    };
    let actif = in_flight.0 && !prevol.actif;
    let (sons, voix) = if actif { alarmes(&l) } else { (Vec::new(), Vec::new()) };
    let volume = if opts.sound_on { 1.0 } else { 0.0 };
    for (a, sink) in &sinks {
        let v = if sons.contains(&a.0) { volume } else { 0.0 };
        if (sink.volume() - v).abs() > 0.01 {
            sink.set_volume(v);
        }
    }
    // Voix : chaque message une fois par vol, sauf le relief, répété toutes les 4 s.
    if !in_flight.0 {
        etat.dites.clear();
    }
    etat.relief_depuis += time.delta_secs();
    for m in voix {
        if m.starts_with("Relief") {
            if etat.relief_depuis > 4.0 {
                etat.relief_depuis = 0.0;
                etat.parler(m);
            }
        } else if !etat.dites.contains(&m) {
            etat.dites.push(m);
            etat.parler(m);
        }
    }
    etat.actives = sons;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vol() -> Lecture {
        Lecture { kt: 95.0, alpha: 0.05, alpha_crit: 0.28, carburant: 0.8, moteur: true, alternateur: true, bus: true, batterie: 1.0, ..Default::default() }
    }

    #[test]
    fn rien_en_vol_normal() {
        let (s, v) = alarmes(&vol());
        assert!(s.is_empty() && v.is_empty());
    }

    #[test]
    fn avertisseur_avant_le_decrochage() {
        let (s, _) = alarmes(&Lecture { alpha: 0.25, kt: 55.0, ..vol() });
        assert!(s.contains(&Genre::Decrochage));
        // Au sol, pas d'avertisseur (rotation, roulage).
        let (s, _) = alarmes(&Lecture { alpha: 0.25, au_sol: true, ..vol() });
        assert!(!s.contains(&Genre::Decrochage));
    }

    #[test]
    fn survitesse_relief_et_carburant() {
        assert!(alarmes(&Lecture { kt: 170.0, ..vol() }).0.contains(&Genre::Survitesse));
        let (s, v) = alarmes(&Lecture { relief: 2, ..vol() });
        assert!(s.contains(&Genre::Relief) && v[0].starts_with("Relief"));
        let (s, v) = alarmes(&Lecture { carburant: 0.05, ..vol() });
        assert!(s.contains(&Genre::Carillon) && v.contains(&"Carburant bas."));
    }

    #[test]
    fn sons_bornes() {
        for g in [Genre::Decrochage, Genre::Survitesse, Genre::Relief, Genre::Carillon] {
            for k in 0..4_000 {
                let x = echantillon(g, k as f32 / 4_000.0 * 5.0, 0.7);
                assert!(x.is_finite() && x.abs() <= 1.0);
            }
        }
    }
}
