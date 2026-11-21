//! Audio (engine/audio) : son moteur synthétisé en temps réel (aucun fichier).


use bevy::audio::{Decodable, PlaybackMode, Source, Volume};
use bevy::prelude::*;
use std::time::Duration;

use crate::flight::*;
use crate::pages;

// ---------------------------------------------------------------------------
// Son moteur (engine/audio) : synthétisé en temps réel, AUCUN fichier externe.
//
// Contrainte de licence de la spec : jamais de son non libre. On génère donc
// le bruit moteur échantillon par échantillon — un timbre d'harmoniques (proche
// d'une dent de scie, « bourdon » du moteur) pulsé à la fréquence d'allumage,
// plus un léger souffle. `update_engine_audio` règle ensuite la HAUTEUR (régime)
// via la vitesse de lecture et le VOLUME selon les gaz et la vitesse air.
// ---------------------------------------------------------------------------
pub(crate) const ENGINE_SR: u32 = 44_100;

/// Fréquence de référence (Hz) ; la vitesse de lecture la décale selon le régime.
pub(crate) const ENGINE_FUND: f32 = 52.0;

/// Source audio « moteur » enregistrée comme asset Bevy.
#[derive(Asset, TypePath)]
pub(crate) struct EngineAudio;

/// Décodeur infini : produit le flux d'échantillons du moteur.
pub(crate) struct EngineDecoder {
    pub(crate) sample_rate: u32,
    pub(crate) phase: f32,
    pub(crate) rng: u32,
}

impl EngineDecoder {
    fn new() -> Self {
        Self { sample_rate: ENGINE_SR, phase: 0.0, rng: 0x1234_5678 }
    }

    /// Bruit blanc léger (générateur congruentiel linéaire), dans [-1, 1].
    #[inline]
    fn noise(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    }
}

impl Iterator for EngineDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.phase = (self.phase + ENGINE_FUND / self.sample_rate as f32).fract();
        let p = self.phase * std::f32::consts::TAU;

        // Timbre moteur : harmoniques décroissantes (forme ~ dent de scie).
        let mut tone = 0.0;
        for k in 1..=7 {
            tone += (p * k as f32).sin() / k as f32;
        }
        tone *= 0.32;

        // Pulsation à la fréquence d'allumage + souffle d'admission.
        let pulse = 0.55 + 0.45 * p.sin().abs();
        let breath = self.noise() * 0.12 * pulse;
        Some((tone * pulse + breath).clamp(-1.0, 1.0))
    }
}

impl Source for EngineDecoder {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None // flux infini
    }
}

impl Decodable for EngineAudio {
    type DecoderItem = f32;
    type Decoder = EngineDecoder;
    fn decoder(&self) -> Self::Decoder {
        EngineDecoder::new()
    }
}

/// Marque l'entité qui joue le son moteur.
#[derive(Component)]
pub(crate) struct EngineSound;

// ---------------------------------------------------------------------------
// Son moteur : lancement + modulation (régime via hauteur, volume via gaz).
// ---------------------------------------------------------------------------
pub(crate) fn setup_engine_audio(mut commands: Commands, mut sources: ResMut<Assets<EngineAudio>>) {
    let handle = sources.add(EngineAudio);
    commands.spawn((
        AudioPlayer(handle),
        // Source infinie : PlaybackMode::Once (pas de bufferisation d'un flux sans fin).
        // On démarre à volume nul, update_engine_audio monte le son en douceur.
        PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::new(0.0), ..default() },
        EngineSound,
    ));
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_engine_audio(
    sim: Res<Sim>,
    input: Res<FlightInput>,
    in_flight: Res<pages::InFlight>,
    opts: Res<pages::GameOptions>,
    state: Res<State<pages::AppState>>,
    cine: Res<crate::cinematique::Cinematique>,
    avion: Query<&GlobalTransform, With<crate::aircraft_view::AircraftRoot>>,
    camera: Query<&GlobalTransform, With<crate::camera::ChaseCam>>,
    q: Query<&AudioSink, With<EngineSound>>,
) {
    // Le sink n'existe qu'une fois la lecture démarrée (une image après le spawn).
    let Ok(sink) = q.get_single() else {
        return;
    };

    let (target_speed, target_vol) = if crate::cinematique::fond_video(*state.get()) {
        // Générique / tableau de bord : l'avion scripté de la cinématique,
        // entendu de la caméra (plus faible quand il est loin).
        let level = cine.regime();
        let d = match (avion.get_single(), camera.get_single()) {
            (Ok(a), Ok(c)) => a.translation().distance(c.translation()),
            _ => 100.0,
        };
        let vol = if opts.sound_on { (0.08 + 0.55 * level) * attenuation(d) } else { 0.0 };
        (0.6 + 1.2 * level, vol)
    } else {
        let t = &sim.0.telemetry;
        let airflow = (t.airspeed / 90.0).clamp(0.0, 1.0);

        // Régime moteur AUDIBLE = régime disponible (0 en panne / panne sèche) × gaz.
        // Même au ralenti (gaz 0) un moteur qui tourne fait du bruit (0.25).
        let power = crate::flight::puissance_moteur(&sim.0);
        let engine_rpm = power * (0.25 + 0.75 * input.throttle);
        // Hélice en moulinet : léger souffle encore audible moteur coupé, en vol.
        let windmill = 0.10 * airflow * (1.0 - power);
        let level = (engine_rpm + windmill).clamp(0.0, 1.0);

        // Silence hors du vol (pages, pause), son coupé en options, ou moteur
        // arrêté ; sinon volume proportionnel au régime.
        let vol = if !in_flight.0 || !opts.sound_on || level < 0.01 { 0.0 } else { 0.08 + 0.55 * level };
        (0.6 + 1.2 * level, vol) // hauteur : ~0.6 (coupé) → ~1.8 (plein gaz)
    };

    // Lissage exponentiel : évite les sauts brusques de hauteur/volume.
    let speed = sink.speed() + (target_speed - sink.speed()) * 0.08;
    let vol = sink.volume() + (target_vol - sink.volume()) * 0.08;
    sink.set_speed(speed.max(0.05));
    sink.set_volume(vol.max(0.0));
}

