//! Instructeur en vol (cahier des charges §6.2) : pendant un vol encadré, il
//! donne les consignes au bon moment (mise en route, roulage, décollage,
//! montée, palier, descente, finale, arrondi) et corrige les erreurs sur le
//! moment (vitesse, inclinaison, assiette, volets, taux de chute, décrochage).
//!
//! - Bulle à l'écran + voix de synthèse française (Windows : voix SAPI, par
//!   exemple « Hortense ») ; `ACADEMIE_VOIX=0` coupe la voix.
//! - Chaque correction est notée : elle retire des points au débriefing et y
//!   apparaît comme observation (§6.3).
//! - Actif pendant les missions (vols encadrés) ; `ACADEMIE_INSTRUCTEUR=1`
//!   l'active aussi en vol libre (outil de dev).

use std::collections::HashMap;
use std::io::Write as _;
use std::sync::Mutex;

use bevy::prelude::*;

use crate::career::ActiveMission;
use crate::flight::{FlightInput, Sim};
use crate::pages::{AppState, UiFonts};
use crate::prevol::Prevol;

pub(crate) struct InstructeurPlugin;

impl Plugin for InstructeurPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Instructeur>()
            .add_systems(OnEnter(AppState::Flight), spawn_bulle)
            .add_systems(Update, (suivre_vol, maj_bulle).chain().run_if(in_state(AppState::Flight)));
    }
}

// ---------------------------------------------------------------------------
// Lecture de l'état du vol.
// ---------------------------------------------------------------------------
/// Ce que l'instructeur observe (unités du pilote).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Etat {
    pub(crate) au_sol: bool,
    pub(crate) moteur: bool,
    pub(crate) kt: f32,
    /// Hauteur au-dessus du terrain (ft).
    pub(crate) hauteur_ft: f32,
    pub(crate) vario_fpm: f32,
    /// Volets : 0 rentrés … 1 pleins volets (30°).
    pub(crate) volets: f32,
    pub(crate) gaz: f32,
    pub(crate) parking: bool,
    pub(crate) decroche: bool,
    pub(crate) inclinaison: f32,
    pub(crate) assiette: f32,
}

impl Etat {
    fn lire(sim: &fdm::Simulation, input: &FlightInput) -> Self {
        let t = &sim.telemetry;
        Self {
            au_sol: t.on_ground,
            moteur: t.engine_running,
            kt: t.airspeed * 1.943_84,
            hauteur_ft: ((sim.state.altitude() - crate::world::field_elev()) * 3.280_84 - 4.9).max(0.0),
            vario_fpm: sim.state.vertical_speed() * 196.85,
            volets: input.flaps,
            gaz: input.throttle,
            parking: input.parking,
            decroche: t.stalled,
            inclinaison: sim.state.roll_deg(),
            assiette: sim.state.pitch_deg(),
        }
    }
}

