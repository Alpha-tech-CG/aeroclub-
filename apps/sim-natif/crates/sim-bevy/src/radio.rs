//! Radio et contrôle aérien de Maya-Maya (Brazzaville) : le Sol (121.9) gère
//! le roulage, la Tour (118.7) la piste et le circuit.
//!
//! Le pilote parle avec l'alternat (**Tab**) : le jeu propose le message qui
//! correspond à la phase du vol (demande de roulage, prêt au départ, vent
//! arrière, finale, sortie et retour de zone, remise de gaz, MAYDAY…) ; le
//! contrôleur répond à voix haute après un court délai et donne la clairance.
//! **F2** passe d'une fréquence à l'autre (Sol → Tour → ATIS) : un appel sur la
//! mauvaise fréquence reste sans réponse, comme en vrai. L'ATIS (`atis.rs`)
//! donne la météo du terrain ; on annonce sa lettre au premier contact.
//!
//! Décoller ou atterrir sans autorisation est relevé par l'instructeur (et
//! compte au débriefing). Les objectifs `ObjKind::Radio` des vols encadrés
//! lisent les clairances obtenues (`Radio::obtenues`).
//!
//! Phraséologie : faits standard OACI (formulation originale, rien n'est
//! recopié d'un manuel).


use bevy::prelude::*;

use crate::aerodrome::{approach05, ned_to_rwy, rwy_len};
use crate::flight::Sim;
use crate::pages::{AppState, UiFonts};

/// Fréquences de Maya-Maya (MHz).
pub(crate) const SOL: f32 = 121.9;
pub(crate) const TOUR: f32 = 118.7;
/// Indicatif de l'avion école et type.
pub(crate) const INDICATIF: &str = "TN-2742";
const TYPE_AVION: &str = "Diam's PI 01";

/// Clairances et comptes rendus obtenus pendant le vol (masque de bits).
pub(crate) mod clairance {
    pub(crate) const ROULAGE: u16 = 1;
    pub(crate) const DECOLLAGE: u16 = 2;
    pub(crate) const VENT_ARRIERE: u16 = 4;
    pub(crate) const ATTERRISSAGE: u16 = 8;
    pub(crate) const SORTIE_ZONE: u16 = 16;
    pub(crate) const RETOUR: u16 = 32;
    pub(crate) const MAYDAY: u16 = 64;
    pub(crate) const REMISE_GAZ: u16 = 128;
    /// « Maintenez point d'arrêt » : l'autorisation viendra quand la piste sera libre.
    pub(crate) const ATTENTE_DEPART: u16 = 256;
    /// « Continuez l'approche » : piste encore occupée, autorisation à suivre.
    pub(crate) const CONTINUER: u16 = 512;
}
use clairance as c;

/// Distance (m) au-delà de laquelle on est « sorti de la zone ».
const SORTIE_M: f32 = 8_000.0;
/// Délai avant la réponse du contrôleur (s).
const DELAI_REPONSE: f32 = 1.8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Station {
    Sol,
    Tour,
}

impl Station {
    pub(crate) fn freq(self) -> f32 {
        match self {
            Station::Sol => SOL,
            Station::Tour => TOUR,
        }
    }
    fn nom(self) -> &'static str {
        match self {
            Station::Sol => crate::region::r().nom_sol(),
            Station::Tour => crate::region::r().nom_tour(),
        }
    }
}

/// Ce que le pilote peut annoncer maintenant, et ce que le contrôle répondra.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Appel {
    pub(crate) station: Station,
    pub(crate) pilote: String,
    pub(crate) reponse: String,
    /// Clairance accordée par la réponse.
    pub(crate) accorde: u16,
    /// Clairances annulées par la réponse (nouveau circuit…).
    pub(crate) annule: u16,
    /// Fréquence que le contrôle demande de prendre ensuite.
    pub(crate) contacter: Option<Station>,
}

#[derive(Resource)]
pub(crate) struct Radio {
    /// Fréquence active (MHz) ; 0 = à choisir au premier passage.
    pub(crate) freq: f32,
    /// Clairances obtenues (bits de `clairance`).
    pub(crate) obtenues: u16,
    /// L'avion a déjà volé (pour les messages après l'atterrissage).
    a_vole: bool,
    /// Après l'atterrissage : dégagement annoncé, puis roulage parking accordé.
    degagement: bool,
    parking: bool,
    /// Fautes déjà relevées (une fois par vol).
    faute_decollage: bool,
    faute_atterrissage: bool,
    au_sol_avant: bool,
    /// Distance au terrain à l'image précédente (rapprochement).
    dist_avant: f32,
    /// Réponse en attente : (délai restant, appel).
    attente: Option<(f32, Appel)>,
    /// Derniers échanges (qui parle, texte).
    pub(crate) journal: Vec<(bool, String)>,
    /// Phrases du contrôleur à faire entendre (vidées par `voix_radio.rs`).
    pub(crate) a_dire: Vec<String>,
    /// Échanges des autres avions avec la Tour, à diffuser (pilote, Tour).
    trafic_file: Vec<(Option<String>, String)>,
    /// Temps depuis la dernière émission sur la fréquence (s).
    silence: f32,
    /// ATIS : numéro de la lettre en vigueur, clé de l'observation qui l'a
    /// produite, texte, et lettre que le pilote a écoutée.
    pub(crate) atis_n: u32,
    atis_cle: String,
    pub(crate) atis_texte: String,
    pub(crate) atis_ecoutee: Option<u32>,
    /// Le premier contact (où l'on annonce l'information reçue) est fait.
    premier_contact: bool,
    /// Temps avant la prochaine diffusion de l'ATIS (s).
    atis_reprise: f32,
}

