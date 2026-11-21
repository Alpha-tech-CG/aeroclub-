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
            .add_systems(Update, (cadrer, maj_cours, maj_ui, maj_tableau, maj_etiquettes, animer).run_if(in_state(AppState::Cours)));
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

// Illustrations du tableau (une image par diapo) : catalogue, dessins, étiquettes.
mod illus;
use illus::{Ali, Anim};
// Explications parlées longues (ce que raconte l'instructeur), par diapo.
mod explications;
mod expl_p3;
mod expl_p4;
mod expl_p57;

/// Taille d'affichage de l'illustration sur le tableau (px d'interface).
const IMG_W: f32 = 540.0;
const IMG_H: f32 = IMG_W * BH as f32 / BW as f32;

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
    /// Diapo dont l'illustration fixe est déjà dessinée (pas besoin de redessiner).
    dessine: Option<usize>,
    /// Diapo dont les étiquettes sont posées.
    etiq: Option<usize>,
    voix: Option<Mutex<std::process::ChildStdin>>,
    voix_essayee: bool,
}

impl Cours {
    /// Parle une phrase (une seule ligne ; la nouvelle coupe l'ancienne).
    fn parler(&mut self, texte: &str) {
        if std::env::var("ACADEMIE_VOIX").as_deref() == Ok("0") {
            return;
        }
        // Voix ElevenLabs si elle est configurée, sinon la voix Windows.
        if crate::voix::dire(crate::voix::Canal::Cours, texte) {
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
        crate::voix::dire(crate::voix::Canal::Cours, "");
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
        "pil-trajectoires" => Some(slides_trajectoires()),
        "pil-virage" => Some(slides_virage()),
        "pil-effets" => Some(slides_effets()),
        "pil-decollage" => Some(slides_decollage()),
        "pil-atterrissage" => Some(slides_atterrissage()),
        "pil-aerodrome" => Some(slides_aerodrome()),
        "pil-espace" => Some(slides_espace()),
        "nav-cartes" => Some(slides_cartes()),
        "nav-principes" => Some(slides_nav_principes()),
        "nav-methodes" => Some(slides_nav_methodes()),
        "nav-radio" => Some(slides_nav_radio()),
        "meteo-atmosphere" => Some(slides_atmosphere()),
        "meteo-nuages" => Some(slides_nuages()),
        "meteo-fronts" => Some(slides_fronts()),
        "meteo-info" => Some(slides_meteo_info()),
        "av-decrochage" => Some(slides_av_decrochage()),
        "av-performances" => Some(slides_av_performances()),
        "av-centrage" => Some(slides_av_centrage()),
        "av-moteur-reduit" => Some(slides_av_moteur_reduit()),
        "av-situations" => Some(slides_av_situations()),
        "av-urgences" => Some(slides_av_urgences()),
        "av-securite" => Some(slides_av_securite()),
        "inst-cadre" => Some(slides_inst_cadre()),
        "lic-europeennes" => Some(slides_licences()),
        "fh-physiologie" => Some(slides_fh_physiologie()),
        "fh-perception" => Some(slides_fh_perception()),
        "fh-performances" => Some(slides_fh_performances()),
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
            &["Avion : type + immatriculation (Diam's TN-2742)", "1er appel complet ; ensuite l'ATC peut abréger (TN-42)", "N'abrège ton indicatif qu'après l'ATC", "Station : lieu + organisme (Brazzaville Tour)"],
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
            &["Sol : « Brazzaville Sol, TN-2742, Diam's PI 01, parking aéroclub, demande roulage »", "Collationne la clairance de roulage", "Tour : « Brazzaville Tour, TN-2742, prêt au départ 05 »", "Change de fréquence seulement sur instruction"],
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
        diapo_anim(
            "Les trois axes",
            &["Tangage : le nez monte ou descend", "Roulis : l'avion s'incline sur une aile", "Lacet : le nez part à gauche ou à droite", "Les trois axes se croisent au centre de gravité"],
            "L'avion tourne autour de trois axes qui se croisent à son centre de gravité. À gauche, vu de côté, le tangage : la profondeur se braque et le nez monte ou descend. Au milieu, vu de l'arrière, le roulis : les ailerons se braquent en sens opposés et l'avion s'incline. À droite, vu de dessus, le lacet : la direction se braque et le nez part à gauche ou à droite.",
            Anim::Axes,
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
// Phase 2 — Pilotage de base (plan du Manuel du pilote).
// Contenu original, réécrit ; faits standard uniquement, rien n'est recopié.
// ---------------------------------------------------------------------------

/// « Palier, montée et descente » : les trajectoires dans le plan vertical.
fn slides_trajectoires() -> Vec<Slide> {
    vec![
        diapo(
            "Palier, montée et descente",
            &["Choisir et tenir une trajectoire verticale", "Module : Pilotage de base · Phase 2"],
            "Piloter de base, c'est d'abord choisir une trajectoire et la tenir. Voyons comment on vole en palier, en montée et en descente, avec deux outils : l'assiette et la puissance.",
        ),
        diapo(
            "Assiette, incidence, trajectoire",
            &["Assiette : l'angle du nez par rapport à l'horizon (on la voit)", "Incidence : l'angle de l'aile avec le vent relatif (on ne la voit pas)", "La trajectoire, c'est le chemin réellement suivi"],
            "Trois notions à ne pas confondre. L'assiette, c'est l'angle du nez par rapport à l'horizon : on la voit au pare-brise. L'incidence, c'est l'angle de l'aile avec le vent relatif : on ne la voit pas, mais c'est elle qui fait la portance. La trajectoire, enfin, c'est le chemin réellement suivi par l'avion.",
        ),
        diapo(
            "Incidence et vitesse vont de pair",
            &["À une incidence correspond une vitesse de vol stabilisée", "Tirer sur le manche → plus d'incidence → on ralentit", "L'assiette (la profondeur) règle donc la vitesse"],
            "En vol stabilisé, à chaque incidence correspond une vitesse. Si je tire sur le manche, l'incidence augmente et l'avion ralentit ; si je pousse, il accélère. Autrement dit, c'est l'assiette, commandée à la profondeur, qui règle la vitesse.",
        ),
        diapo(
            "Les forces en présence",
            &["Portance, poids, traction (moteur), traînée", "En vol stabilisé, tout s'équilibre", "La puissance gère surtout la trajectoire (monter / descendre)"],
            "Quatre forces agissent : la portance, le poids, la traction du moteur et la traînée. En vol stabilisé, elles s'équilibrent. Retiens une idée simple pour débuter : l'assiette règle la vitesse, et la puissance règle la trajectoire, c'est-à-dire la tendance à monter ou à descendre.",
        ),
        diapo(
            "Le vol en palier",
            &["Garder l'altitude : assiette de palier + puissance de croisière", "Trop haut / trop bas : petite correction d'assiette", "On affine, puis on trime pour ne plus forcer"],
            "En palier, on garde l'altitude. On affiche l'assiette de palier et la puissance de croisière. Si l'avion monte ou descend un peu, on corrige par une petite action d'assiette, on vérifie à l'altimètre et au variomètre, puis on trime pour tenir sans effort.",
        ),
        diapo(
            "Le vol en montée",
            &["Afficher la puissance de montée et l'assiette à cabrer", "La vitesse se stabilise à la vitesse de montée recommandée", "Surveiller la température moteur ; dégager la vue devant"],
            "Pour monter, on affiche la puissance de montée et une assiette à cabrer. La vitesse se stabilise à la vitesse de montée du manuel, celle qui offre le meilleur compromis. On surveille la température moteur, car on monte à basse vitesse, et on pense à dégager régulièrement la vue devant, que le nez haut masque.",
        ),
        diapo(
            "Le vol en descente",
            &["Réduire la puissance et afficher l'assiette à piquer", "Tenir la vitesse voulue à la profondeur", "Moteur au ralenti : attention au refroidissement et au givrage carbu"],
            "Pour descendre, on réduit la puissance et on affiche une assiette à piquer, en tenant la vitesse voulue à la profondeur. Moteur très réduit, on surveille le refroidissement du moteur et le risque de givrage carburateur, et on remet un peu de gaz de temps en temps.",
        ),
        diapo(
            "Le vol plané",
            &["Moteur réduit ou en panne : l'avion descend en planant", "La finesse = distance parcourue pour une hauteur perdue", "Il existe une vitesse de finesse maximale : à connaître par cœur"],
            "Moteur réduit ou en panne, l'avion descend en planant. Sa finesse, c'est la distance qu'il parcourt pour une hauteur perdue. Il existe une vitesse de finesse maximale, celle qui permet d'aller le plus loin : on la connaît par cœur, car c'est elle qu'on adopte en cas de panne moteur.",
        ),
        diapo(
            "À retenir",
            &["Assiette → vitesse · Puissance → trajectoire (débutant)", "Palier : altitude · Montée : Vy · Descente : vitesse tenue", "Panne : vitesse de finesse max", "Passe le quiz, puis enchaîne palier-montée-descente en vol"],
            "À retenir, pour débuter : l'assiette règle la vitesse, la puissance règle la trajectoire. En palier on tient l'altitude, en montée la vitesse de montée, en descente la vitesse choisie. En cas de panne, on vise la vitesse de finesse maximale. Passe le quiz, puis enchaîne palier, montée et descente en vol. Bon vol !",
        ),
    ]
}

/// « Le virage » : trajectoires dans le plan horizontal.
fn slides_virage() -> Vec<Slide> {
    vec![
        diapo(
            "Le virage",
            &["Tourner, c'est incliner l'avion", "Module : Pilotage de base · Phase 2"],
            "Pour changer de direction, on ne pousse pas simplement sur le palonnier : on incline l'avion. Voyons pourquoi, et ce que coûte un virage en portance et en vitesse.",
        ),
        diapo_anim(
            "Incliner pour tourner",
            &["Incliné, une partie de la portance tire vers l'intérieur", "Cette composante fait tourner la trajectoire", "Ailerons pour incliner, palonnier pour rester symétrique"],
            "Regardez l'avion de l'arrière. La portance, en bleu, reste perpendiculaire aux ailes. Quand l'avion s'incline, elle bascule : sa part horizontale, en orange, tire vers l'intérieur et courbe la trajectoire, tandis que sa part verticale, en vert, devient plus petite que le poids. On incline aux ailerons, et on accompagne au palonnier pour garder la bille au centre.",
            Anim::Virage,
        ),
        diapo(
            "Tenir le virage",
            &["Incliné, la portance verticale diminue → tendance à descendre", "On compense en tirant un peu (plus d'incidence)", "Plus le virage est serré, plus il faut tirer"],
            "En inclinant, la part de portance qui soutient le poids diminue : l'avion a tendance à descendre. On compense en tirant légèrement sur le manche pour augmenter la portance. Plus le virage est serré, plus il faut tirer, et plus l'aile travaille.",
        ),
        diapo(
            "Rayon et vitesse",
            &["À inclinaison donnée, plus on va vite, plus le virage est large", "Pour tourner court : ralentir et/ou incliner davantage", "On adapte selon la place disponible"],
            "Le rayon du virage dépend de la vitesse et de l'inclinaison. À inclinaison donnée, plus on vole vite, plus le virage est large. Pour tourner court, on ralentit ou on incline davantage. On choisit selon la place disponible, par exemple dans un circuit d'aérodrome.",
        ),
        diapo(
            "Facteur de charge en virage",
            &["L'aile porte plus que le poids : le facteur de charge monte", "À 60° d'inclinaison, environ 2 g", "Occupants et structure pèsent d'autant plus lourd"],
            "Puisqu'on tire pour tenir le virage, l'aile porte plus que le poids : le facteur de charge augmente avec l'inclinaison. À soixante degrés, il atteint environ deux g. Les occupants et la structure pèsent alors le double. On reste donc raisonnable, surtout près du sol.",
        ),
        diapo(
            "Le piège : décrochage en virage",
            &["Qui dit plus de facteur de charge dit vitesse de décrochage plus haute", "Virage serré + basse vitesse = décrochage possible", "D'où les marges de vitesse en circuit et en finale"],
            "Conséquence directe : comme l'aile travaille plus, la vitesse à laquelle elle décroche augmente en virage. Un virage serré à basse vitesse, typiquement en finale, peut donc faire décrocher l'avion. C'est pourquoi on garde des marges de vitesse en circuit et en approche, et qu'on évite les virages trop inclinés près du sol.",
        ),
        diapo(
            "Symétrie du virage",
            &["Bille au centre : virage efficace et sûr", "Bille vers l'extérieur : dérapage · vers l'intérieur : glissade", "Un virage mal symétrique dégrade les performances et la sécurité"],
            "La bille indique la symétrie du virage. Bille au centre, le virage est efficace et sûr. Si elle part vers l'extérieur, l'avion dérape ; vers l'intérieur, il glisse. Un virage mal symétrique dégrade les performances et, à basse vitesse, augmente le risque de départ en vrille. On garde donc toujours la bille au centre.",
        ),
        diapo(
            "À retenir",
            &["On incline pour tourner ; on tire pour tenir le virage", "Inclinaison ↑ → facteur de charge ↑ → vitesse de décrochage ↑", "Bille au centre, inclinaison raisonnable près du sol", "Passe le quiz, puis enchaîne des virages symétriques"],
            "À retenir : on tourne en inclinant, et on tient le virage en tirant. Plus on incline, plus l'aile travaille et plus la vitesse de décrochage monte. On garde la bille au centre et une inclinaison raisonnable près du sol. Passe le quiz, puis enchaîne des virages bien symétriques. Bon vol !",
        ),
    ]
}

/// « Effets secondaires et effets moteur » : lacet inverse, effet dièdre, couples.
fn slides_effets() -> Vec<Slide> {
    vec![
        diapo(
            "Effets secondaires et effets moteur",
            &["Pourquoi l'avion part parfois « de travers »", "Module : Pilotage de base · Phase 2"],
            "Les gouvernes et le moteur ont des effets utiles… et des effets secondaires qui font partir l'avion de travers. Les connaître, c'est anticiper au lieu de subir.",
        ),
        diapo(
            "Le lacet inverse",
            &["En roulant, l'aile qui monte traîne plus que l'autre", "Le nez part du côté opposé au virage", "On corrige avec un peu de palonnier du côté du virage"],
            "Quand on braque les ailerons, l'aile qui monte gagne de la portance mais aussi de la traînée : elle freine davantage, et le nez part du côté opposé au virage. C'est le lacet inverse. On le corrige en mettant un peu de palonnier du côté du virage, en même temps que les ailerons.",
        ),
        diapo(
            "Le roulis induit par le lacet",
            &["Un coup de palonnier fait aussi un peu rouler l'avion", "L'aile qui avance plus vite porte un peu plus", "Les gouvernes se parlent : d'où la coordination"],
            "À l'inverse, agir au palonnier provoque un peu de roulis : l'aile qui avance plus vite porte davantage et se soulève. Les gouvernes interagissent, c'est pourquoi on coordonne manche et palonnier plutôt que de les actionner séparément.",
        ),
        diapo(
            "Stabilité de route et effet dièdre",
            &["La dérive ramène le nez dans le vent : stabilité de route (girouette)", "Les ailes en dièdre tendent à remettre l'avion à plat", "L'avion est conçu pour revenir seul vers le vol stabilisé"],
            "L'avion est fait pour être stable. La dérive agit comme une girouette : elle ramène le nez face au vent relatif, c'est la stabilité de route. Les ailes légèrement relevées, en dièdre, tendent à remettre l'avion à plat après une inclinaison. Grâce à cela, il revient de lui-même vers le vol stabilisé.",
        ),
        diapo(
            "Les effets moteur",
            &["À forte puissance et basse vitesse, le moteur fait partir le nez de côté", "Souffle de l'hélice sur la dérive, couple de renversement…", "Surtout sensible au décollage et en montée"],
            "Le moteur a aussi ses effets. À forte puissance et basse vitesse, l'hélice souffle de l'air en spirale qui frappe la dérive, et d'autres couples s'ajoutent : l'avion a tendance à partir d'un côté. C'est très net au décollage et en montée, quand la puissance est forte et la vitesse faible.",
        ),
        diapo(
            "Corriger les effets moteur",
            &["On anticipe au palonnier pour garder l'axe et la symétrie", "Plus de puissance → plus de correction ; l'inverse aussi", "Le pied devient un réflexe au décollage"],
            "On corrige les effets moteur au palonnier, en anticipant : du pied pour garder l'axe au décollage et la symétrie en montée. Quand la puissance change, la correction change aussi. Avec l'habitude, le pied devient un réflexe à chaque variation de puissance.",
        ),
        diapo(
            "À retenir",
            &["Lacet inverse : palonnier du côté du virage", "L'avion est stable (girouette + dièdre) : il revient seul", "Effets moteur forts à basse vitesse / forte puissance → du pied", "Passe le quiz, puis ressens ces effets en vol"],
            "À retenir : le lacet inverse se corrige au palonnier du côté du virage. L'avion est naturellement stable et revient seul vers le vol stabilisé. Les effets moteur, forts à basse vitesse et forte puissance, se corrigent au pied. Passe le quiz, puis ressens ces effets en vol. Bon vol !",
        ),
    ]
}

/// « Le décollage » : alignement, puissance, rotation, montée initiale.
fn slides_decollage() -> Vec<Slide> {
    vec![
        diapo(
            "Le décollage",
            &["Accélérer, décoller, monter en sécurité", "Module : Pilotage de base · Phase 2"],
            "Le décollage enchaîne quelques secondes bien remplies : s'aligner, mettre la puissance, tenir l'axe, faire décoller l'avion, puis monter en sécurité. Déroulons-le dans l'ordre.",
        ),
        diapo(
            "L'alignement",
            &["Aligner l'avion dans l'axe de la piste", "Vérifier la piste libre et le cap au compas", "Roulette avant droite, pieds prêts à corriger"],
            "On s'aligne dans l'axe de la piste, après avoir vérifié qu'elle est libre et que le cap au compas correspond bien à la piste en service. La roulette avant est droite, les pieds sont prêts à corriger la direction.",
        ),
        diapo(
            "La mise en puissance",
            &["Afficher la pleine puissance progressivement", "Contrôler les paramètres moteur « dans le vert »", "Garder l'axe au palonnier (effets moteur)"],
            "On affiche la pleine puissance, sans brutalité. On vérifie d'un coup d'œil que les paramètres moteur sont dans le vert et que la puissance est bien là. Dès cet instant, les effets moteur poussent le nez de côté : on garde l'axe au palonnier.",
        ),
        diapo(
            "Tenir l'axe à l'accélération",
            &["L'avion accélère : la direction s'affine au palonnier", "Regard loin devant, sur l'axe de piste", "Les commandes deviennent de plus en plus efficaces"],
            "Pendant l'accélération, on tient l'axe au palonnier, le regard porté loin devant sur l'axe de piste plutôt que sur le nez. À mesure que la vitesse monte, les gouvernes deviennent plus efficaces et la tenue d'axe plus facile.",
        ),
        diapo(
            "La rotation",
            &["À la vitesse de rotation, on tire doucement : le nez monte", "L'avion quitte le sol à l'assiette de montée", "Ni trop tôt (il retombe), ni trop tard"],
            "À la vitesse de rotation, donnée par le manuel, on tire doucement sur le manche : le nez monte et l'avion quitte le sol. On affiche l'assiette de montée. Ni trop tôt, sinon il s'arrache sans voler vraiment, ni trop tard.",
        ),
        diapo(
            "La montée initiale",
            &["Stabiliser la vitesse de montée de sécurité", "Garder l'axe et la symétrie (bille au centre)", "Monter avant de penser aux volets et à la suite"],
            "Une fois en l'air, on stabilise la vitesse de montée de sécurité, celle qui garantit une bonne marge et une pente sûre. On garde l'axe et la symétrie, bille au centre. On monte d'abord, on s'éloigne du sol, avant de rentrer les volets s'il y en a et de penser à la suite du vol.",
        ),
        diapo(
            "Ce qui dégrade les performances",
            &["Avion lourd, piste courte, en pente ou molle", "Altitude et forte température (air peu dense)", "Vent arrière ou nul : distance de décollage plus longue"],
            "La distance de décollage dépend de nombreux facteurs. Un avion lourd, une piste courte, en pente ou à surface molle l'allongent. L'altitude et une température élevée, qui raréfient l'air, aussi. Un vent de face aide, un vent arrière pénalise. On vérifie ces performances avant de partir, pas une fois lancé.",
        ),
        diapo(
            "À retenir",
            &["Aligner · pleine puissance · tenir l'axe · rotation à Vr · monter", "Du pied pour contrer les effets moteur", "Vérifier les performances (masse, piste, densité, vent) avant", "Passe le quiz, puis décompose un décollage étape par étape"],
            "À retenir : on s'aligne, on met la pleine puissance, on tient l'axe au palonnier, on effectue la rotation à la bonne vitesse, puis on monte à la vitesse de sécurité. On anticipe les performances selon la masse, la piste, l'air et le vent. Passe le quiz, puis décompose un décollage étape par étape. Bon vol !",
        ),
    ]
}

/// « L'approche et l'atterrissage » : pente, plan, arrondi, vent de travers.
fn slides_atterrissage() -> Vec<Slide> {
    vec![
        diapo(
            "L'approche et l'atterrissage",
            &["Rejoindre le sol en douceur, au bon endroit", "Module : Pilotage de base · Phase 2"],
            "Atterrir, c'est amener l'avion vers le sol selon un plan régulier, puis le poser en douceur au bon endroit, à la bonne vitesse. Voyons l'approche finale, puis l'arrondi.",
        ),
        diapo(
            "La pente d'approche",
            &["Une descente régulière vers le point d'aboutissement (environ 3°, soit 5 %)", "Vitesse d'approche stabilisée, un peu au-dessus du décrochage", "Objectif : un plan stable, ni trop haut ni trop bas"],
            "On suit une pente de descente régulière vers le point visé, de l'ordre de trois degrés, soit environ cinq pour cent. On tient une vitesse d'approche stabilisée, avec une marge au-dessus du décrochage. Le but est un plan stable : on arrive toujours au même endroit, ni trop haut ni trop bas.",
        ),
        diapo(
            "Corriger le plan",
            &["Trop bas / point qui « monte » : un peu de puissance", "Trop haut / point qui « descend » : réduire", "Assiette pour la vitesse, puissance pour le plan"],
            "Si le point d'aboutissement semble monter dans le pare-brise, on est trop bas : on remet un peu de puissance. S'il descend, on est trop haut : on réduit. On garde l'idée des trajectoires : l'assiette tient la vitesse, la puissance ajuste le plan.",
        ),
        diapo(
            "L'axe et le vent de travers",
            &["Rester dans l'axe de piste malgré le vent", "On affiche un cap décalé (crabe) pour ne pas dériver", "Juste avant le poser, on remet l'avion dans l'axe (décrabe)"],
            "On reste dans l'axe de la piste malgré le vent. Par vent de travers, on affiche un léger cap décalé, le crabe, pour compenser la dérive tout en suivant l'axe. Juste avant le poser, on remet l'avion dans l'axe avec le palonnier, c'est le décrabe, pour toucher les roues droites.",
        ),
        diapo(
            "L'arrondi",
            &["Près du sol, on casse progressivement la descente", "La puissance est réduite ; l'avion décélère", "On tient les roues en l'air jusqu'au contact en douceur"],
            "À quelques mètres du sol, on commence l'arrondi : on tire progressivement pour casser la descente et amener l'avion presque parallèle au sol. La puissance est réduite, l'avion décélère et s'enfonce doucement. On continue de tenir les roues en l'air jusqu'au contact en douceur, à faible vitesse.",
        ),
        diapo(
            "L'effet de sol",
            &["Tout près du sol, la traînée induite diminue : l'avion « flotte »", "Il faut parfois attendre un peu avant le poser", "On ne force pas l'avion au sol : on le laisse décélérer"],
            "Pendant l'arrondi, tout près du sol, l'effet de sol réduit la traînée induite : l'avion a tendance à flotter. On accepte d'attendre un peu plutôt que de forcer les roues au sol. On laisse l'avion décélérer et se poser de lui-même, manche qui continue de venir vers soi.",
        ),
        diapo(
            "Remise de gaz et vent",
            &["Approche non stabilisée ou piste non dégagée → remise de gaz", "Pleine puissance, on arrête de descendre, on remonte en sécurité", "Gradient / cisaillement de vent : garder de la marge de vitesse"],
            "Si l'approche n'est pas stabilisée ou la piste pas sûre, on n'insiste pas : on remet pleine puissance et on repart en montée, c'est la remise de gaz, une manœuvre normale. Attention aussi au gradient de vent près du sol, qui peut faire chuter brutalement la vitesse : on garde une marge, surtout par vent fort.",
        ),
        diapo(
            "À retenir",
            &["Plan stable (~3°), vitesse d'approche tenue", "Assiette → vitesse · puissance → plan · décrabe avant le poser", "Arrondi en douceur, effet de sol, remise de gaz sans hésiter", "Passe le quiz, puis travaille des approches stabilisées"],
            "À retenir : on vise un plan stable d'environ trois degrés, à vitesse d'approche tenue. L'assiette règle la vitesse, la puissance le plan, et on décrabe avant le poser. L'arrondi se fait en douceur, en tenant compte de l'effet de sol, et on n'hésite jamais à remettre les gaz. Passe le quiz, puis travaille des approches stabilisées. Bon vol !",
        ),
    ]
}

/// « L'aérodrome et le circuit de piste » : terrain, circuit, intégration, PAPI.
fn slides_aerodrome() -> Vec<Slide> {
    vec![
        diapo(
            "L'aérodrome et le circuit de piste",
            &["S'organiser autour du terrain, en sécurité", "Module : Pilotage de base · Phase 2"],
            "Autour d'un aérodrome, les avions suivent un chemin convenu pour se voir et s'éviter : le circuit de piste. Voyons l'organisation du terrain, le circuit, et comment s'y intégrer.",
        ),
        diapo(
            "Contrôlé ou non contrôlé",
            &["Aérodrome contrôlé : une tour donne des clairances (on obéit)", "Non contrôlé : pas de contrôle ; parfois un AFIS informe", "Sans contrôle, chacun s'auto-informe à la radio"],
            "Un aérodrome peut être contrôlé : une tour délivre des clairances qu'on respecte. Ou non contrôlé : il n'y a pas de contrôle, parfois seulement un service d'information, l'AFIS, qui renseigne sans donner d'ordre. Sans contrôle, chaque pilote annonce ses intentions à la radio et se tient informé des autres.",
        ),
        diapo(
            "La piste et le QFU",
            &["La piste porte un numéro = son orientation magnétique (au 10°)", "On décolle et atterrit face au vent autant que possible", "Le QFU, c'est la piste en service"],
            "Chaque piste porte un numéro qui donne son orientation magnétique arrondie, par exemple zéro quatre pour quarante degrés. On décolle et on atterrit face au vent autant que possible. La piste en service du moment, c'est le QFU : on le détermine par l'ATIS, la radio ou la manche à air.",
        ),
        diapo_anim(
            "Le circuit de piste",
            &["Un rectangle à hauteur convenue autour de la piste", "Vent arrière (parallèle, sens inverse), étape de base, finale", "Sens le plus souvent à gauche, sauf indication contraire"],
            "Voici le circuit vu de dessus. On décolle face au vent, on monte dans l'axe, puis on tourne à gauche : c'est la branche vent traversier. On rejoint ensuite la vent arrière, parallèle à la piste en sens inverse de l'atterrissage, puis on tourne en étape de base, et enfin en finale, dans l'axe de la piste. Le tour se fait le plus souvent par la gauche, sauf consigne contraire au terrain.",
            Anim::Circuit,
        ),
        diapo(
            "S'intégrer",
            &["Écouter et annoncer sa position bien avant d'arriver", "Rejoindre le circuit à la bonne hauteur, sans couper les autres", "Voir et être vu : on regarde dehors en priorité"],
            "Pour s'intégrer, on écoute la fréquence et on annonce sa position bien avant d'arriver. On rejoint le circuit à la hauteur prévue, sans couper la trajectoire des autres, en s'insérant proprement, souvent par la vent arrière. La priorité reste de voir et d'être vu : on regarde dehors.",
        ),
        diapo(
            "Les PAPI : suivre le plan",
            &["Des feux au bord de la piste montrent si on est sur le plan", "Deux blancs + deux rouges = sur le plan", "Plus de blanc = trop haut · plus de rouge = trop bas"],
            "Beaucoup de pistes ont des feux d'aide au plan, les PAPI. Deux feux blancs et deux rouges veulent dire : vous êtes sur le plan. Trop de blanc, vous êtes trop haut ; trop de rouge, vous êtes trop bas, et tout rouge, dangereusement bas. C'est une confirmation visuelle commode du plan d'approche.",
        ),
        diapo(
            "Cartes et signaux",
            &["La carte VAC décrit le terrain : pistes, circuits, fréquences, consignes", "On la prépare avant le vol et on la suit", "Des signaux au sol et visuels complètent la radio"],
            "Chaque terrain a une carte d'aérodrome, la VAC, qui décrit les pistes, les circuits, les fréquences et les consignes particulières. On l'étudie avant le vol et on la respecte. Des signaux au sol, comme l'aire à signaux, et des signaux visuels complètent la radio, utile notamment en cas de panne radio.",
        ),
        diapo(
            "À retenir",
            &["Contrôlé = clairances · non contrôlé = auto-information", "Circuit : vent arrière, base, finale, à la bonne hauteur", "PAPI : deux blancs deux rouges = sur le plan · carte VAC avant le vol", "Passe le quiz, puis vole un tour de piste complet"],
            "À retenir : un aérodrome contrôlé donne des clairances, un terrain non contrôlé fonctionne à l'auto-information. Le circuit enchaîne vent arrière, base et finale à la bonne hauteur. Les PAPI confirment le plan, et la carte VAC se prépare avant le vol. Passe le quiz, puis vole un tour de piste complet. Bon vol !",
        ),
    ]
}

/// « L'espace aérien et les règles de l'air » : classes, services, priorités.
fn slides_espace() -> Vec<Slide> {
    vec![
        diapo(
            "L'espace aérien et les règles de l'air",
            &["Savoir où l'on vole et quelles règles s'appliquent", "Module : Pilotage de base · Phase 2"],
            "Le ciel est organisé en espaces, avec des règles qui permettent à tous de voler sans se gêner ni se heurter. Voyons les grandes idées utiles au pilote VFR.",
        ),
        diapo(
            "VFR et VMC",
            &["VFR : voler à vue, en se guidant sur le sol et l'horizon", "Possible seulement en conditions de vol à vue (VMC)", "On respecte des minima de visibilité et d'éloignement des nuages"],
            "Le vol à vue, ou VFR, consiste à se guider en regardant dehors, le sol et l'horizon. Il n'est possible qu'en conditions de vol à vue, les VMC : une visibilité suffisante et une distance par rapport aux nuages. En dessous de ces minima, le vol à vue n'est plus autorisé.",
        ),
        diapo(
            "Les classes d'espace",
            &["L'espace est découpé en classes (de A à G)", "Chaque classe fixe qui contrôle et ce qu'il faut pour entrer", "En bas, de l'espace peu contraint ; près des grands aéroports, plus contrôlé"],
            "L'espace aérien est découpé en classes, désignées par des lettres. Chaque classe précise si le vol à vue y est admis, s'il faut une clairance pour entrer et quels services sont rendus. Loin des grands aéroports, l'espace est peu contraint ; à l'approche des plateformes importantes, il devient contrôlé et demande un contact radio.",
        ),
        diapo(
            "Les services rendus",
            &["Service de contrôle : il sépare et donne des clairances", "Service d'information de vol : il renseigne (trafic, météo)", "Service d'alerte : il déclenche les secours si besoin"],
            "Trois services peuvent vous assister. Le service de contrôle sépare les avions et délivre des clairances. Le service d'information de vol renseigne sur le trafic connu et la météo, sans séparer. Le service d'alerte prévient les secours si un avion est en difficulté ou ne donne plus de nouvelles.",
        ),
        diapo(
            "Les hauteurs minimales de survol",
            &["On ne descend pas n'importe où : des hauteurs minimales protègent le sol", "Plus haut au-dessus des villes et des rassemblements", "Toujours pouvoir se poser sans danger pour les tiers"],
            "Pour protéger les personnes au sol, on respecte des hauteurs minimales de survol, plus élevées au-dessus des agglomérations et des rassemblements de personnes. L'idée générale : voler assez haut pour pouvoir, en cas de panne, se poser sans mettre en danger les gens au sol.",
        ),
        diapo(
            "Voir et éviter",
            &["La prévention des collisions repose d'abord sur le regard", "Des règles de priorité disent qui s'écarte", "En cas de rapprochement de face, chacun dégage par la droite"],
            "La prévention des collisions repose d'abord sur le fait de voir et d'éviter : on regarde dehors en permanence. Des règles de priorité désignent qui doit s'écarter. Par exemple, deux avions qui se rapprochent de face dégagent chacun vers la droite. La radio aide, mais ne remplace pas la surveillance visuelle.",
        ),
        diapo(
            "À retenir",
            &["VFR seulement en VMC (visibilité, éloignement des nuages)", "Espace en classes : savoir où l'on entre et ce qu'il faut", "Services : contrôle, information, alerte · voir et éviter", "Passe le quiz, puis repère les espaces sur ta carte"],
            "À retenir : le vol à vue n'est possible qu'en conditions VMC. L'espace est découpé en classes qui fixent les conditions d'entrée et les services. On distingue le contrôle, l'information et l'alerte, et l'on applique toujours le principe voir et éviter. Passe le quiz, puis repère les espaces sur ta carte. Bon vol !",
        ),
    ]
}

// ---------------------------------------------------------------------------
// Phase 3 — Navigation et météo (plan du Manuel du pilote).
// Contenu original, réécrit ; faits standard uniquement, rien n'est recopié.
// ---------------------------------------------------------------------------

/// « La carte et l'orientation » : cartes VFR, nord, déclinaison, distances, temps.
fn slides_cartes() -> Vec<Slide> {
    vec![
        diapo(
            "La carte et l'orientation",
            &["Lire une carte VFR et s'orienter", "Module : Navigation · Phase 3"],
            "Naviguer commence par la carte. Voyons comment on la lit, comment on s'oriente par rapport au nord, et comment on mesure distances et temps.",
        ),
        diapo(
            "La carte aéronautique VFR",
            &["En France, surtout la carte au 1/500 000", "L'échelle : 1 cm sur la carte = 5 km au sol", "Elle montre le relief, les terrains, les espaces et les obstacles"],
            "En vol à vue, on utilise surtout la carte au cinq-cent-millième. Son échelle veut dire qu'un centimètre sur la carte représente cinq kilomètres au sol. Elle montre le relief, les aérodromes, les espaces aériens, les obstacles et les points remarquables qui serviront de repères.",
        ),
        diapo(
            "Latitude et longitude",
            &["La position se repère par latitude et longitude", "Latitude : au nord ou au sud de l'équateur", "Longitude : à l'est ou à l'ouest du méridien de Greenwich"],
            "Tout point se repère par deux coordonnées. La latitude dit à quelle distance on est au nord ou au sud de l'équateur. La longitude, à l'est ou à l'ouest du méridien d'origine, celui de Greenwich. On les exprime en degrés et minutes.",
        ),
        diapo(
            "Nord vrai, nord magnétique, déclinaison",
            &["Le nord vrai pointe vers le pôle géographique", "Le compas, lui, pointe vers le nord magnétique", "L'écart entre les deux est la déclinaison magnétique"],
            "Attention, il y a deux nords. Le nord vrai pointe vers le pôle géographique, celui des méridiens de la carte. Le compas, lui, s'aligne sur le nord magnétique, un peu différent. L'écart entre les deux, c'est la déclinaison magnétique : on en tient compte pour passer d'un cap vrai à un cap magnétique.",
        ),
        diapo(
            "Le compas : précautions",
            &["Le compas est perturbé par les masses métalliques et l'électronique", "Il s'agite en virage, accélération et turbulence", "On lit un cap fiable seulement stabilisé, en palier"],
            "Le compas magnétique est précieux mais sensible. Les masses métalliques et les appareils électriques de l'avion le perturbent, un écart résiduel appelé déviation. Il s'agite aussi en virage, en accélération et en turbulence. On ne lit donc un cap fiable qu'en vol rectiligne, stabilisé et en palier.",
        ),
        diapo(
            "Mesurer les distances",
            &["La distance se mesure en milles nautiques (NM)", "1 NM ≈ 1,852 km ≈ une minute de latitude", "On reporte la distance sur l'échelle des latitudes"],
            "En aéronautique, les distances se mesurent en milles nautiques. Un mille nautique vaut environ un kilomètre huit cent cinquante, et correspond à une minute de latitude. C'est pratique : on peut mesurer une distance directement sur le bord de la carte, le long des latitudes.",
        ),
        diapo(
            "Mesurer le temps : UTC",
            &["L'aéronautique travaille en temps universel coordonné (UTC)", "Même heure pour tous, quel que soit le fuseau", "On pense aussi à l'heure de coucher du soleil (vol de jour)"],
            "Pour que tout le monde parle de la même heure, l'aéronautique utilise le temps universel coordonné, l'UTC, aussi appelé Zoulou. Il ne dépend pas du fuseau ni de l'heure d'été. On surveille aussi l'heure de coucher du soleil, car le vol à vue se fait de jour et la nuit aéronautique impose des conditions particulières.",
        ),
        diapo(
            "À retenir",
            &["Carte VFR au 1/500 000 (1 cm = 5 km)", "Deux nords : vrai et magnétique, écart = déclinaison", "Distances en milles nautiques · temps en UTC", "Passe le quiz, puis repère ta position sur la carte"],
            "À retenir : on navigue avec la carte au cinq-cent-millième, on distingue le nord vrai du nord magnétique, séparés par la déclinaison. Les distances sont en milles nautiques, le temps en UTC. Passe le quiz, puis entraîne-toi à repérer ta position sur la carte. Bon vol !",
        ),
    ]
}

/// « Route, cap et effet du vent » : vitesses, dérive, triangle des vitesses.
fn slides_nav_principes() -> Vec<Slide> {
    vec![
        diapo(
            "Route, cap et effet du vent",
            &["Pourquoi le nez ne pointe pas là où l'on va", "Module : Navigation · Phase 3"],
            "En navigation, l'avion ne va pas forcément là où pointe son nez : le vent le déporte. Voyons les notions de route, de cap, de vitesse, et comment le vent change tout.",
        ),
        diapo(
            "Trajectoire, route, cap",
            &["La route : la direction suivie par rapport au sol", "Le cap : la direction vers laquelle pointe le nez", "À cause du vent, cap et route diffèrent souvent"],
            "La route, c'est la direction que l'avion suit réellement par rapport au sol, celle qu'on trace sur la carte. Le cap, c'est la direction vers laquelle pointe le nez. En l'absence de vent, les deux se confondent ; dès qu'il y a du vent, ils diffèrent.",
        ),
        diapo(
            "Les vitesses",
            &["Vitesse indiquée : lue à l'anémomètre", "Vitesse propre (vraie) : vitesse réelle dans l'air (corrigée altitude/température)", "Vitesse sol : vitesse réelle par rapport au sol"],
            "Il faut distinguer trois vitesses. La vitesse indiquée, lue à l'anémomètre, qui sert au pilotage. La vitesse propre, ou vitesse vraie, la vitesse réelle dans l'air : en altitude, l'air moins dense fait qu'elle est supérieure à l'indiquée. Et la vitesse sol, la vitesse réelle par rapport au sol, celle qui compte pour les temps de trajet.",
        ),
        diapo(
            "L'effet du vent",
            &["Vent de face : vitesse sol plus faible (on avance moins vite)", "Vent arrière : vitesse sol plus élevée", "Vent de côté : l'avion dérive hors de sa route"],
            "Le vent agit sur la vitesse sol : un vent de face la réduit, un vent arrière l'augmente. Un vent de côté, lui, pousse l'avion sur le côté : il dérive. Sa trajectoire sol n'est plus alignée avec son nez.",
        ),
        diapo(
            "Le cap et la dérive",
            &["Pour suivre sa route, on « vise » un peu dans le vent", "L'angle de correction, c'est la dérive", "Cap = route corrigée de la dérive"],
            "Pour suivre quand même sa route malgré le vent de travers, on oriente le nez un peu dans le vent : on fait du cap. L'angle entre la route voulue et le cap tenu, c'est la dérive. En clair, le cap, c'est la route corrigée de la dérive.",
        ),
        diapo(
            "Le triangle des vitesses",
            &["On combine vitesse propre, vent et route voulue", "Cela donne le cap à tenir et la vitesse sol", "On le calcule au computeur (ou à l'appli) avant le vol"],
            "Pour trouver le cap et la vitesse sol, on combine trois éléments : la vitesse propre de l'avion, le vent prévu, et la route voulue. C'est le triangle des vitesses. On le résout avant le vol, au computeur de navigation ou avec une application, pour préparer chaque branche du trajet.",
        ),
        diapo(
            "À retenir",
            &["Route (sol) ≠ cap (nez) à cause du vent", "Indiquée / propre / sol : trois vitesses différentes", "Dérive : on vise dans le vent · triangle des vitesses", "Passe le quiz, puis prépare une branche de nav"],
            "À retenir : la route est la direction suivie au sol, le cap celle du nez, et le vent les sépare. On distingue vitesse indiquée, propre et sol. Pour suivre sa route, on corrige la dérive en visant dans le vent, calculé par le triangle des vitesses. Passe le quiz, puis prépare une branche de navigation. Bon vol !",
        ),
    ]
}

/// « Naviguer : cheminement et estime » : outils, méthodes, sécurité.
fn slides_nav_methodes() -> Vec<Slide> {
    vec![
        diapo(
            "Naviguer : cheminement et estime",
            &["Deux façons de trouver son chemin", "Module : Navigation · Phase 3"],
            "Une fois la carte lue et la route préparée, comment se guide-t-on réellement ? Avec deux méthodes complémentaires : le cheminement et l'estime. Voyons-les, ainsi que la sécurité en route.",
        ),
        diapo(
            "Les outils",
            &["La carte, une montre, un journal de navigation", "Une règle, un rapporteur, un computeur", "Aujourd'hui souvent complétés par le GPS et les applis"],
            "Les outils de base sont simples : la carte, une montre, un journal de navigation où l'on note les temps, une règle et un rapporteur pour mesurer, et un computeur pour les calculs. Aujourd'hui, le GPS et les applications complètent le tout, mais la méthode reste la même.",
        ),
        diapo(
            "Le cheminement",
            &["Suivre des repères bien visibles au sol", "Rivières, routes, voies ferrées, lacs, villes", "Simple et sûr quand le sol est bien visible"],
            "Le cheminement consiste à suivre une ligne de repères bien visibles au sol : une rivière, une route, une voie ferrée, une côte. C'est simple et rassurant, tant que le sol est bien visible. On passe de repère en repère en vérifiant qu'on est bien sur sa route.",
        ),
        diapo(
            "L'estime",
            &["Tenir un cap et une vitesse pendant un temps calculé", "On sait alors où l'on doit se trouver", "On confirme avec un repère au moment prévu"],
            "L'estime consiste à tenir un cap et une vitesse pendant une durée calculée à l'avance : on sait alors, par le calcul, où l'on doit se trouver. On la confirme en vérifiant qu'un repère attendu apparaît bien au bon moment. Cheminement et estime se complètent.",
        ),
        diapo(
            "Bien choisir ses repères",
            &["Des repères sûrs, nets et peu ambigus", "Espacés mais pas trop : on se recale régulièrement", "Un repère douteux vaut mieux ignoré"],
            "Un bon repère est net, sûr et peu ambigu : une ville caractéristique, un confluent, un pont. On les choisit espacés, mais assez fréquents pour se recaler régulièrement. Un repère douteux, qu'on confond avec un autre, vaut mieux ignoré que mal utilisé.",
        ),
        diapo(
            "L'altitude minimale de sécurité",
            &["On calcule une altitude qui garde une marge sur le relief et les obstacles", "On vole au-dessus de cette altitude sur chaque branche", "Elle protège du relief, surtout par mauvaise visibilité"],
            "Pour chaque branche, on calcule une altitude minimale de sécurité : une altitude qui garde une marge confortable au-dessus du relief et des obstacles de la zone. On s'y tient, surtout quand la visibilité se dégrade. C'est une protection essentielle contre le relief qu'on ne verrait pas à temps.",
        ),
        diapo(
            "Égarement et mauvais temps",
            &["Égaré : ralentir, tenir un cap, monter (radio/repères), demander de l'aide", "Ne jamais s'enfoncer dans le mauvais temps", "Faire demi-tour tant que c'est encore clair derrière"],
            "Si l'on se croit égaré, on ne s'affole pas : on réduit, on tient un cap connu, on monte si possible pour mieux voir et capter la radio, et l'on demande de l'aide. Et surtout, on ne s'enfonce jamais dans le mauvais temps : on fait demi-tour tant que le ciel reste dégagé derrière soi. C'est la décision la plus sûre.",
        ),
        diapo(
            "À retenir",
            &["Cheminement (repères) + estime (cap, vitesse, temps)", "Repères sûrs · altitude minimale de sécurité", "Égaré ou mauvais temps : demi-tour, de l'aide, pas d'entêtement", "Passe le quiz, puis navigue une petite branche"],
            "À retenir : on se guide par le cheminement, en suivant des repères, et par l'estime, en tenant cap, vitesse et temps. On choisit des repères sûrs et on respecte l'altitude minimale de sécurité. En cas d'égarement ou de mauvais temps, on fait demi-tour et on demande de l'aide. Passe le quiz, puis navigue une petite branche. Bon vol !",
        ),
    ]
}

/// « Les aides radio à la navigation » : VOR, DME, ADF, GPS, transpondeur, ILS.
fn slides_nav_radio() -> Vec<Slide> {
    vec![
        diapo(
            "Les aides radio à la navigation",
            &["Des moyens électroniques pour se situer", "Module : Navigation · Phase 3"],
            "En plus de la carte et des repères, des moyens radioélectriques aident à se situer et à suivre une route. Voyons les principaux, et leur place en vol à vue.",
        ),
        diapo(
            "Le VOR",
            &["Une station au sol émet des « radiales » dans toutes les directions", "L'instrument indique sur quelle radiale on se trouve", "On peut suivre une radiale pour aller vers la station ou s'en éloigner"],
            "Le VOR est une balise au sol qui émet des axes, les radiales, numérotés comme une rose des vents. À bord, l'instrument indique sur quelle radiale on se trouve par rapport à la station. On peut alors rejoindre et suivre une radiale choisie, pour aller vers la balise ou s'en éloigner le long d'un axe précis.",
        ),
        diapo(
            "Le DME",
            &["Il donne la distance à la station, en milles nautiques", "Souvent couplé à un VOR", "VOR + DME = une direction et une distance = une position"],
            "Le DME mesure la distance qui sépare l'avion de la station, en milles nautiques. Il est souvent installé avec un VOR. En combinant la radiale du VOR et la distance du DME, on obtient à la fois une direction et une distance : cela suffit à fixer sa position.",
        ),
        diapo(
            "Le radiocompas (ADF)",
            &["Il pointe vers une balise au sol (NDB)", "L'aiguille montre la direction de la balise", "Plus ancien et plus sensible aux perturbations"],
            "Le radiocompas, ou ADF, pointe vers une balise au sol appelée NDB. Son aiguille indique la direction de la balise par rapport à l'avion. C'est un moyen plus ancien, plus simple mais plus sensible aux perturbations, comme les orages, qui peuvent fausser l'indication.",
        ),
        diapo(
            "Le GPS en VFR",
            &["Le satellite donne une position précise, partout", "Très utile, mais il reste une aide : on garde la carte", "Attention à la base de données et à la panne : savoir naviguer sans"],
            "Le GPS, par satellites, donne une position précise presque partout : c'est une aide remarquable. Mais en vol à vue, il reste un complément, pas un substitut à la carte et aux repères. On vérifie que sa base de données est à jour, et l'on sait toujours continuer la navigation sans lui en cas de panne.",
        ),
        diapo(
            "Le transpondeur",
            &["Il répond au radar et affiche un code et l'altitude", "Le contrôle attribue un code ; 7000 par défaut en VFR", "Codes d'urgence : 7500 (détournement), 7600 (panne radio), 7700 (détresse)"],
            "Le transpondeur répond au radar au sol et transmet un code à quatre chiffres et, en mode C ou S, l'altitude. Le contrôle attribue un code ; à défaut, en vol à vue, on affiche souvent sept mille. Trois codes sont à connaître par cœur : sept cinq zéro zéro pour un détournement, sept six zéro zéro pour une panne radio, et sept sept zéro zéro pour une détresse.",
        ),
        diapo(
            "L'ILS",
            &["Une aide de précision pour l'atterrissage", "Le localizer donne l'axe, le glide la pente de descente", "Surtout utile en IFR ; bon à connaître en VFR"],
            "L'ILS est une aide de précision à l'atterrissage. Le localizer donne l'alignement sur l'axe de piste, le glide la pente de descente. On centre les deux aiguilles pour rester sur le bon plan. Il sert surtout aux vols aux instruments, mais il est bon d'en connaître le principe en vol à vue.",
        ),
        diapo(
            "À retenir",
            &["VOR : une radiale · DME : une distance · ADF : une direction", "GPS : une aide précise, mais on garde carte et repères", "Transpondeur : 7500 / 7600 / 7700 par cœur", "Passe le quiz, puis identifie ces aides sur la carte"],
            "À retenir : le VOR donne une radiale, le DME une distance, le radiocompas une direction. Le GPS est une aide précise, mais on garde la carte et les repères. Au transpondeur, on retient sept cinq, sept six et sept sept cents. Passe le quiz, puis repère ces aides sur la carte. Bon vol !",
        ),
    ]
}

/// « L'atmosphère, pression et vent » : composition, ISA, pression, vent.
fn slides_atmosphere() -> Vec<Slide> {
    vec![
        diapo(
            "L'atmosphère, pression et vent",
            &["L'air dans lequel on vole", "Module : Météorologie · Phase 3"],
            "La météo, c'est d'abord comprendre l'air dans lequel on vole. Voyons la structure de l'atmosphère, la pression, la température, et d'où vient le vent.",
        ),
        diapo(
            "L'atmosphère",
            &["Un mélange de gaz, surtout azote et oxygène", "Elle s'étage ; on vole dans la couche basse, la troposphère", "C'est là que se joue presque toute la météo"],
            "L'atmosphère est un mélange de gaz, surtout d'azote et d'oxygène, retenu par la gravité. Elle s'étage en couches. On vole dans la plus basse, la troposphère, celle où se concentrent la vapeur d'eau, les nuages et presque tous les phénomènes météo.",
        ),
        diapo(
            "Température, pression, densité",
            &["En montant : la pression baisse, la température baisse, l'air se raréfie", "Ces trois grandeurs sont liées", "Un air chaud et humide est moins dense : l'avion vole « moins bien »"],
            "Trois grandeurs décrivent l'air : la pression, la température et la densité. En montant, la pression diminue, la température baisse en général, et l'air se raréfie. Ces grandeurs sont liées. Retiens surtout qu'un air chaud, peu dense, ou humide, dégrade les performances de l'avion, au décollage comme en montée.",
        ),
        diapo(
            "L'atmosphère type (ISA)",
            &["Une atmosphère de référence pour comparer et calculer", "Au niveau de la mer : 1013 hPa et 15 °C", "La température baisse d'environ 2 °C par 1000 ft"],
            "Pour comparer et calculer, on a défini une atmosphère de référence, l'atmosphère type, ou ISA. Au niveau de la mer, elle pose mille treize hectopascals et quinze degrés. Et la température y baisse d'environ deux degrés tous les mille pieds. L'atmosphère réelle s'en écarte, mais cette référence sert de base aux performances et à l'altimétrie.",
        ),
        diapo(
            "La pression et les isobares",
            &["La pression varie dans l'espace et dans le temps", "On relie les points de même pression : les isobares", "Dépressions (basses pressions) et anticyclones (hautes pressions)"],
            "La pression varie d'un endroit à l'autre et au fil du temps. Sur les cartes, on relie les points de même pression par des lignes, les isobares. Là où la pression est basse, c'est une dépression, souvent synonyme de mauvais temps ; là où elle est haute, un anticyclone, souvent plus calme.",
        ),
        diapo(
            "D'où vient le vent",
            &["L'air se déplace des hautes vers les basses pressions", "Isobares serrées = fort gradient = vent fort", "Le vent tourne autour des dépressions et des anticyclones"],
            "Le vent naît des différences de pression : l'air tend à aller des hautes vers les basses pressions. Plus les isobares sont serrées, plus le gradient est fort, plus le vent est fort. Du fait de la rotation de la Terre, le vent ne va pas tout droit : il tourne autour des dépressions et des anticyclones.",
        ),
        diapo(
            "Le vent de surface",
            &["Près du sol, le frottement ralentit et tourne le vent", "Le vent du sol diffère de celui en altitude", "Il peut être turbulent et variable (rafales)"],
            "Près du sol, le frottement ralentit le vent et modifie sa direction par rapport à celui d'altitude. Le vent de surface est souvent plus faible, mais aussi plus turbulent et variable, avec des rafales. On en tient compte au décollage et à l'atterrissage, et on le donne en direction et en force, par exemple à l'ATIS.",
        ),
        diapo(
            "À retenir",
            &["On vole dans la troposphère ; air chaud/humide = moins dense", "ISA : 1013 hPa, 15 °C, −2 °C/1000 ft", "Le vent va des hautes vers les basses pressions (isobares serrées = fort)", "Passe le quiz, puis lis une carte de pression"],
            "À retenir : on vole dans la troposphère, et un air chaud ou humide, moins dense, pénalise l'avion. L'atmosphère type pose mille treize hectopascals et quinze degrés. Le vent souffle des hautes vers les basses pressions, d'autant plus fort que les isobares sont serrées. Passe le quiz, puis lis une carte de pression. Bon vol !",
        ),
    ]
}

/// « Humidité, nuages et stabilité » : condensation, stabilité, genres de nuages.
fn slides_nuages() -> Vec<Slide> {
    vec![
        diapo(
            "Humidité, nuages et stabilité",
            &["Comment se forment les nuages, et ce qu'ils annoncent", "Module : Météorologie · Phase 3"],
            "Les nuages racontent ce que fait l'atmosphère. Voyons comment la vapeur d'eau se transforme en nuage, le rôle de la stabilité de l'air, et ce que les grands types de nuages annoncent.",
        ),
        diapo(
            "L'humidité de l'air",
            &["L'air contient de la vapeur d'eau, invisible", "L'air chaud peut en contenir plus que l'air froid", "Refroidi, il atteint la saturation : la vapeur se condense"],
            "L'air contient toujours de la vapeur d'eau, invisible. Un air chaud peut en contenir beaucoup, un air froid beaucoup moins. Quand on refroidit une masse d'air humide, elle finit par atteindre la saturation : la vapeur ne peut plus rester gazeuse et se condense en fines gouttelettes.",
        ),
        diapo(
            "La formation des nuages",
            &["Un nuage, ce sont des gouttelettes (ou des cristaux) en suspension", "Il se forme quand l'air monte et se refroidit jusqu'à saturation", "La base du nuage marque le niveau de condensation"],
            "Un nuage, ce sont justement ces gouttelettes d'eau, ou des cristaux de glace en altitude, en suspension. Il se forme quand de l'air humide s'élève, se détend et se refroidit jusqu'à la saturation. Le niveau où cela se produit marque la base du nuage.",
        ),
        diapo(
            "Pourquoi l'air monte",
            &["Réchauffement du sol (convection, thermiques)", "Soulèvement par le relief", "Soulèvement à l'avant d'un front"],
            "Plusieurs causes font monter l'air. Le réchauffement du sol crée des bulles d'air chaud qui s'élèvent, la convection, à l'origine des thermiques et des cumulus. Le relief force l'air à grimper le long des pentes. Et, aux abords d'un front, une masse d'air en soulève une autre. Dans tous les cas, l'air qui monte refroidit.",
        ),
        diapo(
            "Stabilité et instabilité",
            &["Air stable : l'air qui monte redescend → couches, stratus, brume", "Air instable : l'air continue de monter → cumulus, averses, turbulence", "L'instabilité donne les gros développements verticaux"],
            "L'air peut être stable ou instable. Stable, une bulle qui s'élève tend à redescendre : on a des couches, des stratus, de la brume, un temps calme mais parfois bouché. Instable, la bulle continue de monter toute seule : on a des cumulus, des averses, de la turbulence, et, poussé à l'extrême, de gros développements verticaux.",
        ),
        diapo(
            "Les étages de nuages",
            &["Élevés (cirrus) : cristaux de glace, annoncent souvent un changement", "Moyens (alto) : voile ou bancs, temps qui se couvre", "Bas (stratus, cumulus) : plafond, averses"],
            "On classe les nuages par étage. Les nuages élevés, les cirrus, faits de cristaux de glace, annoncent souvent l'arrivée d'une perturbation. Les nuages moyens, les alto, épaississent le ciel. Les nuages bas, stratus et cumulus, donnent le plafond sous lequel on vole et, pour les cumulus actifs, des averses.",
        ),
        diapo(
            "Le nuage à surveiller : le Cb",
            &["Le cumulonimbus : un cumulus devenu énorme, jusqu'à très haut", "Orages, fortes averses, grêle, turbulence violente, givrage", "On ne le traverse pas : on le contourne largement"],
            "Un nuage demande un respect absolu : le cumulonimbus, le Cb. C'est un cumulus devenu énorme, qui monte parfois jusqu'à la tropopause. Il concentre tous les dangers : orage, fortes averses, grêle, turbulence violente, givrage, courants verticaux. On ne le traverse jamais : on le contourne largement, ou on renonce.",
        ),
        diapo(
            "À retenir",
            &["Air humide refroidi → saturation → nuage", "Air stable = couches/stratus · instable = cumulus/averses", "Cirrus annoncent · Cb = tous les dangers, à éviter", "Passe le quiz, puis observe le ciel avant de voler"],
            "À retenir : un air humide qui monte et se refroidit jusqu'à saturation donne un nuage. L'air stable fait des couches et des stratus, l'air instable des cumulus et des averses. Les cirrus annoncent un changement, et le cumulonimbus concentre tous les dangers : on l'évite. Passe le quiz, puis observe le ciel avant chaque vol. Bon vol !",
        ),
    ]
}

/// « Masses d'air, fronts et dangers » : fronts, givrage, turbulence, orage, visibilité.
fn slides_fronts() -> Vec<Slide> {
    vec![
        diapo(
            "Masses d'air, fronts et dangers",
            &["Quand deux masses d'air se rencontrent", "Module : Météorologie · Phase 3"],
            "Le temps change surtout là où des masses d'air différentes se rencontrent : les fronts. Voyons les fronts, puis les grands dangers météo pour le vol à vue.",
        ),
        diapo(
            "Les masses d'air",
            &["Une grande étendue d'air aux propriétés homogènes", "Chaude ou froide, humide ou sèche, selon son origine", "Une perturbation, c'est la rencontre de deux masses"],
            "Une masse d'air est une vaste étendue d'air aux propriétés assez homogènes, qu'elle a prises sur sa région d'origine : chaude ou froide, humide ou sèche. Quand deux masses différentes se rencontrent, elles ne se mélangent pas tout de suite : la frontière entre elles, c'est un front, au cœur des perturbations.",
        ),
        diapo(
            "Le front chaud",
            &["L'air chaud glisse doucement au-dessus de l'air froid", "Montée lente et étendue → nuages en couches, pluie continue", "Plafonds qui s'abaissent, visibilité réduite sur une large zone"],
            "Au front chaud, l'air chaud monte en pente douce au-dessus de l'air froid. Cette ascension lente et étalée forme de larges couches de nuages et une pluie continue. Le ciel se couvre longtemps à l'avance, les plafonds s'abaissent et la visibilité se réduit sur une grande étendue : un piège classique pour le vol à vue.",
        ),
        diapo(
            "Le front froid",
            &["L'air froid s'enfonce sous l'air chaud et le soulève brutalement", "Ascension vive → cumulus, cumulonimbus, averses, orages", "Passage rapide, souvent suivi d'une belle éclaircie"],
            "Au front froid, l'air froid s'avance et s'enfonce sous l'air chaud en le soulevant brutalement. Cette ascension vive engendre de gros cumulus, des cumulonimbus, des averses et des orages, souvent alignés. Le passage est plus rapide que celui du front chaud, et il est fréquemment suivi d'une belle éclaircie, mais ventée.",
        ),
        diapo(
            "Le givrage",
            &["De l'eau en surfusion gèle au contact de l'avion", "Il alourdit, déforme les profils, peut boucher le Pitot", "Risque en nuage ou pluie par températures proches de 0 °C"],
            "Le givrage se produit quand des gouttelettes d'eau encore liquides sous zéro degré, en surfusion, gèlent au contact de l'avion. La glace alourdit l'appareil, déforme les profils donc réduit la portance, et peut boucher la prise Pitot. Le risque existe en nuage ou sous la pluie, par températures proches de zéro : on quitte alors ces conditions.",
        ),
        diapo(
            "Turbulence et orage",
            &["Turbulence : thermique (convection) ou de relief (sous le vent)", "L'orage (Cb) : rafales, microrafales, grêle, foudre", "On reste loin des cumulonimbus, au sol comme en vol"],
            "La turbulence secoue l'avion : elle est thermique, due aux bulles d'air chaud, ou dynamique, liée au relief, surtout sous le vent des montagnes. L'orage, lié au cumulonimbus, ajoute rafales et microrafales très dangereuses près du sol, grêle et foudre. La règle est simple : on reste loin des cumulonimbus, à l'atterrissage comme en route.",
        ),
        diapo(
            "La visibilité réduite",
            &["Brouillard, brume, précipitations abaissent la visibilité", "Le brouillard de rayonnement se forme par nuit claire et calme", "Sous les minima VMC, le vol à vue n'est plus possible"],
            "Enfin, la visibilité peut chuter : brouillard, brume, fortes précipitations. Le brouillard de rayonnement se forme par nuit claire et calme, quand le sol se refroidit, et se dissipe en matinée. Dès que la visibilité passe sous les minima du vol à vue, on ne vole plus à vue : on reporte, on se déroute ou on se pose.",
        ),
        diapo(
            "À retenir",
            &["Front chaud : couches, pluie continue, plafonds bas", "Front froid : averses, orages, passage rapide", "Dangers : givrage, turbulence, Cb, visibilité réduite", "Passe le quiz, puis analyse une situation météo"],
            "À retenir : le front chaud donne des couches, une pluie continue et des plafonds bas ; le front froid des averses et des orages au passage rapide. Les grands dangers sont le givrage, la turbulence, le cumulonimbus et la baisse de visibilité. Passe le quiz, puis analyse une vraie situation météo. Bon vol !",
        ),
    ]
}

/// « L'information météo : METAR, TAF, TEMSI » : décoder et préparer le vol.
fn slides_meteo_info() -> Vec<Slide> {
    vec![
        diapo(
            "L'information météo",
            &["METAR, TAF, TEMSI : préparer son vol", "Module : Météorologie · Phase 3"],
            "Avant de partir, on consulte la météo aéronautique. Voyons les messages et cartes essentiels : l'observation METAR, la prévision TAF, les cartes TEMSI, et le dossier météo.",
        ),
        diapo(
            "Le METAR : l'observation",
            &["Ce qu'il fait maintenant sur un aérodrome", "Vent, visibilité, nuages, température, pression (QNH)", "Codé, mis à jour en général toutes les demi-heures"],
            "Le METAR est un message d'observation : il décrit le temps qu'il fait à l'instant sur un aérodrome. Il donne le vent, la visibilité, les phénomènes, les nuages, la température et la pression QNH. Il est codé de façon standard et mis à jour en général toutes les demi-heures ou toutes les heures.",
        ),
        diapo(
            "Lire un METAR",
            &["Vent : direction puis force (ex. 24015 = du 240° à 15 kt)", "Visibilité en mètres ; nuages en octas et hauteur", "QNH précédé de Q (ex. Q1015)"],
            "Pour lire un METAR, on prend les groupes dans l'ordre. Le vent : la direction d'où il souffle, puis la force ; par exemple deux-quatre-zéro quinze, c'est un vent du deux cent quarante degrés à quinze nœuds. Puis la visibilité en mètres, les nuages par leur quantité en octas et leur hauteur, et le QNH précédé d'un Q.",
        ),
        diapo(
            "Le TAF : la prévision",
            &["Ce qu'il va faire sur l'aérodrome, pour les heures à venir", "Même codage que le METAR, avec une période de validité", "Des évolutions annoncées (BECMG, TEMPO…)"],
            "Le TAF est une prévision d'aérodrome : il annonce le temps attendu pour les heures à venir, avec une période de validité. Il reprend le codage du METAR et signale les évolutions prévues, par exemple un changement durable ou des phénomènes temporaires. On le lit pour savoir ce qui nous attend à l'arrivée.",
        ),
        diapo(
            "Les cartes TEMSI et WINTEM",
            &["TEMSI : carte du temps significatif (fronts, nuages, dangers, zones)", "WINTEM : cartes de vent et température en altitude", "Une vue d'ensemble, utile pour la route entière"],
            "Deux cartes complètent les messages. La carte TEMSI montre le temps significatif : fronts, zones nuageuses, phénomènes dangereux, le long de la route. La carte WINTEM donne le vent et la température prévus aux différentes altitudes. Ensemble, elles offrent la vue d'ensemble que les METAR et TAF, ponctuels, ne donnent pas.",
        ),
        diapo(
            "Le dossier météo",
            &["On réunit METAR, TAF et cartes pour toute la route", "Départ, trajet, arrivée… et un terrain de dégagement", "On en tire une décision : partir, reporter, ou changer de plan"],
            "Avant un vol de navigation, on constitue un dossier météo : les METAR et TAF du départ, de l'arrivée et des terrains en route, plus les cartes TEMSI et WINTEM. On n'oublie pas un terrain de dégagement. De tout cela, on tire une décision claire : partir, reporter, ou adapter la route.",
        ),
        diapo(
            "Où trouver l'information",
            &["Sites et services officiels de météo aéronautique", "Mise à jour en vol possible (ATIS, radio, organismes)", "On vérifie l'heure du message : une météo, ça vieillit vite"],
            "On trouve ces informations auprès des services officiels de météo aéronautique, sur leurs sites dédiés, et le jeu peut s'y connecter pour des données à jour. En vol, on actualise par l'ATIS, la radio et les organismes. Et l'on regarde toujours l'heure du message : une situation météo évolue vite, une donnée ancienne peut tromper.",
        ),
        diapo(
            "À retenir",
            &["METAR : observé · TAF : prévu · TEMSI/WINTEM : vue d'ensemble", "Dossier météo complet + terrain de dégagement", "Vérifier l'heure ; décider : partir, reporter, adapter", "Passe le quiz, puis décode un vrai METAR"],
            "À retenir : le METAR observe, le TAF prévoit, les cartes TEMSI et WINTEM donnent la vue d'ensemble. On constitue un dossier météo complet, avec un dégagement, on vérifie l'heure des messages, et l'on décide : partir, reporter ou adapter. Passe le quiz, puis entraîne-toi à décoder un vrai METAR. Bon vol !",
        ),
    ]
}

// ---------------------------------------------------------------------------
// Phase 4 — Pilotage avancé (plan du Manuel du pilote).
// Contenu original, réécrit ; faits standard uniquement, rien n'est recopié.
// ---------------------------------------------------------------------------

/// « Décrochage et hypersustentation » : reconnaître, sortir, les volets.
fn slides_av_decrochage() -> Vec<Slide> {
    vec![
        diapo(
            "Décrochage et hypersustentation",
            &["Reconnaître le décrochage, en sortir, voler lentement en sécurité", "Module : Pilotage avancé · Phase 4"],
            "Nous approfondissons le décrochage : comment le reconnaître, comment en sortir sans perdre de hauteur inutilement, et comment les volets permettent de voler lentement en sécurité.",
        ),
        diapo(
            "Rappel : d'où vient le décrochage",
            &["Il survient quand on dépasse l'incidence critique", "L'air décolle de l'aile, la portance s'effondre", "C'est une affaire d'incidence, pas seulement de vitesse"],
            "Rappelons l'essentiel : le décrochage survient quand on dépasse l'incidence critique. L'air n'arrive plus à suivre le dessus de l'aile, il décolle, et la portance s'effondre. C'est bien une affaire d'incidence : on peut décrocher à n'importe quelle vitesse si l'on tire trop.",
        ),
        diapo(
            "Les signes annonciateurs",
            &["Vitesse qui baisse, commandes molles", "Souvent un avertisseur sonore, parfois un tremblement (buffeting)", "Assiette haute, nez qui a tendance à partir"],
            "Plusieurs signes annoncent le décrochage : la vitesse baisse, les commandes deviennent molles et moins efficaces. Beaucoup d'avions ont un avertisseur sonore, et l'on sent parfois un tremblement, le buffeting. L'assiette est haute et le nez devient difficile à tenir.",
        ),
        diapo(
            "En sortir",
            &["Réflexe : baisser l'incidence — rendre la main (pousser)", "Afficher la puissance pour limiter la perte de hauteur", "Garder la symétrie (bille) pour éviter le départ en vrille"],
            "La sortie est simple et doit être un réflexe : on baisse l'incidence en rendant la main, c'est-à-dire en poussant, pour recoller l'air à l'aile. On affiche la puissance pour limiter la perte de hauteur. Et l'on garde la symétrie, bille au centre, pour éviter qu'une aile ne décroche avant l'autre et parte en vrille.",
        ),
        diapo(
            "Ce qui aggrave le décrochage",
            &["Facteur de charge (virage) : la vitesse de décrochage monte", "Avion lourd, givrage, forte inclinaison", "Près du sol, il n'y a pas de marge : prudence en circuit"],
            "Plusieurs facteurs augmentent la vitesse à laquelle on décroche : le facteur de charge en virage, une masse élevée, du givrage sur l'aile, une forte inclinaison. Près du sol, en circuit ou en finale, il n'y a aucune marge de hauteur pour récupérer : c'est là qu'il faut le plus de prudence.",
        ),
        diapo(
            "Les volets (hypersustentation)",
            &["Abaissés, ils augmentent la portance à basse vitesse", "Ils abaissent la vitesse de décrochage et redressent la vue", "Au prix de plus de traînée : utile en approche"],
            "Les volets sont des dispositifs hypersustentateurs. Abaissés, ils augmentent la portance de l'aile à basse vitesse : la vitesse de décrochage diminue, et le nez plus bas améliore la vue vers l'avant. Tout cela au prix d'une traînée supplémentaire, ce qui est justement utile pour descendre en approche à vitesse réduite.",
        ),
        diapo(
            "Où trouver les vitesses",
            &["Le manuel de vol donne les vitesses de décrochage", "Lisses et volets sortis, à la masse maxi", "Les arcs de l'anémomètre les rappellent (début de l'arc)"],
            "Les vitesses de décrochage de votre avion figurent dans son manuel de vol : lisses, c'est-à-dire sans volets, et volets sortis, à la masse maximale. L'anémomètre les rappelle visuellement : le début de l'arc vert correspond au décrochage volets rentrés, le début de l'arc blanc au décrochage volets sortis.",
        ),
        diapo(
            "À retenir",
            &["Décrochage = incidence critique dépassée", "En sortir : rendre la main, puissance, bille au centre", "Volets : plus de portance, moins de vitesse de décrochage", "Passe le quiz, puis pratique décrochages et sorties en sécurité"],
            "À retenir : le décrochage, c'est l'incidence critique dépassée ; on en sort en rendant la main, puissance affichée, bille au centre. Les volets augmentent la portance et abaissent la vitesse de décrochage. Passe le quiz, puis pratique les décrochages et leurs sorties en altitude, avec un instructeur. Bon vol !",
        ),
    ]
}

/// « Puissances, régimes et performances » : Pu/Pn, 1er/2nd régime, manuel de vol.
fn slides_av_performances() -> Vec<Slide> {
    vec![
        diapo(
            "Puissances, régimes et performances",
            &["Ce que l'avion peut faire, et à quel prix", "Module : Pilotage avancé · Phase 4"],
            "Voyons maintenant les performances : la puissance dont on dispose, celle qu'il faut pour voler, les deux régimes de vol, et comment le manuel de vol chiffre tout cela.",
        ),
        diapo(
            "Puissance utile et puissance nécessaire",
            &["Puissance nécessaire : ce qu'il faut pour tenir un vol donné", "Puissance utile : ce que le moteur et l'hélice peuvent fournir", "L'écart entre les deux sert à monter ou à accélérer"],
            "Deux notions. La puissance nécessaire, c'est celle qu'il faut pour maintenir un vol donné à une vitesse donnée. La puissance utile, c'est celle que le moteur et l'hélice peuvent réellement fournir. Quand la puissance utile dépasse la nécessaire, l'excédent sert à monter ou à accélérer.",
        ),
        diapo(
            "Le premier régime",
            &["Le domaine normal, aux vitesses usuelles", "Pour aller plus vite : plus de puissance ; moins vite : moins de puissance", "Tout se comporte « normalement »"],
            "Aux vitesses usuelles, on est en premier régime, le domaine normal. Tout se comporte intuitivement : pour accélérer, on met de la puissance ; pour ralentir, on en retire. C'est là qu'on vole la plupart du temps.",
        ),
        diapo(
            "Le second régime",
            &["Aux basses vitesses, près du décrochage, cela s'inverse", "Il faut plus de puissance pour voler plus lentement", "Zone instable : vigilance en approche lente, en montée à forte pente"],
            "Mais aux très basses vitesses, près du décrochage, le comportement s'inverse : c'est le second régime. Pour voler encore plus lentement, il faut paradoxalement plus de puissance, car la traînée augmente vite. C'est une zone peu stable, à surveiller en approche très lente ou en montée à forte pente.",
        ),
        diapo(
            "Le manuel de vol",
            &["Il chiffre les performances et les limitations de VOTRE avion", "Vitesses, distances, consommations, masses, centrage", "On l'utilise avant chaque vol, pas de mémoire"],
            "Toutes ces valeurs sont propres à chaque avion et figurent dans son manuel de vol : vitesses caractéristiques, distances de décollage et d'atterrissage, consommations, masses et centrage. On s'y réfère avant chaque vol, en appliquant les corrections, plutôt que de se fier à la mémoire.",
        ),
        diapo(
            "Les performances au décollage et en montée",
            &["Distance de décollage selon masse, altitude, température, piste, vent", "Pente et vitesse de montée : marge au-dessus des obstacles", "On vérifie que la piste et la trouée suffisent"],
            "Au décollage, le manuel donne la distance nécessaire selon la masse, l'altitude, la température, l'état et la pente de la piste, et le vent. En montée, il donne la pente et la vitesse à tenir. On vérifie que la piste disponible et la trouée d'envol, dégagée des obstacles, sont suffisantes.",
        ),
        diapo(
            "Croisière et atterrissage",
            &["Croisière : vitesse, consommation, rayon d'action, autonomie", "Atterrissage : distance selon masse, altitude, vent, piste", "Toujours garder une réserve de carburant"],
            "En croisière, le manuel donne la vitesse, la consommation, donc le rayon d'action et l'autonomie : on prévoit toujours une réserve de carburant confortable. À l'atterrissage, il donne la distance nécessaire selon la masse, l'altitude, le vent et la piste. On s'assure d'une marge, sans compter sur une exécution parfaite.",
        ),
        diapo(
            "À retenir",
            &["Puissance utile − nécessaire = de quoi monter/accélérer", "1er régime : normal · 2nd régime : plus lent = plus de puissance", "Le manuel de vol chiffre tout : on l'utilise avant le vol", "Passe le quiz, puis calcule des performances réelles"],
            "À retenir : l'excédent de puissance utile sur la puissance nécessaire permet de monter et d'accélérer. En premier régime tout est normal ; en second régime, voler plus lentement demande plus de puissance. Le manuel de vol chiffre tout, et on l'utilise avant le vol. Passe le quiz, puis calcule des performances réelles. Bon vol !",
        ),
    ]
}

/// « Équilibre, stabilité et centrage » : CG, foyer, marge statique, calcul.
fn slides_av_centrage() -> Vec<Slide> {
    vec![
        diapo(
            "Équilibre, stabilité et centrage",
            &["Pourquoi le chargement change le comportement de l'avion", "Module : Pilotage avancé · Phase 4"],
            "Un avion ne vole bien que s'il est équilibré. Voyons le centre de gravité, la notion de foyer, la stabilité, et surtout le calcul de masse et centrage, à faire avant chaque vol chargé.",
        ),
        diapo(
            "Forces et moments",
            &["Une force qui s'applique loin d'un pivot crée un moment (elle fait tourner)", "L'avion est en équilibre quand forces et moments s'annulent", "Le compensateur et l'empennage ajustent cet équilibre"],
            "Une force appliquée loin d'un pivot crée un moment : elle tend à faire tourner. L'avion est en équilibre quand toutes les forces et tous les moments s'annulent. L'empennage horizontal et le compensateur servent justement à régler cet équilibre autour de l'axe de tangage.",
        ),
        diapo(
            "Le centre de gravité",
            &["C'est le point où s'applique le poids de l'avion", "Sa position dépend du chargement (passagers, bagages, carburant)", "Il se déplace pendant le vol (le carburant se consomme)"],
            "Le centre de gravité est le point où s'applique le poids de l'avion. Sa position dépend du chargement : passagers, bagages, carburant. Et il bouge pendant le vol, car le carburant se consomme. On doit donc vérifier qu'il reste dans les limites, au décollage comme à l'atterrissage.",
        ),
        diapo(
            "Le foyer et la stabilité",
            &["Le foyer est un point fixe lié à l'aile", "Centre de gravité en AVANT du foyer → avion stable (il revient seul)", "La distance entre les deux, c'est la marge statique"],
            "Il existe un point particulier lié à l'aile, le foyer. Pour que l'avion soit stable en tangage, le centre de gravité doit se trouver en avant du foyer : après une perturbation, l'avion revient seul vers son assiette. La distance entre centre de gravité et foyer, c'est la marge statique : elle mesure la stabilité.",
        ),
        diapo(
            "Trop avant, trop arrière",
            &["Centrage trop avant : avion lourd aux commandes, atterrissage difficile", "Centrage trop arrière : avion instable, décrochage/vrille plus dangereux", "On reste entre les limites avant et arrière du manuel"],
            "Un centrage trop avant rend l'avion lourd en tangage et l'atterrissage plus délicat. Un centrage trop arrière le rend instable et maniable à l'excès, avec un décrochage et une vrille bien plus dangereux et difficiles à récupérer. On reste donc impérativement entre les limites avant et arrière données par le manuel.",
        ),
        diapo(
            "Masse et centrage : le calcul",
            &["On additionne les masses et leurs moments (masse × bras de levier)", "On en déduit la masse totale et la position du centre de gravité", "On vérifie : sous la masse maxi ET dans les limites de centrage"],
            "Avant un vol chargé, on fait le calcul de masse et centrage. Pour chaque élément, avion à vide, occupants, bagages, carburant, on prend sa masse et son bras de levier, et on calcule son moment. En additionnant, on obtient la masse totale et la position du centre de gravité. On vérifie deux choses : rester sous la masse maximale, et dans les limites de centrage.",
        ),
        diapo(
            "À retenir",
            &["Centre de gravité en avant du foyer = stabilité (marge statique)", "Trop avant = lourd ; trop arrière = dangereux", "Calcul masse et centrage avant chaque vol chargé", "Passe le quiz, puis fais un vrai calcul de centrage"],
            "À retenir : l'avion est stable quand le centre de gravité est en avant du foyer, ce qui définit la marge statique. Un centrage trop avant alourdit, trop arrière rend dangereux. On fait le calcul de masse et centrage avant chaque vol chargé. Passe le quiz, puis réalise un vrai calcul de centrage. Bon vol !",
        ),
    ]
}

/// « Vol moteur réduit et prises de terrain » : plané, PTL/PTE/PTU.
fn slides_av_moteur_reduit() -> Vec<Slide> {
    vec![
        diapo(
            "Vol moteur réduit et prises de terrain",
            &["Rejoindre la piste sans compter sur le moteur", "Module : Pilotage avancé · Phase 4"],
            "Savoir rejoindre la piste moteur réduit, c'est la base de la gestion d'une panne. Voyons l'angle de plané, comment on le visualise, et les prises de terrain moteur réduit.",
        ),
        diapo(
            "L'angle de plané",
            &["Moteur réduit, l'avion descend selon un angle assez constant", "À la vitesse de finesse max, il va le plus loin", "Cet angle dépend peu de la masse, mais beaucoup du vent"],
            "Moteur réduit, l'avion descend selon un angle de plané assez constant pour une vitesse donnée. À la vitesse de finesse maximale, il parcourt la plus grande distance pour la hauteur perdue. Cet angle dépend peu de la masse, mais le vent le modifie fortement par rapport au sol.",
        ),
        diapo(
            "Visualiser le point d'aboutissement",
            &["Le point qui reste fixe dans le pare-brise = là où l'on va arriver", "Il « monte » → on est trop court ; il « descend » → trop long", "On ajuste la trajectoire pour poser ce point sur l'objectif"],
            "On visualise le point d'aboutissement : dans le pare-brise, le point qui ne bouge pas, ni ne monte ni ne descend, est celui où l'on arrivera en planant. S'il monte, on sera trop court ; s'il descend, trop long. On ajuste la trajectoire pour amener ce point sur l'objectif choisi.",
        ),
        diapo(
            "Gérer la hauteur restante",
            &["Trop haut : on augmente la traînée (volets, glissade, S)", "Trop bas : on tend le plan, on vise plus court", "On garde toujours la vitesse de plané, pas question de décrocher"],
            "Si l'on arrive trop haut, on augmente la traînée pour descendre plus vite : volets, glissade, ou trajectoire en S. Si l'on est trop bas, on tend le plan et on vise un point plus proche. Dans tous les cas, on tient la vitesse de plané : il ne faut jamais décrocher en cherchant à allonger.",
        ),
        diapo(
            "Les prises de terrain",
            &["Des trajectoires types pour arriver bien placé sans moteur", "En « L », en encadrement, en « U » (PTL, PTE, PTU)", "Repères de hauteur et de position à des points clés"],
            "Pour arriver bien placé sans moteur, on utilise des prises de terrain : des trajectoires types. La prise en L, la prise en encadrement, la prise en U, qu'on abrège PTL, PTE, PTU. Chacune fixe des repères de hauteur et de position à des points clés, pour gérer la descente jusqu'au seuil.",
        ),
        diapo(
            "Le circuit à basse hauteur",
            &["Un circuit resserré, à hauteur réduite", "Utile pour s'entraîner et pour les atterrissages de précaution", "Tout va plus vite : on anticipe davantage"],
            "On s'entraîne aussi au circuit de piste à basse hauteur : un circuit plus resserré et plus bas que le circuit normal. Il sert aux atterrissages de précaution et à travailler la précision. Comme tout s'enchaîne plus vite et plus près du sol, on anticipe chaque action davantage.",
        ),
        diapo(
            "À retenir",
            &["Vitesse de finesse max = plané le plus long", "Point d'aboutissement : fixe = où l'on arrive ; on l'ajuste", "Trop haut : traînée (volets, glissade, S) ; jamais décrocher", "Passe le quiz, puis travaille des prises de terrain moteur réduit"],
            "À retenir : la vitesse de finesse maximale donne le plané le plus long. Le point d'aboutissement, celui qui reste fixe, indique où l'on arrivera, et on l'ajuste. Trop haut, on augmente la traînée ; jamais on ne décroche pour allonger. Passe le quiz, puis travaille des prises de terrain moteur réduit. Bon vol !",
        ),
    ]
}

/// « Situations délicates » : virage engagé, vrille, grandes incidences, sillage.
fn slides_av_situations() -> Vec<Slide> {
    vec![
        diapo(
            "Situations délicates",
            &["Reconnaître et éviter les pièges du vol", "Module : Pilotage avancé · Phase 4"],
            "Certaines situations sont dangereuses si on les laisse s'installer. Voyons le virage engagé, la vrille, les pièges des grandes incidences, et la turbulence de sillage.",
        ),
        diapo(
            "Le virage engagé",
            &["Un virage qui s'incline et pique tout seul, de plus en plus", "La vitesse et le facteur de charge grimpent vite", "On sort en réduisant, en diminuant l'inclinaison, puis en ressource douce"],
            "Le virage engagé, c'est un virage qui s'auto-aggrave : l'inclinaison augmente, le nez pique, la vitesse et le facteur de charge grimpent. Pour en sortir, on réduit la puissance, on diminue d'abord l'inclinaison aux ailerons pour remettre les ailes vers l'horizontale, puis on redresse l'assiette par une ressource douce, sans surcharger la structure.",
        ),
        diapo(
            "La vrille",
            &["Décrochage dissymétrique : une aile décroche avant l'autre", "L'avion tombe en tournant, forte perte de hauteur", "Prévention : garder la symétrie (bille) à basse vitesse"],
            "La vrille naît d'un décrochage dissymétrique : une aile décroche avant l'autre, et l'avion part en autorotation, il tombe en tournant avec une forte perte de hauteur. La meilleure parade est la prévention : garder la symétrie, bille au centre, et de la vitesse, surtout en virage à basse hauteur.",
        ),
        diapo(
            "Sortir d'une vrille",
            &["Réduire la puissance, ailerons au neutre", "Palonnier à fond à l'opposé de la rotation, puis rendre la main", "Quand la rotation cesse, palonnier au neutre et ressource douce"],
            "La sortie d'une vrille suit un ordre précis, propre à chaque avion : réduire la puissance, mettre les ailerons au neutre, agir à fond au palonnier à l'opposé de la rotation, puis rendre la main pour réduire l'incidence. Dès que la rotation cesse, on ramène le palonnier au neutre et on redresse par une ressource douce. On l'apprend en double commande.",
        ),
        diapo(
            "Les grandes incidences près du sol",
            &["Virage serré et lent pour « rattraper » un axe : piège mortel", "Tenté par un passage bas, on tire et on décroche", "La règle : pas de virage serré à basse vitesse près du sol"],
            "Beaucoup d'accidents viennent des grandes incidences près du sol : un virage serré et lent pour rattraper l'axe en finale, ou un passage bas où l'on tire pour éviter un obstacle. On approche alors du décrochage sans marge de hauteur. La règle est absolue : pas de virage serré à basse vitesse près du sol, et on remet les gaz plutôt que de forcer.",
        ),
        diapo(
            "La turbulence de sillage",
            &["Tout avion laisse des tourbillons derrière lui", "D'autant plus forts qu'il est lourd, lent, en configuration lisse", "Derrière un gros : attendre, et rester au-dessus de sa trajectoire"],
            "Enfin, la turbulence de sillage : chaque avion laisse derrière lui des tourbillons de bout d'aile, d'autant plus forts qu'il est lourd, lent et lisse. Derrière un gros avion, au décollage comme à l'atterrissage, ils peuvent retourner un avion léger. On respecte un délai d'attente, et l'on reste au-dessus de la trajectoire du gros, en se posant plus loin ou en décollant avant son point de rotation.",
        ),
        diapo(
            "À retenir",
            &["Virage engagé : réduire, dégauchir, ressource douce", "Vrille : prévention par la symétrie ; sortie ordonnée, apprise en double", "Jamais de virage serré lent près du sol · sillage : attendre, rester au-dessus", "Passe le quiz, puis travaille ces situations avec un instructeur"],
            "À retenir : le virage engagé se sort en réduisant, en remettant les ailes à plat, puis par une ressource douce. La vrille se prévient par la symétrie et se sort dans un ordre précis, appris en double commande. Jamais de virage serré et lent près du sol, et on respecte la turbulence de sillage. Passe le quiz, puis travaille ces situations avec un instructeur. Bon vol !",
        ),
    ]
}

/// « Pannes et atterrissages d'urgence » : panne moteur, atterrissage forcé.
fn slides_av_urgences() -> Vec<Slide> {
    vec![
        diapo(
            "Pannes et atterrissages d'urgence",
            &["Garder le contrôle et poser l'avion en sécurité", "Module : Pilotage avancé · Phase 4"],
            "Une panne n'est pas une fatalité si on réagit avec méthode. Voyons la panne moteur, l'atterrissage forcé, le cas particulier de la panne au décollage, et l'amerrissage.",
        ),
        diapo(
            "La panne moteur : les réflexes",
            &["1. Piloter d'abord : afficher la vitesse de plané (finesse max)", "2. Choisir un terrain · 3. Chercher la cause (checklist)", "4. Préparer l'atterrissage et alerter"],
            "Face à une panne moteur, un ordre de priorités. D'abord piloter : on affiche sans tarder la vitesse de plané, celle de finesse maximale, pour garder le plus de distance. Ensuite, choisir un terrain. Puis chercher la cause, par la check-list, car la panne est parfois récupérable. Enfin, préparer l'atterrissage et alerter.",
        ),
        diapo(
            "Choisir le terrain",
            &["Face au vent autant que possible", "Surface dégagée, plane, longue, sans obstacles", "Un champ sûr et proche vaut mieux qu'un terrain parfait et lointain"],
            "Pour choisir le terrain, on privilégie une surface dégagée, assez longue et plane, sans obstacles, et si possible face au vent pour toucher le plus lentement. On préfère un champ sûr et atteignable à coup sûr plutôt qu'un terrain idéal mais trop loin qu'on n'atteindrait pas.",
        ),
        diapo(
            "L'atterrissage forcé",
            &["On vise le tiers avant du terrain choisi (marge si trop court)", "On gère la hauteur à la traînée, vitesse de plané tenue", "Avant le contact : couper circuits/carburant, desserrer, se protéger"],
            "On exécute l'atterrissage forcé comme une prise de terrain moteur réduit : on vise le premier tiers du terrain pour garder une marge si l'on est trop court, et on gère la hauteur à la traînée en tenant la vitesse de plané. Avant le contact, on sécurise : couper le carburant et l'électricité pour limiter l'incendie, desserrer, se protéger.",
        ),
        diapo(
            "La panne au décollage",
            &["Panne juste après le décollage : surtout, ne pas vouloir faire demi-tour", "On atterrit globalement droit devant, en adaptant légèrement", "Priorité : garder la vitesse, ne jamais décrocher"],
            "Cas particulier et redouté : la panne juste après le décollage, à basse hauteur. L'erreur fatale serait de vouloir faire demi-tour vers la piste : trop bas, trop lent, c'est le décrochage et la vrille. On se pose globalement droit devant, en adaptant seulement par de légers écarts, et l'on garde avant tout la vitesse.",
        ),
        diapo(
            "L'amerrissage",
            &["Si aucune terre atteignable : se poser sur l'eau", "Face au vent ou le long de la houle, train rentré, lisse", "Évacuer vite ; gilets et équipements de survie prévus avant le vol"],
            "Si aucune terre n'est atteignable, on se pose sur l'eau, l'amerrissage. On touche à vitesse minimale, face au vent ou le long de la houle, train rentré, avion propre. Après le contact, on évacue vite, car l'avion peut couler. Les gilets et équipements de survie se préparent avant le vol, pas au moment de la panne.",
        ),
        diapo(
            "À retenir",
            &["Panne : piloter (vitesse de plané) → terrain → cause → préparer/alerter", "Atterrissage forcé : viser le tiers avant, sécuriser avant le contact", "Panne au décollage : droit devant, jamais de demi-tour", "Passe le quiz, puis répète les pannes avec un instructeur"],
            "À retenir : en panne, on pilote d'abord à la vitesse de plané, on choisit un terrain, on cherche la cause, on prépare et on alerte. L'atterrissage forcé vise le tiers avant, et l'on sécurise avant le contact. Après le décollage, on se pose droit devant, jamais de demi-tour. Passe le quiz, puis répète ces pannes avec un instructeur. Bon vol !",
        ),
    ]
}

/// « Plan de vol, détresse et alerte » : plan de vol, MAYDAY/PAN, ELT, alerte.
fn slides_av_securite() -> Vec<Slide> {
    vec![
        diapo(
            "Plan de vol, détresse et alerte",
            &["Se faire suivre, et savoir appeler à l'aide", "Module : Pilotage avancé · Phase 4"],
            "Pour terminer le pilotage avancé : comment organiser un vol pour être secouru si besoin. Le plan de vol, les messages d'urgence et de détresse, la balise, et le service d'alerte.",
        ),
        diapo(
            "Le plan de vol",
            &["Il annonce le vol aux services (route, horaires, personnes à bord)", "Obligatoire dans certains cas, utile ailleurs", "Déclenche les recherches si l'avion n'arrive pas"],
            "Le plan de vol est un message qui annonce aux services votre vol : route, horaires, type d'avion, nombre de personnes à bord, autonomie. Il est obligatoire dans certains cas, par exemple certains survols ou franchissements de frontière, et vivement conseillé ailleurs. Son intérêt : si l'avion n'arrive pas, il déclenche les recherches.",
        ),
        diapo(
            "Clôturer le plan de vol",
            &["À l'arrivée, on clôture le plan de vol", "Oublier de clôturer déclenche une alerte inutile", "On respecte aussi les délais annoncés"],
            "Déposer un plan de vol impose une discipline : à l'arrivée, il faut le clôturer. Si on oublie, les services, sans nouvelles, peuvent déclencher des recherches inutiles et coûteuses. On respecte donc les horaires annoncés et on clôture dès l'arrivée, ou on prévient en cas de retard important.",
        ),
        diapo(
            "Urgence : PAN PAN",
            &["Une difficulté sérieuse, sans danger immédiat pour la vie", "On préfixe l'appel de PAN PAN, répété trois fois", "On garde la priorité radio pour exposer la situation"],
            "Il y a deux niveaux d'appel. L'urgence concerne une difficulté sérieuse mais sans danger immédiat pour la vie : par exemple un doute sur la position, un passager malade. On l'annonce en préfixant l'appel de PAN PAN, répété trois fois. On obtient alors une priorité radio pour exposer calmement la situation et la demande.",
        ),
        diapo(
            "Détresse : MAYDAY",
            &["Un danger grave et imminent (vie menacée)", "On préfixe de MAYDAY, répété trois fois", "Qui on est, où on est, ce qui se passe, ce qu'on veut faire"],
            "La détresse, c'est le niveau maximal : un danger grave et imminent, la vie menacée, par exemple une panne moteur avant un atterrissage forcé. On préfixe l'appel de MAYDAY, répété trois fois. Le message type dit qui on est, où on est, la nature du problème, les intentions et le nombre de personnes à bord. La détresse a priorité absolue.",
        ),
        diapo(
            "Transpondeur et balise de détresse",
            &["Au transpondeur, on affiche 7700 (détresse)", "La balise de détresse (ELT) émet pour être localisé", "Si elle se déclenche par erreur, on prévient : pas de fausse alerte"],
            "Pour se faire localiser, on affiche au transpondeur le code de détresse, sept sept zéro zéro. L'avion emporte aussi une balise de détresse, l'ELT, qui émet un signal permettant de retrouver l'appareil, automatiquement en cas de choc. Si elle se déclenche par inadvertance, on prévient aussitôt pour éviter une fausse alerte et des recherches inutiles.",
        ),
        diapo(
            "Le service d'alerte et après",
            &["Le service d'alerte prévient et coordonne les secours", "Des signaux visuels existent pour communiquer sans radio", "L'interception : consignes à connaître (suivre, ne pas fuir)"],
            "Le service d'alerte veille sur les vols et déclenche, quand il le faut, l'intervention des secours. Sans radio, des signaux visuels normalisés permettent de communiquer avec le sol ou un autre aéronef. Enfin, en cas d'interception par un avion militaire, il existe des consignes précises : on suit les instructions, calmement, et on ne cherche jamais à fuir.",
        ),
        diapo(
            "À retenir",
            &["Plan de vol : être suivi… et le clôturer à l'arrivée", "Urgence = PAN PAN · détresse = MAYDAY (×3) · transpondeur 7700", "Balise ELT, service d'alerte, signaux, interception", "Passe le quiz, puis entraîne-toi à un message de détresse"],
            "À retenir : le plan de vol vous fait suivre, à condition de le clôturer. L'urgence s'annonce par PAN PAN, la détresse par MAYDAY, trois fois, et l'on affiche sept sept zéro zéro. La balise ELT, le service d'alerte et les signaux complètent le dispositif. Passe le quiz, puis entraîne-toi à formuler un message de détresse. Bon vol, et bonne sécurité !",
        ),
    ]
}

// ---------------------------------------------------------------------------
// Phases 5-6-7 — Cadre institutionnel, licences, facteurs humains
// (plan du Manuel du pilote). Contenu original ; faits standard uniquement.
// ---------------------------------------------------------------------------

/// Phase 5 — « Le cadre réglementaire et ses organismes » : OACI, Europe, DGAC.
fn slides_inst_cadre() -> Vec<Slide> {
    vec![
        diapo(
            "Le cadre réglementaire",
            &["Qui fait les règles, et qui veille à leur application", "Module : Réglementation · Phase 5",
            ],
            "Voler, c'est s'inscrire dans un cadre de règles communes. Voyons qui les établit, au niveau mondial, européen et national, et quels organismes veillent à la sécurité.",
        ),
        diapo(
            "L'OACI et la convention de Chicago",
            &["L'OACI : l'organisation mondiale de l'aviation civile", "Née de la convention de Chicago (1944)", "Elle fixe des normes communes à tous les États"],
            "Au sommet, l'Organisation de l'aviation civile internationale, l'OACI, née de la convention de Chicago en mille neuf cent quarante-quatre. Elle réunit les États et établit des normes communes : règles de l'air, licences, communications, cartes. C'est grâce à elle qu'un pilote retrouve les mêmes repères d'un pays à l'autre.",
        ),
        diapo(
            "Le niveau européen",
            &["L'Europe harmonise les règles de l'aviation civile", "Une agence européenne encadre la sécurité (dont les licences)", "Les règles sont les mêmes dans tous les États membres"],
            "Au niveau européen, les règles de l'aviation civile sont harmonisées, et une agence européenne de sécurité aérienne définit un cadre commun, notamment pour les licences et la navigabilité. Résultat : les mêmes règles s'appliquent dans tous les États membres, ce qui facilite les vols d'un pays à l'autre.",
        ),
        diapo(
            "Le niveau national : la DGAC",
            &["Chaque État applique et contrôle sur son territoire", "En France, la DGAC (direction générale de l'aviation civile)", "Elle gère la navigation aérienne, la surveillance et la sécurité"],
            "Chaque État applique et contrôle ces règles chez lui. En France, c'est la Direction générale de l'aviation civile, la DGAC. Elle regroupe plusieurs services : la navigation aérienne, qui rend les services de contrôle et d'information, et la sécurité de l'aviation civile, qui surveille et délivre les autorisations.",
        ),
        diapo(
            "Enquêtes et sécurité",
            &["Après un accident, une enquête de sécurité est menée", "But : comprendre et éviter que cela se reproduise (pas punir)", "En France, c'est le rôle du BEA"],
            "Quand survient un accident ou un incident grave, une enquête de sécurité est menée. Son but n'est pas de désigner un coupable, mais de comprendre ce qui s'est passé pour éviter que cela se reproduise. En France, cette mission revient au Bureau d'enquêtes et d'analyses, le BEA.",
        ),
        diapo(
            "Les textes à connaître",
            &["Règles de l'air, espaces, et documents de l'aéronautique", "La documentation d'information aéronautique (AIP, cartes, NOTAM)", "On vole à jour de l'information publiée"],
            "Le pilote s'appuie sur des textes : les règles de l'air, la réglementation des espaces, et la documentation d'information aéronautique, qui décrit les aérodromes, les espaces et les procédures, complétée par les NOTAM, avis aux navigateurs, pour les changements de dernière minute. On vole toujours à jour de l'information publiée.",
        ),
        diapo(
            "À retenir",
            &["OACI (Chicago) : normes mondiales · Europe : règles harmonisées", "DGAC : application et contrôle en France · BEA : enquêtes de sécurité", "Voler à jour de l'information aéronautique (AIP, NOTAM)", "Passe le quiz pour valider la leçon"],
            "À retenir : l'OACI, née de la convention de Chicago, pose les normes mondiales ; l'Europe les harmonise ; la DGAC les applique et les contrôle en France, et le BEA enquête sur les accidents pour la sécurité. On vole toujours à jour de l'information aéronautique. Passe le quiz pour valider la leçon. Bon vol !",
        ),
    ]
}

/// Phase 6 — « Les licences et l'aptitude médicale » : LAPL/PPL, qualifs, PART-MED.
fn slides_licences() -> Vec<Slide> {
    vec![
        diapo(
            "Les licences et l'aptitude médicale",
            &["Quel titre pour voler, et comment le garder valide", "Module : Licences · Phase 6"],
            "Pour emmener l'avion, il faut un titre, et rester apte. Voyons les licences du vol de loisir, comment on les obtient, les qualifications, et l'aptitude médicale.",
        ),
        diapo(
            "LAPL et PPL",
            &["Deux licences pour le vol de loisir en avion léger", "La LAPL : licence de pilote d'avion léger (cadre allégé)", "La PPL : licence de pilote privé (privilèges plus larges, reconnue à l'international)"],
            "Deux licences permettent de voler pour le loisir en avion léger. La LAPL, licence de pilote d'avion léger, au cadre allégé, pensée pour l'aviation légère. Et la PPL, licence de pilote privé, aux privilèges plus larges et reconnue au niveau international. L'une et l'autre permettent de voler sans être rémunéré pour cela.",
        ),
        diapo(
            "Comment on l'obtient",
            &["Une formation théorique et une formation pratique en vol", "Un examen théorique et un examen en vol (le test)", "Un minimum d'expérience avant de se présenter"],
            "On obtient sa licence au terme d'une formation théorique et d'une formation pratique en vol, dans un organisme agréé. Il faut valider un examen théorique, portant sur tout ce que nous étudions, et un examen en vol, le test, devant un examinateur. Un minimum d'expérience est exigé avant de se présenter.",
        ),
        diapo(
            "Les qualifications",
            &["La licence se complète de qualifications", "Par exemple : le vol de nuit, la montagne, le train rentrant, le variable", "Chaque extension demande une formation dédiée"],
            "La licence seule ne permet pas tout : on y ajoute des qualifications selon les besoins. Par exemple la qualification de vol de nuit, la montagne, ou la mise en œuvre d'un train rentrant ou d'une hélice à pas variable. Chaque extension s'obtient par une formation dédiée et, souvent, un contrôle.",
        ),
        diapo(
            "Garder ses privilèges",
            &["Les privilèges ne sont pas acquis une fois pour toutes", "Il faut une expérience récente (vols, parfois un vol avec instructeur)", "Sans activité suffisante, on se remet à niveau avant de repartir"],
            "Les privilèges d'une licence ne sont pas acquis définitivement : il faut une expérience récente pour les conserver, par exemple un certain nombre de vols ou d'heures sur une période donnée, parfois un vol avec un instructeur. Si l'on n'a pas assez volé, on se remet à niveau avant de reprendre seul.",
        ),
        diapo(
            "L'aptitude médicale (PART-MED)",
            &["Voler exige un certificat médical en cours de validité", "Il est délivré après un examen par un médecin agréé", "La LAPL demande un cadre médical allégé par rapport à la PPL"],
            "Enfin, voler exige d'être médicalement apte : on détient un certificat médical en cours de validité, délivré après un examen par un médecin agréé, selon la réglementation dite PART-MED. La LAPL demande un cadre médical allégé, la PPL un certificat de classe deux. On ne vole jamais si l'on se sent inapte, même avec un certificat valide.",
        ),
        diapo(
            "À retenir",
            &["LAPL (léger) et PPL (privé, internationale) pour le loisir", "Théorie + pratique, deux examens · qualifications selon les besoins", "Expérience récente + certificat médical valide pour voler", "Passe le quiz pour valider la leçon"],
            "À retenir : la LAPL et la PPL permettent de voler pour le loisir, après une formation théorique et pratique et deux examens, complétées de qualifications. On garde ses privilèges par une expérience récente, et l'on doit détenir un certificat médical valide. Passe le quiz pour valider la leçon. Bon vol !",
        ),
    ]
}

/// Phase 7 — « Physiologie du vol » : altitude, hypoxie, oreille, CO, accélérations.
fn slides_fh_physiologie() -> Vec<Slide> {
    vec![
        diapo(
            "Physiologie du vol",
            &["Comment le vol agit sur le corps du pilote", "Module : Facteurs humains · Phase 7"],
            "Le pilote fait partie de la machine. Voyons comment l'altitude, la pression et d'autres facteurs agissent sur le corps, et comment s'en protéger.",
        ),
        diapo(
            "L'altitude et l'oxygène",
            &["En montant, l'air se raréfie : moins d'oxygène disponible", "Le corps reçoit moins d'oxygène qu'il n'en faut", "L'effet grandit avec l'altitude et le temps passé"],
            "En montant, l'air se raréfie : à chaque inspiration, on reçoit moins d'oxygène. Le corps peut alors manquer d'oxygène, d'autant plus qu'on monte haut et qu'on y reste longtemps. En aviation légère on vole bas, mais il faut connaître ce risque, notamment en montagne.",
        ),
        diapo(
            "L'hypoxie",
            &["Le manque d'oxygène : l'hypoxie", "Sournoise : euphorie, jugement altéré, gestes lents, vision qui baisse", "On ne la sent pas venir : c'est là le danger"],
            "Le manque d'oxygène s'appelle l'hypoxie. Elle est sournoise : elle commence souvent par une impression de bien-être, mais le jugement se dégrade, les gestes ralentissent, la vision baisse. Le danger est qu'on ne se rend pas compte qu'on est atteint. En cas de doute en altitude, on redescend.",
        ),
        diapo(
            "L'hyperventilation",
            &["Respirer trop vite (stress) déséquilibre aussi l'organisme", "Fourmillements, vertiges, angoisse", "Remède : se calmer et ralentir sa respiration"],
            "À l'inverse, sous l'effet du stress, on peut respirer trop vite : c'est l'hyperventilation. Elle donne des fourmillements, des vertiges, une sensation d'angoisse, qui peuvent ressembler à l'hypoxie. Le remède est simple : prendre conscience du phénomène, se calmer et ralentir volontairement sa respiration.",
        ),
        diapo(
            "L'oreille et les barotraumatismes",
            &["L'oreille et les sinus contiennent de l'air", "En montée/descente, la pression change : gêne ou douleur", "On aide l'oreille à s'équilibrer ; enrhumé, on évite de voler"],
            "L'oreille moyenne et les sinus contiennent de l'air. Quand la pression change, en montée et surtout en descente, cet air doit s'équilibrer, sinon apparaît une gêne ou une douleur : ce sont les barotraumatismes. On aide l'oreille à s'équilibrer, par exemple en déglutissant. Enrhumé, quand les conduits sont bouchés, on évite de voler.",
        ),
        diapo(
            "Le monoxyde de carbone",
            &["Un gaz des gaz d'échappement : invisible, inodore, toxique", "Il peut entrer par le chauffage cabine (air réchauffé sur l'échappement)", "Maux de tête, nausées : on coupe le chauffage, on aère, on se pose"],
            "Un danger discret : le monoxyde de carbone, présent dans les gaz d'échappement. Invisible et inodore, il peut s'infiltrer dans la cabine, souvent par le chauffage, qui réchauffe l'air sur l'échappement. Maux de tête, nausées, somnolence doivent alerter : on coupe le chauffage, on ouvre l'aération, et on se pose au plus tôt.",
        ),
        diapo(
            "Les accélérations",
            &["Les manœuvres créent des facteurs de charge ressentis par le corps", "Fortes valeurs : le sang quitte la tête, la vue se voile", "En aviation légère on reste doux : pas de manœuvres brutales"],
            "Les manœuvres créent des accélérations, le facteur de charge, ressenties par le corps. À fortes valeurs, le sang a tendance à quitter la tête, la vue se voile, puis se rétrécit. En aviation légère et de loisir, on reste bien en deçà de ces limites : on évite simplement les manœuvres brutales et les forts facteurs de charge.",
        ),
        diapo(
            "À retenir",
            &["Altitude → hypoxie (sournoise) : au doute, redescendre", "Hyperventilation : se calmer, ralentir sa respiration", "Oreille/sinus : enrhumé, on ne vole pas · CO : couper le chauffage, aérer, se poser", "Passe le quiz pour valider la leçon"],
            "À retenir : l'altitude peut causer une hypoxie sournoise, et au moindre doute on redescend. L'hyperventilation se calme en ralentissant la respiration. Enrhumé, on ne vole pas, et face à un soupçon de monoxyde de carbone, on coupe le chauffage, on aère et on se pose. Passe le quiz pour valider la leçon. Bon vol !",
        ),
    ]
}

/// Phase 7 — « Perception et illusions » : vision, audition, proprioception, illusions.
fn slides_fh_perception() -> Vec<Slide> {
    vec![
        diapo(
            "Perception et illusions",
            &["Pourquoi nos sens peuvent nous tromper en vol", "Module : Facteurs humains · Phase 7"],
            "En vol, on se fie à ses sens… mais ils peuvent tromper. Voyons comment on perçoit l'environnement, les limites de chaque sens, et les illusions qui en découlent.",
        ),
        diapo(
            "Des sens complémentaires",
            &["La vue, l'ouïe, et le sens de l'équilibre et des positions", "Au sol, ils se recoupent et nous renseignent bien", "En vol, certains deviennent trompeurs : la vue reste reine"],
            "On perçoit le monde par plusieurs sens : la vue, l'ouïe, et le sens de l'équilibre et des positions du corps, la proprioception. Au sol, ils se recoupent et nous renseignent fidèlement. En vol, certains deviennent trompeurs ; c'est la vue, confirmée par les instruments, qui reste la plus fiable.",
        ),
        diapo(
            "La vision",
            &["Notre principale source d'information en vol", "Elle a ses limites : nuit, éblouissement, angles morts", "On explore activement le ciel, par petits balayages"],
            "La vision est notre principale source d'information en vol : horizon, repères, autres avions. Mais elle a ses limites : de nuit la sensibilité baisse, l'éblouissement gêne, et l'avion crée des angles morts. Pour voir et éviter, on explore activement le ciel par petits balayages successifs, plutôt que de fixer un point.",
        ),
        diapo(
            "L'équilibre peut tromper",
            &["L'oreille interne sent les accélérations, pas la vérité du vol", "Sans visibilité, elle crée de fausses sensations", "La règle : croire les instruments, pas ses sensations"],
            "Le sens de l'équilibre, dans l'oreille interne, détecte les accélérations, mais il ne sait pas ce que fait vraiment l'avion. Sans visibilité extérieure, dans les nuages par exemple, il crée de fausses sensations très convaincantes. La règle vitale : en l'absence de références, on croit les instruments, jamais ses sensations.",
        ),
        diapo(
            "Les illusions sensorielles",
            &["Une couche de nuages inclinée prise pour l'horizon", "Une piste en pente ou étroite fausse l'estimation du plan", "De nuit, peu de repères : les illusions se multiplient"],
            "De là naissent des illusions. Une couche de nuages inclinée peut être prise pour l'horizon. Une piste en pente, étroite ou large, fausse l'estimation de la hauteur et du plan d'approche. De nuit, avec peu de repères, les illusions se multiplient. Les connaître, c'est déjà s'en méfier.",
        ),
        diapo(
            "S'en protéger",
            &["Croiser ses sens avec les instruments", "Ne pas s'engager sans visibilité si l'on n'est pas qualifié/entraîné", "Au doute, instruments, assiette stable, demander de l'aide"],
            "Pour s'en protéger, on croise toujours ses sensations avec les instruments. On ne s'engage pas sans visibilité si l'on n'est ni qualifié ni entraîné pour le vol aux instruments. Et en cas de doute ou de désorientation, on se raccroche aux instruments, on tient une assiette stable, et on demande de l'aide.",
        ),
        diapo(
            "À retenir",
            &["Vue = sens le plus fiable ; on explore le ciel activement", "L'oreille interne trompe sans visibilité → croire les instruments", "Illusions (nuages, piste, nuit) : les connaître pour s'en méfier", "Passe le quiz pour valider la leçon"],
            "À retenir : la vue est le sens le plus fiable, et l'on explore le ciel activement. Sans visibilité, l'oreille interne trompe : on croit les instruments. Les illusions, liées aux nuages, à la piste ou à la nuit, se déjouent en les connaissant et en croisant ses sens. Passe le quiz pour valider la leçon. Bon vol !",
        ),
    ]
}

/// Phase 7 — « Vigilance, stress et décision » : attention, fatigue, stress, erreur.
fn slides_fh_performances() -> Vec<Slide> {
    vec![
        diapo(
            "Vigilance, stress et décision",
            &["Bien décider, gérer sa fatigue et son stress", "Module : Facteurs humains · Phase 7"],
            "Piloter, c'est surtout décider. Voyons comment fonctionne l'attention, comment la fatigue et le stress la dégradent, et comment décider et se tromper le moins possible.",
        ),
        diapo(
            "La représentation mentale",
            &["Se faire une image juste de la situation (où, quoi, ensuite)", "Position, trafic, météo, carburant, état de l'avion", "Une bonne décision repose sur une représentation à jour"],
            "Bien piloter, c'est se faire à chaque instant une image juste de la situation : où suis-je, que se passe-t-il, que va-t-il se passer ensuite. Cette représentation mentale réunit la position, le trafic, la météo, le carburant, l'état de l'avion. Une bonne décision repose toujours sur une représentation à jour ; quand on la perd, on reprend du recul.",
        ),
        diapo(
            "L'attention, ressource limitée",
            &["On ne peut pas tout surveiller à la fois", "Se fixer sur un détail fait perdre la vue d'ensemble", "On répartit : piloter d'abord, puis naviguer, puis communiquer"],
            "L'attention est une ressource limitée : on ne peut pas tout surveiller en même temps. Se focaliser sur un petit problème, une lampe, une fréquence, fait perdre la vue d'ensemble, parfois le pilotage. D'où une règle de priorité : d'abord piloter l'avion, ensuite naviguer, enfin communiquer.",
        ),
        diapo(
            "Vigilance, sommeil, fatigue",
            &["Notre corps suit un rythme (le rythme circadien)", "La fatigue dégrade l'attention, la mémoire, le jugement", "Fatigué ou mal reposé : on ne part pas, ou on écourte"],
            "Notre organisme suit un rythme sur vingt-quatre heures, le rythme circadien, avec des creux de vigilance. La fatigue, elle, dégrade l'attention, la mémoire et le jugement, souvent sans qu'on s'en aperçoive. Mal reposé, ou en petite forme, on prend une décision simple : on ne part pas, ou l'on écourte le vol.",
        ),
        diapo(
            "Le stress",
            &["Un peu de stress aide ; trop de stress paralyse", "Il monte par paliers : alerte, résistance, puis épuisement", "On le gère par la préparation et des routines connues"],
            "Le stress, à petite dose, rend plus vif ; en excès, il fige et fait rétrécir l'attention. Il évolue par étapes : une alerte, une phase de résistance où l'on tient, puis, s'il dure, l'épuisement. On le gère surtout par la préparation en amont et par des routines bien connues, qui tiennent même quand la tête s'emballe.",
        ),
        diapo(
            "L'erreur humaine",
            &["L'erreur est normale : tout le monde en fait", "On la combat par la méthode : check-lists, vérifications croisées", "On cherche à la détecter tôt, pas à se croire infaillible"],
            "L'erreur humaine est inévitable : tout le monde en commet. Plutôt que de viser l'infaillibilité, on met en place des barrières : check-lists, vérifications, collationnements, repères. L'important est de détecter l'erreur tôt et de la rattraper. Reconnaître qu'on peut se tromper est le début de la sécurité.",
        ),
        diapo(
            "Décider en sécurité",
            &["Anticiper, se garder des marges et des portes de sortie", "Savoir renoncer : reporter, se dérouter, faire demi-tour", "Une décision prudente n'est jamais une mauvaise décision"],
            "Décider en sécurité, c'est anticiper, se garder des marges, et toujours une porte de sortie : un terrain de dégagement, assez de carburant, un plan B. C'est aussi savoir renoncer : reporter un vol, se dérouter, faire demi-tour. En aviation, une décision prudente n'est jamais une mauvaise décision.",
        ),
        diapo(
            "À retenir",
            &["Garder une représentation à jour · priorité : piloter, naviguer, communiquer", "Fatigue et stress dégradent le jugement : on s'écoute", "L'erreur est normale : méthode et check-lists pour la rattraper", "Passe le quiz — et bravo, tu as parcouru tout le programme !"],
            "À retenir : on garde une représentation à jour, et l'on priorise piloter, naviguer, communiquer. La fatigue et le stress dégradent le jugement, alors on s'écoute. L'erreur est normale : la méthode et les check-lists aident à la rattraper, et savoir renoncer est une force. Passe le quiz. Et bravo : tu as parcouru tout le programme. Bon vol, et bonne sécurité !",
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
/// Illustration de la diapo, à droite du texte (masquée si la diapo n'en a pas).
#[derive(Component)]
struct PanneauAnim;
/// Étiquette (texte) posée sur l'illustration.
#[derive(Component)]
struct Etiquette;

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
    let mut slides = match lecon {
        // Leçon avec des diapos écrites à la main, sinon découpage du texte.
        Some(l) => slides_lecon(&l.code).unwrap_or_else(|| {
            let contenu = l.content.as_deref().or(l.summary.as_deref()).unwrap_or("");
            construire_slides(&l.title, pages::module_label(&l.module), contenu)
        }),
        None => construire_slides("Cours", "THÉORIE", "Choisis une leçon dans la formation pour la suivre en salle."),
    };
    // Explication longue et fluide à la place de la narration courte.
    if let Some(l) = lecon {
        for s in slides.iter_mut() {
            if let Some(e) = explications::explication(&l.code, &s.titre) {
                s.narration = e.to_string();
            }
        }
    }
    // Une image par diapo pour les leçons illustrées (les animations déjà posées restent).
    if let Some(images_lecon) = lecon.and_then(|l| illus::illustrations(&l.code)) {
        for (s, a) in slides.iter_mut().zip(images_lecon) {
            s.anim.get_or_insert(a);
        }
    }
    cours.slides = slides;
    cours.dessine = None;
    cours.etiq = None;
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

    // --- Interface : le cours sur le tableau (texte + illustration), sous-titres, aide. ---
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    // Panneau posé sur le tableau (caméra fixe, cadrée dessus) : compteur, titre,
    // puis les puces à gauche et l'illustration de la diapo à droite.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(140.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-450.0)),
                width: Val::Px(900.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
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
            r.spawn((Text::new(""), police(27.0), TextColor(Color::srgb(0.08, 0.10, 0.14)), UiTitre));
            r.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(18.0), align_items: AlignItems::FlexStart, ..default() }).with_children(|ligne| {
                ligne.spawn((
                    Text::new(""),
                    police(17.0),
                    TextColor(Color::srgb(0.16, 0.18, 0.22)),
                    Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), min_width: Val::Px(0.0), ..default() },
                    UiPuces,
                ));
                // Illustration (image redessinée), masquée si la diapo n'en a pas ;
                // ses étiquettes sont des enfants posés par-dessus.
                ligne.spawn((
                    Node {
                        width: Val::Px(IMG_W),
                        height: Val::Px(IMG_H),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(1.0)),
                        display: Display::None,
                        ..default()
                    },
                    BorderColor(Color::srgb(0.70, 0.72, 0.76)),
                    ImageNode::new(cours.board.clone()),
                    PanneauAnim,
                ));
            });
        });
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
    // Avance automatique au fil de la narration (le temps avance aussi sur la
    // dernière diapo : il règle les sous-titres phrase par phrase).
    if cours.lecture {
        cours.t += time.delta_secs();
        let fin = cours.slide().map(duree).unwrap_or(5.0);
        // Avec la voix ElevenLabs, on attend la fin de la phrase (son débit
        // n'est pas celui estimé par `duree`).
        if cours.t >= fin && cours.idx + 1 < n && !crate::voix::parle(crate::voix::Canal::Cours) {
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
    // Sous-titre : la phrase en cours de lecture, pas tout le paragraphe.
    let phrase = phrase_courante(&s.narration, cours.t);
    for mut t in q.p3().iter_mut() {
        if t.0 != phrase {
            t.0 = phrase.to_string();
        }
    }
}

/// Phrases d'une narration (coupées après « . », « ! », « ? », « : » suivi d'une majuscule).
fn phrases(n: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let mut debut = 0;
    let b: Vec<(usize, char)> = n.char_indices().collect();
    for k in 0..b.len() {
        let (i, ch) = b[k];
        if matches!(ch, '.' | '!' | '?') && b.get(k + 1).is_some_and(|(_, c)| *c == ' ') {
            let fin = i + ch.len_utf8();
            let p = n[debut..fin].trim();
            if !p.is_empty() {
                v.push(p);
            }
            debut = fin;
        }
    }
    let reste = n[debut..].trim();
    if !reste.is_empty() {
        v.push(reste);
    }
    v
}

/// Phrase prononcée `t` secondes après le début de la narration (même débit
/// que `duree` : ~0,37 s par mot).
fn phrase_courante(n: &str, t: f32) -> &str {
    let ps = phrases(n);
    let mut fin = 0.0;
    for p in &ps {
        fin += p.split_whitespace().count() as f32 * 0.37;
        if t < fin {
            return p;
        }
    }
    ps.last().copied().unwrap_or("")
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
/// Montre l'illustration de la diapo à côté du texte et la redessine : à chaque
/// image si elle est animée, une seule fois si elle est fixe.
fn maj_tableau(time: Res<Time>, mut cours: ResMut<Cours>, mut images: ResMut<Assets<Image>>, mut panneau: Query<&mut Node, With<PanneauAnim>>) {
    let anim = cours.slide().and_then(|s| s.anim);
    let affichage = if anim.is_some() { Display::Flex } else { Display::None };
    for mut n in &mut panneau {
        if n.display != affichage {
            n.display = affichage;
        }
    }
    let Some(a) = anim else { return };
    let idx = cours.idx;
    if !illus::anime(a) && cours.dessine == Some(idx) {
        return;
    }
    if let Some(img) = images.get_mut(&cours.board) {
        img.data = illus::dessiner(a, time.elapsed_secs());
    }
    cours.dessine = Some(idx);
}

/// Pose les étiquettes (texte) de l'illustration quand la diapo change.
fn maj_etiquettes(
    mut commands: Commands,
    mut cours: ResMut<Cours>,
    fonts: Res<UiFonts>,
    panneau: Query<Entity, With<PanneauAnim>>,
    anciennes: Query<Entity, With<Etiquette>>,
) {
    if cours.etiq == Some(cours.idx) {
        return;
    }
    let Ok(parent) = panneau.get_single() else { return };
    for e in &anciennes {
        commands.entity(e).despawn_recursive();
    }
    cours.etiq = Some(cours.idx);
    let Some(a) = cours.slide().and_then(|s| s.anim) else { return };
    let k = IMG_W / BW as f32;
    commands.entity(parent).with_children(|p| {
        for e in illus::etiquettes(a) {
            // Boîte transparente large (le texte ne passe pas à la ligne) qui place
            // le texte à gauche, au centre ou à droite du point.
            const L: f32 = 520.0;
            let (gauche, justif) = match e.ali {
                Ali::G => (e.p.x * k, JustifyContent::FlexStart),
                Ali::C => (e.p.x * k - L / 2.0, JustifyContent::Center),
                Ali::D => (e.p.x * k - L, JustifyContent::FlexEnd),
            };
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(gauche),
                    top: Val::Px(e.p.y * k - 9.0),
                    width: Val::Px(L),
                    justify_content: justif,
                    ..default()
                },
                Etiquette,
            ))
            .with_children(|q| {
                q.spawn((
                    Text::new(e.txt),
                    TextFont { font: fonts.ui.clone(), font_size: 11.0, ..default() },
                    TextColor(Color::srgb(e.col[0], e.col[1], e.col[2])),
                    Node { padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)), ..default() },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
                ));
            });
        }
    });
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