// ---------------------------------------------------------------------------
// Consignes : une fois chacune, dans l'ordre du vol.
// ---------------------------------------------------------------------------
/// Consigne à donner maintenant (identifiant, texte), selon l'état et celles déjà données.
pub(crate) fn consigne(e: &Etat, dites: &[&'static str]) -> Option<(&'static str, &'static str)> {
    let dit = |id: &str| dites.contains(&id);
    let candidates: [(&'static str, bool, &'static str); 12] = [
        (
            "mise_en_route",
            e.au_sol && !e.moteur,
            "Mise en route : mixture plein riche, master batterie sur ON, feu anticollision, puis clé sur START, touche 2 maintenue.",
        ),
        (
            "moteur_ok",
            e.au_sol && e.moteur && e.kt < 3.0 && e.parking,
            "Le moteur tourne. Pression d'huile dans le vert ? Mets l'alternateur et l'avionique, puis desserre le frein de parking.",
        ),
        ("roulage", e.au_sol && e.moteur && !e.parking && e.kt > 3.0 && e.kt < 25.0 && e.gaz < 0.6, "Roule doucement, pas plus de quinze nœuds. Aligne-toi dans l'axe de la piste."),
        ("decollage", e.au_sol && e.moteur && e.gaz > 0.85, "Pleine puissance. Garde l'axe au palonnier et surveille le badin."),
        ("rotation", e.au_sol && e.kt >= 52.0, "Cinquante-cinq nœuds : rotation ! Tire doucement le manche."),
        ("montee", !e.au_sol && e.hauteur_ft > 30.0 && e.hauteur_ft < 400.0 && e.vario_fpm > 0.0, "Bonne montée. Tiens soixante-quatorze nœuds, ailes à plat."),
        ("volets_500", !e.au_sol && e.hauteur_ft > 500.0 && e.volets > 0.01, "Cinq cents pieds : rentre les volets."),
        (
            "palier",
            !e.au_sol && e.hauteur_ft > 900.0 && dit("montee"),
            "Mise en palier : rends la main, réduis vers deux mille trois cents tours, puis compense au trim.",
        ),
        (
            "descente",
            !e.au_sol && dit("palier") && e.vario_fpm < -300.0 && e.gaz < 0.45,
            "Descente : vise soixante-quinze nœuds et sors les volets par crans.",
        ),
        (
            "finale",
            !e.au_sol && dit("descente") && e.hauteur_ft < 400.0 && e.vario_fpm < 0.0,
            "Courte finale : soixante-cinq nœuds, pleins volets. Réduis tout au-dessus du seuil.",
        ),
        (
            "arrondi",
            !e.au_sol && (dit("palier") || dit("montee")) && e.hauteur_ft < 25.0 && e.vario_fpm < 0.0 && e.kt > 30.0,
            "Arrondi ! Tire progressivement et garde l'avion en l'air le plus longtemps possible.",
        ),
        ("pose", e.au_sol && dit("arrondi") && e.kt < 40.0, "Posé. Freine doucement et rentre les volets."),
    ];
    candidates.into_iter().find(|(id, ok, _)| *ok && !dit(id)).map(|(id, _, t)| (id, t))
}

// ---------------------------------------------------------------------------
// Corrections : erreurs de pilotage, répétées au besoin.
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Correction {
    Decrochage,
    VitesseFaible,
    Inclinaison,
    Assiette,
    Survitesse,
    Volets,
    TauxDeChute,
    /// Décollage sans l'autorisation de la Tour (relevé par `radio.rs`).
    RadioDecollage,
    /// Atterrissage sans l'autorisation de la Tour (relevé par `radio.rs`).
    RadioAtterrissage,
}

impl Correction {
    pub(crate) fn texte(self) -> &'static str {
        match self {
            Correction::Decrochage => "Décrochage ! Rends la main, pleine puissance, ailes à plat.",
            Correction::VitesseFaible => "Attention, vitesse trop faible : rends la main !",
            Correction::Inclinaison => "Trop incliné : reviens sous trente degrés.",
            Correction::Assiette => "Assiette trop forte : baisse le nez.",
            Correction::Survitesse => "Trop vite : réduis la puissance.",
            Correction::Volets => "Volets sortis trop vite : ralentis ou rentre-les.",
            Correction::TauxDeChute => "Taux de chute trop fort près du sol : remets un peu de puissance.",
            Correction::RadioDecollage => "Tu as décollé sans l'autorisation de la Tour ! Toujours attendre « autorisé décollage ».",
            Correction::RadioAtterrissage => "Tu t'es posé sans l'autorisation de la Tour : annonce-toi en finale et attends « autorisé atterrissage ».",
        }
    }

    /// Libellé de l'observation au débriefing.
    pub(crate) fn observation(self) -> &'static str {
        match self {
            Correction::Decrochage => "décrochage",
            Correction::VitesseFaible => "vitesse trop faible",
            Correction::Inclinaison => "inclinaison excessive",
            Correction::Assiette => "assiette trop forte",
            Correction::Survitesse => "survitesse",
            Correction::Volets => "volets au-delà de leur vitesse limite",
            Correction::TauxDeChute => "taux de chute trop fort près du sol",
            Correction::RadioDecollage => "décollage sans autorisation de la Tour",
            Correction::RadioAtterrissage => "atterrissage sans autorisation de la Tour",
        }
    }
}

