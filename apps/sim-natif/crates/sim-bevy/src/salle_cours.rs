//! Salle de classe 3D (coquille) : on y « assiste » à une leçon de théorie.
//! Des élèves sont assis à leurs pupitres, l'instructeur est au tableau et
//! présente la leçon diapo par diapo, avec la voix de synthèse française (SAPI,
//! réutilisée de `instructeur.rs`) et des sous-titres.
//!
//! Le contenu vient de la leçon choisie (`pages::CoursOuvert`) : son texte est
//! découpé en diapos. Quand tu fourniras le contenu PPL/LAPL, il remplacera
//! simplement ce texte — la mécanique d'affichage ne change pas.
//!
//! Commandes : Espace lecture/pause · ← / → diapo précédente / suivante ·
//! Échap pour revenir à la leçon.

use std::io::Write as _;
use std::sync::Mutex;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::camera::ChaseCam;
use crate::carte_nav::{image, Toile, Vue};
use crate::net;
use crate::pages::{self, AppState, CoursOuvert, UiFonts};

/// Taille de l'image d'animation du tableau (px).
const BW: u32 = 820;
const BH: u32 = 420;

/// Emplacement de la salle dans le monde (loin de l'aérodrome, close sur
/// elle-même : rien du décor extérieur n'y entre).
const SALLE: Vec3 = Vec3::new(5000.0, 500.0, 5000.0);

pub(crate) struct SalleCoursPlugin;

impl Plugin for SalleCoursPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cours>()
            .add_systems(OnEnter(AppState::Cours), entrer)
            .add_systems(OnExit(AppState::Cours), sortir)
            .add_systems(Update, (cadrer, maj_cours, maj_ui, maj_tableau, animer).run_if(in_state(AppState::Cours)));
    }
}

// ---------------------------------------------------------------------------
// Diapos et état du cours.
// ---------------------------------------------------------------------------
struct Slide {
    titre: String,
    puces: Vec<String>,
    narration: String,
    /// Animation dessinée au tableau (sujets pratiques) ; sinon du texte.
    anim: Option<Anim>,
}

/// Animation dessinée au tableau pour un sujet qui se comprend mieux en image.
#[derive(Clone, Copy, PartialEq)]
enum Anim {
    /// Aile en coupe, filets d'air, incidence qui monte jusqu'au décrochage.
    Portance,
}

#[derive(Resource, Default)]
struct Cours {
    slides: Vec<Slide>,
    idx: usize,
    lecture: bool,
    /// Temps écoulé sur la diapo courante (s).
    t: f32,
    /// Diapo déjà annoncée (pour ne parler qu'au changement).
    parle: Option<usize>,
    /// Image redessinée pour l'animation au tableau.
    board: Handle<Image>,
    voix: Option<Mutex<std::process::ChildStdin>>,
    voix_essayee: bool,
}

impl Cours {
    /// Parle une phrase (une seule ligne ; la nouvelle coupe l'ancienne).
    fn parler(&mut self, texte: &str) {
        if std::env::var("ACADEMIE_VOIX").as_deref() == Ok("0") {
            return;
        }
        if !self.voix_essayee {
            self.voix_essayee = true;
            self.voix = crate::instructeur::lancer_voix().map(Mutex::new);
        }
        let ligne: String = texte.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut perdu = false;
        if let Some(v) = &self.voix {
            if let Ok(mut w) = v.lock() {
                perdu = writeln!(w, "{ligne}").and_then(|_| w.flush()).is_err();
            }
        }
        if perdu {
            self.voix = None;
        }
    }

    fn taire(&mut self) {
        if self.voix.is_some() {
            self.parler(" ");
        }
    }

    fn slide(&self) -> Option<&Slide> {
        self.slides.get(self.idx)
    }
}

/// Durée d'une diapo (s), estimée sur la longueur de la narration (~2,7 mots/s).
fn duree(s: &Slide) -> f32 {
    (s.narration.split_whitespace().count() as f32 * 0.37).max(4.0)
}

fn court(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>().trim_end())
    }
}

/// Découpe une leçon en diapos (titre + puces + narration).
fn construire_slides(titre: &str, module: &str, contenu: &str) -> Vec<Slide> {
    let mut slides = vec![Slide {
        titre: titre.to_string(),
        puces: vec!["Cours théorique".into(), format!("Module : {module}")],
        narration: format!("Bonjour à toutes et à tous. Aujourd'hui, nous étudions : {titre}."),
        anim: None,
    }];
    let phrases: Vec<String> = contenu.split('.').map(|s| s.trim().to_string()).filter(|s| s.chars().count() > 4).collect();
    for ch in phrases.chunks(2) {
        let puces: Vec<String> = ch.iter().map(|p| court(p, 110)).collect();
        let narration = format!("{}.", ch.join(". "));
        slides.push(Slide { titre: titre.to_string(), puces, narration, anim: None });
    }
    slides.push(Slide {
        titre: "Et maintenant ?".into(),
        puces: vec!["Passe le quiz pour valider la leçon.".into(), "Mets le cours en pratique en vol.".into()],
        narration: "Voilà pour ce cours. Passez le quiz pour valider la leçon, puis mettez-la en pratique en vol. Bon vol !".into(),
        anim: None,
    });
    slides
}

fn diapo(titre: &str, puces: &[&str], narration: &str) -> Slide {
    Slide { titre: titre.to_string(), puces: puces.iter().map(|p| p.to_string()).collect(), narration: narration.to_string(), anim: None }
}

/// Diapo dont le tableau montre une animation (le texte laisse place à l'image).
fn diapo_anim(titre: &str, puces: &[&str], narration: &str, anim: Anim) -> Slide {
    Slide { anim: Some(anim), ..diapo(titre, puces, narration) }
}

/// Diapos écrites à la main pour certaines leçons (contenu structuré). Sinon on
/// retombe sur le découpage automatique du texte de la leçon.
fn slides_lecon(code: &str) -> Option<Vec<Slide>> {
    match code {
        "comm-radio" => Some(slides_radio()),
        "aero-portance" => Some(slides_portance()),
        "cell-structure" => Some(slides_cellule()),
        "cell-commandes" => Some(slides_commandes()),
        "cell-contraintes" => Some(slides_contraintes()),
        "inst-bord" => Some(slides_instruments()),
        "sys-electrique" => Some(slides_electrique()),
        "sys-moteur" => Some(slides_moteur()),
        _ => None,
    }
}

/// Cours « Comment l'avion vole » : suit le plan du Manuel du pilote (écoulement,
/// pression, portance, incidence, portance/traînée, traînée induite, effet de
/// sol, sillage, décrochage, facteur de charge). Texte original, réécrit ; trois
/// diapos animées au tableau.
fn slides_portance() -> Vec<Slide> {
    vec![
        diapo(
            "Comment l'avion vole",
            &["De la portance à la traînée, jusqu'au décrochage", "Module : Aérodynamique · plan du Manuel du pilote"],
            "Bienvenue. Nous allons comprendre, pas à pas, comment l'air porte l'avion : d'où vient la portance, ce qu'est la traînée, et ce qui se passe au décrochage.",
        ),
        diapo(
            "On étudie un profil d'aile",
            &["On regarde l'aile en coupe : un « profil »", "Placé dans un courant d'air régulier", "Le vent relatif : l'air qui vient vers l'aile", "C'est lui qui compte, pas la vitesse par rapport au sol"],
            "Pour comprendre, on regarde l'aile en coupe, ce qu'on appelle un profil, placé dans un courant d'air. Ce qui agit sur l'aile, c'est le vent relatif : l'air qui vient vers elle. C'est lui qui compte, pas la vitesse par rapport au sol.",
        ),
        diapo_anim(
            "L'air contourne l'aile",
            &["L'air se partage au bord d'attaque", "Il accélère sur le dessus, ralentit en dessous", "Puis se referme au bord de fuite"],
            "Regardons l'écoulement. L'air se sépare au bord d'attaque, contourne l'aile, puis se referme au bord de fuite. Sur le dessus, il doit accélérer ; en dessous, il va plus lentement.",
            Anim::Portance,
        ),
        diapo(
            "Vitesse et pression",
            &["Là où l'air accélère, sa pression baisse", "Dessus de l'aile : air rapide → pression basse", "Dessous : air plus lent → pression plus haute", "L'aile est aspirée vers le haut"],
            "Dans un écoulement, là où l'air accélère, sa pression baisse. Sur le dessus de l'aile, l'air est rapide, donc la pression y est basse ; en dessous, l'air est plus lent et la pression plus forte. L'aile est donc aspirée vers le haut.",
        ),
        diapo(
            "La résultante aérodynamique",
            &["L'aile dévie l'air vers le bas", "En réaction, l'air pousse l'aile : la résultante", "Elle grandit avec la vitesse et avec l'incidence"],
            "Autre façon de le voir : l'aile dévie l'air vers le bas, et en réaction l'air pousse l'aile. Cette force, c'est la résultante aérodynamique. Elle grandit avec la vitesse de l'air et avec l'incidence.",
        ),
        diapo_anim(
            "L'incidence",
            &["L'angle entre l'aile (la corde) et le vent relatif", "Plus l'incidence monte, plus la portance monte", "…jusqu'à une limite : l'incidence critique"],
            "L'incidence, c'est l'angle entre la corde de l'aile et le vent relatif. Tant qu'elle reste modérée, l'air suit bien le profil, et plus l'incidence augmente, plus la portance augmente. Mais il y a une limite, l'incidence critique.",
            Anim::Portance,
        ),
        diapo(
            "Portance et traînée",
            &["La résultante se décompose en deux", "Portance : perpendiculaire au vent, elle porte l'avion", "Traînée : dans l'axe du vent, elle freine", "On cherche beaucoup de portance, peu de traînée"],
            "On décompose cette résultante en deux. La portance, perpendiculaire au vent relatif, est la force qui porte l'avion. La traînée, dans l'axe du vent, est celle qui le freine. Tout l'art est d'avoir beaucoup de portance pour peu de traînée.",
        ),
        diapo(
            "La traînée induite",
            &["C'est le prix de la portance", "Aux bouts d'aile, l'air contourne : des tourbillons", "Forte à basse vitesse et forte incidence", "Les winglets la réduisent"],
            "La portance a un prix : la traînée induite. Aux bouts d'aile, l'air sous pression contourne vers le dessus et crée des tourbillons. Cette traînée est d'autant plus forte qu'on vole lentement et à forte incidence. Les winglets, en bout d'aile, servent à la réduire.",
        ),
        diapo(
            "L'effet de sol",
            &["Près du sol (moins d'une envergure), les tourbillons sont gênés", "La traînée induite diminue : l'avion « flotte »", "Sensible à l'arrondi et juste après le décollage"],
            "Près du sol, à moins d'une envergure de hauteur, les tourbillons de bout d'aile sont gênés par le sol. La traînée induite diminue, et l'avion a tendance à flotter. On le sent à l'arrondi, à l'atterrissage, et juste après le décollage.",
        ),
        diapo(
            "La turbulence de sillage",
            &["Chaque avion laisse derrière lui des tourbillons", "D'autant plus forts qu'il est lourd et lent", "Dangereux derrière un gros avion", "On attend, ou on reste au-dessus de son plan"],
            "Ces tourbillons de bout d'aile restent dans l'air derrière l'avion : c'est la turbulence de sillage. Elle est d'autant plus forte que l'avion est lourd et lent. Derrière un gros avion, elle est dangereuse : on respecte un délai d'attente, ou on reste au-dessus de sa trajectoire.",
        ),
        diapo_anim(
            "Le décrochage",
            &["Au-delà de l'incidence critique, l'air décolle de l'aile", "La portance s'effondre : c'est le décrochage", "Il arrive à toute vitesse, à toute assiette", "On en sort en rendant la main : baisser l'incidence"],
            "Si on dépasse l'incidence critique, l'air n'arrive plus à suivre le dessus de l'aile : il décolle, et la portance s'effondre. C'est le décrochage. Il peut arriver à n'importe quelle vitesse. Pour en sortir, on rend la main pour baisser l'incidence et recoller l'air à l'aile.",
            Anim::Portance,
        ),
        diapo(
            "Facteur de charge et virage",
            &["En virage, l'aile doit porter plus que le poids : le facteur de charge", "La vitesse de décrochage augmente avec l'inclinaison", "Virage serré à basse vitesse = piège", "D'où les marges de vitesse en finale et au décollage"],
            "En virage, l'aile doit porter plus que le poids de l'avion : c'est le facteur de charge. Du coup, la vitesse à laquelle on décroche augmente avec l'inclinaison. Un virage serré à basse vitesse est donc un piège, ce qui justifie les marges de vitesse en finale et au décollage.",
        ),
        diapo(
            "À retenir",
            &["Portance : l'aile dévie l'air, l'air pousse l'aile", "Elle croît avec la vitesse et l'incidence, jusqu'au décrochage", "Traînée induite · effet de sol · turbulence de sillage", "Décrochage : baisser l'incidence pour recoller l'air"],
            "À retenir : la portance naît de l'aile qui dévie l'air et de la différence de pression. Elle croît avec la vitesse et l'incidence, jusqu'au décrochage. N'oublie pas la traînée induite, l'effet de sol et la turbulence de sillage. Passe le quiz, puis va l'essayer en vol en toute sécurité. Bon vol !",
        ),
    ]
}