impl Default for Radio {
    fn default() -> Self {
        Self {
            freq: 0.0,
            obtenues: 0,
            a_vole: false,
            degagement: false,
            parking: false,
            faute_decollage: false,
            faute_atterrissage: false,
            au_sol_avant: true,
            dist_avant: 0.0,
            attente: None,
            journal: Vec::new(),
            a_dire: Vec::new(),
            trafic_file: Vec::new(),
            silence: 0.0,
            atis_n: 0,
            atis_cle: String::new(),
            atis_texte: String::new(),
            atis_ecoutee: None,
            premier_contact: false,
            atis_reprise: 0.0,
        }
    }
}

impl Radio {
    /// Nouveau vol : tout est remis à zéro (la voix reste prête).
    pub(crate) fn nouveau_vol(&mut self) {
        // L'ATIS ne dépend pas du vol : on garde sa lettre et son texte.
        let (n, cle, texte) = (self.atis_n, std::mem::take(&mut self.atis_cle), std::mem::take(&mut self.atis_texte));
        *self = Self::default();
        (self.atis_n, self.atis_cle, self.atis_texte) = (n, cle, texte);
    }

    /// Premier contact : le pilote annonce l'information reçue ; s'il ne l'a
    /// pas écoutée, le contrôleur la lui donne (lettre et QNH).
    fn premier_contact(&mut self, mut a: Appel, qnh: f32) -> Appel {
        if self.premier_contact || a.accorde & c::MAYDAY != 0 || self.atis_texte.is_empty() {
            return a;
        }
        self.premier_contact = true;
        let l = crate::atis::lettre(self.atis_n);
        if self.atis_ecoutee == Some(self.atis_n) {
            a.pilote = format!("{}, avec l'information {l}", a.pilote);
        } else {
            a.reponse = format!("{} Information {l} en vigueur, QNH {qnh:.0}.", a.reponse);
        }
        a
    }

    pub(crate) fn a(&self, bit: u16) -> bool {
        self.obtenues & bit != 0
    }

    fn noter(&mut self, pilote: bool, texte: String) {
        self.journal.push((pilote, texte));
        if self.journal.len() > 4 {
            self.journal.remove(0);
        }
    }

    /// Échange d'un autre avion avec la Tour (`circulation_aerienne.rs`) :
    /// entendu seulement sur la fréquence Tour, sans couvrir l'élève.
    pub(crate) fn trafic(&mut self, pilote: Option<String>, tour: String) {
        if self.trafic_file.len() < 4 {
            self.trafic_file.push((pilote, tour));
        }
    }

    /// Le contrôleur parle : la phrase part vers la voix radio (`voix_radio.rs`).
    fn parler(&mut self, texte: &str) {
        // Sur la fréquence ATIS, on n'entend que l'ATIS (la Tour est sur 118.7).
        if (self.freq - crate::atis::ATIS).abs() < 0.01 && !texte.starts_with(crate::region::r().atis_entete().as_str()) {
            return;
        }
        self.a_dire.push(texte.to_string());
    }
}

/// Systèmes de la radio (la piste en service est choisie avant).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct RadioMaj;

pub(crate) struct RadioPlugin;

impl Plugin for RadioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Radio>()
            .add_systems(OnEnter(AppState::Flight), spawn_panneau)
            .add_systems(Update, (maj_atis, maj_radio, maj_panneau).chain().in_set(RadioMaj).run_if(in_state(AppState::Flight)));
    }
}

// ---------------------------------------------------------------------------
// Situation de l'avion → message à annoncer.
// ---------------------------------------------------------------------------
/// Ce que la radio observe de l'avion.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Situation {
    pub(crate) au_sol: bool,
    pub(crate) kt: f32,
    pub(crate) nord: f32,
    pub(crate) est: f32,
    pub(crate) alt_m: f32,
    pub(crate) alt_ft: f32,
    pub(crate) hauteur_ft: f32,
    pub(crate) vario: f32,
    pub(crate) cap: f32,
    pub(crate) moteur: bool,
    /// Vent : provenance (°) et force (kt).
    pub(crate) vent: (f32, f32),
    pub(crate) qnh: f32,
    /// Piste en service.
    pub(crate) piste: crate::aerodrome::Piste,
}