/// Erreurs constatées, la plus grave d'abord. Limites du C172S : volets
/// 10° jusqu'à 110 kt, au-delà de 10° jusqu'à 85 kt ; arc jaune dès 129 kt.
pub(crate) fn corrections(e: &Etat) -> Vec<Correction> {
    let mut v = Vec::new();
    if e.au_sol || e.hauteur_ft < 30.0 {
        return v;
    }
    if e.decroche {
        v.push(Correction::Decrochage);
    }
    let v_mini = if e.volets > 0.5 { 50.0 } else { 57.0 };
    if !e.decroche && e.kt < v_mini && e.hauteur_ft > 50.0 {
        v.push(Correction::VitesseFaible);
    }
    if e.inclinaison.abs() > 35.0 {
        v.push(Correction::Inclinaison);
    }
    if e.assiette > 17.0 {
        v.push(Correction::Assiette);
    }
    if e.kt > 135.0 {
        v.push(Correction::Survitesse);
    }
    if (e.volets > 0.34 && e.kt > 85.0) || (e.volets > 0.01 && e.kt > 110.0) {
        v.push(Correction::Volets);
    }
    if e.hauteur_ft < 300.0 && e.vario_fpm < -900.0 {
        v.push(Correction::TauxDeChute);
    }
    v
}

// ---------------------------------------------------------------------------
// Bravos : ce qui est bien fait se dit aussi (pédagogie positive).
// ---------------------------------------------------------------------------
/// Bonne pratique tenue assez longtemps pour être saluée (une fois par vol).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Bravo {
    /// Montée à 70–80 kt, ailes à plat, 20 s.
    MonteeStable,
    /// Palier tenu à ±60 ft, 30 s.
    PalierTenu,
    /// Virage propre : 15–30° d'inclinaison sans perdre d'altitude, 10 s.
    ViragePropre,
    /// Finale stabilisée sous 800 ft : 60–75 kt, 300–900 ft/min, ailes à plat, 15 s.
    FinaleStabilisee,
}

impl Bravo {
    const TOUS: [Bravo; 4] = [Bravo::MonteeStable, Bravo::PalierTenu, Bravo::ViragePropre, Bravo::FinaleStabilisee];

    /// Durée (s) pendant laquelle la condition doit tenir.
    fn duree(self) -> f32 {
        match self {
            Bravo::MonteeStable => 20.0,
            Bravo::PalierTenu => 30.0,
            Bravo::ViragePropre => 10.0,
            Bravo::FinaleStabilisee => 15.0,
        }
    }

    /// Condition tenue à cet instant (`palier_ft` : altitude de référence du palier).
    fn tenu(self, e: &Etat, palier_ft: f32) -> bool {
        if e.au_sol {
            return false;
        }
        match self {
            Bravo::MonteeStable => e.hauteur_ft > 200.0 && e.vario_fpm > 200.0 && (70.0..=80.0).contains(&e.kt) && e.inclinaison.abs() < 6.0,
            Bravo::PalierTenu => e.hauteur_ft > 700.0 && (e.hauteur_ft - palier_ft).abs() < 60.0 && e.vario_fpm.abs() < 250.0,
            Bravo::ViragePropre => e.hauteur_ft > 500.0 && (15.0..=30.0).contains(&e.inclinaison.abs()) && e.vario_fpm.abs() < 250.0,
            Bravo::FinaleStabilisee => {
                e.hauteur_ft < 800.0 && e.hauteur_ft > 100.0 && (60.0..=75.0).contains(&e.kt) && (-900.0..=-300.0).contains(&e.vario_fpm) && e.inclinaison.abs() < 8.0
            }
        }
    }

