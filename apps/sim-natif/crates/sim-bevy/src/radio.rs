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
/// Fréquence d'auto-information par défaut du jeu, pour les terrains dont aucune
/// fréquence n'est connue (pas une valeur officielle).
pub(crate) const AUTO_INFO: f32 = 123.5;

/// Service radio du terrain de la région active.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Service {
    /// Tour de contrôle : clairances.
    Controle,
    /// Information de vol (AFIS) : renseignements, pas de clairance.
    Information,
    /// Pas de station : le pilote annonce ses intentions, personne ne répond.
    AutoInformation,
}

/// Fréquences du terrain (MHz) et service rendu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Organisme {
    pub(crate) sol: f32,
    pub(crate) tour: f32,
    pub(crate) atis: Option<f32>,
    pub(crate) service: Service,
}

/// Fréquences du terrain de la région active : Maya-Maya comme toujours, les
/// autres d'après OurAirports (domaine public, `atlas::donnees`) ; sans
/// fréquence connue, auto-information.
pub(crate) fn organisme() -> Organisme {
    let r = crate::region::r();
    if r.id == crate::region::REGION_DEFAUT {
        return Organisme { sol: SOL, tour: TOUR, atis: Some(crate::atis::ATIS), service: Service::Controle };
    }
    let liste = crate::atlas::donnees().aerodromes.iter().find(|a| a.ident == r.oaci).map(|a| &a.frequences);
    let f = |genres: &[&str]| -> Option<f32> {
        liste?.iter().filter(|q| genres.contains(&q.genre.as_str())).filter_map(|q| q.mhz).find(|m| (117.975..137.0).contains(m))
    };
    let atis = f(&["ATIS"]);
    if let Some(t) = f(&["TWR"]) {
        Organisme { sol: f(&["GND"]).unwrap_or(t), tour: t, atis, service: Service::Controle }
    } else if let Some(t) = f(&["AFIS-TOWER", "AFIS", "INFO", "A/G"]) {
        Organisme { sol: t, tour: t, atis, service: Service::Information }
    } else {
        Organisme { sol: AUTO_INFO, tour: AUTO_INFO, atis: None, service: Service::AutoInformation }
    }
}

/// Distance (km) en deçà de laquelle on peut appeler le terrain d'une autre ville.
const PORTEE_VOISIN_KM: f64 = 80.0;

/// Terrain d'une ville voisine, appelable avant d'y arriver.
#[derive(Clone)]
pub(crate) struct Voisin {
    pub(crate) region: &'static crate::region::Region,
    pub(crate) org: Organisme,
    pub(crate) km: f64,
    /// Secteur où se trouve l'avion, vu du terrain (« ouest »…).
    secteur: &'static str,
}

impl Voisin {
    /// Nom de la station (« Pointe-Noire Tour », « Ouesso Information », « Trafic Nkayi »).
    pub(crate) fn nom(&self) -> String {
        match self.org.service {
            Service::Controle => self.region.nom_tour().to_string(),
            Service::Information => format!("{} Information", self.region.atc),
            Service::AutoInformation => format!("Trafic {}", self.region.atc),
        }
    }

    /// Piste en service (face au vent).
    fn piste(&self, vent_de: f32) -> String {
        let p = &self.region.piste;
        let face = crate::aerodrome::heading_delta(vent_de, p.cap_deg).abs() <= 90.0;
        match &p.numeros {
            Some(n) => if face { n[0].clone() } else { n[1].clone() },
            None => crate::aerodrome::qfu(p.cap_deg + if face { 0.0 } else { 180.0 }).to_string(),
        }
    }