/// Point (x vers la droite, y vers le HAUT) tourné de `ang` (sens trigo) autour de
/// `c`, converti en coordonnées image (y vers le bas).
fn pr(c: Vec2, ang: f32, x: f32, y: f32) -> Vec2 {
    let (s, co) = ang.sin_cos();
    Vec2::new(c.x + x * co - y * s, c.y - (x * s + y * co))
}

/// Flèche de `a` vers `b` (pointe en `b`).
fn fleche(t: &mut Toile, a: Vec2, b: Vec2, ep: f32, col: [f32; 3]) {
    t.trait_(a, b, ep, col, 1.0, None);
    let d = b - a;
    let len = d.length().max(1.0);
    let u = d / len;
    let n = Vec2::new(-u.y, u.x);
    let k = 11.0_f32.min(len * 0.45);
    let base = b - u * k;
    t.trait_(b, base + n * (k * 0.6), ep, col, 1.0, None);
    t.trait_(b, base - n * (k * 0.6), ep, col, 1.0, None);
}

/// Animation « les trois axes » : trois petits avions, chacun bouge autour d'un
/// axe. Gauche : tangage (vue de côté, la profondeur se braque, le nez monte et
/// descend). Milieu : roulis (vue arrière, les ailes s'inclinent). Droite : lacet
/// (vue de dessus, la direction se braque, le nez part à gauche / à droite).
fn dessiner_axes(temps: f32) -> Vec<u8> {
    let mut t = Toile::new(BW, BH);
    t.tout([0.97, 0.98, 1.0]);
    let (w, h) = (BW as f32, BH as f32);
    let u = w * 0.075;
    let avion = [0.18, 0.20, 0.26];
    let gouv = [0.88, 0.33, 0.10];
    let mvt = [0.20, 0.45, 0.82];
    let cy = h * 0.50;

    // Séparateurs entre les trois vues.
    for x in [w / 3.0, 2.0 * w / 3.0] {
        t.trait_(Vec2::new(x, h * 0.10), Vec2::new(x, h * 0.90), 1.0, [0.75, 0.77, 0.82], 1.0, Some((6.0, 6.0)));
    }

    // --- Tangage : vue de côté, nez à droite ---
    let c1 = Vec2::new(w * 0.15, cy);
    let ph = (temps * 1.3).sin();
    let p = 0.28 * ph;
    let seg = |t: &mut Toile, c: Vec2, ang: f32, a: (f32, f32), b: (f32, f32), ep: f32, col: [f32; 3]| {
        t.trait_(pr(c, ang, a.0 * u, a.1 * u), pr(c, ang, b.0 * u, b.1 * u), ep, col, 1.0, None);
    };
    seg(&mut t, c1, p, (-1.1, 0.0), (1.3, 0.0), 5.0, avion); // fuselage
    seg(&mut t, c1, p, (-1.0, 0.0), (-1.15, 0.65), 4.0, avion); // dérive
    seg(&mut t, c1, p, (0.45, 0.06), (-0.05, 0.06), 6.0, avion); // aile (vue de côté)
    seg(&mut t, c1, p, (-1.1, 0.0), (-1.45, 0.35 * ph), 4.0, gouv); // profondeur braquée
    let x1 = c1.x + u * 1.85;
    fleche(&mut t, Vec2::new(x1, cy), Vec2::new(x1, cy - u * 0.9), 3.0, mvt);
    fleche(&mut t, Vec2::new(x1, cy), Vec2::new(x1, cy + u * 0.9), 3.0, mvt);

    // --- Roulis : vue arrière, les ailes s'inclinent ---
    let c2 = Vec2::new(w * 0.50, cy);
    let ph2 = (temps * 1.1).sin();
    let b = -0.5 * ph2;
    seg(&mut t, c2, b, (-1.35, 0.0), (1.35, 0.0), 5.0, avion); // ailes
    seg(&mut t, c2, b, (0.0, 0.0), (0.0, 0.6), 4.0, avion); // dérive
    seg(&mut t, c2, b, (-0.5, 0.0), (0.5, 0.0), 3.0, avion);
    // Ailerons braqués en sens opposés.
    // Aile qui monte : aileron vers le bas ; aile qui descend : aileron vers le haut.
    seg(&mut t, c2, b, (-1.05, 0.0), (-1.3, -0.22 * ph2), 4.0, gouv);
    seg(&mut t, c2, b, (1.05, 0.0), (1.3, 0.22 * ph2), 4.0, gouv);
    t.disque(c2, u * 0.20, avion, 1.0);
    let (xl, xr) = (c2.x - u * 1.6, c2.x + u * 1.6);
    let dy = u * 0.8 * ph2;
    fleche(&mut t, Vec2::new(xl, cy), Vec2::new(xl, cy - dy), 3.0, mvt);
    fleche(&mut t, Vec2::new(xr, cy), Vec2::new(xr, cy + dy), 3.0, mvt);

    // --- Lacet : vue de dessus, nez en haut ---
    let c3 = Vec2::new(w * 0.83, cy + u * 0.1);
    let ph3 = (temps * 1.2).sin();
    let y = -0.30 * ph3;
    seg(&mut t, c3, y, (0.0, -1.15), (0.0, 1.25), 5.0, avion); // fuselage
    seg(&mut t, c3, y, (-1.25, 0.3), (1.25, 0.3), 6.0, avion); // ailes
    seg(&mut t, c3, y, (-0.5, -0.95), (0.5, -0.95), 4.0, avion); // empennage
    seg(&mut t, c3, y, (0.0, -1.15), (0.35 * ph3, -1.5), 4.0, gouv); // direction braquée
    let yn = c3.y - u * 1.75;
    fleche(&mut t, Vec2::new(c3.x, yn), Vec2::new(c3.x - u * 0.9, yn), 3.0, mvt);
    fleche(&mut t, Vec2::new(c3.x, yn), Vec2::new(c3.x + u * 0.9, yn), 3.0, mvt);

    t.octets()
}