// ---------------------------------------------------------------------------
// Vent et pluie : bruits synthétisés (aucun fichier).
// - Vent : bruit « rose » grave (filtre passe-bas), qui ondule (rafales).
// - Pluie : crépitement de gouttes (impulsions aléatoires) sur un fond chuintant.
// ---------------------------------------------------------------------------
#[derive(Asset, TypePath)]
pub(crate) struct BruitAudio {
    /// 0 : vent, 1 : pluie.
    pub(crate) sorte: u8,
}

pub(crate) struct BruitDecoder {
    sorte: u8,
    rng: u32,
    lp: f32,
    lp2: f32,
    t: f32,
    goutte: f32,
}

impl BruitDecoder {
    #[inline]
    fn alea(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    }
}

impl Iterator for BruitDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let b = self.alea();
        self.t += 1.0 / ENGINE_SR as f32;
        let x = if self.sorte == 0 {
            // Vent : deux passe-bas en série (grave, sourd) et une houle lente.
            self.lp += (b - self.lp) * 0.02;
            self.lp2 += (self.lp - self.lp2) * 0.05;
            let houle = 0.75 + 0.25 * (self.t * 0.7).sin() * (self.t * 0.23 + 1.0).sin();
            self.lp2 * 9.0 * houle
        } else {
            // Pluie : fond chuintant (passe-haut léger) + gouttes qui claquent.
            self.lp += (b - self.lp) * 0.3;
            let chuint = (b - self.lp) * 0.25;
            if self.alea() > 0.9965 {
                self.goutte = 0.6 + 0.4 * self.alea().abs();
            }
            self.goutte *= 0.985;
            chuint + self.goutte * self.alea()
        };
        Some(x.clamp(-1.0, 1.0))
    }
}

impl Source for BruitDecoder {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        ENGINE_SR
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for BruitAudio {
    type DecoderItem = f32;
    type Decoder = BruitDecoder;
    fn decoder(&self) -> Self::Decoder {
        BruitDecoder { sorte: self.sorte, rng: 0x9e37_79b9 ^ (self.sorte as u32 * 7919), lp: 0.0, lp2: 0.0, t: 0.0, goutte: 0.0 }
    }
}

#[derive(Component)]
pub(crate) struct VentSound;
#[derive(Component)]
pub(crate) struct PluieSound;

pub(crate) fn setup_bruits(mut commands: Commands, mut sources: ResMut<Assets<BruitAudio>>) {
    let reglage = PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::new(0.0), ..default() };
    commands.spawn((AudioPlayer(sources.add(BruitAudio { sorte: 0 })), reglage, VentSound));
    commands.spawn((AudioPlayer(sources.add(BruitAudio { sorte: 1 })), reglage, PluieSound));
}