/// Cours de radiotéléphonie (contenu original, standards OACI, exemples
/// Maya-Maya). Faits standard uniquement : rien n'est recopié d'un manuel.
fn slides_radio() -> Vec<Slide> {
    vec![
        diapo(
            "Radiotéléphonie",
            &["Parler à la radio sans ambiguïté", "Module : Communications · PPL / LAPL"],
            "Bienvenue. Dans ce cours, nous apprenons à utiliser la radio en vol : écouter avant d'émettre, puis parler clairement, brièvement et sans ambiguïté.",
        ),
        diapo(
            "Trois règles d'or",
            &["Écoute avant d'émettre (ne couvre personne)", "Clair et bref : juste l'essentiel", "Collationne les messages importants"],
            "Trois règles d'or. D'abord, on écoute avant d'émettre, pour ne pas couvrir un autre avion. Ensuite, on parle clair et bref. Enfin, on collationne, c'est-à-dire qu'on répète les messages importants.",
        ),
        diapo(
            "Bien se faire comprendre",
            &["Débit régulier, bonne articulation", "Appuie sur l'alternat avant de parler", "Un message = une idée", "En cas de doute : fais répéter"],
            "Pour être compris, parle d'un débit régulier et articule. Appuie sur l'alternat avant de parler, et relâche après. Un message, une idée. En cas de doute, fais répéter.",
        ),
        diapo(
            "Alphabet phonétique (A–M)",
            &["A Alfa    B Bravo    C Charlie", "D Delta    E Echo    F Foxtrot", "G Golf    H Hotel    I India", "J Juliett   K Kilo   L Lima   M Mike"],
            "On épelle chaque lettre par un mot. Alfa, Bravo, Charlie, Delta, Echo, Foxtrot, Golf, Hotel, India, Juliett, Kilo, Lima, Mike.",
        ),
        diapo(
            "Alphabet phonétique (N–Z)",
            &["N November   O Oscar   P Papa", "Q Quebec   R Romeo   S Sierra", "T Tango   U Uniform   V Victor", "W Whiskey   X X-ray   Y Yankee   Z Zulu"],
            "Puis November, Oscar, Papa, Quebec, Romeo, Sierra, Tango, Uniform, Victor, Whiskey, X-ray, Yankee, Zulu. On épelle ainsi les indicatifs et les mots difficiles.",
        ),
        diapo(
            "Les nombres",
            &["Chiffre par chiffre : indicatifs, fréquences, caps, codes", "La virgule se dit « décimale » : 118 décimale 7", "Altitudes dites clairement : 2 500 pieds", "Zéro, trois, cinq, neuf…"],
            "Les nombres se disent le plus souvent chiffre par chiffre, par exemple pour une fréquence, un cap ou un code transpondeur. La virgule d'une fréquence se dit décimale.",
        ),
        diapo(
            "L'heure : UTC (Zulu)",
            &["Toujours en temps universel : UTC, dit « Zulu »", "4 chiffres : heures puis minutes — 0730 = zéro sept trois zéro", "Même référence pour tous, partout", "Les minutes seules si pas d'ambiguïté"],
            "En aéronautique, l'heure est toujours donnée en temps universel coordonné, l'UTC, qu'on appelle Zulu. On la dit en quatre chiffres : les heures puis les minutes. Ainsi tout le monde partage la même référence, quel que soit le fuseau horaire.",
        ),
        diapo(
            "Mots standard : comprendre",
            &["Reçu : message compris (ROGER)", "Je me conforme (WILCO)", "Affirme / Négatif : oui / non", "Répétez : je n'ai pas compris", "Attendez : patientez, je rappelle"],
            "Quelques mots standard. Reçu veut dire message bien compris. Je me conforme, si tu vas exécuter. Affirme et Négatif, pour oui et non. Répétez, si tu n'as pas compris. Attendez, pour patienter.",
        ),
        diapo(
            "Mots standard : agir",
            &["Autorisé : clairance accordée", "Rappelez : signale un point ou une action", "Collationnez : répète pour confirmer", "Correction : j'annule et je corrige", "Terminé : fin de l'échange"],
            "Autorisé annonce une clairance. Rappelez te demande de signaler un point. Collationnez, pour que tu répètes. Correction annule ce qui précède. Terminé marque la fin de l'échange.",
        ),
        diapo(
            "Indicatifs d'appel",
            &["Avion : type + immatriculation (Cessna F-GXYZ)", "1er appel complet ; ensuite l'ATC peut abréger (F-YZ)", "N'abrège ton indicatif qu'après l'ATC", "Station : lieu + organisme (Brazzaville Tour)"],
            "Ton indicatif, c'est le type et l'immatriculation de l'avion. Au premier appel tu le donnes en entier ; ensuite la tour peut l'abréger, et tu la suis. L'indicatif de la station, c'est le lieu suivi de l'organisme.",
        ),
        diapo(
            "Fréquences à Maya-Maya",
            &["SOL : roulage — 121.9", "TOUR (TWR) : piste et circuit — 118.7", "APPROCHE (APP) : arrivées / départs — 127.1", "Détresse (international) — 121.5"],
            "À Maya-Maya, le Sol gère le roulage sur 121 décimale 9, la Tour la piste sur 118 décimale 7, l'Approche les arrivées sur 127 décimale 1. La fréquence de détresse internationale est 121 décimale 5.",
        ),
        diapo(
            "Appeler et collationner",
            &["D'abord qui tu appelles, puis qui tu es", "Attends la réponse avant le message long", "Collationne : clairance, piste, cap, niveau, fréquence, calage"],
            "Pour appeler, on nomme d'abord la station, puis soi-même. On attend la réponse avant un long message. On collationne toujours les éléments importants : autorisation, piste, cap, niveau, fréquence et calage.",
        ),
        diapo(
            "ATIS : l'info de l'aérodrome",
            &["Message enregistré, diffusé en boucle sur une fréquence dédiée", "Donne : piste en service, vent, visibilité, nuages, température, QNH", "Chaque mise à jour a une lettre (Information Alfa, Bravo…)", "Écoute-le avant d'appeler, et annonce la lettre reçue"],
            "L'ATIS est un message enregistré, diffusé en boucle sur une fréquence dédiée. Il donne la piste en service, le vent, la visibilité, les nuages, la température et le calage QNH. Chaque version porte une lettre. Tu l'écoutes avant d'appeler, et tu annonces la lettre reçue, par exemple : Information Bravo.",
        ),
        diapo(
            "Codes Q et calage (QNH)",
            &["Codes Q : abréviations standard", "QNH : pression pour afficher l'altitude (au sol = altitude du terrain)", "QFE : pression pour afficher zéro au sol", "QDM : cap magnétique vers la station", "On collationne toujours le QNH"],
            "Les codes Q sont des abréviations standard. Le plus utilisé est le QNH : la pression à régler sur l'altimètre pour qu'il affiche l'altitude réelle, et donc l'altitude du terrain une fois au sol. Le QFE affiche zéro au sol. Le QDM, c'est le cap magnétique vers la station. On collationne toujours le QNH.",
        ),
        diapo(
            "Échelle de lisibilité",
            &["De 1 à 5", "1 illisible · 2 par instants · 3 difficile", "4 lisible · 5 parfaitement lisible", "« Lisibilité 5 » = je vous reçois parfaitement"],
            "La qualité de réception se note de 1 à 5. 1 illisible, 3 difficilement lisible, 5 parfaitement lisible. On répond par exemple : lisibilité cinq.",
        ),
        diapo(
            "Exemple : au départ",
            &["Sol : « Brazzaville Sol, F-GXYZ, Cessna 172, parking, demande roulage »", "Collationne la clairance de roulage", "Tour : « Brazzaville Tour, F-GXYZ, prêt au décollage 05 »", "Change de fréquence seulement sur instruction"],
            "Au départ, tu contactes le Sol pour le roulage, tu collationnes, puis la Tour pour le décollage en piste 05. Tu quittes la fréquence seulement quand on te le demande.",
        ),
        diapo(
            "Exemple : à l'arrivée",
            &["Contacte l'Approche avant d'entrer dans la CTR", "Donne position, altitude, intentions", "Puis la Tour pour l'intégration et l'atterrissage", "Collationne la piste et les consignes"],
            "À l'arrivée, tu appelles l'Approche avant la zone, en donnant ta position, ton altitude et tes intentions. Puis la Tour pour t'intégrer et atterrir. Tu collationnes la piste et les consignes.",
        ),
        diapo(
            "Détresse et urgence",
            &["Détresse : MAYDAY ×3 — danger grave et imminent", "Urgence : PAN PAN ×3 — situation sérieuse", "Dis : qui, quoi, où, intentions, assistance", "Transpondeur 7700"],
            "En détresse, quand le danger est grave et imminent, tu annonces MAYDAY trois fois. Pour une urgence moins critique, PAN PAN trois fois. Tu dis qui tu es, ce qui se passe, où tu es et ce que tu veux. Au transpondeur, tu affiches sept sept zéro zéro.",
        ),
        diapo(
            "Panne radio",
            &["Transpondeur 7600", "Continue selon la dernière clairance ou la procédure", "Surveille les signaux lumineux de la tour", "Vert fixe : autorisé à atterrir · Rouge fixe : cède le passage"],
            "Si la radio tombe en panne, tu affiches sept six zéro zéro. Tu suis la dernière clairance ou la procédure prévue, et tu surveilles les signaux lumineux de la tour : un vert fixe t'autorise à atterrir, un rouge fixe te demande de céder le passage.",
        ),
        diapo(
            "À retenir",
            &["Écoute · clair · bref · collationne", "Mêmes mots standard pour tout le monde", "Passe le quiz pour valider", "Mets-le en pratique en vol à Maya-Maya"],
            "Pour résumer : écoute avant d'émettre, parle clair et bref, et collationne. Les mots standard évitent les malentendus. Passe le quiz, puis mets tout cela en pratique en vol. Bon vol !",
        ),
    ]
}