    /// Annonce du pilote, et réponse (aucune en auto-information).
    fn echange(&self, s: &Situation) -> (String, Option<String>) {
        let nom = self.nom();
        let alt = (s.alt_ft / 100.0).round() * 100.0;
        let p = self.piste(s.vent.0);
        let pilote = format!(
            "{nom}, {INDICATIF}, {TYPE_AVION}, à {:.0} kilomètres {} du terrain, {alt:.0} pieds, pour atterrissage",
            self.km, au(self.secteur)
        );
        let reponse = match self.org.service {
            Service::Controle => Some(format!("{INDICATIF}, {nom}, piste {p} en service, {}, QNH {:.0}, rappelez à 10 kilomètres du terrain.", s.vent_txt(), s.qnh)),
            Service::Information => Some(format!("{INDICATIF}, {nom}, piste {p} en service, {}, QNH {:.0}, pas de trafic connu.", s.vent_txt(), s.qnh)),
            Service::AutoInformation => None,
        };
        (pilote, reponse)
    }
}

/// Terrain voisin le plus proche (ville déjà chargée, à moins de 80 km).
pub(crate) fn voisin(nord: f32, est: f32) -> Option<Voisin> {
    let ici = crate::region::local_to_geo(nord, est);
    let active = crate::region::r();
    let (region, km) = crate::region::entetes()
        .iter()
        .filter(|h| h.id != active.id)
        .filter_map(|h| {
            let reg = crate::region::region_chargee(&h.id)?;
            let km = crate::transition::distance_km(ici, (reg.lat0, reg.lon0));
            (km < PORTEE_VOISIN_KM).then_some((reg, km))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let (n, e) = crate::region::geo_to_local(region.lat0, region.lon0);
    const S: [&str; 8] = ["nord", "nord-est", "est", "sud-est", "sud", "sud-ouest", "ouest", "nord-ouest"];
    let b = (est - e).atan2(nord - n).to_degrees().rem_euclid(360.0);
    let org = crate::region::avec_region(region, organisme);
    Some(Voisin { region, org, km, secteur: S[(((b + 22.5) / 45.0) as usize) % 8] })
}

/// La radio est-elle sur la fréquence du terrain voisin (et pas sur celle du
/// terrain de la région active, sauf s'il est plus près) ?
fn sur_voisin(freq: f32, v: Option<&Voisin>, org: Organisme, s: &Situation) -> bool {
    v.is_some_and(|v| (freq - v.org.tour).abs() < 0.01 && ((freq - org.tour).abs() > 0.01 || v.km * 1000.0 < s.dist() as f64))
}

/// « au nord », mais « à l'est », « à l'ouest ».
fn au(secteur: &str) -> String {
    if secteur.starts_with(['e', 'o']) { format!("à l'{secteur}") } else { format!("au {secteur}") }
}

/// « par le nord », mais « par l'est », « par l'ouest ».
fn par(secteur: &str) -> String {
    if secteur.starts_with(['e', 'o']) { format!("par l'{secteur}") } else { format!("par le {secteur}") }
}

/// Fréquence (MHz) au format de la radio.
fn mhz(f: f32) -> String {
    format!("{f:.1}")
}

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
        let o = organisme();
        match self {
            Station::Sol => o.sol,
            Station::Tour => o.tour,
        }
    }
    fn nom(self) -> String {
        let r = crate::region::r();
        let o = organisme();
        match o.service {
            // Fréquence unique : la Tour gère aussi le roulage.
            Service::Controle if o.sol == o.tour => r.nom_tour().to_string(),
            Service::Controle => match self {
                Station::Sol => r.nom_sol().to_string(),
                Station::Tour => r.nom_tour().to_string(),
            },
            Service::Information => format!("{} Information", r.atc),
            Service::AutoInformation => format!("Trafic {}", r.atc),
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
    /// Réponse attendue d'un terrain voisin : (délai, station, texte).
    attente_voisin: Option<(f32, String, String)>,
    /// Terrain voisin déjà appelé (id de sa région).
    pub(crate) voisin_appele: Option<String>,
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
            attente_voisin: None,
            voisin_appele: None,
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
        info!(target: "radio", "{} {texte}", if pilote { "PILOTE :" } else { "RADIO  :" });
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
        // Sur la fréquence ATIS, on n'entend que l'ATIS.
        if organisme().atis.is_some_and(|a| (self.freq - a).abs() < 0.01) && !texte.starts_with(crate::region::r().atis_entete().as_str()) {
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
            .add_systems(Update, (maj_atis, maj_radio, maj_panneau).chain().in_set(RadioMaj).run_if(in_state(AppState::Flight)))
            .add_systems(PreUpdate, touches_dev.after(bevy::input::InputSystem));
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
        let (tour_, sol_) = (Station::Tour.nom(), Station::Sol.nom());
        let tour_f = mhz(Station::Tour.freq());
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
                        "MAYDAY MAYDAY MAYDAY, {tour_}, {id}, panne moteur, {:.0} pieds, à {:.0} kilomètres {} du terrain, je tente un atterrissage",
                        s.alt_ft,
                        s.dist() / 1000.0,
                        au(s.secteur())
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
                            Some(qui) => format!("{id}, {sol_}, roulez point d'arrêt piste {p}, numéro 2 au départ derrière {qui}, {qnh}. Rappelez la Tour sur {tour_f} prêt au départ."),
                            None => format!("{id}, {sol_}, roulez point d'arrêt piste {p}, {qnh}. Rappelez la Tour sur {tour_f} prêt au départ."),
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
                    format!("{tour_}, {id}, quitte la zone {}, {alt:.0} pieds", par(s.secteur())),
                    format!("{id}, reçu, rappelez avant d'entrer dans la zone, {qnh}."),
                    c::SORTIE_ZONE,
                )
            });
        }
        if self.a(c::SORTIE_ZONE) && !self.a(c::RETOUR) && s.dist() < SORTIE_M + 4_000.0 && s.dist() < self.dist_avant {
            return Some(appel(
                Station::Tour,
                format!(
                    "{tour_}, {id}, {TYPE_AVION}, à {:.0} kilomètres {} du terrain, {alt:.0} pieds, pour un atterrissage",
                    s.dist() / 1000.0,
                    au(s.secteur())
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
    mut region_vue: Local<String>,
) {
    let org = organisme();
    let controle = org.service == Service::Controle;
    let tour_ = Station::Tour.nom();
    let s = situation(&sim.0, *piste);
    let v = voisin(s.nord, s.est);
    radio.silence += time.delta_secs();
    // Nouvelle région (vol de ville en ville) : la radio prend le terrain d'arrivée.
    if *region_vue != crate::region::r().id {
        *region_vue = crate::region::r().id.clone();
        if radio.freq != 0.0 && ![org.sol, org.tour].contains(&radio.freq) && org.atis != Some(radio.freq) {
            radio.freq = org.tour;
            radio.premier_contact = false;
        }
    }
    // L'oubli d'une autorisation n'est relevé qu'une fois la radio apprise :
    // cours « Radiotéléphonie » validé, ou vol encadré qui travaille la radio.
    // (sans tour de contrôle, il n'y a pas d'autorisation à attendre)
    let radio_exigee = controle && career.quiz_passed("comm-radio")
        || am.idx.is_some_and(|i| {
            crate::career::missions()
                .get(i)
                .is_some_and(|m| m.objectives.iter().any(|o| matches!(o.kind, crate::career::ObjKind::Radio(_))))
        });
    // Fréquence de départ : Sol au parking, Tour au point d'arrêt ou en vol
    // (on attend que l'avion soit posé ou lancé : rien n'est sûr à la 1re image).
    if radio.freq == 0.0 && (s.au_sol || s.kt > 30.0) {
        radio.freq = if s.au_point_arret() || !s.au_sol { org.tour } else { org.sol };
        // Outil de capture : `ACADEMIE_RADIO=atis` démarre sur l'ATIS.
        if let (Ok("atis"), Some(a)) = (std::env::var("ACADEMIE_RADIO").as_deref(), org.atis) {
            radio.freq = a;
        }
    }
    // F2 : fréquences du terrain l'une après l'autre (Sol → Tour → ATIS).
    if keys.just_pressed(KeyCode::F2) {
        let mut liste = vec![org.sol];
        if org.tour != org.sol {
            liste.push(org.tour);
        }
        liste.extend(org.atis);
        // …puis le terrain de la ville voisine, s'il est à portée.
        if let Some(v) = &v {
            if !liste.iter().any(|f| (*f - v.org.tour).abs() < 0.01) {
                liste.push(v.org.tour);
            }
        }
        let i = liste.iter().position(|f| (*f - radio.freq).abs() < 0.01).map_or(0, |i| (i + 1) % liste.len());
        radio.freq = liste[i];
        radio.atis_reprise = 0.5;
    }
    // ATIS : diffusé en boucle tant que la fréquence est affichée.
    if org.atis.is_some_and(|a| (radio.freq - a).abs() < 0.01) && !radio.atis_texte.is_empty() {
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
            // En auto-information, personne ne répond : l'annonce suffit.
            if org.service != Service::AutoInformation {
                radio.noter(false, format!("{} : {}", a.station.nom(), a.reponse));
                radio.parler(&a.reponse);
            }
            radio.silence = 0.0;
        }
    }

    // Réponse du terrain voisin.
    if let Some((reste, nom, texte)) = radio.attente_voisin.take() {
        let reste = reste - time.delta_secs();
        if reste > 0.0 {
            radio.attente_voisin = Some((reste, nom, texte));
        } else {
            radio.noter(false, format!("{nom} : {texte}"));
            radio.parler(&texte);
            radio.silence = 0.0;
        }
    }
    // Appel du terrain voisin (avant d'arriver dans sa région).
    let vers_voisin = sur_voisin(radio.freq, v.as_ref(), org, &s);
    if vers_voisin && keys.just_pressed(KeyCode::Tab) && radio.attente.is_none() && radio.attente_voisin.is_none() {
        if let Some(v) = v.as_ref().filter(|v| radio.voisin_appele.as_deref() != Some(v.region.id.as_str())) {
            let (pilote, reponse) = v.echange(&s);
            radio.noter(true, pilote);
            radio.voisin_appele = Some(v.region.id.clone());
            if let Some(r) = reponse {
                radio.attente_voisin = Some((DELAI_REPONSE, v.nom(), r));
            }
        }
    }
    // Alternat : le pilote annonce le message proposé.
    if !vers_voisin && keys.just_pressed(KeyCode::Tab) && radio.attente.is_none() {
        if let Some(a) = radio.appel_possible(&s, &trafic) {
            let a = adapter(a, &s, org);
            let a = if controle { radio.premier_contact(a, s.qnh) } else { a };
            radio.noter(true, a.pilote.clone());
            // Sur la mauvaise fréquence (sauf MAYDAY, entendu partout) : pas de réponse.
            if (radio.freq - a.station.freq()).abs() < 0.01 || a.accorde & c::MAYDAY != 0 {
                radio.attente = Some((DELAI_REPONSE, a));
            }
        }
    }

    // Spontané : la piste se libère → la Tour autorise le départ ou l'atterrissage.
    if controle && radio.attente.is_none() && radio.silence > 2.5 {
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
        if controle && (radio.freq - org.tour).abs() < 0.01 {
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
        if controle {
            let m = if org.sol != org.tour {
                format!("{INDICATIF}, dégagez à droite par la prochaine bretelle, contactez le Sol sur {}.", mhz(org.sol))
            } else {
                format!("{INDICATIF}, dégagez à droite par la prochaine bretelle.")
            };
            radio.noter(false, format!("{tour_} : {m}"));
            radio.parler(&m);
        }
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

/// Sans tour de contrôle, on annonce ses intentions et la décision reste au
/// pilote : pas d'attente au point d'arrêt ni de « continuez l'approche ».
/// L'opérateur d'information répond par les renseignements utiles ; en
/// auto-information, la réponse n'est jamais dite (`maj_radio`).
fn adapter(mut a: Appel, s: &Situation, org: Organisme) -> Appel {
    if org.service == Service::Controle || a.accorde & c::MAYDAY != 0 {
        return a;
    }
    if a.accorde & c::ATTENTE_DEPART != 0 {
        a.accorde = (a.accorde & !c::ATTENTE_DEPART) | c::DECOLLAGE;
    }
    if a.accorde & c::CONTINUER != 0 {
        a.accorde = (a.accorde & !c::CONTINUER) | c::ATTERRISSAGE;
    }
    let p = s.piste.numero();
    // On annonce ce qu'on fait (personne ne peut l'accorder) ; en
    // auto-information, chaque annonce commence par le terrain.
    a.pilote = a
        .pilote
        .replace("demande roulage", &format!("roule vers le point d'arrêt piste {p}"))
        .replace("prêt au départ", &format!("s'aligne et décolle piste {p}"));
    let nom = a.station.nom();
    if org.service == Service::AutoInformation && !a.pilote.starts_with(&nom) {
        a.pilote = format!("{nom}, {}", a.pilote);
    }
    a.reponse = format!("{INDICATIF}, {nom}, piste {p} en service, {}, QNH {:.0}.", s.vent_txt(), s.qnh);
    a.contacter = None;
    a
}

/// Outil de test : `ACADEMIE_TOUCHES=25:F2,28:Tab,…` appuie sur les touches aux
/// instants donnés (s depuis le début du vol), sans toucher au vrai clavier.
/// Touches à presser pour le pilote automatique de démonstration (`pilote_auto.rs`).
static TOUCHES_AUTO: std::sync::Mutex<Vec<KeyCode>> = std::sync::Mutex::new(Vec::new());

/// Demande d'appuyer sur ces touches (une par image, dans l'ordre).
pub(crate) fn touches_auto(touches: &[KeyCode]) {
    TOUCHES_AUTO.lock().unwrap_or_else(|e| e.into_inner()).extend_from_slice(touches);
}

fn touches_dev(time: Res<Time>, state: Res<State<AppState>>, mut keys: ResMut<ButtonInput<KeyCode>>, mut debut: Local<Option<f32>>, mut fait: Local<usize>, mut pause: Local<u32>) {
    // Touches du pilote automatique : une toutes les 20 images.
    if *pause > 0 {
        *pause -= 1;
        if *pause == 19 {
            keys.release(KeyCode::F2);
            keys.release(KeyCode::Tab);
        }
    } else {
        let k = {
            let mut l = TOUCHES_AUTO.lock().unwrap_or_else(|e| e.into_inner());
            (!l.is_empty()).then(|| l.remove(0))
        };
        if let Some(k) = k {
            keys.press(k);
            *pause = 20;
        }
    }
    let Ok(liste) = std::env::var("ACADEMIE_TOUCHES") else { return };
    if *state.get() != AppState::Flight {
        return;
    }
    let t0 = *debut.get_or_insert(time.elapsed_secs());
    let t = time.elapsed_secs() - t0;
    let etapes: Vec<(f32, KeyCode)> = liste
        .split(',')
        .filter_map(|e| {
            let (s, k) = e.split_once(':')?;
            let k = match k.trim() {
                "F2" => KeyCode::F2,
                "Tab" => KeyCode::Tab,
                _ => return None,
            };
            Some((s.trim().parse().ok()?, k))
        })
        .collect();
    for k in [KeyCode::F2, KeyCode::Tab] {
        keys.release(k);
    }
    while let Some(&(quand, k)) = etapes.get(*fait) {
        if t < quand {
            break;
        }
        info!(target: "radio", "touche simulée : {k:?} à {t:.1} s");
        keys.press(k);
        *fait += 1;
    }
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
    let org = organisme();
    let v = voisin(s.nord, s.est);
    let vers_voisin = sur_voisin(radio.freq, v.as_ref(), org, &s);
    let station = if let (true, Some(v)) = (vers_voisin, &v) {
        v.nom().to_uppercase()
    } else if org.atis.is_some_and(|a| (radio.freq - a).abs() < 0.01) {
        "ATIS".to_string()
    } else {
        match org.service {
            Service::AutoInformation => "AUTO-INFORMATION",
            Service::Information => "INFORMATION",
            Service::Controle if org.sol != org.tour && (radio.freq - org.sol).abs() < 0.01 => "SOL",
            Service::Controle => "TOUR",
        }
        .to_string()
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
    let prop = if org.atis.is_some_and(|a| (radio.freq - a).abs() < 0.01) {
        format!(
            "Écoute de l'information {} — F2 pour revenir au Sol",
            crate::atis::lettre(radio.atis_n)
        )
    } else if prevol.actif || radio.attente.is_some() || radio.attente_voisin.is_some() {
        String::new()
    } else if let (true, Some(v)) = (vers_voisin, &v) {
        if radio.voisin_appele.as_deref() == Some(v.region.id.as_str()) {
            format!("Appel fait : {} vous attend plus près du terrain.", v.nom())
        } else {
            format!("Tab → « {} »", v.echange(&s).0)
        }
    } else {
        match radio.appel_possible(&s, &trafic) {
            Some(a) if (radio.freq - a.station.freq()).abs() > 0.01 && a.accorde & c::MAYDAY == 0 => {
                format!("→ Pour appeler {}, affiche {:.1} (F2).", a.station.nom(), a.station.freq())
            }
            Some(a) => format!("Tab → « {} »", a.pilote),
            None => String::new(),
        }
    };
    // Terrain d'une ville voisine à portée, pas encore appelé : on le signale.
    let prop = match v.as_ref().filter(|v| v.km < 75.0 && !vers_voisin && !s.au_sol && radio.voisin_appele.as_deref() != Some(v.region.id.as_str())) {
        Some(v) if !prevol.actif => {
            let l = format!("Terrain voisin : {} sur {:.1} (F2 pour l'afficher).", v.nom(), v.org.tour);
            if prop.is_empty() { l } else { format!("{prop}
{l}") }
        }
        _ => prop,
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

    #[test]
    fn appel_du_terrain_voisin() {
        let s_en_vol = |n: f32, e: f32| Situation { au_sol: false, nord: n, est: e, alt_ft: 4520.0, cap: 270.0, moteur: true, qnh: 1012.0, vent: (200.0, 8.0), ..Default::default() };
        // Brazzaville active, 40 km à l'est de Mouyondzi (auto-information) : pas de réponse.
        let m = crate::region::region("mouyondzi").expect("mouyondzi");
        let (n, e) = crate::region::geo_to_local(m.lat0, m.lon0 + 0.36);
        let v = voisin(n, e).expect("voisin");
        assert_eq!(v.region.id, "mouyondzi");
        assert!((35.0..45.0).contains(&v.km) && v.secteur == "est", "{} {}", v.km, v.secteur);
        let (pilote, reponse) = v.echange(&s_en_vol(n, e));
        println!("{pilote}");
        assert!(pilote.starts_with("Trafic Mouyondzi, TN-2742") && pilote.contains("4500 pieds") && pilote.contains("à l'est"), "{pilote}");
        assert_eq!(reponse, None);
        // Dolisie active, au nord-est de Pointe-Noire (tour) : elle répond.
        let d = crate::region::region("dolisie").expect("dolisie");
        let p = crate::region::region("pointe-noire").expect("pointe-noire");
        crate::region::avec_region(d, || {
            let (n, e) = crate::region::geo_to_local(p.lat0 + 0.25, p.lon0 + 0.25);
            let v = voisin(n, e).expect("voisin");
            assert_eq!(v.region.id, "pointe-noire");
            let (pilote, reponse) = v.echange(&s_en_vol(n, e));
            let reponse = reponse.expect("réponse de la tour");
            println!("{pilote}
{reponse}");
            assert!(pilote.starts_with("Pointe-Noire Tour, TN-2742") && pilote.contains("au nord-est"), "{pilote}");
            assert!(reponse.contains("piste 17") && reponse.contains("rappelez à 10 kilomètres"), "{reponse}");
        });
    }

    #[test]
    fn chaque_terrain_a_son_service_radio() {
        let avec = |id: &str| crate::region::avec_region(crate::region::region(id).expect(id), organisme);
        let b = avec("brazzaville");
        assert_eq!((b.tour, b.sol, b.atis, b.service), (118.7, 121.9, Some(crate::atis::ATIS), Service::Controle));
        // Pointe-Noire : tour sur 124.3 (OurAirports), une seule fréquence, pas d'ATIS.
        let p = avec("pointe-noire");
        assert_eq!((p.tour, p.sol, p.atis, p.service), (124.3, 124.3, None, Service::Controle));
        // Ouesso : information de vol (AFIS) ; Nkayi : aucune fréquence connue.
        assert_eq!(avec("ouesso").service, Service::Information);
        let n = avec("nkayi");
        assert_eq!((n.tour, n.service), (AUTO_INFO, Service::AutoInformation));
    }

/// Tour de piste complet sur le terrain `id` : chaque annonce possible, la
    /// réponse et les autorisations obtenues (lu avec --nocapture).
    fn tour_de_piste(id: &str) -> Vec<(String, String, u16)> {
        crate::region::avec_region(crate::region::region(id).expect(id), || {
            let org = organisme();
            let mut r = Radio::default();
            let mut sortie = Vec::new();
            let cap = crate::aerodrome::Piste::P05.cap();
            let sol = crate::world::field_elev();
            let en_vol = |along: f32, lat: f32, h_ft: f32, cap: f32| {
                let (n, e) = crate::aerodrome::rwy_to_ned(along, lat);
                Situation { au_sol: false, nord: n, est: e, alt_m: sol + h_ft * 0.3048, hauteur_ft: h_ft, cap, moteur: true, qnh: 1013.0, vent: (50.0, 6.0), ..Default::default() }
            };
            let mut etape = |r: &mut Radio, s: Situation, occupee: bool| {
                let t = crate::circulation_aerienne::EtatTrafic { piste_occupee: occupee.then_some("TN-AEB"), ..Default::default() };
                if let Some(a) = r.appel_possible(&s, &t) {
                    let a = adapter(a, &s, org);
                    r.obtenues = (r.obtenues & !a.annule) | a.accorde;
                    sortie.push((a.pilote, a.reponse, a.accorde));
                }
            };
            let longueur = crate::aerodrome::rwy_len();
            // Parking, puis point d'arrêt (piste occupée : sans tour, on ne « maintient » pas).
            etape(&mut r, Situation { vent: (50.0, 6.0), ..au(0.0, 400.0) }, false);
            etape(&mut r, Situation { vent: (50.0, 6.0), ..au(-longueur / 2.0 - 30.0, 90.0) }, true);
            r.a_vole = true;
            // Vent arrière main gauche, puis finale 05.
            etape(&mut r, en_vol(0.0, -1500.0, 1000.0, cap + 180.0), false);
            etape(&mut r, en_vol(crate::aerodrome::thr05() - 2500.0, 0.0, 490.0, cap), true);
            sortie
        })
    }

    #[test]
    fn tour_de_piste_selon_le_service() {
        for id in ["nkayi", "ouesso", "pointe-noire"] {
            let echanges = tour_de_piste(id);
            println!("== {id} : {:?}", crate::region::avec_region(crate::region::region(id).unwrap(), organisme));
            for (p, rep, bits) in &echanges {
                println!("   pilote  : {p}
   réponse : {rep}   [bits {bits}]");
            }
            assert!(echanges.len() >= 3, "{id} : {echanges:?}");
            let tous: u16 = echanges.iter().fold(0, |x, e| x | e.2);
            if id == "pointe-noire" {
                // Contrôle : piste occupée → attente au point d'arrêt.
                assert!(tous & c::ATTENTE_DEPART != 0, "{id}");
            } else {
                // Sans tour : décollage et atterrissage à la discrétion du pilote.
                assert!(tous & c::DECOLLAGE != 0 && tous & c::ATTENTE_DEPART == 0 && tous & c::CONTINUER == 0, "{id} : {tous:b}");
                assert!(echanges.iter().all(|e| !e.1.contains("autorisé")), "{id} : {echanges:?}");
            }
        }
    }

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