impl Situation {
    fn rwy(&self) -> (f32, f32) {
        ned_to_rwy(self.nord, self.est)
    }
    pub(crate) fn sur_piste(&self) -> bool {
        let (along, lat) = self.rwy();
        lat.abs() < 25.0 && along.abs() < rwy_len() / 2.0 + 30.0
    }
    /// Près de la piste, au sol, prêt à s'aligner (point d'arrêt ou piste).
    pub(crate) fn au_point_arret(&self) -> bool {
        let (along, lat) = self.rwy();
        self.au_sol && lat.abs() < 130.0 && along.abs() < rwy_len() / 2.0 + 60.0
    }
    fn dist(&self) -> f32 {
        let (along, lat) = self.rwy();
        let dx = (along.abs() - rwy_len() / 2.0).max(0.0);
        (dx * dx + lat * lat).sqrt()
    }
    /// Branche vent arrière de la 05 (main gauche) : parallèle à la piste, à
    /// 0,8–3,5 km sur sa gauche, cap opposé (230° ± 40°).
    fn vent_arriere(&self) -> bool {
        let (along, lat) = self.rwy();
        let (along, lat) = self.piste.local(along, lat);
        !self.au_sol
            && (-3_500.0..=-800.0).contains(&lat)
            && along.abs() < rwy_len() / 2.0 + 2_500.0
            && crate::aerodrome::heading_delta(self.cap, self.piste.cap() + 180.0).abs() < 40.0
    }
    /// En finale 05 : dans l'axe, à moins de 6 km, sous 1 600 ft sol.
    fn en_finale(&self) -> bool {
        let (n, e) = self.piste.vers_05(self.nord, self.est);
        let a = approach05(n, e, self.alt_m);
        !self.au_sol && (200.0..6_000.0).contains(&a.to_td) && a.lat.abs() < 300.0 && self.hauteur_ft < 1_600.0
    }
    /// Secteur (« nord », « sud-est »…) vu depuis le terrain.
    fn secteur(&self) -> &'static str {
        let (n, e) = (self.nord - crate::aerodrome::rwy_center_n(), self.est - crate::aerodrome::rwy_center_e());
        const S: [&str; 8] = ["nord", "nord-est", "est", "sud-est", "sud", "sud-ouest", "ouest", "nord-ouest"];
        let b = e.atan2(n).to_degrees().rem_euclid(360.0);
        S[(((b + 22.5) / 45.0) as usize) % 8]
    }
    fn vent_txt(&self) -> String {
        if self.vent.1 < 2.0 {
            "vent calme".into()
        } else {
            format!("vent {:03.0} degrés {:.0} nœuds", self.vent.0.rem_euclid(360.0), self.vent.1)
        }
    }
}

fn appel(station: Station, pilote: String, reponse: String, accorde: u16) -> Appel {
    Appel { station, pilote, reponse, accorde, annule: 0, contacter: None }
}