// ---------------------------------------------------------------------------
// Phase 1 — Connaissance de l'avion (plan du Manuel du pilote).
// Contenu original, réécrit ; faits standard uniquement, rien n'est recopié.
// ---------------------------------------------------------------------------

/// « La cellule » : la structure de l'avion (voilure, fuselage, empennages, train).
fn slides_cellule() -> Vec<Slide> {
    vec![
        diapo(
            "La cellule",
            &["La structure qui porte tout l'avion", "Module : Connaissance de l'avion · Phase 1"],
            "Bienvenue. La cellule, c'est le squelette et l'habillage de l'avion : l'aile, le fuselage, les empennages et le train. Voyons à quoi sert chaque partie.",
        ),
        diapo(
            "La voilure : l'aile",
            &["C'est elle qui porte l'avion en vol", "Longerons dans la longueur, nervures en travers, revêtement par-dessus", "On la décrit par l'envergure, la corde et la surface"],
            "La voilure, c'est l'aile. C'est elle qui crée la portance et porte tout l'avion en vol. À l'intérieur, des longerons courent dans la longueur, des nervures lui donnent sa forme, et un revêtement recouvre le tout. On la décrit par son envergure, d'un bout à l'autre, sa corde, du bord d'attaque au bord de fuite, et sa surface.",
        ),
        diapo(
            "Le fuselage",
            &["Le corps de l'avion : il relie tout", "Il abrite la cabine, les bagages, souvent le moteur à l'avant", "Il transmet les efforts entre l'aile, le train et les empennages"],
            "Le fuselage, c'est le corps de l'avion. Il relie l'aile, le train et les empennages, et transmet les efforts de l'un à l'autre. Il abrite la cabine, les bagages, et porte le plus souvent le moteur à l'avant.",
        ),
        diapo(
            "Les empennages",
            &["À l'arrière : ils stabilisent l'avion", "Empennage horizontal → stabilité en tangage, porte la profondeur", "Empennage vertical, la dérive → stabilité en lacet, porte la direction"],
            "À l'arrière, les empennages stabilisent l'avion, comme les plumes d'une flèche. L'empennage horizontal assure la stabilité en tangage et porte la gouverne de profondeur. L'empennage vertical, la dérive, assure la stabilité en lacet et porte la gouverne de direction.",
        ),
        diapo(
            "Le train d'atterrissage",
            &["Il supporte l'avion au sol et encaisse l'atterrissage", "Train tricycle : une roue avant, deux principales — stable et facile", "Train classique : roulette de queue — plus délicat au sol"],
            "Le train d'atterrissage supporte l'avion au sol et encaisse le contact à l'atterrissage. Le train tricycle, avec une roue avant et deux roues principales, est le plus répandu : stable et facile à diriger. Le train classique, avec une roulette de queue, demande plus d'attention au roulage.",
        ),
        diapo(
            "Freins, amortisseurs, pneus",
            &["Freins sur les roues principales, commandés au palonnier", "L'amortisseur encaisse les chocs (jambe, oléo-pneumatique)", "Les pneus : pression correcte, pas d'usure ni de coupure"],
            "Les freins équipent les roues principales et se commandent en général en haut du palonnier. L'amortissement, par une jambe souple ou un amortisseur oléo-pneumatique, encaisse les chocs. Les pneus se vérifient à la visite prévol : bonne pression, pas d'usure excessive ni de coupure.",
        ),
        diapo(
            "Le poste de pilotage",
            &["Les commandes sous les mains et les pieds", "Le tableau de bord regroupe les instruments", "Tout doit être accessible et vérifié avant le vol"],
            "Dans le poste de pilotage, les commandes sont sous les mains et les pieds : manche ou volant, palonnier, manette des gaz. Devant le pilote, le tableau de bord regroupe les instruments. Tout doit être accessible et contrôlé avant le vol.",
        ),
        diapo(
            "À retenir",
            &["Voilure : elle porte l'avion", "Fuselage : il relie et transmet les efforts", "Empennages : ils stabilisent · Train : il encaisse le sol", "Passe le quiz, puis repère ces pièces sur un vrai avion"],
            "À retenir : la voilure porte l'avion, le fuselage relie l'ensemble et transmet les efforts, les empennages stabilisent, et le train encaisse le sol. Passe le quiz, puis va reconnaître ces pièces sur un vrai avion. Bon vol !",
        ),
    ]
}

/// « Les commandes de vol » : les trois axes, les gouvernes, volets et compensateur.
fn slides_commandes() -> Vec<Slide> {
    vec![
        diapo(
            "Les commandes de vol",
            &["Piloter, c'est agir sur trois axes", "Module : Connaissance de l'avion · Phase 1"],
            "Piloter, c'est faire tourner l'avion autour de trois axes. Voyons quelle commande agit sur quel axe, et comment une gouverne produit son effet.",
        ),
        diapo(
            "Les trois axes",
            &["Tangage : le nez monte ou descend", "Roulis : l'avion s'incline sur une aile", "Lacet : le nez part à gauche ou à droite", "Les trois axes se croisent au centre de gravité"],
            "L'avion tourne autour de trois axes qui se croisent à son centre de gravité. Le tangage fait monter ou descendre le nez. Le roulis incline l'avion sur une aile. Le lacet fait partir le nez à gauche ou à droite.",
        ),
        diapo(
            "La profondeur : le tangage",
            &["Gouverne à l'arrière de l'empennage horizontal", "Manche en arrière : le nez monte · en avant : le nez descend", "C'est elle qui gère l'incidence, donc la vitesse"],
            "La gouverne de profondeur, à l'arrière de l'empennage horizontal, commande le tangage. Manche tiré, le nez monte ; manche poussé, le nez descend. En réglant l'assiette, elle gère l'incidence de l'aile, et donc la vitesse.",
        ),
        diapo(
            "Les ailerons : le roulis",
            &["Un à chaque bout d'aile, ils bougent en sens opposés", "Manche à gauche : l'avion s'incline à gauche", "On incline l'avion pour tourner : le virage"],
            "Les ailerons, un à chaque bout d'aile, se braquent en sens opposés : une aile gagne de la portance, l'autre en perd, et l'avion s'incline. Manche à gauche, il s'incline à gauche. C'est en inclinant l'avion qu'on le fait virer.",
        ),
        diapo(
            "La direction : le lacet",
            &["Gouverne sur la dérive, commandée au palonnier", "Pied droit : le nez part à droite", "Elle sert surtout à garder le vol symétrique"],
            "La gouverne de direction, sur la dérive, se commande avec les pieds, au palonnier. Pied droit, le nez part à droite. En vol, elle ne sert pas à tourner, mais à garder le vol symétrique, en accompagnant les ailerons.",
        ),
        diapo(
            "Comment une gouverne agit",
            &["La braquer dévie l'air à l'arrière de la surface", "Cela crée une petite force… loin du centre de gravité", "Cette force fait pivoter l'avion autour de l'axe"],
            "Une gouverne est une petite surface mobile au bord de fuite. La braquer dévie l'air et crée une force. Comme cette force agit loin du centre de gravité, elle fait pivoter l'avion autour de l'axe. Plus on braque et plus on va vite, plus l'effet est fort.",
        ),
        diapo(
            "Les volets",
            &["Ils s'abaissent au bord de fuite de l'aile", "Plus de portance à basse vitesse… et plus de traînée", "On les sort pour décoller court et pour l'approche"],
            "Les volets s'abaissent au bord de fuite de l'aile. Ils augmentent la portance à basse vitesse, au prix de plus de traînée. On les utilise pour voler plus lentement en sécurité : à l'approche et à l'atterrissage, et parfois au décollage pour partir plus court.",
        ),
        diapo(
            "Le compensateur (trim)",
            &["Une petite languette sur la gouverne", "Il annule l'effort à tenir au manche", "Bien trimé, l'avion tient son assiette tout seul"],
            "Le compensateur, ou trim, est une petite languette réglable sur la gouverne, le plus souvent la profondeur. Il maintient la gouverne à la bonne position sans effort du pilote. Bien réglé, l'avion garde son assiette tout seul, et les mains se reposent.",
        ),
        diapo(
            "Un effet secondaire : le lacet inverse",
            &["En roulis, l'aile qui monte traîne plus → le nez part de l'autre côté", "On corrige avec un peu de palonnier du bon côté", "D'où la règle : manche et palonnier ensemble"],
            "Attention à un effet secondaire : quand on roule, l'aile qui monte subit plus de traînée, et le nez a tendance à partir du côté opposé au virage, c'est le lacet inverse. On le corrige avec un peu de palonnier du côté du virage. D'où la règle : manche et palonnier travaillent ensemble.",
        ),
        diapo(
            "À retenir",
            &["Profondeur → tangage · Ailerons → roulis · Direction → lacet", "Volets : plus lent en sécurité · Trim : plus d'effort inutile", "Manche et palonnier coordonnés = vol symétrique", "Passe le quiz, puis ressens chaque axe en vol"],
            "À retenir : la profondeur gère le tangage, les ailerons le roulis, la direction le lacet. Les volets permettent de voler lentement en sécurité, le trim soulage l'effort. Et l'on coordonne toujours manche et palonnier pour un vol symétrique. Passe le quiz, puis ressens chaque axe en vol. Bon vol !",
        ),
    ]
}