/// Animation « virage » : vue arrière d'un avion qui s'incline (0° → 40°). La
/// portance (bleu) reste perpendiculaire aux ailes ; sa part verticale (vert)
/// diminue face au poids (gris) et sa part horizontale (orange) fait tourner.
fn dessiner_virage(temps: f32) -> Vec<u8> {
    let mut t = Toile::new(BW, BH);
    t.tout([0.97, 0.98, 1.0]);
    let (w, h) = (BW as f32, BH as f32);
    let c = Vec2::new(w * 0.40, h * 0.55);
    let bank = std::env::var("ACADEMIE_INCLINAISON").ok().and_then(|v| v.parse::<f32>().ok()).map(|d| d.to_radians()).unwrap_or(0.70 * (0.5 - 0.5 * (temps * 0.8).cos()));
    let ang = -bank; // aile droite qui descend : virage à droite
    let avion = [0.18, 0.20, 0.26];
    let l = h * 0.36;

    // Horizon de référence.
    t.trait_(Vec2::new(w * 0.06, c.y), Vec2::new(w * 0.94, c.y), 1.0, [0.70, 0.72, 0.78], 1.0, Some((8.0, 6.0)));

    // Composantes de la portance (rectangle en pointillés).
    let tip = pr(c, ang, 0.0, l);
    let pv = Vec2::new(c.x, tip.y);
    let ph = Vec2::new(tip.x, c.y);
    t.trait_(pv, tip, 1.2, [0.6, 0.6, 0.66], 1.0, Some((5.0, 4.0)));
    t.trait_(ph, tip, 1.2, [0.6, 0.6, 0.66], 1.0, Some((5.0, 4.0)));
    fleche(&mut t, c, pv, 4.0, [0.12, 0.62, 0.28]); // verticale : porte le poids
    if (tip.x - c.x).abs() > 6.0 {
        fleche(&mut t, c, ph, 4.0, [0.92, 0.50, 0.08]); // horizontale : fait tourner
    }
    fleche(&mut t, c, tip, 5.0, [0.18, 0.40, 0.85]); // portance totale
    fleche(&mut t, c, Vec2::new(c.x, c.y + l), 4.0, [0.45, 0.46, 0.50]); // poids

    // Avion vu de l'arrière.
    let span = w * 0.17;
    t.trait_(pr(c, ang, -span, 0.0), pr(c, ang, span, 0.0), 6.0, avion, 1.0, None);
    t.trait_(pr(c, ang, 0.0, 0.0), pr(c, ang, 0.0, h * 0.09), 5.0, avion, 1.0, None);
    t.trait_(pr(c, ang, -w * 0.06, h * 0.06), pr(c, ang, w * 0.06, h * 0.06), 4.0, avion, 1.0, None);
    t.disque(c, w * 0.018, avion, 1.0);

    // Trajectoire vue de dessus (en haut à droite) : elle se courbe avec l'inclinaison.
    let o = Vec2::new(w * 0.70, h * 0.86);
    let k = (bank / 0.70).clamp(0.0, 1.0); // 0 → 1
    // Arc de longueur fixe, rayon d'autant plus petit que l'inclinaison est forte.
    let longueur = h * 0.50;
    let mut prev = o;
    for i in 1..=24 {
        let s = longueur * i as f32 / 24.0;
        let p = if k < 0.03 {
            Vec2::new(o.x, o.y - s)
        } else {
            let r = h * 0.30 / k;
            let th = s / r;
            Vec2::new(o.x + r * (1.0 - th.cos()), o.y - r * th.sin())
        };
        t.trait_(prev, p, 2.5, [0.18, 0.40, 0.85], 1.0, Some((7.0, 5.0)));
        prev = p;
    }
    t.disque(o, 5.0, avion, 1.0);

    t.octets()
}