impl Radio {
    /// Le message que le pilote peut annoncer maintenant (s'il y en a un).
    pub(crate) fn appel_possible(&self, s: &Situation, t: &crate::circulation_aerienne::EtatTrafic) -> Option<Appel> {
        let tour_ = crate::region::r().nom_tour();
        let sol_ = crate::region::r().nom_sol();
        let id = INDICATIF;
        let qnh = format!("QNH {:.0}", s.qnh);
        let p = s.piste.numero();
        // Moteur arrêté en vol : détresse.
        if !s.au_sol && !s.moteur && !self.a(c::MAYDAY) {
            return Some(Appel {
                annule: 0,
                contacter: None,
                ..appel(
                    Station::Tour,
                    format!(
                        "MAYDAY MAYDAY MAYDAY, {tour_}, {id}, panne moteur, {:.0} pieds, à {:.0} kilomètres au {} du terrain, je tente un atterrissage",
                        s.alt_ft,
                        s.dist() / 1000.0,
                        s.secteur()
                    ),
                    format!("{id}, {tour_}, MAYDAY reçu. Piste {p} à votre disposition, {}, {qnh}. Tous les trafics dégagent.", s.vent_txt()),
                    c::MAYDAY | c::ATTERRISSAGE,
                )
            });
        }
        if s.au_sol {
            if self.a_vole {
                // Après l'atterrissage : la Tour fait dégager (message spontané),
                // puis le Sol donne le roulage vers le parking.
                if self.degagement && !self.parking {
                    return Some(appel(
                        Station::Sol,
                        format!("{sol_}, {id}, piste dégagée, demande roulage vers le parking de l'aéroclub"),
                        format!("{id}, roulez parking aéroclub via la bretelle, au revoir."),
                        0,
                    ));
                }
                return None;
            }
            if s.au_point_arret() && !self.a(c::DECOLLAGE) && !self.a(c::ATTENTE_DEPART) {
                let ou = if s.sur_piste() { format!("aligné piste {p}") } else { format!("point d'arrêt piste {p}") };
                // Piste occupée ou avion en courte finale : on attend au point d'arrêt.
                if let Some(raison) = raison_attente(t) {
                    return Some(appel(
                        Station::Tour,
                        format!("{tour_}, {id}, {ou}, prêt au départ, vol local"),
                        format!("{id}, maintenez point d'arrêt piste {p}, {raison}."),
                        c::ATTENTE_DEPART,
                    ));
                }
                return Some(appel(
                    Station::Tour,
                    format!("{tour_}, {id}, {ou}, prêt au départ, vol local"),
                    format!("{id}, {}, piste {p}, autorisé décollage. Rappelez vent arrière ou en sortie de zone.", s.vent_txt()),
                    c::DECOLLAGE,
                ));
            }
            if !s.au_point_arret() && !self.a(c::ROULAGE) {
                return Some(Appel {
                    contacter: Some(Station::Tour),
                    ..appel(
                        Station::Sol,
                        format!("{sol_}, {id}, {TYPE_AVION}, parking de l'aéroclub, deux personnes à bord, vol local, demande roulage"),
                        match t.au_point_arret {
                            Some(qui) => format!("{id}, {sol_}, roulez point d'arrêt piste {p}, numéro 2 au départ derrière {qui}, {qnh}. Rappelez la Tour sur 118.7 prêt au départ."),
                            None => format!("{id}, {sol_}, roulez point d'arrêt piste {p}, {qnh}. Rappelez la Tour sur 118.7 prêt au départ."),
                        },
                        c::ROULAGE,
                    )
                });
            }
            return None;
        }
        // En vol.
        let alt = (s.alt_ft / 100.0).round() * 100.0;
        if self.a(c::ATTERRISSAGE) && !self.a(c::MAYDAY) && s.hauteur_ft > 700.0 && s.vario > 200.0 {
            return Some(Appel {
                annule: c::ATTERRISSAGE | c::VENT_ARRIERE,
                ..appel(
                    Station::Tour,
                    format!("{id}, remise de gaz"),
                    format!("{id}, reçu, montez dans l'axe et rappelez vent arrière."),
                    c::REMISE_GAZ,
                )
            });
        }
        if s.dist() > SORTIE_M && !self.a(c::SORTIE_ZONE) {
            return Some(Appel {
                annule: c::VENT_ARRIERE | c::ATTERRISSAGE | c::RETOUR,
                ..appel(
                    Station::Tour,
                    format!("{tour_}, {id}, quitte la zone par le {}, {alt:.0} pieds", s.secteur()),
                    format!("{id}, reçu, rappelez avant d'entrer dans la zone, {qnh}."),
                    c::SORTIE_ZONE,
                )
            });
        }
        if self.a(c::SORTIE_ZONE) && !self.a(c::RETOUR) && s.dist() < SORTIE_M + 4_000.0 && s.dist() < self.dist_avant {
            return Some(appel(
                Station::Tour,
                format!(
                    "{tour_}, {id}, {TYPE_AVION}, à {:.0} kilomètres au {} du terrain, {alt:.0} pieds, pour un atterrissage",
                    s.dist() / 1000.0,
                    s.secteur()
                ),
                format!("{id}, {tour_}, intégrez vent arrière main gauche piste {p}, {qnh}, rappelez vent arrière."),
                c::RETOUR,
            ));
        }
        if s.vent_arriere() && !self.a(c::VENT_ARRIERE) && !self.a(c::ATTERRISSAGE) {
            return Some(appel(
                Station::Tour,
                format!("{id}, vent arrière piste {p}, pour un atterrissage complet"),
                if t.devant == 0 {
                    format!("{id}, numéro 1, rappelez en finale.")
                } else {
                    format!("{id}, numéro {}, un Diam's devant vous en étape de base, rappelez en finale.", t.devant + 1)
                },
                c::VENT_ARRIERE,
            ));
        }
        if s.en_finale() && !self.a(c::ATTERRISSAGE) && !self.a(c::CONTINUER) {
            if let Some(qui) = t.piste_occupee {
                return Some(appel(
                    Station::Tour,
                    format!("{id}, en finale piste {p}"),
                    format!("{id}, continuez l'approche, {qui} sur la piste, je vous rappelle."),
                    c::CONTINUER,
                ));
            }
            return Some(appel(
                Station::Tour,
                format!("{id}, en finale piste {p}"),
                format!("{id}, {}, piste {p}, autorisé atterrissage.", s.vent_txt()),
                c::ATTERRISSAGE,
            ));
        }
        None
    }
}

/// Pourquoi l'élève doit attendre au point d'arrêt (sinon `None`).
fn raison_attente(t: &crate::circulation_aerienne::EtatTrafic) -> Option<String> {
    if let Some(qui) = t.piste_occupee {
        return Some(format!("{qui} sur la piste"));
    }
    match t.en_finale {
        Some((qui, d)) if d < 4_000.0 => Some(format!("trafic {qui} en courte finale")),
        _ => None,
    }
}