    /// Ce que dit l'instructeur sur le moment.
    pub(crate) fn texte(self) -> &'static str {
        match self {
            Bravo::MonteeStable => "Belle montée, bien stable. Continue comme ça.",
            Bravo::PalierTenu => "Ton palier est impeccable, l'altitude ne bouge pas. Bravo.",
            Bravo::ViragePropre => "Joli virage : inclinaison constante, altitude tenue.",
            Bravo::FinaleStabilisee => "Finale stabilisée, c'est exactement ce qu'on cherche. Garde ce plan.",
        }
    }

    /// Point fort affiché au débriefing.
    pub(crate) fn point_fort(self) -> &'static str {
        match self {
            Bravo::MonteeStable => "montée stable à la bonne vitesse",
            Bravo::PalierTenu => "palier tenu à moins de 60 ft",
            Bravo::ViragePropre => "virage coordonné à altitude constante",
            Bravo::FinaleStabilisee => "finale stabilisée (vitesse et plan)",
        }
    }
}

/// Phrases pour rassurer quand les erreurs s'enchaînent : un élève stressé
/// pilote moins bien, on l'aide à souffler plutôt que d'en rajouter.
const APAISEMENTS: [&str; 3] = [
    "On respire. Tu n'es pas seul, je suis là. Une chose à la fois : d'abord la vitesse.",
    "Pas de panique, ça arrive à tout le monde. Relâche les épaules, ailes à plat, et on reprend.",
    "C'est en se trompant qu'on apprend. Lâche un peu le manche, l'avion vole tout seul.",
];

/// Le mot de l'instructeur au débriefing : d'abord ce qui va, puis UNE chose
/// à travailler (la plus fréquente), puis un encouragement adapté à la note.
/// `prenom` vide : on ne nomme pas l'élève.
pub(crate) fn mot_instructeur(prenom: &str, note: u32, sink_fpm: f32, points_forts: &[String], observations: &[(String, u32)]) -> String {
    let salut = if prenom.is_empty() { String::new() } else { format!("{prenom}, ") };
    let mut mot = match note {
        90.. => format!("{salut}c'était un très beau vol."),
        75..=89 => format!("{salut}bon vol, sérieux et propre."),
        60..=74 => format!("{salut}vol correct : les bases sont là."),
        40..=59 => format!("{salut}ce vol n'était pas facile, et tu l'as mené jusqu'au bout."),
        _ => format!("{salut}vol difficile aujourd'hui. Ce n'est pas grave : c'est pour ça qu'on s'entraîne."),
    };
    match points_forts.first() {
        Some(p) if points_forts.len() > 1 => mot += &format!(" J'ai beaucoup aimé : {p}, et pas seulement."),
        Some(p) => mot += &format!(" Ce que je retiens de bien : {p}. Garde cette sensation."),
        None => {}
    }
    if sink_fpm < 150.0 {
        mot += " Et ce poser, tout en douceur : bravo.";
    } else if sink_fpm > 500.0 {
        mot += " Le toucher était dur : la prochaine fois, réduis plus tôt et prends le temps de l'arrondi.";
    }
    match observations.first() {
        Some((o, n)) if *n > 1 => mot += &format!(" Une seule chose à travailler : {o}, revenu {n} fois. On s'y attaque au prochain vol."),
        Some((o, _)) => mot += &format!(" À surveiller : {o}."),
        None => mot += " Aucune correction de ma part : tu as été autonome.",
    }
    mot += match note {
        75.. => " Tu progresses vite, continue.",
        40..=74 => " Refais-le à tête reposée, tu vas voir la différence.",
        _ => " Prends une pause, relis la leçon, et on recommence ensemble.",
    };
    mot
}

/// Note par lettre (§6.3) à partir de la note sur 100.
pub(crate) fn lettre(note: u32) -> (&'static str, &'static str) {
    match note {
        90.. => ("A", "Excellent"),
        75..=89 => ("B", "Bon"),
        60..=74 => ("C", "Moyen"),
        40..=59 => ("D", "À améliorer"),
        _ => ("E", "Échec"),
    }
}

