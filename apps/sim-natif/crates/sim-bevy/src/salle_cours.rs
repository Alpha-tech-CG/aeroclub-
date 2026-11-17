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
