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

pub(crate) fn update_engine_audio(
    sim: Res<Sim>,
    input: Res<FlightInput>,
    in_flight: Res<pages::InFlight>,
    opts: Res<pages::GameOptions>,
    q: Query<&AudioSink, With<EngineSound>>,
) {
    // Le sink n'existe qu'une fois la lecture démarrée (une image après le spawn).
    let Ok(sink) = q.get_single() else {
        return;
    };

    let t = &sim.0.telemetry;
    let airflow = (t.airspeed / 90.0).clamp(0.0, 1.0);

    // Régime moteur AUDIBLE = régime disponible (0 en panne / panne sèche) × gaz.
    // Même au ralenti (gaz 0) un moteur qui tourne fait du bruit (0.25).
    let power = if t.out_of_fuel { 0.0 } else { sim.0.engine_power() };
    let engine_rpm = power * (0.25 + 0.75 * input.throttle);
    // Hélice en moulinet : léger souffle encore audible moteur coupé, en vol.
    let windmill = 0.10 * airflow * (1.0 - power);
    let level = (engine_rpm + windmill).clamp(0.0, 1.0);

    let target_speed = 0.6 + 1.2 * level; // hauteur : ~0.6 (coupé) → ~1.8 (plein gaz)
    // Silence hors du vol (pages, pause), son coupé en options, ou moteur
    // arrêté ; sinon volume proportionnel au régime.
    let target_vol = if !in_flight.0 || !opts.sound_on || level < 0.01 {
        0.0
    } else {
        0.08 + 0.55 * level
    };

    // Lissage exponentiel : évite les sauts brusques de hauteur/volume.
    let speed = sink.speed() + (target_speed - sink.speed()) * 0.08;
    let vol = sink.volume() + (target_vol - sink.volume()) * 0.08;
    sink.set_speed(speed.max(0.05));
    sink.set_volume(vol.max(0.0));
}