/// Points retirés pour les corrections de l'instructeur (4 par correction, 30 au plus).
pub(crate) fn penalite(observations: &HashMap<Correction, u32>) -> u32 {
    (observations.values().sum::<u32>() * 4).min(30)
}

// ---------------------------------------------------------------------------
// État de l'instructeur.
// ---------------------------------------------------------------------------
/// Délai minimal entre deux répétitions d'une même correction (s).
const RAPPEL_S: f32 = 15.0;
/// Délai minimal entre deux messages, pour laisser le temps de lire (s).
const ENTRE_MESSAGES_S: f32 = 4.0;
/// Durée d'affichage d'un message (s).
const AFFICHAGE_S: f32 = 8.0;

#[derive(Resource, Default)]
pub(crate) struct Instructeur {
    dites: Vec<&'static str>,
    derniere: HashMap<Correction, f32>,
    /// Corrections faites pendant le vol (lues par le débriefing).
    pub(crate) observations: HashMap<Correction, u32>,
    texte: String,
    alerte: bool,
    reste: f32,
    depuis_dernier: f32,
    horloge: f32,
    actif_avant: bool,
    voix: Option<Mutex<std::process::ChildStdin>>,
    voix_essayee: bool,
    /// Phrase à dire dès que la radio se tait (la plus récente remplace).
    a_dire_apres_radio: Option<String>,
    /// Bonnes pratiques saluées pendant le vol (lues par le débriefing).
    pub(crate) bravos: Vec<Bravo>,
    /// Depuis combien de temps (s) chaque bravo est tenu.
    tenue: HashMap<Bravo, f32>,
    /// Altitude de référence du palier en cours (ft).
    palier_ft: f32,
    /// Heures des dernières corrections (pour sentir le stress).
    corrections_recentes: Vec<f32>,
    dernier_apaisement: f32,
    n_apaisements: usize,
}

impl Instructeur {
    fn reset(&mut self) {
        let voix = self.voix.take();
        let essayee = self.voix_essayee;
        *self = Self { voix, voix_essayee: essayee, ..Self::default() };
    }

    /// Annonce d'un vol encadré (exercice suivant, panne simulée…).
    pub(crate) fn annoncer(&mut self, texte: &str) {
        self.dire(texte, false);
    }

    /// Message urgent (bulle rouge) : accident, danger immédiat.
    pub(crate) fn alerter(&mut self, texte: &str) {
        self.dire(texte, true);
    }

    /// Consigne d'un exercice préparé (situation chargée) : reste affichée
    /// assez longtemps pour être lue tranquillement, même pendant le chargement.
    pub(crate) fn consigne_exercice(&mut self, texte: &str) {
        self.dire(texte, false);
        self.reste = 25.0;
    }

    fn dire(&mut self, texte: &str, alerte: bool) {
        self.texte = texte.to_string();
        self.alerte = alerte;
        self.reste = AFFICHAGE_S;
        self.depuis_dernier = 0.0;
        self.parler(texte);
    }

    /// Voix de synthèse : un processus PowerShell (SAPI) lancé une fois, qui
    /// lit les phrases envoyées ligne à ligne (la nouvelle coupe l'ancienne).
    fn parler(&mut self, texte: &str) {
        if std::env::var("ACADEMIE_VOIX").as_deref() == Ok("0") {
            return;
        }
        // On ne parle pas par-dessus la radio : la phrase attend (la bulle,
        // elle, s'affiche tout de suite).
        if crate::voix::radio_parle() {
            self.a_dire_apres_radio = Some(texte.to_string());
            return;
        }
        self.a_dire_apres_radio = None;
        // Voix ElevenLabs si elle est configurée, sinon la voix Windows.
        if crate::voix::dire(crate::voix::Canal::Instructeur, texte) {
            return;
        }
        if !self.voix_essayee {
            self.voix_essayee = true;
            self.voix = lancer_voix().map(Mutex::new);
        }
        let mut perdu = false;
        if let Some(v) = &self.voix {
            if let Ok(mut w) = v.lock() {
                perdu = writeln!(w, "{texte}").and_then(|_| w.flush()).is_err();
            }
            // La radio attend la fin de la phrase (pas de voix superposées).
            if !perdu {
                crate::voix::instructeur_windows_dit(texte);
            }
        }
        if perdu {
            self.voix = None;
        }
    }
}