/// « Les contraintes sur la cellule » : facteur de charge, catégories, domaine de vol.
fn slides_contraintes() -> Vec<Slide> {
    vec![
        diapo(
            "Les contraintes sur la cellule",
            &["La structure est solide… mais a des limites", "Module : Connaissance de l'avion · Phase 1"],
            "La cellule est robuste, mais pas incassable. Elle est conçue pour encaisser certains efforts, dans certaines limites. Voyons lesquelles, et comment rester à l'intérieur.",
        ),
        diapo(
            "Le facteur de charge",
            &["C'est le rapport entre la portance et le poids", "En palier, l'aile porte juste le poids : 1 g", "En virage ou en ressource, elle doit porter plus : 2 g, 3 g…"],
            "Le facteur de charge, noté n, est le rapport entre la portance que fournit l'aile et le poids de l'avion. En vol en palier rectiligne, l'aile porte juste le poids : c'est un g. Dès qu'on manœuvre, virage serré ou ressource, elle doit porter davantage : deux g, trois g, et l'avion comme ses occupants pèsent d'autant plus lourd.",
        ),
        diapo(
            "Les catégories de certification",
            &["Chaque avion est certifié dans une catégorie", "Normale : voyage, facteurs limités (environ +3,8 g)", "Utilitaire : manœuvres plus franches · Voltige : grands facteurs"],
            "Chaque avion est certifié dans une catégorie qui fixe les facteurs de charge admissibles. En catégorie normale, celle du voyage, la limite est de l'ordre de trois virgule huit g. La catégorie utilitaire autorise des manœuvres plus franches, et la catégorie voltige de bien plus grands facteurs. Le manuel de vol donne les valeurs exactes de votre avion.",
        ),
        diapo(
            "Limite élastique et rupture",
            &["Sous le facteur limite : la structure revient comme avant", "Au-delà : déformation permanente, puis rupture", "Une marge de sécurité sépare la limite de la rupture"],
            "Tant qu'on reste sous le facteur de charge limite, la structure se déforme puis reprend sa forme : c'est le domaine élastique. Au-delà, elle garde une déformation permanente, et plus loin encore, elle casse. Une marge de sécurité sépare le facteur limite du facteur de rupture, mais elle n'est pas faite pour être consommée.",
        ),
        diapo(
            "Le domaine de vol",
            &["On le résume sur un diagramme vitesse / facteur de charge", "Il faut rester dans l'enveloppe : ni trop de g, ni trop vite", "Deux vitesses clés : Va (manœuvre) et Vne (à ne jamais dépasser)"],
            "On résume ces limites sur un diagramme qui croise la vitesse et le facteur de charge : le domaine de vol. Rester dans l'enveloppe, c'est ne pas trop charger la structure et ne pas voler trop vite. Deux vitesses sont à connaître : la vitesse de manœuvre Va, et la vitesse à ne jamais dépasser Vne.",
        ),
        diapo(
            "La vitesse de manœuvre Va",
            &["En dessous de Va : braquage total sans danger", "L'avion décroche avant de dépasser le facteur limite", "C'est la vitesse de référence en air turbulent"],
            "La vitesse de manœuvre Va est une protection précieuse. En dessous de Va, même en braquant à fond les commandes, l'aile décroche avant que la structure n'atteigne son facteur limite : le décrochage joue le rôle de fusible. C'est pourquoi on adopte Va, ou une vitesse proche, en air turbulent.",
        ),
        diapo(
            "Vieillissement et fatigue",
            &["Les efforts répétés fatiguent les matériaux avec le temps", "D'où les visites et les potentiels (heures de vol)", "Les atterrissages durs et les excès de g marquent la cellule"],
            "Même sans jamais dépasser les limites, les efforts répétés fatiguent peu à peu les matériaux : c'est le vieillissement. D'où les visites régulières et les potentiels, exprimés en heures de vol. Les atterrissages durs et les excès de facteur de charge laissent des traces : il faut les signaler.",
        ),
        diapo(
            "Les efforts selon la phase",
            &["Au roulage : chocs du train sur un sol irrégulier", "En évolution et en turbulence : pics de facteur de charge", "En approche et à l'atterrissage : efforts sur le train"],
            "Les efforts changent selon la phase de vol. Au roulage, le train encaisse les chocs d'un sol irrégulier. En évolution et surtout en turbulence, le facteur de charge peut grimper par à-coups. En approche et à l'atterrissage, le train et la cellule reçoivent le contact avec le sol.",
        ),
        diapo(
            "À retenir",
            &["Facteur de charge n = portance / poids ; il monte en manœuvre", "Chaque catégorie a ses limites : lis le manuel de vol", "Sous Va, l'avion décroche avant de casser", "Passe le quiz, puis pilote dans le domaine de vol"],
            "À retenir : le facteur de charge mesure la contrainte sur l'aile, et il monte dès qu'on manœuvre. Chaque avion a ses limites, données par son manuel de vol. En dessous de la vitesse de manœuvre, l'avion décroche avant de casser. Passe le quiz, puis garde toujours l'avion dans son domaine de vol. Bon vol !",
        ),
    ]
}

