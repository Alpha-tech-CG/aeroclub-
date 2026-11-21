//! Voix du contrôle aérien (Sol, Tour) : on entend le contrôleur.
//!
//! - Voix d'homme « Paul » (synthèse vocale de Windows, voix française
//!   installée avec le système) : distincte de la voix de l'instructeur ;
//! - prononciation radio : indicatif en alphabet OACI, chiffres un par un
//!   (« un un huit décimale sept », « piste zéro cinq », « QNH un zéro un trois ») ;
//! - effet radio appliqué ici : bande étroite (300–3 000 Hz), légère
//!   saturation, souffle, et grésillement de fin d'émission.
//!
//! Un processus PowerShell (lancé une fois) synthétise chaque phrase dans un
//! fichier WAV temporaire et renvoie son chemin ; le jeu le lit, le filtre et
//! le joue dans son propre moteur audio (volume du jeu, coupé avec le son).

use std::io::{BufRead, Write as _};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::audio::{AddAudioSource, Decodable, PlaybackMode, Source, Volume};
use bevy::prelude::*;

pub(crate) struct VoixRadioPlugin;

impl Plugin for VoixRadioPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<SonRadio>().add_audio_source::<SonRadio>().init_resource::<VoixRadio>().add_systems(Update, (envoyer, jouer).chain());
    }
}

/// Phrases à dire, remplies par `radio.rs`.
#[derive(Resource, Default)]
pub(crate) struct VoixRadio {
    pub(crate) a_dire: Vec<String>,
    synthe: Option<Synthe>,
    essaye: bool,
    /// Phrases prêtes à jouer, dans l'ordre : une seule voix à la fois sur la
    /// fréquence (sinon l'ATIS et la Tour se superposaient).
    file: std::collections::VecDeque<SonRadio>,
    en_cours: Option<Entity>,
}

struct Synthe {
    entree: Mutex<std::process::ChildStdin>,
    sorties: Mutex<Receiver<String>>,
}

#[cfg(windows)]
const SCRIPT: &str = r#"[Console]::InputEncoding=[Text.Encoding]::UTF8;
Add-Type -AssemblyName System.Runtime.WindowsRuntime;
$null=[Windows.Media.SpeechSynthesis.SpeechSynthesizer,Windows.Media,ContentType=WindowsRuntime];
$at=([System.WindowsRuntimeSystemExtensions].GetMethods()|?{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'})[0];
$s=New-Object Windows.Media.SpeechSynthesis.SpeechSynthesizer;
$all=[Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices;
$v=$all|?{$_.DisplayName -like '*Paul*'}|select -First 1;
if(-not $v){$v=$all|?{$_.Language -like 'fr*'}|select -First 1};
if($v){$s.Voice=$v};
try{$s.Options.SpeakingRate=1.12}catch{};
$n=0;
while(($l=[Console]::In.ReadLine()) -ne $null){
 try{
  $t=$at.MakeGenericMethod([Windows.Media.SpeechSynthesis.SpeechSynthesisStream]).Invoke($null,@($s.SynthesizeTextToStreamAsync($l)));
  $t.Wait(-1)|Out-Null; $st=$t.Result; $n++;
  $f=Join-Path $env:TEMP ('academie_radio_'+($n%8)+'.wav');
  $ns=[System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($st.GetInputStreamAt(0));
  $fs=[IO.File]::Create($f); $ns.CopyTo($fs); $fs.Close(); $ns.Close();
  [Console]::Out.WriteLine($f); [Console]::Out.Flush()
 } catch { [Console]::Out.WriteLine('ERR'); [Console]::Out.Flush() }
}"#;

#[cfg(windows)]
fn lancer() -> Option<Synthe> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut child = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .ok()?;
    let entree = child.stdin.take()?;
    let sortie = child.stdout.take()?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for ligne in std::io::BufReader::new(sortie).lines().map_while(Result::ok) {
            if tx.send(ligne).is_err() {
                break;
            }
        }
    });
    Some(Synthe { entree: Mutex::new(entree), sorties: Mutex::new(rx) })
}

#[cfg(not(windows))]
fn lancer() -> Option<Synthe> {
    None
}

fn envoyer(mut voix: ResMut<VoixRadio>, mut radio: ResMut<crate::radio::Radio>, mut dev: Local<bool>) {
    // Outil de dev : `ACADEMIE_RADIO_DIRE=texte` fait parler la Tour au démarrage.
    if !*dev {
        *dev = true;
        if let Ok(t) = std::env::var("ACADEMIE_RADIO_DIRE") {
            voix.a_dire.push(t);
        }
    }
    if !radio.a_dire.is_empty() {
        let phrases = std::mem::take(&mut radio.a_dire);
        voix.a_dire.extend(phrases);
    }
    if voix.a_dire.is_empty() {
        return;
    }
    let phrases = std::mem::take(&mut voix.a_dire);
    if std::env::var("ACADEMIE_VOIX").as_deref() == Ok("0") {
        return;
    }
    // Voix ElevenLabs si elle est configurée (effet radio appliqué à la lecture),
    // sinon la voix Windows « Paul » ci-dessous.
    let phrases: Vec<String> = phrases.into_iter().filter(|p| !crate::voix::dire(crate::voix::Canal::Radio, &phonetique(p))).collect();
    if phrases.is_empty() {
        return;
    }
    if !voix.essaye {
        voix.essaye = true;
        voix.synthe = lancer();
        if voix.synthe.is_none() {
            warn!("voix radio : synthèse vocale indisponible");
        }
    }
    let mut perdu = false;
    if let Some(s) = &voix.synthe {
        if let Ok(mut w) = s.entree.lock() {
            for p in phrases {
                let ligne = phonetique(&p);
                perdu |= writeln!(w, "{}", ligne.split_whitespace().collect::<Vec<_>>().join(" ")).and_then(|_| w.flush()).is_err();
            }
        }
    }
    if perdu {
        voix.synthe = None;
    }
}

fn jouer(
    mut commands: Commands,
    mut voix: ResMut<VoixRadio>,
    opts: Res<crate::pages::GameOptions>,
    mut sons: ResMut<Assets<SonRadio>>,
    existe: Query<(), With<AudioPlayer<SonRadio>>>,
) {
    // Phrase en cours terminée (entité détruite en fin de lecture) ?
    if voix.en_cours.is_some_and(|e| existe.get(e).is_err()) {
        voix.en_cours = None;
    }
    // Une seule voix sur la fréquence, et on laisse finir l'instructeur.
    if voix.en_cours.is_none() && !crate::voix::instructeur_parle() {
        if let Some(son) = voix.file.pop_front() {
            let duree = son.echantillons.len() as f32 / son.sr as f32;
            info!("voix radio : lecture de {duree:.1} s");
            crate::voix::radio_commence(duree);
            let volume = if opts.sound_on { 1.0 } else { 0.0 };
            let e = commands.spawn((AudioPlayer(sons.add(son)), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::new(volume), ..default() })).id();
            voix.en_cours = Some(e);
        }
    }
    let Some(s) = &voix.synthe else { return };
    let Ok(rx) = s.sorties.lock() else { return };
    let mut prets = Vec::new();
    while let Ok(chemin) = rx.try_recv() {
        if chemin.starts_with("ERR") {
            continue;
        }
        let Some((sr, ech)) = std::fs::read(&chemin).ok().and_then(|b| lire_wav(&b)) else {
            warn!("voix radio : fichier illisible {chemin}");
            continue;
        };
        let son = SonRadio { sr, echantillons: Arc::new(effet_radio(&ech, sr)) };
        debug!("voix radio : {:.1} s prêtes ({chemin})", son.echantillons.len() as f32 / sr as f32);
        prets.push(son);
    }
    drop(rx);
    voix.file.extend(prets);
}