/// Volume du vent selon la vitesse-air (kt) : rien à l'arrêt, fort en piqué.
pub(crate) fn volume_vent(kt: f32) -> f32 {
    ((kt - 5.0).max(0.0) / 110.0).powi(2).min(1.2) * 0.5
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_bruits(
    sim: Res<Sim>,
    input: Res<FlightInput>,
    in_flight: Res<pages::InFlight>,
    opts: Res<pages::GameOptions>,
    meteo: Res<crate::meteo::Meteo>,
    vent: Query<&AudioSink, (With<VentSound>, Without<PluieSound>)>,
    pluie: Query<&AudioSink, (With<PluieSound>, Without<VentSound>)>,
) {
    let actif = in_flight.0 && opts.sound_on;
    let kt = sim.0.telemetry.airspeed * 1.943_84;
    // En cabine, la verrière étouffe un peu le vent ; dehors on l'entend plus.
    let cabine = if input.cockpit_view { 0.8 } else { 1.0 };
    if let Ok(s) = vent.get_single() {
        let cible = if actif { volume_vent(kt) * cabine } else { 0.0 };
        s.set_volume(s.volume() + (cible - s.volume()) * 0.08);
        s.set_speed(0.8 + (kt / 150.0).min(0.8));
    }
    if let Ok(s) = pluie.get_single() {
        let pleut = meteo.ciel.reglages().pluie;
        // Plus la vitesse est grande, plus les gouttes frappent fort la verrière.
        let cible = if actif && pleut { (0.25 + 0.2 * (kt / 100.0).min(1.0)) * if input.cockpit_view { 1.0 } else { 0.5 } } else { 0.0 };
        s.set_volume(s.volume() + (cible - s.volume()) * 0.03);
    }
}

// ---------------------------------------------------------------------------
// Avions du trafic : un second son moteur, plus léger, réglé sur l'avion qui
// s'entend le plus (régime selon sa phase de vol, volume selon sa distance).
// ---------------------------------------------------------------------------
#[derive(Component)]
pub(crate) struct TraficSound;

pub(crate) fn setup_trafic_audio(mut commands: Commands, mut sources: ResMut<Assets<EngineAudio>>) {
    let handle = sources.add(EngineAudio);
    commands.spawn((AudioPlayer(handle), PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::new(0.0), ..default() }, TraficSound));
}

/// Régime (0..1) d'un avion du trafic selon ce qu'il fait.
pub(crate) fn regime_trafic(phase: crate::circulation_aerienne::Phase) -> f32 {
    use crate::circulation_aerienne::Phase::*;
    match phase {
        Parking | Absent => 0.0,
        PointArret => 0.25,
        RoulageAller | RoulageRetour | Alignement | Degagement => 0.35,
        Decollage | RemiseGaz => 1.0,
        Toucher => 0.8,
        Finale | Espacement => 0.45,
        Circuit | Arrivee | SortieZone => 0.7,
    }
}

/// Affaiblissement pour le trafic : net jusqu'à 60 m, muet au-delà de ~3 km.
pub(crate) fn attenuation_trafic(d: f32) -> f32 {
    ((60.0 / d.max(1.0)) - 0.02).clamp(0.0, 1.0)
}

pub(crate) fn update_trafic_audio(
    avions: Query<(&crate::circulation_aerienne::AvionIA, &GlobalTransform)>,
    camera: Query<&GlobalTransform, With<crate::camera::ChaseCam>>,
    in_flight: Res<pages::InFlight>,
    opts: Res<pages::GameOptions>,
    q: Query<&AudioSink, With<TraficSound>>,
) {
    let Ok(sink) = q.get_single() else { return };
    let Ok(cam) = camera.get_single() else { return };
    // L'avion le plus audible.
    let (niveau, regime) = avions
        .iter()
        .map(|(a, t)| {
            let r = regime_trafic(a.phase);
            (r * attenuation_trafic(t.translation().distance(cam.translation())), r)
        })
        .fold((0.0f32, 0.0f32), |acc, x| if x.0 > acc.0 { x } else { acc });
    let vol = if in_flight.0 && opts.sound_on { 0.45 * niveau } else { 0.0 };
    let speed = 0.7 + 1.0 * regime;
    sink.set_speed(sink.speed() + (speed - sink.speed()) * 0.05);
    sink.set_volume((sink.volume() + (vol - sink.volume()) * 0.05).max(0.0));
}

/// Affaiblissement avec la distance (m) : plein jusqu'à 25 m, puis en 1/d,
/// jamais tout à fait muet (un avion qui décolle s'entend de loin).
pub(crate) fn attenuation(d: f32) -> f32 {
    (25.0 / d.max(1.0)).clamp(0.06, 1.0)
}

#[cfg(test)]
mod tests_son {
    use super::*;

    #[test]
    fn vent_monte_avec_la_vitesse() {
        assert_eq!(volume_vent(0.0), 0.0);
        assert!(volume_vent(60.0) < volume_vent(110.0));
        assert!(volume_vent(400.0) <= 0.6);
        // Les bruits restent dans [-1, 1].
        for sorte in [0u8, 1] {
            let mut d = BruitAudio { sorte }.decoder();
            assert!((0..20_000).all(|_| d.next().is_some_and(|x| (-1.0..=1.0).contains(&x))));
        }
    }

    #[test]
    fn trafic_s_entend_de_pres_seulement() {
        assert!(attenuation_trafic(30.0) > 0.9);
        assert_eq!(attenuation_trafic(5000.0), 0.0);
        use crate::circulation_aerienne::Phase;
        assert!(regime_trafic(Phase::Decollage) > regime_trafic(Phase::RoulageAller));
        assert_eq!(regime_trafic(Phase::Parking), 0.0);
    }

    #[test]
    fn moteur_s_eloigne() {
        assert_eq!(attenuation(10.0), 1.0);
        assert!(attenuation(200.0) < 0.2);
        assert!(attenuation(5000.0) > 0.0);
    }
}