/// Lit l'état de l'avion pour la radio.
pub(crate) fn situation(sim: &fdm::Simulation, piste: crate::aerodrome::Piste) -> Situation {
    let s = &sim.state;
    let alt_m = s.altitude();
    let w = sim.wind;
    let vent_kt = Vec2::new(w.x, w.y).length() * 1.943_84;
    // Le vent « souffle vers » w : il vient de la direction opposée.
    let vent_de = (-w.y).atan2(-w.x).to_degrees().rem_euclid(360.0);
    Situation {
        au_sol: sim.telemetry.on_ground,
        kt: sim.telemetry.airspeed * 1.943_84,
        nord: s.position.x,
        est: s.position.y,
        alt_m,
        alt_ft: sim.indicated_altitude() * 3.280_84,
        hauteur_ft: (alt_m - crate::world::field_elev()) * 3.280_84,
        vario: s.vertical_speed() * 196.85,
        cap: s.heading_deg(),
        moteur: sim.engine_running,
        vent: (vent_de, vent_kt),
        qnh: sim.qnh_actual,
        piste,
    }
}

// ---------------------------------------------------------------------------
// Système : alternat, réponses, fautes.
// ---------------------------------------------------------------------------
fn maj_radio(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    sim: Res<Sim>,
    mut radio: ResMut<Radio>,
    mut ins: ResMut<crate::instructeur::Instructeur>,
    career: Res<crate::career::Career>,
    am: Res<crate::career::ActiveMission>,
    trafic: Res<crate::circulation_aerienne::EtatTrafic>,
    piste: Res<crate::aerodrome::Piste>,
) {
    let tour_ = crate::region::r().nom_tour();
    let s = situation(&sim.0, *piste);
    radio.silence += time.delta_secs();
    // L'oubli d'une autorisation n'est relevé qu'une fois la radio apprise :
    // cours « Radiotéléphonie » validé, ou vol encadré qui travaille la radio.
    let radio_exigee = career.quiz_passed("comm-radio")
        || am.idx.is_some_and(|i| {
            crate::career::missions()
                .get(i)
                .is_some_and(|m| m.objectives.iter().any(|o| matches!(o.kind, crate::career::ObjKind::Radio(_))))
        });
    // Fréquence de départ : Sol au parking, Tour au point d'arrêt ou en vol
    // (on attend que l'avion soit posé ou lancé : rien n'est sûr à la 1re image).
    if radio.freq == 0.0 && (s.au_sol || s.kt > 30.0) {
        radio.freq = if s.au_point_arret() || !s.au_sol { TOUR } else { SOL };
        // Outil de capture : `ACADEMIE_RADIO=atis` démarre sur l'ATIS.
        if std::env::var("ACADEMIE_RADIO").as_deref() == Ok("atis") {
            radio.freq = crate::atis::ATIS;
        }
    }
    // F2 : Sol → Tour → ATIS → Sol.
    if keys.just_pressed(KeyCode::F2) {
        radio.freq = if radio.freq == SOL {
            TOUR
        } else if radio.freq == TOUR {
            crate::atis::ATIS
        } else {
            SOL
        };
        radio.atis_reprise = 0.5;
    }
    // ATIS : diffusé en boucle tant que la fréquence est affichée.
    if (radio.freq - crate::atis::ATIS).abs() < 0.01 && !radio.atis_texte.is_empty() {
        radio.atis_reprise -= time.delta_secs();
        if radio.atis_reprise <= 0.0 {
            radio.atis_reprise = 45.0;
            let t = radio.atis_texte.clone();
            radio.journal.clear();
            radio.noter(false, format!("ATIS : {t}"));
            radio.parler(&t);
            radio.atis_ecoutee = Some(radio.atis_n);
        }
    }

    // Réponse du contrôleur après un court délai.
    if let Some((reste, a)) = radio.attente.take() {
        let reste = reste - time.delta_secs();
        if reste > 0.0 {
            radio.attente = Some((reste, a));
        } else {
            radio.obtenues = (radio.obtenues & !a.annule) | a.accorde;
            if a.station == Station::Sol && radio.degagement {
                radio.parking = true;
            }
            radio.noter(false, format!("{} : {}", a.station.nom(), a.reponse));
            radio.parler(&a.reponse);
            radio.silence = 0.0;
        }
    }

    // Alternat : le pilote annonce le message proposé.
    if keys.just_pressed(KeyCode::Tab) && radio.attente.is_none() {
        if let Some(a) = radio.appel_possible(&s, &trafic) {
            let a = radio.premier_contact(a, s.qnh);
            radio.noter(true, a.pilote.clone());
            // Sur la mauvaise fréquence (sauf MAYDAY, entendu partout) : pas de réponse.
            if (radio.freq - a.station.freq()).abs() < 0.01 || a.accorde & c::MAYDAY != 0 {
                radio.attente = Some((DELAI_REPONSE, a));
            }
        }
    }

    // Spontané : la piste se libère → la Tour autorise le départ ou l'atterrissage.
    if radio.attente.is_none() && radio.silence > 2.5 {
        let vent = s.vent_txt();
        if radio.a(c::ATTENTE_DEPART) && !radio.a(c::DECOLLAGE) && s.au_sol && raison_attente(&trafic).is_none() {
            let m = format!("{INDICATIF}, alignez-vous piste {}, {vent}, autorisé décollage.", s.piste.numero());
            radio.obtenues |= c::DECOLLAGE;
            radio.noter(false, format!("{tour_} : {m}"));
            radio.parler(&m);
            radio.silence = 0.0;
        } else if radio.a(c::CONTINUER) && !radio.a(c::ATTERRISSAGE) && !s.au_sol {
            let (n5, e5) = s.piste.vers_05(s.nord, s.est);
            let app = crate::aerodrome::approach05(n5, e5, s.alt_m);
            if trafic.piste_occupee.is_none() {
                let m = format!("{INDICATIF}, piste {}, {vent}, autorisé atterrissage.", s.piste.numero());
                radio.obtenues |= c::ATTERRISSAGE;
                radio.noter(false, format!("{tour_} : {m}"));
                radio.parler(&m);
                radio.silence = 0.0;
            } else if app.to_td < 1_200.0 && s.hauteur_ft < 400.0 {
                let m = format!("{INDICATIF}, remettez les gaz, piste occupée. Rappelez vent arrière.");
                radio.obtenues &= !(c::CONTINUER | c::VENT_ARRIERE);
                radio.noter(false, format!("{tour_} : {m}"));
                radio.parler(&m);
                radio.silence = 0.0;
            }
        }
    }

    // Échanges des autres avions, entendus sur la fréquence Tour, quand elle est libre.
    if radio.attente.is_none() && radio.silence > 4.0 && !radio.trafic_file.is_empty() {
        let (pilote, tour) = radio.trafic_file.remove(0);
        if (radio.freq - TOUR).abs() < 0.01 {
            if let Some(pl) = pilote {
                let qui = pl.split(',').next().unwrap_or("").to_string();
                radio.noter(false, format!("{qui} : « {pl} »"));
            }
            radio.noter(false, format!("{tour_} : {tour}"));
            radio.parler(&tour);
            radio.silence = 0.0;
        }
    }

    // Spontané : après l'atterrissage, la Tour fait dégager la piste.
    if s.au_sol && radio.a_vole && !radio.degagement && s.kt < 40.0 {
        radio.degagement = true;
        let m = format!("{INDICATIF}, dégagez à droite par la prochaine bretelle, contactez le Sol sur 121.9.");
        radio.noter(false, format!("{tour_} : {m}"));
        radio.parler(&m);
    }

    // Fautes : décoller ou se poser sans autorisation.
    use crate::instructeur::Correction;
    // Un vrai décollage (pas un rebond au démarrage, l'avion posé sur la piste).
    if radio.au_sol_avant && !s.au_sol && s.kt > 35.0 {
        radio.a_vole = true;
        if radio_exigee && !radio.a(c::DECOLLAGE) && !radio.faute_decollage {
            radio.faute_decollage = true;
            *ins.observations.entry(Correction::RadioDecollage).or_insert(0) += 1;
            ins.annoncer(Correction::RadioDecollage.texte());
        }
    }
    if radio_exigee && !radio.au_sol_avant && s.au_sol && radio.a_vole && !radio.a(c::ATTERRISSAGE) && !radio.faute_atterrissage {
        radio.faute_atterrissage = true;
        *ins.observations.entry(Correction::RadioAtterrissage).or_insert(0) += 1;
        ins.annoncer(Correction::RadioAtterrissage.texte());
    }
    // Tant qu'on n'a pas vraiment décollé, « au sol » reste vrai (rebonds lents).
    radio.au_sol_avant = s.au_sol || (!radio.a_vole && s.kt <= 35.0);
    radio.dist_avant = s.dist();
}