/// Animation « circuit de piste » vu de dessus : piste, circuit rectangulaire en
/// main gauche (montée, vent traversier, vent arrière, base, finale), un avion
/// rouge en fait le tour ; flèche du vent en haut à gauche.
fn dessiner_circuit(temps: f32) -> Vec<u8> {
    let mut t = Toile::new(BW, BH);
    t.tout([0.86, 0.91, 0.82]);
    let (w, h) = (BW as f32, BH as f32);
    let (rx, lx) = (w * 0.64, w * 0.30);
    let (yh, yb) = (h * 0.13, h * 0.87);

    // Piste (atterrissage vers le haut, face au vent) et son axe.
    let (rh, rb, rw) = (h * 0.30, h * 0.72, w * 0.024);
    t.remplir(&[vec![Vec2::new(rx - rw, rb), Vec2::new(rx + rw, rb), Vec2::new(rx + rw, rh), Vec2::new(rx - rw, rh)]], [0.30, 0.31, 0.34], 1.0);
    t.trait_(Vec2::new(rx, rb - 8.0), Vec2::new(rx, rh + 8.0), 1.6, [0.96, 0.96, 0.96], 1.0, Some((10.0, 9.0)));
    t.trait_(Vec2::new(rx - rw, rb - 4.0), Vec2::new(rx + rw, rb - 4.0), 2.0, [0.96, 0.96, 0.96], 1.0, None); // seuil

    // Circuit (rectangle) parcouru : finale/montée → vent traversier → vent arrière → base.
    let wp = [Vec2::new(rx, yb), Vec2::new(rx, yh), Vec2::new(lx, yh), Vec2::new(lx, yb), Vec2::new(rx, yb)];
    for s in wp.windows(2) {
        t.trait_(s[0], s[1], 2.2, [0.25, 0.42, 0.78], 1.0, Some((11.0, 8.0)));
    }
    // Petites flèches de sens au milieu de chaque branche.
    for s in wp.windows(2) {
        let m = (s[0] + s[1]) * 0.5;
        let d = (s[1] - s[0]).normalize_or_zero();
        fleche(&mut t, m - d * 14.0, m + d * 14.0, 2.5, [0.25, 0.42, 0.78]);
    }

    // Vent : il souffle du haut (on atterrit face à lui).
    fleche(&mut t, Vec2::new(w * 0.10, h * 0.12), Vec2::new(w * 0.10, h * 0.32), 3.0, [0.40, 0.40, 0.46]);
    t.cercle(Vec2::new(w * 0.10, h * 0.12), 6.0, 2.0, [0.40, 0.40, 0.46], 1.0, false);

    // Avion : avance à vitesse constante le long du circuit.
    let mut total = 0.0;
    for s in wp.windows(2) {
        total += (s[1] - s[0]).length();
    }
    let mut d = std::env::var("ACADEMIE_CIRCUIT").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or((temps / 14.0).fract()) * total;
    let (mut pos, mut cap) = (wp[0], Vec2::NEG_Y);
    for s in wp.windows(2) {
        let len = (s[1] - s[0]).length();
        if d <= len {
            cap = (s[1] - s[0]).normalize_or_zero();
            pos = s[0] + cap * d;
            break;
        }
        d -= len;
    }
    let n = Vec2::new(-cap.y, cap.x);
    let z = w * 0.016;
    let (nez, queue) = (pos + cap * z * 1.6, pos - cap * z * 1.2);
    t.trait_(queue, nez, 5.0, [0.80, 0.14, 0.10], 1.0, None); // fuselage
    t.trait_(pos + n * z * 1.5, pos - n * z * 1.5, 5.0, [0.80, 0.14, 0.10], 1.0, None); // ailes
    t.trait_(queue + n * z * 0.6, queue - n * z * 0.6, 4.0, [0.80, 0.14, 0.10], 1.0, None); // empennage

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
    fn explications_sur_de_vraies_diapos() {
        let toutes = explications::toutes();
        // Chaque leçon écrite à la main a ses explications, sur chaque diapo.
        for code in ["aero-portance", "comm-radio", "nav-cartes", "meteo-info", "av-securite", "fh-performances"] {
            let n = slides_lecon(code).map_or(0, |s| s.len());
            assert_eq!(toutes.iter().filter(|(c, _, _)| *c == code).count(), n, "{code} : diapos sans explication");
        }
        for (code, titre, texte) in toutes {
            let s = slides_lecon(code).unwrap_or_else(|| panic!("leçon inconnue : {code}"));
            assert!(s.iter().any(|d| d.titre == *titre), "{code} : pas de diapo « {titre} »");
            // De vraies explications : nettement plus longues que les puces.
            assert!(texte.split_whitespace().count() >= 60, "{code} / {titre} : explication trop courte");
        }
    }

    #[test]
    fn sous_titres_phrase_par_phrase() {
        let n = "Première phrase ici. Deuxième phrase un peu plus longue ! Et la fin";
        assert_eq!(phrases(n).len(), 3);
        assert_eq!(phrase_courante(n, 0.0), "Première phrase ici.");
        assert_eq!(phrase_courante(n, 2.0), "Deuxième phrase un peu plus longue !");
        assert_eq!(phrase_courante(n, 99.0), "Et la fin");
    }

    #[test]
    fn slides_construites() {
        let s = construire_slides("Portance", "AERODYNAMIQUE", "La portance dépend de la vitesse. Au-delà de l'incidence critique, l'aile décroche.");
        // Intro + contenu + conclusion.
        assert!(s.len() >= 3);
        assert_eq!(s[0].titre, "Portance");
        assert!(duree(&s[0]) >= 4.0);
    }

    /// Toutes les leçons écrites à la main.
    const LECONS: &[&str] = &[
        "comm-radio", "aero-portance", "cell-structure", "cell-commandes", "cell-contraintes", "inst-bord", "sys-electrique", "sys-moteur",
        "pil-trajectoires", "pil-virage", "pil-effets", "pil-decollage", "pil-atterrissage", "pil-aerodrome", "pil-espace", "nav-cartes",
        "nav-principes", "nav-methodes", "nav-radio", "meteo-atmosphere", "meteo-nuages", "meteo-fronts", "meteo-info", "av-decrochage",
        "av-performances", "av-centrage", "av-moteur-reduit", "av-situations", "av-urgences", "av-securite", "inst-cadre",
        "lic-europeennes", "fh-physiologie", "fh-perception", "fh-performances",
    ];

    #[test]
    fn illustrations_une_par_diapo_et_dessinables() {
        for code in LECONS {
            let s = slides_lecon(code).unwrap_or_else(|| panic!("leçon sans diapos : {code}"));
            let Some(images) = illus::illustrations(code) else { continue };
            assert_eq!(images.len(), s.len(), "{code} : une illustration par diapo");
            for (i, a) in images.into_iter().enumerate() {
                for tm in [0.0, 1.7, 5.3] {
                    assert_eq!(illus::dessiner(a, tm).len(), (BW * BH * 4) as usize, "{code} diapo {i}");
                }
                for e in illus::etiquettes(a) {
                    assert!(!e.txt.is_empty() && e.p.x.is_finite() && e.p.y.is_finite(), "{code} diapo {i}");
                }
            }
        }
    }

    #[test]
    fn court_tronque_sur_les_caracteres() {
        assert_eq!(court("abcdef", 10), "abcdef");
        assert!(court("abcdefghijklmnop", 6).chars().count() <= 6);
    }
}