/// « Les instruments de bord » : anémomètre, altimètre, vario, compas, gyroscopes.
fn slides_instruments() -> Vec<Slide> {
    vec![
        diapo(
            "Les instruments de bord",
            &["Lire l'avion : vitesse, altitude, cap, attitude", "Module : Connaissance de l'avion · Phase 1"],
            "Les instruments de bord nous disent ce que l'on ne voit pas toujours dehors : la vitesse, l'altitude, le cap et l'attitude de l'avion. Voyons les principaux, et sur quel principe ils fonctionnent.",
        ),
        diapo(
            "L'équipement minimum VFR de jour",
            &["Un anémomètre (vitesse) et un altimètre (altitude)", "Un compas magnétique pour le cap", "Plus le contrôle du moteur et du carburant"],
            "Pour voler en conditions de vol à vue, de jour, un minimum d'instruments est exigé : au moins un anémomètre pour la vitesse, un altimètre pour l'altitude, et un compas magnétique pour le cap, sans oublier les instruments de surveillance du moteur et du carburant.",
        ),
        diapo(
            "Le circuit anémométrique",
            &["Deux prises de pression sur l'avion", "Le tube Pitot capte la pression totale (face au vent)", "La prise statique capte la pression de l'air au repos"],
            "Plusieurs instruments se partagent deux prises de pression. Le tube Pitot, face au vent relatif, capte la pression totale. La prise statique, à l'abri du vent, capte la pression de l'air au repos. C'est la différence entre les deux qui donne la vitesse.",
        ),
        diapo(
            "L'anémomètre",
            &["Il mesure la différence pression totale moins statique", "Cette différence traduit la vitesse par rapport à l'air", "Toujours garder la prise Pitot propre et dégivrée"],
            "L'anémomètre mesure l'écart entre pression totale et pression statique, c'est-à-dire la pression dynamique. Plus on va vite dans l'air, plus cet écart est grand. Il indique donc la vitesse par rapport à l'air, et non par rapport au sol. Une prise Pitot bouchée ou givrée fausse l'indication.",
        ),
        diapo(
            "Les arcs de couleurs",
            &["Arc vert : plage normale d'utilisation", "Arc blanc : volets sortis · arc jaune : prudence, air calme", "Trait rouge : Vne, vitesse à ne jamais dépasser"],
            "Le cadran de l'anémomètre est codé par couleurs. L'arc vert est la plage normale d'utilisation. L'arc blanc correspond au domaine volets sortis. L'arc jaune, vers les grandes vitesses, n'est à fréquenter qu'en air calme. Et le trait rouge marque Vne, la vitesse à ne jamais dépasser.",
        ),
        diapo(
            "L'altimètre",
            &["C'est un baromètre : il mesure la pression statique", "La pression baisse quand on monte (environ 1 hPa / 28 ft)", "Il convertit cette pression en altitude"],
            "L'altimètre est un baromètre : il mesure la pression statique. Comme la pression diminue avec l'altitude, à peu près d'un hectopascal tous les vingt-huit pieds, l'instrument traduit cette pression en une hauteur. Encore faut-il lui dire à quelle pression de référence partir : c'est le calage.",
        ),
        diapo(
            "Les calages altimétriques",
            &["QFE : zéro au niveau de l'aérodrome (hauteur)", "QNH : l'altimètre affiche l'altitude réelle (sol = altitude du terrain)", "1013 hPa (standard) : les niveaux de vol, pour se séparer en altitude"],
            "On règle une petite fenêtre, la fenêtre de Kollsman. Avec le QFE, l'altimètre marque zéro au niveau de l'aérodrome : il donne une hauteur. Avec le QNH, il affiche l'altitude réelle, et au sol l'altitude du terrain. Avec le calage standard mille treize, tous les avions partent de la même référence pour respecter les niveaux de vol.",
        ),
        diapo(
            "Le variomètre",
            &["Il indique la vitesse verticale (montée ou descente)", "En pieds par minute, à partir de la variation de pression", "Il réagit avec un léger retard"],
            "Le variomètre indique la vitesse verticale : à quelle allure on monte ou on descend, en pieds par minute. Il travaille sur la vitesse à laquelle la pression statique change. Attention, il réagit avec un petit retard : on anticipe donc avec l'assiette plutôt que de le chasser.",
        ),
        diapo(
            "Le compas magnétique",
            &["Il s'oriente sur le champ magnétique terrestre", "Simple et autonome, mais il s'agite en virage et en turbulence", "On lit un cap stable en vol rectiligne et en palier"],
            "Le compas magnétique s'aligne sur le champ magnétique de la Terre. Il est simple et ne dépend d'aucune énergie, mais il est sensible : il s'agite en virage, en accélération et en turbulence. On ne lit un cap fiable qu'en vol rectiligne, stabilisé et en palier.",
        ),
        diapo(
            "Les gyroscopes",
            &["Une masse qui tourne vite garde son axe fixe dans l'espace", "On exploite cette fixité pour mesurer les mouvements", "Entraînés par dépression (venturi/pompe) ou électriquement"],
            "Plusieurs instruments reposent sur le gyroscope : une masse qui tourne très vite conserve son axe fixe dans l'espace. En comparant l'avion à cet axe stable, on mesure ses mouvements. Ces gyroscopes sont entraînés soit par une dépression, soit électriquement ; il faut surveiller leur alimentation.",
        ),
        diapo(
            "Conservateur de cap et horizon artificiel",
            &["Le conservateur de cap : un cap stable, sans l'agitation du compas", "À recaler sur le compas régulièrement (il dérive lentement)", "L'horizon artificiel : l'assiette et l'inclinaison en un coup d'œil"],
            "Le conservateur de cap donne un cap stable, débarrassé de l'agitation du compas, mais il dérive lentement : on le recale sur le compas de temps en temps. L'horizon artificiel montre, d'un seul coup d'œil, l'assiette en tangage et l'inclinaison de l'avion par rapport à l'horizon : c'est l'instrument clé quand on perd les références extérieures.",
        ),
        diapo(
            "La bille et l'indicateur de virage",
            &["L'aiguille (ou le symbole) montre le sens et le taux de virage", "La bille montre la symétrie : du souffle au pied du même côté", "« Bille au centre » : vol symétrique, le plus efficace et le plus sûr"],
            "L'indicateur de virage montre dans quel sens et à quel taux l'avion tourne. En dessous, la bille indique la symétrie du vol. Si la bille part d'un côté, on appuie sur le palonnier du même côté pour la ramener au centre. Bille au centre, le vol est symétrique : c'est le plus efficace et le plus sûr, surtout à basse vitesse.",
        ),
        diapo(
            "Les instruments intégrés (EFIS)",
            &["Des écrans remplacent les cadrans : le « glass cockpit »", "Mêmes informations, regroupées et plus lisibles", "Mais toujours les mêmes principes derrière l'écran"],
            "De plus en plus d'avions remplacent les cadrans par des écrans : c'est l'EFIS, ou glass cockpit. Les informations sont les mêmes, regroupées et souvent plus lisibles. Mais les principes ne changent pas : derrière l'écran, on retrouve les mêmes mesures de pression, de cap et d'attitude.",
        ),
        diapo(
            "À retenir",
            &["Anémomètre : vitesse-air · Altimètre : pression → altitude (calage !)", "Vario : vitesse verticale · Compas : cap de base", "Gyros : conservateur de cap, horizon, virage · bille = symétrie", "Passe le quiz, puis identifie chaque instrument au tableau de bord"],
            "À retenir : l'anémomètre donne la vitesse-air, l'altimètre l'altitude selon son calage, le variomètre la vitesse verticale, le compas un cap de base. Les gyroscopes offrent un cap et une attitude stables, et la bille garde le vol symétrique. Passe le quiz, puis repère chaque instrument sur un vrai tableau de bord. Bon vol !",
        ),
    ]
}

/// « Le circuit électrique » : production, stockage, distribution, panne.
fn slides_electrique() -> Vec<Slide> {
    vec![
        diapo(
            "Le circuit électrique",
            &["Produire, stocker et distribuer le courant du bord", "Module : Connaissance de l'avion · Phase 1"],
            "Le circuit électrique alimente la radio, les instruments, les feux et bien d'autres équipements. Voyons qui produit le courant, qui le stocke, comment il est distribué, et que faire en cas de panne.",
        ),
        diapo(
            "Les producteurs",
            &["L'alternateur produit le courant… quand le moteur tourne", "Il recharge la batterie et alimente tout le bord en vol", "Entraîné par le moteur, il dépend donc de lui"],
            "La source principale en vol est l'alternateur, entraîné par le moteur. Tant que le moteur tourne, il fournit le courant à tout le bord et recharge la batterie. Comme il dépend du moteur, moteur arrêté, il ne produit plus rien.",
        ),
        diapo(
            "Le stockage : la batterie",
            &["Elle lance le moteur et alimente avant que l'alternateur prenne le relais", "En vol, elle sert de réserve de secours", "Sa capacité est limitée : quelques dizaines de minutes seule"],
            "La batterie stocke l'énergie. Elle sert à lancer le moteur et à alimenter le bord le temps que l'alternateur prenne le relais. En vol, elle devient une réserve de secours. Mais sa capacité est limitée : seule, elle ne tient que quelques dizaines de minutes.",
        ),
        diapo(
            "Les consommateurs",
            &["Radio, transpondeur, instruments électriques, feux", "Parfois les volets, la pompe, le réchauffage de Pitot", "Chaque appareil tire du courant sur le réseau"],
            "Les consommateurs sont tous les équipements qui tirent du courant : la radio, le transpondeur, certains instruments, les feux de navigation et d'atterrissage, et selon l'avion les volets électriques, une pompe à carburant ou le réchauffage de la prise Pitot.",
        ),
        diapo(
            "La distribution",
            &["Une barre (bus) distribue le courant aux circuits", "Le master (interrupteur général) met le réseau sous tension", "Disjoncteurs et fusibles protègent chaque circuit"],
            "Entre producteurs et consommateurs, une barre de distribution, le bus, répartit le courant. L'interrupteur général, le master, met le réseau sous tension. Et chaque circuit est protégé par un disjoncteur ou un fusible, qui coupe en cas de surintensité pour éviter l'échauffement.",
        ),
        diapo(
            "Surveiller la charge",
            &["Un ampèremètre ou un voltmètre montre l'état du réseau", "Alternateur en service : il charge la batterie", "Une indication anormale annonce souvent une panne d'alternateur"],
            "Un ampèremètre ou un voltmètre permet de surveiller le réseau. Quand l'alternateur fonctionne, il recharge la batterie et alimente tout. Une indication anormale, décharge ou tension trop basse, annonce souvent une panne d'alternateur.",
        ),
        diapo(
            "La panne d'alternateur",
            &["On ne vit plus que sur la batterie : le temps est compté", "On déleste : on coupe tout ce qui n'est pas vital", "On garde l'essentiel (radio, transpondeur) et on se pose sans traîner"],
            "En cas de panne d'alternateur, l'avion ne vit plus que sur la batterie, pour un temps limité. La bonne réaction est de délester : couper tout ce qui n'est pas indispensable, garder l'essentiel comme la radio et le transpondeur, et prévoir de se poser sans traîner. Le moteur, lui, continue de tourner grâce à son allumage indépendant.",
        ),
        diapo(
            "À retenir",
            &["Alternateur : produit en vol · Batterie : démarre et dépanne", "Master, bus, disjoncteurs : mettre sous tension et protéger", "Panne d'alternateur : délester, garder le vital, se poser", "Passe le quiz, puis repère ces éléments en cabine"],
            "À retenir : l'alternateur produit le courant en vol, la batterie démarre le moteur et sert de secours. Le master met le réseau sous tension, les disjoncteurs protègent chaque circuit. En cas de panne d'alternateur, on déleste et on se pose. Passe le quiz, puis repère ces commandes en cabine. Bon vol !",
        ),
    ]
}