/// Met l'ATIS à jour : nouvelle lettre à chaque nouvelle observation (METAR
/// réel, ou situation simulée), texte refait quand la température ou le QNH
/// changent.
fn maj_atis(meteo: Res<crate::meteo::Meteo>, sim: Res<Sim>, piste: Res<crate::aerodrome::Piste>, mut radio: ResMut<Radio>) {
    // Nouvelle information : nouvelle observation, ou changement de piste.
    let cle = match &meteo.reel {
        Some(m) => format!("{} {}", m.brut, piste.numero()),
        None => format!("{:?} {}", meteo.ciel, piste.numero()),
    };
    if cle != radio.atis_cle {
        // Nouvelle information (pas la toute première) : rediffusée dès que
        // la précédente a fini d'être lue (la voix radio fait la file).
        if !radio.atis_cle.is_empty() && radio.atis_ecoutee.is_some() {
            radio.atis_n += 1;
            radio.atis_reprise = radio.atis_reprise.min(1.0);
        } else if !radio.atis_cle.is_empty() {
            radio.atis_n += 1;
        }
        radio.atis_cle = cle;
    }
    // Température au terrain (l'avion peut être en altitude).
    let temp = sim.0.oat_c() + (sim.0.state.altitude() - crate::world::field_elev()) * 0.0065;
    let t = crate::atis::message(&meteo, radio.atis_n, temp, sim.0.qnh_actual, *piste);
    if t != radio.atis_texte {
        radio.atis_texte = t;
    }
}