// ---------------------------------------------------------------------------
// Prononciation radio.
// ---------------------------------------------------------------------------
const CHIFFRES: [&str; 10] = ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf"];

/// Épelle un nombre chiffre par chiffre ; le point se dit « décimale ».
fn epeler(n: &str) -> String {
    n.chars()
        .filter_map(|c| match c {
            '0'..='9' => Some(CHIFFRES[c as usize - '0' as usize].to_string()),
            '.' | ',' => Some("décimale".to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Texte écrit → texte à prononcer à la radio.
pub(crate) fn phonetique(texte: &str) -> String {
    let texte = texte.replace("TN-2742", "Tango November deux sept quatre deux");
    let mots: Vec<&str> = texte.split(' ').collect();
    let mut sortie = Vec::with_capacity(mots.len());
    for (i, mot) in mots.iter().enumerate() {
        // Ponctuation collée au mot (« 05, », « 1013. »).
        let fin = mot.trim_end_matches(|c: char| c == ',' || c == '.' || c == ':' || c == ';');
        let ponct = &mot[fin.len()..];
        let est_nombre = !fin.is_empty() && fin.chars().all(|c| c.is_ascii_digit() || c == '.') && fin.chars().any(|c| c.is_ascii_digit());
        let suivant = mots.get(i + 1).map(|m| m.trim_matches(|c: char| !c.is_alphabetic())).unwrap_or("");
        // Hauteurs et distances se disent normalement (« deux mille cinq cents pieds »).
        let quantite = matches!(suivant, "pieds" | "kilomètres" | "mètres" | "nœuds" | "personnes") && !fin.contains('.');
        if est_nombre && !quantite && (fin.len() >= 2 || fin.contains('.')) {
            sortie.push(format!("{}{ponct}", epeler(fin)));
        } else {
            sortie.push(mot.to_string());
        }
    }
    sortie.join(" ")
}

// ---------------------------------------------------------------------------
// Son : lecture du WAV, effet radio, source audio.
// ---------------------------------------------------------------------------
/// Lit un WAV PCM 16 bits (mono ou stéréo → mono) : (fréquence, échantillons).
pub(crate) fn lire_wav(b: &[u8]) -> Option<(u32, Vec<f32>)> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut canaux, mut sr, mut bits) = (1u16, 16_000u32, 16u16);
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let taille = u32::from_le_bytes(b[i + 4..i + 8].try_into().ok()?) as usize;
        let corps = &b[i + 8..(i + 8 + taille).min(b.len())];
        if id == b"fmt " && corps.len() >= 16 {
            canaux = u16::from_le_bytes([corps[2], corps[3]]).max(1);
            sr = u32::from_le_bytes(corps[4..8].try_into().ok()?);
            bits = u16::from_le_bytes([corps[14], corps[15]]);
        } else if id == b"data" {
            if bits != 16 {
                return None;
            }
            let ech: Vec<f32> = corps
                .chunks_exact(2 * canaux as usize)
                .map(|f| f.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32_768.0).sum::<f32>() / canaux as f32)
                .collect();
            return Some((sr, ech));
        }
        i += 8 + taille + (taille & 1);
    }
    None
}