#[cfg(windows)]
pub(crate) fn lancer_voix() -> Option<std::process::ChildStdin> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const SCRIPT: &str = "[Console]::InputEncoding=[Text.Encoding]::UTF8;\
        Add-Type -AssemblyName System.Speech;\
        $s=New-Object System.Speech.Synthesis.SpeechSynthesizer;\
        $v=$s.GetInstalledVoices()|?{$_.Enabled -and $_.VoiceInfo.Culture.Name -like 'fr*'}|select -First 1;\
        if(-not $v){exit};\
        $s.SelectVoice($v.VoiceInfo.Name);$s.Rate=1;\
        while(($l=[Console]::In.ReadLine()) -ne $null){$s.SpeakAsyncCancelAll();[void]$s.SpeakAsync($l)}";
    let mut child = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .ok()?;
    child.stdin.take()
}

#[cfg(not(windows))]
pub(crate) fn lancer_voix() -> Option<std::process::ChildStdin> {
    None
}

fn suivre_vol(
    time: Res<Time>,
    sim: Res<Sim>,
    input: Res<FlightInput>,
    am: Res<ActiveMission>,
    prevol: Res<Prevol>,
    mut ins: ResMut<Instructeur>,
) {
    let actif = (am.active && !am.finished) || std::env::var("ACADEMIE_INSTRUCTEUR").is_ok();
    // Nouveau vol encadré : on repart de zéro.
    if actif && !ins.actif_avant {
        ins.reset();
    }
    ins.actif_avant = actif;
    // Phrase retenue pendant un message radio : dite dès que la radio se tait.
    if !crate::voix::radio_parle() {
        if let Some(t) = ins.a_dire_apres_radio.take() {
            ins.parler(&t);
        }
    }
    let dt = time.delta_secs();
    ins.reste = (ins.reste - dt).max(0.0);
    ins.depuis_dernier += dt;
    ins.horloge += dt;
    if !actif || prevol.actif {
        return;
    }
    let e = Etat::lire(&sim.0, &input);
    // Corrections d'abord (sécurité), puis consignes.
    let horloge = ins.horloge;
    for c in corrections(&e) {
        let recente = ins.derniere.get(&c).is_some_and(|&t| horloge - t < RAPPEL_S);
        if !recente {
            ins.derniere.insert(c, horloge);
            *ins.observations.entry(c).or_insert(0) += 1;
            ins.corrections_recentes.push(horloge);
            ins.dire(c.texte(), true);
            return;
        }
    }
    // Trois corrections en moins d'une minute : l'élève est dépassé. Avant
    // de le corriger encore, on le rassure (sans pénalité).
    ins.corrections_recentes.retain(|&t| horloge - t < 60.0);
    if ins.corrections_recentes.len() >= 3 && horloge - ins.dernier_apaisement > 90.0 && ins.depuis_dernier > 2.5 && corrections(&e).is_empty() {
        let phrase = APAISEMENTS[ins.n_apaisements % APAISEMENTS.len()];
        ins.n_apaisements += 1;
        ins.dernier_apaisement = horloge;
        ins.corrections_recentes.clear();
        ins.dire(phrase, false);
        return;
    }
    // Bravos : une bonne pratique tenue assez longtemps est saluée une fois.
    if (e.hauteur_ft - ins.palier_ft).abs() > 60.0 || e.vario_fpm.abs() > 250.0 {
        ins.palier_ft = e.hauteur_ft;
    }
    let palier = ins.palier_ft;
    let mut a_dire = None;
    for b in Bravo::TOUS {
        let deja = ins.bravos.contains(&b);
        let t = ins.tenue.entry(b).or_insert(0.0);
        *t = if b.tenu(&e, palier) { *t + dt } else { 0.0 };
        if *t >= b.duree() && !deja && a_dire.is_none() {
            a_dire = Some(b);
        }
    }
    if ins.depuis_dernier < ENTRE_MESSAGES_S {
        return;
    }
    if let Some(b) = a_dire {
        ins.bravos.push(b);
        ins.dire(b.texte(), false);
        return;
    }
    if let Some((id, texte)) = consigne(&e, &ins.dites) {
        ins.dites.push(id);
        ins.dire(texte, false);
    }
}