// ---------------------------------------------------------------------------
// Panneau radio (en bas au centre de l'écran).
// ---------------------------------------------------------------------------
#[derive(Component)]
struct TexteFreq;
#[derive(Component)]
struct TexteJournal;
#[derive(Component)]
struct TexteProposition;

fn spawn_panneau(mut commands: Commands, fonts: Res<UiFonts>) {
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                // Au-dessus du bandeau d'instruments (en bas à droite), de la
                // même largeur : la bulle de l'instructeur est en bas à gauche,
                // la carte d'approche en haut à gauche. Assez large pour l'ATIS.
                bottom: Val::Px(crate::instruments::taille_bandeau().y + 26.0),
                right: Val::Px(16.0),
                width: Val::Px(crate::instruments::taille_bandeau().x),
                padding: UiRect::all(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                border: UiRect::left(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.78)),
            BorderColor(Color::srgb(0.30, 0.75, 1.0)),
            BorderRadius::all(Val::Px(8.0)),
            StateScoped(AppState::Flight),
        ))
        .with_children(|b| {
            b.spawn((Text::new(""), police(13.0), TextColor(Color::srgb(0.30, 0.80, 1.0)), TexteFreq));
            b.spawn((Text::new(""), police(14.0), TextColor(Color::srgb(0.92, 0.95, 0.98)), TexteJournal));
            b.spawn((Text::new(""), police(13.0), TextColor(Color::srgb(0.98, 0.80, 0.30)), TexteProposition));
        });
}

