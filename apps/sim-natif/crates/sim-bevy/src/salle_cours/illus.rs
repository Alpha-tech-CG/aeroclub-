//! Illustrations du tableau de la salle de cours : une image par diapo, qui
//! montre ce que dit le texte (l'avion avec la pièce dont on parle, un
//! instrument, un schéma, un graphique…). Dessin au pixel avec `Toile`, animé
//! ou fixe. `Toile` ne sait pas écrire : les mots sont des étiquettes en texte
//! d'interface posées par-dessus l'image (`etiquettes`). Tous les dessins sont
//! faits ici à partir de formes simples : aucune figure tirée d'un manuel.

use bevy::prelude::*;

use super::{fleche, pr, BH, BW};
use crate::carte_nav::Toile;

// ---------------------------------------------------------------------------
// Catalogue.
// ---------------------------------------------------------------------------

/// Ce que montre le tableau sur une diapo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Anim {
    /// Aile en coupe, filets d'air, incidence qui monte jusqu'au décrochage.
    Portance,
    /// Les trois axes : tangage (côté), roulis (arrière), lacet (dessus).
    Axes,
    /// Virage : la portance bascule ; parts verticale et horizontale.
    Virage,
    /// Circuit de piste vu de dessus, un avion fait le tour.
    Circuit,
    /// L'avion entier, une partie surlignée.
    Avion(Vue, Partie),
    /// Structure d'une aile : longerons, nervures, revêtement.
    StructureAile,
    /// Train tricycle et train classique.
    Trains,
    /// Roue : pneu, frein à disque, amortisseur ; pédale de frein.
    Roue,
    /// Poste de pilotage : tableau de bord, manches, gaz, palonniers.
    Cockpit,
    /// Commande du pilote (gauche) et réponse de l'avion (droite).
    Manche(Axe),
    /// Une gouverne braquée crée une force loin du centre de gravité.
    GouverneForce,
    /// Volet qui sort : plus de portance et de traînée.
    Volets,
    /// Compensateur : le tab retient la gouverne.
    Trim,
    /// Lacet inverse : l'aile qui monte traîne plus.
    LacetInverse,
    /// L'aile fléchit sous la charge.
    AileFlexion,
    /// Palier (n = 1) et virage à 60° (n = 2).
    FacteurCharge,
    /// Facteurs de charge limites des catégories.
    Categories,
    /// Charge / déformation : élastique, permanent, rupture.
    Elastique,
    /// Diagramme vitesse / facteur de charge ; `true` : Va mise en avant.
    DomaineVol(bool),
    /// Cycles de charge et fissure de fatigue.
    Fatigue,
    /// Les efforts au fil d'un vol.
    ProfilVol,
    /// Portance, poids, traction, traînée.
    QuatreForces,
    /// Profil d'aile légendé.
    Profil,
    /// Dépression dessus, surpression dessous.
    Pression,
    /// Résultante aérodynamique ; `true` : décomposée en portance et traînée.
    Resultante(bool),
    /// Tourbillons marginaux (vue arrière).
    Tourbillons,
    /// Tourbillons gênés près du sol.
    EffetSol,
    /// Tourbillons derrière un gros avion.
    Sillage,
    /// Tableau de bord ; `true` : l'équipement minimum VFR mis en avant.
    Tableau(bool),
    /// Tube Pitot, prise statique et instruments reliés.
    PitotStatique,
    /// Un instrument en grand.
    Instrument(Instr),
    /// QFE, QNH, 1013 : trois références de hauteur.
    Calages,
    /// Rotor de gyroscope : son axe reste fixe.
    Gyro,
    /// Écran de pilotage (EFIS).
    Efis,
    /// Circuit électrique, une partie mise en avant.
    Electrique(Elec),
    /// Cycle à quatre temps.
    Moteur4T,
    /// Hélice qui tourne ; petit et grand pas.
    Helice,
    /// Circuit carburant ; `true` : la purge (eau au fond du réservoir).
    Carburant(bool),
    /// Deux magnétos, deux bougies par cylindre.
    Allumage,
    /// Carburateur ; `true` : givrage et réchauffage.
    Carburateur(bool),
    /// Ailettes de refroidissement et circuit d'huile.
    Refroidissement,
    /// Compte-tours, pression et température d'huile.
    ParamMoteur,
    // --- Phase 2 : pilotage de base. ---
    /// Montée, palier, descente sur un même vol.
    Trajectoires,
    /// Assiette, trajectoire et incidence.
    AssietteIncidence,
    /// Peu d'incidence = vite ; beaucoup = lentement.
    IncidenceVitesse,
    /// Une phase de vol : assiette, puissance, altimètre, variomètre.
    Vol(PhaseVol),
    /// Finesse : distance parcourue pour une hauteur perdue.
    Finesse,
    /// Virage vu de dessus : l'avion décrit un cercle.
    VirageDessus,
    /// Rayon de virage selon la vitesse.
    RayonVirage,
    /// Vitesse de décrochage selon l'inclinaison.
    DecrochageVirage,
    /// Bille au centre, dérapage, glissade.
    Bille3,
    /// Roulis induit par le lacet.
    RoulisInduit,
    /// Stabilité de route (girouette) et effet dièdre.
    Stabilite,
    /// Souffle de l'hélice sur la dérive.
    EffetsMoteur,
    /// Roulement, rotation, montée.
    Decollage,
    /// La piste vue de dessus (alignement, tenue d'axe, vent de travers).
    PisteDessus(ScenePiste),
    /// Ce qui allonge la distance de décollage.
    DistanceDecollage,
    /// Plan d'approche et point d'aboutissement.
    Approche,
    /// Trop haut, sur le plan, trop bas.
    PlanCorrection,
    /// Arrondi et poser.
    Arrondi,
    /// Remise de gaz et gradient de vent.
    RemiseGaz,
    /// L'aérodrome vu de dessus.
    Aerodrome,
    /// Contrôlé (la tour) ou non contrôlé (auto-information).
    Tour,
    /// Numéro de piste, QFU, manche à air.
    PisteQfu,
    /// S'intégrer dans le circuit.
    Integration,
    /// Les feux PAPI.
    Papi,
    /// Carte d'aérodrome (VAC) simplifiée.
    CarteVac,
    /// Découpage de l'espace aérien.
    Espaces,
    /// Minima VMC : distances aux nuages, visibilité.
    Vmc,
    /// Contrôle, information, alerte.
    Services,
    /// Hauteurs minimales de survol.
    Survol,
    /// De face, chacun dégage par la droite.
    Priorites,
    // --- Phase 3 : navigation. ---
    /// Carte VFR stylisée ; `true` : avec la règle d'échelle.
    CarteVfr(bool),
    /// Latitude et longitude sur le globe.
    Globe,
    /// Nord vrai, nord magnétique, déclinaison.
    Declinaison,
    /// Mesurer une distance sur l'échelle des latitudes.
    Distances,
    /// Heure UTC et heure locale, coucher du soleil.
    Utc,
    /// Route, cap et dérive.
    DeriveVent,
    /// Vitesse indiquée, propre, sol.
    Vitesses,
    /// Vent de face, arrière, de travers.
    EffetVent,
    /// Triangle des vitesses.
    TriangleVitesses,
    /// Outils du navigateur.
    Outils,
    /// Suivre un repère continu (fleuve).
    Cheminement,
    /// Cap et vitesse tenus pendant un temps calculé.
    Estime,
    /// Bons et mauvais repères.
    Reperes,
    /// Altitude minimale de sécurité.
    AltSecurite,
    /// Mauvais temps devant : demi-tour.
    DemiTour,
    /// Station VOR, radiales, indicateur.
    Vor,
    /// Distance DME + radiale = position.
    Dme,
    /// Balise NDB et radiocompas.
    Adf,
    /// Satellites GPS.
    Gps,
    /// Radar, transpondeur, codes.
    Transpondeur,
    /// Plan de descente et indicateur ILS.
    Ils,
    // --- Phase 3 : météo. ---
    /// Troposphère, tropopause, stratosphère.
    Atmosphere,
    /// Air froid dense, air chaud moins dense.
    Densite,
    /// Atmosphère type : 15 °C, −2 °C / 1000 ft.
    Isa,
    /// Carte de pression : dépression, anticyclone.
    Isobares,
    /// Le vent des hautes vers les basses pressions.
    VentIsobares,
    /// Vent freiné près du sol, rafales.
    VentSurface,
    /// Vapeur d'eau et saturation.
    Humidite,
    /// Bulle qui monte, se refroidit, forme un cumulus.
    FormationNuage,
    /// Convection, relief, front.
    Soulevement,
    /// Air stable, air instable.
    StabiliteAir,
    /// Les étages de nuages.
    EtagesNuages,
    /// Le cumulonimbus et ses dangers.
    Cb,
    /// Fronts sur une carte.
    FrontCarte,
    /// Deux masses d'air.
    MassesAir,
    /// Coupe d'un front chaud.
    FrontChaud,
    /// Coupe d'un front froid.
    FrontFroid,
    /// Givre qui se forme sur le bord d'attaque.
    Givrage,
    /// Turbulence de relief (rotors) et onde.
    Turbulence,
    /// Brouillard de rayonnement.
    Brouillard,
    /// Station météo d'aérodrome.
    StationMeteo,
    /// Un METAR décodé groupe par groupe.
    Metar,
    /// Un TAF sur une frise du temps.
    Taf,
    /// Cartes TEMSI et WINTEM.
    Temsi,
    /// Le dossier météo et la décision.
    DossierMeteo,
    /// Où trouver l'information météo.
    SourcesMeteo,
    // --- Phase 4 : pilotage avancé. ---
    /// Les signes du décrochage : assiette haute, vitesse basse, alarme.
    SignesDecrochage,
    /// Sortie de décrochage en trois temps.
    SortieDecrochage,
    /// Puissance utile et nécessaire ; un régime mis en avant.
    Puissances(Regime),
    /// Le manuel de vol ouvert.
    ManuelVol,
    /// Carburant, réserve et rayon d'action.
    Autonomie,
    /// Bascule : masse × bras de levier.
    Moment,
    /// Chargement et centre de gravité qui bouge.
    CentreGravite,
    /// Centre de gravité, foyer et marge statique.
    Foyer,
    /// Centrage trop avant, correct, trop arrière.
    LimitesCentrage,
    /// Tableau de masse et centrage, enveloppe.
    CalculCentrage,
    /// Angle de plané avec et sans vent.
    AnglePlane,
    /// Le point d'aboutissement dans le pare-brise.
    PointAboutissement,
    /// Trop haut, trop bas en plané.
    TropHaut,
    /// Prises de terrain PTL, PTE, PTU.
    PrisesTerrain,
    /// Virage engagé : spirale qui s'accélère.
    VirageEngage,
    /// Vrille : l'avion tombe en tournant.
    Vrille,
    /// Sortie de vrille en quatre gestes.
    SortieVrille,
    /// Virage serré et lent près du sol, en finale.
    VirageBas,
    /// Panne moteur : les quatre réflexes.
    PanneReflexes,
    /// Choisir un terrain vu d'en haut.
    ChoixTerrain,
    /// Atterrissage forcé : viser le premier tiers.
    AtterrissageForce,
    /// Panne au décollage : droit devant.
    PanneDecollage,
    /// Amerrissage.
    Amerrissage,
    /// Le plan de vol : formulaire et route.
    PlanVol,
    /// Clôturer le plan de vol, ou déclencher des recherches.
    Cloture,
    /// Appel d'urgence (PAN PAN) ou de détresse (MAYDAY, `true`).
    Appel(bool),
    /// Transpondeur 7700 et balise ELT.
    Elt,
    /// Service d'alerte, signaux au sol, interception.
    Alerte,
    // --- Phases 5 à 7 : réglementation, licences, facteurs humains. ---
    /// Pyramide OACI / Europe / État ; étage mis en avant (0 : aucun).
    Organismes(u8),
    /// Enquête de sécurité après un accident.
    Bea,
    /// AIP, cartes, NOTAM.
    Documentation,
    /// Les deux licences de loisir.
    LicenceCartes,
    /// Les étapes jusqu'à la licence.
    ParcoursLicence,
    /// Les qualifications autour de la licence.
    Qualifications,
    /// Expérience récente sur 90 jours.
    Recence,
    /// Certificat médical.
    Medical,
    /// L'air se raréfie en altitude.
    Altitude,
    /// Ce qu'on ressent et ce qu'on peut vraiment, en hypoxie.
    Hypoxie,
    /// Respiration trop rapide, puis calmée.
    Hyperventilation,
    /// L'oreille moyenne et la pression.
    Oreille,
    /// Monoxyde de carbone par le chauffage cabine.
    MonoxydeCarbone,
    /// Le facteur de charge voile la vue.
    Accelerations,
    /// Vue, ouïe, équilibre.
    Sens,
    /// Balayer le ciel depuis le cockpit.
    Vision,
    /// L'oreille interne trompe dans les nuages.
    OreilleInterne,
    /// Faux horizon et piste trompeuse.
    Illusions,
    /// La représentation mentale de la situation.
    RepresentationMentale,
    /// Priorités : piloter, naviguer, communiquer.
    Attention,
    /// La vigilance sur 24 heures.
    Circadien,
    /// Stress et performance.
    Stress,
    /// Les barrières qui rattrapent l'erreur.
    Erreur,
    /// Savoir renoncer : dégagement, demi-tour.
    Renoncer,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Regime {
    Aucun,
    Premier,
    Second,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum PhaseVol {
    Palier,
    Montee,
    Descente,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum ScenePiste {
    Alignement,
    Axe,
    VentTravers,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Vue {
    Dessus,
    Profil,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Partie {
    Tout,
    Fuselage,
    Empennages,
    Gouvernes,
    Moteur,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Axe {
    Tangage,
    Roulis,
    Lacet,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Instr {
    Anemo,
    Arcs,
    Alti,
    Vario,
    Compas,
    HorizonCap,
    Bille,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Elec {
    Tout,
    Alternateur,
    Batterie,
    Consommateurs,
    Distribution,
    Mesure,
    Panne,
}

/// Illustration de chaque diapo d'une leçon, dans l'ordre des diapos.
pub(super) fn illustrations(code: &str) -> Option<Vec<Anim>> {
    use Anim::*;
    Some(match code {
        "cell-structure" => vec![
            Avion(Vue::Profil, Partie::Tout),
            StructureAile,
            Avion(Vue::Profil, Partie::Fuselage),
            Avion(Vue::Profil, Partie::Empennages),
            Trains,
            Roue,
            Cockpit,
            Avion(Vue::Profil, Partie::Tout),
        ],
        "cell-commandes" => vec![
            Avion(Vue::Dessus, Partie::Gouvernes),
            Axes,
            Manche(Axe::Tangage),
            Manche(Axe::Roulis),
            Manche(Axe::Lacet),
            GouverneForce,
            Volets,
            Trim,
            LacetInverse,
            Avion(Vue::Dessus, Partie::Gouvernes),
        ],
        "cell-contraintes" => vec![AileFlexion, FacteurCharge, Categories, Elastique, DomaineVol(false), DomaineVol(true), Fatigue, ProfilVol, DomaineVol(false)],
        "aero-portance" => vec![
            QuatreForces,
            Profil,
            Portance,
            Pression,
            Resultante(false),
            Portance,
            Resultante(true),
            Tourbillons,
            EffetSol,
            Sillage,
            Portance,
            FacteurCharge,
            QuatreForces,
        ],
        "inst-bord" => vec![
            Tableau(false),
            Tableau(true),
            PitotStatique,
            Instrument(Instr::Anemo),
            Instrument(Instr::Arcs),
            Instrument(Instr::Alti),
            Calages,
            Instrument(Instr::Vario),
            Instrument(Instr::Compas),
            Gyro,
            Instrument(Instr::HorizonCap),
            Instrument(Instr::Bille),
            Efis,
            Tableau(false),
        ],
        "sys-electrique" => vec![
            Electrique(Elec::Tout),
            Electrique(Elec::Alternateur),
            Electrique(Elec::Batterie),
            Electrique(Elec::Consommateurs),
            Electrique(Elec::Distribution),
            Electrique(Elec::Mesure),
            Electrique(Elec::Panne),
            Electrique(Elec::Tout),
        ],
        "sys-moteur" => vec![
            Avion(Vue::Profil, Partie::Moteur),
            Moteur4T,
            Helice,
            Carburant(false),
            Carburant(true),
            Allumage,
            Carburateur(false),
            Carburateur(true),
            Refroidissement,
            ParamMoteur,
            Moteur4T,
        ],
        // --- Phase 2 ---
        "pil-trajectoires" => vec![
            Trajectoires,
            AssietteIncidence,
            IncidenceVitesse,
            QuatreForces,
            Vol(PhaseVol::Palier),
            Vol(PhaseVol::Montee),
            Vol(PhaseVol::Descente),
            Finesse,
            Trajectoires,
        ],
        "pil-virage" => vec![VirageDessus, Virage, Virage, RayonVirage, FacteurCharge, DecrochageVirage, Bille3, VirageDessus],
        "pil-effets" => vec![Avion(Vue::Dessus, Partie::Gouvernes), LacetInverse, RoulisInduit, Stabilite, EffetsMoteur, Manche(Axe::Lacet), EffetsMoteur],
        "pil-decollage" => vec![
            Decollage,
            PisteDessus(ScenePiste::Alignement),
            ParamMoteur,
            PisteDessus(ScenePiste::Axe),
            Decollage,
            Vol(PhaseVol::Montee),
            DistanceDecollage,
            Decollage,
        ],
        "pil-atterrissage" => vec![Approche, Approche, PlanCorrection, PisteDessus(ScenePiste::VentTravers), Arrondi, EffetSol, RemiseGaz, Approche],
        "pil-aerodrome" => vec![Aerodrome, Tour, PisteQfu, Circuit, Integration, Papi, CarteVac, Aerodrome],
        "pil-espace" => vec![Espaces, Vmc, Espaces, Services, Survol, Priorites, Espaces],
        // --- Phase 3 ---
        "nav-cartes" => vec![CarteVfr(false), CarteVfr(true), Globe, Declinaison, Instrument(Instr::Compas), Distances, Utc, CarteVfr(false)],
        "nav-principes" => vec![DeriveVent, DeriveVent, Vitesses, EffetVent, DeriveVent, TriangleVitesses, TriangleVitesses],
        "nav-methodes" => vec![Cheminement, Outils, Cheminement, Estime, Reperes, AltSecurite, DemiTour, Estime],
        "nav-radio" => vec![Vor, Vor, Dme, Adf, Gps, Transpondeur, Ils, Dme],
        "meteo-atmosphere" => vec![Atmosphere, Atmosphere, Densite, Isa, Isobares, VentIsobares, VentSurface, VentIsobares],
        "meteo-nuages" => vec![EtagesNuages, Humidite, FormationNuage, Soulevement, StabiliteAir, EtagesNuages, Cb, Cb],
        "meteo-fronts" => vec![FrontCarte, MassesAir, FrontChaud, FrontFroid, Givrage, Turbulence, Brouillard, FrontCarte],
        "meteo-info" => vec![StationMeteo, StationMeteo, Metar, Taf, Temsi, DossierMeteo, SourcesMeteo, DossierMeteo],
        // --- Phase 4 ---
        "av-decrochage" => vec![Portance, Portance, SignesDecrochage, SortieDecrochage, DecrochageVirage, Volets, Instrument(Instr::Arcs), Portance],
        "av-performances" => vec![
            Puissances(Regime::Aucun),
            Puissances(Regime::Aucun),
            Puissances(Regime::Premier),
            Puissances(Regime::Second),
            ManuelVol,
            DistanceDecollage,
            Autonomie,
            Puissances(Regime::Aucun),
        ],
        "av-centrage" => vec![CentreGravite, Moment, CentreGravite, Foyer, LimitesCentrage, CalculCentrage, Foyer],
        "av-moteur-reduit" => vec![AnglePlane, AnglePlane, PointAboutissement, TropHaut, PrisesTerrain, Circuit, AnglePlane],
        "av-situations" => vec![VirageEngage, VirageEngage, Vrille, SortieVrille, VirageBas, Sillage, Vrille],
        "av-urgences" => vec![AtterrissageForce, PanneReflexes, ChoixTerrain, AtterrissageForce, PanneDecollage, Amerrissage, PanneReflexes],
        "av-securite" => vec![PlanVol, PlanVol, Cloture, Appel(false), Appel(true), Elt, Alerte, Appel(true)],
        // --- Phases 5 à 7 ---
        "inst-cadre" => vec![Organismes(0), Organismes(1), Organismes(2), Organismes(3), Bea, Documentation, Organismes(0)],
        "lic-europeennes" => vec![LicenceCartes, LicenceCartes, ParcoursLicence, Qualifications, Recence, Medical, LicenceCartes],
        "fh-physiologie" => vec![Altitude, Altitude, Hypoxie, Hyperventilation, Oreille, MonoxydeCarbone, Accelerations, Hypoxie],
        "fh-perception" => vec![Sens, Sens, Vision, OreilleInterne, Illusions, Instrument(Instr::HorizonCap), Sens],
        "fh-performances" => vec![RepresentationMentale, RepresentationMentale, Attention, Circadien, Stress, Erreur, Renoncer, RepresentationMentale],
        _ => return None,
    })
}

/// Faut-il redessiner l'image à chaque image (animation) ? Sinon une seule fois.
pub(super) fn anime(a: Anim) -> bool {
    use Anim::*;
    !matches!(
        a,
        Avion(Vue::Dessus, _)
            | Avion(_, Partie::Tout | Partie::Fuselage | Partie::Moteur)
            | StructureAile
            | Trains
            | Roue
            | Cockpit
            | GouverneForce
            | Trim
            | FacteurCharge
            | Categories
            | Elastique
            | DomaineVol(_)
            | QuatreForces
            | Profil
            | Pression
            | Resultante(_)
            | Tableau(_)
            | PitotStatique
            | Calages
            | ParamMoteur
            | Trajectoires
            | AssietteIncidence
            | IncidenceVitesse
            | Finesse
            | RayonVirage
            | DecrochageVirage
            | Bille3
            | RoulisInduit
            | Stabilite
            | Decollage
            | PisteDessus(ScenePiste::Alignement)
            | DistanceDecollage
            | PlanCorrection
            | Arrondi
            | RemiseGaz
            | Aerodrome
            | PisteQfu
            | Papi
            | CarteVac
            | Espaces
            | Vmc
            | Services
            | Survol
            | CarteVfr(_)
            | Globe
            | Declinaison
            | Distances
            | Utc
            | DeriveVent
            | Vitesses
            | EffetVent
            | TriangleVitesses
            | Outils
            | Reperes
            | AltSecurite
            | Dme
            | Adf
            | Gps
            | Atmosphere
            | Densite
            | Isa
            | Isobares
            | VentSurface
            | Humidite
            | Soulevement
            | StabiliteAir
            | EtagesNuages
            | FrontCarte
            | MassesAir
            | FrontChaud
            | FrontFroid
            | Brouillard
            | Metar
            | Taf
            | Temsi
            | DossierMeteo
            | SourcesMeteo
            | SortieDecrochage
            | Puissances(_)
            | ManuelVol
            | Autonomie
            | Moment
            | LimitesCentrage
            | CalculCentrage
            | TropHaut
            | PrisesTerrain
            | SortieVrille
            | VirageBas
            | PanneReflexes
            | ChoixTerrain
            | AtterrissageForce
            | PanneDecollage
            | PlanVol
            | Cloture
            | Appel(_)
            | Alerte
            | Organismes(_)
            | Bea
            | Documentation
            | LicenceCartes
            | ParcoursLicence
            | Qualifications
            | Recence
            | Medical
            | Altitude
            | Hypoxie
            | Hyperventilation
            | Oreille
            | Accelerations
            | Sens
            | OreilleInterne
            | Illusions
            | RepresentationMentale
            | Attention
            | Circadien
            | Stress
            | Erreur
            | Renoncer
    )
}

/// Dessine l'illustration au temps `tm` (s) : octets RGBA de `BW` × `BH`.
pub(super) fn dessiner(a: Anim, tm: f32) -> Vec<u8> {
    use Anim::*;
    match a {
        Portance => return super::dessiner_portance(tm),
        Axes => return super::dessiner_axes(tm),
        Virage => return super::dessiner_virage(tm),
        Circuit => return super::dessiner_circuit(tm),
        _ => {}
    }
    let mut t = Toile::new(BW, BH);
    t.tout(FOND);
    let t = &mut t;
    match a {
        Avion(vue, partie) => d_avion(t, tm, vue, partie),
        StructureAile => d_structure_aile(t),
        Trains => d_trains(t),
        Roue => d_roue(t),
        Cockpit => d_cockpit(t),
        Manche(axe) => d_manche(t, tm, axe),
        GouverneForce => d_gouverne_force(t),
        Volets => d_volets(t, tm),
        Trim => d_trim(t),
        LacetInverse => d_lacet_inverse(t, tm),
        AileFlexion => d_aile_flexion(t, tm),
        FacteurCharge => d_facteur_charge(t),
        Categories => d_categories(t),
        Elastique => d_elastique(t),
        DomaineVol(va) => d_domaine(t, va),
        Fatigue => d_fatigue(t, tm),
        ProfilVol => d_profil_vol(t, tm),
        QuatreForces => d_quatre_forces(t),
        Profil => d_profil(t),
        Pression => d_pression(t),
        Resultante(dec) => d_resultante(t, dec),
        Tourbillons => d_tourbillons(t, tm),
        EffetSol => d_effet_sol(t, tm),
        Sillage => d_sillage(t, tm),
        Tableau(mini) => d_tableau(t, mini),
        PitotStatique => d_pitot(t),
        Instrument(i) => d_instrument(t, tm, i),
        Calages => d_calages(t),
        Gyro => d_gyro(t, tm),
        Efis => d_efis(t, tm),
        Electrique(f) => d_electrique(t, tm, f),
        Moteur4T => d_moteur4t(t, tm),
        Helice => d_helice(t, tm),
        Carburant(purge) => {
            if purge {
                d_purge(t, tm)
            } else {
                d_carburant(t, tm)
            }
        }
        Allumage => d_allumage(t, tm),
        Carburateur(givre) => d_carburateur(t, tm, givre),
        Refroidissement => d_refroidissement(t, tm),
        ParamMoteur => d_param_moteur(t),
        Trajectoires => d_trajectoires(t),
        AssietteIncidence => d_assiette(t),
        IncidenceVitesse => d_incidence_vitesse(t),
        Vol(ph) => d_vol(t, tm, ph),
        Finesse => d_finesse(t),
        VirageDessus => d_virage_dessus(t, tm),
        RayonVirage => d_rayon(t),
        DecrochageVirage => d_decrochage_virage(t),
        Bille3 => d_bille3(t),
        RoulisInduit => d_roulis_induit(t),
        Stabilite => d_stabilite(t),
        EffetsMoteur => d_effets_moteur(t, tm),
        Decollage => d_decollage(t),
        PisteDessus(s) => d_piste_dessus(t, tm, s),
        DistanceDecollage => d_distance_decollage(t),
        Approche => d_approche(t, tm),
        PlanCorrection => d_plan_correction(t),
        Arrondi => d_arrondi(t),
        RemiseGaz => d_remise_gaz(t),
        Aerodrome => d_aerodrome(t),
        Tour => d_tour(t, tm),
        PisteQfu => d_piste_qfu(t),
        Integration => d_integration(t, tm),
        Papi => d_papi(t),
        CarteVac => d_carte_vac(t),
        Espaces => d_espaces(t),
        Vmc => d_vmc(t),
        Services => d_services(t),
        Survol => d_survol(t),
        Priorites => d_priorites(t, tm),
        CarteVfr(e) => d_carte_vfr(t, e),
        Globe => d_globe(t),
        Declinaison => d_declinaison(t),
        Distances => d_distances(t),
        Utc => d_utc(t),
        DeriveVent => d_derive(t),
        Vitesses => d_vitesses(t),
        EffetVent => d_effet_vent(t),
        TriangleVitesses => d_triangle(t),
        Outils => d_outils(t),
        Cheminement => d_cheminement(t, tm),
        Estime => d_estime(t, tm),
        Reperes => d_reperes(t),
        AltSecurite => d_alt_securite(t),
        DemiTour => d_demi_tour(t, tm),
        Vor => d_vor(t, tm),
        Dme => d_dme(t),
        Adf => d_adf(t),
        Gps => d_gps(t),
        Transpondeur => d_transpondeur(t, tm),
        Ils => d_ils(t, tm),
        Atmosphere => d_atmosphere(t),
        Densite => d_densite(t),
        Isa => d_isa(t),
        Isobares => d_isobares(t, false, tm),
        VentIsobares => d_isobares(t, true, tm),
        VentSurface => d_vent_surface(t),
        Humidite => d_humidite(t),
        FormationNuage => d_formation_nuage(t, tm),
        Soulevement => d_soulevement(t),
        StabiliteAir => d_stabilite_air(t),
        EtagesNuages => d_etages(t),
        Cb => d_cb(t, tm),
        FrontCarte => d_front_carte(t),
        MassesAir => d_masses_air(t),
        FrontChaud => d_front_chaud(t),
        FrontFroid => d_front_froid(t),
        Givrage => d_givrage(t, tm),
        Turbulence => d_turbulence(t, tm),
        Brouillard => d_brouillard(t),
        StationMeteo => d_station(t, tm),
        Metar => d_metar(t),
        Taf => d_taf(t),
        Temsi => d_temsi(t),
        DossierMeteo => d_dossier(t),
        SourcesMeteo => d_sources(t),
        SignesDecrochage => d_signes_decrochage(t, tm),
        SortieDecrochage => d_sortie_decrochage(t),
        Puissances(r) => d_puissances(t, r),
        ManuelVol => d_manuel(t),
        Autonomie => d_autonomie(t),
        Moment => d_moment(t),
        CentreGravite => d_centre_gravite(t, tm),
        Foyer => d_foyer(t, tm),
        LimitesCentrage => d_limites_centrage(t),
        CalculCentrage => d_calcul_centrage(t),
        AnglePlane => d_angle_plane(t, tm),
        PointAboutissement => d_point_aboutissement(t, tm),
        TropHaut => d_trop_haut(t),
        PrisesTerrain => d_prises_terrain(t),
        VirageEngage => d_virage_engage(t, tm),
        Vrille => d_vrille(t, tm),
        SortieVrille => d_sortie_vrille(t),
        VirageBas => d_virage_bas(t),
        PanneReflexes => d_panne_reflexes(t),
        ChoixTerrain => d_choix_terrain(t),
        AtterrissageForce => d_atterrissage_force(t),
        PanneDecollage => d_panne_decollage(t),
        Amerrissage => d_amerrissage(t, tm),
        PlanVol => d_plan_vol(t),
        Cloture => d_cloture(t),
        Appel(mayday) => d_appel(t, mayday),
        Elt => d_elt(t, tm),
        Alerte => d_alerte(t),
        Organismes(n) => d_organismes(t, n),
        Bea => d_bea(t),
        Documentation => d_documentation(t),
        LicenceCartes => d_licence_cartes(t),
        ParcoursLicence => d_parcours_licence(t),
        Qualifications => d_qualifications(t),
        Recence => d_recence(t),
        Medical => d_medical(t),
        Altitude => d_altitude(t),
        Hypoxie => d_hypoxie(t),
        Hyperventilation => d_hyperventilation(t),
        Oreille => d_oreille(t),
        MonoxydeCarbone => d_monoxyde(t, tm),
        Accelerations => d_accelerations(t),
        Sens => d_sens(t),
        Vision => d_vision(t, tm),
        OreilleInterne => d_oreille_interne(t),
        Illusions => d_illusions(t),
        RepresentationMentale => d_representation(t),
        Attention => d_attention(t),
        Circadien => d_circadien(t),
        Stress => d_stress(t),
        Erreur => d_erreur(t),
        Renoncer => d_renoncer(t),
        Portance | Axes | Virage | Circuit => {}
    }
    t.octets()
}

// ---------------------------------------------------------------------------
// Étiquettes (texte posé par-dessus l'image, en coordonnées de l'image).
// ---------------------------------------------------------------------------

/// Ancrage horizontal d'une étiquette sur son point.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ali {
    /// Le texte commence au point.
    G,
    /// Le texte est centré sur le point.
    C,
    /// Le texte finit au point.
    D,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Etiq {
    pub(super) p: Vec2,
    pub(super) txt: &'static str,
    pub(super) ali: Ali,
    /// Couleur du texte (sRGB).
    pub(super) col: [f32; 3],
}

impl Etiq {
    fn couleur(mut self, c: [f32; 3]) -> Self {
        self.col = c;
        self
    }
}

const T_TXT: [f32; 3] = [0.10, 0.12, 0.18];
const T_BLEU: [f32; 3] = [0.12, 0.38, 0.78];
const T_VERT: [f32; 3] = [0.08, 0.50, 0.20];
const T_ORANGE: [f32; 3] = [0.82, 0.40, 0.04];
const T_ROUGE: [f32; 3] = [0.78, 0.12, 0.08];
const T_GRIS: [f32; 3] = [0.36, 0.38, 0.43];

fn ec(x: f32, y: f32, txt: &'static str) -> Etiq {
    Etiq { p: v(x, y), txt, ali: Ali::C, col: T_TXT }
}
fn eg(x: f32, y: f32, txt: &'static str) -> Etiq {
    Etiq { p: v(x, y), txt, ali: Ali::G, col: T_TXT }
}
fn ed(x: f32, y: f32, txt: &'static str) -> Etiq {
    Etiq { p: v(x, y), txt, ali: Ali::D, col: T_TXT }
}
fn ep(p: Vec2, ali: Ali, txt: &'static str) -> Etiq {
    Etiq { p, txt, ali, col: T_TXT }
}

/// Les mots à poser sur l'illustration.
pub(super) fn etiquettes(a: Anim) -> Vec<Etiq> {
    use Anim::*;
    match a {
        Portance => vec![
            ec(75.0, 72.0, "VENT RELATIF"),
            eg(392.0, 30.0, "PORTANCE"),
            ec(410.0, 402.0, "AU-DELÀ DE L'INCIDENCE CRITIQUE : DÉCROCHAGE (ROUGE)"),
        ],
        Axes => vec![
            ec(123.0, 40.0, "TANGAGE"),
            ec(410.0, 40.0, "ROULIS"),
            ec(681.0, 40.0, "LACET"),
            ec(123.0, 395.0, "vue de côté"),
            ec(410.0, 395.0, "vue de l'arrière"),
            ec(681.0, 395.0, "vue de dessus"),
        ],
        Virage => vec![
            eg(600.0, 40.0, "PORTANCE").couleur(T_BLEU),
            eg(600.0, 66.0, "PART VERTICALE").couleur(T_VERT),
            eg(600.0, 92.0, "PART HORIZONTALE").couleur(T_ORANGE),
            eg(600.0, 118.0, "POIDS").couleur(T_GRIS),
            ec(574.0, 395.0, "TRAJECTOIRE VUE DE DESSUS"),
        ],
        Circuit => vec![
            eg(555.0, 214.0, "PISTE"),
            ed(232.0, 210.0, "VENT ARRIÈRE"),
            ec(385.0, 390.0, "ÉTAPE DE BASE"),
            ec(385.0, 30.0, "VENT TRAVERSIER"),
            eg(555.0, 340.0, "FINALE"),
            eg(555.0, 90.0, "MONTÉE"),
            eg(98.0, 84.0, "VENT"),
        ],
        Avion(vue, partie) => lab_avion(vue, partie),
        StructureAile => vec![
            ec(230.0, 82.0, "LONGERON"),
            ec(410.0, 82.0, "NERVURE"),
            ec(620.0, 82.0, "REVÊTEMENT"),
            ec(410.0, 358.0, "ENVERGURE"),
            ec(40.0, 104.0, "CORDE"),
        ],
        Trains => vec![
            ec(206.0, 395.0, "TRAIN TRICYCLE"),
            ec(640.0, 395.0, "TRAIN CLASSIQUE"),
            ec(330.0, 326.0, "ROUE AVANT"),
            ec(500.0, 354.0, "ROULETTE DE QUEUE"),
        ],
        Roue => vec![
            ec(270.0, 26.0, "AMORTISSEUR"),
            ec(110.0, 188.0, "PNEU"),
            eg(405.0, 200.0, "ÉTRIER DE FREIN"),
            eg(405.0, 300.0, "DISQUE DE FREIN"),
            ec(690.0, 135.0, "FREIN : HAUT DE LA PÉDALE"),
            ec(620.0, 398.0, "PALONNIER"),
        ],
        Cockpit => vec![
            ec(410.0, 42.0, "TABLEAU DE BORD"),
            ec(200.0, 292.0, "MANCHE (VOLANT)"),
            ec(410.0, 285.0, "MANETTE DES GAZ"),
            ec(400.0, 358.0, "PALONNIERS"),
        ],
        Manche(Axe::Tangage) => vec![
            ec(130.0, 98.0, "TIRER"),
            ec(290.0, 98.0, "POUSSER"),
            ec(210.0, 360.0, "MANCHE (vu de côté)"),
            ec(615.0, 50.0, "LE NEZ MONTE OU DESCEND"),
            ec(615.0, 380.0, "PROFONDEUR BRAQUÉE"),
        ],
        Manche(Axe::Roulis) => vec![
            ec(210.0, 335.0, "VOLANT TOURNÉ À DROITE / À GAUCHE"),
            ec(615.0, 50.0, "L'AVION S'INCLINE"),
            ec(615.0, 360.0, "AILERONS EN SENS OPPOSÉS"),
        ],
        Manche(Axe::Lacet) => vec![
            ec(145.0, 330.0, "PIED GAUCHE"),
            ec(275.0, 330.0, "PIED DROIT"),
            ec(210.0, 150.0, "PALONNIER (vu de dessus)"),
            ec(615.0, 45.0, "LE NEZ PART À GAUCHE / À DROITE"),
            ec(615.0, 385.0, "DIRECTION BRAQUÉE"),
        ],
        GouverneForce => vec![
            ec(250.0, 150.0, "CENTRE DE GRAVITÉ"),
            ec(415.0, 275.0, "BRAS DE LEVIER"),
            ec(640.0, 320.0, "FORCE SUR LA QUEUE"),
            ec(720.0, 150.0, "GOUVERNE BRAQUÉE"),
            ec(105.0, 110.0, "LE NEZ MONTE"),
        ],
        Volets => vec![
            ec(55.0, 120.0, "VENT RELATIF"),
            eg(285.0, 60.0, "PORTANCE").couleur(T_VERT),
            ec(560.0, 244.0, "TRAÎNÉE").couleur(T_ROUGE),
            ec(500.0, 305.0, "VOLET"),
            ec(410.0, 395.0, "VOLET SORTI : PLUS DE PORTANCE ET PLUS DE TRAÎNÉE"),
        ],
        Trim => vec![
            ec(170.0, 82.0, "VOLANT DE TRIM"),
            eg(232.0, 140.0, "EN AVANT : NEZ BAS"),
            eg(232.0, 262.0, "EN ARRIÈRE : NEZ HAUT"),
            ec(520.0, 150.0, "EMPENNAGE"),
            ec(665.0, 140.0, "PROFONDEUR"),
            ec(690.0, 240.0, "TAB DE TRIM"),
            ec(600.0, 345.0, "LE TAB RETIENT LA GOUVERNE : PLUS D'EFFORT"),
        ],
        LacetInverse => vec![
            ec(200.0, 320.0, "AILE QUI MONTE : PLUS DE TRAÎNÉE").couleur(T_ROUGE),
            ec(410.0, 30.0, "LE NEZ PART DU MAUVAIS CÔTÉ").couleur(T_BLEU),
            ec(660.0, 40.0, "VIRAGE VOULU : À DROITE").couleur(T_VERT),
            ec(610.0, 385.0, "CORRECTION : UN PEU DE PIED À DROITE"),
        ],
        AileFlexion => vec![
            ec(410.0, 40.0, "LA PORTANCE CHARGE TOUTE L'AILE").couleur(T_VERT),
            eg(426.0, 330.0, "POIDS"),
            ec(410.0, 398.0, "L'AILE FLÉCHIT SOUS LA CHARGE"),
        ],
        FacteurCharge => vec![
            ec(220.0, 395.0, "PALIER : n = 1"),
            ec(610.0, 395.0, "VIRAGE À 60° : n = 2"),
            eg(232.0, 150.0, "PORTANCE").couleur(T_BLEU),
            eg(232.0, 345.0, "POIDS").couleur(T_GRIS),
            ed(760.0, 138.0, "PORTANCE × 2").couleur(T_BLEU),
            eg(622.0, 345.0, "POIDS").couleur(T_GRIS),
        ],
        Categories => vec![
            ed(122.0, 318.0, "1 g"),
            ed(122.0, 234.0, "3 g"),
            ed(122.0, 150.0, "5 g"),
            ed(122.0, 66.0, "7 g"),
            ec(250.0, 184.0, "+3,8 g"),
            ec(430.0, 159.0, "+4,4 g"),
            ec(610.0, 92.0, "+6 g"),
            ec(250.0, 385.0, "NORMALE"),
            ec(430.0, 385.0, "UTILITAIRE"),
            ec(610.0, 385.0, "VOLTIGE"),
        ],
        Elastique => vec![
            ec(120.0, 26.0, "CHARGE"),
            ed(760.0, 392.0, "DÉFORMATION"),
            ec(240.0, 300.0, "ÉLASTIQUE : TOUT REVIENT").couleur(T_VERT),
            ec(530.0, 215.0, "DÉFORMATION PERMANENTE").couleur(T_ORANGE),
            ec(660.0, 70.0, "RUPTURE").couleur(T_ROUGE),
            eg(130.0, 156.0, "CHARGE LIMITE"),
            eg(130.0, 86.0, "CHARGE DE RUPTURE"),
            eg(730.0, 135.0, "MARGE").couleur(T_BLEU),
        ],
        DomaineVol(va) => {
            let mut e = vec![
                eg(108.0, 30.0, "n (g)"),
                ed(790.0, 288.0, "VITESSE"),
                ed(92.0, 80.0, "+3,8 g"),
                ed(92.0, 220.0, "1 g"),
                ed(92.0, 346.0, "−1,5 g"),
                ec(412.0, 392.0, "VA").couleur(if va { T_ORANGE } else { T_TXT }),
                ec(700.0, 392.0, "VNE").couleur(T_ROUGE),
                ec(560.0, 175.0, "DOMAINE DE VOL"),
                ec(230.0, 120.0, "ZONE DE DÉCROCHAGE"),
            ];
            if va {
                e.push(ec(560.0, 228.0, "SOUS VA : L'AVION DÉCROCHE AVANT DE CASSER").couleur(T_ORANGE));
            }
            e
        }
        Fatigue => vec![
            ec(410.0, 40.0, "CYCLES DE CHARGE : CHAQUE VOL, CHAQUE RAFALE").couleur(T_BLEU),
            ec(410.0, 402.0, "FISSURE DE FATIGUE : ON LA CHERCHE AUX VISITES").couleur(T_ROUGE),
        ],
        ProfilVol => vec![
            ec(90.0, 362.0, "ROULAGE : CHOCS"),
            ed(205.0, 215.0, "MONTÉE"),
            ec(430.0, 82.0, "TURBULENCE : PICS DE n"),
            eg(660.0, 215.0, "DESCENTE"),
            ec(700.0, 362.0, "ATTERRISSAGE : CONTACT"),
        ],
        QuatreForces => vec![
            eg(487.0, 40.0, "PORTANCE").couleur(T_BLEU),
            eg(487.0, 345.0, "POIDS").couleur(T_GRIS),
            ec(712.0, 196.0, "TRACTION").couleur(T_VERT),
            ec(170.0, 180.0, "TRAÎNÉE").couleur(T_ROUGE),
        ],
        Profil => vec![
            ed(198.0, 162.0, "BORD D'ATTAQUE"),
            eg(662.0, 268.0, "BORD DE FUITE"),
            ec(400.0, 128.0, "EXTRADOS (dessus)"),
            ec(420.0, 302.0, "INTRADOS (dessous)"),
            ec(600.0, 212.0, "CORDE"),
            ec(90.0, 120.0, "VENT RELATIF").couleur(T_BLEU),
            eg(362.0, 172.0, "INCIDENCE").couleur(T_ORANGE),
        ],
        Pression => vec![
            ec(410.0, 40.0, "AIR RAPIDE DESSUS : PRESSION BASSE (−)").couleur(T_BLEU),
            ec(410.0, 398.0, "AIR PLUS LENT DESSOUS : PRESSION PLUS HAUTE (+)").couleur(T_ROUGE),
            eg(422.0, 75.0, "PORTANCE").couleur(T_VERT),
        ],
        Resultante(false) => vec![
            eg(410.0, 46.0, "RÉSULTANTE AÉRODYNAMIQUE").couleur(T_BLEU),
            ec(690.0, 338.0, "AIR DÉVIÉ VERS LE BAS"),
            ec(80.0, 140.0, "VENT RELATIF"),
        ],
        Resultante(true) => vec![
            eg(410.0, 46.0, "RÉSULTANTE").couleur(T_BLEU),
            ed(330.0, 52.0, "PORTANCE").couleur(T_VERT),
            eg(405.0, 184.0, "TRAÎNÉE").couleur(T_ROUGE),
            ec(80.0, 140.0, "VENT RELATIF"),
        ],
        Tourbillons => vec![
            ec(236.0, 105.0, "TOURBILLON"),
            ec(584.0, 105.0, "TOURBILLON"),
            ec(410.0, 115.0, "DÉPRESSION (−)").couleur(T_BLEU),
            ec(410.0, 275.0, "SURPRESSION (+)").couleur(T_ROUGE),
            ec(410.0, 385.0, "L'AIR CONTOURNE LE BOUT D'AILE : TRAÎNÉE INDUITE"),
        ],
        EffetSol => vec![
            ec(410.0, 30.0, "MOINS DE TRAÎNÉE INDUITE : L'AVION FLOTTE"),
            ec(210.0, 395.0, "EN ALTITUDE : TOURBILLONS LIBRES"),
            ec(610.0, 395.0, "PRÈS DU SOL : TOURBILLONS GÊNÉS"),
            ed(750.0, 250.0, "MOINS D'UNE ENVERGURE"),
        ],
        Sillage => vec![
            ec(640.0, 50.0, "GROS AVION LOURD ET LENT"),
            ec(360.0, 335.0, "SES TOURBILLONS DESCENDENT DERRIÈRE LUI").couleur(T_BLEU),
            ec(170.0, 30.0, "RESTER AU-DESSUS, OU ATTENDRE").couleur(T_VERT),
        ],
        Tableau(_) => vec![
            ec(230.0, 204.0, "ANÉMOMÈTRE"),
            ec(410.0, 204.0, "HORIZON"),
            ec(590.0, 204.0, "ALTIMÈTRE"),
            ec(230.0, 376.0, "VIRAGE / BILLE"),
            ec(410.0, 376.0, "CONSERVATEUR DE CAP"),
            ec(590.0, 376.0, "VARIOMÈTRE"),
            ec(745.0, 188.0, "COMPAS"),
        ],
        PitotStatique => vec![
            ec(250.0, 60.0, "TUBE PITOT : PRESSION TOTALE").couleur(T_BLEU),
            ec(220.0, 372.0, "PRISE STATIQUE : AIR AU REPOS").couleur(T_VERT),
            eg(592.0, 110.0, "ANÉMOMÈTRE"),
            eg(592.0, 220.0, "ALTIMÈTRE"),
            eg(592.0, 330.0, "VARIOMÈTRE"),
        ],
        Instrument(i) => lab_instrument(i),
        Calages => vec![
            eg(308.0, 190.0, "QFE : HAUTEUR").couleur(T_BLEU),
            eg(428.0, 225.0, "QNH : ALTITUDE").couleur(T_VERT),
            eg(548.0, 255.0, "1013 : NIVEAU DE VOL").couleur(T_ORANGE),
            ec(90.0, 340.0, "MER (niveau 0)"),
            ec(690.0, 282.0, "AÉRODROME"),
            ed(810.0, 380.0, "SURFACE 1013 hPa").couleur(T_ORANGE),
        ],
        Gyro => vec![
            ec(330.0, 26.0, "SON AXE RESTE FIXE DANS L'ESPACE").couleur(T_ROUGE),
            eg(520.0, 200.0, "ROTOR QUI TOURNE TRÈS VITE"),
            eg(520.0, 330.0, "LE BOÎTIER (L'AVION) BOUGE AUTOUR"),
        ],
        Efis => vec![
            ec(167.0, 345.0, "VITESSE"),
            ec(652.0, 345.0, "ALTITUDE"),
            ec(410.0, 62.0, "ASSIETTE (HORIZON)"),
            eg(528.0, 372.0, "CAP"),
        ],
        Electrique(f) => {
            let mut e = vec![
                ec(95.0, 34.0, "MOTEUR"),
                ec(225.0, 142.0, "ALTERNATEUR"),
                ec(225.0, 342.0, "BATTERIE"),
                ec(340.0, 152.0, "MASTER"),
                ec(590.0, 168.0, "BARRE DE DISTRIBUTION (BUS)"),
                ed(428.0, 230.0, "DISJONCTEURS"),
                ec(450.0, 350.0, "RADIO"),
                ec(540.0, 370.0, "FEUX"),
                ec(632.0, 350.0, "INSTRUMENTS"),
                ec(726.0, 370.0, "VOLETS"),
                ec(105.0, if f == Elec::Mesure { 368.0 } else { 362.0 }, "AMPÈREMÈTRE"),
            ];
            if f == Elec::Panne {
                e.push(ec(560.0, 396.0, "PANNE : ON DÉLESTE, ON GARDE LE VITAL").couleur(T_ROUGE));
            }
            e
        }
        Moteur4T => vec![
            eg(552.0, 100.0, "1. ADMISSION"),
            eg(552.0, 160.0, "2. COMPRESSION"),
            eg(552.0, 220.0, "3. COMBUSTION-DÉTENTE"),
            eg(552.0, 280.0, "4. ÉCHAPPEMENT"),
            ed(290.0, 190.0, "PISTON"),
            eg(425.0, 400.0, "VILEBREQUIN"),
            ec(380.0, 18.0, "BOUGIE"),
        ],
        Helice => vec![
            ec(220.0, 390.0, "L'HÉLICE TOURNE ET « VISSE » DANS L'AIR"),
            ec(600.0, 62.0, "PETIT PAS : DÉCOLLAGE, MONTÉE"),
            ec(600.0, 384.0, "GRAND PAS : CROISIÈRE"),
        ],
        Carburant(false) => vec![
            ec(206.0, 120.0, "RÉSERVOIR"),
            ec(394.0, 120.0, "RÉSERVOIR"),
            eg(314.0, 172.0, "SÉLECTEUR"),
            eg(314.0, 106.0, "POMPE"),
            eg(314.0, 72.0, "MOTEUR"),
            ec(660.0, 195.0, "JAUGE"),
            ec(660.0, 375.0, "SÉLECTEUR DE RÉSERVOIR"),
        ],
        Carburant(true) => vec![
            ec(355.0, 70.0, "RÉSERVOIR VU EN COUPE"),
            ec(355.0, 200.0, "CARBURANT : AVGAS 100LL (BLEU)"),
            ec(355.0, 264.0, "EAU : PLUS LOURDE, AU FOND").couleur(T_BLEU),
            eg(408.0, 311.0, "PURGE"),
            eg(440.0, 395.0, "ÉPROUVETTE : ON CONTRÔLE"),
        ],
        Allumage => vec![
            ec(115.0, 50.0, "MAGNÉTO 1"),
            ec(115.0, 372.0, "MAGNÉTO 2"),
            ec(425.0, 30.0, "LE MOTEUR TOURNE MÊME SANS BATTERIE"),
            ec(425.0, 398.0, "2 BOUGIES PAR CYLINDRE, 2 MAGNÉTOS INDÉPENDANTES"),
        ],
        Carburateur(givre) => {
            let mut e = vec![ec(120.0, 100.0, "AIR"), ec(620.0, 330.0, "PAPILLON DES GAZ"), ec(750.0, 186.0, "VERS LE MOTEUR")];
            if givre {
                e.push(ec(410.0, 140.0, "GLACE AU COL ET SUR LE PAPILLON").couleur(T_BLEU));
                e.push(ec(410.0, 30.0, "L'AIR SE DÉTEND ET SE REFROIDIT"));
                e.push(eg(170.0, 395.0, "RÉCHAUFFAGE CARBURATEUR").couleur(T_ORANGE));
            } else {
                e.push(ec(410.0, 140.0, "VENTURI (COL)"));
                e.push(eg(470.0, 342.0, "CUVE ET GICLEUR"));
                e.push(eg(560.0, 380.0, "RICHESSE (MIXTURE)").couleur(T_ROUGE));
            }
            e
        }
        Refroidissement => vec![
            ec(200.0, 30.0, "AILETTES : L'AIR REFROIDIT LE CYLINDRE"),
            ec(200.0, 395.0, "CYLINDRE"),
            ec(550.0, 86.0, "MOTEUR"),
            ec(550.0, 400.0, "CARTER (HUILE)"),
            ec(740.0, 384.0, "POMPE"),
            ed(695.0, 238.0, "RADIATEUR D'HUILE"),
        ],
        ParamMoteur => vec![
            ec(410.0, 22.0, "TOUT DANS LE VERT = NORMAL").couleur(T_VERT),
            ec(250.0, 378.0, "COMPTE-TOURS (tr/min)"),
            ec(600.0, 210.0, "PRESSION D'HUILE"),
            ec(600.0, 395.0, "TEMPÉRATURE D'HUILE"),
        ],
        Trajectoires => vec![ed(160.0, 240.0, "MONTÉE"), ec(430.0, 108.0, "PALIER"), eg(690.0, 240.0, "DESCENTE")],
        AssietteIncidence => vec![
            eg(470.0, 40.0, "ASSIETTE : NEZ / HORIZON").couleur(T_ORANGE),
            eg(470.0, 64.0, "TRAJECTOIRE : LE CHEMIN SUIVI").couleur(T_BLEU),
            eg(470.0, 88.0, "INCIDENCE : AILE / VENT RELATIF").couleur(T_VERT),
            eg(60.0, 268.0, "HORIZON"),
        ],
        IncidenceVitesse => vec![
            ec(210.0, 60.0, "MANCHE POUSSÉ : PEU D'INCIDENCE"),
            ec(610.0, 60.0, "MANCHE TIRÉ : FORTE INCIDENCE"),
            ec(210.0, 335.0, "ON VA VITE").couleur(T_BLEU),
            ec(610.0, 335.0, "ON VA LENTEMENT").couleur(T_BLEU),
        ],
        Vol(ph) => vec![
            ec(
                300.0,
                40.0,
                match ph {
                    PhaseVol::Palier => "PALIER : ASSIETTE DE PALIER, PUISSANCE DE CROISIÈRE",
                    PhaseVol::Montee => "MONTÉE : PLEINE PUISSANCE, ASSIETTE À CABRER",
                    PhaseVol::Descente => "DESCENTE : PUISSANCE RÉDUITE, ASSIETTE À PIQUER",
                },
            ),
            ec(580.0, 320.0, "PUISSANCE").couleur(T_ORANGE),
            ec(705.0, 180.0, "ALTIMÈTRE"),
            ec(705.0, 345.0, "VARIOMÈTRE"),
        ],
        Finesse => vec![
            ec(470.0, 40.0, "FINESSE = DISTANCE ÷ HAUTEUR"),
            ec(470.0, 66.0, "À LA VITESSE DE FINESSE MAX, ON VA LE PLUS LOIN"),
            eg(162.0, 240.0, "HAUTEUR").couleur(T_ORANGE),
            ec(435.0, 406.0, "DISTANCE PARCOURUE EN PLANÉ").couleur(T_VERT),
        ],
        VirageDessus => vec![
            ec(410.0, 30.0, "INCLINÉ, L'AVION DÉCRIT UN CERCLE"),
            ec(410.0, 245.0, "CENTRE DU VIRAGE"),
            ec(410.0, 400.0, "INCLINAISON CONSTANTE, BILLE AU CENTRE"),
        ],
        RayonVirage => vec![
            ec(410.0, 30.0, "À MÊME INCLINAISON, LE RAYON GRANDIT AVEC LA VITESSE"),
            ec(340.0, 228.0, "LENT : VIRAGE SERRÉ").couleur(T_ORANGE),
            ec(450.0, 118.0, "RAPIDE : VIRAGE LARGE").couleur(T_BLEU),
            ec(410.0, 395.0, "PLUS D'INCLINAISON = VIRAGE PLUS SERRÉ"),
        ],
        DecrochageVirage => vec![
            eg(122.0, 44.0, "VITESSE DE DÉCROCHAGE"),
            ed(740.0, 385.0, "INCLINAISON"),
            ed(100.0, 330.0, "Vs"),
            ec(350.0, 290.0, "30° : +7 %"),
            ec(470.0, 262.0, "45° : +19 %"),
            ec(590.0, 212.0, "60° : +41 %").couleur(T_ROUGE),
        ],
        Bille3 => vec![
            ec(410.0, 40.0, "TROIS VIRAGES À DROITE"),
            ec(150.0, 318.0, "BILLE AU CENTRE"),
            ec(150.0, 340.0, "SYMÉTRIQUE").couleur(T_VERT),
            ec(410.0, 318.0, "BILLE À L'EXTÉRIEUR"),
            ec(410.0, 340.0, "DÉRAPAGE").couleur(T_ORANGE),
            ec(670.0, 318.0, "BILLE À L'INTÉRIEUR"),
            ec(670.0, 340.0, "GLISSADE").couleur(T_ORANGE),
            ec(410.0, 385.0, "ON CORRIGE AVEC LE PIED DU CÔTÉ DE LA BILLE"),
        ],
        RoulisInduit => vec![
            ec(410.0, 30.0, "PIED À DROITE : LE NEZ PART À DROITE").couleur(T_BLEU),
            ec(230.0, 215.0, "AILE EXTÉRIEURE : PLUS VITE").couleur(T_VERT),
            ec(630.0, 255.0, "AILE INTÉRIEURE : MOINS VITE"),
            ec(410.0, 400.0, "L'AILE EXTÉRIEURE PORTE PLUS : ROULIS INDUIT"),
        ],
        Stabilite => vec![
            ec(205.0, 30.0, "STABILITÉ DE ROUTE (GIROUETTE)"),
            ec(205.0, 395.0, "LA DÉRIVE RAMÈNE LE NEZ FACE AU VENT"),
            ec(615.0, 30.0, "EFFET DIÈDRE : AILES EN V"),
            ec(615.0, 395.0, "L'AVION REVIENT À PLAT"),
        ],
        EffetsMoteur => vec![
            ec(360.0, 28.0, "FORTE PUISSANCE, BASSE VITESSE : LE NEZ PART À GAUCHE").couleur(T_ROUGE),
            eg(420.0, 350.0, "SOUFFLE DE L'HÉLICE SUR LA DÉRIVE"),
            eg(560.0, 200.0, "CORRECTION : PIED À DROITE").couleur(T_BLEU),
        ],
        Decollage => vec![
            ec(170.0, 365.0, "ROULEMENT : PLEIN GAZ, AXE AU PIED"),
            ec(440.0, 365.0, "ROTATION À Vr"),
            ec(640.0, 120.0, "MONTÉE À LA VITESSE DE SÉCURITÉ"),
        ],
        PisteDessus(ScenePiste::Alignement) => vec![
            ec(410.0, 362.0, "04"),
            eg(470.0, 300.0, "ALIGNÉ SUR L'AXE"),
            eg(470.0, 80.0, "PISTE LIBRE ? ON VÉRIFIE"),
            ec(650.0, 290.0, "CAP AU COMPAS : PISTE 04"),
        ],
        PisteDessus(ScenePiste::Axe) => vec![
            eg(470.0, 40.0, "REGARD LOIN SUR L'AXE"),
            eg(470.0, 205.0, "EFFETS MOTEUR : NEZ À GAUCHE").couleur(T_ORANGE),
            eg(470.0, 300.0, "CORRECTION : PIED À DROITE").couleur(T_BLEU),
        ],
        PisteDessus(ScenePiste::VentTravers) => vec![
            ec(145.0, 90.0, "VENT DE TRAVERS").couleur(T_BLEU),
            eg(470.0, 370.0, "CRABE : LE NEZ DANS LE VENT"),
            eg(470.0, 270.0, "DÉCRABE : ALIGNÉ AVANT LE POSER"),
        ],
        DistanceDecollage => vec![
            ed(190.0, 60.0, "RÉFÉRENCE"),
            ed(190.0, 115.0, "AVION LOURD"),
            ed(190.0, 170.0, "CHAUD ET EN ALTITUDE"),
            ed(190.0, 225.0, "PISTE EN HERBE"),
            ed(190.0, 280.0, "VENT ARRIÈRE"),
            ed(190.0, 335.0, "VENT DE FACE").couleur(T_VERT),
            ec(480.0, 395.0, "DISTANCE DE DÉCOLLAGE (exemple) : ON LA CALCULE AVANT"),
        ],
        Approche => vec![
            ec(330.0, 200.0, "PLAN D'APPROCHE STABLE (≈ 3°, 5 %)").couleur(T_BLEU),
            ec(520.0, 362.0, "≈ 3°"),
            ec(670.0, 406.0, "POINT D'ABOUTISSEMENT").couleur(T_ORANGE),
            ec(200.0, 406.0, "pente exagérée sur le dessin").couleur(T_GRIS),
        ],
        PlanCorrection => vec![
            ec(410.0, 30.0, "ASSIETTE → VITESSE · PUISSANCE → PLAN"),
            ec(250.0, 140.0, "TROP HAUT : RÉDUIRE").couleur(T_ORANGE),
            ec(400.0, 245.0, "SUR LE PLAN").couleur(T_BLEU),
            eg(530.0, 362.0, "TROP BAS : PUISSANCE").couleur(T_VERT),
        ],
        Arrondi => vec![
            ec(220.0, 170.0, "FINALE"),
            ec(520.0, 248.0, "ARRONDI : ON CASSE LA DESCENTE"),
            ec(600.0, 406.0, "POSER EN DOUCEUR, NEZ HAUT"),
        ],
        RemiseGaz => vec![
            ec(230.0, 180.0, "APPROCHE NON STABILISÉE"),
            ec(430.0, 330.0, "PLEINE PUISSANCE"),
            ec(640.0, 80.0, "REMISE DE GAZ : ON REMONTE").couleur(T_VERT),
            ec(600.0, 375.0, "PRÈS DU SOL, LE VENT FAIBLIT").couleur(T_GRIS),
        ],
        Aerodrome => vec![
            ec(410.0, 118.0, "PISTE"),
            ec(230.0, 262.0, "VOIE DE CIRCULATION"),
            ec(590.0, 368.0, "AIRE DE STATIONNEMENT"),
            ec(727.0, 252.0, "TOUR"),
            ec(360.0, 360.0, "HANGAR"),
            ec(125.0, 352.0, "MANCHE À AIR"),
        ],
        Tour => vec![
            ec(205.0, 375.0, "CONTRÔLÉ : LA TOUR DONNE DES CLAIRANCES"),
            ec(615.0, 375.0, "NON CONTRÔLÉ : CHACUN S'ANNONCE"),
        ],
        PisteQfu => vec![
            ec(269.0, 362.0, "04"),
            ec(491.0, 98.0, "22"),
            ec(740.0, 62.0, "N"),
            ec(650.0, 360.0, "MANCHE À AIR : VENT DU 040"),
            eg(450.0, 250.0, "QFU 04 : ON ATTERRIT FACE AU VENT").couleur(T_BLEU),
        ],
        Integration => vec![
            ec(150.0, 60.0, "ARRIVÉE").couleur(T_ORANGE),
            ed(236.0, 300.0, "VENT ARRIÈRE"),
            eg(555.0, 214.0, "PISTE"),
            ec(385.0, 340.0, "UN AUTRE AVION EN BASE"),
            ec(385.0, 395.0, "ON ÉCOUTE, ON ANNONCE, ON S'INSÈRE SANS COUPER"),
        ],
        Papi => vec![
            eg(470.0, 100.0, "4 BLANCS : TROP HAUT"),
            eg(470.0, 210.0, "2 BLANCS + 2 ROUGES : SUR LE PLAN").couleur(T_VERT),
            eg(470.0, 320.0, "4 ROUGES : TROP BAS").couleur(T_ROUGE),
            ec(125.0, 404.0, "PISTE"),
        ],
        CarteVac => vec![
            ec(155.0, 105.0, "FRÉQUENCES, ALTITUDE"),
            ec(470.0, 252.0, "PISTE"),
            ec(470.0, 116.0, "CIRCUIT").couleur(T_BLEU),
            eg(484.0, 60.0, "POINT N"),
            eg(484.0, 350.0, "POINT S"),
            eg(174.0, 210.0, "POINT W"),
            ec(680.0, 330.0, "OBSTACLE").couleur(T_ROUGE),
            ec(410.0, 392.0, "CARTE VAC : ON L'ÉTUDIE AVANT LE VOL"),
        ],
        Espaces => vec![
            ec(410.0, 40.0, "PLUS HAUT : ESPACES PLUS CONTRÔLÉS"),
            ec(410.0, 100.0, "CLASSE E"),
            ec(410.0, 180.0, "TMA"),
            ec(410.0, 320.0, "CTR"),
            ec(90.0, 230.0, "CLASSE G"),
            ec(730.0, 230.0, "CLASSE G"),
            ec(410.0, 404.0, "DÉCOUPAGE SIMPLIFIÉ : CHAQUE PAYS PUBLIE LE SIEN").couleur(T_GRIS),
        ],
        Vmc => vec![
            eg(392.0, 165.0, "300 m (1 000 ft) SOUS LES NUAGES"),
            ec(555.0, 262.0, "1 500 m DES NUAGES"),
            ec(380.0, 300.0, "MINIMA VMC (espaces B à E)"),
            ec(380.0, 400.0, "VISIBILITÉ ≥ 5 km (sous le FL100)"),
        ],
        Services => vec![
            ec(150.0, 345.0, "CONTRÔLE"),
            ec(150.0, 368.0, "sépare, donne des clairances"),
            ec(410.0, 345.0, "INFORMATION"),
            ec(410.0, 368.0, "renseigne : trafic, météo"),
            ec(680.0, 345.0, "ALERTE"),
            ec(680.0, 368.0, "prévient les secours"),
        ],
        Survol => vec![
            eg(200.0, 165.0, "PLUS HAUT AU-DESSUS DES VILLES").couleur(T_ORANGE),
            ed(608.0, 300.0, "HAUTEUR MINIMALE AILLEURS").couleur(T_BLEU),
            ec(410.0, 400.0, "TOUJOURS POUVOIR SE POSER SANS DANGER POUR LES GENS"),
        ],
        Priorites => vec![
            ec(410.0, 30.0, "DE FACE : CHACUN DÉGAGE PAR SA DROITE"),
            ec(410.0, 395.0, "VOIR ET ÉVITER : ON REGARDE DEHORS EN PERMANENCE"),
        ],
        // --- Phase 3 : navigation. ---
        CarteVfr(echelle) => {
            let mut e = vec![
                ec(690.0, 120.0, "RELIEF"),
                ec(130.0, 290.0, "FLEUVE").couleur(T_BLEU),
                eg(200.0, 110.0, "ROUTE").couleur(T_ROUGE),
                eg(20.0, 185.0, "FRONTIÈRE"),
                ec(560.0, 300.0, "VILLE"),
                ec(470.0, 148.0, "AÉRODROME").couleur(T_BLEU),
                ec(470.0, 22.0, "LIMITE DE ZONE CONTRÔLÉE").couleur(T_BLEU),
                ec(740.0, 318.0, "OBSTACLE"),
            ];
            if echelle {
                e.push(ec(210.0, 395.0, "ÉCHELLE 1/500 000 : 1 cm = 5 km"));
            }
            e
        }
        Globe => vec![
            ec(300.0, 22.0, "MÉRIDIEN D'ORIGINE : LONGITUDE 0°").couleur(T_VERT),
            eg(480.0, 200.0, "ÉQUATEUR : LATITUDE 0°").couleur(T_ROUGE),
            eg(490.0, 90.0, "LATITUDE : ANGLE AU NORD OU AU SUD").couleur(T_ORANGE),
            eg(490.0, 130.0, "LONGITUDE : ANGLE À L'EST OU À L'OUEST").couleur(T_BLEU),
            eg(490.0, 260.0, "CE POINT : 45° N · 30° E"),
        ],
        Declinaison => vec![
            ec(280.0, 40.0, "NORD VRAI"),
            eg(340.0, 75.0, "NORD MAGNÉTIQUE").couleur(T_ROUGE),
            eg(320.0, 160.0, "DÉCLINAISON").couleur(T_ORANGE),
            ec(280.0, 365.0, "LE COMPAS MONTRE LE NORD MAGNÉTIQUE"),
            ec(625.0, 45.0, "SUR LA CARTE : NORD VRAI (MÉRIDIENS)"),
            eg(585.0, 300.0, "ROUTE VRAIE 045°").couleur(T_BLEU),
            ec(625.0, 395.0, "ON CORRIGE DE LA DÉCLINAISON POUR LE COMPAS"),
        ],
        Distances => vec![
            eg(130.0, 210.0, "1′ DE LATITUDE = 1 NM").couleur(T_ORANGE),
            ec(300.0, 345.0, "DÉPART"),
            ec(620.0, 135.0, "ARRIVÉE"),
            eg(490.0, 120.0, "COMPAS À POINTES"),
            ec(470.0, 380.0, "ON REPORTE L'ÉCART SUR L'ÉCHELLE DES LATITUDES"),
        ],
        Utc => vec![
            ec(180.0, 300.0, "12:00 UTC"),
            ec(440.0, 300.0, "13:00 À BRAZZAVILLE (UTC+1)"),
            ec(690.0, 320.0, "COUCHER DU SOLEIL").couleur(T_ORANGE),
            ec(690.0, 345.0, "fin du vol VFR de jour"),
            ec(310.0, 395.0, "EN AVIATION, ON PARLE EN HEURE UTC"),
        ],
        DeriveVent => vec![
            ec(95.0, 70.0, "VENT"),
            eg(392.0, 40.0, "ROUTE : CE QU'ON SUIT AU SOL").couleur(T_BLEU),
            ed(320.0, 70.0, "CAP : OÙ POINTE LE NEZ").couleur(T_ORANGE),
            ed(350.0, 120.0, "DÉRIVE").couleur(T_VERT),
            eg(450.0, 300.0, "LE NEZ VISE UN PEU CONTRE LE VENT"),
        ],
        Vitesses => vec![
            eg(360.0, 100.0, "VITESSE INDIQUÉE (Vi) : LUE À L'ANÉMOMÈTRE"),
            eg(410.0, 210.0, "VITESSE PROPRE (Vp) : PAR RAPPORT À L'AIR").couleur(T_BLEU),
            eg(460.0, 320.0, "VITESSE SOL (Vs) : PAR RAPPORT AU SOL").couleur(T_VERT),
            ec(410.0, 395.0, "EN ALTITUDE, L'AIR EST MOINS DENSE : Vp > Vi"),
        ],
        EffetVent => vec![
            ec(140.0, 380.0, "VENT DE FACE : Vs PLUS FAIBLE"),
            ec(410.0, 380.0, "VENT ARRIÈRE : Vs PLUS GRANDE"),
            ec(680.0, 380.0, "VENT DE TRAVERS : DÉRIVE"),
        ],
        TriangleVitesses => vec![
            ed(150.0, 190.0, "CAP · Vp").couleur(T_ORANGE),
            ec(155.0, 28.0, "VENT"),
            eg(215.0, 190.0, "ROUTE · Vs").couleur(T_VERT),
            eg(210.0, 240.0, "DÉRIVE").couleur(T_VERT),
            ec(600.0, 340.0, "CALCULATEUR DE NAVIGATION"),
            ec(600.0, 365.0, "(ou calcul mental)").couleur(T_GRIS),
        ],
        Outils => vec![
            ec(110.0, 190.0, "MONTRE"),
            ec(370.0, 135.0, "RÈGLE GRADUÉE"),
            ec(660.0, 172.0, "RAPPORTEUR"),
            ec(170.0, 400.0, "CALCULATEUR"),
            ec(450.0, 205.0, "LOG DE NAVIGATION"),
            ec(695.0, 225.0, "GPS (EN SECOURS)"),
        ],
        Cheminement => vec![
            eg(560.0, 70.0, "FLEUVE : REPÈRE CONTINU").couleur(T_BLEU),
            eg(20.0, 235.0, "AUTRE REPÈRE LINÉAIRE"),
            ec(520.0, 275.0, "VILLE"),
            ec(410.0, 405.0, "ON SUIT UN REPÈRE QU'ON NE PEUT PAS PERDRE"),
        ],
        Estime => vec![
            ec(120.0, 395.0, "DÉPART"),
            ec(700.0, 55.0, "ARRIVÉE"),
            eg(230.0, 260.0, "CAP ET VITESSE TENUS").couleur(T_BLEU),
            eg(580.0, 220.0, "LAC ATTENDU À L'HEURE PRÉVUE").couleur(T_VERT),
            ed(805.0, 400.0, "LE CHRONO CONTRÔLE CHAQUE PASSAGE"),
        ],
        Reperes => vec![
            ec(410.0, 30.0, "UN BON REPÈRE EST UNIQUE ET VISIBLE DE LOIN"),
            ec(300.0, 140.0, "CONFLUENT : BON REPÈRE").couleur(T_VERT),
            eg(670.0, 214.0, "CROISEMENT").couleur(T_VERT),
            ec(465.0, 395.0, "VILLAGES QUI SE RESSEMBLENT : MAUVAIS REPÈRE").couleur(T_ROUGE),
        ],
        AltSecurite => vec![
            eg(20.0, 75.0, "ALTITUDE MINIMALE DE SÉCURITÉ").couleur(T_ORANGE),
            eg(612.0, 133.0, "MARGE").couleur(T_ORANGE),
            eg(535.0, 195.0, "OBSTACLE LE PLUS HAUT").couleur(T_ROUGE),
            ec(200.0, 395.0, "RELIEF"),
        ],
        DemiTour => vec![
            ec(440.0, 100.0, "MAUVAIS TEMPS : PLAFOND BAS, PLUIE").couleur([1.0, 1.0, 1.0]),
            eg(500.0, 330.0, "DEMI-TOUR AVANT D'Y ENTRER").couleur(T_BLEU),
            ec(410.0, 400.0, "DÉCIDER TÔT, GARDER UNE PORTE DE SORTIE"),
        ],
        Vor => vec![
            ec(280.0, 250.0, "STATION VOR").couleur(T_BLEU),
            eg(375.0, 175.0, "RADIALE 060").couleur(T_ORANGE),
            ec(640.0, 345.0, "AIGUILLE CENTRÉE :"),
            ec(640.0, 370.0, "ON EST SUR LA RADIALE CHOISIE"),
            ec(280.0, 405.0, "360 RADIALES, COMME LES RAYONS D'UNE ROUE").couleur(T_GRIS),
        ],
        Dme => vec![
            eg(560.0, 120.0, "RADIALE + DISTANCE = POSITION"),
            ec(685.0, 272.0, "AFFICHEUR DME"),
            ec(685.0, 330.0, "12.0 NM").couleur([0.95, 0.75, 0.20]),
            ec(300.0, 410.0, "CERCLES : MÊME DISTANCE DE LA STATION").couleur(T_BLEU),
        ],
        Adf => vec![
            ec(120.0, 400.0, "BALISE NDB").couleur(T_BLEU),
            eg(450.0, 150.0, "L'AVION"),
            ec(680.0, 132.0, "RADIOCOMPAS (ADF)"),
            ec(680.0, 400.0, "L'AIGUILLE MONTRE LA BALISE").couleur(T_ORANGE),
        ],
        Gps => vec![
            ec(410.0, 22.0, "SATELLITES (AU MOINS 4)"),
            ec(410.0, 345.0, "LE RÉCEPTEUR CALCULE SA POSITION"),
            ec(125.0, 405.0, "LA CARTE RESTE À BORD").couleur(T_GRIS),
            ed(805.0, 405.0, "GPS : UNE AIDE, PAS LE SEUL MOYEN"),
        ],
        Transpondeur => vec![
            ec(120.0, 405.0, "RADAR SOL"),
            eg(430.0, 150.0, "L'AVION RÉPOND AU RADAR").couleur(T_ORANGE),
            ec(645.0, 230.0, "TRANSPONDEUR : CODE AFFICHÉ"),
            ec(635.0, 290.0, "7000").couleur([0.95, 0.75, 0.20]),
            ec(645.0, 360.0, "7500 · 7600 · 7700 : CODES D'URGENCE").couleur(T_ROUGE),
        ],
        Ils => vec![
            ec(170.0, 230.0, "PLAN DE DESCENTE (3°)").couleur(T_ORANGE),
            ec(360.0, 400.0, "PISTE"),
            ec(640.0, 78.0, "INDICATEUR ILS"),
            ec(640.0, 352.0, "AIGUILLE VERTICALE : AXE DE PISTE").couleur(T_BLEU),
            ec(640.0, 378.0, "AIGUILLE HORIZONTALE : PLAN").couleur(T_ORANGE),
        ],
        // --- Phase 3 : météo. ---
        Atmosphere => vec![
            ec(410.0, 60.0, "STRATOSPHÈRE : AIR SEC, TRÈS FROID").couleur([1.0, 1.0, 1.0]),
            eg(20.0, 132.0, "TROPOPAUSE (≈ 11 km)").couleur([1.0, 1.0, 1.0]),
            ec(410.0, 190.0, "TROPOSPHÈRE : NUAGES, PLUIE, VENT… ET NOS VOLS"),
        ],
        Densite => vec![
            ec(220.0, 40.0, "AIR FROID : DENSE").couleur(T_BLEU),
            ec(600.0, 40.0, "AIR CHAUD : MOINS DENSE").couleur(T_ROUGE),
            ec(410.0, 360.0, "AIR MOINS DENSE : MOINS DE PORTANCE ET DE PUISSANCE"),
            ec(410.0, 390.0, "(chaleur, altitude : décollage plus long)").couleur(T_GRIS),
        ],
        Isa => vec![
            eg(128.0, 25.0, "ALTITUDE"),
            ec(760.0, 400.0, "TEMPÉRATURE"),
            ec(600.0, 25.0, "0 °C").couleur(T_GRIS),
            ed(705.0, 365.0, "15 °C ET 1013 hPa AU NIVEAU DE LA MER").couleur(T_ROUGE),
            eg(450.0, 215.0, "−2 °C PAR 1 000 ft").couleur(T_ROUGE),
            eg(160.0, 55.0, "TROPOPAUSE : −56,5 °C"),
        ],
        Isobares => vec![
            ec(250.0, 205.0, "DÉPRESSION").couleur(T_ROUGE),
            ec(620.0, 190.0, "ANTICYCLONE").couleur(T_BLEU),
            ec(410.0, 400.0, "ISOBARES : LIGNES D'ÉGALE PRESSION").couleur(T_GRIS),
        ],
        VentIsobares => vec![
            ec(250.0, 205.0, "DÉPRESSION").couleur(T_ROUGE),
            ec(620.0, 190.0, "ANTICYCLONE").couleur(T_BLEU),
            ec(250.0, 365.0, "IL TOURNE AUTOUR DE LA DÉPRESSION").couleur(T_BLEU),
            ec(410.0, 400.0, "LE VENT VA DES HAUTES VERS LES BASSES PRESSIONS"),
        ],
        VentSurface => vec![
            eg(205.0, 100.0, "EN ALTITUDE : VENT PLUS FORT").couleur(T_BLEU),
            eg(450.0, 290.0, "PRÈS DU SOL : FREINÉ, TURBULENT").couleur(T_ORANGE),
            ec(650.0, 400.0, "RAFALES : LA MANCHE À AIR S'AGITE"),
        ],
        Humidite => vec![
            ec(195.0, 40.0, "AIR CHAUD : BEAUCOUP DE VAPEUR").couleur(T_ROUGE),
            ec(625.0, 40.0, "AIR REFROIDI : SATURÉ").couleur(T_BLEU),
            ec(410.0, 160.0, "ON REFROIDIT"),
            ec(625.0, 320.0, "LA VAPEUR EN TROP SE CONDENSE").couleur(T_BLEU),
            ec(410.0, 390.0, "PLUS L'AIR EST CHAUD, PLUS IL CONTIENT DE VAPEUR"),
        ],
        FormationNuage => vec![
            ec(410.0, 40.0, "CUMULUS"),
            eg(20.0, 152.0, "NIVEAU DE CONDENSATION : BASE DU NUAGE").couleur(T_BLEU),
            eg(490.0, 280.0, "LA BULLE MONTE ET SE REFROIDIT"),
            ec(410.0, 400.0, "LE SOL CHAUFFÉ PAR LE SOLEIL CHAUFFE L'AIR").couleur([1.0, 1.0, 1.0]),
        ],
        Soulevement => vec![
            ec(410.0, 25.0, "L'AIR QUI MONTE SE REFROIDIT : DES NUAGES SE FORMENT"),
            ec(136.0, 390.0, "CONVECTION"),
            ec(410.0, 390.0, "RELIEF"),
            ec(680.0, 390.0, "FRONT"),
        ],
        StabiliteAir => vec![
            ec(205.0, 40.0, "AIR STABLE : L'AIR REDESCEND").couleur(T_BLEU),
            ec(205.0, 100.0, "NUAGES EN COUCHES, AIR CALME"),
            ec(205.0, 395.0, "BRUME, VISIBILITÉ RÉDUITE"),
            ec(615.0, 40.0, "AIR INSTABLE : L'AIR MONTE").couleur(T_ROUGE),
            ec(615.0, 395.0, "NUAGES BOURGEONNANTS, TURBULENCE"),
        ],
        EtagesNuages => vec![
            ec(100.0, 25.0, "ALTITUDE"),
            ec(390.0, 60.0, "ÉTAGE SUPÉRIEUR : CIRRUS"),
            ec(370.0, 165.0, "ÉTAGE MOYEN : ALTOSTRATUS"),
            ec(360.0, 250.0, "ÉTAGE INFÉRIEUR : CUMULUS"),
            eg(548.0, 354.0, "STRATUS"),
            ec(690.0, 45.0, "CUMULONIMBUS").couleur(T_ROUGE),
        ],
        Cb => vec![
            ec(430.0, 50.0, "ENCLUME").couleur(T_GRIS),
            ed(390.0, 230.0, "COURANT ASCENDANT").couleur(T_ROUGE),
            eg(480.0, 230.0, "DESCENDANT").couleur(T_BLEU),
            eg(520.0, 360.0, "GRÊLE, FOUDRE, AVERSES"),
            ec(160.0, 360.0, "ON LE CONTOURNE LARGEMENT").couleur(T_VERT),
        ],
        FrontCarte => vec![
            ec(410.0, 25.0, "LES SYMBOLES POINTENT DANS LE SENS DU DÉPLACEMENT").couleur(T_GRIS),
            ec(260.0, 145.0, "DÉPRESSION"),
            eg(570.0, 235.0, "FRONT CHAUD").couleur(T_ROUGE),
            eg(230.0, 320.0, "FRONT FROID").couleur(T_BLEU),
            ec(420.0, 360.0, "SECTEUR CHAUD").couleur(T_ORANGE),
        ],
        MassesAir => vec![
            ec(205.0, 60.0, "MASSE D'AIR FROIDE").couleur(T_BLEU),
            ec(205.0, 260.0, "sèche, dense"),
            ec(615.0, 60.0, "MASSE D'AIR CHAUDE").couleur(T_ROUGE),
            ec(615.0, 260.0, "humide, légère"),
            ec(410.0, 395.0, "LEUR LIMITE : UN FRONT"),
        ],
        FrontChaud => vec![
            ec(300.0, 40.0, "L'AIR CHAUD MONTE EN PENTE DOUCE").couleur(T_ROUGE),
            eg(600.0, 70.0, "CIRRUS : ILS ANNONCENT LE FRONT"),
            ec(220.0, 232.0, "NIMBOSTRATUS : PLUIE CONTINUE"),
            ec(560.0, 380.0, "AIR FROID").couleur(T_BLEU),
        ],
        FrontFroid => vec![
            ec(480.0, 55.0, "CUMULONIMBUS, AVERSES, ORAGES"),
            ec(150.0, 340.0, "L'AIR FROID AVANCE").couleur(T_BLEU),
            ec(650.0, 250.0, "L'AIR CHAUD EST SOULEVÉ").couleur(T_ROUGE),
        ],
        Givrage => vec![
            eg(10.0, 90.0, "GOUTTELETTES SURFONDUES").couleur(T_BLEU),
            ec(300.0, 340.0, "LE GIVRE S'ACCUMULE SUR LE BORD D'ATTAQUE"),
            ed(735.0, 130.0, "0 °C"),
            ec(560.0, 395.0, "MOINS DE PORTANCE, PLUS DE POIDS : ON SORT DE LÀ").couleur(T_ROUGE),
        ],
        Turbulence => vec![
            ec(80.0, 85.0, "VENT").couleur(T_BLEU),
            ec(490.0, 55.0, "NUAGE LENTICULAIRE"),
            eg(600.0, 190.0, "ONDE SOUS LE VENT").couleur(T_BLEU),
            ec(690.0, 288.0, "ROTORS : TRÈS TURBULENT").couleur(T_ROUGE),
        ],
        Brouillard => vec![
            ec(300.0, 60.0, "NUIT CLAIRE, SANS VENT").couleur([1.0, 1.0, 1.0]),
            ec(410.0, 165.0, "LE SOL PERD SA CHALEUR VERS LE CIEL").couleur(T_ORANGE),
            ec(410.0, 395.0, "BROUILLARD : VISIBILITÉ < 1 km"),
        ],
        StationMeteo => vec![
            ec(150.0, 50.0, "ANÉMOMÈTRE, GIROUETTE"),
            ec(350.0, 225.0, "TEMPÉRATURE, HUMIDITÉ"),
            eg(560.0, 240.0, "BASE DES NUAGES").couleur(T_VERT),
            ec(725.0, 200.0, "MESSAGE METAR"),
            ec(410.0, 400.0, "MESURES RÉGULIÈRES, DIFFUSÉES AUX PILOTES").couleur([1.0, 1.0, 1.0]),
        ],
        Metar => {
            let c = metar_centres();
            let groupes = ["FCBB", "171200Z", "23008KT", "9999", "FEW020", "30/22", "Q1012"];
            let sens = [
                "AÉRODROME",
                "LE 17 À 12:00 UTC",
                "VENT 230°, 8 kt",
                "VISIBILITÉ ≥ 10 km",
                "QUELQUES NUAGES À 2 000 ft",
                "T 30 °C / ROSÉE 22 °C",
                "QNH 1012 hPa",
            ];
            let mut e = vec![
                ec(410.0, 40.0, "METAR : LE TEMPS OBSERVÉ, GROUPE PAR GROUPE"),
                ec(410.0, 330.0, "OÙ · QUAND · VENT · VISIBILITÉ · NUAGES · TEMPÉRATURES · PRESSION").couleur(T_GRIS),
            ];
            for i in 0..7 {
                e.push(ec(c[i], 115.0, groupes[i]));
                e.push(ec(c[i], if i % 2 == 0 { 190.0 } else { 240.0 }, sens[i]));
            }
            e
        }
        Taf => vec![
            ec(410.0, 40.0, "TAF : LA PRÉVISION POUR LES HEURES À VENIR"),
            ec(147.0, 200.0, "BEAU"),
            ec(264.0, 262.0, "ÉVOLUTION (BECMG)"),
            ec(527.0, 200.0, "NUAGES PLUS BAS"),
            ec(527.0, 120.0, "TEMPO : AVERSES").couleur(T_ROUGE),
            ec(60.0, 240.0, "00 h"),
            ec(410.0, 240.0, "12 h"),
            ec(760.0, 240.0, "24 h"),
            ec(410.0, 330.0, "ON VÉRIFIE LE TAF POUR L'HEURE D'ARRIVÉE").couleur(T_GRIS),
        ],
        Temsi => vec![
            ec(207.0, 40.0, "TEMSI : LE TEMPS SIGNIFICATIF"),
            ec(200.0, 160.0, "ZONE NUAGEUSE").couleur(T_BLEU),
            ec(207.0, 400.0, "FRONTS, NUAGES, GIVRAGE, TURBULENCE").couleur(T_GRIS),
            ec(612.0, 40.0, "WINTEM : VENTS ET TEMPÉRATURES EN ALTITUDE"),
            ec(612.0, 400.0, "UNE PLUME = 10 kt").couleur(T_GRIS),
        ],
        DossierMeteo => vec![
            ec(160.0, 30.0, "METAR, TAF, TEMSI, WINTEM, NOTAM"),
            ec(400.0, 305.0, "DÉPART"),
            ec(700.0, 95.0, "DESTINATION"),
            ec(760.0, 285.0, "DÉGAGEMENT").couleur(T_ORANGE),
            ec(160.0, 365.0, "J'Y VAIS").couleur([1.0, 1.0, 1.0]),
            ec(410.0, 365.0, "J'ATTENDS").couleur([1.0, 1.0, 1.0]),
            ec(660.0, 365.0, "JE RENONCE").couleur([1.0, 1.0, 1.0]),
        ],
        SourcesMeteo => vec![
            ec(410.0, 40.0, "L'INFORMATION MÉTÉO AÉRONAUTIQUE OFFICIELLE"),
            ec(170.0, 300.0, "SITES OFFICIELS, APPLICATIONS"),
            ec(410.0, 300.0, "ATIS À LA RADIO"),
            ec(650.0, 310.0, "VÉRIFIER L'HEURE D'ÉMISSION").couleur(T_ORANGE),
        ],
        // --- Phase 4 : pilotage avancé. ---
        SignesDecrochage => vec![
            ec(230.0, 80.0, "TREMBLEMENT (BUFFETING)").couleur(T_ORANGE),
            ec(230.0, 330.0, "ASSIETTE HAUTE, NEZ DIFFICILE À TENIR"),
            ec(560.0, 265.0, "VITESSE QUI BAISSE"),
            ec(725.0, 265.0, "AVERTISSEUR"),
            ec(410.0, 395.0, "COMMANDES MOLLES : LE DÉCROCHAGE APPROCHE"),
        ],
        SortieDecrochage => vec![
            ec(410.0, 40.0, "BILLE AU CENTRE TOUT DU LONG : PAS DE VRILLE"),
            ec(140.0, 320.0, "DÉCROCHÉ : L'AIR DÉCOLLE").couleur(T_ROUGE),
            ec(410.0, 320.0, "RENDRE LA MAIN + PUISSANCE"),
            ec(680.0, 320.0, "L'AIR RECOLLE : ON REPREND").couleur(T_VERT),
        ],
        Puissances(r) => {
            let mut e = vec![
                eg(128.0, 22.0, "PUISSANCE"),
                ec(450.0, 400.0, "VITESSE"),
                ed(800.0, 58.0, "PUISSANCE NÉCESSAIRE").couleur(T_ROUGE),
                ed(800.0, 132.0, "PUISSANCE UTILE (MOTEUR)").couleur(T_VERT),
                ec(470.0, 215.0, "EXCÉDENT : MONTER OU ACCÉLÉRER").couleur(T_VERT),
            ];
            match r {
                Regime::Premier => e.push(ec(600.0, 360.0, "1er RÉGIME : PLUS VITE = PLUS DE PUISSANCE").couleur(T_BLEU)),
                Regime::Second => e.push(eg(125.0, 360.0, "2nd RÉGIME : PLUS LENT = PLUS DE PUISSANCE").couleur(T_ORANGE)),
                Regime::Aucun => {}
            }
            e
        }
        ManuelVol => vec![
            ec(410.0, 40.0, "LE MANUEL DE VOL DE TON AVION"),
            ec(275.0, 395.0, "VITESSES, MASSES, CENTRAGE"),
            ec(545.0, 395.0, "DISTANCES, CONSOMMATIONS"),
            ec(745.0, 220.0, "AVANT CHAQUE VOL"),
        ],
        Autonomie => vec![
            ec(150.0, 80.0, "CARBURANT"),
            ec(150.0, 345.0, "RÉSERVE : ON N'Y TOUCHE PAS").couleur(T_ROUGE),
            ec(420.0, 325.0, "DÉPART"),
            ec(650.0, 135.0, "DESTINATION"),
            ec(550.0, 372.0, "RAYON D'ACTION (AVEC RÉSERVE)").couleur(T_BLEU),
        ],
        Moment => vec![
            ec(170.0, 210.0, "PETITE MASSE, LOIN"),
            ec(490.0, 180.0, "GROSSE MASSE, PRÈS"),
            ec(290.0, 360.0, "BRAS DE LEVIER"),
            eg(445.0, 300.0, "PIVOT"),
            ec(410.0, 395.0, "MOMENT = MASSE × BRAS DE LEVIER : ÉQUILIBRE"),
        ],
        CentreGravite => vec![
            ec(220.0, 40.0, "CENTRE DE GRAVITÉ : OÙ S'APPLIQUE LE POIDS"),
            ep(rep_profil().p(1.4, 1.95), Ali::C, "CARBURANT (DANS LES AILES)").couleur(T_BLEU),
            ep(rep_profil().p(2.9, 1.2), Ali::G, "PASSAGERS"),
            ep(rep_profil().p(-1.0, 1.55), Ali::C, "BAGAGES"),
            ec(410.0, 400.0, "IL BOUGE AVEC LE CHARGEMENT… ET LE CARBURANT CONSOMMÉ"),
        ],
        Foyer => vec![
            ec(410.0, 40.0, "CENTRE DE GRAVITÉ EN AVANT DU FOYER : L'AVION REVIENT SEUL"),
            ed(478.0, 330.0, "FOYER").couleur(T_BLEU),
            eg(530.0, 330.0, "CENTRE DE GRAVITÉ"),
            ec(505.0, 365.0, "MARGE STATIQUE").couleur(T_ORANGE),
        ],
        LimitesCentrage => vec![
            ec(410.0, 40.0, "LIMITES AVANT ET ARRIÈRE : DANS LE MANUEL DE VOL"),
            ec(205.0, 115.0, "TROP AVANT").couleur(T_ROUGE),
            ec(410.0, 115.0, "DANS LES LIMITES").couleur(T_VERT),
            ec(615.0, 115.0, "TROP ARRIÈRE").couleur(T_ROUGE),
            ec(205.0, 380.0, "LOURD, ARRONDI DIFFICILE"),
            ec(410.0, 380.0, "STABLE ET MANIABLE"),
            ec(615.0, 380.0, "INSTABLE, VRILLE DANGEREUSE"),
        ],
        CalculCentrage => vec![
            ec(115.0, 82.0, "ÉLÉMENT"),
            ec(235.0, 82.0, "MASSE"),
            ec(340.0, 82.0, "MOMENT"),
            eg(50.0, 127.0, "AVION À VIDE"),
            eg(50.0, 172.0, "PILOTE + PASSAGER"),
            eg(50.0, 217.0, "BAGAGES"),
            eg(50.0, 262.0, "CARBURANT"),
            eg(50.0, 315.0, "TOTAL").couleur(T_BLEU),
            ec(620.0, 40.0, "ENVELOPPE DE CENTRAGE").couleur(T_VERT),
            ec(620.0, 395.0, "CENTRAGE"),
            eg(640.0, 200.0, "DANS L'ENVELOPPE : OK"),
            ec(220.0, 380.0, "MASSE × BRAS = MOMENT"),
        ],
        AnglePlane => vec![
            ec(410.0, 30.0, "MOTEUR RÉDUIT, À LA VITESSE DE FINESSE MAX"),
            ed(255.0, 240.0, "VENT DE FACE : PLUS COURT").couleur(T_BLEU),
            eg(350.0, 215.0, "SANS VENT"),
            eg(480.0, 235.0, "VENT ARRIÈRE : PLUS LOIN").couleur(T_VERT),
        ],
        PointAboutissement => vec![
            ec(300.0, 40.0, "DANS LE PARE-BRISE"),
            ec(300.0, 370.0, "LE POINT QUI NE BOUGE PAS = OÙ L'ON ARRIVE").couleur(T_ORANGE),
            ec(690.0, 120.0, "IL MONTE : TROP COURT").couleur(T_ROUGE),
            ec(690.0, 290.0, "IL DESCEND : TROP LONG").couleur(T_BLEU),
        ],
        TropHaut => vec![
            ec(410.0, 30.0, "TOUJOURS À LA VITESSE DE PLANÉ : JAMAIS DÉCROCHER").couleur(T_ROUGE),
            ec(300.0, 75.0, "TROP HAUT : VOLETS, GLISSADE, VIRAGES EN S").couleur(T_ORANGE),
            ec(250.0, 345.0, "TROP BAS : ON VISE PLUS COURT").couleur(T_BLEU),
            ec(660.0, 395.0, "TERRAIN"),
        ],
        PrisesTerrain => vec![
            ec(136.0, 30.0, "PTL : EN « L »"),
            ec(410.0, 30.0, "PTE : EN ENCADREMENT"),
            ec(683.0, 30.0, "PTU : EN « U »"),
            ec(410.0, 395.0, "DES REPÈRES DE HAUTEUR AUX POINTS CLÉS (ORANGE)"),
        ],
        VirageEngage => vec![
            ec(360.0, 30.0, "L'INCLINAISON AUGMENTE, LE NEZ PIQUE"),
            ec(720.0, 200.0, "VITESSE QUI S'EMBALLE").couleur(T_ROUGE),
            ec(410.0, 400.0, "SORTIE : RÉDUIRE, AILES À PLAT, PUIS RESSOURCE DOUCE").couleur(T_VERT),
        ],
        Vrille => vec![
            ec(410.0, 30.0, "UNE AILE DÉCROCHE AVANT L'AUTRE : AUTOROTATION"),
            eg(560.0, 220.0, "FORTE PERTE DE HAUTEUR").couleur(T_ROUGE),
            ec(410.0, 400.0, "PRÉVENTION : BILLE AU CENTRE ET DE LA VITESSE").couleur(T_VERT),
        ],
        SortieVrille => vec![
            ec(117.0, 312.0, "1. GAZ"),
            ec(117.0, 334.0, "réduits"),
            ec(312.0, 312.0, "2. AILERONS"),
            ec(312.0, 334.0, "au neutre"),
            ec(507.0, 312.0, "3. PALONNIER"),
            ec(507.0, 334.0, "opposé, à fond"),
            ec(702.0, 312.0, "4. RENDRE"),
            ec(702.0, 334.0, "la main"),
            ec(410.0, 368.0, "ROTATION ARRÊTÉE : PALONNIER AU NEUTRE, RESSOURCE DOUCE").couleur(T_VERT),
            ec(410.0, 395.0, "SELON LE MANUEL DE VOL, APPRIS EN DOUBLE COMMANDE").couleur(T_GRIS),
        ],
        VirageBas => vec![
            ec(200.0, 60.0, "VIRAGE SERRÉ ET LENT PRÈS DU SOL").couleur(T_ROUGE),
            ec(200.0, 245.0, "= DÉCROCHAGE SANS MARGE").couleur(T_ROUGE),
            ec(630.0, 22.0, "PISTE"),
            eg(360.0, 300.0, "BON VIRAGE : COMMENCÉ PLUS TÔT").couleur(T_VERT),
            ec(410.0, 395.0, "ON REMET LES GAZ PLUTÔT QUE DE FORCER").couleur(T_VERT),
        ],
        PanneReflexes => vec![
            ec(117.0, 312.0, "1. PILOTER"),
            ec(117.0, 336.0, "vitesse de plané"),
            ec(312.0, 312.0, "2. UN TERRAIN"),
            ec(312.0, 336.0, "le choisir tôt"),
            ec(507.0, 312.0, "3. LA CAUSE"),
            ec(507.0, 336.0, "check-list"),
            ec(702.0, 312.0, "4. PRÉPARER"),
            ec(702.0, 336.0, "et alerter"),
            ec(410.0, 395.0, "TOUJOURS DANS CET ORDRE : D'ABORD PILOTER").couleur(T_BLEU),
        ],
        ChoixTerrain => vec![
            ec(160.0, 155.0, "FORÊT"),
            ec(660.0, 140.0, "VILLE"),
            eg(40.0, 185.0, "LIGNE ÉLECTRIQUE").couleur(T_ROUGE),
            ec(220.0, 375.0, "TROP COURT").couleur(T_ROUGE),
            ec(570.0, 405.0, "CHAMP DÉGAGÉ, LONG, FACE AU VENT").couleur(T_VERT),
            ec(380.0, 22.0, "VENT"),
        ],
        AtterrissageForce => vec![
            eg(150.0, 250.0, "VITESSE DE PLANÉ TENUE").couleur(T_BLEU),
            ec(530.0, 335.0, "TERRAIN CHOISI"),
            ec(453.0, 385.0, "1er TIERS : ON VISE ICI").couleur(T_VERT),
            ec(640.0, 60.0, "AVANT LE CONTACT :"),
            ec(640.0, 88.0, "CARBURANT COUPÉ"),
            ec(640.0, 113.0, "ÉLECTRICITÉ COUPÉE"),
            ec(640.0, 138.0, "HARNAIS SERRÉS"),
        ],
        PanneDecollage => vec![
            eg(540.0, 70.0, "ON SE POSE DROIT DEVANT (± 30°)").couleur(T_VERT),
            eg(600.0, 260.0, "JAMAIS DE DEMI-TOUR").couleur(T_ROUGE),
            eg(20.0, 300.0, "PRIORITÉ : GARDER LA VITESSE"),
            eg(20.0, 330.0, "PAS DE HAUTEUR POUR TOURNER").couleur(T_GRIS),
        ],
        Amerrissage => vec![
            ec(410.0, 40.0, "AUCUNE TERRE ATTEIGNABLE : SE POSER SUR L'EAU"),
            ec(300.0, 175.0, "VITESSE MINI, LE LONG DE LA HOULE"),
            ec(680.0, 230.0, "GILETS PRÉPARÉS AVANT LE VOL").couleur(T_ORANGE),
            ec(410.0, 395.0, "APRÈS LE CONTACT : ÉVACUER VITE").couleur([1.0, 1.0, 1.0]),
        ],
        PlanVol => vec![
            ec(185.0, 58.0, "PLAN DE VOL").couleur([1.0, 1.0, 1.0]),
            eg(60.0, 105.0, "AVION, IMMATRICULATION"),
            eg(60.0, 150.0, "ROUTE, NIVEAU"),
            eg(60.0, 195.0, "HEURE DE DÉPART, DURÉE"),
            eg(60.0, 240.0, "AUTONOMIE"),
            eg(60.0, 285.0, "PERSONNES À BORD"),
            ec(420.0, 345.0, "DÉPART"),
            ec(740.0, 75.0, "ARRIVÉE"),
            ec(580.0, 400.0, "S'IL N'ARRIVE PAS, LES RECHERCHES DÉMARRENT"),
        ],
        Cloture => vec![
            eg(40.0, 30.0, "ARRIVÉE : ON CLÔTURE LE PLAN DE VOL").couleur(T_VERT),
            eg(40.0, 235.0, "OUBLI : LES SECOURS PARTENT POUR RIEN").couleur(T_ROUGE),
            ec(200.0, 395.0, "HEURE PRÉVUE DÉPASSÉE"),
            ec(600.0, 395.0, "RECHERCHES INUTILES ET COÛTEUSES"),
        ],
        Appel(true) => vec![
            ec(405.0, 115.0, "MAYDAY · MAYDAY · MAYDAY").couleur(T_ROUGE),
            ec(405.0, 215.0, "DÉTRESSE : DANGER GRAVE ET IMMINENT").couleur(T_ROUGE),
            eg(612.0, 90.0, "QUI ON EST"),
            eg(612.0, 140.0, "OÙ ON EST"),
            eg(612.0, 190.0, "CE QUI SE PASSE"),
            eg(612.0, 240.0, "CE QU'ON VA FAIRE"),
            eg(612.0, 290.0, "PERSONNES À BORD"),
            ec(405.0, 395.0, "TRANSPONDEUR 7700 · PRIORITÉ ABSOLUE"),
        ],
        Appel(false) => vec![
            ec(405.0, 115.0, "PAN PAN · PAN PAN · PAN PAN").couleur(T_ORANGE),
            ec(405.0, 215.0, "URGENCE : SÉRIEUX, SANS DANGER IMMÉDIAT").couleur(T_ORANGE),
            eg(612.0, 90.0, "DOUTE SUR LA POSITION"),
            eg(612.0, 140.0, "PASSAGER MALADE"),
            eg(612.0, 190.0, "PANNE PARTIELLE"),
            ec(405.0, 395.0, "ON OBTIENT LA PRIORITÉ POUR EXPLIQUER CALMEMENT"),
        ],
        Elt => vec![
            ec(185.0, 120.0, "TRANSPONDEUR"),
            ec(185.0, 190.0, "7700").couleur([1.0, 0.35, 0.28]),
            ec(185.0, 262.0, "CODE DE DÉTRESSE"),
            ec(475.0, 345.0, "BALISE ELT").couleur(T_ORANGE),
            ec(475.0, 370.0, "ÉMET AU CHOC"),
            ec(700.0, 135.0, "SATELLITES DE RECHERCHE"),
            ec(620.0, 400.0, "DÉCLENCHÉE PAR ERREUR ? ON PRÉVIENT").couleur(T_GRIS),
        ],
        Alerte => vec![
            ec(130.0, 285.0, "SERVICE D'ALERTE"),
            ec(330.0, 175.0, "SECOURS"),
            ec(640.0, 40.0, "INTERCEPTION : SUIVRE LES CONSIGNES"),
            ec(520.0, 378.0, "V : BESOIN D'AIDE"),
            ec(705.0, 378.0, "X : AIDE MÉDICALE"),
            ec(200.0, 395.0, "SIGNAUX AU SOL SANS RADIO →").couleur(T_GRIS),
        ],
        // --- Phases 5 à 7. ---
        Organismes(n) => {
            let (c1, c2, c3) = match n {
                1 => (T_ORANGE, T_TXT, T_TXT),
                2 => (T_TXT, T_ORANGE, T_TXT),
                3 => (T_TXT, T_TXT, T_ORANGE),
                _ => (T_TXT, T_TXT, T_TXT),
            };
            vec![
                eg(420.0, 110.0, "OACI : NORMES MONDIALES (CHICAGO, 1944)").couleur(c1),
                eg(470.0, 205.0, "EUROPE : RÈGLES HARMONISÉES").couleur(c2),
                eg(540.0, 310.0, "ÉTAT : DGAC EN FRANCE").couleur(c3),
                ec(330.0, 395.0, "DU MONDIAL AU NATIONAL : LES MÊMES RÈGLES"),
            ]
        }
        Bea => vec![
            ec(410.0, 40.0, "BUT : COMPRENDRE POUR ÉVITER, PAS PUNIR").couleur(T_VERT),
            ec(300.0, 160.0, "ENQUÊTE DE SÉCURITÉ (BEA)"),
            ec(220.0, 380.0, "ACCIDENT OU INCIDENT GRAVE"),
            ec(610.0, 355.0, "RAPPORT ET RECOMMANDATIONS"),
        ],
        Documentation => vec![
            ec(165.0, 330.0, "AIP"),
            ec(165.0, 355.0, "aérodromes, espaces, procédures"),
            ec(410.0, 330.0, "CARTES"),
            ec(665.0, 330.0, "NOTAM"),
            ec(665.0, 355.0, "les changements récents"),
            ec(410.0, 395.0, "ON VOLE À JOUR DE L'INFORMATION PUBLIÉE").couleur(T_BLEU),
        ],
        LicenceCartes => vec![
            ec(230.0, 70.0, "LAPL"),
            ec(590.0, 70.0, "PPL"),
            ec(230.0, 310.0, "PILOTE D'AVION LÉGER"),
            ec(230.0, 335.0, "cadre allégé"),
            ec(590.0, 310.0, "PILOTE PRIVÉ"),
            ec(590.0, 335.0, "reconnue à l'international"),
            ec(410.0, 395.0, "LOISIR : ON NE PEUT PAS ÊTRE PAYÉ POUR PILOTER"),
        ],
        ParcoursLicence => vec![
            ec(410.0, 60.0, "DANS UN ORGANISME DE FORMATION AGRÉÉ"),
            ec(90.0, 270.0, "FORMATION"),
            ec(90.0, 293.0, "théorique"),
            ec(250.0, 270.0, "EXAMEN"),
            ec(250.0, 293.0, "théorique"),
            ec(410.0, 270.0, "FORMATION"),
            ec(410.0, 293.0, "en vol"),
            ec(570.0, 270.0, "TEST"),
            ec(570.0, 293.0, "avec un examinateur"),
            ec(730.0, 270.0, "LICENCE").couleur(T_VERT),
            ec(410.0, 380.0, "UN MINIMUM D'EXPÉRIENCE AVANT LE TEST").couleur(T_GRIS),
        ],
        Qualifications => vec![
            ec(150.0, 170.0, "VOL DE NUIT"),
            ec(150.0, 360.0, "MONTAGNE"),
            ec(670.0, 170.0, "TRAIN RENTRANT"),
            ec(670.0, 360.0, "PAS VARIABLE"),
            ec(410.0, 290.0, "LA LICENCE"),
            ec(410.0, 395.0, "CHAQUE QUALIFICATION : UNE FORMATION DÉDIÉE"),
        ],
        Recence => vec![
            ec(320.0, 60.0, "LES 90 DERNIERS JOURS"),
            ec(690.0, 90.0, "EXPÉRIENCE RÉCENTE"),
            ec(690.0, 240.0, "ex. 3 décollages et atterrissages").couleur(T_GRIS),
            ec(320.0, 360.0, "PAS ASSEZ VOLÉ ? REMISE À NIVEAU AVEC UN INSTRUCTEUR"),
        ],
        Medical => vec![
            ec(570.0, 92.0, "CERTIFICAT MÉDICAL").couleur([1.0, 1.0, 1.0]),
            ec(570.0, 355.0, "EN COURS DE VALIDITÉ"),
            ec(200.0, 330.0, "MÉDECIN AGRÉÉ"),
            ec(410.0, 395.0, "INAPTE CE JOUR-LÀ ? ON NE VOLE PAS").couleur(T_ROUGE),
        ],
        Altitude => vec![
            ec(430.0, 40.0, "EN MONTANT, L'AIR SE RARÉFIE"),
            eg(140.0, 365.0, "NIVEAU DE LA MER"),
            eg(140.0, 230.0, "≈ 10 000 ft"),
            eg(140.0, 95.0, "≈ 20 000 ft"),
            ec(690.0, 300.0, "MOINS D'OXYGÈNE"),
            ec(690.0, 325.0, "à chaque inspiration"),
        ],
        Hypoxie => vec![
            ec(410.0, 30.0, "L'HYPOXIE NE SE SENT PAS VENIR"),
            eg(108.0, 55.0, "CAPACITÉS"),
            ed(790.0, 95.0, "CE QU'ON RESSENT : TOUT VA BIEN").couleur(T_VERT),
            ed(790.0, 335.0, "PERFORMANCES RÉELLES").couleur(T_ROUGE),
            ec(520.0, 215.0, "ÉCART DANGEREUX").couleur(T_ORANGE),
            ec(450.0, 400.0, "TEMPS EN ALTITUDE · AU DOUTE : REDESCENDRE"),
        ],
        Hyperventilation => vec![
            ec(220.0, 40.0, "STRESS : RESPIRATION TROP RAPIDE").couleur(T_ROUGE),
            ec(220.0, 345.0, "FOURMILLEMENTS, VERTIGES"),
            ec(600.0, 40.0, "ON SE CALME, ON RALENTIT").couleur(T_VERT),
            ec(600.0, 345.0, "TOUT RENTRE DANS L'ORDRE"),
        ],
        Oreille => vec![
            eg(30.0, 120.0, "PRESSION QUI CHANGE").couleur(T_ROUGE),
            ec(255.0, 140.0, "TYMPAN"),
            ec(340.0, 210.0, "AIR"),
            eg(450.0, 300.0, "TROMPE D'EUSTACHE"),
            ec(565.0, 325.0, "GORGE"),
            ec(410.0, 395.0, "EN DESCENTE : DÉGLUTIR · ENRHUMÉ, ON NE VOLE PAS").couleur(T_BLEU),
        ],
        MonoxydeCarbone => vec![
            ec(150.0, 90.0, "MOTEUR"),
            ec(250.0, 335.0, "ÉCHAPPEMENT"),
            ec(430.0, 180.0, "CHAUFFAGE CABINE"),
            eg(330.0, 255.0, "FUITE : CO INVISIBLE ET INODORE").couleur(T_ROUGE),
            ec(650.0, 80.0, "CABINE"),
            ec(650.0, 325.0, "MAUX DE TÊTE, NAUSÉES").couleur(T_ROUGE),
            ec(410.0, 395.0, "COUPER LE CHAUFFAGE, AÉRER, SE POSER").couleur(T_VERT),
        ],
        Accelerations => vec![
            ec(140.0, 330.0, "1 g : VUE NORMALE"),
            ec(410.0, 330.0, "FACTEUR FORT : LA VUE SE VOILE").couleur(T_ORANGE),
            ec(680.0, 330.0, "PLUS FORT : VISION EN TUNNEL").couleur(T_ROUGE),
            ec(410.0, 395.0, "EN AVIATION LÉGÈRE : DES MANŒUVRES DOUCES").couleur(T_VERT),
        ],
        Sens => vec![
            ec(150.0, 300.0, "LA VUE"),
            ec(150.0, 325.0, "la plus fiable").couleur(T_VERT),
            ec(410.0, 300.0, "L'OUÏE"),
            ec(670.0, 300.0, "L'ÉQUILIBRE"),
            ec(670.0, 325.0, "trompeur sans visibilité").couleur(T_ROUGE),
            ec(410.0, 395.0, "EN VOL : LA VUE, CONFIRMÉE PAR LES INSTRUMENTS"),
        ],
        Vision => vec![
            ec(410.0, 30.0, "ON EXPLORE LE CIEL PAR PETITS BALAYAGES"),
            ec(410.0, 78.0, "ANGLE MORT : L'AILE ET LES MONTANTS").couleur([1.0, 1.0, 1.0]),
            eg(580.0, 140.0, "UN AVION").couleur(T_ORANGE),
            ec(410.0, 400.0, "DE NUIT, ÉBLOUI : ON VOIT MOINS BIEN").couleur(T_GRIS),
        ],
        OreilleInterne => vec![
            ec(230.0, 30.0, "DANS LES NUAGES, L'AVION S'INCLINE…"),
            ec(230.0, 345.0, "…MAIS ON CROIT ÊTRE À PLAT").couleur(T_ROUGE),
            ec(620.0, 330.0, "L'HORIZON ARTIFICIEL DIT VRAI").couleur(T_VERT),
            ec(410.0, 395.0, "CROIRE LES INSTRUMENTS, PAS SES SENSATIONS").couleur(T_BLEU),
        ],
        Illusions => vec![
            ec(205.0, 40.0, "NUAGES INCLINÉS PRIS POUR L'HORIZON"),
            eg(30.0, 252.0, "VRAI HORIZON").couleur(T_BLEU),
            ec(615.0, 40.0, "PISTE EN PENTE OU ÉTROITE"),
            ec(615.0, 335.0, "ON SE CROIT TROP HAUT : ON ARRIVE BAS").couleur(T_ROUGE),
            ec(410.0, 395.0, "DE NUIT, LES ILLUSIONS SE MULTIPLIENT").couleur(T_GRIS),
        ],
        RepresentationMentale => vec![
            ec(410.0, 25.0, "OÙ SUIS-JE ? LA POSITION"),
            ed(238.0, 177.0, "LE TRAFIC"),
            ed(285.0, 333.0, "LA MÉTÉO"),
            eg(535.0, 333.0, "LE CARBURANT"),
            eg(585.0, 177.0, "L'ÉTAT DE L'AVION"),
            ec(410.0, 400.0, "ET ENSUITE ? UNE IMAGE À JOUR POUR BIEN DÉCIDER").couleur(T_BLEU),
        ],
        Attention => vec![
            ec(520.0, 120.0, "3. COMMUNIQUER").couleur([1.0, 1.0, 1.0]),
            ec(520.0, 215.0, "2. NAVIGUER").couleur([1.0, 1.0, 1.0]),
            ec(520.0, 320.0, "1. PILOTER").couleur([1.0, 1.0, 1.0]),
            ec(150.0, 300.0, "SE FIXER SUR UN DÉTAIL"),
            ec(150.0, 325.0, "= PERDRE LA VUE D'ENSEMBLE").couleur(T_ROUGE),
            ec(520.0, 395.0, "L'ATTENTION EST LIMITÉE : ON PRIORISE"),
        ],
        Circadien => vec![
            ec(410.0, 30.0, "FATIGUÉ : ON NE PART PAS, OU ON ÉCOURTE").couleur(T_BLEU),
            eg(108.0, 55.0, "VIGILANCE"),
            ec(165.0, 330.0, "CREUX DE LA NUIT").couleur(T_ROUGE),
            ec(500.0, 200.0, "BAISSE DE L'APRÈS-MIDI").couleur(T_ORANGE),
            ec(100.0, 380.0, "0 h"),
            ec(265.0, 380.0, "6 h"),
            ec(430.0, 380.0, "12 h"),
            ec(595.0, 380.0, "18 h"),
            ec(760.0, 380.0, "24 h"),
            ec(430.0, 405.0, "HEURE DE LA JOURNÉE"),
        ],
        Stress => vec![
            eg(108.0, 30.0, "PERFORMANCE"),
            ec(440.0, 50.0, "JUSTE CE QU'IL FAUT").couleur(T_VERT),
            ec(170.0, 240.0, "TROP PEU : INATTENTION"),
            ec(700.0, 240.0, "TROP : ON SE FIGE").couleur(T_ROUGE),
            ec(440.0, 290.0, "NIVEAU DE STRESS"),
            ec(220.0, 335.0, "ALERTE"),
            ec(440.0, 335.0, "RÉSISTANCE"),
            ec(660.0, 335.0, "ÉPUISEMENT").couleur([1.0, 1.0, 1.0]),
            ec(440.0, 395.0, "PRÉPARATION ET ROUTINES : LE MEILLEUR ANTI-STRESS").couleur(T_BLEU),
        ],
        Erreur => vec![
            ec(410.0, 40.0, "L'ERREUR EST NORMALE : DES BARRIÈRES LA RATTRAPENT"),
            ec(90.0, 175.0, "ERREUR").couleur(T_ROUGE),
            ec(745.0, 175.0, "RATTRAPÉE").couleur(T_VERT),
            ec(220.0, 345.0, "CHECK-LIST"),
            ec(360.0, 370.0, "VÉRIFICATION"),
            ec(500.0, 345.0, "COLLATIONNEMENT"),
            ec(640.0, 370.0, "REPÈRES"),
            ec(410.0, 400.0, "LA DÉTECTER TÔT, PAS SE CROIRE INFAILLIBLE").couleur(T_GRIS),
        ],
        Renoncer => vec![
            ec(200.0, 40.0, "MARGES : CARBURANT, MÉTÉO, PLAN B"),
            ec(650.0, 155.0, "DESTINATION : ORAGES").couleur(T_ROUGE),
            ec(690.0, 368.0, "DÉGAGEMENT").couleur(T_VERT),
            ec(130.0, 170.0, "DEMI-TOUR").couleur(T_BLEU),
            eg(350.0, 255.0, "DÉCIDER TÔT"),
            ec(410.0, 400.0, "UNE DÉCISION PRUDENTE N'EST JAMAIS UNE MAUVAISE DÉCISION").couleur(T_VERT),
        ],
    }
}

fn lab_avion(vue: Vue, partie: Partie) -> Vec<Etiq> {
    let (rp, rd) = (rep_profil(), rep_dessus());
    match (vue, partie) {
        (Vue::Profil, Partie::Tout) => vec![
            ep(rp.p(1.4, 1.85), Ali::C, "VOILURE (AILE)"),
            ep(rp.p(-1.3, 0.3), Ali::C, "FUSELAGE"),
            ep(rp.p(-3.2, 2.5), Ali::C, "EMPENNAGES"),
            ep(rp.p(1.95, -1.3), Ali::C, "TRAIN"),
            ep(rp.p(4.3, 1.55), Ali::C, "HÉLICE"),
        ],
        (Vue::Profil, Partie::Fuselage) => vec![
            ep(rp.p(-1.3, 0.3), Ali::C, "FUSELAGE"),
            ep(rp.p(1.45, 0.92), Ali::C, "CABINE"),
            ep(rp.p(3.6, 1.05), Ali::C, "MOTEUR À L'AVANT"),
        ],
        (Vue::Profil, Partie::Empennages) => vec![
            ec(60.0, 300.0, "PROFONDEUR"),
            ec(230.0, 292.0, "EMPENNAGE HORIZONTAL"),
            ep(rp.p(-2.45, 1.6), Ali::G, "DÉRIVE"),
            ep(rp.p(-3.9, 2.45), Ali::C, "DIRECTION"),
        ],
        (Vue::Profil, Partie::Moteur) => vec![ep(rp.p(3.6, 1.05), Ali::C, "MOTEUR"), ep(rp.p(4.3, 1.55), Ali::C, "HÉLICE")],
        (Vue::Dessus, Partie::Gouvernes) => vec![
            ep(rd.p(-4.25, 0.55), Ali::C, "AILERON"),
            ep(rd.p(4.25, 0.55), Ali::C, "AILERON"),
            ep(rd.p(-1.9, 0.55), Ali::C, "VOLET"),
            ep(rd.p(1.9, 0.55), Ali::C, "VOLET"),
            ep(rd.p(1.8, -3.55), Ali::G, "PROFONDEUR"),
            ep(rd.p(0.3, -4.15), Ali::G, "DIRECTION"),
        ],
        _ => vec![],
    }
}

fn lab_instrument(i: Instr) -> Vec<Etiq> {
    match i {
        Instr::Anemo => vec![ec(410.0, 400.0, "VITESSE PAR RAPPORT À L'AIR (nœuds)")],
        Instr::Arcs => vec![
            eg(512.0, 120.0, "BLANC : VOLETS SORTIS"),
            eg(512.0, 180.0, "VERT : UTILISATION NORMALE").couleur(T_VERT),
            eg(512.0, 240.0, "JAUNE : AIR CALME SEULEMENT").couleur(T_ORANGE),
            eg(512.0, 300.0, "ROUGE : VNE, JAMAIS AU-DELÀ").couleur(T_ROUGE),
        ],
        Instr::Alti => vec![
            ec(660.0, 30.0, "AIR RARÉFIÉ : PRESSION FAIBLE"),
            ec(660.0, 404.0, "AIR DENSE : PRESSION FORTE"),
            ed(780.0, 62.0, "ALTITUDE"),
            ec(270.0, 400.0, "LA PRESSION BAISSE QUAND ON MONTE"),
        ],
        Instr::Vario => vec![ec(305.0, 210.0, "0"), ec(374.0, 111.0, "MONTÉE"), ec(374.0, 309.0, "DESCENTE")],
        Instr::Compas => vec![ec(410.0, 60.0, "TRAIT DE FOI").couleur(T_ORANGE), ec(410.0, 360.0, "IL S'AGITE EN VIRAGE ET EN TURBULENCE")],
        Instr::HorizonCap => vec![ec(240.0, 385.0, "HORIZON ARTIFICIEL"), ec(580.0, 385.0, "CONSERVATEUR DE CAP")],
        Instr::Bille => vec![ec(410.0, 22.0, "MAQUETTE : SENS ET TAUX DE VIRAGE"), ec(410.0, 400.0, "BILLE AU CENTRE = VOL SYMÉTRIQUE")],
    }
}

// ---------------------------------------------------------------------------
// Couleurs (linéaires : `Toile` les convertit en sRGB) et primitives.
// ---------------------------------------------------------------------------
type C = [f32; 3];
const FOND: C = [0.95, 0.96, 0.99];
const ENCRE: C = [0.03, 0.035, 0.05];
const GRIS: C = [0.25, 0.27, 0.30];
const PALE: C = [0.72, 0.75, 0.80];
const CLAIR: C = [0.86, 0.88, 0.92];
const CIEL: C = [0.35, 0.58, 0.88];
const BLEU: C = [0.05, 0.22, 0.70];
const VERT: C = [0.04, 0.40, 0.10];
const ROUGE: C = [0.75, 0.05, 0.03];
const ORANGE: C = [0.90, 0.30, 0.02];
const SURL: C = [1.0, 0.62, 0.35];
const JAUNE: C = [0.95, 0.65, 0.03];
const BLANC: C = [1.0, 1.0, 1.0];
const NOIR: C = [0.01, 0.012, 0.016];
const LUNETTE: C = [0.05, 0.055, 0.065];
const TERRE: C = [0.35, 0.22, 0.10];
const HERBE: C = [0.28, 0.48, 0.18];
const EAU: C = [0.12, 0.35, 0.65];
const ESSENCE: C = [0.45, 0.68, 0.97];
const HUILE: C = [0.75, 0.50, 0.05];
const METAL: C = [0.45, 0.47, 0.50];

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
fn ligne(t: &mut Toile, a: Vec2, b: Vec2, ep: f32, c: C) {
    t.trait_(a, b, ep, c, 1.0, None);
}
fn tiret(t: &mut Toile, a: Vec2, b: Vec2, ep: f32, c: C) {
    t.trait_(a, b, ep, c, 1.0, Some((8.0, 6.0)));
}
fn polyligne(t: &mut Toile, p: &[Vec2], ep: f32, c: C) {
    for s in p.windows(2) {
        ligne(t, s[0], s[1], ep, c);
    }
}
/// Polygone rempli, bordé si `ep` > 0.
fn forme(t: &mut Toile, p: &[Vec2], fond: C, ep: f32, bord: C) {
    t.remplir(&[p.to_vec()], fond, 1.0);
    if ep > 0.0 {
        for i in 0..p.len() {
            ligne(t, p[i], p[(i + 1) % p.len()], ep, bord);
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn rect(t: &mut Toile, x0: f32, y0: f32, x1: f32, y1: f32, fond: C, ep: f32, bord: C) {
    forme(t, &[v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)], fond, ep, bord);
}
/// Cadre orange (mise en avant).
fn halo(t: &mut Toile, x0: f32, y0: f32, x1: f32, y1: f32) {
    let p = [v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1), v(x0, y0)];
    polyligne(t, &p, 3.5, ORANGE);
}
/// Point sur un cercle ; angle en degrés, sens trigonométrique, 0° = à droite.
fn sur(c: Vec2, r: f32, deg: f32) -> Vec2 {
    let a = deg.to_radians();
    v(c.x + r * a.cos(), c.y - r * a.sin())
}
fn arc(t: &mut Toile, c: Vec2, r: f32, a0: f32, a1: f32, ep: f32, col: C) {
    let n = ((a1 - a0).abs() / 5.0).ceil().max(2.0) as usize;
    let mut p = sur(c, r, a0);
    for i in 1..=n {
        let q = sur(c, r, a0 + (a1 - a0) * i as f32 / n as f32);
        ligne(t, p, q, ep, col);
        p = q;
    }
}
fn ellipse(t: &mut Toile, c: Vec2, rx: f32, ry: f32, ep: f32, col: C) {
    let pt = |i: usize| {
        let a = i as f32 / 48.0 * std::f32::consts::TAU;
        v(c.x + rx * a.cos(), c.y + ry * a.sin())
    };
    for i in 0..48 {
        ligne(t, pt(i), pt(i + 1), ep, col);
    }
}
fn double_fleche(t: &mut Toile, a: Vec2, b: Vec2, ep: f32, col: C) {
    let m = (a + b) * 0.5;
    fleche(t, m, a, ep, col);
    fleche(t, m, b, ep, col);
}
fn longueur(p: &[Vec2]) -> f32 {
    p.windows(2).map(|s| (s[1] - s[0]).length()).sum()
}
/// Point à la distance `d` le long d'une polyligne, et sa direction.
fn le_long(p: &[Vec2], mut d: f32) -> Option<(Vec2, Vec2)> {
    for s in p.windows(2) {
        let l = (s[1] - s[0]).length();
        if d <= l {
            let u = (s[1] - s[0]).normalize_or_zero();
            return Some((s[0] + u * d, u));
        }
        d -= l;
    }
    None
}
/// Points qui avancent le long d'un fil ou d'un tuyau (courant, carburant, huile).
fn courant(t: &mut Toile, p: &[Vec2], tm: f32, col: C) {
    let (l, pas) = (longueur(p), 26.0);
    let mut d = (tm * 45.0) % pas;
    while d < l {
        if let Some((q, _)) = le_long(p, d) {
            t.disque(q, 3.5, col, 1.0);
        }
        d += pas;
    }
}
/// Étoile d'étincelle.
fn etincelle(t: &mut Toile, c: Vec2, r: f32) {
    for k in 0..8 {
        ligne(t, c, sur(c, r, k as f32 * 45.0), 2.5, JAUNE);
    }
}

/// Repère local (x vers la droite / l'avant, y vers le haut) tourné de `a`.
struct Rep {
    c: Vec2,
    u: f32,
    a: f32,
}

impl Rep {
    fn p(&self, x: f32, y: f32) -> Vec2 {
        pr(self.c, self.a, x * self.u, y * self.u)
    }
    fn ps(&self, pts: &[(f32, f32)]) -> Vec<Vec2> {
        pts.iter().map(|&(x, y)| self.p(x, y)).collect()
    }
}

/// Demi-épaisseur d'un profil NACA à 12 % (en fraction de corde).
fn yt(x: f32) -> f32 {
    5.0 * 0.12 * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1015 * x.powi(4))
}
/// Ligne moyenne d'un profil cambré (cambrure `m` à 40 % de la corde).
fn yc(x: f32, m: f32) -> f32 {
    let p = 0.4;
    if x < p {
        m / (p * p) * (2.0 * p * x - x * x)
    } else {
        m / ((1.0 - p) * (1.0 - p)) * ((1.0 - 2.0 * p) + 2.0 * p * x - x * x)
    }
}
/// Profil d'aile centré sur `c`, corde `l`, bord d'attaque à gauche, incidence
/// `aoa` en degrés (bord d'attaque relevé).
fn profil_pts(c: Vec2, l: f32, aoa: f32, cambrure: f32) -> Vec<Vec2> {
    let a = -aoa.to_radians();
    let (mut haut, mut bas) = (Vec::new(), Vec::new());
    for i in 0..=30 {
        let x = (i as f32 / 30.0).powf(1.6);
        haut.push(pr(c, a, (x - 0.5) * l, (yc(x, cambrure) + yt(x)) * l));
        bas.push(pr(c, a, (x - 0.5) * l, (yc(x, cambrure) - yt(x)) * l));
    }
    bas.reverse();
    haut.extend(bas);
    haut
}
/// Bord d'attaque et bord de fuite du profil.
fn bords(c: Vec2, l: f32, aoa: f32) -> (Vec2, Vec2) {
    let a = -aoa.to_radians();
    (pr(c, a, -0.5 * l, 0.0), pr(c, a, 0.5 * l, 0.0))
}

// ---------------------------------------------------------------------------
// L'avion : vue de dessus, de côté, de l'arrière.
// ---------------------------------------------------------------------------

/// Pièces de l'avion (pour les surligner).
#[derive(Clone, Copy, PartialEq)]
enum P {
    Aile,
    Fuselage,
    Moteur,
    Cabine,
    EmpH,
    Prof,
    EmpV,
    Dir,
    Ailerons,
    Volets,
    Helice,
    Train,
}

#[derive(Clone, Copy, PartialEq)]
enum Train {
    Tricycle,
    Classique,
    Aucun,
}

const DESSUS_C: Vec2 = Vec2::new(410.0, 214.0);
const DESSUS_U: f32 = 44.0;
const PROFIL_C: Vec2 = Vec2::new(410.0, 236.0);
const PROFIL_U: f32 = 80.0;

fn rep_dessus() -> Rep {
    Rep { c: DESSUS_C, u: DESSUS_U, a: 0.0 }
}
fn rep_profil() -> Rep {
    Rep { c: PROFIL_C, u: PROFIL_U, a: 0.0 }
}

fn teintes(hl: &[P], p: P) -> (C, C) {
    if hl.contains(&p) {
        (SURL, ORANGE)
    } else {
        (PALE, ENCRE)
    }
}
fn piece(t: &mut Toile, r: &Rep, hl: &[P], p: P, pts: &[(f32, f32)]) {
    let (f, b) = teintes(hl, p);
    forme(t, &r.ps(pts), f, 2.0, b);
}

/// Avion vu de dessus, nez vers le haut (aile haute : elle passe sur le fuselage).
fn avion_dessus(t: &mut Toile, r: &Rep, hl: &[P]) {
    piece(t, r, hl, P::EmpH, &[(-1.7, -2.7), (1.7, -2.7), (1.7, -3.4), (-1.7, -3.4)]);
    piece(t, r, hl, P::Prof, &[(-1.6, -3.4), (1.6, -3.4), (1.6, -3.75), (-1.6, -3.75)]);
    piece(t, r, hl, P::Fuselage, &[(-0.3, 4.2), (0.3, 4.2), (0.6, 3.2), (0.62, 1.0), (0.25, -3.7), (-0.25, -3.7), (-0.62, 1.0), (-0.6, 3.2)]);
    piece(t, r, hl, P::Moteur, &[(-0.3, 4.2), (0.3, 4.2), (0.58, 3.3), (-0.58, 3.3)]);
    piece(t, r, hl, P::Aile, &[(-5.5, 2.5), (5.5, 2.5), (5.5, 1.0), (-5.5, 1.0)]);
    for s in [-1.0f32, 1.0] {
        piece(t, r, hl, P::Volets, &[(0.7 * s, 1.4), (3.1 * s, 1.4), (3.1 * s, 1.0), (0.7 * s, 1.0)]);
        piece(t, r, hl, P::Ailerons, &[(3.2 * s, 1.4), (5.3 * s, 1.4), (5.3 * s, 1.0), (3.2 * s, 1.0)]);
    }
    piece(t, r, hl, P::EmpV, &[(-0.1, -2.3), (0.1, -2.3), (0.1, -3.75), (-0.1, -3.75)]);
    piece(t, r, hl, P::Dir, &[(-0.1, -3.75), (0.1, -3.75), (0.1, -4.15), (-0.1, -4.15)]);
    piece(t, r, hl, P::Helice, &[(-1.0, 4.42), (1.0, 4.42), (1.0, 4.27), (-1.0, 4.27)]);
}

/// Avion vu de côté, nez à droite. `prof` : braquage de la profondeur (en
/// unités, > 0 vers le haut) ; `volet` : sortie des volets (0 → 1).
fn avion_profil(t: &mut Toile, r: &Rep, hl: &[P], prof: f32, volet: f32, train: Train) {
    let (_, tb) = teintes(hl, P::Train);
    let tf = if hl.contains(&P::Train) { SURL } else { CLAIR };
    let roue = |t: &mut Toile, c: Vec2, rr: f32| {
        t.disque(c, rr, tb, 1.0);
        t.disque(c, rr * 0.45, tf, 1.0);
    };
    match train {
        Train::Tricycle => {
            ligne(t, r.p(0.75, -0.35), r.p(0.55, -1.12), 0.07 * r.u, tb);
            ligne(t, r.p(3.25, -0.3), r.p(3.35, -1.12), 0.06 * r.u, tb);
            roue(t, r.p(0.55, -1.15), 0.3 * r.u);
            roue(t, r.p(3.35, -1.17), 0.24 * r.u);
        }
        Train::Classique => {
            ligne(t, r.p(2.25, -0.42), r.p(2.35, -1.12), 0.07 * r.u, tb);
            ligne(t, r.p(-3.55, 0.3), r.p(-3.6, 0.07), 0.04 * r.u, tb);
            roue(t, r.p(2.35, -1.15), 0.3 * r.u);
            roue(t, r.p(-3.6, 0.07), 0.13 * r.u);
        }
        Train::Aucun => {}
    }
    piece(t, r, hl, P::EmpV, &[(-3.75, 0.45), (-2.5, 0.5), (-3.15, 2.15), (-3.75, 2.15)]);
    piece(t, r, hl, P::Dir, &[(-4.05, 0.45), (-3.75, 0.45), (-3.75, 2.15), (-3.95, 2.15)]);
    piece(t, r, hl, P::Fuselage, &[(4.15, 0.1), (3.3, 0.6), (2.4, 1.25), (0.5, 1.3), (-3.75, 0.55), (-3.85, 0.25), (-0.2, -0.4), (2.6, -0.45), (3.7, -0.3)]);
    piece(t, r, hl, P::Moteur, &[(4.15, 0.1), (3.3, 0.6), (2.55, 0.62), (2.6, -0.45), (3.7, -0.3)]);
    let (cf, cb) = if hl.contains(&P::Cabine) { (SURL, ORANGE) } else { (CIEL, ENCRE) };
    forme(t, &r.ps(&[(2.3, 1.17), (0.75, 1.2), (0.75, 0.68), (1.95, 0.66)]), cf, 1.5, cb);
    piece(t, r, hl, P::EmpH, &[(-3.75, 0.3), (-2.45, 0.33), (-2.45, 0.43), (-3.75, 0.43)]);
    let cp = if hl.contains(&P::Prof) { ORANGE } else { GRIS };
    ligne(t, r.p(-3.75, 0.37), r.p(-4.3, 0.37 + prof), 0.1 * r.u, cp);
    piece(t, r, hl, P::Aile, &[(0.65, 1.32), (2.15, 1.38), (2.15, 1.56), (0.65, 1.52)]);
    let cv = if hl.contains(&P::Volets) { ORANGE } else { GRIS };
    let a = volet * 0.6;
    ligne(t, r.p(0.65, 1.42), r.p(0.65 - 0.5 * a.cos(), 1.42 - 0.5 * a.sin()), 0.12 * r.u, cv);
    ligne(t, r.p(1.7, 1.32), r.p(1.05, -0.32), 0.04 * r.u, ENCRE);
    let (_, hb) = teintes(hl, P::Helice);
    ligne(t, r.p(4.32, -1.05), r.p(4.32, 1.25), 0.09 * r.u, hb);
    forme(t, &r.ps(&[(4.15, 0.28), (4.5, 0.1), (4.15, -0.08)]), PALE, 1.5, ENCRE);
}

/// Avion vu de l'arrière ; `bank` > 0 : aile droite basse ; `ail` : braquage
/// des ailerons (> 0 : aileron gauche bas, droit haut).
fn avion_arriere(t: &mut Toile, c: Vec2, u: f32, bank: f32, ail: f32, ailerons_en_avant: bool) {
    let r = Rep { c, u, a: -bank };
    ligne(t, r.p(-0.9, -0.1), r.p(0.9, -0.1), 0.07 * u, GRIS);
    ligne(t, r.p(0.0, 0.15), r.p(0.0, 0.85), 0.09 * u, ENCRE);
    ligne(t, r.p(-2.8, 0.15), r.p(2.8, 0.15), 0.11 * u, ENCRE);
    t.disque(r.p(0.0, -0.12), 0.3 * u, PALE, 1.0);
    t.cercle(r.p(0.0, -0.12), 0.3 * u, 2.0, ENCRE, 1.0, false);
    let ca = if ailerons_en_avant { ORANGE } else { GRIS };
    ligne(t, r.p(-2.15, 0.15), r.p(-2.8, 0.15 - 0.28 * ail), 0.09 * u, ca);
    ligne(t, r.p(2.15, 0.15), r.p(2.8, 0.15 + 0.28 * ail), 0.09 * u, ca);
}

fn d_avion(t: &mut Toile, tm: f32, vue: Vue, partie: Partie) {
    let hl: &[P] = match partie {
        Partie::Tout => &[],
        Partie::Fuselage => &[P::Fuselage, P::Cabine],
        Partie::Empennages => &[P::EmpH, P::Prof, P::EmpV, P::Dir],
        Partie::Gouvernes => &[P::Prof, P::Dir, P::Ailerons, P::Volets],
        Partie::Moteur => &[P::Moteur, P::Helice],
    };
    match vue {
        Vue::Dessus => avion_dessus(t, &rep_dessus(), hl),
        Vue::Profil => {
            let sol = PROFIL_C.y + 1.45 * PROFIL_U;
            ligne(t, v(30.0, sol), v(790.0, sol), 3.0, HERBE);
            let bouge = matches!(partie, Partie::Empennages | Partie::Gouvernes);
            let prof = if bouge { 0.3 * (tm * 1.3).sin() } else { 0.0 };
            let r = rep_profil();
            avion_profil(t, &r, hl, prof, 0.0, Train::Tricycle);
            if partie == Partie::Empennages {
                ligne(t, r.p(-4.3, 0.37), v(60.0, 288.0), 1.2, GRIS);
                ligne(t, r.p(-3.1, 0.36), v(230.0, 280.0), 1.2, GRIS);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Cellule et commandes.
// ---------------------------------------------------------------------------

fn d_structure_aile(t: &mut Toile) {
    let (x0, x1, ya, yf) = (60.0, 760.0, 120.0, 300.0);
    // Fuselage (sous l'aile haute).
    rect(t, 385.0, 80.0, 435.0, 340.0, PALE, 2.0, ENCRE);
    rect(t, x0, ya, x1, yf, CLAIR, 0.0, ENCRE);
    // Nervures, puis longerons.
    let mut x = x0;
    while x <= x1 + 0.1 {
        ligne(t, v(x, ya), v(x, yf), 2.0, GRIS);
        x += 50.0;
    }
    ligne(t, v(x0, 165.0), v(x1, 165.0), 7.0, ENCRE);
    ligne(t, v(x0, 245.0), v(x1, 245.0), 6.0, ENCRE);
    // Revêtement déjà posé sur la partie droite.
    rect(t, 470.0, ya, x1, yf, PALE, 0.0, ENCRE);
    polyligne(t, &[v(x0, ya), v(x1, ya), v(x1, yf), v(x0, yf), v(x0, ya)], 2.5, ENCRE);
    // Repères vers les étiquettes.
    ligne(t, v(230.0, 165.0), v(230.0, 96.0), 1.5, ENCRE);
    ligne(t, v(410.0, 140.0), v(410.0, 96.0), 1.5, ENCRE);
    ligne(t, v(620.0, 200.0), v(620.0, 96.0), 1.5, ENCRE);
    // Cotes.
    double_fleche(t, v(x0, 340.0), v(x1, 340.0), 2.0, BLEU);
    double_fleche(t, v(40.0, ya), v(40.0, yf), 2.0, BLEU);
}

fn d_trains(t: &mut Toile) {
    ligne(t, v(30.0, 300.0), v(390.0, 300.0), 3.0, HERBE);
    ligne(t, v(430.0, 300.0), v(790.0, 300.0), 3.0, HERBE);
    let tri = Rep { c: v(206.0, 242.0), u: 40.0, a: 0.0 };
    avion_profil(t, &tri, &[P::Train], 0.0, 0.0, Train::Tricycle);
    let cla = Rep { c: v(612.0, 264.7), u: 40.0, a: 0.227 };
    avion_profil(t, &cla, &[P::Train], 0.0, 0.0, Train::Classique);
}

fn d_roue(t: &mut Toile) {
    ligne(t, v(60.0, 370.0), v(470.0, 370.0), 3.0, HERBE);
    let c = v(270.0, 270.0);
    rect(t, 245.0, 40.0, 295.0, 150.0, PALE, 2.0, ENCRE);
    rect(t, 258.0, 150.0, 282.0, 230.0, CLAIR, 2.0, ENCRE);
    t.disque(c, 100.0, NOIR, 1.0);
    t.disque(c, 62.0, PALE, 1.0);
    t.cercle(c, 62.0, 2.0, ENCRE, 1.0, false);
    t.disque(c, 48.0, METAL, 1.0);
    for k in 0..8 {
        t.disque(sur(c, 36.0, k as f32 * 45.0), 4.0, PALE, 1.0);
    }
    t.disque(c, 14.0, ENCRE, 1.0);
    rect(t, 296.0, 212.0, 326.0, 246.0, ROUGE, 2.0, ENCRE);
    ligne(t, v(176.0, 240.0), v(120.0, 200.0), 1.5, ENCRE);
    ligne(t, v(326.0, 228.0), v(400.0, 202.0), 1.5, ENCRE);
    ligne(t, v(305.0, 290.0), v(400.0, 300.0), 1.5, ENCRE);
    // Pédale de palonnier : le haut de la pédale commande le frein.
    ligne(t, v(540.0, 370.0), v(760.0, 370.0), 3.0, GRIS);
    forme(t, &[v(586.0, 362.0), v(600.0, 366.0), v(658.0, 196.0), v(644.0, 192.0)], PALE, 2.0, ENCRE);
    fleche(t, v(705.0, 158.0), v(660.0, 198.0), 4.0, ORANGE);
    fleche(t, v(560.0, 270.0), v(612.0, 288.0), 3.0, BLEU);
}

fn d_cockpit(t: &mut Toile) {
    rect(t, 50.0, 60.0, 770.0, 215.0, [0.10, 0.11, 0.13], 2.0, ENCRE);
    for (x, y) in [(120.0, 105.0), (180.0, 105.0), (240.0, 105.0), (120.0, 170.0), (180.0, 170.0), (240.0, 170.0)] {
        t.disque(v(x, y), 26.0, NOIR, 1.0);
        t.cercle(v(x, y), 26.0, 1.5, METAL, 1.0, false);
        ligne(t, v(x, y), v(x + 12.0, y - 14.0), 2.0, BLANC);
    }
    rect(t, 460.0, 80.0, 560.0, 200.0, NOIR, 1.5, METAL);
    for y in [95.0, 130.0, 165.0] {
        rect(t, 470.0, y, 550.0, y + 18.0, [0.10, 0.55, 0.15], 0.0, ENCRE);
    }
    for x in [640.0, 700.0] {
        t.disque(v(x, 110.0), 22.0, NOIR, 1.0);
        ligne(t, v(x, 110.0), v(x - 10.0, 96.0), 2.0, BLANC);
    }
    for xc in [200.0f32, 600.0] {
        ligne(t, v(xc, 215.0), v(xc, 262.0), 8.0, ENCRE);
        ligne(t, v(xc - 70.0, 262.0), v(xc + 70.0, 262.0), 9.0, ENCRE);
        ligne(t, v(xc - 70.0, 262.0), v(xc - 70.0, 225.0), 9.0, ENCRE);
        ligne(t, v(xc + 70.0, 262.0), v(xc + 70.0, 225.0), 9.0, ENCRE);
        for dx in [-40.0f32, 40.0] {
            rect(t, xc + dx - 18.0, 330.0, xc + dx + 18.0, 385.0, PALE, 2.0, ENCRE);
        }
    }
    ligne(t, v(410.0, 215.0), v(410.0, 252.0), 5.0, METAL);
    t.disque(v(410.0, 256.0), 11.0, NOIR, 1.0);
    ligne(t, v(30.0, 395.0), v(790.0, 395.0), 2.0, GRIS);
}

fn d_manche(t: &mut Toile, tm: f32, axe: Axe) {
    tiret(t, v(410.0, 30.0), v(410.0, 390.0), 1.0, PALE);
    let ph = (tm * 1.2).sin();
    match axe {
        Axe::Tangage => {
            ligne(t, v(60.0, 330.0), v(360.0, 330.0), 3.0, GRIS);
            let a = 0.35 * ph;
            let piv = v(210.0, 330.0);
            let haut = v(piv.x - 170.0 * a.sin(), piv.y - 170.0 * a.cos());
            ligne(t, piv, haut, 10.0, ENCRE);
            t.disque(haut, 15.0, ENCRE, 1.0);
            t.disque(piv, 9.0, GRIS, 1.0);
            fleche(t, v(210.0, 120.0), v(130.0, 120.0), 3.0, BLEU);
            fleche(t, v(210.0, 120.0), v(290.0, 120.0), 3.0, BLEU);
            let r = Rep { c: v(615.0, 225.0), u: 36.0, a: 0.25 * ph };
            avion_profil(t, &r, &[P::Prof], 0.35 * ph, 0.0, Train::Aucun);
        }
        Axe::Roulis => {
            let c = v(210.0, 210.0);
            let rr = Rep { c, u: 1.0, a: -0.5 * ph };
            ligne(t, rr.p(-90.0, 0.0), rr.p(90.0, 0.0), 10.0, ENCRE);
            ligne(t, rr.p(-90.0, 0.0), rr.p(-90.0, 45.0), 10.0, ENCRE);
            ligne(t, rr.p(90.0, 0.0), rr.p(90.0, 45.0), 10.0, ENCRE);
            t.disque(c, 16.0, ENCRE, 1.0);
            arc(t, c, 125.0, 60.0, 120.0, 2.5, BLEU);
            fleche(t, sur(c, 125.0, 70.0), sur(c, 125.0, 57.0), 2.5, BLEU);
            fleche(t, sur(c, 125.0, 110.0), sur(c, 125.0, 123.0), 2.5, BLEU);
            avion_arriere(t, v(615.0, 210.0), 55.0, 0.5 * ph, ph, true);
        }
        Axe::Lacet => {
            let d = 32.0 * ph;
            ligne(t, v(145.0, 245.0 + d), v(275.0, 245.0 - d), 4.0, GRIS);
            t.disque(v(210.0, 245.0), 6.0, ENCRE, 1.0);
            rect(t, 120.0, 200.0 + d, 170.0, 290.0 + d, PALE, 2.0, ENCRE);
            rect(t, 250.0, 200.0 - d, 300.0, 290.0 - d, PALE, 2.0, ENCRE);
            let r = Rep { c: v(615.0, 215.0), u: 30.0, a: -0.25 * ph };
            avion_dessus(t, &r, &[P::Dir]);
            ligne(t, r.p(0.0, -3.75), r.p(0.5 * ph, -4.5), 6.0, ORANGE);
        }
    }
}

fn d_gouverne_force(t: &mut Toile) {
    let cg = v(190.0, 200.0);
    rect(t, 90.0, 188.0, 560.0, 212.0, PALE, 2.0, ENCRE);
    t.disque(v(90.0, 200.0), 12.0, PALE, 1.0);
    forme(t, &profil_pts(v(600.0, 200.0), 110.0, 0.0, 0.0), PALE, 2.0, ENCRE);
    ligne(t, v(655.0, 200.0), v(709.0, 175.0), 9.0, ORANGE);
    for dy in [-30.0f32, 30.0] {
        polyligne(t, &[v(480.0, 200.0 + dy), v(650.0, 200.0 + dy), v(760.0, 165.0 + dy)], 2.0, BLEU);
    }
    fleche(t, v(640.0, 215.0), v(640.0, 300.0), 4.0, ROUGE);
    double_fleche(t, v(190.0, 255.0), v(640.0, 255.0), 2.0, GRIS);
    t.disque(cg, 16.0, BLANC, 1.0);
    t.cercle(cg, 16.0, 2.0, ENCRE, 1.0, false);
    ligne(t, cg - v(16.0, 0.0), cg + v(16.0, 0.0), 2.0, ENCRE);
    ligne(t, cg - v(0.0, 16.0), cg + v(0.0, 16.0), 2.0, ENCRE);
    arc(t, cg, 70.0, 205.0, 150.0, 3.0, VERT);
    fleche(t, sur(cg, 70.0, 160.0), sur(cg, 70.0, 147.0), 3.0, VERT);
}

fn d_volets(t: &mut Toile, tm: f32) {
    let k = 0.5 - 0.5 * (tm * 0.9).cos();
    let (c, l) = (v(330.0, 210.0), 380.0);
    let a = -(3.0f32).to_radians();
    let charniere = 0.74;
    let defl = (k * 40.0).to_radians();
    let hx = (charniere - 0.5) * l;
    let pt = |x: f32, y: f32| -> Vec2 {
        let (mut lx, mut ly) = ((x - 0.5) * l, y * l);
        if x > charniere {
            let (dx, dy) = (lx - hx, ly);
            let (s, co) = (-defl).sin_cos();
            lx = hx + dx * co - dy * s;
            ly = dx * s + dy * co;
        }
        pr(c, a, lx, ly)
    };
    let (mut corps, mut dessous) = (Vec::new(), Vec::new());
    for i in 0..=24 {
        let x = charniere * (i as f32 / 24.0).powf(1.6);
        corps.push(pt(x, yc(x, 0.02) + yt(x)));
        dessous.push(pt(x, yc(x, 0.02) - yt(x)));
    }
    dessous.reverse();
    corps.extend(dessous);
    let (mut volet, mut vdessous) = (Vec::new(), Vec::new());
    for i in 0..=10 {
        let x = charniere + 0.005 + (1.0 - charniere - 0.005) * i as f32 / 10.0;
        volet.push(pt(x, yc(x, 0.02) + yt(x)));
        vdessous.push(pt(x, yc(x, 0.02) - yt(x)));
    }
    vdessous.reverse();
    volet.extend(vdessous);
    for y in [150.0f32, 210.0, 270.0] {
        fleche(t, v(20.0, y), v(90.0, y), 3.0, BLEU);
    }
    forme(t, &corps, PALE, 2.0, ENCRE);
    forme(t, &volet, SURL, 2.0, ORANGE);
    let base = pt(0.35, 0.05);
    fleche(t, base, base - v(0.0, 70.0 + 110.0 * k), 5.0, VERT);
    let b2 = pt(0.6, 0.0);
    fleche(t, b2, b2 + v(25.0 + 80.0 * k, 0.0), 5.0, ROUGE);
}

fn d_trim(t: &mut Toile) {
    tiret(t, v(400.0, 30.0), v(400.0, 390.0), 1.0, PALE);
    // Volant de trim vu de côté.
    rect(t, 150.0, 110.0, 190.0, 290.0, GRIS, 2.0, ENCRE);
    let mut y = 116.0;
    while y < 288.0 {
        ligne(t, v(152.0, y), v(188.0, y), 2.0, ENCRE);
        y += 12.0;
    }
    fleche(t, v(214.0, 200.0), v(214.0, 130.0), 3.0, BLEU);
    fleche(t, v(214.0, 210.0), v(214.0, 280.0), 3.0, BLEU);
    // Empennage, profondeur, tab.
    forme(t, &profil_pts(v(520.0, 200.0), 200.0, 0.0, 0.0), PALE, 2.0, ENCRE);
    ligne(t, v(620.0, 200.0), v(690.0, 187.0), 10.0, GRIS);
    ligne(t, v(690.0, 187.0), v(728.0, 200.0), 7.0, ORANGE);
    fleche(t, v(775.0, 280.0), v(738.0, 212.0), 3.0, BLEU);
}

fn d_lacet_inverse(t: &mut Toile, tm: f32) {
    let k = 0.5 - 0.5 * (tm * 0.8).cos();
    let r = Rep { c: v(410.0, 235.0), u: 36.0, a: 0.12 * k };
    avion_dessus(t, &r, &[P::Ailerons]);
    fleche(t, r.p(-4.6, 1.0), r.p(-4.6, -1.4), 5.0, ROUGE);
    fleche(t, r.p(4.6, 1.0), r.p(4.6, 0.3), 5.0, ROUGE);
    arc(t, r.c, 175.0, 95.0, 120.0, 3.0, BLEU);
    fleche(t, sur(r.c, 175.0, 112.0), sur(r.c, 175.0, 124.0), 3.0, BLEU);
    fleche(t, v(600.0, 62.0), v(720.0, 62.0), 4.0, VERT);
    ligne(t, r.p(0.0, -3.75), r.p(0.35, -4.4), 5.0, ORANGE);
}

// ---------------------------------------------------------------------------
// Contraintes sur la cellule.
// ---------------------------------------------------------------------------

fn d_aile_flexion(t: &mut Toile, tm: f32) {
    let k = 0.5 - 0.5 * (tm * 1.1).cos();
    let c = v(410.0, 230.0);
    ligne(t, c - v(0.0, 22.0), c - v(0.0, 70.0), 6.0, ENCRE);
    for s in [-1.0f32, 1.0] {
        let point = |f: f32| v(c.x + s * (20.0 + 330.0 * f), c.y - 8.0 - k * 70.0 * f * f);
        let mut prev = point(0.0);
        for i in 1..=20 {
            let f = i as f32 / 20.0;
            let p = point(f);
            ligne(t, prev, p, 10.0 - 4.0 * f, ENCRE);
            prev = p;
        }
        for j in 1..=4 {
            let b = point(j as f32 / 5.0);
            fleche(t, b - v(0.0, 6.0), b - v(0.0, 36.0 + 40.0 * k), 3.0, VERT);
        }
    }
    t.disque(c, 22.0, PALE, 1.0);
    t.cercle(c, 22.0, 2.0, ENCRE, 1.0, false);
    fleche(t, c + v(0.0, 24.0), c + v(0.0, 120.0), 4.0, GRIS);
}

fn d_facteur_charge(t: &mut Toile) {
    tiret(t, v(410.0, 40.0), v(410.0, 370.0), 1.0, PALE);
    avion_arriere(t, v(220.0, 250.0), 42.0, 0.0, 0.0, false);
    fleche(t, v(220.0, 238.0), v(220.0, 150.0), 5.0, BLEU);
    fleche(t, v(220.0, 264.0), v(220.0, 352.0), 5.0, GRIS);
    let c = v(610.0, 250.0);
    let b = 60f32.to_radians();
    avion_arriere(t, c, 42.0, b, 0.0, false);
    let dir = v(b.sin(), -b.cos());
    tiret(t, c + dir * 180.0, v(c.x, c.y - 90.0), 1.5, GRIS);
    fleche(t, c, v(c.x, c.y - 90.0), 4.0, VERT);
    fleche(t, c, c + dir * 180.0, 5.0, BLEU);
    fleche(t, c + v(0.0, 12.0), c + v(0.0, 102.0), 5.0, GRIS);
}

fn d_categories(t: &mut Toile) {
    let (base, e) = (360.0, 42.0);
    for g in 1..=7 {
        tiret(t, v(130.0, base - g as f32 * e), v(760.0, base - g as f32 * e), 1.0, CLAIR);
    }
    ligne(t, v(130.0, base - e), v(760.0, base - e), 2.0, GRIS);
    ligne(t, v(130.0, base), v(760.0, base), 2.0, ENCRE);
    ligne(t, v(130.0, base), v(130.0, base - 7.4 * e), 2.0, ENCRE);
    for (x, g, col) in [(250.0, 3.8, BLEU), (430.0, 4.4, ORANGE), (610.0, 6.0, ROUGE)] {
        rect(t, x - 50.0, base - g * e, x + 50.0, base, col, 2.0, ENCRE);
    }
}

fn d_elastique(t: &mut Toile) {
    let o = v(120.0, 370.0);
    fleche(t, o, v(770.0, 370.0), 2.0, ENCRE);
    fleche(t, o, v(120.0, 36.0), 2.0, ENCRE);
    tiret(t, v(120.0, 170.0), v(760.0, 170.0), 1.5, GRIS);
    tiret(t, v(120.0, 100.0), v(760.0, 100.0), 1.5, GRIS);
    let p1 = v(380.0, 170.0);
    ligne(t, o, p1, 4.0, VERT);
    let (ctrl, p2) = (v(520.0, 110.0), v(640.0, 100.0));
    let mut prev = p1;
    for i in 1..=20 {
        let s = i as f32 / 20.0;
        let q = p1 * (1.0 - s) * (1.0 - s) + ctrl * 2.0 * s * (1.0 - s) + p2 * s * s;
        ligne(t, prev, q, 4.0, ORANGE);
        prev = q;
    }
    ligne(t, p2 - v(12.0, 12.0), p2 + v(12.0, 12.0), 4.0, ROUGE);
    ligne(t, p2 + v(-12.0, 12.0), p2 + v(12.0, -12.0), 4.0, ROUGE);
    double_fleche(t, v(720.0, 170.0), v(720.0, 100.0), 2.0, BLEU);
}

fn d_domaine(t: &mut Toile, focus_va: bool) {
    let (x0, y0, ex, ey) = (100.0, 270.0, 160.0, 50.0);
    let xy = |s: f32, n: f32| v(x0 + s * ex, y0 - n * ey);
    let (n_lim, n_neg) = (3.8f32, -1.52f32);
    let va = n_lim.sqrt();
    let vne = (700.0 - x0) / ex;
    let mut pts = Vec::new();
    for i in 0..=30 {
        let s = va * i as f32 / 30.0;
        pts.push(xy(s, s * s));
    }
    pts.push(xy(vne, n_lim));
    pts.push(xy(vne, n_neg));
    pts.push(xy(va, n_neg));
    for i in (0..=30).rev() {
        let s = va * i as f32 / 30.0;
        pts.push(xy(s, -0.4 * s * s));
    }
    forme(t, &pts, [0.62, 0.78, 0.95], 2.5, ENCRE);
    ligne(t, xy(0.0, 0.0), v(780.0, y0), 1.5, GRIS);
    ligne(t, v(x0, 25.0), v(x0, 395.0), 1.5, GRIS);
    tiret(t, xy(0.0, 1.0), xy(vne, 1.0), 1.5, GRIS);
    let (cva, eva) = if focus_va { (ORANGE, 4.0) } else { (GRIS, 2.0) };
    tiret(t, xy(va, n_lim + 0.6), xy(va, n_neg - 0.5), eva, cva);
    ligne(t, xy(vne, n_lim + 0.6), xy(vne, n_neg - 0.5), 4.0, ROUGE);
    if focus_va {
        t.disque(xy(va, n_lim), 8.0, ORANGE, 1.0);
    }
}

fn d_fatigue(t: &mut Toile, tm: f32) {
    ligne(t, v(60.0, 150.0), v(760.0, 150.0), 1.5, GRIS);
    let mut prev = v(60.0, 150.0);
    for i in 1..=280 {
        let x = 60.0 + i as f32 * 2.5;
        let amp = 40.0 + 25.0 * (x * 0.013).sin() + 15.0 * (x * 0.051).sin();
        let p = v(x, 150.0 - amp * (x * 0.09).sin());
        ligne(t, prev, p, 2.0, BLEU);
        prev = p;
    }
    rect(t, 240.0, 250.0, 580.0, 380.0, PALE, 2.0, ENCRE);
    for x in [300.0f32, 410.0, 520.0] {
        t.disque(v(x, 315.0), 12.0, BLANC, 1.0);
        t.cercle(v(x, 315.0), 12.0, 2.0, ENCRE, 1.0, false);
    }
    let k = (tm / 6.0).fract();
    let mut p = v(422.0, 315.0);
    for j in 0..(k * 10.0) as usize {
        let q = p + v(8.0, if j % 2 == 0 { -5.0 } else { 5.0 });
        ligne(t, p, q, 2.5, ROUGE);
        p = q;
    }
}

fn d_profil_vol(t: &mut Toile, tm: f32) {
    let sol = 330.0;
    rect(t, 0.0, sol, 820.0, 420.0, [0.55, 0.70, 0.45], 0.0, ENCRE);
    let chemin = [v(30.0, sol), v(150.0, sol), v(300.0, 120.0), v(560.0, 120.0), v(720.0, sol), v(800.0, sol)];
    for s in chemin.windows(2) {
        tiret(t, s[0], s[1], 2.0, GRIS);
    }
    let mut x = 40.0;
    while x < 140.0 {
        ligne(t, v(x, sol - 2.0), v(x + 6.0, sol - 8.0), 2.0, ORANGE);
        ligne(t, v(x + 6.0, sol - 8.0), v(x + 12.0, sol - 2.0), 2.0, ORANGE);
        x += 12.0;
    }
    let mut prev = v(360.0, 120.0);
    for i in 1..=70 {
        let x = 360.0 + i as f32 * 2.0;
        let p = v(x, 120.0 + 9.0 * (x * 0.35).sin() * (x * 0.05).sin());
        ligne(t, prev, p, 2.5, ORANGE);
        prev = p;
    }
    for k in 0..8 {
        ligne(t, v(720.0, sol), sur(v(720.0, sol), 14.0, k as f32 * 45.0), 2.0, ROUGE);
    }
    let l = longueur(&chemin);
    if let Some((p, u)) = le_long(&chemin, (tm / 10.0).fract() * l) {
        let r = Rep { c: p - v(0.0, 10.0), u: 11.0, a: (-u.y).atan2(u.x) };
        avion_profil(t, &r, &[], 0.0, 0.0, Train::Aucun);
    }
}

// ---------------------------------------------------------------------------
// Comment l'avion vole.
// ---------------------------------------------------------------------------

fn d_quatre_forces(t: &mut Toile) {
    let r = Rep { c: v(400.0, 225.0), u: 58.0, a: 0.0 };
    avion_profil(t, &r, &[], 0.0, 0.0, Train::Tricycle);
    let cg = r.p(1.3, 0.55);
    fleche(t, cg, cg - v(0.0, 165.0), 5.0, BLEU);
    fleche(t, cg, cg + v(0.0, 165.0), 5.0, GRIS);
    let nez = r.p(4.4, 0.1);
    fleche(t, nez, nez + v(110.0, 0.0), 5.0, VERT);
    let queue = r.p(-3.0, 0.4);
    fleche(t, queue, queue - v(110.0, 0.0), 5.0, ROUGE);
}

fn d_profil(t: &mut Toile) {
    let (c, l, aoa) = (v(430.0, 215.0), 440.0, 8.0);
    for y in [150.0f32, 215.0, 280.0] {
        fleche(t, v(30.0, y), v(150.0, y), 3.0, BLEU);
    }
    let (ba, bf) = bords(c, l, aoa);
    tiret(t, ba, ba + v(300.0, 0.0), 1.5, BLEU);
    forme(t, &profil_pts(c, l, aoa, 0.03), PALE, 2.5, ENCRE);
    let d = bf - ba;
    tiret(t, ba - d * 0.06, bf + d * 0.06, 1.5, GRIS);
    arc(t, ba, 140.0, -aoa, 0.0, 2.5, ORANGE);
}

fn d_pression(t: &mut Toile) {
    let (c, l, aoa) = (v(410.0, 215.0), 360.0, 5.0);
    let g = |x: f32| (-((x - c.x) / (l * 0.40)).powi(2)).exp();
    for (yb, a) in [(175.0f32, 26.0f32), (150.0, 18.0), (125.0, 11.0)] {
        let mut prev = v(40.0, yb);
        for i in 1..=74 {
            let x = 40.0 + i as f32 * 10.0;
            let p = v(x, yb - a * g(x));
            ligne(t, prev, p, 2.0, BLEU);
            prev = p;
        }
    }
    for (yb, a) in [(265.0f32, 6.0f32), (305.0, 3.0), (345.0, 1.5)] {
        let mut prev = v(40.0, yb);
        for i in 1..=74 {
            let x = 40.0 + i as f32 * 10.0;
            let p = v(x, yb + a * g(x));
            ligne(t, prev, p, 2.0, [0.35, 0.50, 0.75]);
            prev = p;
        }
    }
    forme(t, &profil_pts(c, l, aoa, 0.03), PALE, 2.5, ENCRE);
    for x in [300.0f32, 360.0, 420.0, 480.0, 540.0] {
        ligne(t, v(x - 9.0, 168.0), v(x + 9.0, 168.0), 4.0, BLEU);
        ligne(t, v(x - 9.0, 248.0), v(x + 9.0, 248.0), 4.0, ROUGE);
        ligne(t, v(x, 239.0), v(x, 257.0), 4.0, ROUGE);
    }
    fleche(t, c - v(0.0, 20.0), c - v(0.0, 150.0), 5.0, VERT);
}

fn d_resultante(t: &mut Toile, decompose: bool) {
    let (c, l, aoa) = (v(380.0, 235.0), 380.0, 6.0);
    for y in [170.0f32, 235.0, 300.0] {
        fleche(t, v(30.0, y), v(130.0, y), 3.0, BLEU);
    }
    forme(t, &profil_pts(c, l, aoa, 0.03), PALE, 2.5, ENCRE);
    for y0 in [215.0f32, 245.0, 275.0] {
        fleche(t, v(590.0, y0), v(700.0, y0 + 45.0), 3.0, BLEU);
    }
    let o = v(342.0, 198.0);
    let tip = o + v(55.0, -150.0);
    if decompose {
        tiret(t, v(o.x, tip.y), tip, 1.5, GRIS);
        tiret(t, v(tip.x, o.y), tip, 1.5, GRIS);
        fleche(t, o, v(o.x, tip.y), 4.0, VERT);
        fleche(t, o, v(tip.x, o.y), 4.0, ROUGE);
    }
    fleche(t, o, tip, 5.0, BLEU);
}

fn d_tourbillons(t: &mut Toile, tm: f32) {
    let c = v(410.0, 200.0);
    let u = 62.0;
    avion_arriere(t, c, u, 0.0, 0.0, false);
    for x in [300.0f32, 360.0, 460.0, 520.0] {
        ligne(t, v(x - 9.0, 160.0), v(x + 9.0, 160.0), 4.0, BLEU);
        ligne(t, v(x - 9.0, 240.0), v(x + 9.0, 240.0), 4.0, ROUGE);
        ligne(t, v(x, 231.0), v(x, 249.0), 4.0, ROUGE);
    }
    for s in [-1.0f32, 1.0] {
        let tip = c + v(s * 2.8 * u, -0.15 * u);
        let mut prev = tip;
        for i in 1..=60 {
            let f = i as f32 / 60.0;
            let r = 6.0 + 60.0 * f;
            let ang = -s * (f * 9.0 + tm * 4.0);
            let p = tip + v(r * ang.cos(), r * ang.sin());
            ligne(t, prev, p, 2.0, BLEU);
            prev = p;
        }
    }
}

fn d_effet_sol(t: &mut Toile, tm: f32) {
    tiret(t, v(410.0, 60.0), v(410.0, 380.0), 1.0, PALE);
    ligne(t, v(30.0, 360.0), v(390.0, 360.0), 3.0, HERBE);
    ligne(t, v(430.0, 350.0), v(790.0, 350.0), 3.0, HERBE);
    // En altitude : tourbillons ronds, libres.
    let c1 = v(210.0, 150.0);
    avion_arriere(t, c1, 34.0, 0.0, 0.0, false);
    for s in [-1.0f32, 1.0] {
        let tip = c1 + v(s * 2.8 * 34.0, -5.0);
        ellipse(t, tip, 34.0, 34.0, 2.0, BLEU);
        let a = -s * tm * 4.0;
        t.disque(tip + v(34.0 * a.cos(), 34.0 * a.sin()), 5.0, BLEU, 1.0);
    }
    // Près du sol : tourbillons écrasés.
    let c2 = v(610.0, 300.0);
    avion_arriere(t, c2, 34.0, 0.0, 0.0, false);
    for s in [-1.0f32, 1.0] {
        let tip = c2 + v(s * (2.8 * 34.0 + 10.0), 8.0);
        ellipse(t, tip, 30.0, 14.0, 2.0, BLEU);
        let a = -s * tm * 4.0;
        t.disque(tip + v(30.0 * a.cos(), 14.0 * a.sin()), 5.0, BLEU, 1.0);
    }
    double_fleche(t, v(760.0, 296.0), v(760.0, 348.0), 2.0, GRIS);
}

fn d_sillage(t: &mut Toile, tm: f32) {
    let gros = Rep { c: v(640.0, 140.0), u: 26.0, a: -0.08 };
    tiret(t, v(40.0, 92.0), v(640.0, 140.0), 1.5, GRIS);
    let derive = (tm * 8.0) % 16.0;
    for k in 1..=7 {
        let x = 600.0 - k as f32 * 70.0;
        let y = 140.0 + (x - 640.0) * 0.08 + 18.0 + k as f32 * 16.0 + derive;
        let r = 10.0 + k as f32 * 1.5;
        t.cercle(v(x, y), r, 2.0, BLEU, 1.0, false);
        let a = tm * 3.0 + k as f32;
        ligne(t, v(x - r * a.cos(), y - r * a.sin()), v(x + r * a.cos(), y + r * a.sin()), 1.5, BLEU);
    }
    avion_profil(t, &gros, &[], 0.0, 0.0, Train::Aucun);
    let petit = Rep { c: v(150.0, 70.0), u: 11.0, a: -0.08 };
    avion_profil(t, &petit, &[], 0.0, 0.0, Train::Aucun);
    tiret(t, v(205.0, 75.0), v(400.0, 92.0), 2.0, VERT);
    fleche(t, v(380.0, 90.0), v(410.0, 93.0), 2.0, VERT);
}

// ---------------------------------------------------------------------------
// Instruments.
// ---------------------------------------------------------------------------

fn lunette(t: &mut Toile, c: Vec2, r: f32) {
    t.disque(c, r + 5.0, LUNETTE, 1.0);
    t.disque(c, r, NOIR, 1.0);
}
fn graduer(t: &mut Toile, c: Vec2, r: f32, a0: f32, a1: f32, n: usize, chaque: usize) {
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        let long = i % chaque == 0;
        let l = if long { r * 0.18 } else { r * 0.09 };
        ligne(t, sur(c, r - 2.0, a), sur(c, r - l, a), if long { 2.2 } else { 1.2 }, BLANC);
    }
}
fn aiguille(t: &mut Toile, c: Vec2, r: f32, deg: f32, ep: f32, col: C) {
    ligne(t, c, sur(c, r, deg), ep, col);
    ligne(t, c, sur(c, r * 0.18, deg + 180.0), ep, col);
    t.disque(c, ep * 1.4, [0.3, 0.3, 0.32], 1.0);
}

fn f_anemo(t: &mut Toile, c: Vec2, r: f32, kt: f32) {
    lunette(t, c, r);
    let ang = |k: f32| 90.0 - k / 200.0 * 330.0;
    arc(t, c, r * 0.78, ang(40.0), ang(85.0), r * 0.07, BLANC);
    arc(t, c, r * 0.89, ang(48.0), ang(129.0), r * 0.08, VERT);
    arc(t, c, r * 0.89, ang(129.0), ang(163.0), r * 0.08, JAUNE);
    ligne(t, sur(c, r * 0.97, ang(163.0)), sur(c, r * 0.76, ang(163.0)), r * 0.05, ROUGE);
    graduer(t, c, r, ang(0.0), ang(200.0), 20, 2);
    aiguille(t, c, r * 0.85, ang(kt), r * 0.05, BLANC);
}

fn f_alti(t: &mut Toile, c: Vec2, r: f32, ft: f32) {
    lunette(t, c, r);
    graduer(t, c, r, 90.0, -270.0, 50, 5);
    rect(t, c.x + r * 0.35, c.y - r * 0.1, c.x + r * 0.7, c.y + r * 0.1, CLAIR, 1.0, GRIS);
    aiguille(t, c, r * 0.55, 90.0 - (ft % 10000.0) / 10000.0 * 360.0, r * 0.08, BLANC);
    aiguille(t, c, r * 0.88, 90.0 - (ft % 1000.0) / 1000.0 * 360.0, r * 0.04, BLANC);
}

fn f_vario(t: &mut Toile, c: Vec2, r: f32, fpm: f32) {
    lunette(t, c, r);
    graduer(t, c, r, 10.0, 350.0, 34, 2);
    ligne(t, sur(c, r - 2.0, 180.0), sur(c, r * 0.72, 180.0), 3.5, BLANC);
    aiguille(t, c, r * 0.85, 180.0 - fpm.clamp(-2000.0, 2000.0) / 2000.0 * 170.0, r * 0.05, BLANC);
}

/// Horizon artificiel : `bank` en degrés (> 0 : virage à droite), `pitch` en
/// degrés (> 0 : nez haut).
fn f_horizon(t: &mut Toile, c: Vec2, r: f32, bank: f32, pitch: f32) {
    lunette(t, c, r);
    t.disque(c, r, CIEL, 1.0);
    let d = (pitch * r * 0.02).clamp(-r * 0.9, r * 0.9);
    let phi = bank - 90.0;
    let alpha = (d / r).acos().to_degrees();
    let pts: Vec<Vec2> = (0..=32).map(|i| sur(c, r, phi - alpha + 2.0 * alpha * i as f32 / 32.0)).collect();
    forme(t, &pts, TERRE, 0.0, ENCRE);
    ligne(t, pts[0], pts[32], 2.0, BLANC);
    ligne(t, c + v(-r * 0.55, 0.0), c + v(-r * 0.15, 0.0), r * 0.06, ORANGE);
    ligne(t, c + v(r * 0.15, 0.0), c + v(r * 0.55, 0.0), r * 0.06, ORANGE);
    t.disque(c, r * 0.05, ORANGE, 1.0);
    ligne(t, sur(c, r * 0.97, 90.0), sur(c, r * 0.80, 90.0), 3.0, BLANC);
}

fn f_cap(t: &mut Toile, c: Vec2, r: f32, hdg: f32) {
    lunette(t, c, r);
    for i in 0..72 {
        let h = i as f32 * 5.0;
        let a = 90.0 - (h - hdg);
        let l = if i % 6 == 0 { r * 0.2 } else if i % 2 == 0 { r * 0.12 } else { r * 0.06 };
        ligne(t, sur(c, r - 2.0, a), sur(c, r - l, a), if i % 6 == 0 { 2.2 } else { 1.2 }, BLANC);
        if i == 0 {
            t.disque(sur(c, r * 0.68, a), r * 0.07, ROUGE, 1.0);
        }
    }
    ligne(t, sur(c, r + 4.0, 90.0), sur(c, r * 0.75, 90.0), 3.0, ORANGE);
    ligne(t, c + v(0.0, -r * 0.3), c + v(0.0, r * 0.3), 3.0, ORANGE);
    ligne(t, c + v(-r * 0.25, -r * 0.05), c + v(r * 0.25, -r * 0.05), 3.0, ORANGE);
}

/// Indicateur de virage et bille : `taux` (−1 → 1), `bille` (−1 → 1).
fn f_bille(t: &mut Toile, c: Vec2, r: f32, taux: f32, bille: f32) {
    lunette(t, c, r);
    for a in [180.0f32, 200.0, 0.0, 340.0] {
        ligne(t, sur(c, r * 0.97, a), sur(c, r * 0.80, a), 2.5, BLANC);
    }
    let rep = Rep { c, u: r, a: -(taux * 20.0).to_radians() };
    ligne(t, rep.p(-0.6, 0.0), rep.p(0.6, 0.0), r * 0.06, BLANC);
    ligne(t, rep.p(0.0, 0.0), rep.p(0.0, 0.18), r * 0.05, BLANC);
    t.disque(c, r * 0.08, BLANC, 1.0);
    rect(t, c.x - r * 0.5, c.y + r * 0.34, c.x + r * 0.5, c.y + r * 0.56, [0.85, 0.87, 0.80], 0.0, ENCRE);
    for s in [-1.0f32, 1.0] {
        ligne(t, v(c.x + s * r * 0.12, c.y + r * 0.32), v(c.x + s * r * 0.12, c.y + r * 0.58), 1.5, NOIR);
    }
    t.disque(v(c.x + bille.clamp(-1.0, 1.0) * r * 0.38, c.y + r * 0.45), r * 0.1, NOIR, 1.0);
}

/// Compas magnétique : fenêtre et rose qui défile ; `demi` : demi-largeur.
fn f_compas(t: &mut Toile, c: Vec2, demi: f32, hdg: f32) {
    rect(t, c.x - demi - 8.0, c.y - demi * 0.5 - 8.0, c.x + demi + 8.0, c.y + demi * 0.5 + 8.0, LUNETTE, 0.0, ENCRE);
    rect(t, c.x - demi, c.y - demi * 0.5, c.x + demi, c.y + demi * 0.5, NOIR, 0.0, ENCRE);
    let ppd = demi / 35.0;
    let base = (hdg / 5.0).floor() * 5.0;
    for k in -8..=8 {
        let h = base + k as f32 * 5.0;
        let x = c.x + (h - hdg) * ppd;
        if (x - c.x).abs() > demi - 4.0 {
            continue;
        }
        let hm = (h.round() as i32).rem_euclid(360);
        let (lg, ep) = if hm % 90 == 0 {
            (demi * 0.5, 3.0)
        } else if hm % 30 == 0 {
            (demi * 0.32, 2.0)
        } else if hm % 10 == 0 {
            (demi * 0.2, 1.5)
        } else {
            (demi * 0.1, 1.2)
        };
        let col = if hm == 0 { ROUGE } else { BLANC };
        ligne(t, v(x, c.y + demi * 0.5 - 2.0), v(x, c.y + demi * 0.5 - 2.0 - lg), ep, col);
    }
    ligne(t, v(c.x, c.y - demi * 0.5), v(c.x, c.y + demi * 0.5), 2.5, ORANGE);
}

fn f_amp(t: &mut Toile, c: Vec2, r: f32, val: f32) {
    lunette(t, c, r);
    graduer(t, c, r, 150.0, 30.0, 12, 6);
    aiguille(t, c, r * 0.85, 90.0 - val.clamp(-1.0, 1.0) * 60.0, r * 0.06, BLANC);
}

/// Jauge à arc vert : `frac` 0 → 1.
fn f_jauge(t: &mut Toile, c: Vec2, r: f32, frac: f32) {
    lunette(t, c, r);
    let ang = |f: f32| 210.0 - f * 240.0;
    arc(t, c, r * 0.86, ang(0.3), ang(0.75), r * 0.1, VERT);
    ligne(t, sur(c, r * 0.97, ang(0.9)), sur(c, r * 0.74, ang(0.9)), r * 0.06, ROUGE);
    graduer(t, c, r, ang(0.0), ang(1.0), 8, 2);
    aiguille(t, c, r * 0.8, ang(frac), r * 0.06, BLANC);
}

fn f_tachy(t: &mut Toile, c: Vec2, r: f32, rpm: f32) {
    lunette(t, c, r);
    let ang = |n: f32| 225.0 - n / 3500.0 * 270.0;
    arc(t, c, r * 0.88, ang(2100.0), ang(2700.0), r * 0.09, VERT);
    ligne(t, sur(c, r * 0.97, ang(2700.0)), sur(c, r * 0.74, ang(2700.0)), r * 0.05, ROUGE);
    graduer(t, c, r, ang(0.0), ang(3500.0), 35, 5);
    aiguille(t, c, r * 0.85, ang(rpm), r * 0.05, BLANC);
}

fn d_tableau(t: &mut Toile, mini: bool) {
    rect(t, 145.0, 40.0, 805.0, 400.0, [0.02, 0.022, 0.028], 2.0, ENCRE);
    let r = 58.0;
    let pos = [v(230.0, 120.0), v(410.0, 120.0), v(590.0, 120.0), v(230.0, 290.0), v(410.0, 290.0), v(590.0, 290.0)];
    f_anemo(t, pos[0], r, 95.0);
    f_horizon(t, pos[1], r, 0.0, 0.0);
    f_alti(t, pos[2], r, 2500.0);
    f_bille(t, pos[3], r, 0.0, 0.0);
    f_cap(t, pos[4], r, 30.0);
    f_vario(t, pos[5], r, 0.0);
    let compas = v(745.0, 120.0);
    f_compas(t, compas, 50.0, 30.0);
    if mini {
        for i in [1usize, 3, 4, 5] {
            t.disque(pos[i], r + 8.0, [0.02, 0.022, 0.028], 0.75);
        }
        for i in [0usize, 2] {
            t.cercle(pos[i], r + 11.0, 3.0, ORANGE, 1.0, false);
        }
        halo(t, compas.x - 64.0, compas.y - 39.0, compas.x + 64.0, compas.y + 39.0);
    }
}

fn d_pitot(t: &mut Toile) {
    // Aile (au-dessus) avec le tube Pitot, peau du fuselage (en bas) avec la prise statique.
    rect(t, 60.0, 82.0, 360.0, 96.0, PALE, 2.0, ENCRE);
    polyligne(t, &[v(140.0, 96.0), v(140.0, 122.0), v(70.0, 122.0)], 6.0, ENCRE);
    fleche(t, v(8.0, 122.0), v(60.0, 122.0), 3.0, BLEU);
    rect(t, 40.0, 300.0, 360.0, 312.0, PALE, 2.0, ENCRE);
    t.disque(v(200.0, 300.0), 6.0, BLANC, 1.0);
    t.cercle(v(200.0, 300.0), 6.0, 2.0, ENCRE, 1.0, false);
    // Instruments.
    let (ia, il, iv) = (v(530.0, 110.0), v(530.0, 220.0), v(530.0, 330.0));
    f_anemo(t, ia, 46.0, 100.0);
    f_alti(t, il, 46.0, 1500.0);
    f_vario(t, iv, 46.0, 300.0);
    // Pression totale (bleu) : Pitot → anémomètre.
    polyligne(t, &[v(140.0, 122.0), v(140.0, 140.0), v(300.0, 140.0), v(300.0, 100.0), v(478.0, 100.0)], 5.0, BLEU);
    // Pression statique (vert) : prise → les trois instruments.
    polyligne(t, &[v(200.0, 294.0), v(200.0, 270.0), v(440.0, 270.0)], 5.0, VERT);
    ligne(t, v(440.0, 120.0), v(440.0, 330.0), 5.0, VERT);
    for y in [120.0f32, 220.0, 330.0] {
        ligne(t, v(440.0, y), v(478.0, y), 5.0, VERT);
    }
}

fn d_instrument(t: &mut Toile, tm: f32, i: Instr) {
    match i {
        Instr::Anemo => f_anemo(t, v(410.0, 205.0), 165.0, 95.0 + 30.0 * (tm * 0.6).sin()),
        Instr::Arcs => {
            f_anemo(t, v(250.0, 210.0), 165.0, 110.0);
            for (k, col) in [BLANC, VERT, JAUNE, ROUGE].into_iter().enumerate() {
                let y = 120.0 + k as f32 * 60.0;
                rect(t, 468.0, y - 6.0, 502.0, y + 6.0, col, 1.5, ENCRE);
            }
        }
        Instr::Alti => {
            f_alti(t, v(270.0, 205.0), 165.0, 1500.0 + 900.0 * (tm * 0.25).sin());
            for row in 0..9 {
                let y = 380.0 - row as f32 * 40.0;
                let pas = 14.0 + row as f32 * 7.0;
                let mut x = 560.0;
                while x < 760.0 {
                    t.disque(v(x, y), 3.0, BLEU, 1.0);
                    x += pas;
                }
            }
            fleche(t, v(792.0, 380.0), v(792.0, 70.0), 3.0, ENCRE);
        }
        Instr::Vario => f_vario(t, v(410.0, 210.0), 165.0, 900.0 * (tm * 0.5).sin()),
        Instr::Compas => f_compas(t, v(410.0, 200.0), 230.0, 90.0 + 22.0 * (tm * 1.7).sin() + 8.0 * (tm * 3.1).sin()),
        Instr::HorizonCap => {
            f_horizon(t, v(240.0, 200.0), 150.0, 25.0 * (tm * 0.6).sin(), 6.0 * (tm * 0.4).sin());
            f_cap(t, v(580.0, 200.0), 150.0, 40.0 + tm * 4.0);
        }
        Instr::Bille => f_bille(t, v(410.0, 205.0), 165.0, (tm * 0.5).sin(), 0.8 * (tm * 0.9 + 1.0).sin()),
    }
}

fn d_calages(t: &mut Toile) {
    rect(t, 0.0, 360.0, 170.0, 420.0, EAU, 0.0, ENCRE);
    forme(t, &[v(170.0, 360.0), v(230.0, 300.0), v(820.0, 300.0), v(820.0, 420.0), v(170.0, 420.0)], [0.55, 0.42, 0.25], 2.0, TERRE);
    ligne(t, v(600.0, 300.0), v(760.0, 300.0), 6.0, GRIS);
    tiret(t, v(170.0, 360.0), v(820.0, 360.0), 1.5, EAU);
    tiret(t, v(0.0, 395.0), v(820.0, 395.0), 2.0, ORANGE);
    avion_profil(t, &Rep { c: v(420.0, 80.0), u: 15.0, a: 0.0 }, &[], 0.0, 0.0, Train::Aucun);
    tiret(t, v(280.0, 96.0), v(560.0, 96.0), 1.0, GRIS);
    double_fleche(t, v(300.0, 98.0), v(300.0, 300.0), 2.5, BLEU);
    double_fleche(t, v(420.0, 98.0), v(420.0, 360.0), 2.5, VERT);
    double_fleche(t, v(540.0, 98.0), v(540.0, 395.0), 2.5, ORANGE);
}

fn d_gyro(t: &mut Toile, tm: f32) {
    let c = v(330.0, 210.0);
    let bascule = 0.6 * (tm * 0.7).sin();
    ellipse(t, c, 170.0, (170.0 * (bascule + 0.5).cos().abs()).max(25.0), 4.0, GRIS);
    let pts: Vec<Vec2> = (0..48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            c + v(120.0 * a.cos(), 40.0 * a.sin())
        })
        .collect();
    forme(t, &pts, PALE, 3.0, ENCRE);
    for k in 0..8 {
        let a = tm * 6.0 + k as f32 * std::f32::consts::FRAC_PI_4;
        if a.sin() > 0.0 {
            t.disque(c + v(120.0 * a.cos(), 40.0 * a.sin()), 6.0, ORANGE, 1.0);
        }
    }
    fleche(t, c + v(0.0, 150.0), c - v(0.0, 170.0), 4.0, ROUGE);
}

fn d_efis(t: &mut Toile, tm: f32) {
    let c = v(410.0, 185.0);
    let b = (12.0 * (tm * 0.5).sin()).to_radians();
    let (dir, nrm) = (v(b.cos(), -b.sin()), v(b.sin(), b.cos()));
    rect(t, 220.0, 40.0, 600.0, 330.0, CIEL, 0.0, ENCRE);
    forme(t, &[c - dir * 500.0, c + dir * 500.0, c + dir * 500.0 + nrm * 500.0, c - dir * 500.0 + nrm * 500.0], TERRE, 0.0, ENCRE);
    ligne(t, c - dir * 400.0, c + dir * 400.0, 2.5, BLANC);
    for k in [-2.0f32, -1.0, 1.0, 2.0] {
        let m = c - nrm * k * 32.0;
        ligne(t, m - dir * 30.0, m + dir * 30.0, 1.5, BLANC);
    }
    // Cache : cadre de l'écran autour de l'horizon.
    rect(t, 100.0, 25.0, 220.0, 395.0, NOIR, 0.0, ENCRE);
    rect(t, 600.0, 25.0, 720.0, 395.0, NOIR, 0.0, ENCRE);
    rect(t, 220.0, 25.0, 600.0, 40.0, NOIR, 0.0, ENCRE);
    rect(t, 220.0, 330.0, 600.0, 395.0, NOIR, 0.0, ENCRE);
    polyligne(t, &[v(100.0, 25.0), v(720.0, 25.0), v(720.0, 395.0), v(100.0, 395.0), v(100.0, 25.0)], 3.0, GRIS);
    ligne(t, c + v(-80.0, 0.0), c + v(-25.0, 0.0), 5.0, ORANGE);
    ligne(t, c + v(25.0, 0.0), c + v(80.0, 0.0), 5.0, ORANGE);
    t.disque(c, 5.0, ORANGE, 1.0);
    // Bandes de vitesse et d'altitude qui défilent.
    for (x0, x1, vitesse) in [(130.0f32, 205.0f32, 6.0f32), (615.0, 690.0, -10.0)] {
        rect(t, x0, 50.0, x1, 320.0, [0.06, 0.065, 0.08], 1.0, GRIS);
        let off = (tm * vitesse).rem_euclid(30.0);
        let mut y = 50.0 + off;
        while y < 320.0 {
            ligne(t, v(x1 - 14.0, y), v(x1, y), 1.5, BLANC);
            y += 30.0;
        }
        rect(t, x0 - 6.0, 170.0, x1 + 6.0, 200.0, NOIR, 2.0, BLANC);
    }
    // Arc de cap.
    let cc = v(410.0, 470.0);
    arc(t, cc, 110.0, 50.0, 130.0, 2.0, BLANC);
    for k in 0..9 {
        let a = 50.0 + k as f32 * 10.0 + (tm * 3.0) % 10.0;
        ligne(t, sur(cc, 110.0, a), sur(cc, 98.0, a), 1.5, BLANC);
    }
    ligne(t, sur(cc, 122.0, 90.0), sur(cc, 100.0, 90.0), 3.0, ORANGE);
}

// ---------------------------------------------------------------------------
// Circuit électrique.
// ---------------------------------------------------------------------------

fn d_electrique(t: &mut Toile, tm: f32, f: Elec) {
    let panne = f == Elec::Panne;
    // Moteur, courroie, alternateur.
    rect(t, 40.0, 50.0, 150.0, 130.0, GRIS, 2.0, ENCRE);
    ligne(t, v(150.0, 72.0), v(222.0, 60.0), 2.5, ENCRE);
    ligne(t, v(150.0, 108.0), v(222.0, 120.0), 2.5, ENCRE);
    let alt = v(225.0, 90.0);
    t.disque(alt, 32.0, PALE, 1.0);
    t.cercle(alt, 32.0, 2.0, ENCRE, 1.0, false);
    let mut prev = alt + v(-16.0, 0.0);
    for i in 1..=16 {
        let x = -16.0 + 2.0 * i as f32;
        let p = alt + v(x, -7.0 * (x * 0.4).sin());
        ligne(t, prev, p, 2.0, ENCRE);
        prev = p;
    }
    if panne {
        ligne(t, alt + v(-26.0, -26.0), alt + v(26.0, 26.0), 5.0, ROUGE);
        ligne(t, alt + v(-26.0, 26.0), alt + v(26.0, -26.0), 5.0, ROUGE);
    }
    // Batterie.
    rect(t, 180.0, 262.0, 270.0, 322.0, PALE, 2.0, ENCRE);
    rect(t, 192.0, 252.0, 208.0, 262.0, ENCRE, 0.0, ENCRE);
    rect(t, 242.0, 252.0, 258.0, 262.0, ENCRE, 0.0, ENCRE);
    ligne(t, v(194.0, 285.0), v(206.0, 285.0), 2.5, ROUGE);
    ligne(t, v(200.0, 279.0), v(200.0, 291.0), 2.5, ROUGE);
    ligne(t, v(244.0, 285.0), v(256.0, 285.0), 2.5, ENCRE);
    // Master.
    rect(t, 320.0, 172.0, 360.0, 208.0, CLAIR, 2.0, ENCRE);
    ligne(t, v(328.0, 198.0), v(352.0, 180.0), 4.0, ENCRE);
    // Fils.
    let f_alt = [alt + v(32.0, 0.0), v(300.0, 90.0), v(300.0, 182.0), v(320.0, 182.0)];
    let f_bat = [v(250.0, 252.0), v(250.0, 230.0), v(300.0, 230.0), v(300.0, 198.0), v(320.0, 198.0)];
    let f_bus = [v(360.0, 190.0), v(400.0, 190.0)];
    polyligne(t, &f_alt, 3.0, ENCRE);
    polyligne(t, &f_bat, 3.0, ENCRE);
    polyligne(t, &f_bus, 3.0, ENCRE);
    ligne(t, v(400.0, 190.0), v(780.0, 190.0), 9.0, METAL);
    // Consommateurs, chacun derrière son disjoncteur.
    let xs = [450.0f32, 540.0, 632.0, 726.0];
    let alimente = |i: usize| !panne || i == 0 || i == 2;
    for (i, &x) in xs.iter().enumerate() {
        ligne(t, v(x, 190.0), v(x, 221.0), 3.0, ENCRE);
        ligne(t, v(x, 239.0), v(x, 290.0), 3.0, ENCRE);
        t.disque(v(x, 230.0), 9.0, if alimente(i) { ENCRE } else { BLANC }, 1.0);
        t.cercle(v(x, 230.0), 9.0, 2.0, ENCRE, 1.0, false);
    }
    rect(t, 420.0, 290.0, 480.0, 330.0, NOIR, 2.0, ENCRE);
    rect(t, 428.0, 300.0, 472.0, 312.0, [0.10, 0.60, 0.15], 0.0, ENCRE);
    t.disque(v(540.0, 310.0), 18.0, JAUNE, 1.0);
    t.cercle(v(540.0, 310.0), 18.0, 2.0, ENCRE, 1.0, false);
    lunette(t, v(632.0, 312.0), 20.0);
    aiguille(t, v(632.0, 312.0), 16.0, 60.0, 2.0, BLANC);
    rect(t, 696.0, 298.0, 756.0, 326.0, PALE, 2.0, ENCRE);
    ligne(t, v(736.0, 312.0), v(760.0, 326.0), 4.0, GRIS);
    if panne {
        for i in [1usize, 3] {
            t.disque(v(xs[i], 312.0), 36.0, FOND, 0.75);
        }
    }
    // Ampèremètre.
    let (ca, ra) = if f == Elec::Mesure { (v(105.0, 290.0), 62.0) } else { (v(105.0, 300.0), 42.0) };
    f_amp(t, ca, ra, if panne { -0.6 } else { 0.4 });
    // Courant qui circule.
    if !panne {
        courant(t, &f_alt, tm, ORANGE);
    }
    let bat: Vec<Vec2> = if panne { f_bat.to_vec() } else { f_bat.iter().rev().copied().collect() };
    courant(t, &bat, tm, ORANGE);
    courant(t, &f_bus, tm, ORANGE);
    courant(t, &[v(400.0, 190.0), v(780.0, 190.0)], tm, ORANGE);
    for (i, &x) in xs.iter().enumerate() {
        if alimente(i) {
            courant(t, &[v(x, 190.0), v(x, 290.0)], tm, ORANGE);
        }
    }
    match f {
        Elec::Alternateur => halo(t, 30.0, 40.0, 265.0, 130.0),
        Elec::Batterie => halo(t, 170.0, 245.0, 280.0, 332.0),
        Elec::Consommateurs => halo(t, 410.0, 280.0, 770.0, 340.0),
        Elec::Distribution => {
            halo(t, 312.0, 164.0, 368.0, 216.0);
            halo(t, 396.0, 176.0, 786.0, 248.0);
        }
        Elec::Mesure => halo(t, ca.x - ra - 12.0, ca.y - ra - 12.0, ca.x + ra + 12.0, ca.y + ra + 12.0),
        Elec::Tout | Elec::Panne => {}
    }
}

// ---------------------------------------------------------------------------
// Groupe motopropulseur.
// ---------------------------------------------------------------------------

fn d_moteur4t(t: &mut Toile, tm: f32) {
    let f = (tm / 8.0).fract() * 4.0;
    let k = (f.floor() as usize).min(3);
    let s = f - k as f32;
    let sm = s * s * (3.0 - 2.0 * s);
    let (yh, yb) = (120.0, 250.0);
    let yp = if k % 2 == 0 { yh + (yb - yh) * sm } else { yb - (yb - yh) * sm };
    let (x0, x1) = (300.0, 460.0);
    let gaz = match k {
        0 => [0.45, 0.65, 0.95],
        1 => [0.25, 0.45, 0.85],
        2 => [1.0, 0.55, 0.15],
        _ => [0.42, 0.42, 0.45],
    };
    rect(t, x0 + 3.0, 63.0, x1 - 3.0, yp, gaz, 0.0, ENCRE);
    ligne(t, v(x0, 60.0), v(x0, 320.0), 6.0, ENCRE);
    ligne(t, v(x1, 60.0), v(x1, 320.0), 6.0, ENCRE);
    ligne(t, v(x0, 60.0), v(x1, 60.0), 6.0, ENCRE);
    rect(t, x0 + 4.0, yp, x1 - 4.0, yp + 50.0, METAL, 2.0, ENCRE);
    let cv = v(380.0, 380.0);
    let th = std::f32::consts::PI * (k as f32 + sm);
    let pin = cv + v(35.0 * th.sin(), -35.0 * th.cos());
    t.cercle(cv, 35.0, 2.0, GRIS, 1.0, false);
    ligne(t, v(380.0, yp + 25.0), pin, 8.0, METAL);
    t.disque(pin, 8.0, ENCRE, 1.0);
    // Soupapes (admission à gauche, échappement à droite) et conduits.
    for (x, ouverte) in [(330.0f32, k == 0), (430.0, k == 3)] {
        let y = if ouverte { 74.0 } else { 60.0 };
        ligne(t, v(x, 30.0), v(x, y), 3.0, ENCRE);
        ligne(t, v(x - 14.0, y), v(x + 14.0, y), 5.0, ENCRE);
    }
    if k == 0 {
        fleche(t, v(240.0, 40.0), v(320.0, 70.0), 3.0, BLEU);
    }
    if k == 3 {
        fleche(t, v(440.0, 70.0), v(520.0, 40.0), 3.0, GRIS);
    }
    ligne(t, v(380.0, 34.0), v(380.0, 62.0), 5.0, ENCRE);
    if k == 2 && s < 0.25 {
        etincelle(t, v(380.0, 70.0), 14.0);
    }
    fleche(t, v(505.0, 100.0 + k as f32 * 60.0), v(544.0, 100.0 + k as f32 * 60.0), 4.0, ORANGE);
}

fn d_helice(t: &mut Toile, tm: f32) {
    tiret(t, v(410.0, 30.0), v(410.0, 390.0), 1.0, PALE);
    let c = v(220.0, 210.0);
    t.cercle(c, 150.0, 1.5, PALE, 1.0, true);
    let th = tm * 5.0;
    for k in 0..2 {
        let a = th + k as f32 * std::f32::consts::PI;
        let dir = v(a.cos(), a.sin());
        let perp = v(-dir.y, dir.x);
        forme(t, &[c + perp * 10.0, c + dir * 150.0 + perp * 6.0, c + dir * 150.0 - perp * 6.0, c - perp * 10.0], PALE, 2.0, ENCRE);
    }
    t.disque(c, 18.0, GRIS, 1.0);
    for (y, pas) in [(140.0f32, 12.0f32), (300.0, 38.0)] {
        let cs = v(600.0, y);
        tiret(t, v(470.0, y), v(760.0, y), 1.5, GRIS);
        forme(t, &profil_pts(cs, 150.0, pas, 0.03), PALE, 2.0, ENCRE);
        fleche(t, v(740.0, y + 22.0), v(670.0, y + 22.0), 2.5, BLEU);
        fleche(t, cs - v(0.0, 8.0), cs - v(0.0, 62.0), 4.0, VERT);
    }
}

fn d_carburant(t: &mut Toile, tm: f32) {
    let r = Rep { c: v(300.0, 215.0), u: 36.0, a: 0.0 };
    avion_dessus(t, &r, &[]);
    for s in [-1.0f32, 1.0] {
        forme(t, &r.ps(&[(1.0 * s, 2.25), (4.2 * s, 2.25), (4.2 * s, 1.55), (1.0 * s, 1.55)]), ESSENCE, 2.0, BLEU);
    }
    let (sel, pompe, mot) = (r.p(0.0, 1.2), r.p(0.0, 2.9), r.p(0.0, 3.8));
    let lignes = [vec![r.p(-1.2, 1.9), r.p(-0.3, 1.2), sel], vec![r.p(1.2, 1.9), r.p(0.3, 1.2), sel], vec![sel, pompe, mot]];
    for l in &lignes {
        polyligne(t, l, 4.0, BLEU);
    }
    for l in &lignes {
        courant(t, l, tm, BLANC);
    }
    t.disque(sel, 9.0, ORANGE, 1.0);
    t.disque(pompe, 8.0, ENCRE, 1.0);
    t.disque(mot, 8.0, GRIS, 1.0);
    tiret(t, v(540.0, 30.0), v(540.0, 390.0), 1.0, PALE);
    f_jauge(t, v(660.0, 120.0), 60.0, 0.7);
    let cs = v(660.0, 300.0);
    t.disque(cs, 55.0, CLAIR, 1.0);
    t.cercle(cs, 55.0, 2.0, ENCRE, 1.0, false);
    for a in [90.0f32, 180.0, 0.0, 270.0] {
        ligne(t, sur(cs, 55.0, a), sur(cs, 66.0, a), 3.0, ENCRE);
    }
    ligne(t, cs + v(0.0, 18.0), cs - v(0.0, 48.0), 12.0, ENCRE);
}

fn d_purge(t: &mut Toile, tm: f32) {
    rect(t, 150.0, 90.0, 560.0, 300.0, CLAIR, 3.0, ENCRE);
    rect(t, 153.0, 150.0, 557.0, 297.0, ESSENCE, 0.0, ENCRE);
    rect(t, 153.0, 278.0, 557.0, 297.0, EAU, 0.0, ENCRE);
    for i in 0..6 {
        t.disque(v(200.0 + i as f32 * 60.0, 270.0), 6.0, EAU, 1.0);
    }
    rect(t, 360.0, 300.0, 400.0, 322.0, METAL, 2.0, ENCRE);
    let f = (tm * 0.8).fract();
    t.disque(v(380.0, 330.0 + f * 40.0), 6.0, EAU, 1.0);
    forme(t, &[v(330.0, 370.0), v(430.0, 370.0), v(420.0, 415.0), v(340.0, 415.0)], CLAIR, 2.0, GRIS);
    rect(t, 337.0, 385.0, 423.0, 400.0, ESSENCE, 0.0, ENCRE);
    rect(t, 340.0, 400.0, 420.0, 413.0, EAU, 0.0, ENCRE);
}

fn d_allumage(t: &mut Toile, tm: f32) {
    let xs = [260.0f32, 370.0, 480.0, 590.0];
    rect(t, 60.0, 70.0, 170.0, 120.0, METAL, 2.0, ENCRE);
    rect(t, 60.0, 300.0, 170.0, 350.0, METAL, 2.0, ENCRE);
    for x in xs {
        polyligne(t, &[v(170.0, 95.0), v(x, 95.0), v(x, 141.0)], 2.0, BLEU);
        polyligne(t, &[v(170.0, 325.0), v(x, 325.0), v(x, 279.0)], 2.0, VERT);
    }
    for x in xs {
        rect(t, x - 40.0, 150.0, x + 40.0, 270.0, PALE, 2.0, ENCRE);
        t.disque(v(x, 150.0), 9.0, ENCRE, 1.0);
        t.disque(v(x, 270.0), 9.0, ENCRE, 1.0);
    }
    let ordre = [0usize, 2, 3, 1];
    let i = ordre[(tm * 2.5) as usize % 4];
    if (tm * 2.5).fract() < 0.4 {
        rect(t, xs[i] - 37.0, 160.0, xs[i] + 37.0, 260.0, [1.0, 0.70, 0.30], 0.0, ENCRE);
        etincelle(t, v(xs[i], 150.0), 18.0);
        etincelle(t, v(xs[i], 270.0), 18.0);
    }
}

fn d_carburateur(t: &mut Toile, tm: f32, givre: bool) {
    let haut = [v(80.0, 120.0), v(290.0, 120.0), v(410.0, 170.0), v(530.0, 120.0), v(740.0, 120.0)];
    let bas = [v(80.0, 300.0), v(290.0, 300.0), v(410.0, 250.0), v(530.0, 300.0), v(740.0, 300.0)];
    let mut dedans = haut.to_vec();
    dedans.extend(bas.iter().rev());
    forme(t, &dedans, CLAIR, 0.0, ENCRE);
    polyligne(t, &haut, 6.0, ENCRE);
    polyligne(t, &bas, 6.0, ENCRE);
    for j in 0..3 {
        let y = 165.0 + j as f32 * 45.0;
        let off = (tm * 60.0 + j as f32 * 30.0) % 120.0;
        fleche(t, v(90.0 + off, y), v(140.0 + off, y), 3.0, BLEU);
    }
    rect(t, 360.0, 330.0, 460.0, 395.0, CLAIR, 2.0, ENCRE);
    rect(t, 363.0, 355.0, 457.0, 392.0, ESSENCE, 0.0, ENCRE);
    ligne(t, v(410.0, 355.0), v(410.0, 252.0), 4.0, ENCRE);
    for k in 0..10 {
        let x = 418.0 + k as f32 * 9.0 + 4.0 * (tm * 7.0 + k as f32).sin();
        t.disque(v(x, 240.0 - (k % 3) as f32 * 9.0), 3.0, ESSENCE, 1.0);
    }
    let cp = v(620.0, 210.0);
    let a = 55f32.to_radians();
    let d = v(a.cos(), -a.sin()) * 85.0;
    ligne(t, cp - d, cp + d, 6.0, ENCRE);
    t.disque(cp, 6.0, ENCRE, 1.0);
    fleche(t, v(680.0, 210.0), v(790.0, 210.0), 4.0, GRIS);
    if givre {
        for seg in [haut, bas] {
            for k in 0..10 {
                if let Some((p, _)) = le_long(&seg[1..4], 20.0 + k as f32 * 24.0) {
                    // Givre collé à la paroi, côté intérieur du conduit.
                    let q = p + v(0.0, if seg[0].y < 200.0 { 8.0 } else { -8.0 });
                    t.disque(q, 7.0, [0.85, 0.93, 1.0], 1.0);
                    t.cercle(q, 7.0, 1.5, CIEL, 1.0, false);
                }
            }
        }
        for k in -2..=2 {
            let q = cp + d * (k as f32 * 0.35) + v(6.0, 6.0);
            t.disque(q, 6.0, [0.85, 0.93, 1.0], 1.0);
            t.cercle(q, 6.0, 1.5, CIEL, 1.0, false);
        }
        fleche(t, v(150.0, 405.0), v(150.0, 310.0), 5.0, ORANGE);
    } else {
        ligne(t, v(470.0, 370.0), v(540.0, 370.0), 3.0, ROUGE);
        t.disque(v(545.0, 370.0), 10.0, ROUGE, 1.0);
    }
}

fn d_refroidissement(t: &mut Toile, tm: f32) {
    rect(t, 150.0, 80.0, 250.0, 340.0, PALE, 2.0, ENCRE);
    for k in 0..10 {
        let y = 95.0 + k as f32 * 24.0;
        rect(t, 110.0, y, 290.0, y + 8.0, METAL, 1.0, ENCRE);
    }
    for k in [0usize, 3, 6, 9] {
        let y = 107.0 + k as f32 * 24.0;
        let off = (tm * 70.0 + k as f32 * 10.0) % 60.0;
        fleche(t, v(30.0 + off, y), v(70.0 + off, y), 3.0, BLEU);
        fleche(t, v(300.0 + off, y), v(340.0 + off, y), 3.0, ORANGE);
    }
    // Circuit d'huile.
    rect(t, 460.0, 100.0, 640.0, 220.0, PALE, 2.0, ENCRE);
    rect(t, 460.0, 320.0, 640.0, 380.0, CLAIR, 2.0, ENCRE);
    rect(t, 463.0, 345.0, 637.0, 377.0, HUILE, 0.0, ENCRE);
    rect(t, 700.0, 150.0, 780.0, 230.0, METAL, 2.0, ENCRE);
    let mut y = 160.0;
    while y < 228.0 {
        ligne(t, v(702.0, y), v(778.0, y), 1.5, ENCRE);
        y += 10.0;
    }
    t.disque(v(740.0, 350.0), 18.0, GRIS, 1.0);
    t.cercle(v(740.0, 350.0), 18.0, 2.0, ENCRE, 1.0, false);
    let aller = [v(640.0, 350.0), v(722.0, 350.0)];
    let monte = [v(740.0, 332.0), v(740.0, 230.0)];
    let radiateur = [v(740.0, 150.0), v(740.0, 130.0), v(640.0, 130.0)];
    let retour = [v(490.0, 220.0), v(490.0, 320.0)];
    for l in [&aller[..], &monte[..], &radiateur[..], &retour[..]] {
        polyligne(t, l, 5.0, HUILE);
        courant(t, l, tm, ENCRE);
    }
}

fn d_param_moteur(t: &mut Toile) {
    f_tachy(t, v(250.0, 200.0), 150.0, 2400.0);
    f_jauge(t, v(600.0, 120.0), 72.0, 0.55);
    f_jauge(t, v(600.0, 300.0), 72.0, 0.5);
}

// ---------------------------------------------------------------------------
// Phase 2 — Pilotage de base.
// ---------------------------------------------------------------------------

const HERBE_FOND: C = [0.70, 0.82, 0.62];
const BITUME: C = [0.20, 0.21, 0.24];
const TAXI: C = [0.35, 0.36, 0.38];

/// Petit avion vu de côté, sans train ; `a` : assiette (radians, > 0 nez haut).
fn petit_avion(t: &mut Toile, c: Vec2, u: f32, a: f32) {
    avion_profil(t, &Rep { c, u, a }, &[], 0.0, 0.0, Train::Aucun);
}
/// Avion vu de dessus, nez dans la direction `dir` (à l'écran).
fn avion_cap(t: &mut Toile, c: Vec2, u: f32, dir: Vec2, hl: &[P]) {
    let a = (-dir.x).atan2(-dir.y);
    avion_dessus(t, &Rep { c, u, a }, hl);
}
/// Courbe de Bézier quadratique, en pointillé ou en trait plein.
fn bezier(t: &mut Toile, p0: Vec2, c: Vec2, p1: Vec2, ep: f32, col: C, pointille: bool) {
    let mut prev = p0;
    for i in 1..=20 {
        let s = i as f32 / 20.0;
        let q = p0 * (1.0 - s) * (1.0 - s) + c * 2.0 * s * (1.0 - s) + p1 * s * s;
        if pointille {
            tiret(t, prev, q, ep, col);
        } else {
            ligne(t, prev, q, ep, col);
        }
        prev = q;
    }
}
/// Nuage (amas de bulles bordées de gris).
fn nuage(t: &mut Toile, c: Vec2, s: f32) {
    let bulles = [(-1.0f32, 0.2f32, 0.7f32), (0.0, -0.2, 0.9), (1.0, 0.2, 0.7), (0.5, 0.35, 0.6), (-0.5, 0.35, 0.6)];
    for (dx, dy, r) in bulles {
        t.disque(c + v(dx, dy) * s, r * s, [0.62, 0.65, 0.70], 1.0);
    }
    for (dx, dy, r) in bulles {
        t.disque(c + v(dx, dy) * s, r * s - 3.0, BLANC, 1.0);
    }
}

fn d_trajectoires(t: &mut Toile) {
    ligne(t, v(20.0, 380.0), v(800.0, 380.0), 3.0, HERBE);
    let ch = [v(40.0, 380.0), v(330.0, 160.0), v(530.0, 160.0), v(780.0, 380.0)];
    for s in ch.windows(2) {
        tiret(t, s[0], s[1], 2.0, BLEU);
    }
    for s in ch.windows(2) {
        let m = (s[0] + s[1]) * 0.5;
        let d = (s[1] - s[0]).normalize_or_zero();
        petit_avion(t, m - v(0.0, 4.0), 14.0, (-d.y).atan2(d.x));
    }
}

fn d_assiette(t: &mut Toile) {
    let c = v(250.0, 250.0);
    tiret(t, v(40.0, 250.0), v(790.0, 250.0), 1.5, GRIS);
    let (aa, ap) = (15f32, 7f32);
    tiret(t, c, sur(c, 380.0, aa), 2.0, ORANGE);
    fleche(t, c, sur(c, 400.0, ap), 3.0, BLEU);
    arc(t, c, 290.0, 0.0, aa, 3.0, ORANGE);
    arc(t, c, 230.0, 0.0, ap, 3.0, BLEU);
    arc(t, c, 350.0, ap, aa, 3.0, VERT);
    petit_avion(t, c, 32.0, aa.to_radians());
}

fn d_incidence_vitesse(t: &mut Toile) {
    tiret(t, v(410.0, 40.0), v(410.0, 380.0), 1.0, PALE);
    for (x, a, l) in [(210.0f32, 0.03f32, 160.0f32), (610.0, 0.24, 60.0)] {
        tiret(t, v(x - 170.0, 220.0), v(x + 170.0, 220.0), 1.0, GRIS);
        petit_avion(t, v(x, 210.0), 24.0, a);
        fleche(t, v(x - l / 2.0, 300.0), v(x + l / 2.0, 300.0), 5.0, BLEU);
    }
}

fn d_vol(t: &mut Toile, tm: f32, ph: PhaseVol) {
    let (assiette, pente, puissance, fpm): (f32, f32, f32, f32) = match ph {
        PhaseVol::Palier => (0.03, 0.0, 0.65, 0.0),
        PhaseVol::Montee => (0.20, 0.12, 1.0, 700.0),
        PhaseVol::Descente => (-0.10, -0.09, 0.3, -500.0),
    };
    // Le sol défile : l'avion avance.
    ligne(t, v(20.0, 385.0), v(540.0, 385.0), 3.0, HERBE);
    let mut x = 20.0 - (tm * 60.0) % 40.0;
    while x < 540.0 {
        ligne(t, v(x.max(20.0), 393.0), v((x + 14.0).clamp(20.0, 540.0), 393.0), 3.0, HERBE);
        x += 40.0;
    }
    let c = v(300.0, 210.0);
    let d = v(pente.cos(), -pente.sin());
    tiret(t, c - d * 250.0, c + d * 230.0, 1.5, BLEU);
    fleche(t, c + d * 170.0, c + d * 235.0, 3.0, BLEU);
    petit_avion(t, c, 38.0, assiette);
    rect(t, 565.0, 110.0, 595.0, 300.0, CLAIR, 2.0, ENCRE);
    rect(t, 567.0, 298.0 - 186.0 * puissance, 593.0, 298.0, ORANGE, 0.0, ENCRE);
    let ft = match ph {
        PhaseVol::Palier => 2500.0,
        PhaseVol::Montee => 2000.0 + (tm * 70.0) % 1000.0,
        PhaseVol::Descente => 3000.0 - (tm * 50.0) % 1000.0,
    };
    f_alti(t, v(705.0, 110.0), 52.0, ft);
    f_vario(t, v(705.0, 275.0), 52.0, fpm);
}

fn d_finesse(t: &mut Toile) {
    ligne(t, v(20.0, 370.0), v(800.0, 370.0), 3.0, HERBE);
    let (p0, p1) = (v(150.0, 100.0), v(720.0, 370.0));
    tiret(t, p0, p1, 2.0, BLEU);
    petit_avion(t, p0, 16.0, -((p1.y - p0.y) / (p1.x - p0.x)).atan());
    double_fleche(t, v(150.0, 122.0), v(150.0, 368.0), 2.0, ORANGE);
    double_fleche(t, v(152.0, 390.0), v(718.0, 390.0), 2.0, VERT);
}

fn d_virage_dessus(t: &mut Toile, tm: f32) {
    let (c, r) = (v(410.0, 220.0), 150.0);
    t.cercle(c, r, 2.0, BLEU, 1.0, true);
    ligne(t, c - v(8.0, 0.0), c + v(8.0, 0.0), 2.0, ENCRE);
    ligne(t, c - v(0.0, 8.0), c + v(0.0, 8.0), 2.0, ENCRE);
    // Virage à droite : le point tourne dans le sens horaire à l'écran.
    let th = tm * 0.6;
    let p = c + v(th.cos(), th.sin()) * r;
    tiret(t, c, p, 1.2, GRIS);
    avion_cap(t, p, 13.0, v(-th.sin(), th.cos()), &[]);
}

fn d_rayon(t: &mut Toile) {
    let depart = v(260.0, 330.0);
    for (r, col) in [(80.0f32, ORANGE), (190.0, BLEU)] {
        arc(t, depart + v(r, 0.0), r, 180.0, 0.0, 3.0, col);
    }
    avion_cap(t, depart, 11.0, v(0.0, -1.0), &[]);
}

fn d_decrochage_virage(t: &mut Toile) {
    let (x0, y0) = (110.0, 330.0);
    let px = |deg: f32| x0 + deg * 8.0;
    let py = |val: f32| y0 - (val - 1.0) * 225.0;
    let vs = |deg: f32| 1.0 / deg.to_radians().cos().sqrt();
    fleche(t, v(x0, y0 + 30.0), v(x0, 50.0), 2.0, ENCRE);
    fleche(t, v(x0, y0 + 30.0), v(740.0, y0 + 30.0), 2.0, ENCRE);
    tiret(t, v(x0, y0), v(720.0, y0), 1.0, GRIS);
    let mut prev = v(px(0.0), py(1.0));
    for i in 1..=75 {
        let p = v(px(i as f32), py(vs(i as f32)));
        ligne(t, prev, p, 3.5, ROUGE);
        prev = p;
    }
    for d in [30.0f32, 45.0, 60.0] {
        tiret(t, v(px(d), y0 + 30.0), v(px(d), py(vs(d))), 1.2, GRIS);
        t.disque(v(px(d), py(vs(d))), 6.0, ROUGE, 1.0);
    }
}

fn d_bille3(t: &mut Toile) {
    // Trois virages à droite : bille au centre, à l'extérieur (gauche), à l'intérieur (droite).
    for (x, b) in [(150.0f32, 0.0f32), (410.0, -0.8), (670.0, 0.8)] {
        f_bille(t, v(x, 190.0), 100.0, 0.5, b);
    }
}

fn d_roulis_induit(t: &mut Toile) {
    let r = Rep { c: v(410.0, 245.0), u: 34.0, a: -0.2 };
    avion_dessus(t, &r, &[P::Dir]);
    fleche(t, r.p(-4.6, 2.6), r.p(-4.6, 5.0), 5.0, VERT);
    fleche(t, r.p(4.6, 2.6), r.p(4.6, 3.4), 5.0, VERT);
    arc(t, r.c, 175.0, 100.0, 70.0, 3.0, BLEU);
    fleche(t, sur(r.c, 175.0, 78.0), sur(r.c, 175.0, 66.0), 3.0, BLEU);
}

fn d_stabilite(t: &mut Toile) {
    tiret(t, v(410.0, 40.0), v(410.0, 380.0), 1.0, PALE);
    // Girouette : l'avion a le nez décalé à gauche, le vent arrive de face.
    let r = Rep { c: v(205.0, 225.0), u: 26.0, a: 0.25 };
    for x in [140.0f32, 205.0, 270.0] {
        fleche(t, v(x, 50.0), v(x, 88.0), 2.5, BLEU);
    }
    avion_dessus(t, &r, &[P::EmpV, P::Dir]);
    let q = r.p(0.0, -3.9);
    fleche(t, q, q - v(45.0, 0.0), 4.0, ORANGE);
    arc(t, r.c, 130.0, 105.0, 80.0, 3.0, VERT);
    fleche(t, sur(r.c, 130.0, 86.0), sur(r.c, 130.0, 76.0), 3.0, VERT);
    // Effet dièdre : vue arrière, ailes en V, l'avion penché à gauche revient.
    let c2 = v(615.0, 230.0);
    let b = 0.25;
    for s in [-1.0f32, 1.0] {
        ligne(t, pr(c2, b, 0.0, 0.0), pr(c2, b, s * 150.0, 18.0), 7.0, ENCRE);
    }
    ligne(t, pr(c2, b, 0.0, 0.0), pr(c2, b, 0.0, 45.0), 5.0, ENCRE);
    t.disque(c2, 16.0, PALE, 1.0);
    t.cercle(c2, 16.0, 2.0, ENCRE, 1.0, false);
    arc(t, c2, 110.0, 230.0, 200.0, 3.0, VERT);
    fleche(t, sur(c2, 110.0, 206.0), sur(c2, 110.0, 196.0), 3.0, VERT);
}

fn d_effets_moteur(t: &mut Toile, tm: f32) {
    let r = Rep { c: v(360.0, 230.0), u: 34.0, a: 0.0 };
    avion_dessus(t, &r, &[P::EmpV, P::Dir, P::Helice]);
    // Souffle hélicoïdal : une spirale qui s'enroule autour du fuselage vers l'arrière.
    let mut prev: Option<Vec2> = None;
    for i in 0..=120 {
        let y = 4.3 - i as f32 * 0.068;
        let ph = i as f32 * 0.35 - tm * 6.0;
        let p = r.p(0.95 * ph.sin(), y);
        if let Some(q) = prev {
            ligne(t, q, p, if ph.cos() > 0.0 { 2.5 } else { 1.0 }, BLEU);
        }
        prev = Some(p);
    }
    let q = r.p(-0.5, -3.4);
    fleche(t, q - v(40.0, 0.0), q, 4.0, ORANGE);
    arc(t, r.c, 175.0, 80.0, 105.0, 3.0, ROUGE);
    fleche(t, sur(r.c, 175.0, 98.0), sur(r.c, 175.0, 110.0), 3.0, ROUGE);
}

fn d_decollage(t: &mut Toile) {
    rect(t, 20.0, 330.0, 800.0, 342.0, BITUME, 0.0, ENCRE);
    tiret(t, v(20.0, 336.0), v(800.0, 336.0), 1.5, BLANC);
    let ch = [v(150.0, 300.0), v(420.0, 296.0), v(660.0, 190.0)];
    tiret(t, ch[0], ch[1], 1.5, GRIS);
    tiret(t, ch[1], ch[2], 1.5, GRIS);
    avion_profil(t, &Rep { c: v(150.0, 301.0), u: 20.0, a: 0.0 }, &[], 0.0, 0.0, Train::Tricycle);
    avion_profil(t, &Rep { c: v(420.0, 303.0), u: 20.0, a: 0.15 }, &[P::Prof], 0.3, 0.0, Train::Tricycle);
    avion_profil(t, &Rep { c: v(660.0, 190.0), u: 20.0, a: 0.2 }, &[], 0.0, 0.0, Train::Tricycle);
}

fn piste_verticale(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    rect(t, 360.0, 10.0, 460.0, 410.0, BITUME, 0.0, ENCRE);
    tiret(t, v(410.0, 20.0), v(410.0, 340.0), 2.0, BLANC);
    for k in 0..6 {
        let x = 368.0 + k as f32 * 15.0;
        if (x + 4.0 - 410.0).abs() > 6.0 {
            rect(t, x, 378.0, x + 8.0, 402.0, BLANC, 0.0, ENCRE);
        }
    }
}

fn d_piste_dessus(t: &mut Toile, tm: f32, s: ScenePiste) {
    piste_verticale(t);
    match s {
        ScenePiste::Alignement => {
            avion_cap(t, v(410.0, 300.0), 11.0, v(0.0, -1.0), &[]);
            f_cap(t, v(650.0, 200.0), 60.0, 40.0);
        }
        ScenePiste::Axe => {
            let p = v(410.0 + 5.0 * (tm * 1.3).sin(), 250.0);
            avion_cap(t, p, 11.0, v(0.0, -1.0), &[P::Dir]);
            tiret(t, p - v(0.0, 50.0), v(410.0, 25.0), 1.5, JAUNE);
            fleche(t, p - v(0.0, 45.0), p + v(-40.0, -45.0), 3.0, ORANGE);
            fleche(t, p + v(0.0, 50.0), p + v(40.0, 50.0), 3.0, BLEU);
        }
        ScenePiste::VentTravers => {
            for y in [120.0f32, 200.0, 280.0] {
                fleche(t, v(90.0, y), v(200.0, y), 3.0, BLEU);
            }
            // En finale dans l'axe : en crabe (nez dans le vent), puis décrabe.
            let y = 430.0 - (tm / 6.0).fract() * 190.0;
            let k = ((y - 290.0) / 50.0).clamp(0.0, 1.0);
            avion_dessus(t, &Rep { c: v(410.0, y), u: 11.0, a: 0.3 * k }, &[]);
        }
    }
}

fn d_distance_decollage(t: &mut Toile) {
    let barres = [(250.0f32, GRIS), (330.0, ORANGE), (390.0, ROUGE), (320.0, ORANGE), (410.0, ROUGE), (180.0, VERT)];
    for (i, (l, c)) in barres.iter().enumerate() {
        let y = 60.0 + i as f32 * 55.0;
        rect(t, 200.0, y - 14.0, 200.0 + l, y + 14.0, *c, 1.5, ENCRE);
    }
    tiret(t, v(450.0, 35.0), v(450.0, 365.0), 1.5, GRIS);
}

/// Approche : sol, piste à droite, plan (pente exagérée pour être lisible).
const APP_SOL: f32 = 390.0;
fn plan_y(x: f32) -> f32 {
    APP_SOL - 2.0 - (660.0 - x) * 0.3516
}
fn sol_piste(t: &mut Toile) {
    ligne(t, v(20.0, APP_SOL), v(800.0, APP_SOL), 3.0, HERBE);
    rect(t, 600.0, APP_SOL - 4.0, 800.0, APP_SOL + 4.0, BITUME, 0.0, ENCRE);
}

fn d_approche(t: &mut Toile, tm: f32) {
    sol_piste(t);
    let a = v(660.0, APP_SOL - 2.0);
    tiret(t, v(40.0, plan_y(40.0)), a, 2.0, BLEU);
    arc(t, a, 110.0, 180.0 - 19.4, 180.0, 2.5, ORANGE);
    ligne(t, a - v(8.0, 8.0), a + v(8.0, 8.0), 3.0, ORANGE);
    ligne(t, a + v(-8.0, 8.0), a + v(8.0, -8.0), 3.0, ORANGE);
    let x = 60.0 + (tm / 8.0).fract() * 520.0;
    petit_avion(t, v(x, plan_y(x) - 4.0), 13.0, -0.12);
}

fn d_plan_correction(t: &mut Toile) {
    sol_piste(t);
    tiret(t, v(40.0, plan_y(40.0)), v(660.0, APP_SOL - 2.0), 2.0, BLEU);
    let (xh, xm, xb) = (250.0, 400.0, 470.0);
    petit_avion(t, v(xh, plan_y(xh) - 55.0), 12.0, -0.1);
    fleche(t, v(xh + 30.0, plan_y(xh) - 40.0), v(xh + 30.0, plan_y(xh) - 8.0), 3.0, ORANGE);
    petit_avion(t, v(xm, plan_y(xm) - 4.0), 12.0, -0.1);
    petit_avion(t, v(xb, plan_y(xb) + 40.0), 12.0, -0.1);
    fleche(t, v(xb + 30.0, plan_y(xb) + 28.0), v(xb + 30.0, plan_y(xb) + 4.0), 3.0, VERT);
}

fn d_arrondi(t: &mut Toile) {
    sol_piste(t);
    let (p0, p1) = (v(40.0, 150.0), v(430.0, 300.0));
    tiret(t, p0, p1, 2.0, BLEU);
    bezier(t, p1, v(560.0, 352.0), v(640.0, APP_SOL - 12.0), 2.0, BLEU, true);
    for (x, y, a) in [(220.0f32, 216.0f32, -0.08f32), (520.0, 330.0, 0.05), (640.0, APP_SOL - 14.0, 0.14)] {
        petit_avion(t, v(x, y), 13.0, a);
    }
}

fn d_remise_gaz(t: &mut Toile) {
    sol_piste(t);
    let p = v(430.0, 300.0);
    tiret(t, v(40.0, 140.0), p, 2.0, BLEU);
    bezier(t, p, v(520.0, 330.0), v(780.0, 110.0), 3.0, VERT, false);
    petit_avion(t, v(600.0, 240.0), 13.0, 0.3);
    for (y, l) in [(262.0f32, 90.0f32), (300.0, 60.0), (340.0, 30.0)] {
        fleche(t, v(720.0, y), v(720.0 - l, y), 3.0, GRIS);
    }
}

fn d_aerodrome(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    rect(t, 70.0, 140.0, 750.0, 185.0, BITUME, 0.0, ENCRE);
    tiret(t, v(100.0, 162.0), v(720.0, 162.0), 2.0, BLANC);
    rect(t, 150.0, 225.0, 650.0, 243.0, TAXI, 0.0, ENCRE);
    for x in [170.0f32, 410.0, 630.0] {
        rect(t, x - 9.0, 185.0, x + 9.0, 225.0, TAXI, 0.0, ENCRE);
    }
    rect(t, 560.0, 243.0, 600.0, 270.0, TAXI, 0.0, ENCRE);
    rect(t, 480.0, 270.0, 700.0, 350.0, [0.55, 0.56, 0.58], 1.5, ENCRE);
    for x in [520.0f32, 580.0, 640.0] {
        avion_cap(t, v(x, 310.0), 5.0, v(0.0, -1.0), &[]);
    }
    rect(t, 300.0, 275.0, 420.0, 340.0, [0.80, 0.80, 0.82], 2.0, ENCRE);
    rect(t, 712.0, 285.0, 742.0, 345.0, CLAIR, 2.0, ENCRE);
    rect(t, 704.0, 268.0, 750.0, 288.0, CIEL, 2.0, ENCRE);
    ligne(t, v(110.0, 330.0), v(110.0, 280.0), 3.0, ENCRE);
    forme(t, &[v(110.0, 280.0), v(150.0, 288.0), v(150.0, 296.0), v(110.0, 300.0)], ORANGE, 1.5, ENCRE);
}

fn d_tour(t: &mut Toile, tm: f32) {
    tiret(t, v(410.0, 40.0), v(410.0, 380.0), 1.0, PALE);
    ligne(t, v(20.0, 340.0), v(400.0, 340.0), 3.0, HERBE);
    ligne(t, v(420.0, 340.0), v(800.0, 340.0), 3.0, HERBE);
    rect(t, 190.0, 200.0, 230.0, 340.0, CLAIR, 2.0, ENCRE);
    rect(t, 170.0, 160.0, 250.0, 200.0, CIEL, 2.0, ENCRE);
    let ondes = (tm * 40.0) % 40.0;
    for k in 0..3 {
        arc(t, v(210.0, 150.0), 20.0 + ondes + k as f32 * 40.0, 30.0, 150.0, 2.0, BLEU);
    }
    petit_avion(t, v(320.0, 80.0), 12.0, 0.0);
    for (p, dec) in [(v(520.0, 120.0), 0.0f32), (v(690.0, 240.0), 20.0)] {
        petit_avion(t, p, 12.0, 0.0);
        for k in 0..2 {
            t.cercle(p, 25.0 + (ondes + dec) % 40.0 + k as f32 * 40.0, 1.5, ORANGE, 1.0, true);
        }
    }
}

fn d_piste_qfu(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    // Piste orientée au 040° (nord en haut) : 40° à droite de la verticale.
    let c = v(380.0, 230.0);
    let a = 50f32.to_radians();
    let d = v(a.cos(), -a.sin());
    let n = v(-d.y, d.x);
    forme(t, &[c - d * 200.0 - n * 22.0, c + d * 200.0 - n * 22.0, c + d * 200.0 + n * 22.0, c - d * 200.0 + n * 22.0], BITUME, 0.0, ENCRE);
    tiret(t, c - d * 150.0, c + d * 150.0, 2.0, BLANC);
    fleche(t, c - d * 150.0 + n * 60.0, c + d * 20.0 + n * 60.0, 4.0, BLEU);
    // Manche à air : le vent vient du 040, elle pointe vers le 220.
    let m = v(650.0, 300.0);
    ligne(t, m + v(0.0, 40.0), m, 3.0, ENCRE);
    forme(t, &[m + n * 10.0, m - d * 60.0 + n * 4.0, m - d * 60.0 - n * 4.0, m - n * 10.0], ORANGE, 1.5, ENCRE);
    fleche(t, v(740.0, 140.0), v(740.0, 80.0), 3.0, ENCRE);
}

fn fond_circuit(t: &mut Toile) {
    let (rx, lx, yh, yb) = (525.0, 246.0, 55.0, 365.0);
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    rect(t, rx - 20.0, 126.0, rx + 20.0, 302.0, BITUME, 0.0, ENCRE);
    tiret(t, v(rx, 294.0), v(rx, 134.0), 1.6, BLANC);
    let wp = [v(rx, yb), v(rx, yh), v(lx, yh), v(lx, yb), v(rx, yb)];
    for s in wp.windows(2) {
        tiret(t, s[0], s[1], 2.2, [0.25, 0.42, 0.78]);
    }
}

fn d_integration(t: &mut Toile, tm: f32) {
    fond_circuit(t);
    let arrivee = [v(40.0, 60.0), v(246.0, 200.0), v(246.0, 365.0)];
    tiret(t, arrivee[0], arrivee[1], 2.0, ORANGE);
    if let Some((p, u)) = le_long(&arrivee, (tm / 9.0).fract() * longueur(&arrivee)) {
        avion_cap(t, p, 7.0, u, &[P::Fuselage]);
    }
    avion_cap(t, v(385.0, 365.0), 7.0, v(1.0, 0.0), &[]);
}

fn d_papi(t: &mut Toile) {
    rect(t, 60.0, 40.0, 190.0, 390.0, BITUME, 0.0, ENCRE);
    tiret(t, v(125.0, 50.0), v(125.0, 380.0), 2.0, BLANC);
    // Les feux les plus proches de la piste passent au rouge en premier.
    for (i, rouges) in [0usize, 2, 4].into_iter().enumerate() {
        let y = 100.0 + i as f32 * 110.0;
        for k in 0..4 {
            let c = v(260.0 + k as f32 * 50.0, y);
            t.disque(c, 16.0, if k < rouges { ROUGE } else { BLANC }, 1.0);
            t.cercle(c, 16.0, 2.0, GRIS, 1.0, false);
        }
    }
}

fn d_carte_vac(t: &mut Toile) {
    rect(t, 50.0, 15.0, 770.0, 405.0, [0.97, 0.95, 0.88], 2.0, ENCRE);
    for k in 0..4 {
        let y0 = 300.0 + k as f32 * 18.0;
        let mut prev = v(60.0, y0);
        for i in 1..=40 {
            let x = 60.0 + i as f32 * 8.0;
            let p = v(x, y0 + 8.0 * (x * 0.03 + k as f32).sin());
            ligne(t, prev, p, 1.2, [0.55, 0.40, 0.20]);
            prev = p;
        }
    }
    rect(t, 60.0, 25.0, 250.0, 95.0, BLANC, 1.5, ENCRE);
    for (k, y) in [40.0f32, 55.0, 70.0, 85.0].into_iter().enumerate() {
        ligne(t, v(70.0, y), v(220.0 - k as f32 * 25.0, y), 2.0, GRIS);
    }
    polyligne(t, &[v(330.0, 230.0), v(330.0, 130.0), v(610.0, 130.0), v(610.0, 230.0), v(330.0, 230.0)], 2.0, BLEU);
    ligne(t, v(370.0, 230.0), v(570.0, 230.0), 10.0, ENCRE);
    for c in [v(470.0, 60.0), v(470.0, 350.0), v(160.0, 210.0)] {
        t.triangle(c, 10.0, ENCRE, true);
    }
    ligne(t, v(680.0, 310.0), v(680.0, 280.0), 3.0, ROUGE);
    t.triangle(v(680.0, 276.0), 7.0, ROUGE, true);
    for c in [v(240.0, 330.0), v(650.0, 110.0)] {
        rect(t, c.x - 8.0, c.y - 8.0, c.x + 8.0, c.y + 8.0, GRIS, 0.0, ENCRE);
    }
}

fn d_espaces(t: &mut Toile) {
    rect(t, 0.0, 20.0, 820.0, 60.0, [0.70, 0.72, 0.78], 0.0, ENCRE);
    rect(t, 0.0, 60.0, 820.0, 150.0, [0.82, 0.78, 0.95], 0.0, ENCRE);
    let tma = [v(170.0, 150.0), v(650.0, 150.0), v(650.0, 205.0), v(520.0, 205.0), v(520.0, 265.0), v(300.0, 265.0), v(300.0, 205.0), v(170.0, 205.0)];
    forme(t, &tma, [0.55, 0.72, 0.95], 2.0, BLEU);
    rect(t, 340.0, 265.0, 480.0, 380.0, [0.40, 0.60, 0.92], 2.0, BLEU);
    rect(t, 0.0, 380.0, 820.0, 420.0, [0.55, 0.42, 0.25], 0.0, ENCRE);
    rect(t, 385.0, 376.0, 435.0, 382.0, BITUME, 0.0, ENCRE);
    petit_avion(t, v(110.0, 320.0), 10.0, 0.0);
}

fn d_vmc(t: &mut Toile) {
    let p = v(380.0, 240.0);
    nuage(t, v(380.0, 70.0), 50.0);
    nuage(t, v(720.0, 240.0), 50.0);
    tiret(t, v(20.0, 380.0), v(800.0, 380.0), 2.0, HERBE);
    petit_avion(t, p, 18.0, 0.0);
    double_fleche(t, p - v(0.0, 32.0), v(380.0, 122.0), 2.5, BLEU);
    double_fleche(t, p + v(85.0, 0.0), v(640.0, 240.0), 2.5, BLEU);
}

fn d_services(t: &mut Toile) {
    // Contrôle : la tour et un écran radar.
    rect(t, 120.0, 190.0, 160.0, 320.0, CLAIR, 2.0, ENCRE);
    rect(t, 100.0, 150.0, 180.0, 190.0, CIEL, 2.0, ENCRE);
    let radar = v(225.0, 105.0);
    t.disque(radar, 38.0, NOIR, 1.0);
    t.cercle(radar, 38.0, 2.0, VERT, 1.0, false);
    ligne(t, radar, sur(radar, 36.0, 50.0), 2.0, VERT);
    t.disque(radar + v(18.0, -12.0), 4.0, VERT, 1.0);
    // Information : une antenne qui renseigne.
    ligne(t, v(410.0, 320.0), v(410.0, 140.0), 4.0, ENCRE);
    ligne(t, v(380.0, 320.0), v(410.0, 200.0), 2.0, ENCRE);
    ligne(t, v(440.0, 320.0), v(410.0, 200.0), 2.0, ENCRE);
    for k in 1..=3 {
        arc(t, v(410.0, 140.0), k as f32 * 22.0, 20.0, 160.0, 2.0, BLEU);
    }
    t.disque(v(480.0, 120.0), 22.0, BLEU, 1.0);
    ligne(t, v(480.0, 113.0), v(480.0, 132.0), 4.0, BLANC);
    t.disque(v(480.0, 104.0), 3.0, BLANC, 1.0);
    // Alerte : une bouée de sauvetage.
    let b = v(680.0, 220.0);
    t.disque(b, 70.0, ROUGE, 1.0);
    t.disque(b, 38.0, FOND, 1.0);
    for k in 0..4 {
        let a = 45.0 + k as f32 * 90.0;
        forme(t, &[sur(b, 40.0, a - 12.0), sur(b, 68.0, a - 12.0), sur(b, 68.0, a + 12.0), sur(b, 40.0, a + 12.0)], BLANC, 0.0, ENCRE);
    }
}

fn d_survol(t: &mut Toile) {
    ligne(t, v(20.0, 370.0), v(800.0, 370.0), 3.0, HERBE);
    for (i, h) in [70.0f32, 110.0, 90.0, 140.0, 80.0, 120.0, 95.0].into_iter().enumerate() {
        let x = 70.0 + i as f32 * 38.0;
        rect(t, x, 370.0 - h, x + 32.0, 370.0, [0.55, 0.56, 0.60], 1.5, ENCRE);
    }
    for x in [500.0f32, 560.0, 650.0, 740.0] {
        ligne(t, v(x, 370.0), v(x, 352.0), 3.0, TERRE);
        t.disque(v(x, 345.0), 12.0, HERBE, 1.0);
    }
    petit_avion(t, v(190.0, 80.0), 14.0, 0.0);
    petit_avion(t, v(620.0, 210.0), 14.0, 0.0);
    double_fleche(t, v(190.0, 100.0), v(190.0, 228.0), 2.5, ORANGE);
    double_fleche(t, v(620.0, 230.0), v(620.0, 368.0), 2.5, BLEU);
}

fn d_priorites(t: &mut Toile, tm: f32) {
    // Deux avions de face : chacun dégage vers sa droite.
    let a = [v(60.0, 200.0), v(300.0, 200.0), v(520.0, 300.0), v(760.0, 300.0)];
    let b = [v(760.0, 220.0), v(520.0, 220.0), v(300.0, 120.0), v(60.0, 120.0)];
    for ch in [&a[..], &b[..]] {
        for s in ch.windows(2) {
            tiret(t, s[0], s[1], 1.5, GRIS);
        }
    }
    let f = (tm / 7.0).fract();
    for (ch, piece_vue) in [(&a[..], P::Fuselage), (&b[..], P::Aile)] {
        if let Some((p, u)) = le_long(ch, f * longueur(ch)) {
            avion_cap(t, p, 9.0, u, &[piece_vue]);
        }
    }
}

// ---------------------------------------------------------------------------
// Phase 3 — Navigation.
// ---------------------------------------------------------------------------

const PAPIER: C = [0.97, 0.95, 0.88];
const RELIEF: C = [0.82, 0.70, 0.48];

fn papier(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, PAPIER, 0.0, ENCRE);
}
fn pts_bezier(p0: Vec2, c: Vec2, p1: Vec2, n: usize) -> Vec<Vec2> {
    (0..=n)
        .map(|i| {
            let s = i as f32 / n as f32;
            p0 * (1.0 - s) * (1.0 - s) + c * 2.0 * s * (1.0 - s) + p1 * s * s
        })
        .collect()
}
fn horloge(t: &mut Toile, c: Vec2, r: f32, h: f32, m: f32) {
    t.disque(c, r, BLANC, 1.0);
    t.cercle(c, r, 3.0, ENCRE, 1.0, false);
    for k in 0..12 {
        let a = 90.0 - k as f32 * 30.0;
        ligne(t, sur(c, r - 4.0, a), sur(c, r - 14.0, a), 2.5, ENCRE);
    }
    ligne(t, c, sur(c, r * 0.5, 90.0 - ((h % 12.0) + m / 60.0) * 30.0), 6.0, ENCRE);
    ligne(t, c, sur(c, r * 0.8, 90.0 - m * 6.0), 3.0, ENCRE);
    t.disque(c, 6.0, ENCRE, 1.0);
}
/// Ville sur une carte (tache jaune).
fn ville(t: &mut Toile, c: Vec2, s: f32) {
    let p = [v(-30.0, -5.0), v(25.0, -10.0), v(40.0, 15.0), v(5.0, 30.0), v(-32.0, 18.0)];
    let pts: Vec<Vec2> = p.iter().map(|&q| c + q * s).collect();
    forme(t, &pts, JAUNE, 1.5, ENCRE);
}

fn d_carte_vfr(t: &mut Toile, echelle: bool) {
    papier(t);
    forme(t, &[v(560.0, 40.0), v(700.0, 20.0), v(800.0, 90.0), v(780.0, 200.0), v(640.0, 170.0), v(580.0, 110.0)], RELIEF, 0.0, ENCRE);
    polyligne(t, &pts_bezier(v(0.0, 340.0), v(300.0, 260.0), v(820.0, 380.0), 30), 8.0, EAU);
    polyligne(t, &[v(60.0, 40.0), v(260.0, 180.0), v(420.0, 230.0), v(760.0, 400.0)], 3.0, ROUGE);
    tiret(t, v(0.0, 200.0), v(820.0, 240.0), 2.5, ENCRE);
    ville(t, v(560.0, 262.0), 1.0);
    t.cercle(v(470.0, 120.0), 90.0, 3.0, BLEU, 1.0, true);
    t.cercle(v(470.0, 120.0), 16.0, 3.0, BLEU, 1.0, false);
    ligne(t, v(459.0, 129.0), v(481.0, 111.0), 4.0, BLEU);
    ligne(t, v(740.0, 300.0), v(740.0, 272.0), 2.5, ENCRE);
    t.triangle(v(740.0, 268.0), 7.0, ENCRE, true);
    if echelle {
        for k in 0..5 {
            let x = 60.0 + k as f32 * 60.0;
            rect(t, x, 360.0, x + 60.0, 374.0, if k % 2 == 0 { ENCRE } else { BLANC }, 1.5, ENCRE);
        }
    }
}

fn d_globe(t: &mut Toile) {
    let (c, r) = (v(300.0, 210.0), 170.0);
    t.disque(c, r, [0.45, 0.68, 0.92], 1.0);
    for lon in [-60.0f32, -30.0, 30.0, 60.0] {
        ellipse(t, c, r * lon.to_radians().sin().abs(), r, 1.2, BLANC);
    }
    for lat in [-60.0f32, -30.0, 30.0, 60.0] {
        let (y, hw) = (c.y - r * lat.to_radians().sin(), r * lat.to_radians().cos());
        ligne(t, v(c.x - hw, y), v(c.x + hw, y), 1.2, BLANC);
    }
    ligne(t, v(c.x - r, c.y), v(c.x + r, c.y), 3.0, ROUGE);
    ligne(t, c - v(0.0, r), c + v(0.0, r), 3.0, VERT);
    t.cercle(c, r, 2.5, ENCRE, 1.0, false);
    // Un point à 45° N, 30° E : sa latitude (orange) et sa longitude (bleu).
    let rx = r * 0.5;
    ligne(t, c, v(c.x + rx, c.y), 4.0, BLEU);
    let mut prev = v(c.x + rx, c.y);
    for i in 1..=15 {
        let th = (i as f32 * 3.0).to_radians();
        let p = v(c.x + rx * th.cos(), c.y - r * th.sin());
        ligne(t, prev, p, 4.0, ORANGE);
        prev = p;
    }
    t.disque(prev, 7.0, ORANGE, 1.0);
}

fn d_declinaison(t: &mut Toile) {
    let c = v(280.0, 300.0);
    fleche(t, c, c - v(0.0, 240.0), 4.0, ENCRE);
    fleche(t, c, sur(c, 235.0, 78.0), 4.0, ROUGE);
    arc(t, c, 150.0, 78.0, 90.0, 3.0, ORANGE);
    t.cercle(c, 40.0, 2.0, GRIS, 1.0, false);
    forme(t, &[sur(c, 34.0, 78.0), sur(c, 7.0, 168.0), sur(c, 7.0, -12.0)], ROUGE, 0.0, ENCRE);
    forme(t, &[sur(c, 34.0, 258.0), sur(c, 7.0, 168.0), sur(c, 7.0, -12.0)], CLAIR, 1.0, GRIS);
    // La carte : ses méridiens donnent le nord vrai.
    rect(t, 470.0, 60.0, 780.0, 360.0, PAPIER, 2.0, ENCRE);
    for x in [520.0f32, 625.0, 730.0] {
        ligne(t, v(x, 62.0), v(x, 358.0), 1.5, GRIS);
    }
    fleche(t, v(520.0, 320.0), v(730.0, 110.0), 3.0, BLEU);
    arc(t, v(520.0, 320.0), 60.0, 45.0, 90.0, 2.5, BLEU);
}

fn d_distances(t: &mut Toile) {
    papier(t);
    rect(t, 60.0, 20.0, 90.0, 400.0, BLANC, 1.5, ENCRE);
    for k in 0..=38 {
        let y = 20.0 + k as f32 * 10.0;
        let l = if k % 10 == 0 { 30.0 } else if k % 5 == 0 { 20.0 } else { 10.0 };
        ligne(t, v(60.0, y), v(60.0 + l, y), 1.5, ENCRE);
    }
    let (a, b) = (v(300.0, 320.0), v(620.0, 160.0));
    ligne(t, a, b, 3.0, BLEU);
    t.disque(a, 6.0, ENCRE, 1.0);
    t.disque(b, 6.0, ENCRE, 1.0);
    let h = v(470.0, 140.0);
    ligne(t, a, h, 3.0, METAL);
    ligne(t, b, h, 3.0, METAL);
    t.disque(h, 8.0, GRIS, 1.0);
    double_fleche(t, v(112.0, 30.0), v(112.0, 30.0 + (b - a).length()), 2.5, ORANGE);
}

fn d_utc(t: &mut Toile) {
    horloge(t, v(180.0, 170.0), 100.0, 12.0, 0.0);
    horloge(t, v(440.0, 170.0), 100.0, 13.0, 0.0);
    let s = v(690.0, 250.0);
    for k in 0..7 {
        let a = 15.0 + k as f32 * 25.0;
        ligne(t, sur(s, 50.0, a), sur(s, 70.0, a), 3.0, ORANGE);
    }
    t.disque(s, 40.0, ORANGE, 1.0);
    rect(t, 600.0, 252.0, 790.0, 292.0, FOND, 0.0, ENCRE);
    ligne(t, v(600.0, 252.0), v(790.0, 252.0), 3.0, HERBE);
}

fn d_derive(t: &mut Toile) {
    papier(t);
    for y in [90.0f32, 190.0, 290.0] {
        fleche(t, v(40.0, y), v(150.0, y), 3.0, GRIS);
    }
    tiret(t, v(380.0, 400.0), v(380.0, 25.0), 2.5, BLEU);
    t.disque(v(380.0, 395.0), 6.0, ENCRE, 1.0);
    t.disque(v(380.0, 30.0), 6.0, ENCRE, 1.0);
    // Vent de la gauche : le nez vise un peu à gauche pour rester sur la route.
    let (c, a) = (v(380.0, 215.0), 0.25f32);
    tiret(t, c, c + v(-a.sin(), -a.cos()) * 190.0, 2.0, ORANGE);
    avion_dessus(t, &Rep { c, u: 16.0, a }, &[]);
    arc(t, c, 120.0, 90.0, 90.0 + a.to_degrees(), 3.0, VERT);
}

fn d_vitesses(t: &mut Toile) {
    f_anemo(t, v(80.0, 100.0), 34.0, 100.0);
    petit_avion(t, v(85.0, 210.0), 8.0, 0.0);
    ligne(t, v(30.0, 345.0), v(790.0, 345.0), 3.0, HERBE);
    petit_avion(t, v(85.0, 318.0), 8.0, 0.0);
    for (y, l, col) in [(100.0f32, 200.0f32, GRIS), (210.0, 250.0, BLEU), (320.0, 300.0, VERT)] {
        fleche(t, v(150.0, y), v(150.0 + l, y), 6.0, col);
    }
}

fn d_effet_vent(t: &mut Toile) {
    for i in 0..3 {
        let x = 140.0 + i as f32 * 270.0;
        avion_cap(t, v(x, 250.0), 12.0, v(0.0, -1.0), &[]);
        match i {
            0 => {
                fleche(t, v(x + 50.0, 120.0), v(x + 50.0, 180.0), 4.0, GRIS);
                fleche(t, v(x, 185.0), v(x, 125.0), 5.0, VERT);
            }
            1 => {
                fleche(t, v(x + 50.0, 320.0), v(x + 50.0, 260.0), 4.0, GRIS);
                fleche(t, v(x, 185.0), v(x, 45.0), 5.0, VERT);
            }
            _ => {
                fleche(t, v(x - 130.0, 250.0), v(x - 70.0, 250.0), 4.0, GRIS);
                tiret(t, v(x, 185.0), v(x + 50.0, 50.0), 2.0, VERT);
                fleche(t, v(x + 42.0, 72.0), v(x + 50.0, 50.0), 3.0, VERT);
            }
        }
    }
}

fn d_triangle(t: &mut Toile) {
    // Vent de la gauche : cap (vitesse propre) + vent = route (vitesse sol).
    let o = v(200.0, 330.0);
    let (h, g) = (o + v(-90.0, -280.0), o + v(0.0, -280.0));
    fleche(t, o, h, 5.0, ORANGE);
    fleche(t, h, g, 5.0, GRIS);
    fleche(t, o, g, 5.0, VERT);
    arc(t, o, 80.0, 90.0, 107.8, 3.0, VERT);
    let cc = v(600.0, 200.0);
    t.disque(cc, 110.0, CLAIR, 1.0);
    t.cercle(cc, 110.0, 2.0, ENCRE, 1.0, false);
    t.disque(cc, 80.0, BLANC, 1.0);
    t.cercle(cc, 80.0, 2.0, ENCRE, 1.0, false);
    for k in 0..36 {
        let a = k as f32 * 10.0;
        ligne(t, sur(cc, 108.0, a), sur(cc, if k % 3 == 0 { 92.0 } else { 100.0 }, a), 1.5, ENCRE);
    }
    ligne(t, cc, sur(cc, 78.0, 60.0), 2.0, BLEU);
    t.disque(cc, 5.0, ENCRE, 1.0);
}

fn d_outils(t: &mut Toile) {
    horloge(t, v(110.0, 110.0), 60.0, 10.0, 10.0);
    rect(t, 220.0, 80.0, 520.0, 115.0, BLANC, 2.0, ENCRE);
    for k in 0..=30 {
        let x = 225.0 + k as f32 * 9.6;
        ligne(t, v(x, 80.0), v(x, if k % 5 == 0 { 98.0 } else { 90.0 }), 1.2, ENCRE);
    }
    let pc = v(660.0, 150.0);
    let demi: Vec<Vec2> = (0..=18).map(|i| sur(pc, 100.0, i as f32 * 10.0)).collect();
    forme(t, &demi, [0.85, 0.92, 0.98], 2.0, ENCRE);
    for k in 0..=18 {
        let a = k as f32 * 10.0;
        ligne(t, sur(pc, 100.0, a), sur(pc, 86.0, a), 1.5, ENCRE);
    }
    let cc = v(170.0, 300.0);
    t.disque(cc, 85.0, CLAIR, 1.0);
    t.cercle(cc, 85.0, 2.0, ENCRE, 1.0, false);
    t.disque(cc, 60.0, BLANC, 1.0);
    t.cercle(cc, 60.0, 2.0, ENCRE, 1.0, false);
    for k in 0..24 {
        let a = k as f32 * 15.0;
        ligne(t, sur(cc, 84.0, a), sur(cc, 74.0, a), 1.2, ENCRE);
    }
    rect(t, 340.0, 220.0, 560.0, 385.0, BLANC, 2.0, ENCRE);
    for k in 1..7 {
        let y = 220.0 + k as f32 * 23.5;
        ligne(t, v(340.0, y), v(560.0, y), 1.0, GRIS);
    }
    for x in [400.0f32, 460.0, 510.0] {
        ligne(t, v(x, 220.0), v(x, 385.0), 1.0, GRIS);
    }
    rect(t, 620.0, 240.0, 770.0, 385.0, NOIR, 3.0, GRIS);
    rect(t, 630.0, 250.0, 760.0, 375.0, [0.80, 0.86, 0.75], 0.0, ENCRE);
    polyligne(t, &[v(645.0, 360.0), v(700.0, 300.0), v(745.0, 265.0)], 3.0, [0.75, 0.10, 0.75]);
}

fn d_cheminement(t: &mut Toile, tm: f32) {
    papier(t);
    let riv = pts_bezier(v(40.0, 380.0), v(200.0, 40.0), v(780.0, 120.0), 40);
    polyligne(t, &riv, 9.0, EAU);
    tiret(t, v(0.0, 250.0), v(820.0, 330.0), 2.5, ENCRE);
    ville(t, v(520.0, 235.0), 0.9);
    if let Some((p, u)) = le_long(&riv, (tm / 12.0).fract() * longueur(&riv)) {
        avion_cap(t, p + v(-u.y, u.x) * 22.0, 8.0, u, &[]);
    }
}

fn d_estime(t: &mut Toile, tm: f32) {
    papier(t);
    let (a, b) = (v(120.0, 360.0), v(700.0, 80.0));
    tiret(t, a, b, 2.5, BLEU);
    let d = (b - a).normalize_or_zero();
    let n = v(-d.y, d.x);
    for k in 0..=3 {
        let p = a + (b - a) * (k as f32 / 3.0);
        ligne(t, p - n * 10.0, p + n * 10.0, 3.0, ENCRE);
    }
    let lac = a + (b - a) * (2.0 / 3.0) + n * 45.0;
    let pts: Vec<Vec2> = (0..32)
        .map(|i| {
            let th = i as f32 / 32.0 * std::f32::consts::TAU;
            lac + v(32.0 * th.cos(), 18.0 * th.sin())
        })
        .collect();
    forme(t, &pts, EAU, 1.5, BLEU);
    t.cercle(lac, 44.0, 2.5, VERT, 1.0, true);
    let f = (tm / 10.0).fract();
    avion_cap(t, a + (b - a) * f, 9.0, d, &[]);
    horloge(t, v(700.0, 320.0), 55.0, 0.0, f * 30.0);
}

fn d_reperes(t: &mut Toile) {
    papier(t);
    polyligne(t, &[v(40.0, 80.0), v(200.0, 170.0), v(300.0, 200.0)], 7.0, EAU);
    polyligne(t, &[v(60.0, 330.0), v(200.0, 260.0), v(300.0, 200.0)], 7.0, EAU);
    polyligne(t, &[v(300.0, 200.0), v(520.0, 230.0), v(800.0, 190.0)], 9.0, EAU);
    t.cercle(v(300.0, 200.0), 40.0, 3.0, VERT, 1.0, false);
    tiret(t, v(620.0, 40.0), v(640.0, 400.0), 2.5, ENCRE);
    t.cercle(v(630.0, 214.0), 34.0, 3.0, VERT, 1.0, false);
    for c in [v(420.0, 330.0), v(510.0, 345.0)] {
        ville(t, c, 0.5);
    }
    ligne(t, v(445.0, 315.0), v(485.0, 360.0), 4.0, ROUGE);
    ligne(t, v(485.0, 315.0), v(445.0, 360.0), 4.0, ROUGE);
}

fn d_alt_securite(t: &mut Toile) {
    let sol = [
        v(0.0, 380.0),
        v(120.0, 330.0),
        v(220.0, 350.0),
        v(330.0, 260.0),
        v(420.0, 300.0),
        v(520.0, 230.0),
        v(600.0, 290.0),
        v(720.0, 320.0),
        v(820.0, 300.0),
        v(820.0, 420.0),
        v(0.0, 420.0),
    ];
    forme(t, &sol, RELIEF, 2.0, TERRE);
    ligne(t, v(520.0, 230.0), v(520.0, 170.0), 3.0, ROUGE);
    t.triangle(v(520.0, 166.0), 6.0, ROUGE, true);
    tiret(t, v(0.0, 166.0), v(820.0, 166.0), 1.5, ROUGE);
    ligne(t, v(0.0, 95.0), v(820.0, 95.0), 3.0, ORANGE);
    double_fleche(t, v(600.0, 168.0), v(600.0, 97.0), 2.5, ORANGE);
    petit_avion(t, v(690.0, 68.0), 13.0, 0.0);
}

fn d_demi_tour(t: &mut Toile, tm: f32) {
    papier(t);
    let mauvais = [v(150.0, 20.0), v(700.0, 20.0), v(720.0, 110.0), v(600.0, 150.0), v(450.0, 130.0), v(300.0, 160.0), v(160.0, 110.0)];
    forme(t, &mauvais, [0.40, 0.42, 0.48], 0.0, ENCRE);
    for k in 0..28 {
        let x = 180.0 + k as f32 * 18.0;
        ligne(t, v(x, 50.0), v(x - 8.0, 90.0), 1.5, [0.70, 0.80, 0.95]);
    }
    let mut ch = vec![v(380.0, 400.0), v(380.0, 220.0)];
    for i in 1..=12 {
        ch.push(sur(v(430.0, 220.0), 50.0, 180.0 - i as f32 * 15.0));
    }
    ch.push(v(480.0, 400.0));
    for s in ch.windows(2) {
        tiret(t, s[0], s[1], 2.0, BLEU);
    }
    if let Some((p, u)) = le_long(&ch, (tm / 9.0).fract() * longueur(&ch)) {
        avion_cap(t, p, 8.0, u, &[]);
    }
}

fn d_vor(t: &mut Toile, tm: f32) {
    let c = v(280.0, 215.0);
    for k in 0..12 {
        tiret(t, c, sur(c, 175.0, k as f32 * 30.0), 1.0, PALE);
    }
    // Radiale 060 : à 60° du nord, dans le sens horaire.
    ligne(t, c, sur(c, 190.0, 30.0), 4.0, ORANGE);
    let hex: Vec<Vec2> = (0..6).map(|k| sur(c, 14.0, k as f32 * 60.0)).collect();
    forme(t, &hex, BLANC, 2.5, BLEU);
    t.disque(c, 4.0, BLEU, 1.0);
    let f = (tm / 8.0).fract();
    avion_cap(t, sur(c, 40.0 + f * 140.0, 30.0), 7.0, (sur(c, 1.0, 30.0) - c).normalize_or_zero(), &[]);
    let ci = v(640.0, 215.0);
    lunette(t, ci, 105.0);
    for k in -5..=5 {
        t.disque(v(ci.x + k as f32 * 16.0, ci.y), 3.0, BLANC, 1.0);
    }
    ligne(t, v(ci.x, ci.y - 85.0), v(ci.x, ci.y + 85.0), 4.0, JAUNE);
    ligne(t, sur(ci, 105.0, 90.0), sur(ci, 88.0, 90.0), 4.0, ORANGE);
}

fn d_dme(t: &mut Toile) {
    let c = v(300.0, 215.0);
    for r in [60.0f32, 120.0, 180.0] {
        t.cercle(c, r, 1.5, BLEU, 1.0, true);
    }
    ligne(t, c, sur(c, 200.0, 30.0), 3.0, ORANGE);
    rect(t, c.x - 14.0, c.y - 14.0, c.x + 14.0, c.y + 14.0, BLANC, 2.5, BLEU);
    let hex: Vec<Vec2> = (0..6).map(|k| sur(c, 9.0, k as f32 * 60.0)).collect();
    forme(t, &hex, CLAIR, 1.5, BLEU);
    let p = sur(c, 120.0, 30.0);
    avion_cap(t, p, 7.0, (sur(c, 1.0, 30.0) - c).normalize_or_zero(), &[P::Fuselage]);
    t.cercle(p, 26.0, 3.0, ORANGE, 1.0, false);
    rect(t, 580.0, 290.0, 790.0, 370.0, NOIR, 3.0, GRIS);
}

fn d_adf(t: &mut Toile) {
    let ndb = v(120.0, 320.0);
    let haut = ndb - v(0.0, 40.0);
    ligne(t, ndb + v(0.0, 50.0), haut, 4.0, ENCRE);
    ligne(t, ndb + v(-25.0, 50.0), haut, 2.0, ENCRE);
    ligne(t, ndb + v(25.0, 50.0), haut, 2.0, ENCRE);
    for k in 1..=3 {
        arc(t, haut, k as f32 * 22.0, 20.0, 160.0, 2.0, BLEU);
    }
    let p = v(430.0, 150.0);
    tiret(t, p, haut, 1.5, ORANGE);
    avion_cap(t, p, 9.0, v(0.0, -1.0), &[]);
    // Radiocompas : l'avion est au centre, nez en haut ; l'aiguille montre la balise.
    let ci = v(680.0, 260.0);
    lunette(t, ci, 110.0);
    graduer(t, ci, 110.0, 90.0, -270.0, 36, 3);
    let d = haut - p;
    aiguille(t, ci, 95.0, (-d.y).atan2(d.x).to_degrees(), 6.0, ORANGE);
    ligne(t, ci + v(0.0, -18.0), ci + v(0.0, 18.0), 3.0, BLANC);
    ligne(t, ci + v(-14.0, -4.0), ci + v(14.0, -4.0), 3.0, BLANC);
}

fn satellite(t: &mut Toile, c: Vec2) {
    rect(t, c.x - 10.0, c.y - 8.0, c.x + 10.0, c.y + 8.0, METAL, 1.5, ENCRE);
    rect(t, c.x - 42.0, c.y - 5.0, c.x - 14.0, c.y + 5.0, BLEU, 1.0, ENCRE);
    rect(t, c.x + 14.0, c.y - 5.0, c.x + 42.0, c.y + 5.0, BLEU, 1.0, ENCRE);
}

fn d_gps(t: &mut Toile) {
    let p = v(410.0, 300.0);
    for c in [v(110.0, 80.0), v(300.0, 55.0), v(520.0, 60.0), v(710.0, 90.0)] {
        tiret(t, c, p, 1.5, CIEL);
        satellite(t, c);
    }
    petit_avion(t, p, 14.0, 0.0);
    forme(t, &[v(60.0, 300.0), v(160.0, 290.0), v(200.0, 380.0), v(90.0, 390.0)], PAPIER, 2.0, ENCRE);
    ligne(t, v(110.0, 295.0), v(145.0, 385.0), 1.0, GRIS);
    rect(t, 620.0, 290.0, 760.0, 385.0, NOIR, 3.0, GRIS);
    rect(t, 630.0, 300.0, 750.0, 375.0, [0.80, 0.86, 0.75], 0.0, ENCRE);
    polyligne(t, &[v(645.0, 365.0), v(690.0, 330.0), v(735.0, 310.0)], 3.0, [0.75, 0.10, 0.75]);
}

fn d_transpondeur(t: &mut Toile, tm: f32) {
    let r = v(120.0, 330.0);
    ligne(t, r + v(0.0, 50.0), r, 4.0, ENCRE);
    forme(t, &[r + v(-40.0, -10.0), r + v(40.0, -40.0), r + v(30.0, -10.0)], METAL, 2.0, ENCRE);
    let p = v(400.0, 180.0);
    let ondes = (tm * 60.0) % 60.0;
    for k in 0..3 {
        let rr = 30.0 + ondes + k as f32 * 60.0;
        arc(t, r - v(0.0, 20.0), rr, 20.0, 70.0, 2.0, BLEU);
        arc(t, p, rr * 0.6, 200.0, 250.0, 2.0, ORANGE);
    }
    petit_avion(t, p, 12.0, 0.0);
    rect(t, 500.0, 250.0, 790.0, 330.0, [0.10, 0.11, 0.13], 2.0, ENCRE);
    rect(t, 570.0, 270.0, 700.0, 310.0, NOIR, 1.5, GRIS);
    for x in [520.0f32, 545.0, 725.0, 755.0] {
        t.disque(v(x, 290.0), 9.0, METAL, 1.0);
    }
}

fn d_ils(t: &mut Toile, tm: f32) {
    // Le plan de descente vu de côté.
    ligne(t, v(20.0, 380.0), v(420.0, 380.0), 3.0, HERBE);
    rect(t, 300.0, 376.0, 420.0, 384.0, BITUME, 0.0, ENCRE);
    tiret(t, v(20.0, 210.0), v(320.0, 378.0), 2.0, ORANGE);
    let x = 60.0 + (tm / 8.0).fract() * 220.0;
    petit_avion(t, v(x, 210.0 + (x - 20.0) * 0.56 - 4.0), 10.0, -0.1);
    // L'indicateur : deux aiguilles en croix.
    let ci = v(640.0, 215.0);
    lunette(t, ci, 115.0);
    for k in -4..=4 {
        t.disque(v(ci.x + k as f32 * 20.0, ci.y), 3.0, BLANC, 1.0);
        t.disque(v(ci.x, ci.y + k as f32 * 20.0), 3.0, BLANC, 1.0);
    }
    let (dl, dg) = (14.0 * (tm * 0.7).sin(), 10.0 * (tm * 0.5).sin());
    ligne(t, v(ci.x + dl, ci.y - 95.0), v(ci.x + dl, ci.y + 95.0), 4.0, CIEL);
    ligne(t, v(ci.x - 95.0, ci.y + dg), v(ci.x + 95.0, ci.y + dg), 4.0, ORANGE);
}

// ---------------------------------------------------------------------------
// Phase 3 — Météo.
// ---------------------------------------------------------------------------

const CIEL_CLAIR: C = [0.70, 0.84, 0.97];
const AIR_FROID: C = [0.70, 0.82, 0.97];
const AIR_CHAUD: C = [0.98, 0.86, 0.78];
const PLUIE: C = [0.35, 0.50, 0.80];

fn d_atmosphere(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 150.0, [0.30, 0.40, 0.72], 0.0, ENCRE);
    rect(t, 0.0, 150.0, 820.0, 400.0, CIEL_CLAIR, 0.0, ENCRE);
    rect(t, 0.0, 400.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    for k in 0..30usize {
        t.disque(v(((k * 97) % 820) as f32, 10.0 + ((k * 53) % 130) as f32), 1.5, BLANC, 1.0);
    }
    tiret(t, v(0.0, 150.0), v(820.0, 150.0), 2.0, BLANC);
    nuage(t, v(250.0, 330.0), 35.0);
    nuage(t, v(560.0, 300.0), 45.0);
    nuage(t, v(420.0, 240.0), 25.0);
    petit_avion(t, v(680.0, 365.0), 10.0, 0.0);
}

fn d_densite(t: &mut Toile) {
    for (x0, pas, col) in [(60.0f32, 20.0f32, BLEU), (440.0, 36.0, ROUGE)] {
        rect(t, x0, 60.0, x0 + 320.0, 320.0, CLAIR, 2.0, ENCRE);
        let (mut y, mut j) = (72.0, 0);
        while y < 312.0 {
            let mut x = x0 + 12.0 + (j % 2) as f32 * pas * 0.5;
            while x < x0 + 312.0 {
                t.disque(v(x, y), 3.5, col, 1.0);
                x += pas;
            }
            y += pas;
            j += 1;
        }
    }
}

fn d_isa(t: &mut Toile) {
    let px = |c: f32| 120.0 + (c + 60.0) * 8.0;
    let py = |ft: f32| 380.0 - ft / 40000.0 * 340.0;
    fleche(t, v(120.0, 390.0), v(120.0, 30.0), 2.0, ENCRE);
    fleche(t, v(110.0, 380.0), v(790.0, 380.0), 2.0, ENCRE);
    tiret(t, v(px(0.0), 380.0), v(px(0.0), 40.0), 1.0, GRIS);
    tiret(t, v(120.0, py(36089.0)), v(790.0, py(36089.0)), 1.0, GRIS);
    ligne(t, v(px(15.0), py(0.0)), v(px(-56.5), py(36089.0)), 4.0, ROUGE);
    ligne(t, v(px(-56.5), py(36089.0)), v(px(-56.5), py(40000.0)), 4.0, ROUGE);
    t.disque(v(px(15.0), py(0.0)), 7.0, ROUGE, 1.0);
}

/// Carte de pression ; `vent` : ajoute le vent qui va de l'anticyclone vers la
/// dépression en tournant autour (hémisphère nord).
fn d_isobares(t: &mut Toile, vent: bool, tm: f32) {
    papier(t);
    let (d, a) = (v(250.0, 215.0), v(620.0, 200.0));
    for (rx, ry) in [(60.0f32, 45.0f32), (110.0, 85.0), (160.0, 125.0)] {
        ellipse(t, d, rx, ry, 2.0, GRIS);
    }
    for (rx, ry) in [(60.0f32, 50.0f32), (110.0, 90.0)] {
        ellipse(t, a, rx, ry, 2.0, GRIS);
    }
    if vent {
        fleche(t, a - v(70.0, 0.0), d + v(70.0, 0.0), 4.0, BLEU);
        for k in 0..6 {
            let a0 = k as f32 * 60.0;
            let pts: Vec<Vec2> = (0..=20)
                .map(|i| {
                    let s = i as f32 / 20.0;
                    let (r, ang) = (160.0 - s * 100.0, (a0 + s * 120.0).to_radians());
                    v(d.x + r * ang.cos() * 1.1, d.y - r * ang.sin() * 0.8)
                })
                .collect();
            polyligne(t, &pts, 1.5, CIEL);
            let f = (tm / 4.0 + k as f32 / 6.0).fract();
            if let Some((p, u)) = le_long(&pts, f * longueur(&pts)) {
                fleche(t, p - u * 12.0, p + u * 6.0, 3.0, BLEU);
            }
        }
    }
}

fn d_vent_surface(t: &mut Toile) {
    ligne(t, v(20.0, 380.0), v(800.0, 380.0), 3.0, HERBE);
    for x in [150.0f32, 200.0, 250.0, 330.0] {
        ligne(t, v(x, 380.0), v(x, 355.0), 3.0, TERRE);
        t.disque(v(x, 345.0), 14.0, HERBE, 1.0);
    }
    rect(t, 380.0, 330.0, 430.0, 380.0, [0.75, 0.70, 0.65], 1.5, ENCRE);
    for (y, l) in [(340.0f32, 40.0f32), (280.0, 75.0), (220.0, 105.0), (160.0, 125.0), (100.0, 135.0)] {
        fleche(t, v(60.0, y), v(60.0 + l, y), 4.0, BLEU);
    }
    let mut prev = v(150.0, 320.0);
    for i in 1..=24 {
        let p = v(150.0 + i as f32 * 12.0, 320.0 + if i % 2 == 0 { -8.0 } else { 8.0 });
        ligne(t, prev, p, 2.0, ORANGE);
        prev = p;
    }
    let m = v(650.0, 300.0);
    ligne(t, m + v(0.0, 80.0), m, 3.0, ENCRE);
    forme(t, &[m + v(0.0, -10.0), m + v(70.0, -4.0), m + v(70.0, 4.0), m + v(0.0, 10.0)], ORANGE, 1.5, ENCRE);
}

fn d_humidite(t: &mut Toile) {
    rect(t, 60.0, 60.0, 330.0, 300.0, AIR_CHAUD, 2.0, ENCRE);
    rect(t, 490.0, 60.0, 760.0, 300.0, AIR_FROID, 2.0, ENCRE);
    for i in 0..60usize {
        t.disque(v(70.0 + ((i * 37) % 250) as f32, 70.0 + ((i * 53) % 220) as f32), 2.5, CIEL, 1.0);
    }
    for i in 0..25usize {
        t.disque(v(500.0 + ((i * 37) % 250) as f32, 70.0 + ((i * 53) % 150) as f32), 2.5, CIEL, 1.0);
    }
    for i in 0..14usize {
        t.disque(v(510.0 + i as f32 * 17.0, 270.0 + ((i * 7) % 3) as f32 * 6.0), 6.0, BLEU, 1.0);
    }
    fleche(t, v(350.0, 180.0), v(470.0, 180.0), 5.0, BLEU);
}

fn d_formation_nuage(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 380.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    let s = v(720.0, 70.0);
    for k in 0..8 {
        ligne(t, sur(s, 34.0, k as f32 * 45.0), sur(s, 48.0, k as f32 * 45.0), 3.0, ORANGE);
    }
    t.disque(s, 28.0, JAUNE, 1.0);
    tiret(t, v(20.0, 170.0), v(800.0, 170.0), 2.0, BLEU);
    nuage(t, v(410.0, 112.0), 55.0);
    // Une bulle d'air chaud monte et se refroidit (orange → bleu).
    let f = (tm / 5.0).fract();
    t.disque(v(410.0, 360.0 - f * 175.0), 22.0, [1.0 - 0.8 * f, 0.55, 0.15 + 0.7 * f], 1.0);
    fleche(t, v(470.0, 330.0), v(470.0, 220.0), 3.0, GRIS);
}

fn d_soulevement(t: &mut Toile) {
    for x in [273.0f32, 546.0] {
        tiret(t, v(x, 30.0), v(x, 380.0), 1.0, PALE);
    }
    ligne(t, v(10.0, 360.0), v(810.0, 360.0), 3.0, HERBE);
    // Convection.
    t.disque(v(60.0, 60.0), 20.0, JAUNE, 1.0);
    for k in 0..3 {
        let x = 90.0 + k as f32 * 45.0;
        let mut prev = v(x, 350.0);
        for i in 1..=12 {
            let p = v(x + 8.0 * (i as f32 * 0.8).sin(), 350.0 - i as f32 * 13.0);
            ligne(t, prev, p, 2.5, ORANGE);
            prev = p;
        }
        fleche(t, prev + v(0.0, 8.0), prev - v(0.0, 6.0), 2.5, ORANGE);
    }
    nuage(t, v(140.0, 150.0), 40.0);
    // Relief.
    forme(t, &[v(300.0, 360.0), v(410.0, 170.0), v(520.0, 360.0)], RELIEF, 2.0, TERRE);
    polyligne(t, &[v(285.0, 330.0), v(340.0, 300.0), v(390.0, 200.0)], 3.0, BLEU);
    fleche(t, v(380.0, 220.0), v(392.0, 196.0), 3.0, BLEU);
    nuage(t, v(410.0, 140.0), 32.0);
    // Front : l'air froid soulève l'air chaud.
    forme(t, &[v(560.0, 360.0), v(800.0, 360.0), v(800.0, 220.0)], AIR_FROID, 2.0, BLEU);
    fleche(t, v(600.0, 325.0), v(760.0, 200.0), 4.0, ROUGE);
    nuage(t, v(720.0, 150.0), 38.0);
}

fn d_stabilite_air(t: &mut Toile) {
    tiret(t, v(410.0, 30.0), v(410.0, 380.0), 1.0, PALE);
    ligne(t, v(10.0, 370.0), v(400.0, 370.0), 3.0, HERBE);
    ligne(t, v(420.0, 370.0), v(810.0, 370.0), 3.0, HERBE);
    for y in [120.0f32, 160.0] {
        rect(t, 40.0, y, 380.0, y + 22.0, [0.80, 0.82, 0.86], 1.0, GRIS);
    }
    bezier(t, v(200.0, 350.0), v(220.0, 200.0), v(250.0, 340.0), 3.0, BLEU, false);
    fleche(t, v(246.0, 320.0), v(250.0, 342.0), 3.0, BLEU);
    for (k, y) in [330.0f32, 280.0, 230.0, 180.0, 130.0].into_iter().enumerate() {
        nuage(t, v(620.0 + (k % 2) as f32 * 15.0, y), 45.0 - k as f32 * 3.0);
    }
    fleche(t, v(520.0, 350.0), v(520.0, 80.0), 3.0, ROUGE);
}

fn d_etages(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 380.0, CIEL_CLAIR, 0.0, ENCRE);
    rect(t, 0.0, 380.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    for k in 0..4 {
        let x0 = 220.0 + k as f32 * 80.0;
        bezier(t, v(x0, 95.0), v(x0 + 30.0, 70.0), v(x0 + 70.0, 80.0), 2.0, BLANC, false);
    }
    rect(t, 200.0, 180.0, 540.0, 205.0, [0.85, 0.86, 0.90], 1.5, GRIS);
    for x in [250.0f32, 360.0, 470.0] {
        nuage(t, v(x, 300.0), 32.0);
    }
    rect(t, 200.0, 345.0, 540.0, 362.0, [0.80, 0.81, 0.85], 1.0, GRIS);
    for (k, y) in [330.0f32, 280.0, 230.0, 180.0, 130.0].into_iter().enumerate() {
        nuage(t, v(680.0 + (k % 2) as f32 * 10.0, y), 46.0 - k as f32 * 2.0);
    }
    forme(t, &[v(600.0, 100.0), v(780.0, 100.0), v(800.0, 70.0), v(580.0, 70.0)], BLANC, 2.0, GRIS);
    ligne(t, v(100.0, 380.0), v(100.0, 40.0), 2.0, ENCRE);
}

fn d_cb(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 380.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    for k in 0..30 {
        let x = 320.0 + k as f32 * 7.0;
        ligne(t, v(x, 335.0), v(x - 10.0, 380.0), 1.5, PLUIE);
    }
    for (k, y) in [300.0f32, 245.0, 190.0, 140.0].into_iter().enumerate() {
        nuage(t, v(420.0 + (k % 2) as f32 * 12.0, y), 62.0 - k as f32 * 4.0);
    }
    forme(t, &[v(300.0, 110.0), v(560.0, 110.0), v(600.0, 70.0), v(260.0, 70.0)], BLANC, 2.0, GRIS);
    fleche(t, v(400.0, 300.0), v(400.0, 150.0), 4.0, ROUGE);
    fleche(t, v(470.0, 160.0), v(470.0, 310.0), 4.0, BLEU);
    for i in 0..6 {
        let p = v(350.0 + i as f32 * 25.0, 360.0 + (i % 2) as f32 * 10.0);
        t.disque(p, 4.0, BLANC, 1.0);
        t.cercle(p, 4.0, 1.0, GRIS, 1.0, false);
    }
    if (tm * 1.7).fract() < 0.18 {
        polyligne(t, &[v(500.0, 300.0), v(485.0, 330.0), v(505.0, 335.0), v(488.0, 375.0)], 3.5, JAUNE);
    }
    let ch = pts_bezier(v(80.0, 400.0), v(170.0, 210.0), v(80.0, 20.0), 20);
    for s in ch.windows(2) {
        tiret(t, s[0], s[1], 2.0, VERT);
    }
    if let Some((p, u)) = le_long(&ch, (tm / 8.0).fract() * longueur(&ch)) {
        avion_cap(t, p, 7.0, u, &[]);
    }
}

fn d_front_carte(t: &mut Toile) {
    papier(t);
    let d = v(260.0, 150.0);
    for (rx, ry) in [(70.0f32, 50.0f32), (130.0, 95.0)] {
        ellipse(t, d, rx, ry, 1.5, GRIS);
    }
    // Front chaud : demi-cercles rouges du côté où il avance.
    let chaud = pts_bezier(d, v(470.0, 200.0), v(660.0, 330.0), 24);
    polyligne(t, &chaud, 4.0, ROUGE);
    for k in (2..24).step_by(4) {
        let n = (chaud[k + 1] - chaud[k]).normalize_or_zero();
        t.disque(chaud[k] + v(n.y, -n.x) * 6.0, 9.0, ROUGE, 1.0);
    }
    // Front froid : triangles bleus du côté où il avance.
    let froid = pts_bezier(d, v(230.0, 300.0), v(150.0, 400.0), 24);
    polyligne(t, &froid, 4.0, BLEU);
    for k in (2..24).step_by(4) {
        let p = froid[k];
        let n = (froid[k + 1] - p).normalize_or_zero();
        forme(t, &[p - n * 9.0, p + n * 9.0, p + v(n.y, -n.x) * 12.0], BLEU, 0.0, ENCRE);
    }
}

fn d_masses_air(t: &mut Toile) {
    rect(t, 0.0, 0.0, 410.0, 420.0, AIR_FROID, 0.0, ENCRE);
    rect(t, 410.0, 0.0, 820.0, 420.0, AIR_CHAUD, 0.0, ENCRE);
    let mut prev = v(410.0, 0.0);
    for i in 1..=42 {
        let y = i as f32 * 10.0;
        let p = v(410.0 + 15.0 * (y * 0.05).sin(), y);
        ligne(t, prev, p, 4.0, ENCRE);
        prev = p;
    }
    fleche(t, v(120.0, 210.0), v(330.0, 210.0), 6.0, BLEU);
    fleche(t, v(700.0, 210.0), v(490.0, 210.0), 6.0, ROUGE);
}

fn d_front_chaud(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 400.0, AIR_CHAUD, 0.0, ENCRE);
    let yf = |x: f32| 400.0 - (x - 100.0) * 0.3194;
    forme(t, &[v(100.0, 400.0), v(820.0, 400.0), v(820.0, yf(820.0))], AIR_FROID, 0.0, ENCRE);
    ligne(t, v(100.0, 400.0), v(820.0, yf(820.0)), 3.0, ROUGE);
    rect(t, 0.0, 400.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    forme(t, &[v(110.0, 250.0), v(330.0, 250.0), v(330.0, yf(330.0)), v(110.0, yf(110.0))], [0.45, 0.47, 0.52], 0.0, ENCRE);
    forme(t, &[v(330.0, 232.0), v(560.0, 215.0), v(560.0, yf(560.0) - 10.0), v(330.0, yf(330.0) - 10.0)], [0.75, 0.77, 0.82], 0.0, ENCRE);
    for k in 0..5 {
        let x0 = 580.0 + k as f32 * 45.0;
        bezier(t, v(x0, 110.0), v(x0 + 20.0, 90.0), v(x0 + 45.0, 96.0), 2.0, BLANC, false);
    }
    for k in 0..16 {
        let x = 120.0 + k as f32 * 14.0;
        ligne(t, v(x, yf(x) + 4.0), v(x - 6.0, 400.0), 1.5, PLUIE);
    }
    fleche(t, v(150.0, 330.0), v(560.0, 200.0), 4.0, ROUGE);
    fleche(t, v(560.0, 150.0), v(660.0, 150.0), 4.0, ROUGE);
    petit_avion(t, v(690.0, 330.0), 10.0, 0.0);
}

fn d_front_froid(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 400.0, AIR_CHAUD, 0.0, ENCRE);
    let coin = [v(420.0, 400.0), v(400.0, 330.0), v(330.0, 250.0), v(220.0, 190.0), v(0.0, 170.0)];
    let mut froid = vec![v(0.0, 400.0)];
    froid.extend(coin);
    forme(t, &froid, AIR_FROID, 0.0, ENCRE);
    polyligne(t, &coin, 3.0, BLEU);
    rect(t, 0.0, 400.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    for k in 0..20 {
        let x = 420.0 + k as f32 * 6.0;
        ligne(t, v(x, 330.0), v(x - 8.0, 400.0), 1.5, PLUIE);
    }
    for (k, y) in [300.0f32, 245.0, 190.0, 140.0].into_iter().enumerate() {
        nuage(t, v(470.0 + (k % 2) as f32 * 12.0, y), 52.0 - k as f32 * 4.0);
    }
    forme(t, &[v(370.0, 110.0), v(580.0, 110.0), v(610.0, 80.0), v(340.0, 80.0)], BLANC, 2.0, GRIS);
    fleche(t, v(120.0, 300.0), v(330.0, 300.0), 6.0, BLEU);
    fleche(t, v(440.0, 330.0), v(440.0, 160.0), 4.0, ROUGE);
    nuage(t, v(140.0, 90.0), 22.0);
}

fn d_givrage(t: &mut Toile, tm: f32) {
    let (c, l, aoa) = (v(560.0, 230.0), 700.0, 3.0);
    forme(t, &profil_pts(c, l, aoa, 0.02), PALE, 2.5, ENCRE);
    let (ba, _) = bords(c, l, aoa);
    // Le givre s'accumule sur le bord d'attaque.
    let k = (tm / 6.0).fract();
    for i in 0..(k * 16.0) as usize {
        let p = sur(ba + v(14.0, 0.0), 10.0 + (i / 8) as f32 * 8.0, 120.0 + (i % 8) as f32 * 15.0);
        t.disque(p, 7.0, [0.85, 0.93, 1.0], 1.0);
        t.cercle(p, 7.0, 1.2, CIEL, 1.0, false);
    }
    for j in 0..12 {
        let y = 120.0 + (j % 6) as f32 * 40.0;
        let x = (tm * 90.0 + j as f32 * 47.0) % 200.0;
        t.disque(v(x, y), 3.5, BLEU, 1.0);
    }
    rect(t, 750.0, 60.0, 770.0, 180.0, BLANC, 2.0, ENCRE);
    rect(t, 754.0, 130.0, 766.0, 176.0, ROUGE, 0.0, ENCRE);
    t.disque(v(760.0, 190.0), 14.0, ROUGE, 1.0);
    ligne(t, v(740.0, 130.0), v(780.0, 130.0), 2.0, BLEU);
}

fn d_turbulence(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 0.0, 820.0, 420.0, CIEL_CLAIR, 0.0, ENCRE);
    forme(t, &[v(180.0, 400.0), v(330.0, 160.0), v(400.0, 230.0), v(450.0, 190.0), v(560.0, 400.0)], RELIEF, 2.0, TERRE);
    rect(t, 0.0, 400.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    for y in [110.0f32, 170.0, 230.0, 290.0] {
        fleche(t, v(20.0, y), v(140.0, y), 3.0, BLEU);
    }
    // Onde sous le vent, nuage lenticulaire sur la crête, rotors en bas.
    let mut prev = v(450.0, 140.0);
    for i in 1..=60 {
        let x = 450.0 + i as f32 * 6.0;
        let p = v(x, 140.0 - 30.0 * ((x - 450.0) / 160.0 * std::f32::consts::TAU).sin());
        ligne(t, prev, p, 2.0, BLEU);
        prev = p;
    }
    let lent: Vec<Vec2> = (0..24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            v(490.0 + 70.0 * a.cos(), 90.0 + 14.0 * a.sin())
        })
        .collect();
    forme(t, &lent, BLANC, 1.5, GRIS);
    for c in [v(620.0, 340.0), v(760.0, 340.0)] {
        t.cercle(c, 32.0, 2.5, ROUGE, 1.0, false);
        let a = -tm * 3.0;
        ligne(t, c - v(a.cos(), a.sin()) * 30.0, c + v(a.cos(), a.sin()) * 30.0, 2.0, ROUGE);
        fleche(t, sur(c, 32.0, 100.0), sur(c, 32.0, 120.0), 2.5, ROUGE);
    }
}

fn d_brouillard(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, [0.03, 0.04, 0.10], 0.0, ENCRE);
    for k in 0..40usize {
        t.disque(v(((k * 97) % 820) as f32, 10.0 + ((k * 53) % 200) as f32), 1.5, BLANC, 1.0);
    }
    t.disque(v(700.0, 70.0), 26.0, [0.95, 0.93, 0.80], 1.0);
    forme(
        t,
        &[v(0.0, 300.0), v(150.0, 260.0), v(300.0, 330.0), v(520.0, 340.0), v(680.0, 280.0), v(820.0, 300.0), v(820.0, 420.0), v(0.0, 420.0)],
        [0.10, 0.16, 0.08],
        0.0,
        ENCRE,
    );
    for x in [380.0f32, 420.0, 460.0, 500.0] {
        t.disque(v(x, 355.0), 4.0, JAUNE, 1.0);
    }
    // Le sol perd sa chaleur vers le ciel clair.
    for k in 0..5 {
        let x = 120.0 + k as f32 * 140.0;
        for i in 0..4 {
            let y = 290.0 - i as f32 * 25.0;
            ligne(t, v(x, y), v(x + 8.0, y - 14.0), 2.0, ORANGE);
            ligne(t, v(x + 8.0, y - 14.0), v(x, y - 25.0), 2.0, ORANGE);
        }
    }
    t.remplir(&[vec![v(0.0, 290.0), v(820.0, 290.0), v(820.0, 420.0), v(0.0, 420.0)]], [0.85, 0.87, 0.90], 0.75);
}

fn d_station(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 380.0, 820.0, 420.0, HERBE, 0.0, ENCRE);
    // Mât : anémomètre à coupelles et girouette.
    ligne(t, v(150.0, 380.0), v(150.0, 90.0), 4.0, ENCRE);
    let c = v(150.0, 90.0);
    for k in 0..3 {
        let a = tm * 5.0 + k as f32 * std::f32::consts::TAU / 3.0;
        let p = c + v(a.cos() * 40.0, a.sin() * 12.0);
        ligne(t, c, p, 2.0, ENCRE);
        t.disque(p, 7.0, ROUGE, 1.0);
    }
    ligne(t, v(150.0, 140.0), v(205.0, 140.0), 3.0, ENCRE);
    forme(t, &[v(205.0, 130.0), v(225.0, 140.0), v(205.0, 150.0)], ENCRE, 0.0, ENCRE);
    // Abri météo (température, humidité).
    rect(t, 300.0, 250.0, 400.0, 320.0, BLANC, 2.0, ENCRE);
    for k in 0..5 {
        let y = 258.0 + k as f32 * 12.0;
        ligne(t, v(305.0, y), v(395.0, y + 6.0), 1.5, GRIS);
    }
    ligne(t, v(320.0, 320.0), v(320.0, 380.0), 3.0, ENCRE);
    ligne(t, v(380.0, 320.0), v(380.0, 380.0), 3.0, ENCRE);
    // Célomètre : son faisceau mesure la base des nuages.
    rect(t, 520.0, 350.0, 570.0, 380.0, METAL, 2.0, ENCRE);
    tiret(t, v(545.0, 350.0), v(545.0, 130.0), 3.0, VERT);
    nuage(t, v(560.0, 100.0), 45.0);
    // Le message qui sort.
    rect(t, 660.0, 220.0, 790.0, 320.0, BLANC, 2.0, ENCRE);
    for k in 0..4 {
        let y = 240.0 + k as f32 * 18.0;
        ligne(t, v(672.0, y), v(780.0 - (k % 2) as f32 * 30.0, y), 2.0, GRIS);
    }
}

/// Largeurs et couleurs des groupes du METAR d'exemple.
const METAR_L: [f32; 7] = [80.0, 110.0, 110.0, 80.0, 110.0, 90.0, 90.0];
const METAR_C: [C; 7] = [GRIS, GRIS, BLEU, VERT, CIEL, ORANGE, ROUGE];

/// Centre (x) de chaque groupe du METAR.
fn metar_centres() -> [f32; 7] {
    let mut c = [0.0; 7];
    let mut x = 30.0;
    for i in 0..7 {
        c[i] = x + METAR_L[i] / 2.0;
        x += METAR_L[i] + 12.0;
    }
    c
}

fn d_metar(t: &mut Toile) {
    let c = metar_centres();
    for i in 0..7 {
        rect(t, c[i] - METAR_L[i] / 2.0, 90.0, c[i] + METAR_L[i] / 2.0, 140.0, BLANC, 3.0, METAR_C[i]);
        ligne(t, v(c[i], 140.0), v(c[i], if i % 2 == 0 { 172.0 } else { 222.0 }), 1.5, METAR_C[i]);
    }
}

fn d_taf(t: &mut Toile) {
    let y = 200.0;
    let px = |h: f32| 60.0 + 700.0 * h / 24.0;
    rect(t, px(0.0), y - 18.0, px(6.0), y + 18.0, [0.55, 0.85, 0.55], 1.5, ENCRE);
    rect(t, px(6.0), y - 18.0, px(8.0), y + 18.0, [0.98, 0.80, 0.45], 1.5, ENCRE);
    rect(t, px(8.0), y - 18.0, px(24.0), y + 18.0, AIR_FROID, 1.5, ENCRE);
    for (a, b) in [(14.0f32, 16.0f32), (17.0, 18.5)] {
        rect(t, px(a), y - 60.0, px(b), y - 24.0, [0.95, 0.60, 0.55], 1.5, ROUGE);
    }
    for h in (0..=24).step_by(3) {
        let x = px(h as f32);
        ligne(t, v(x, y + 18.0), v(x, y + 30.0), 2.0, ENCRE);
    }
}

/// Barbule de vent : la hampe pointe d'où vient le vent ; une plume par 10 kt.
fn barbule(t: &mut Toile, c: Vec2, provenance: f32, plumes: usize) {
    let d = sur(Vec2::ZERO, 1.0, 90.0 - provenance);
    let bout = c + d * 36.0;
    ligne(t, c, bout, 2.0, ENCRE);
    let n = v(-d.y, d.x);
    for k in 0..plumes {
        let p = bout - d * (k as f32 * 7.0);
        ligne(t, p, p + n * 14.0 + d * 5.0, 2.0, ENCRE);
    }
    t.disque(c, 3.0, ENCRE, 1.0);
}

fn d_temsi(t: &mut Toile) {
    tiret(t, v(410.0, 30.0), v(410.0, 390.0), 1.0, PALE);
    rect(t, 20.0, 60.0, 395.0, 380.0, PAPIER, 1.5, ENCRE);
    polyligne(t, &[v(20.0, 300.0), v(120.0, 250.0), v(180.0, 290.0), v(260.0, 220.0), v(395.0, 240.0)], 2.0, GRIS);
    let zc = v(200.0, 160.0);
    for i in 0..18 {
        t.cercle(sur(zc, 70.0, i as f32 * 20.0), 10.0, 2.0, BLEU, 1.0, false);
    }
    let f = pts_bezier(v(60.0, 120.0), v(140.0, 200.0), v(120.0, 330.0), 16);
    polyligne(t, &f, 3.0, BLEU);
    for k in (2..16).step_by(4) {
        let p = f[k];
        let n = (f[k + 1] - p).normalize_or_zero();
        forme(t, &[p - n * 8.0, p + n * 8.0, p + v(n.y, -n.x) * 10.0], BLEU, 0.0, ENCRE);
    }
    rect(t, 425.0, 60.0, 800.0, 380.0, PAPIER, 1.5, ENCRE);
    for i in 0..4 {
        for j in 0..3 {
            barbule(t, v(480.0 + i as f32 * 95.0, 130.0 + j as f32 * 95.0), 240.0 + (i * 10 + j * 15) as f32, 1 + (i + j) % 3);
        }
    }
}

fn d_dossier(t: &mut Toile) {
    for (k, col) in [GRIS, BLEU, VERT, ORANGE].into_iter().enumerate() {
        let (x, y) = (40.0 + k as f32 * 18.0, 50.0 + k as f32 * 22.0);
        rect(t, x, y, x + 200.0, y + 150.0, BLANC, 2.0, col);
        for j in 0..4 {
            let yl = y + 40.0 + j as f32 * 22.0;
            ligne(t, v(x + 14.0, yl), v(x + 150.0, yl), 2.0, CLAIR);
        }
    }
    let (a, b, d) = (v(400.0, 280.0), v(700.0, 120.0), v(760.0, 260.0));
    tiret(t, a, b, 2.5, BLEU);
    tiret(t, b, d, 2.0, ORANGE);
    for (p, col) in [(a, VERT), (b, BLEU), (d, ORANGE)] {
        t.disque(p, 10.0, col, 1.0);
    }
    for (k, col) in [VERT, ORANGE, BLEU].into_iter().enumerate() {
        let x = 60.0 + k as f32 * 250.0;
        rect(t, x, 340.0, x + 200.0, 390.0, col, 0.0, ENCRE);
    }
}

fn d_sources(t: &mut Toile) {
    rect(t, 70.0, 120.0, 270.0, 250.0, NOIR, 3.0, GRIS);
    rect(t, 82.0, 132.0, 258.0, 238.0, CIEL_CLAIR, 0.0, ENCRE);
    nuage(t, v(170.0, 180.0), 26.0);
    forme(t, &[v(50.0, 250.0), v(290.0, 250.0), v(310.0, 275.0), v(30.0, 275.0)], METAL, 2.0, ENCRE);
    rect(t, 380.0, 170.0, 440.0, 280.0, CLAIR, 2.0, ENCRE);
    rect(t, 365.0, 130.0, 455.0, 170.0, CIEL, 2.0, ENCRE);
    for k in 1..=3 {
        arc(t, v(410.0, 125.0), k as f32 * 25.0, 30.0, 150.0, 2.0, BLEU);
    }
    horloge(t, v(650.0, 200.0), 85.0, 12.0, 50.0);
    t.triangle(v(735.0, 115.0), 24.0, ORANGE, true);
}

// ---------------------------------------------------------------------------
// Phase 4 — Pilotage avancé.
// ---------------------------------------------------------------------------

/// Symbole du centre de gravité : disque aux quartiers noirs et blancs.
fn cg_symbole(t: &mut Toile, c: Vec2, r: f32) {
    t.disque(c, r, BLANC, 1.0);
    for q in [0.0f32, 180.0] {
        let pts: Vec<Vec2> = std::iter::once(c).chain((0..=9).map(|i| sur(c, r, q + i as f32 * 10.0))).collect();
        forme(t, &pts, ENCRE, 0.0, ENCRE);
    }
    t.cercle(c, r, 2.0, ENCRE, 1.0, false);
}

/// Hélicoptère de secours vu de côté.
fn helico(t: &mut Toile, c: Vec2, s: f32) {
    ligne(t, c + v(-10.0, 0.0) * s, c + v(-48.0, -6.0) * s, 4.0 * s, ROUGE);
    t.cercle(c + v(-50.0, -8.0) * s, 8.0 * s, 2.0, ENCRE, 1.0, false);
    let corps: Vec<Vec2> = (0..24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            c + v(26.0 * a.cos(), 15.0 * a.sin()) * s
        })
        .collect();
    forme(t, &corps, ROUGE, 2.0, ENCRE);
    forme(t, &[c + v(4.0, -10.0) * s, c + v(22.0, -6.0) * s, c + v(22.0, 4.0) * s, c + v(4.0, 4.0) * s], CIEL, 1.0, ENCRE);
    ligne(t, c + v(0.0, -15.0) * s, c + v(0.0, -24.0) * s, 3.0, ENCRE);
    ligne(t, c + v(-46.0, -24.0) * s, c + v(46.0, -24.0) * s, 3.0, ENCRE);
    ligne(t, c + v(-22.0, 22.0) * s, c + v(22.0, 22.0) * s, 3.0, ENCRE);
    for x in [-12.0f32, 12.0] {
        ligne(t, c + v(x, 14.0) * s, c + v(x, 22.0) * s, 2.0, ENCRE);
    }
}

/// Carte d'étape (cadre blanc) pour les suites de gestes numérotés.
fn carte_etape(t: &mut Toile, k: usize) -> Vec2 {
    let x0 = 30.0 + k as f32 * 195.0;
    rect(t, x0, 70.0, x0 + 175.0, 290.0, BLANC, 2.0, PALE);
    v(x0 + 87.5, 180.0)
}

/// Haut-parleur avec ses ondes (alarme).
fn haut_parleur(t: &mut Toile, c: Vec2, ondes: bool) {
    rect(t, c.x - 30.0, c.y - 20.0, c.x - 10.0, c.y + 20.0, GRIS, 1.5, ENCRE);
    forme(t, &[c + v(-10.0, -20.0), c + v(15.0, -40.0), c + v(15.0, 40.0), c + v(-10.0, 20.0)], METAL, 1.5, ENCRE);
    if ondes {
        for k in 1..=3 {
            arc(t, c + v(15.0, 0.0), k as f32 * 16.0, -45.0, 45.0, 3.0, ORANGE);
        }
    }
}

fn d_signes_decrochage(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 360.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    // L'avion nez haut, qui tremble.
    let j = 2.5 * (tm * 31.0).sin();
    let c = v(230.0 + j * 0.4, 210.0 + j);
    petit_avion(t, c, 16.0, 0.32);
    for k in 0..4 {
        let p = c + v(-30.0 + k as f32 * 22.0, -62.0);
        polyligne(t, &[p, p + v(5.0, -8.0), p + v(-3.0, -14.0), p + v(4.0, -22.0)], 2.0, ORANGE);
    }
    f_anemo(t, v(560.0, 170.0), 70.0, 52.0 + 3.0 * (tm * 0.7).sin());
    haut_parleur(t, v(720.0, 170.0), (tm * 2.0).fract() < 0.55);
}

fn d_sortie_decrochage(t: &mut Toile) {
    // 1. Décroché : nez haut, air décollé (rouge).
    let c1 = v(140.0, 210.0);
    petit_avion(t, c1, 12.0, 0.38);
    for k in 0..4 {
        let p = c1 + v(-55.0 + k as f32 * 6.0, 18.0 + k as f32 * 9.0);
        polyligne(t, &[p, p + v(-14.0, 6.0), p + v(-26.0, -2.0), p + v(-40.0, 8.0)], 2.0, ROUGE);
    }
    fleche(t, v(230.0, 210.0), v(300.0, 210.0), 4.0, GRIS);
    // 2. On rend la main et on met la puissance.
    let c2 = v(410.0, 220.0);
    petit_avion(t, c2, 12.0, 0.02);
    fleche(t, c2 + v(0.0, -70.0), c2 + v(0.0, -30.0), 4.0, ORANGE);
    fleche(t, c2 + v(60.0, -10.0), c2 + v(110.0, -10.0), 4.0, VERT);
    fleche(t, v(510.0, 210.0), v(570.0, 205.0), 4.0, GRIS);
    // 3. L'air recolle (vert), on reprend une légère montée.
    let c3 = v(680.0, 200.0);
    petit_avion(t, c3, 12.0, 0.08);
    for k in 0..3 {
        let y = c3.y - 34.0 - k as f32 * 12.0;
        ligne(t, v(c3.x - 75.0, y + 6.0), v(c3.x + 70.0, y - 4.0), 2.0, VERT);
    }
    f_bille(t, v(410.0, 100.0), 34.0, 0.0, 0.0);
}

/// Repère du graphe des puissances : vitesse (0 → 1) en x, puissance en hauteur.
fn pui_x(s: f32) -> f32 {
    120.0 + 660.0 * s
}
fn pui_y(h: f32) -> f32 {
    380.0 - h
}
fn p_necessaire(s: f32) -> f32 {
    70.0 + 520.0 * (s - 0.33) * (s - 0.33)
}
fn p_utile(s: f32) -> f32 {
    200.0 + 120.0 * s - 90.0 * s * s
}

fn d_puissances(t: &mut Toile, r: Regime) {
    let n = 60;
    let pts = |f: fn(f32) -> f32| -> Vec<Vec2> { (0..=n).map(|i| i as f32 / n as f32).map(|s| v(pui_x(s), pui_y(f(s)))).collect() };
    let (pn, pu) = (pts(p_necessaire), pts(p_utile));
    // Régime mis en avant (fond teinté).
    let smin = 0.33;
    match r {
        Regime::Premier => rect(t, pui_x(smin), 40.0, pui_x(1.0), 380.0, [0.88, 0.93, 1.0], 0.0, ENCRE),
        Regime::Second => rect(t, pui_x(0.0), 40.0, pui_x(smin), 380.0, [1.0, 0.92, 0.84], 0.0, ENCRE),
        Regime::Aucun => {}
    }
    // Excédent de puissance (entre les deux courbes).
    let mut zone: Vec<Vec2> = (0..=n)
        .map(|i| i as f32 / n as f32 * 0.9)
        .map(|s| v(pui_x(s), pui_y(p_utile(s))))
        .collect();
    zone.extend((0..=n).rev().map(|i| i as f32 / n as f32 * 0.9).map(|s| v(pui_x(s), pui_y(p_necessaire(s)))));
    t.remplir(&[zone], [0.55, 0.85, 0.55], 0.45);
    fleche(t, v(120.0, 390.0), v(120.0, 30.0), 2.0, ENCRE);
    fleche(t, v(110.0, 380.0), v(800.0, 380.0), 2.0, ENCRE);
    polyligne(t, &pn, 4.0, ROUGE);
    polyligne(t, &pu, 4.0, VERT);
    tiret(t, v(pui_x(smin), 380.0), v(pui_x(smin), pui_y(p_necessaire(smin))), 1.5, GRIS);
    tiret(t, v(pui_x(0.0), 380.0), v(pui_x(0.0), 60.0), 1.5, ROUGE);
}

fn d_manuel(t: &mut Toile) {
    rect(t, 150.0, 70.0, 400.0, 370.0, PAPIER, 2.0, ENCRE);
    rect(t, 420.0, 70.0, 670.0, 370.0, PAPIER, 2.0, ENCRE);
    rect(t, 398.0, 66.0, 422.0, 374.0, [0.05, 0.10, 0.25], 0.0, ENCRE);
    rect(t, 170.0, 90.0, 380.0, 120.0, [0.05, 0.10, 0.25], 0.0, ENCRE);
    for k in 0..7 {
        let y = 145.0 + k as f32 * 30.0;
        ligne(t, v(170.0, y), v(380.0, y), 1.2, PALE);
    }
    for x in [250.0f32, 315.0] {
        ligne(t, v(x, 130.0), v(x, 350.0), 1.2, PALE);
    }
    // Abaque des performances.
    ligne(t, v(450.0, 340.0), v(645.0, 340.0), 2.0, ENCRE);
    ligne(t, v(450.0, 340.0), v(450.0, 100.0), 2.0, ENCRE);
    for (k, col) in [BLEU, VERT, ORANGE, ROUGE].into_iter().enumerate() {
        ligne(t, v(455.0, 320.0 - k as f32 * 22.0), v(640.0, 210.0 - k as f32 * 30.0), 2.5, col);
    }
    tiret(t, v(540.0, 340.0), v(540.0, 230.0), 1.5, GRIS);
    tiret(t, v(540.0, 230.0), v(450.0, 230.0), 1.5, GRIS);
}

fn d_autonomie(t: &mut Toile) {
    // Réservoir : carburant, réserve en bas.
    rect(t, 80.0, 100.0, 220.0, 320.0, BLANC, 2.5, ENCRE);
    rect(t, 82.0, 190.0, 218.0, 318.0, ESSENCE, 0.0, ENCRE);
    for k in 0..8 {
        let x = 86.0 + k as f32 * 17.0;
        ligne(t, v(x, 316.0), v(x + 12.0, 282.0), 3.0, ROUGE);
    }
    ligne(t, v(76.0, 280.0), v(224.0, 280.0), 3.0, ROUGE);
    // Carte : départ, cercle d'autonomie, destination.
    rect(t, 300.0, 40.0, 800.0, 390.0, PAPIER, 1.5, ENCRE);
    let dep = v(420.0, 300.0);
    t.cercle(dep, 230.0, 3.0, BLEU, 1.0, true);
    tiret(t, dep, v(650.0, 160.0), 2.5, VERT);
    t.disque(dep, 9.0, ENCRE, 1.0);
    t.disque(v(650.0, 160.0), 9.0, VERT, 1.0);
}

fn d_moment(t: &mut Toile) {
    let pivot = v(410.0, 300.0);
    forme(t, &[pivot + v(0.0, -18.0), pivot + v(-26.0, 22.0), pivot + v(26.0, 22.0)], METAL, 2.0, ENCRE);
    rect(t, 120.0, 272.0, 700.0, 284.0, TERRE, 1.5, ENCRE);
    rect(t, 140.0, 230.0, 200.0, 272.0, BLEU, 2.0, ENCRE);
    rect(t, 450.0, 200.0, 530.0, 272.0, ORANGE, 2.0, ENCRE);
    fleche(t, v(170.0, 236.0), v(170.0, 262.0), 3.0, BLANC);
    fleche(t, v(490.0, 206.0), v(490.0, 262.0), 4.0, BLANC);
    // Bras de levier : long à gauche, court à droite.
    double_fleche(t, v(170.0, 335.0), v(406.0, 335.0), 2.5, ENCRE);
    double_fleche(t, v(414.0, 335.0), v(490.0, 335.0), 2.5, GRIS);
}

fn d_centre_gravite(t: &mut Toile, tm: f32) {
    let r = rep_profil();
    avion_profil(t, &r, &[], 0.0, 0.0, Train::Tricycle);
    // Carburant dans l'aile, qui baisse.
    let f = (tm / 8.0).fract();
    let haut = 1.38 + 0.16 * (1.0 - f);
    forme(t, &r.ps(&[(0.7, 1.33), (2.1, 1.38), (2.1, haut.min(1.54)), (0.7, (haut - 0.04).min(1.5))]), ESSENCE, 0.0, ENCRE);
    // Passagers et bagages.
    for x in [1.9f32, 1.2] {
        t.disque(r.p(x, 0.86), 0.17 * r.u, [0.05, 0.10, 0.25], 1.0);
    }
    rect(t, r.p(-0.1, 1.0).x, r.p(-0.1, 1.0).y, r.p(0.5, 0.5).x, r.p(0.5, 0.5).y, TERRE, 1.5, ENCRE);
    // Le centre de gravité recule un peu quand le carburant baisse.
    cg_symbole(t, r.p(1.45 - 0.12 * f, 0.42), 14.0);
}

fn d_foyer(t: &mut Toile, tm: f32) {
    // Après une rafale, l'avion stable revient seul à son assiette.
    let k = (tm % 6.0) * 0.7;
    let a = 0.16 * (tm % 6.0 * 2.4).sin() * (-k).exp();
    let r = Rep { c: v(410.0, 200.0), u: 70.0, a };
    avion_profil(t, &r, &[], 0.0, 0.0, Train::Aucun);
    let (cg, fy) = (r.p(1.55, 0.45), r.p(1.0, 0.45));
    tiret(t, cg, v(cg.x, 310.0), 1.5, GRIS);
    tiret(t, fy, v(fy.x, 310.0), 1.5, BLEU);
    cg_symbole(t, cg, 13.0);
    t.cercle(fy, 11.0, 3.0, BLEU, 1.0, false);
    ligne(t, fy - v(8.0, 0.0), fy + v(8.0, 0.0), 2.5, BLEU);
    ligne(t, fy - v(0.0, 8.0), fy + v(0.0, 8.0), 2.5, BLEU);
    double_fleche(t, v(fy.x, 345.0), v(cg.x, 345.0), 2.5, ORANGE);
}

fn d_limites_centrage(t: &mut Toile) {
    rect(t, 150.0, 135.0, 260.0, 165.0, [0.95, 0.60, 0.55], 1.5, ENCRE);
    rect(t, 260.0, 135.0, 560.0, 165.0, [0.60, 0.88, 0.60], 1.5, ENCRE);
    rect(t, 560.0, 135.0, 670.0, 165.0, [0.95, 0.60, 0.55], 1.5, ENCRE);
    for (x, a, col) in [(205.0f32, -0.14f32, ROUGE), (410.0, 0.0, VERT), (615.0, 0.2, ROUGE)] {
        cg_symbole(t, v(x, 150.0), 11.0);
        tiret(t, v(x, 165.0), v(x, 250.0), 1.5, col);
        petit_avion(t, v(x, 300.0), 10.0, a);
    }
    fleche(t, v(165.0, 300.0), v(165.0, 345.0), 3.0, ROUGE);
    let c = v(615.0, 245.0);
    arc(t, c, 30.0, 20.0, 160.0, 2.5, ROUGE);
}

fn d_calcul_centrage(t: &mut Toile) {
    rect(t, 40.0, 60.0, 400.0, 345.0, BLANC, 2.0, ENCRE);
    rect(t, 40.0, 60.0, 400.0, 105.0, [0.88, 0.90, 0.95], 0.0, ENCRE);
    for k in 0..5 {
        ligne(t, v(40.0, 105.0 + k as f32 * 45.0), v(400.0, 105.0 + k as f32 * 45.0), 1.2, PALE);
    }
    ligne(t, v(40.0, 290.0), v(400.0, 290.0), 3.0, ENCRE);
    for x in [190.0f32, 280.0] {
        ligne(t, v(x, 60.0), v(x, 345.0), 1.2, PALE);
    }
    // Enveloppe : masse (haut) en fonction du centrage.
    fleche(t, v(450.0, 370.0), v(450.0, 55.0), 2.0, ENCRE);
    fleche(t, v(440.0, 360.0), v(795.0, 360.0), 2.0, ENCRE);
    forme(t, &[v(500.0, 330.0), v(540.0, 110.0), v(720.0, 90.0), v(760.0, 330.0)], [0.75, 0.92, 0.75], 2.5, VERT);
    let p = v(620.0, 200.0);
    tiret(t, v(450.0, p.y), p, 1.5, GRIS);
    tiret(t, v(p.x, 360.0), p, 1.5, GRIS);
    t.disque(p, 9.0, [0.05, 0.10, 0.25], 1.0);
}

fn d_angle_plane(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 380.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    ligne(t, v(0.0, 380.0), v(820.0, 380.0), 3.0, HERBE);
    let a = v(120.0, 90.0);
    tiret(t, a, v(420.0, 380.0), 2.5, BLEU);
    tiret(t, a, v(560.0, 380.0), 2.5, GRIS);
    tiret(t, a, v(720.0, 380.0), 2.5, VERT);
    for y in [150.0f32, 210.0] {
        fleche(t, v(40.0, y), v(90.0, y), 3.0, BLEU);
    }
    let f = (tm / 9.0).fract();
    let p = a + (v(560.0, 380.0) - a) * f;
    petit_avion(t, p - v(0.0, 6.0), 10.0, -0.2);
}

fn d_point_aboutissement(t: &mut Toile, tm: f32) {
    // Pare-brise : ciel, horizon, sol, le champ visé.
    rect(t, 40.0, 60.0, 560.0, 170.0, CIEL_CLAIR, 0.0, ENCRE);
    rect(t, 40.0, 170.0, 560.0, 340.0, HERBE_FOND, 0.0, ENCRE);
    forme(t, &[v(250.0, 225.0), v(350.0, 225.0), v(430.0, 310.0), v(170.0, 310.0)], [0.55, 0.70, 0.40], 1.5, HERBE);
    let p = v(300.0, 255.0);
    // Le décor s'écarte du point fixe (on s'en rapproche).
    for i in 0..18 {
        let ang = i as f32 * 20.0;
        let d = ((tm * 0.35 + i as f32 * 0.37).fract()) * 260.0;
        let q = sur(p, d, ang);
        if q.y > 176.0 && q.x > 46.0 && q.x < 554.0 && q.y < 334.0 {
            t.disque(q, 2.0 + d / 70.0, [0.35, 0.50, 0.25], 1.0);
        }
    }
    ligne(t, p - v(12.0, 12.0), p + v(12.0, 12.0), 4.0, ORANGE);
    ligne(t, p + v(-12.0, 12.0), p + v(12.0, -12.0), 4.0, ORANGE);
    // Cadre du pare-brise.
    let cadre = [v(40.0, 60.0), v(560.0, 60.0), v(560.0, 340.0), v(40.0, 340.0), v(40.0, 60.0)];
    polyligne(t, &cadre, 12.0, LUNETTE);
    ligne(t, v(300.0, 60.0), v(300.0, 90.0), 8.0, LUNETTE);
    // À droite : ce que dit le mouvement du point.
    for (y0, y1, col) in [(200.0f32, 145.0f32, ROUGE), (215.0, 270.0, BLEU)] {
        fleche(t, v(690.0, y0), v(690.0, y1), 4.0, col);
    }
    t.disque(v(690.0, 207.0), 7.0, ORANGE, 1.0);
}

fn d_trop_haut(t: &mut Toile) {
    rect(t, 0.0, 370.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    rect(t, 560.0, 364.0, 760.0, 372.0, [0.55, 0.70, 0.40], 0.0, ENCRE);
    tiret(t, v(100.0, 140.0), v(600.0, 368.0), 2.0, GRIS);
    // Trop haut : on descend plus raide (traînée).
    petit_avion(t, v(300.0, 115.0), 10.0, -0.25);
    polyligne(t, &[v(345.0, 128.0), v(420.0, 175.0), v(380.0, 225.0), v(470.0, 270.0), v(600.0, 366.0)], 2.5, ORANGE);
    // Trop bas : on vise plus court.
    petit_avion(t, v(300.0, 300.0), 10.0, -0.1);
    tiret(t, v(345.0, 312.0), v(470.0, 366.0), 2.5, BLEU);
    t.disque(v(470.0, 366.0), 7.0, BLEU, 1.0);
}

fn d_prises_terrain(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    for k in 0..3 {
        let x0 = k as f32 * 273.0;
        if k > 0 {
            tiret(t, v(x0, 50.0), v(x0, 370.0), 1.0, PALE);
        }
        rect(t, x0 + 70.0, 330.0, x0 + 220.0, 346.0, BITUME, 0.0, ENCRE);
        let seuil = v(x0 + 72.0, 338.0);
        let ch: Vec<Vec2> = match k {
            0 => vec![v(x0 + 25.0, 110.0), v(x0 + 25.0, 310.0), v(x0 + 45.0, 338.0), seuil],
            1 => vec![v(x0 + 240.0, 170.0), v(x0 + 30.0, 170.0), v(x0 + 12.0, 190.0), v(x0 + 12.0, 318.0), v(x0 + 32.0, 338.0), seuil],
            _ => {
                let mut c = vec![v(x0 + 220.0, 250.0), v(x0 + 90.0, 250.0)];
                c.extend((1..=12).map(|i| sur(v(x0 + 90.0, 294.0), 44.0, 90.0 + i as f32 * 15.0)));
                c.push(seuil);
                c
            }
        };
        for s in ch.windows(2) {
            tiret(t, s[0], s[1], 2.5, BLEU);
        }
        avion_cap(t, ch[0], 6.0, (ch[1] - ch[0]).normalize_or_zero(), &[]);
        for p in &ch[1..ch.len() - 1] {
            t.disque(*p, 5.0, ORANGE, 1.0);
        }
    }
}

fn d_virage_engage(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 380.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    let spirale: Vec<Vec2> = (0..=120)
        .map(|i| {
            let s = i as f32 / 120.0;
            let a = s * 3.0 * std::f32::consts::TAU;
            let r = 1.0 - 0.45 * s;
            v(360.0 + 170.0 * a.cos() * r, 80.0 + s * 270.0 + 40.0 * a.sin() * r)
        })
        .collect();
    for s in spirale.windows(2) {
        tiret(t, s[0], s[1], 1.5, ROUGE);
    }
    if let Some((p, u)) = le_long(&spirale, (tm / 7.0).fract() * longueur(&spirale)) {
        avion_cap(t, p, 7.0, u, &[]);
    }
    f_anemo(t, v(720.0, 120.0), 55.0, 150.0 + 8.0 * (tm * 1.3).sin());
}

fn d_vrille(t: &mut Toile, tm: f32) {
    tiret(t, v(410.0, 60.0), v(410.0, 370.0), 1.5, GRIS);
    for k in 0..6 {
        ellipse(t, v(410.0, 90.0 + k as f32 * 52.0), 60.0, 14.0, 1.2, PALE);
    }
    let f = (tm / 6.0).fract();
    let c = v(410.0, 80.0 + f * 270.0);
    let ang = tm * 3.0;
    let dir = v(ang.cos(), ang.sin());
    avion_cap(t, c, 9.0, dir, &[]);
    // L'aile décrochée (rouge).
    let r = Rep { c, u: 9.0, a: (-dir.x).atan2(-dir.y) };
    t.disque(r.p(-3.6, 1.8), 13.0, ROUGE, 0.55);
    fleche(t, v(540.0, 120.0), v(540.0, 330.0), 4.0, ROUGE);
}

fn d_sortie_vrille(t: &mut Toile) {
    // 1. Gaz réduits.
    let c = carte_etape(t, 0);
    rect(t, c.x - 10.0, c.y - 70.0, c.x + 10.0, c.y + 70.0, CLAIR, 1.5, GRIS);
    t.disque(c + v(0.0, 55.0), 16.0, NOIR, 1.0);
    fleche(t, c + v(45.0, -50.0), c + v(45.0, 50.0), 3.0, ORANGE);
    // 2. Ailerons au neutre.
    let c = carte_etape(t, 1);
    ligne(t, c + v(-60.0, 0.0), c + v(60.0, 0.0), 10.0, NOIR);
    for s in [-1.0f32, 1.0] {
        rect(t, c.x + s * 60.0 - 7.0, c.y - 30.0, c.x + s * 60.0 + 7.0, c.y + 10.0, NOIR, 0.0, ENCRE);
    }
    t.disque(c, 12.0, METAL, 1.0);
    tiret(t, c + v(0.0, -80.0), c + v(0.0, 80.0), 1.5, VERT);
    // 3. Palonnier opposé à la rotation, à fond.
    let c = carte_etape(t, 2);
    rect(t, c.x - 50.0, c.y - 40.0, c.x - 15.0, c.y + 60.0, PALE, 2.0, ENCRE);
    rect(t, c.x + 15.0, c.y - 70.0, c.x + 50.0, c.y + 30.0, SURL, 2.5, ORANGE);
    fleche(t, c + v(32.0, 50.0), c + v(32.0, -55.0), 3.0, ORANGE);
    arc(t, c + v(0.0, -75.0), 30.0, 200.0, 340.0, 2.5, ROUGE);
    // 4. Rendre la main.
    let c = carte_etape(t, 3);
    ligne(t, c + v(0.0, 70.0), c + v(30.0, -50.0), 8.0, NOIR);
    t.disque(c + v(30.0, -55.0), 12.0, NOIR, 1.0);
    t.disque(c + v(0.0, 70.0), 8.0, METAL, 1.0);
    fleche(t, c + v(-20.0, -75.0), c + v(55.0, -75.0), 3.0, ORANGE);
}

fn d_virage_bas(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    rect(t, 600.0, 40.0, 660.0, 260.0, BITUME, 0.0, ENCRE);
    tiret(t, v(630.0, 50.0), v(630.0, 250.0), 1.5, BLANC);
    // Le bon virage, commencé à temps.
    tiret(t, v(80.0, 330.0), v(520.0, 330.0), 2.0, VERT);
    bezier(t, v(520.0, 330.0), v(630.0, 330.0), v(630.0, 262.0), 2.5, VERT, true);
    // Le mauvais : on dépasse l'axe, puis virage serré et lent.
    bezier(t, v(520.0, 330.0), v(700.0, 345.0), v(705.0, 300.0), 3.0, ROUGE, false);
    bezier(t, v(705.0, 300.0), v(705.0, 255.0), v(645.0, 262.0), 3.0, ROUGE, false);
    avion_cap(t, v(700.0, 290.0), 6.0, v(-0.2, -1.0), &[]);
    // Vue arrière : forte inclinaison.
    rect(t, 70.0, 90.0, 330.0, 220.0, CIEL_CLAIR, 2.0, ROUGE);
    ligne(t, v(70.0, 200.0), v(330.0, 200.0), 3.0, HERBE);
    avion_arriere(t, v(200.0, 150.0), 30.0, 1.0, 0.0, false);
}

fn d_panne_reflexes(t: &mut Toile) {
    let c = carte_etape(t, 0);
    f_anemo(t, c, 62.0, 68.0);
    let c = carte_etape(t, 1);
    rect(t, c.x - 65.0, c.y - 55.0, c.x + 65.0, c.y + 55.0, [0.80, 0.72, 0.50], 2.0, VERT);
    for k in 0..6 {
        let x = c.x - 55.0 + k as f32 * 22.0;
        ligne(t, v(x, c.y - 50.0), v(x, c.y + 50.0), 1.5, TERRE);
    }
    fleche(t, c + v(50.0, 0.0), c + v(-50.0, 0.0), 4.0, VERT);
    let c = carte_etape(t, 2);
    rect(t, c.x - 50.0, c.y - 70.0, c.x + 50.0, c.y + 70.0, PAPIER, 2.0, ENCRE);
    for k in 0..5 {
        let y = c.y - 45.0 + k as f32 * 24.0;
        polyligne(t, &[v(c.x - 38.0, y), v(c.x - 32.0, y + 6.0), v(c.x - 22.0, y - 6.0)], 2.5, VERT);
        ligne(t, v(c.x - 12.0, y), v(c.x + 38.0, y), 2.0, GRIS);
    }
    let c = carte_etape(t, 3);
    rect(t, c.x - 55.0, c.y - 25.0, c.x + 55.0, c.y + 45.0, [0.12, 0.13, 0.15], 2.0, ENCRE);
    rect(t, c.x - 35.0, c.y - 10.0, c.x + 20.0, c.y + 12.0, NOIR, 1.0, GRIS);
    ligne(t, c + v(40.0, -25.0), c + v(40.0, -75.0), 3.0, ENCRE);
    for k in 1..=3 {
        arc(t, c + v(40.0, -78.0), k as f32 * 12.0, 30.0, 150.0, 2.0, ORANGE);
    }
}

fn d_choix_terrain(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    for i in 0..24usize {
        let c = v(60.0 + ((i * 53) % 200) as f32, 30.0 + ((i * 37) % 100) as f32);
        t.disque(c, 16.0, [0.18, 0.40, 0.15], 1.0);
    }
    ville(t, v(660.0, 90.0), 1.6);
    // Ligne électrique : pylônes et câbles.
    for (a, b) in [(v(40.0, 205.0), v(780.0, 235.0))] {
        ligne(t, a, b, 2.0, ENCRE);
        for k in 0..5 {
            let p = a + (b - a) * (k as f32 / 4.0);
            forme(t, &[p + v(0.0, -10.0), p + v(-6.0, 8.0), p + v(6.0, 8.0)], METAL, 1.0, ENCRE);
        }
    }
    // Petit champ encombré, trop court.
    rect(t, 150.0, 270.0, 290.0, 355.0, [0.88, 0.82, 0.60], 1.5, TERRE);
    for p in [v(180.0, 300.0), v(250.0, 330.0)] {
        t.disque(p, 10.0, [0.18, 0.40, 0.15], 1.0);
    }
    ligne(t, v(200.0, 290.0), v(240.0, 340.0), 4.0, ROUGE);
    ligne(t, v(240.0, 290.0), v(200.0, 340.0), 4.0, ROUGE);
    // Le bon champ, face au vent.
    rect(t, 380.0, 270.0, 770.0, 385.0, [0.86, 0.78, 0.55], 4.0, VERT);
    for k in 0..9 {
        let y = 280.0 + k as f32 * 12.0;
        ligne(t, v(388.0, y), v(762.0, y), 1.0, TERRE);
    }
    fleche(t, v(720.0, 330.0), v(440.0, 330.0), 5.0, VERT);
    for y in [40.0f32] {
        fleche(t, v(330.0, y), v(430.0, y), 4.0, BLEU);
    }
    avion_cap(t, v(520.0, 150.0), 7.0, v(-0.4, 1.0).normalize(), &[]);
}

fn d_atterrissage_force(t: &mut Toile) {
    rect(t, 0.0, 360.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    rect(t, 300.0, 354.0, 760.0, 362.0, [0.75, 0.68, 0.45], 0.0, ENCRE);
    for x in [453.0f32, 607.0] {
        ligne(t, v(x, 345.0), v(x, 368.0), 2.0, ENCRE);
    }
    for p in [v(250.0, 330.0), v(780.0, 335.0)] {
        ligne(t, p + v(0.0, 28.0), p, 3.0, TERRE);
        t.disque(p, 18.0, [0.18, 0.40, 0.15], 1.0);
    }
    tiret(t, v(60.0, 90.0), v(453.0, 358.0), 2.5, BLEU);
    petit_avion(t, v(200.0, 180.0), 11.0, -0.2);
    t.disque(v(453.0, 356.0), 8.0, VERT, 1.0);
    rect(t, 520.0, 40.0, 760.0, 155.0, BLANC, 2.0, ROUGE);
}

fn d_panne_decollage(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    rect(t, 380.0, 200.0, 440.0, 410.0, BITUME, 0.0, ENCRE);
    tiret(t, v(410.0, 210.0), v(410.0, 400.0), 1.5, BLANC);
    let p = v(410.0, 170.0);
    let secteur: Vec<Vec2> = std::iter::once(p).chain((0..=12).map(|i| sur(p, 140.0, 60.0 + i as f32 * 5.0))).collect();
    forme(t, &secteur, [0.60, 0.88, 0.60], 2.0, VERT);
    avion_cap(t, p, 8.0, v(0.0, -1.0), &[]);
    let demi = pts_bezier(p + v(15.0, 0.0), v(640.0, 140.0), v(470.0, 330.0), 20);
    polyligne(t, &demi, 3.0, ROUGE);
    fleche(t, demi[18], demi[20], 3.0, ROUGE);
    let x = v(560.0, 250.0);
    ligne(t, x - v(22.0, 22.0), x + v(22.0, 22.0), 6.0, ROUGE);
    ligne(t, x + v(-22.0, 22.0), x + v(22.0, -22.0), 6.0, ROUGE);
}

fn d_amerrissage(t: &mut Toile, tm: f32) {
    rect(t, 0.0, 0.0, 820.0, 290.0, CIEL_CLAIR, 0.0, ENCRE);
    rect(t, 0.0, 290.0, 820.0, 420.0, EAU, 0.0, ENCRE);
    for (k, y) in [300.0f32, 330.0, 360.0].into_iter().enumerate() {
        let pts: Vec<Vec2> = (0..=60).map(|i| v(i as f32 * 14.0, y + 5.0 * ((i as f32 * 0.5) + tm * 1.2 + k as f32).sin())).collect();
        polyligne(t, &pts, 2.0, BLANC);
    }
    let f = (tm / 7.0).fract();
    let x = 120.0 + f * 320.0;
    let y = 210.0 + (f * 1.6).min(1.0) * 72.0;
    petit_avion(t, v(x, y), 11.0, 0.08);
    // Gilet de sauvetage.
    let g = v(680.0, 140.0);
    forme(t, &[g + v(-40.0, -45.0), g + v(-12.0, -45.0), g + v(0.0, -20.0), g + v(12.0, -45.0), g + v(40.0, -45.0), g + v(40.0, 50.0), g + v(-40.0, 50.0)], ORANGE, 2.0, ENCRE);
    ligne(t, g + v(-40.0, 10.0), g + v(40.0, 10.0), 3.0, JAUNE);
}

fn d_plan_vol(t: &mut Toile) {
    rect(t, 40.0, 40.0, 330.0, 380.0, BLANC, 2.0, ENCRE);
    rect(t, 40.0, 40.0, 330.0, 78.0, [0.05, 0.10, 0.25], 0.0, ENCRE);
    for k in 0..5 {
        let y = 122.0 + k as f32 * 45.0;
        rect(t, 60.0, y, 310.0, y + 16.0, CLAIR, 1.0, PALE);
    }
    rect(t, 360.0, 40.0, 800.0, 380.0, PAPIER, 1.5, ENCRE);
    let (a, b) = (v(420.0, 320.0), v(740.0, 100.0));
    tiret(t, a, b, 3.0, BLEU);
    t.disque(a, 9.0, ENCRE, 1.0);
    t.disque(b, 9.0, VERT, 1.0);
    horloge(t, v(470.0, 130.0), 45.0, 9.0, 30.0);
    horloge(t, v(700.0, 300.0), 45.0, 11.0, 15.0);
}

fn d_cloture(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 210.0, [0.93, 0.98, 0.93], 0.0, ENCRE);
    rect(t, 0.0, 210.0, 820.0, 420.0, [0.99, 0.93, 0.92], 0.0, ENCRE);
    rect(t, 60.0, 150.0, 420.0, 166.0, BITUME, 0.0, ENCRE);
    petit_avion(t, v(330.0, 132.0), 9.0, 0.0);
    t.disque(v(600.0, 105.0), 48.0, VERT, 1.0);
    polyligne(t, &[v(575.0, 105.0), v(595.0, 125.0), v(628.0, 85.0)], 8.0, BLANC);
    horloge(t, v(200.0, 315.0), 55.0, 14.0, 40.0);
    arc(t, v(200.0, 315.0), 64.0, 90.0, -40.0, 5.0, ROUGE);
    helico(t, v(600.0, 315.0), 1.4);
    tiret(t, v(470.0, 350.0), v(520.0, 330.0), 2.0, ROUGE);
}

fn d_appel(t: &mut Toile, mayday: bool) {
    let col = if mayday { ROUGE } else { ORANGE };
    let av = v(130.0, 240.0);
    petit_avion(t, av, 12.0, if mayday { -0.15 } else { 0.0 });
    if mayday {
        for k in 0..5 {
            t.disque(av + v(30.0 - k as f32 * 22.0, -40.0 - k as f32 * 10.0), 9.0 + k as f32 * 3.0, [0.40, 0.42, 0.45], 0.7);
        }
    }
    let bulle = [v(250.0, 70.0), v(560.0, 70.0), v(560.0, 160.0), v(270.0, 160.0), v(210.0, 200.0), v(240.0, 160.0), v(250.0, 160.0)];
    forme(t, &bulle, BLANC, 4.0, col);
    rect(t, 590.0, 60.0, 800.0, if mayday { 320.0 } else { 220.0 }, BLANC, 2.0, PALE);
    let n = if mayday { 5 } else { 3 };
    for k in 0..n {
        t.disque(v(602.0, 90.0 + k as f32 * 50.0), 5.0, col, 1.0);
    }
}

fn d_elt(t: &mut Toile, tm: f32) {
    rect(t, 40.0, 150.0, 330.0, 235.0, [0.10, 0.11, 0.13], 2.0, ENCRE);
    rect(t, 110.0, 170.0, 260.0, 212.0, NOIR, 1.5, GRIS);
    for x in [70.0f32, 290.0] {
        t.disque(v(x, 192.0), 11.0, METAL, 1.0);
    }
    rect(t, 430.0, 230.0, 520.0, 320.0, ORANGE, 2.0, ENCRE);
    ligne(t, v(475.0, 230.0), v(475.0, 170.0), 3.0, ENCRE);
    let ondes = (tm * 50.0) % 40.0;
    for k in 0..3 {
        arc(t, v(475.0, 168.0), 15.0 + ondes + k as f32 * 40.0, 25.0, 155.0, 2.0, ORANGE);
    }
    satellite(t, v(700.0, 80.0));
    tiret(t, v(490.0, 160.0), v(680.0, 90.0), 1.5, CIEL);
}

fn d_alerte(t: &mut Toile) {
    rect(t, 60.0, 160.0, 200.0, 260.0, CLAIR, 2.0, ENCRE);
    for k in 0..3 {
        rect(t, 75.0 + k as f32 * 42.0, 180.0, 105.0 + k as f32 * 42.0, 210.0, CIEL, 1.0, ENCRE);
    }
    ligne(t, v(180.0, 160.0), v(180.0, 110.0), 3.0, ENCRE);
    for k in 1..=2 {
        arc(t, v(180.0, 108.0), k as f32 * 14.0, 30.0, 150.0, 2.0, BLEU);
    }
    fleche(t, v(210.0, 180.0), v(280.0, 130.0), 3.0, ROUGE);
    helico(t, v(345.0, 110.0), 1.0);
    // Signaux au sol.
    rect(t, 430.0, 230.0, 790.0, 360.0, HERBE_FOND, 1.5, HERBE);
    polyligne(t, &[v(490.0, 260.0), v(520.0, 335.0), v(550.0, 260.0)], 9.0, BLANC);
    ligne(t, v(670.0, 262.0), v(740.0, 335.0), 9.0, BLANC);
    ligne(t, v(740.0, 262.0), v(670.0, 335.0), 9.0, BLANC);
    // Interception : un avion militaire à côté.
    petit_avion(t, v(540.0, 120.0), 7.0, 0.0);
    let j = v(700.0, 100.0);
    forme(t, &[j + v(45.0, 0.0), j + v(-25.0, -28.0), j + v(-40.0, 0.0), j + v(-25.0, 28.0)], METAL, 2.0, ENCRE);
}

// ---------------------------------------------------------------------------
// Phases 5 à 7 — Réglementation, licences, facteurs humains.
// ---------------------------------------------------------------------------

const MARINE: C = [0.05, 0.10, 0.25];
const PEAU: C = [0.55, 0.38, 0.26];

/// Pyramide OACI / Europe / État ; `n` : étage mis en avant (0 : aucun).
fn d_organismes(t: &mut Toile, n: u8) {
    let (sx, sy, base, hw) = (330.0f32, 40.0f32, 360.0f32, 230.0f32);
    let demi = |y: f32| hw * (y - sy) / (base - sy);
    let etages = [(sy, 147.0f32), (147.0, 253.0), (253.0, base)];
    for (k, (y0, y1)) in etages.into_iter().enumerate() {
        let on = n as usize == k + 1;
        let pts = if k == 0 {
            vec![v(sx, y0), v(sx + demi(y1), y1), v(sx - demi(y1), y1)]
        } else {
            vec![v(sx - demi(y0), y0), v(sx + demi(y0), y0), v(sx + demi(y1), y1), v(sx - demi(y1), y1)]
        };
        forme(t, &pts, if on { SURL } else { CLAIR }, if on { 3.5 } else { 2.0 }, if on { ORANGE } else { GRIS });
    }
    // OACI : le globe.
    let g = v(sx, 112.0);
    t.disque(g, 24.0, [0.45, 0.68, 0.92], 1.0);
    ellipse(t, g, 11.0, 24.0, 1.2, BLANC);
    ligne(t, g - v(24.0, 0.0), g + v(24.0, 0.0), 1.2, BLANC);
    t.cercle(g, 24.0, 2.0, ENCRE, 1.0, false);
    // Europe : des États sous une même règle.
    rect(t, sx - 70.0, 182.0, sx + 70.0, 190.0, MARINE, 0.0, ENCRE);
    for k in 0..5 {
        let x = sx - 64.0 + k as f32 * 30.0;
        rect(t, x, 198.0, x + 20.0, 222.0, BLANC, 1.5, BLEU);
        ligne(t, v(x + 10.0, 190.0), v(x + 10.0, 198.0), 1.5, MARINE);
    }
    // État : le bâtiment de l'administration.
    forme(t, &[v(sx - 60.0, 290.0), v(sx, 268.0), v(sx + 60.0, 290.0)], PALE, 1.5, ENCRE);
    rect(t, sx - 55.0, 290.0, sx + 55.0, 335.0, BLANC, 1.5, ENCRE);
    for k in 0..4 {
        let x = sx - 42.0 + k as f32 * 26.0;
        rect(t, x, 296.0, x + 8.0, 330.0, PALE, 0.0, ENCRE);
    }
}

fn d_bea(t: &mut Toile) {
    rect(t, 0.0, 330.0, 820.0, 420.0, HERBE_FOND, 0.0, ENCRE);
    let r = Rep { c: v(220.0, 305.0), u: 14.0, a: -0.25 };
    avion_profil(t, &r, &[], 0.0, 0.0, Train::Aucun);
    for k in 0..3 {
        t.disque(v(160.0 + k as f32 * 40.0, 330.0), 6.0, GRIS, 1.0);
    }
    let l = v(300.0, 235.0);
    t.cercle(l, 55.0, 6.0, MARINE, 1.0, false);
    t.disque(l, 50.0, CIEL_CLAIR, 0.35);
    ligne(t, l + v(39.0, 39.0), l + v(85.0, 85.0), 10.0, MARINE);
    fleche(t, v(400.0, 200.0), v(510.0, 200.0), 4.0, GRIS);
    rect(t, 520.0, 80.0, 700.0, 330.0, BLANC, 2.0, ENCRE);
    rect(t, 520.0, 80.0, 700.0, 110.0, MARINE, 0.0, ENCRE);
    for k in 0..7 {
        let y = 135.0 + k as f32 * 26.0;
        ligne(t, v(540.0, y), v(680.0 - (k % 3) as f32 * 25.0, y), 2.0, PALE);
    }
}

fn d_documentation(t: &mut Toile) {
    // L'AIP : gros classeur.
    rect(t, 80.0, 90.0, 250.0, 300.0, MARINE, 2.0, ENCRE);
    rect(t, 92.0, 102.0, 238.0, 288.0, [0.12, 0.20, 0.42], 0.0, ENCRE);
    rect(t, 115.0, 140.0, 215.0, 180.0, BLANC, 1.5, ENCRE);
    for k in 0..3 {
        t.disque(v(98.0, 140.0 + k as f32 * 60.0), 5.0, METAL, 1.0);
    }
    // Une carte pliée.
    forme(t, &[v(300.0, 100.0), v(370.0, 90.0), v(450.0, 100.0), v(520.0, 90.0), v(520.0, 300.0), v(450.0, 310.0), v(370.0, 300.0), v(300.0, 310.0)], PAPIER, 2.0, ENCRE);
    for x in [370.0f32, 450.0] {
        tiret(t, v(x, 92.0), v(x, 308.0), 1.0, GRIS);
    }
    polyligne(t, &pts_bezier(v(305.0, 260.0), v(410.0, 150.0), v(515.0, 230.0), 16), 5.0, EAU);
    t.cercle(v(420.0, 160.0), 22.0, 2.5, BLEU, 1.0, true);
    // Le NOTAM.
    rect(t, 570.0, 90.0, 760.0, 300.0, BLANC, 2.0, ENCRE);
    forme(t, &[v(665.0, 110.0), v(700.0, 170.0), v(630.0, 170.0)], JAUNE, 2.0, ENCRE);
    ligne(t, v(665.0, 128.0), v(665.0, 152.0), 4.0, ENCRE);
    t.disque(v(665.0, 162.0), 3.0, ENCRE, 1.0);
    for k in 0..5 {
        let y = 195.0 + k as f32 * 20.0;
        ligne(t, v(590.0, y), v(740.0 - (k % 2) as f32 * 30.0, y), 2.0, PALE);
    }
}

/// Carte de licence (photo, lignes, en-tête de couleur).
fn carte_licence(t: &mut Toile, x0: f32, y0: f32, w: f32, h: f32, tete: C) {
    rect(t, x0, y0, x0 + w, y0 + h, BLANC, 2.5, ENCRE);
    rect(t, x0, y0, x0 + w, y0 + h * 0.22, tete, 0.0, ENCRE);
    rect(t, x0 + w * 0.07, y0 + h * 0.32, x0 + w * 0.32, y0 + h * 0.85, CLAIR, 1.5, GRIS);
    t.disque(v(x0 + w * 0.195, y0 + h * 0.5), h * 0.09, PALE, 1.0);
    for k in 0..4 {
        let y = y0 + h * (0.38 + k as f32 * 0.13);
        ligne(t, v(x0 + w * 0.4, y), v(x0 + w * 0.92 - (k % 2) as f32 * w * 0.12, y), 2.0, PALE);
    }
}

fn d_licence_cartes(t: &mut Toile) {
    carte_licence(t, 80.0, 90.0, 300.0, 190.0, CIEL);
    carte_licence(t, 440.0, 90.0, 300.0, 190.0, MARINE);
    petit_avion(t, v(330.0, 115.0), 4.0, 0.0);
    let g = v(705.0, 110.0);
    t.disque(g, 13.0, [0.45, 0.68, 0.92], 1.0);
    ellipse(t, g, 6.0, 13.0, 1.0, BLANC);
    ligne(t, g - v(13.0, 0.0), g + v(13.0, 0.0), 1.0, BLANC);
}

fn d_parcours_licence(t: &mut Toile) {
    let xs = [90.0f32, 250.0, 410.0, 570.0, 730.0];
    for w in xs.windows(2) {
        fleche(t, v(w[0] + 55.0, 190.0), v(w[1] - 55.0, 190.0), 3.0, GRIS);
    }
    for (k, x) in xs.into_iter().enumerate() {
        let c = v(x, 190.0);
        let fin = k == 4;
        t.disque(c, 50.0, if fin { [0.80, 0.94, 0.80] } else { BLANC }, 1.0);
        t.cercle(c, 50.0, 3.0, if fin { VERT } else { MARINE }, 1.0, false);
        match k {
            0 => {
                rect(t, x - 30.0, 168.0, x, 212.0, CIEL, 1.5, ENCRE);
                rect(t, x, 168.0, x + 30.0, 212.0, CIEL, 1.5, ENCRE);
            }
            1 => {
                rect(t, x - 22.0, 160.0, x + 22.0, 220.0, PAPIER, 1.5, ENCRE);
                for j in 0..4 {
                    let y = 172.0 + j as f32 * 12.0;
                    rect(t, x - 16.0, y - 4.0, x - 8.0, y + 4.0, BLANC, 1.0, ENCRE);
                    ligne(t, v(x - 4.0, y), v(x + 16.0, y), 1.5, GRIS);
                }
            }
            2 => petit_avion(t, c, 7.0, 0.1),
            3 => {
                t.disque(c + v(-10.0, -16.0), 13.0, PEAU, 1.0);
                forme(t, &[c + v(-30.0, 26.0), c + v(-24.0, 0.0), c + v(4.0, 0.0), c + v(10.0, 26.0)], MARINE, 0.0, ENCRE);
                rect(t, x + 10.0, 170.0, x + 34.0, 205.0, PAPIER, 1.5, ENCRE);
            }
            _ => carte_licence(t, x - 34.0, 168.0, 68.0, 44.0, MARINE),
        }
    }
}

fn d_qualifications(t: &mut Toile) {
    carte_licence(t, 300.0, 130.0, 220.0, 140.0, MARINE);
    let badges = [v(150.0, 110.0), v(150.0, 300.0), v(670.0, 110.0), v(670.0, 300.0)];
    let fond = [0.10, 0.15, 0.35];
    for (k, b) in badges.into_iter().enumerate() {
        tiret(t, b, v(410.0, 200.0), 1.5, PALE);
        t.disque(b, 45.0, fond, 1.0);
        t.cercle(b, 45.0, 3.0, JAUNE, 1.0, false);
        match k {
            0 => {
                t.disque(b, 22.0, JAUNE, 1.0);
                t.disque(b + v(10.0, -8.0), 20.0, fond, 1.0);
            }
            1 => {
                forme(t, &[b + v(-30.0, 22.0), b + v(-5.0, -22.0), b + v(8.0, 0.0), b + v(16.0, -12.0), b + v(32.0, 22.0)], BLANC, 0.0, ENCRE);
            }
            2 => {
                t.disque(b + v(0.0, 8.0), 16.0, NOIR, 1.0);
                t.disque(b + v(0.0, 8.0), 7.0, METAL, 1.0);
                fleche(t, b + v(24.0, 18.0), b + v(24.0, -24.0), 3.0, JAUNE);
            }
            _ => {
                for a in [20.0f32, 200.0] {
                    forme(t, &[b, sur(b, 32.0, a - 8.0), sur(b, 34.0, a), sur(b, 32.0, a + 8.0)], BLANC, 0.0, ENCRE);
                }
                t.disque(b, 7.0, JAUNE, 1.0);
            }
        }
    }
    // Carte cachée par les traits : on la repeint par-dessus.
    carte_licence(t, 300.0, 130.0, 220.0, 140.0, MARINE);
}

fn d_recence(t: &mut Toile) {
    rect(t, 80.0, 80.0, 560.0, 330.0, BLANC, 2.0, ENCRE);
    let (nx, ny) = (13usize, 7usize);
    let (cw, ch) = (480.0 / nx as f32, 250.0 / ny as f32);
    for i in 0..=nx {
        ligne(t, v(80.0 + i as f32 * cw, 80.0), v(80.0 + i as f32 * cw, 330.0), 1.0, PALE);
    }
    for j in 0..=ny {
        ligne(t, v(80.0, 80.0 + j as f32 * ch), v(560.0, 80.0 + j as f32 * ch), 1.0, PALE);
    }
    for (i, j) in [(2usize, 3usize), (6, 1), (10, 5)] {
        let c = v(80.0 + (i as f32 + 0.5) * cw, 80.0 + (j as f32 + 0.5) * ch);
        t.disque(c, 13.0, VERT, 1.0);
        petit_avion(t, c, 1.6, 0.0);
    }
    for k in 0..3 {
        let c = v(640.0 + k as f32 * 50.0, 170.0);
        t.disque(c, 20.0, VERT, 1.0);
        polyligne(t, &[c + v(-9.0, 0.0), c + v(-2.0, 8.0), c + v(10.0, -8.0)], 4.0, BLANC);
    }
}

fn d_medical(t: &mut Toile) {
    // Stéthoscope.
    let c = v(200.0, 190.0);
    polyligne(t, &[c + v(-50.0, -110.0), c + v(-50.0, -40.0), c + v(0.0, 10.0), c + v(50.0, -40.0), c + v(50.0, -110.0)], 6.0, MARINE);
    polyligne(t, &pts_bezier(c + v(0.0, 10.0), c + v(0.0, 80.0), c + v(60.0, 90.0), 14), 6.0, MARINE);
    t.disque(c + v(70.0, 92.0), 22.0, METAL, 1.0);
    t.disque(c + v(70.0, 92.0), 12.0, CLAIR, 1.0);
    // Le certificat.
    rect(t, 420.0, 70.0, 720.0, 330.0, BLANC, 2.0, ENCRE);
    rect(t, 420.0, 70.0, 720.0, 115.0, MARINE, 0.0, ENCRE);
    for k in 0..5 {
        let y = 145.0 + k as f32 * 28.0;
        ligne(t, v(445.0, y), v(640.0 - (k % 2) as f32 * 40.0, y), 2.0, PALE);
    }
    // Cœur (aptitude) et tampon.
    let h = v(670.0, 160.0);
    t.disque(h + v(-9.0, -4.0), 11.0, ROUGE, 1.0);
    t.disque(h + v(9.0, -4.0), 11.0, ROUGE, 1.0);
    forme(t, &[h + v(-19.0, 0.0), h + v(19.0, 0.0), h + v(0.0, 22.0)], ROUGE, 0.0, ENCRE);
    t.cercle(v(660.0, 280.0), 30.0, 3.0, BLEU, 1.0, false);
    t.cercle(v(660.0, 280.0), 22.0, 1.5, BLEU, 1.0, false);
}

fn d_altitude(t: &mut Toile) {
    rect(t, 0.0, 0.0, 820.0, 380.0, [0.88, 0.93, 1.0], 0.0, ENCRE);
    rect(t, 0.0, 380.0, 820.0, 420.0, EAU, 0.0, ENCRE);
    forme(t, &[v(540.0, 380.0), v(660.0, 150.0), v(700.0, 200.0), v(740.0, 120.0), v(820.0, 260.0), v(820.0, 380.0)], RELIEF, 2.0, TERRE);
    forme(t, &[v(645.0, 180.0), v(660.0, 150.0), v(675.0, 172.0)], BLANC, 0.0, ENCRE);
    ligne(t, v(125.0, 380.0), v(125.0, 70.0), 2.0, ENCRE);
    for y in [365.0f32, 230.0, 95.0] {
        ligne(t, v(118.0, y), v(132.0, y), 2.0, ENCRE);
    }
    // L'air : des molécules de moins en moins serrées.
    let mut graine = 7u32;
    for k in 0..520 {
        graine = graine.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let x = 300.0 + (graine >> 8) as f32 % 220.0;
        graine = graine.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let u = ((graine >> 8) % 1000) as f32 / 1000.0;
        // Densité qui décroît avec la hauteur : plus de points en bas.
        let y = 375.0 - 300.0 * u * u * (1.0 + (k % 3) as f32 * 0.15).min(1.0);
        t.disque(v(x, y), 2.6, if k % 5 == 0 { ROUGE } else { CIEL }, 1.0);
    }
}

fn d_hypoxie(t: &mut Toile) {
    let x = |s: f32| 110.0 + 660.0 * s;
    fleche(t, v(110.0, 380.0), v(110.0, 60.0), 2.0, ENCRE);
    fleche(t, v(100.0, 370.0), v(800.0, 370.0), 2.0, ENCRE);
    let ressenti: Vec<Vec2> = (0..=40).map(|i| i as f32 / 40.0).map(|s| v(x(s), 110.0 - 10.0 * s)).collect();
    let reel: Vec<Vec2> = (0..=40).map(|i| i as f32 / 40.0).map(|s| v(x(s), 110.0 + 210.0 * s * s)).collect();
    let mut zone = ressenti.clone();
    zone.extend(reel.iter().rev().copied());
    t.remplir(&[zone], [1.0, 0.75, 0.45], 0.35);
    for s in ressenti.windows(2) {
        tiret(t, s[0], s[1], 3.0, VERT);
    }
    polyligne(t, &reel, 4.0, ROUGE);
}

/// Poumons stylisés ; `rapide` : respiration courte et rapide.
fn poumons(t: &mut Toile, c: Vec2, rapide: bool) {
    ligne(t, c + v(0.0, -80.0), c + v(0.0, -20.0), 8.0, CLAIR);
    for s in [-1.0f32, 1.0] {
        let pts: Vec<Vec2> = (0..24)
            .map(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                c + v(s * 42.0 + 30.0 * a.cos(), 20.0 + 55.0 * a.sin())
            })
            .collect();
        forme(t, &pts, [0.95, 0.70, 0.70], 2.0, [0.60, 0.25, 0.25]);
        ligne(t, c + v(0.0, -20.0), c + v(s * 30.0, 10.0), 4.0, [0.60, 0.25, 0.25]);
    }
    let (n, amp) = if rapide { (14.0, 10.0) } else { (3.0, 22.0) };
    let onde: Vec<Vec2> = (0..=80).map(|i| i as f32 / 80.0).map(|s| v(c.x - 140.0 + 280.0 * s, c.y + 140.0 + amp * (s * n * std::f32::consts::TAU).sin())).collect();
    polyligne(t, &onde, 3.0, if rapide { ROUGE } else { VERT });
}

fn d_hyperventilation(t: &mut Toile) {
    poumons(t, v(220.0, 150.0), true);
    poumons(t, v(600.0, 150.0), false);
    fleche(t, v(370.0, 170.0), v(450.0, 170.0), 5.0, VERT);
}

fn d_oreille(t: &mut Toile) {
    rect(t, 0.0, 150.0, 250.0, 270.0, [0.94, 0.80, 0.70], 0.0, ENCRE);
    rect(t, 40.0, 190.0, 250.0, 230.0, [0.99, 0.94, 0.90], 0.0, ENCRE);
    t.disque(v(340.0, 210.0), 72.0, [0.94, 0.80, 0.70], 1.0);
    t.disque(v(340.0, 210.0), 62.0, [0.92, 0.95, 1.0], 1.0);
    polyligne(t, &[v(380.0, 260.0), v(440.0, 310.0), v(520.0, 360.0)], 20.0, [0.94, 0.80, 0.70]);
    polyligne(t, &[v(380.0, 260.0), v(440.0, 310.0), v(520.0, 360.0)], 9.0, [0.92, 0.95, 1.0]);
    rect(t, 510.0, 340.0, 620.0, 400.0, [0.94, 0.80, 0.70], 0.0, ENCRE);
    ellipse(t, v(256.0, 210.0), 6.0, 50.0, 4.0, [0.85, 0.45, 0.35]);
    fleche(t, v(140.0, 160.0), v(240.0, 196.0), 4.0, ROUGE);
    fleche(t, v(140.0, 262.0), v(240.0, 226.0), 4.0, ROUGE);
    // Les osselets.
    polyligne(t, &[v(262.0, 205.0), v(300.0, 190.0), v(330.0, 200.0), v(360.0, 185.0)], 4.0, [0.80, 0.75, 0.60]);
}

fn d_monoxyde(t: &mut Toile, tm: f32) {
    rect(t, 60.0, 110.0, 240.0, 230.0, METAL, 2.0, ENCRE);
    for k in 0..5 {
        let y = 125.0 + k as f32 * 20.0;
        ligne(t, v(70.0, y), v(230.0, y), 2.0, [0.35, 0.37, 0.40]);
    }
    let echappement = [v(200.0, 230.0), v(200.0, 300.0), v(400.0, 300.0)];
    polyligne(t, &echappement, 14.0, [0.40, 0.40, 0.42]);
    rect(t, 250.0, 283.0, 340.0, 317.0, [1.0, 0.85, 0.70], 3.0, ORANGE);
    let conduit = [v(300.0, 283.0), v(300.0, 200.0), v(520.0, 200.0)];
    polyligne(t, &conduit, 16.0, CLAIR);
    rect(t, 520.0, 100.0, 780.0, 300.0, CIEL_CLAIR, 2.5, ENCRE);
    t.disque(v(650.0, 175.0), 25.0, PEAU, 1.0);
    forme(t, &[v(615.0, 260.0), v(625.0, 205.0), v(675.0, 205.0), v(685.0, 260.0)], MARINE, 0.0, ENCRE);
    courant(t, &conduit, tm, [0.35, 0.35, 0.38]);
    for k in 0..6 {
        let p = v(560.0 + ((k * 37) % 180) as f32, 120.0 + ((k * 53) % 150) as f32 + 6.0 * (tm * 2.0 + k as f32).sin());
        t.disque(p, 5.0, [0.40, 0.40, 0.43], 0.8);
    }
    etincelle(t, v(300.0, 300.0), 10.0);
}

/// Champ de vision : ciel, sol, et voile sombre depuis le bord (`voile` de 0 à 1).
fn champ_vision(t: &mut Toile, c: Vec2, r: f32, voile: f32, noir: bool) {
    let pts_ciel: Vec<Vec2> = (0..=18).map(|i| sur(c, r, i as f32 * 10.0)).collect();
    forme(t, &pts_ciel, CIEL_CLAIR, 0.0, ENCRE);
    let pts_sol: Vec<Vec2> = (0..=18).map(|i| sur(c, r, 180.0 + i as f32 * 10.0)).collect();
    forme(t, &pts_sol, HERBE_FOND, 0.0, ENCRE);
    ligne(t, c - v(r, 0.0), c + v(r, 0.0), 2.0, HERBE);
    petit_avion(t, c + v(0.0, -r * 0.35), 3.0, 0.0);
    let interieur = r * (1.0 - voile);
    let mut rr = r;
    while rr > interieur {
        let k = (r - rr) / (r - interieur).max(1.0);
        let col = if noir { NOIR } else { [0.45, 0.46, 0.50] };
        t.cercle(c, rr, 4.0, col, (1.0 - k * 0.7).clamp(0.2, 1.0), false);
        rr -= 3.0;
    }
    t.cercle(c, r, 3.0, ENCRE, 1.0, false);
}

fn d_accelerations(t: &mut Toile) {
    champ_vision(t, v(140.0, 190.0), 90.0, 0.0, false);
    champ_vision(t, v(410.0, 190.0), 90.0, 0.45, false);
    champ_vision(t, v(680.0, 190.0), 90.0, 0.72, true);
    for x in [520.0f32, 790.0] {
        fleche(t, v(x, 120.0), v(x, 260.0), 4.0, ROUGE);
    }
}

fn d_sens(t: &mut Toile) {
    // L'œil.
    let o = v(150.0, 190.0);
    let haut: Vec<Vec2> = (0..=16).map(|i| i as f32 / 16.0).map(|s| v(o.x - 80.0 + 160.0 * s, o.y - 45.0 * (s * std::f32::consts::PI).sin())).collect();
    let mut amande = haut.clone();
    amande.extend((0..=16).rev().map(|i| i as f32 / 16.0).map(|s| v(o.x - 80.0 + 160.0 * s, o.y + 45.0 * (s * std::f32::consts::PI).sin())));
    forme(t, &amande, BLANC, 3.0, ENCRE);
    t.disque(o, 32.0, BLEU, 1.0);
    t.disque(o, 14.0, NOIR, 1.0);
    t.disque(o + v(-9.0, -9.0), 5.0, BLANC, 1.0);
    // L'oreille.
    let e = v(410.0, 190.0);
    arc(t, e, 55.0, -100.0, 160.0, 14.0, PEAU);
    arc(t, e + v(5.0, 0.0), 28.0, -60.0, 140.0, 6.0, [0.40, 0.26, 0.18]);
    // L'équilibre : les canaux de l'oreille interne.
    let b = v(670.0, 200.0);
    for (dx, dy) in [(-28.0f32, -18.0f32), (25.0, -25.0), (0.0, 28.0)] {
        t.cercle(b + v(dx, dy), 30.0, 7.0, CIEL, 1.0, false);
    }
    t.disque(b, 18.0, [0.85, 0.55, 0.45], 1.0);
}

fn d_vision(t: &mut Toile, tm: f32) {
    rect(t, 60.0, 60.0, 760.0, 230.0, CIEL_CLAIR, 0.0, ENCRE);
    rect(t, 60.0, 230.0, 760.0, 300.0, HERBE_FOND, 0.0, ENCRE);
    petit_avion(t, v(560.0, 150.0), 3.5, 0.0);
    // Les points du balayage, et le regard qui passe de l'un à l'autre.
    let pts: Vec<Vec2> = (0..7).map(|k| v(140.0 + k as f32 * 90.0, 190.0 - 25.0 * ((k % 2) as f32))).collect();
    for s in pts.windows(2) {
        tiret(t, s[0], s[1], 1.5, ORANGE);
    }
    let actif = ((tm * 1.2) as usize) % pts.len();
    for (k, p) in pts.iter().enumerate() {
        t.cercle(*p, if k == actif { 26.0 } else { 9.0 }, 3.0, ORANGE, 1.0, false);
    }
    // Aile haute, montants, tableau de bord.
    rect(t, 60.0, 60.0, 760.0, 95.0, GRIS, 0.0, ENCRE);
    ligne(t, v(140.0, 300.0), v(90.0, 95.0), 10.0, GRIS);
    ligne(t, v(680.0, 300.0), v(730.0, 95.0), 10.0, GRIS);
    rect(t, 60.0, 300.0, 760.0, 380.0, [0.15, 0.16, 0.18], 0.0, ENCRE);
    for k in 0..6 {
        t.disque(v(160.0 + k as f32 * 100.0, 340.0), 24.0, NOIR, 1.0);
    }
}

fn d_oreille_interne(t: &mut Toile) {
    nuage(t, v(230.0, 210.0), 95.0);
    avion_arriere(t, v(230.0, 220.0), 22.0, 0.45, 0.0, false);
    // Ce que croit le pilote : l'avion à plat.
    for (k, p) in [v(270.0, 160.0), v(300.0, 130.0)].into_iter().enumerate() {
        t.disque(p, 5.0 + k as f32 * 3.0, BLANC, 1.0);
        t.cercle(p, 5.0 + k as f32 * 3.0, 1.5, GRIS, 1.0, false);
    }
    let bulle: Vec<Vec2> = (0..32)
        .map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            v(360.0 + 70.0 * a.cos(), 90.0 + 34.0 * a.sin())
        })
        .collect();
    forme(t, &bulle, BLANC, 2.0, ROUGE);
    avion_arriere(t, v(360.0, 95.0), 10.0, 0.0, 0.0, false);
    f_horizon(t, v(620.0, 200.0), 95.0, 26.0, 0.0);
}

fn d_illusions(t: &mut Toile) {
    // À gauche : la couche inclinée prise pour l'horizon.
    rect(t, 20.0, 60.0, 390.0, 310.0, CIEL_CLAIR, 2.0, ENCRE);
    forme(t, &[v(20.0, 140.0), v(390.0, 200.0), v(390.0, 232.0), v(20.0, 172.0)], [0.80, 0.82, 0.86], 0.0, ENCRE);
    tiret(t, v(20.0, 235.0), v(390.0, 235.0), 2.5, BLEU);
    rect(t, 20.0, 236.0, 390.0, 310.0, HERBE_FOND, 0.0, ENCRE);
    avion_arriere(t, v(205.0, 110.0), 16.0, 0.16, 0.0, false);
    // À droite : piste étroite et longue (en pente montante).
    rect(t, 430.0, 60.0, 800.0, 310.0, HERBE_FOND, 2.0, ENCRE);
    forme(t, &[v(585.0, 180.0), v(645.0, 180.0), v(720.0, 300.0), v(510.0, 300.0)], [0.70, 0.72, 0.75], 0.0, ENCRE);
    forme(t, &[v(600.0, 110.0), v(630.0, 110.0), v(665.0, 300.0), v(565.0, 300.0)], BITUME, 0.0, ENCRE);
    tiret(t, v(615.0, 120.0), v(615.0, 295.0), 1.5, BLANC);
}

fn d_representation(t: &mut Toile) {
    let c = v(410.0, 220.0);
    let noeuds: Vec<Vec2> = [90.0f32, 162.0, 234.0, 306.0, 18.0].iter().map(|a| sur(c, 140.0, *a)).collect();
    for n in &noeuds {
        ligne(t, c, *n, 2.0, PALE);
    }
    t.disque(c, 46.0, PEAU, 1.0);
    t.cercle(c, 46.0, 3.0, ENCRE, 1.0, false);
    for (k, n) in noeuds.iter().enumerate() {
        t.disque(*n, 32.0, BLANC, 1.0);
        t.cercle(*n, 32.0, 2.5, MARINE, 1.0, false);
        match k {
            0 => {
                t.disque(*n + v(0.0, -6.0), 11.0, ROUGE, 1.0);
                forme(t, &[*n + v(-9.0, 0.0), *n + v(9.0, 0.0), *n + v(0.0, 18.0)], ROUGE, 0.0, ENCRE);
                t.disque(*n + v(0.0, -6.0), 4.0, BLANC, 1.0);
            }
            1 => avion_cap(t, *n, 3.5, v(1.0, -0.3).normalize(), &[]),
            2 => nuage(t, *n, 13.0),
            3 => f_jauge(t, *n + v(0.0, 6.0), 24.0, 0.6),
            _ => petit_avion(t, *n, 3.2, 0.0),
        }
    }
}

fn d_attention(t: &mut Toile) {
    let (sx, sy, base, hw) = (520.0f32, 30.0f32, 360.0f32, 250.0f32);
    let demi = |y: f32| hw * (y - sy) / (base - sy);
    for (k, (y0, y1, col)) in [(sy, 160.0f32, ORANGE), (160.0, 265.0, BLEU), (265.0, base, VERT)].into_iter().enumerate() {
        let pts = if k == 0 {
            vec![v(sx, y0), v(sx + demi(y1), y1), v(sx - demi(y1), y1)]
        } else {
            vec![v(sx - demi(y0), y0), v(sx + demi(y0), y0), v(sx + demi(y1), y1), v(sx - demi(y1), y1)]
        };
        forme(t, &pts, col, 2.0, BLANC);
    }
    // À gauche : le regard fixé sur un détail.
    forme(t, &[v(100.0, 200.0), v(240.0, 182.0), v(240.0, 218.0)], [1.0, 0.95, 0.70], 0.0, ENCRE);
    let oeil: Vec<Vec2> = (0..20)
        .map(|i| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            v(80.0 + 28.0 * a.cos(), 200.0 + 14.0 * a.sin())
        })
        .collect();
    forme(t, &oeil, BLANC, 2.0, ENCRE);
    t.disque(v(88.0, 200.0), 8.0, NOIR, 1.0);
    t.disque(v(240.0, 200.0), 9.0, ROUGE, 1.0);
}

fn d_circadien(t: &mut Toile) {
    let x = |h: f32| 100.0 + h / 24.0 * 660.0;
    let vig = |h: f32| 0.55 + 0.33 * ((h - 16.0) / 24.0 * std::f32::consts::TAU).cos() - 0.14 * (-((h - 14.5) / 1.4).powi(2)).exp();
    let y = |val: f32| 360.0 - val * 300.0;
    rect(t, x(1.5), 70.0, x(6.0), 360.0, [0.88, 0.90, 0.98], 0.0, ENCRE);
    fleche(t, v(100.0, 370.0), v(100.0, 50.0), 2.0, ENCRE);
    fleche(t, v(92.0, 360.0), v(790.0, 360.0), 2.0, ENCRE);
    for h in (0..=24).step_by(3) {
        ligne(t, v(x(h as f32), 360.0), v(x(h as f32), 367.0), 2.0, ENCRE);
    }
    let pts: Vec<Vec2> = (0..=96).map(|i| i as f32 / 4.0).map(|h| v(x(h), y(vig(h)))).collect();
    polyligne(t, &pts, 4.0, MARINE);
    t.disque(v(x(4.0), y(vig(4.0))), 8.0, ROUGE, 1.0);
    t.disque(v(x(14.5), y(vig(14.5))), 8.0, ORANGE, 1.0);
    // Lune et soleil.
    t.disque(v(x(3.0), 90.0), 16.0, JAUNE, 1.0);
    t.disque(v(x(3.0) + 7.0, 85.0), 14.0, [0.88, 0.90, 0.98], 1.0);
    t.disque(v(x(13.0), 70.0), 14.0, JAUNE, 1.0);
}

fn d_stress(t: &mut Toile) {
    let x = |s: f32| 110.0 + 660.0 * s;
    let perf = |s: f32| (-((s - 0.5) / 0.22).powi(2)).exp();
    rect(t, x(0.33), 60.0, x(0.67), 270.0, [0.86, 0.95, 0.86], 0.0, ENCRE);
    fleche(t, v(110.0, 280.0), v(110.0, 40.0), 2.0, ENCRE);
    fleche(t, v(100.0, 270.0), v(790.0, 270.0), 2.0, ENCRE);
    let pts: Vec<Vec2> = (0..=60).map(|i| i as f32 / 60.0).map(|s| v(x(s), 265.0 - 195.0 * perf(s))).collect();
    polyligne(t, &pts, 4.0, MARINE);
    for (k, col) in [[0.98, 0.86, 0.55], [0.98, 0.70, 0.45], [0.80, 0.25, 0.20]].into_iter().enumerate() {
        let x0 = 110.0 + k as f32 * 220.0;
        rect(t, x0, 315.0, x0 + 220.0, 355.0, col, 1.5, ENCRE);
    }
}

fn d_erreur(t: &mut Toile) {
    let xs = [220.0f32, 360.0, 500.0, 640.0];
    for (k, x) in xs.into_iter().enumerate() {
        forme(t, &[v(x - 15.0, 100.0), v(x + 25.0, 92.0), v(x + 15.0, 320.0), v(x - 25.0, 328.0)], [0.98, 0.86, 0.45], 2.0, TERRE);
        let trous: &[(f32, f32)] = match k {
            0 => &[(0.0, 210.0), (-2.0, 140.0), (3.0, 280.0)],
            1 => &[(0.0, 210.0), (2.0, 120.0)],
            2 => &[(0.0, 210.0), (-3.0, 290.0)],
            _ => &[(2.0, 140.0), (-2.0, 280.0)],
        };
        for (dx, y) in trous {
            t.disque(v(x + dx, *y), 11.0, FOND, 1.0);
            t.cercle(v(x + dx, *y), 11.0, 1.5, TERRE, 1.0, false);
        }
    }
    fleche(t, v(40.0, 210.0), v(612.0, 210.0), 5.0, ROUGE);
    let p = v(745.0, 210.0);
    t.disque(p, 26.0, VERT, 1.0);
    polyligne(t, &[p + v(-12.0, 0.0), p + v(-3.0, 10.0), p + v(13.0, -10.0)], 5.0, BLANC);
}

fn d_renoncer(t: &mut Toile) {
    papier(t);
    let d = v(330.0, 230.0);
    tiret(t, v(100.0, 330.0), d, 2.5, MARINE);
    polyligne(t, &[d, v(650.0, 105.0)], 3.0, ROUGE);
    nuage(t, v(650.0, 90.0), 34.0);
    for k in 0..10 {
        let x = 620.0 + k as f32 * 7.0;
        ligne(t, v(x, 112.0), v(x - 8.0, 140.0), 1.5, PLUIE);
    }
    polyligne(t, &[v(720.0, 75.0), v(708.0, 98.0), v(722.0, 100.0), v(710.0, 125.0)], 3.0, JAUNE);
    tiret(t, d, v(690.0, 330.0), 3.0, VERT);
    t.cercle(v(690.0, 330.0), 18.0, 3.0, VERT, 1.0, false);
    ligne(t, v(678.0, 342.0), v(702.0, 318.0), 4.0, VERT);
    bezier(t, d, v(240.0, 110.0), v(130.0, 200.0), 3.0, BLEU, true);
    fleche(t, v(142.0, 192.0), v(130.0, 200.0), 3.0, BLEU);
    avion_cap(t, d, 6.0, (v(650.0, 105.0) - d).normalize(), &[]);
}