/// « Le groupe motopropulseur » : moteur 4 temps, hélice, carburant, allumage,
/// carburation/richesse, givrage, refroidissement et surveillance.
fn slides_moteur() -> Vec<Slide> {
    vec![
        diapo(
            "Le groupe motopropulseur",
            &["Transformer l'essence en poussée", "Module : Connaissance de l'avion · Phase 1"],
            "Le groupe motopropulseur, c'est le moteur et l'hélice. Son rôle : transformer l'essence en poussée. Voyons comment il fonctionne et comment on le surveille.",
        ),
        diapo(
            "Le moteur à pistons : quatre temps",
            &["1. Admission : le mélange air-essence entre", "2. Compression · 3. Combustion-détente (le temps moteur)", "4. Échappement : les gaz brûlés sortent"],
            "La plupart des avions légers ont un moteur à pistons qui travaille en quatre temps. Un : l'admission, le mélange air-essence entre dans le cylindre. Deux : la compression. Trois : la combustion, l'étincelle enflamme le mélange qui pousse le piston, c'est le temps moteur. Quatre : l'échappement, les gaz brûlés sont évacués.",
        ),
        diapo(
            "L'hélice",
            &["C'est une petite aile qui « visse » dans l'air → traction", "Calage fixe : simple, optimal à un seul régime", "Calage variable : on ajuste le pas, meilleur rendement partout"],
            "L'hélice transforme la puissance du moteur en traction. Chaque pale est une petite aile qui visse dans l'air. À calage fixe, elle est simple mais n'est optimale qu'à un seul régime. À calage variable, le pilote ajuste le pas des pales, un peu comme les vitesses d'une voiture, pour un bon rendement au décollage comme en croisière.",
        ),
        diapo(
            "Le circuit carburant",
            &["Réservoirs (souvent dans les ailes) → sélecteur → moteur", "Une pompe assure l'arrivée ; une jauge indique la quantité", "On vérifie la quantité… et son unité (litres, gallons)"],
            "Le carburant part des réservoirs, souvent logés dans les ailes, passe par un sélecteur qui choisit le réservoir, puis rejoint le moteur. Une pompe assure l'alimentation, une jauge indique la quantité. Avant le vol, on vérifie la quantité réellement à bord, sans se fier aveuglément à la jauge, et on fait attention à l'unité.",
        ),
        diapo(
            "Carburant et avitaillement",
            &["Le bon carburant pour le moteur (souvent AVGAS 100LL)", "À la purge : on chasse l'eau et les impuretés du fond", "On contrôle la couleur et l'absence d'eau avant de partir"],
            "Il faut le bon carburant : beaucoup de moteurs à pistons utilisent l'essence aviation, l'AVGAS cent L L. De l'eau peut se déposer au fond des réservoirs, par condensation. C'est pourquoi on purge les points bas avant le vol, pour chasser l'eau et les impuretés, et l'on contrôle la couleur et la propreté du carburant.",
        ),
        diapo(
            "L'allumage",
            &["Deux magnétos, deux bougies par cylindre", "Les magnétos produisent l'étincelle, indépendamment de la batterie", "Double allumage : plus de sécurité et une meilleure combustion"],
            "L'allumage enflamme le mélange au bon moment. Il repose sur deux magnétos, qui produisent chacune l'étincelle sans dépendre de la batterie : le moteur tourne donc même sans électricité du bord. Chaque cylindre a deux bougies. Ce double allumage apporte de la sécurité et une combustion plus complète. On le vérifie au point fixe.",
        ),
        diapo(
            "La carburation et la richesse",
            &["Le carburateur (ou l'injection) dose air et essence", "En altitude l'air se raréfie : le mélange s'enrichit tout seul", "On appauvrit alors avec la commande de richesse (mixture)"],
            "Le carburateur, ou l'injection, dose le mélange d'air et d'essence. En montant, l'air se raréfie, et pour une même essence le mélange devient trop riche. On l'ajuste alors avec la commande de richesse, la mixture, pour garder un bon rendement et éviter l'encrassement. Au décollage à basse altitude, on vole en revanche plein riche.",
        ),
        diapo(
            "Le givrage du carburateur",
            &["La détente de l'air peut givrer le carburateur, même par temps doux", "Signe : la puissance baisse peu à peu sans raison", "Remède : tirer le réchauffage carburateur"],
            "Un piège classique : le givrage du carburateur. En se détendant dans le carburateur, l'air se refroidit, et l'humidité peut y former de la glace, même par temps doux et humide, sans qu'il gèle dehors. Le signe est une baisse progressive de puissance. Le remède est le réchauffage carburateur, qu'on utilise en prévention, notamment moteur réduit.",
        ),
        diapo(
            "Refroidissement et lubrification",
            &["Refroidissement par l'air qui circule autour des cylindres", "L'huile lubrifie, refroidit et nettoie le moteur", "On surveille température et pression d'huile"],
            "La combustion dégage beaucoup de chaleur. Le moteur est le plus souvent refroidi par l'air qui circule autour des cylindres ; une montée prolongée à basse vitesse le fait chauffer. L'huile, elle, lubrifie, participe au refroidissement et nettoie le moteur. Deux indications sont essentielles : la température et la pression d'huile.",
        ),
        diapo(
            "Surveiller le moteur",
            &["Le compte-tours (régime) : la puissance affichée", "Pression et température d'huile dans le vert", "Au moindre doute : un paramètre anormal ne s'ignore pas"],
            "On surveille le moteur en permanence. Le compte-tours donne le régime, donc la puissance. La pression et la température d'huile doivent rester dans les plages vertes. Selon l'avion, on suit aussi la température des culasses ou des gaz d'échappement. Un paramètre qui sort du vert ne s'ignore jamais.",
        ),
        diapo(
            "À retenir",
            &["Moteur 4 temps · hélice = traction (pas fixe ou variable)", "Carburant : bon type, purge de l'eau, suivre la quantité", "Allumage double (magnétos) · richesse en altitude · réchauffage carbu", "Passe le quiz, puis suis ces paramètres en vol"],
            "À retenir : le moteur à pistons travaille en quatre temps, l'hélice fournit la traction. On veille au carburant, au bon type et à la purge de l'eau. L'allumage par magnétos rend le moteur indépendant de la batterie. On ajuste la richesse en altitude et on surveille le givrage carburateur. Passe le quiz, puis suis ces paramètres en vol. Bon vol !",
        ),
    ]
}

// ---------------------------------------------------------------------------
// Composants de la scène et de l'interface.
// ---------------------------------------------------------------------------
#[derive(Component)]
struct RacineSalle;
#[derive(Component)]
struct Pointeur;
#[derive(Component)]
struct UiTitre;
#[derive(Component)]
struct UiPuces;
#[derive(Component)]
struct UiCompteur;
#[derive(Component)]
struct UiSousTitre;
/// Panneau de texte de la diapo (visible sauf sur une diapo animée).
#[derive(Component)]
struct PanneauDiapo;
/// Panneau image de l'animation au tableau (visible sur une diapo animée).
#[derive(Component)]
struct PanneauAnim;

// ---------------------------------------------------------------------------
// Construction de la salle.
// ---------------------------------------------------------------------------
struct Pal {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    mur: Handle<StandardMaterial>,
    sol: Handle<StandardMaterial>,
    plafond: Handle<StandardMaterial>,
    ecran: Handle<StandardMaterial>,
    cadre: Handle<StandardMaterial>,
    fenetre: Handle<StandardMaterial>,
    bois: Handle<StandardMaterial>,
    chaise: Handle<StandardMaterial>,
    pantalon: Handle<StandardMaterial>,
    cheveux: Handle<StandardMaterial>,
    pointeur: Handle<StandardMaterial>,
    instr_haut: Handle<StandardMaterial>,
    chemises: Vec<Handle<StandardMaterial>>,
    peaux: Vec<Handle<StandardMaterial>>,
}

fn boite(p: &mut ChildBuilder, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, c: Vec3, s: Vec3) {
    p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(c).with_scale(s), NotShadowCaster));
}