#[allow(clippy::type_complexity)]
fn maj_panneau(
    sim: Res<Sim>,
    radio: Res<Radio>,
    trafic: Res<crate::circulation_aerienne::EtatTrafic>,
    prevol: Res<crate::prevol::Prevol>,
    piste: Res<crate::aerodrome::Piste>,
    mut textes: ParamSet<(
        Query<&mut Text, With<TexteFreq>>,
        Query<&mut Text, With<TexteJournal>>,
        Query<&mut Text, With<TexteProposition>>,
    )>,
) {
    let s = situation(&sim.0, *piste);
    let station = if radio.freq == SOL {
        "SOL"
    } else if radio.freq == TOUR {
        "TOUR"
    } else {
        "ATIS"
    };
    let freq = format!("RADIO  {:.1}  {station}   ·   Tab : parler   F2 : changer de fréquence", radio.freq);
    let journal = if prevol.actif {
        "Écoute la fréquence pendant la visite prévol.".to_string()
    } else {
        radio
            .journal
            .iter()
            .map(|(pilote, t)| if *pilote { format!("Toi : « {t} »") } else { t.clone() })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let prop = if (radio.freq - crate::atis::ATIS).abs() < 0.01 {
        format!(
            "Écoute de l'information {} — F2 pour revenir au Sol",
            crate::atis::lettre(radio.atis_n)
        )
    } else if prevol.actif || radio.attente.is_some() {
        String::new()
    } else {
        match radio.appel_possible(&s, &trafic) {
            Some(a) if (radio.freq - a.station.freq()).abs() > 0.01 && a.accorde & c::MAYDAY == 0 => {
                format!("→ Pour appeler {}, affiche {:.1} (F2).", a.station.nom(), a.station.freq())
            }
            Some(a) => format!("Tab → « {} »", a.pilote),
            None => String::new(),
        }
    };
    for (q, val) in [(0, freq), (1, journal), (2, prop)] {
        let maj = |t: &mut Text| {
            if t.0 != val {
                t.0 = val.clone();
            }
        };
        match q {
            0 => textes.p0().iter_mut().for_each(|mut t| maj(&mut t)),
            1 => textes.p1().iter_mut().for_each(|mut t| maj(&mut t)),
            _ => textes.p2().iter_mut().for_each(|mut t| maj(&mut t)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn au(along: f32, lat: f32) -> Situation {
        let (n, e) = crate::aerodrome::rwy_to_ned(along, lat);
        Situation { au_sol: true, nord: n, est: e, alt_m: crate::world::field_elev(), qnh: 1013.0, moteur: true, ..Default::default() }
    }

    #[test]
    fn parking_demande_roulage_au_sol() {
        let r = Radio::default();
        let a = r.appel_possible(&au(-420.0, 590.0), &Default::default()).expect("appel");
        assert_eq!(a.station, Station::Sol);
        assert_eq!(a.accorde, c::ROULAGE);
        assert_eq!(a.contacter, Some(Station::Tour));
    }

    #[test]
    fn piste_pret_au_depart_a_la_tour() {
        let r = Radio::default();
        let a = r.appel_possible(&au(-1600.0, 0.0), &Default::default()).expect("appel");
        assert_eq!(a.station, Station::Tour);
        assert_eq!(a.accorde, c::DECOLLAGE);
        assert!(a.pilote.contains("aligné"));
    }

    #[test]
    fn maintenez_point_arret_si_piste_occupee() {
        let r = Radio::default();
        let t = crate::circulation_aerienne::EtatTrafic { piste_occupee: Some("TN-AEB"), ..Default::default() };
        let a = r.appel_possible(&au(-1637.0, 90.0), &t).expect("appel");
        assert_eq!(a.accorde, c::ATTENTE_DEPART);
        assert!(a.reponse.contains("maintenez point d'arrêt"));
    }

    #[test]
    fn finale_puis_autorisation() {
        let r = Radio::default();
        let (n, e) = crate::aerodrome::rwy_to_ned(crate::aerodrome::thr05() - 2500.0, 0.0);
        let s = Situation { au_sol: false, nord: n, est: e, alt_m: crate::world::field_elev() + 150.0, hauteur_ft: 490.0, cap: 50.0, moteur: true, qnh: 1013.0, ..Default::default() };
        let a = r.appel_possible(&s, &Default::default()).expect("appel");
        assert_eq!(a.accorde, c::ATTERRISSAGE);
    }

    #[test]
    fn piste_23_finale_et_vent_arriere() {
        use crate::aerodrome::Piste;
        let r = Radio::default();
        // Finale 23 : 2,5 km avant le seuil 23, cap 230.
        let (n, e) = crate::aerodrome::rwy_to_ned(-(crate::aerodrome::thr05() - 2500.0), 0.0);
        let s = Situation { au_sol: false, nord: n, est: e, alt_m: crate::world::field_elev() + 150.0, hauteur_ft: 490.0, cap: 230.0, moteur: true, qnh: 1013.0, piste: Piste::P23, ..Default::default() };
        let a = r.appel_possible(&s, &Default::default()).expect("appel");
        assert_eq!(a.accorde, c::ATTERRISSAGE);
        assert!(a.pilote.contains("finale piste 23") && a.reponse.contains("piste 23"), "{a:?}");
        // Vent arrière 23 main gauche : de l'autre côté de la piste, cap 050.
        let (n, e) = crate::aerodrome::rwy_to_ned(0.0, 1500.0);
        let s = Situation { au_sol: false, nord: n, est: e, alt_m: crate::world::field_elev() + 305.0, hauteur_ft: 1000.0, cap: 50.0, moteur: true, qnh: 1013.0, piste: Piste::P23, ..Default::default() };
        let a = r.appel_possible(&s, &Default::default()).expect("appel");
        assert_eq!(a.accorde, c::VENT_ARRIERE);
        assert!(a.pilote.contains("vent arrière piste 23"));
    }

    #[test]
    fn vent_arriere_main_gauche() {
        let r = Radio::default();
        let (n, e) = crate::aerodrome::rwy_to_ned(0.0, -1500.0);
        let s = Situation { au_sol: false, nord: n, est: e, alt_m: 600.0, hauteur_ft: 950.0, cap: 230.0, moteur: true, qnh: 1013.0, ..Default::default() };
        assert_eq!(r.appel_possible(&s, &Default::default()).map(|a| a.accorde), Some(c::VENT_ARRIERE));
    }

    #[test]
    fn premier_contact_avec_ou_sans_atis() {
        let a = || appel(Station::Sol, format!("{}, TN-2742, demande roulage", crate::region::r().nom_sol()), "TN-2742, roulez point d'arrêt.".into(), c::ROULAGE);
        let mut r = Radio { atis_texte: "…".into(), atis_n: 3, ..Radio::default() };
        r.atis_ecoutee = Some(3);
        let x = r.premier_contact(a(), 1010.0);
        assert!(x.pilote.ends_with("avec l'information Delta"), "{}", x.pilote);
        // Une seule fois.
        assert_eq!(r.premier_contact(a(), 1010.0).pilote, a().pilote);
        // Pas écoutée : le contrôleur donne la lettre et le QNH.
        let mut r = Radio { atis_texte: "…".into(), atis_n: 3, ..Radio::default() };
        let y = r.premier_contact(a(), 1010.0);
        assert!(y.reponse.ends_with("Information Delta en vigueur, QNH 1010."), "{}", y.reponse);
        // Un nouveau vol garde l'ATIS.
        r.nouveau_vol();
        assert_eq!((r.atis_n, r.atis_texte.as_str()), (3, "…"));
    }

    #[test]
    fn panne_moteur_mayday() {
        let r = Radio::default();
        let s = Situation { au_sol: false, alt_m: 900.0, alt_ft: 2900.0, moteur: false, qnh: 1013.0, ..Default::default() };
        let a = r.appel_possible(&s, &Default::default()).expect("appel");
        assert!(a.pilote.starts_with("MAYDAY"));
        assert!(a.accorde & c::MAYDAY != 0);
    }
}