// ---------------------------------------------------------------------------
// Bulle à l'écran.
// ---------------------------------------------------------------------------
#[derive(Component)]
struct Bulle;

#[derive(Component)]
struct BulleTexte;

fn spawn_bulle(mut commands: Commands, fonts: Res<UiFonts>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(18.0),
                left: Val::Px(18.0),
                width: Val::Px(470.0),
                padding: UiRect::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                border: UiRect::left(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.85)),
            BorderColor(Color::srgb(0.95, 0.75, 0.2)),
            BorderRadius::all(Val::Px(8.0)),
            Visibility::Hidden,
            StateScoped(AppState::Flight),
            Bulle,
        ))
        .with_children(|b| {
            b.spawn((Text::new("INSTRUCTEUR"), TextFont { font: fonts.ui.clone(), font_size: 12.0, ..default() }, TextColor(Color::srgb(0.95, 0.75, 0.2))));
            b.spawn((Text::new(""), TextFont { font: fonts.ui.clone(), font_size: 17.0, ..default() }, TextColor(Color::srgb(0.95, 0.96, 0.98)), BulleTexte));
        });
}

fn maj_bulle(
    ins: Res<Instructeur>,
    mut bulle: Query<(&mut Visibility, &mut BorderColor), With<Bulle>>,
    mut texte: Query<&mut Text, With<BulleTexte>>,
) {
    let montrer = ins.reste > 0.0 && !ins.texte.is_empty();
    for (mut v, mut bord) in &mut bulle {
        v.set_if_neq(if montrer { Visibility::Inherited } else { Visibility::Hidden });
        let c = if ins.alerte { Color::srgb(1.0, 0.35, 0.25) } else { Color::srgb(0.95, 0.75, 0.2) };
        if bord.0 != c {
            bord.0 = c;
        }
    }
    for mut t in &mut texte {
        if t.0 != ins.texte {
            t.0 = ins.texte.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sol() -> Etat {
        Etat { au_sol: true, parking: true, ..Default::default() }
    }

    #[test]
    fn consignes_dans_l_ordre_du_vol() {
        let mut dites = Vec::new();
        let mut suivre = |e: Etat, attendu: &str| {
            let (id, _) = consigne(&e, &dites).unwrap_or(("aucune", ""));
            assert_eq!(id, attendu);
            dites.push(id);
        };
        suivre(sol(), "mise_en_route");
        suivre(Etat { moteur: true, ..sol() }, "moteur_ok");
        suivre(Etat { moteur: true, parking: false, kt: 10.0, gaz: 0.3, ..sol() }, "roulage");
        suivre(Etat { moteur: true, parking: false, kt: 20.0, gaz: 1.0, ..sol() }, "decollage");
        suivre(Etat { moteur: true, parking: false, kt: 55.0, gaz: 1.0, ..sol() }, "rotation");
        let vol = Etat { moteur: true, kt: 70.0, gaz: 1.0, ..Default::default() };
        suivre(Etat { hauteur_ft: 150.0, vario_fpm: 600.0, volets: 0.33, ..vol }, "montee");
        suivre(Etat { hauteur_ft: 600.0, vario_fpm: 600.0, volets: 0.33, ..vol }, "volets_500");
        suivre(Etat { hauteur_ft: 1000.0, ..vol }, "palier");
        suivre(Etat { hauteur_ft: 900.0, vario_fpm: -500.0, gaz: 0.3, ..vol }, "descente");
        suivre(Etat { hauteur_ft: 300.0, vario_fpm: -500.0, gaz: 0.2, ..vol }, "finale");
        suivre(Etat { hauteur_ft: 10.0, vario_fpm: -200.0, gaz: 0.0, kt: 60.0, ..vol }, "arrondi");
        suivre(Etat { kt: 30.0, ..sol() }, "pose");
        // Plus rien à dire ensuite.
        assert!(consigne(&Etat { kt: 10.0, ..sol() }, &dites).is_none());
    }

    #[test]
    fn corrections_des_erreurs_de_pilotage() {
        let base = Etat { moteur: true, kt: 90.0, hauteur_ft: 1500.0, gaz: 0.7, ..Default::default() };
        assert!(corrections(&base).is_empty());
        assert_eq!(corrections(&Etat { kt: 52.0, ..base }), vec![Correction::VitesseFaible]);
        assert_eq!(corrections(&Etat { decroche: true, kt: 45.0, ..base })[0], Correction::Decrochage);
        assert_eq!(corrections(&Etat { inclinaison: -45.0, ..base }), vec![Correction::Inclinaison]);
        assert_eq!(corrections(&Etat { assiette: 20.0, ..base }), vec![Correction::Assiette]);
        assert_eq!(corrections(&Etat { kt: 140.0, ..base }), vec![Correction::Survitesse]);
        // Volets 10° : permis jusqu'à 110 kt ; pleins volets : 85 kt.
        assert!(corrections(&Etat { volets: 0.33, kt: 100.0, ..base }).is_empty());
        assert_eq!(corrections(&Etat { volets: 1.0, kt: 95.0, ..base }), vec![Correction::Volets]);
        assert_eq!(corrections(&Etat { hauteur_ft: 200.0, vario_fpm: -1200.0, ..base }), vec![Correction::TauxDeChute]);
        // Au sol : jamais de correction de vol.
        assert!(corrections(&Etat { au_sol: true, kt: 20.0, ..base }).is_empty());
    }

    #[test]
    fn mot_de_l_instructeur_humain() {
        let forts = vec!["finale stabilisée (vitesse et plan)".to_string()];
        let obs = vec![("inclinaison excessive".to_string(), 3)];
        let m = mot_instructeur("Grâce", 82, 120.0, &forts, &obs);
        assert!(m.starts_with("Grâce, bon vol"), "{m}");
        assert!(m.contains("finale stabilisée") && m.contains("douceur") && m.contains("inclinaison excessive, revenu 3 fois"));
        // Vol raté : jamais humiliant, toujours une suite.
        let m = mot_instructeur("", 30, 700.0, &[], &[]);
        assert!(m.starts_with("vol difficile") && m.contains("on recommence ensemble"));
    }

    #[test]
    fn bravo_palier_et_finale() {
        let palier = Etat { hauteur_ft: 1000.0, kt: 95.0, vario_fpm: 50.0, ..Etat::default() };
        assert!(Bravo::PalierTenu.tenu(&palier, 1020.0));
        assert!(!Bravo::PalierTenu.tenu(&palier, 1200.0));
        let finale = Etat { hauteur_ft: 400.0, kt: 66.0, vario_fpm: -550.0, ..Etat::default() };
        assert!(Bravo::FinaleStabilisee.tenu(&finale, 0.0));
        assert!(!Bravo::FinaleStabilisee.tenu(&Etat { kt: 85.0, ..finale }, 0.0));
    }

    #[test]
    fn lettres_et_penalites() {
        assert_eq!(lettre(95).0, "A");
        assert_eq!(lettre(80).0, "B");
        assert_eq!(lettre(65).0, "C");
        assert_eq!(lettre(45).0, "D");
        assert_eq!(lettre(10).0, "E");
        let mut o = HashMap::new();
        o.insert(Correction::Inclinaison, 2);
        assert_eq!(penalite(&o), 8);
        o.insert(Correction::VitesseFaible, 20);
        assert_eq!(penalite(&o), 30);
    }
}