fn sph(p: &mut ChildBuilder, pal: &Pal, mat: &Handle<StandardMaterial>, c: Vec3, r: f32) {
    p.spawn((Mesh3d(pal.sphere.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(c).with_scale(Vec3::splat(r)), NotShadowCaster));
}

/// Élève assis à son pupitre (local, l'élève regarde vers −Z = le tableau).
fn eleve(p: &mut ChildBuilder, pal: &Pal, x: f32, z: f32, n: usize) {
    let chemise = pal.chemises[n % pal.chemises.len()].clone();
    let peau = pal.peaux[n % pal.peaux.len()].clone();
    // Chaise.
    boite(p, &pal.cube, &pal.chaise, Vec3::new(x, 0.42, z), Vec3::new(0.46, 0.05, 0.46));
    boite(p, &pal.cube, &pal.chaise, Vec3::new(x, 0.72, z + 0.21), Vec3::new(0.46, 0.6, 0.05));
    boite(p, &pal.cube, &pal.chaise, Vec3::new(x, 0.21, z), Vec3::new(0.1, 0.42, 0.1));
    // Pupitre devant (vers −Z).
    boite(p, &pal.cube, &pal.bois, Vec3::new(x, 0.72, z - 0.55), Vec3::new(1.0, 0.05, 0.5));
    boite(p, &pal.cube, &pal.bois, Vec3::new(x, 0.5, z - 0.78), Vec3::new(1.0, 0.4, 0.04));
    for sx in [-0.4, 0.4] {
        boite(p, &pal.cube, &pal.bois, Vec3::new(x + sx, 0.36, z - 0.33), Vec3::new(0.06, 0.72, 0.06));
    }
    // Personne assise : bassin, buste, tête, cheveux, bras, cuisses, tibias.
    boite(p, &pal.cube, &pal.pantalon, Vec3::new(x, 0.46, z), Vec3::new(0.42, 0.22, 0.3));
    boite(p, &pal.cube, &chemise, Vec3::new(x, 0.8, z - 0.02), Vec3::new(0.4, 0.5, 0.26));
    sph(p, pal, &peau, Vec3::new(x, 1.14, z - 0.02), 0.13);
    sph(p, pal, &pal.cheveux, Vec3::new(x, 1.19, z + 0.0), 0.14);
    for sx in [-0.26, 0.26] {
        boite(p, &pal.cube, &chemise, Vec3::new(x + sx, 0.72, z - 0.14), Vec3::new(0.1, 0.12, 0.42));
        boite(p, &pal.cube, &pal.pantalon, Vec3::new(x + sx * 0.46, 0.45, z - 0.24), Vec3::new(0.16, 0.14, 0.44));
        boite(p, &pal.cube, &pal.pantalon, Vec3::new(x + sx * 0.46, 0.23, z - 0.44), Vec3::new(0.14, 0.44, 0.14));
    }
}

/// Instructeur debout près du tableau (regarde vers +Z = les élèves).
fn instructeur(p: &mut ChildBuilder, pal: &Pal, x: f32, z: f32) {
    for sx in [-0.12, 0.12] {
        boite(p, &pal.cube, &pal.pantalon, Vec3::new(x + sx, 0.45, z), Vec3::new(0.16, 0.9, 0.18));
    }
    boite(p, &pal.cube, &pal.instr_haut, Vec3::new(x, 1.18, z), Vec3::new(0.46, 0.72, 0.26));
    sph(p, pal, &pal.peaux[0], Vec3::new(x, 1.74, z), 0.14);
    sph(p, pal, &pal.cheveux, Vec3::new(x, 1.8, z - 0.02), 0.15);
    // Bras gauche le long du corps.
    boite(p, &pal.cube, &pal.instr_haut, Vec3::new(x - 0.3, 1.2, z), Vec3::new(0.1, 0.62, 0.14));
    // Bras droit levé vers le tableau (−Z) + baguette (pivote autour de l'épaule).
    p.spawn((Transform::from_translation(Vec3::new(x + 0.28, 1.45, z - 0.1)), Visibility::default(), Pointeur))
        .with_children(|b| {
            boite(b, &pal.cube, &pal.instr_haut, Vec3::new(0.0, 0.0, -0.22), Vec3::new(0.1, 0.12, 0.5));
            boite(b, &pal.cube, &pal.pointeur, Vec3::new(0.0, 0.05, -0.85), Vec3::new(0.03, 0.03, 1.1));
        });
}

#[allow(clippy::too_many_arguments)]
fn entrer(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    backend: Res<net::Backend>,
    choisi: Res<CoursOuvert>,
    fonts: Res<UiFonts>,
    mut images: ResMut<Assets<Image>>,
    mut cours: ResMut<Cours>,
) {
    // --- Diapos à partir de la leçon choisie. ---
    let lessons = pages::formation_lessons(&backend);
    // Leçon choisie dans la formation ; `ACADEMIE_LECON=<code>` pour l'entrée
    // directe (dev) ; sinon la première.
    let code_env = std::env::var("ACADEMIE_LECON").ok();
    let lecon = choisi.0.as_deref().or(code_env.as_deref()).and_then(|code| lessons.iter().find(|l| l.code == code)).or_else(|| lessons.first());
    let slides = match lecon {
        // Leçon avec des diapos écrites à la main, sinon découpage du texte.
        Some(l) => slides_lecon(&l.code).unwrap_or_else(|| {
            let contenu = l.content.as_deref().or(l.summary.as_deref()).unwrap_or("");
            construire_slides(&l.title, pages::module_label(&l.module), contenu)
        }),
        None => construire_slides("Cours", "THÉORIE", "Choisis une leçon dans la formation pour la suivre en salle."),
    };
    cours.slides = slides;
    // `ACADEMIE_COURS_DIAPO=n` : démarre sur la diapo n (captures, dev).
    cours.idx = std::env::var("ACADEMIE_COURS_DIAPO").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(cours.slides.len().saturating_sub(1));
    cours.t = 0.0;
    // En entrée directe sur une diapo (dev/captures), on reste en pause dessus.
    cours.lecture = std::env::var("ACADEMIE_COURS_DIAPO").is_err();
    cours.parle = None;
    cours.board = images.add(image(&Vue { e0: 0.0, e1: 1.0, n0: 0.0, n1: 1.0, w: BW, h: BH }, vec![0; (BW * BH * 4) as usize]));

    // --- Palette. ---
    let mat = |m: &mut Assets<StandardMaterial>, c: [f32; 3], r: f32| {
        m.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: r, ..default() })
    };
    let ecran = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.96, 0.98),
        emissive: LinearRgba::rgb(0.25, 0.25, 0.28),
        perceptual_roughness: 0.9,
        ..default()
    });
    let fenetre = materials.add(StandardMaterial {
        base_color: Color::srgb(0.66, 0.82, 0.95),
        emissive: LinearRgba::rgb(0.6, 0.78, 0.95),
        ..default()
    });
    let pal = Pal {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(1.0).mesh().ico(2).expect("icosphère")),
        mur: mat(&mut materials, [0.86, 0.84, 0.78], 0.9),
        sol: mat(&mut materials, [0.46, 0.33, 0.21], 0.8),
        plafond: mat(&mut materials, [0.92, 0.92, 0.94], 0.9),
        ecran,
        cadre: mat(&mut materials, [0.10, 0.10, 0.12], 0.6),
        fenetre,
        bois: mat(&mut materials, [0.55, 0.40, 0.26], 0.7),
        chaise: mat(&mut materials, [0.16, 0.18, 0.24], 0.6),
        pantalon: mat(&mut materials, [0.18, 0.20, 0.28], 0.8),
        cheveux: mat(&mut materials, [0.07, 0.05, 0.04], 0.8),
        pointeur: mat(&mut materials, [0.70, 0.55, 0.30], 0.6),
        instr_haut: mat(&mut materials, [0.20, 0.35, 0.55], 0.7),
        chemises: [[0.85, 0.30, 0.15], [0.90, 0.72, 0.15], [0.20, 0.55, 0.70], [0.25, 0.60, 0.35], [0.70, 0.25, 0.45], [0.92, 0.92, 0.92], [0.45, 0.30, 0.65]]
            .into_iter()
            .map(|c| mat(&mut materials, c, 0.8))
            .collect(),
        peaux: [[0.74, 0.56, 0.42], [0.55, 0.40, 0.28], [0.36, 0.25, 0.17]].into_iter().map(|c| mat(&mut materials, c, 0.7)).collect(),
    };

    // --- Salle (racine : despawn automatique en quittant l'état). ---
    let root = commands.spawn((Transform::from_translation(SALLE), Visibility::default(), StateScoped(AppState::Cours), RacineSalle, Name::new("Salle de cours"))).id();
    commands.entity(root).with_children(|p| {
        // Sol, plafond, murs.
        boite(p, &pal.cube, &pal.sol, Vec3::new(0.0, -0.05, 0.0), Vec3::new(10.0, 0.1, 13.0));
        boite(p, &pal.cube, &pal.plafond, Vec3::new(0.0, 3.0, 0.0), Vec3::new(10.0, 0.1, 13.0));
        boite(p, &pal.cube, &pal.mur, Vec3::new(0.0, 1.5, 6.5), Vec3::new(10.0, 3.0, 0.1)); // arrière
        boite(p, &pal.cube, &pal.mur, Vec3::new(0.0, 1.5, -6.0), Vec3::new(10.0, 3.0, 0.1)); // avant (tableau)
        boite(p, &pal.cube, &pal.mur, Vec3::new(5.0, 1.5, 0.0), Vec3::new(0.1, 3.0, 13.0)); // droite
        boite(p, &pal.cube, &pal.mur, Vec3::new(-5.0, 1.5, 0.0), Vec3::new(0.1, 3.0, 13.0)); // gauche
        // Fenêtres sur le mur gauche.
        for z in [-2.5, 0.5, 3.5] {
            boite(p, &pal.cube, &pal.cadre, Vec3::new(-4.93, 1.7, z), Vec3::new(0.06, 1.4, 1.9));
            boite(p, &pal.cube, &pal.fenetre, Vec3::new(-4.9, 1.7, z), Vec3::new(0.04, 1.2, 1.7));
        }
        // Tableau / écran de projection sur le mur avant (grand, centré).
        boite(p, &pal.cube, &pal.cadre, Vec3::new(0.0, 1.8, -5.97), Vec3::new(5.9, 2.5, 0.05));
        boite(p, &pal.cube, &pal.ecran, Vec3::new(0.0, 1.8, -5.93), Vec3::new(5.5, 2.3, 0.04));
        // Estrade.
        boite(p, &pal.cube, &pal.bois, Vec3::new(0.0, 0.08, -5.1), Vec3::new(4.6, 0.16, 1.4));
        // Instructeur, écarté à gauche pour dégager le centre du tableau.
        instructeur(p, &pal, -2.7, -4.9);
        // Élèves : 4 rangées × 4 colonnes.
        let mut n = 0;
        for z in [3.6, 2.0, 0.4, -1.2] {
            for x in [-3.0, -1.0, 1.0, 3.0] {
                eleve(p, &pal, x, z, n);
                n += 1;
            }
        }
        // Éclairage intérieur.
        for x in [-2.2, 2.2] {
            p.spawn((PointLight { intensity: 120_000.0, range: 16.0, shadows_enabled: false, color: Color::srgb(1.0, 0.98, 0.92), ..default() }, Transform::from_xyz(x, 2.8, 0.0)));
        }
    });

    // --- Interface : le cours sur le tableau (texte OU animation), sous-titres, aide. ---
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    // Panneau de texte, posé sur le tableau (caméra fixe, cadrée sur le tableau).
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(150.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-340.0)),
                width: Val::Px(680.0),
                padding: UiRect::all(Val::Px(20.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.98, 0.98, 0.96, 0.97)),
            BorderColor(Color::srgb(0.10, 0.10, 0.12)),
            StateScoped(AppState::Cours),
            PanneauDiapo,
        ))
        .with_children(|r| {
            r.spawn((Text::new(""), police(13.0), TextColor(Color::srgb(0.30, 0.45, 0.70)), UiCompteur));
            r.spawn((Text::new(""), police(29.0), TextColor(Color::srgb(0.08, 0.10, 0.14)), UiTitre));
            r.spawn((Text::new(""), police(19.0), TextColor(Color::srgb(0.16, 0.18, 0.22)), UiPuces));
        });
    // Panneau animation (image redessinée chaque image), même emplacement, caché par défaut.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(150.0),
            left: Val::Percent(50.0),
            margin: UiRect::left(Val::Px(-340.0)),
            width: Val::Px(680.0),
            height: Val::Px(348.0),
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BorderColor(Color::srgb(0.10, 0.10, 0.12)),
        ImageNode::new(cours.board.clone()),
        Visibility::Hidden,
        StateScoped(AppState::Cours),
        PanneauAnim,
    ));
    // Sous-titres.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(70.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-440.0)),
                width: Val::Px(880.0),
                padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.06, 0.72)),
            StateScoped(AppState::Cours),
        ))
        .with_children(|r| {
            r.spawn((Text::new(""), police(19.0), TextColor(Color::srgb(0.96, 0.97, 0.85)), UiSousTitre));
        });
    // Aide.
    commands.spawn((
        Node { position_type: PositionType::Absolute, bottom: Val::Px(24.0), left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-300.0)), width: Val::Px(600.0), justify_content: JustifyContent::Center, ..default() },
        Text::new("Espace : lecture / pause     ←  → : diapo     Échap : revenir à la leçon"),
        police(14.0),
        TextColor(Color::srgb(0.70, 0.76, 0.84)),
        StateScoped(AppState::Cours),
    ));
}

fn sortir(mut cours: ResMut<Cours>) {
    cours.taire();
}