/// Effet « radio de bord » : bande 300–3 000 Hz, saturation douce, souffle,
/// clic d'ouverture et grésillement de fin d'émission.
pub(crate) fn effet_radio(ech: &[f32], sr: u32) -> Vec<f32> {
    let dt = 1.0 / sr as f32;
    let a_hp = {
        let rc = 1.0 / (std::f32::consts::TAU * 320.0);
        rc / (rc + dt)
    };
    let a_lp = {
        let rc = 1.0 / (std::f32::consts::TAU * 2_900.0);
        dt / (rc + dt)
    };
    let mut rng = 0x1357_9BDFu32;
    let mut bruit = move || {
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    };
    let ouverture = (sr as f32 * 0.06) as usize;
    let fin = (sr as f32 * 0.18) as usize;
    let mut sortie = Vec::with_capacity(ouverture + ech.len() + fin);
    // Ouverture : petit clic puis souffle.
    for k in 0..ouverture {
        let clic = if k < 40 { 0.35 * (1.0 - k as f32 / 40.0) } else { 0.0 };
        sortie.push(clic + bruit() * 0.04);
    }
    let (mut hp_x, mut hp_y, mut lp1, mut lp2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let norme = 2.2f32.tanh();
    for &x in ech {
        // Passe-haut (1er ordre) puis deux passe-bas en cascade.
        hp_y = a_hp * (hp_y + x - hp_x);
        hp_x = x;
        lp1 += a_lp * (hp_y - lp1);
        lp2 += a_lp * (lp1 - lp2);
        let s = (lp2 * 2.6 * 2.2).tanh() / norme * 0.8;
        sortie.push(s + bruit() * 0.025);
    }
    // Fin d'émission : grésillement qui retombe.
    for k in 0..fin {
        let env = 1.0 - k as f32 / fin as f32;
        sortie.push(bruit() * 0.18 * env);
    }
    sortie
}

#[derive(Asset, TypePath)]
pub(crate) struct SonRadio {
    sr: u32,
    echantillons: Arc<Vec<f32>>,
}

impl SonRadio {
    pub(crate) fn nouveau(sr: u32, echantillons: Arc<Vec<f32>>) -> Self {
        Self { sr, echantillons }
    }
}

pub(crate) struct LectureRadio {
    sr: u32,
    ech: Arc<Vec<f32>>,
    i: usize,
}

impl Iterator for LectureRadio {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let v = self.ech.get(self.i).copied();
        self.i += 1;
        v
    }
}

impl Source for LectureRadio {
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.ech.len().saturating_sub(self.i))
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        self.sr
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.ech.len() as f32 / self.sr as f32))
    }
}

impl Decodable for SonRadio {
    type DecoderItem = f32;
    type Decoder = LectureRadio;
    fn decoder(&self) -> LectureRadio {
        LectureRadio { sr: self.sr, ech: self.echantillons.clone(), i: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prononciation_radio() {
        assert_eq!(phonetique("piste 05, autorisé"), "piste zéro cinq, autorisé");
        assert_eq!(phonetique("la Tour sur 118.7 prêt"), "la Tour sur un un huit décimale sept prêt");
        assert_eq!(phonetique("QNH 1013."), "QNH un zéro un trois.");
        assert!(phonetique("TN-2742, numéro 1").starts_with("Tango November deux sept quatre deux, numéro 1"));
        // Les hauteurs restent des nombres.
        assert_eq!(phonetique("2500 pieds"), "2500 pieds");
        assert_eq!(phonetique("vent 230 degrés 8 nœuds"), "vent deux trois zéro degrés 8 nœuds");
    }

    #[test]
    fn wav_lu_et_filtre() {
        // WAV minimal : 16 kHz mono, 4 échantillons.
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF\0\0\0\0WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&16_000u32.to_le_bytes());
        b.extend_from_slice(&32_000u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&8u32.to_le_bytes());
        for s in [0i16, 16_384, -16_384, 32_767] {
            b.extend_from_slice(&s.to_le_bytes());
        }
        let (sr, e) = lire_wav(&b).expect("wav");
        assert_eq!((sr, e.len()), (16_000, 4));
        assert!((e[1] - 0.5).abs() < 1e-3);
        let r = effet_radio(&e, sr);
        assert!(r.len() > e.len() && r.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    }
}