// ---------------------------------------------------------------------------
// Logique : lecture, navigation, narration.
// ---------------------------------------------------------------------------
fn maj_cours(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut cours: ResMut<Cours>, mut next: ResMut<NextState<AppState>>) {
    if keys.just_pressed(KeyCode::Escape) {
        cours.taire();
        next.set(AppState::Formation);
        return;
    }
    let n = cours.slides.len();
    if n == 0 {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        cours.lecture = !cours.lecture;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyN) {
        cours.idx = (cours.idx + 1).min(n - 1);
        cours.t = 0.0;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyP) {
        cours.idx = cours.idx.saturating_sub(1);
        cours.t = 0.0;
    }
    // Avance automatique au fil de la narration.
    if cours.lecture && cours.idx + 1 < n {
        cours.t += time.delta_secs();
        let fin = cours.slide().map(duree).unwrap_or(5.0);
        if cours.t >= fin {
            cours.idx += 1;
            cours.t = 0.0;
        }
    }
    // Annonce la diapo si elle vient de changer.
    if cours.parle != Some(cours.idx) {
        let narration = cours.slide().map(|s| s.narration.clone());
        if let Some(nar) = narration {
            cours.parler(&nar);
        }
        cours.parle = Some(cours.idx);
    }
}

#[allow(clippy::type_complexity)]
fn maj_ui(
    cours: Res<Cours>,
    mut q: ParamSet<(
        Query<&mut Text, With<UiTitre>>,
        Query<&mut Text, With<UiPuces>>,
        Query<&mut Text, With<UiCompteur>>,
        Query<&mut Text, With<UiSousTitre>>,
    )>,
) {
    let Some(s) = cours.slide() else { return };
    let n = cours.slides.len();
    let compteur = format!("DIAPO {}/{}   ·   {}", cours.idx + 1, n, if cours.lecture { "▶ lecture" } else { "⏸ pause" });
    let puces = s.puces.iter().map(|p| format!("•  {p}")).collect::<Vec<_>>().join("\n");
    for mut t in q.p0().iter_mut() {
        if t.0 != s.titre {
            t.0 = s.titre.clone();
        }
    }
    for mut t in q.p1().iter_mut() {
        if t.0 != puces {
            t.0 = puces.clone();
        }
    }
    for mut t in q.p2().iter_mut() {
        if t.0 != compteur {
            t.0 = compteur.clone();
        }
    }
    for mut t in q.p3().iter_mut() {
        if t.0 != s.narration {
            t.0 = s.narration.clone();
        }
    }
}

/// Place la caméra au fond de la salle, en léger surplomb, vers le tableau.
/// Fait chaque image (robuste à l'ordre de création de la caméra au démarrage).
fn cadrer(mut cam: Query<(&mut Transform, Option<&mut Projection>), With<ChaseCam>>) {
    let Ok((mut t, proj)) = cam.get_single_mut() else { return };
    // Proche et centrée sur le tableau : le cours remplit la vue, pas les élèves.
    let pos = SALLE + Vec3::new(0.0, 1.9, -1.6);
    let cible = SALLE + Vec3::new(0.0, 1.85, -5.9);
    let voulu = Transform::from_translation(pos).looking_at(cible, Vec3::Y);
    if *t != voulu {
        *t = voulu;
    }
    if let Some(mut p) = proj {
        let fov = 60f32.to_radians();
        if !matches!(&*p, Projection::Perspective(pp) if (pp.fov - fov).abs() < 1e-3) {
            *p = Projection::Perspective(PerspectiveProjection { fov, ..default() });
        }
    }
}

/// Bascule tableau texte / animation, et redessine l'animation au fil du temps.
#[allow(clippy::type_complexity)]
fn maj_tableau(
    time: Res<Time>,
    cours: Res<Cours>,
    mut images: ResMut<Assets<Image>>,
    mut diapo_vis: Query<&mut Visibility, (With<PanneauDiapo>, Without<PanneauAnim>)>,
    mut anim_vis: Query<&mut Visibility, (With<PanneauAnim>, Without<PanneauDiapo>)>,
) {
    let anim = cours.slide().and_then(|s| s.anim);
    for mut v in &mut diapo_vis {
        v.set_if_neq(if anim.is_some() { Visibility::Hidden } else { Visibility::Inherited });
    }
    for mut v in &mut anim_vis {
        v.set_if_neq(if anim.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    if let Some(a) = anim {
        if let Some(img) = images.get_mut(&cours.board) {
            img.data = match a {
                Anim::Portance => dessiner_portance(time.elapsed_secs()),
            };
        }
    }
}

/// Animation « portance / décrochage » : aile en coupe, filets d'air, incidence
/// qui monte (2° → 20°) ; au-delà de l'incidence critique l'air décolle (rouge)
/// et la flèche de portance s'effondre.
fn dessiner_portance(temps: f32) -> Vec<u8> {
    let mut t = Toile::new(BW, BH);
    t.tout([0.97, 0.98, 1.0]);
    let (w, h) = (BW as f32, BH as f32);
    let (cx, cy) = (w * 0.46, h * 0.52);
    let l = w * 0.34;
    // `ACADEMIE_AOA=deg` fige l'incidence (captures) ; sinon elle cycle 2°→20°.
    let aoa = std::env::var("ACADEMIE_AOA").ok().and_then(|v| v.parse().ok()).unwrap_or(2.0 + 18.0 * (temps / 8.0).fract());
    let stall = aoa > 15.0;
    let (s, c) = aoa.to_radians().sin_cos();
    let rot = |x: f32, y: f32| Vec2::new(cx + x * c - y * s, cy + x * s + y * c);

    // Vent relatif de référence (tireté) et corde de l'aile : l'angle = l'incidence.
    t.trait_(Vec2::new(w * 0.16, cy), Vec2::new(w * 0.92, cy), 1.0, [0.6, 0.6, 0.66], 1.0, Some((7.0, 5.0)));
    t.trait_(rot(-0.52 * l, 0.0), rot(0.56 * l, 0.0), 1.2, [0.10, 0.10, 0.12], 1.0, Some((6.0, 4.0)));

    // Flèches de vent relatif (gauche → droite).
    for k in 0..4 {
        let y = cy - h * 0.30 + k as f32 * h * 0.2;
        let (x0, x1) = (w * 0.04, w * 0.14);
        for (a2, b2) in [(Vec2::new(x0, y), Vec2::new(x1, y)), (Vec2::new(x1, y), Vec2::new(x1 - 9.0, y - 5.0)), (Vec2::new(x1, y), Vec2::new(x1 - 9.0, y + 5.0))] {
            t.trait_(a2, b2, 2.0, [0.30, 0.50, 0.80], 1.0, None);
        }
    }

    // Filets d'air qui contournent l'aile (séparés et rouges au décrochage).
    let (x0, x1) = (w * 0.16, w * 0.93);
    let steps = 44;
    for lev in -3..=3 {
        let yb = cy + lev as f32 * h * 0.085;
        let upper = lev < 0;
        let mut prev: Option<Vec2> = None;
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i as f32 / steps as f32;
            let dx = (x - cx) / (l * 0.6);
            let prox = (-(dx * dx) * 2.0).exp();
            let amp = if upper { -1.0 } else { 0.55 };
            let defl = amp * prox * (0.6 + aoa * 0.05) * h * 0.06;
            let apres = if x > cx { ((x - cx) / (x1 - cx)).clamp(0.0, 1.0) } else { 0.0 };
            let downwash = apres * aoa * 0.05 * h * 0.04;
            let (y, col);
            if stall && upper && lev >= -2 && x > cx {
                // Écoulement décollé : ondulations et tourbillons.
                y = yb - h * 0.03 + (x * 0.05 + temps * 6.0).sin() * h * 0.03 * prox.max(0.35);
                col = [0.85, 0.25, 0.12];
            } else {
                y = yb + defl + downwash;
                col = [0.30, 0.55, 0.85];
            }
            let p = Vec2::new(x, y);
            if let Some(pp) = prev {
                t.trait_(pp, p, 1.7, col, 1.0, None);
            }
            prev = Some(p);
        }
    }

    // Profil d'aile (NACA 0012 symétrique), rempli puis contouré.
    let n = 26;
    let yt = |xc: f32| 5.0 * 0.12 * (0.2969 * xc.sqrt() - 0.1260 * xc - 0.3516 * xc * xc + 0.2843 * xc * xc * xc - 0.1015 * xc * xc * xc * xc) * l;
    let mut poly = Vec::new();
    for i in 0..=n {
        let xc = i as f32 / n as f32;
        poly.push(rot(xc * l - 0.5 * l, -yt(xc)));
    }
    for i in (0..=n).rev() {
        let xc = i as f32 / n as f32;
        poly.push(rot(xc * l - 0.5 * l, yt(xc)));
    }
    t.remplir(&[poly.clone()], [0.22, 0.24, 0.30], 1.0);
    for seg in poly.windows(2) {
        t.trait_(seg[0], seg[1], 1.5, [0.05, 0.06, 0.08], 1.0, None);
    }

    // Flèche de portance : grandit avec l'incidence, s'effondre au décrochage.
    let cl = if aoa <= 15.0 { aoa / 15.0 } else { (1.0 - (aoa - 15.0) / 3.5).max(0.12) };
    let len = h * 0.08 + cl * h * 0.34;
    let col = if stall { [0.88, 0.14, 0.10] } else { [0.12, 0.66, 0.28] };
    let base = Vec2::new(cx, cy - h * 0.02);
    let tip = Vec2::new(cx, cy - len);
    t.trait_(base, tip, 4.0, col, 1.0, None);
    t.trait_(tip, tip + Vec2::new(-8.0, 11.0), 4.0, col, 1.0, None);
    t.trait_(tip, tip + Vec2::new(8.0, 11.0), 4.0, col, 1.0, None);

    t.octets()
}

/// Léger mouvement de la baguette de l'instructeur.
fn animer(time: Res<Time>, mut q: Query<&mut Transform, With<Pointeur>>) {
    let a = (time.elapsed_secs() * 0.8).sin() * 0.12;
    for mut t in &mut q {
        t.rotation = Quat::from_rotation_x(-0.5 + a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_construites() {
        let s = construire_slides("Portance", "AERODYNAMIQUE", "La portance dépend de la vitesse. Au-delà de l'incidence critique, l'aile décroche.");
        // Intro + contenu + conclusion.
        assert!(s.len() >= 3);
        assert_eq!(s[0].titre, "Portance");
        assert!(duree(&s[0]) >= 4.0);
    }

    #[test]
    fn court_tronque_sur_les_caracteres() {
        assert_eq!(court("abcdef", 10), "abcdef");
        assert!(court("abcdefghijklmnop", 6).chars().count() <= 6);
    }
}
