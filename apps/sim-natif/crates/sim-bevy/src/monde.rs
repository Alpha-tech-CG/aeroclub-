//! Monde régional reconstruit à chaud (docs/monde-congo.md, étape M3).
//!
//! Tout ce qui dépend de la région active (relief, aérodrome, ville, arbres,
//! monuments, trafic, balisage…) est construit par le planning
//! [`ConstruireMonde`] : une fois au lancement, puis à chaque bascule de région
//! en vol. Les entités créées sont marquées [`Regional`] (les racines créées par
//! le planning le sont automatiquement ; les modules qui chargent le décor au
//! fil du vol — chunks OSM, maisons, murs, arbres, herbe, relief lointain — le
//! posent eux-mêmes). La bascule :
//!
//! 1. note la position géographique de l'avion ;
//! 2. retire toutes les entités `Regional` ;
//! 3. active la nouvelle région (nouvelle origine du repère) ;
//! 4. remet l'avion, la caméra, les nuages et la route du plan de vol dans le
//!    nouveau repère (même latitude, longitude, altitude, vitesse) ;
//! 5. réinitialise les ressources régionales (carte, réseau routier, caches de
//!    décor, sol satellite) ;
//! 6. rejoue `ConstruireMonde`.
//!
//! Un seul Congo à l'écran : le paysage n'est plus détruit au changement de
//! repère. Ce qui est purement visuel (sol, relief, forêts, arbres) reste en
//! place, simplement décalé, puis est remplacé en douceur par le paysage calculé
//! dans le nouveau repère (`PaysageConserve`, `ARetirer`).

use std::collections::{HashMap, HashSet};

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

/// Entité qui appartient à la région active (retirée à la bascule).
#[derive(Component)]
pub(crate) struct Regional;

/// Paysage qui survit au changement de repère et gère lui-même son remplacement
/// (tuiles de relief lointain, cases de forêt).
#[derive(Component)]
pub(crate) struct PaysageConserve;

/// Région dont le relief et l'eau ont été préparés à l'avance (`villes.rs`) :
/// les constructeurs ne les refont pas.
#[derive(Resource, Default)]
pub(crate) struct Prebati(pub(crate) Option<String>);

/// Planning des constructeurs du monde régional.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ConstruireMonde;

/// Bascule demandée vers la région `id` (posée par `transition.rs`).
#[derive(Resource, Default)]
pub(crate) struct BasculeDemandee(pub(crate) Option<String>);

/// Nombre de bascules faites (les caches de décor s'y comparent).
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Generation(pub(crate) u32);

/// Joue `ConstruireMonde` et marque `Regional` les racines qu'il a créées.
pub(crate) fn construire(world: &mut World) {
    let avant: HashSet<Entity> = world.iter_entities().map(|e| e.id()).collect();
    let t = std::time::Instant::now();
    if !profil(world) {
        world.run_schedule(ConstruireMonde);
    }
    let nouvelles: Vec<Entity> = world
        .iter_entities()
        .filter(|e| !avant.contains(&e.id()) && !e.contains::<Parent>())
        .map(|e| e.id())
        .collect();
    for e in &nouvelles {
        world.entity_mut(*e).insert(Regional);
    }
    info!("monde {} construit : {} entités en {:.0} ms", crate::region::r().nom, nouvelles.len(), t.elapsed().as_secs_f32() * 1000.0);
}

/// Prépare la région `id` dans un fil à part avant la bascule : lecture de ses
/// fichiers (eau, relief, routes, aérodrome) et décodage du sol satellite.
pub(crate) fn precharger(id: String) {
    std::thread::spawn(move || {
        let t = std::time::Instant::now();
        if let Some(region) = crate::region::region(&id) {
            // Routes d'abord : quand le sol est prêt, tout est prêt.
            crate::trafic::precharger_reseau(region);
            crate::region::precharger_eau(region);
            crate::ronds_points::precharger(region);
            crate::maisons::precharger_maisons(region);
            crate::decor::precharger_sol(&id);
        }
        info!("région {id} préchargée en {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
    });
}

/// Ancien décor resté visible, en attente de suppression (liste, délai en s).
#[derive(Resource, Default)]
pub(crate) struct ARetirer(Vec<Entity>, f32);

/// Temps laissé au nouveau paysage pour apparaître avant de retirer l'ancien (s).
const DELAI_RETRAIT: f32 = 6.0;
/// L'ancien paysage passe juste sous le nouveau : pas de scintillement.
const ENFOUI_ANCIEN: f32 = 6.0;

/// Temps maximal (ms) consacré par image à supprimer l'ancien décor.
const RETRAIT_MS: u128 = 2;

/// Supprime quelques entités de l'ancien décor à chaque image.
pub(crate) fn vider_retraits(world: &mut World) {
    if world.resource::<ARetirer>().0.is_empty() {
        return;
    }
    let dt = world.resource::<Time<Real>>().delta_secs();
    {
        let mut a = world.resource_mut::<ARetirer>();
        if a.1 > 0.0 {
            a.1 -= dt;
            return;
        }
    }
    let t = std::time::Instant::now();
    let mut n = 0;
    while n < 5 || t.elapsed().as_millis() < RETRAIT_MS {
        let Some(e) = world.resource_mut::<ARetirer>().0.pop() else { break };
        if let Ok(em) = world.get_entity_mut(e) {
            em.despawn_recursive();
        }
        n += 1;
    }
}

/// Matériaux (donc textures) et maillages de l'ancien décor : gardés vivants par
/// de vraies copies de leurs poignées, puis lâchés quelques-uns par image (les
/// libérer d'un coup gelait le rendu ~150 ms).
#[derive(Resource, Default)]
pub(crate) struct ALiberer {
    materiaux: Vec<Handle<StandardMaterial>>,
    sols: Vec<Handle<crate::sol_detail::MatSol>>,
    maillages: Vec<Handle<Mesh>>,
}

impl ALiberer {
    /// Retient ce qu'utilisent les entités à l'écran avant la bascule.
    fn retenir(world: &mut World) {
        let mut vus_m = HashSet::new();
        let materiaux: Vec<_> = world.query::<&MeshMaterial3d<StandardMaterial>>().iter(world).filter(|m| vus_m.insert(m.0.id())).map(|m| m.0.clone()).collect();
        let mut vus_s = HashSet::new();
        let sols: Vec<_> = world.query::<&MeshMaterial3d<crate::sol_detail::MatSol>>().iter(world).filter(|m| vus_s.insert(m.0.id())).map(|m| m.0.clone()).collect();
        let mut vus_g = HashSet::new();
        let maillages: Vec<_> = world.query::<&Mesh3d>().iter(world).filter(|m| vus_g.insert(m.0.id())).map(|m| m.0.clone()).collect();
        let mut a = world.resource_mut::<ALiberer>();
        a.materiaux.extend(materiaux);
        a.sols.extend(sols);
        a.maillages.extend(maillages);
    }
}

/// Lâche les poignées ; au plus `max` assets réellement libérés (dernière copie).
fn lacher<A: Asset>(liste: &mut Vec<Handle<A>>, max: usize) {
    let mut n = 0;
    while n < max {
        let Some(h) = liste.pop() else { break };
        if let Handle::Strong(a) = &h {
            if std::sync::Arc::strong_count(a) == 1 {
                n += 1;
            }
        }
    }
}

pub(crate) fn liberer_assets(mut a: ResMut<ALiberer>) {
    if a.materiaux.is_empty() && a.sols.is_empty() && a.maillages.is_empty() {
        return;
    }
    let a = &mut *a;
    lacher(&mut a.materiaux, 2);
    lacher(&mut a.sols, 1);
    lacher(&mut a.maillages, 6);
}

/// Vrai si l'entité et ses enfants n'ont aucun composant de logique du jeu, et
/// si elle peut être masquée : la garder quelques images ne change rien.
fn purement_visuel(
    world: &World,
    e: Entity,
    memo: &mut HashMap<bevy::ecs::archetype::ArchetypeId, bool>,
) -> bool {
    let Ok(er) = world.get_entity(e) else { return false };
    // L'interface et les caméras (enseigne de l'aéroclub) partent tout de suite.
    if !er.contains::<Visibility>() || er.contains::<Node>() || er.contains::<Camera>() {
        return false;
    }
    fn sain(world: &World, e: Entity, memo: &mut HashMap<bevy::ecs::archetype::ArchetypeId, bool>) -> bool {
        let Ok(er) = world.get_entity(e) else { return true };
        let a = er.archetype();
        let ok = *memo.entry(a.id()).or_insert_with(|| {
            a.components().all(|c| {
                let n = world.components().get_info(c).map_or("", |i| i.name());
                !n.starts_with("sim_bevy::") || SANS_LOGIQUE.contains(&n)
            })
        });
        ok && er.get::<Children>().is_none_or(|l| l.iter().all(|&c| sain(world, c, memo)))
    }
    sain(world, e, memo)
}

/// Marqueurs du décor sans effet sur le jeu ni sur la visibilité : ces objets
/// peuvent rester quelques images, masqués, après la bascule.
const SANS_LOGIQUE: [&str; 9] = [
    "sim_bevy::villes::VilleInvitee",
    "sim_bevy::villes::MatEauVoisine",
    "sim_bevy::foret::CaseForet",
    "sim_bevy::monde::Regional",
    "sim_bevy::monde::PaysageConserve",
    "sim_bevy::decor::ArbreDecor",
    "sim_bevy::decor::ImposteursArbres",
    "sim_bevy::balisage::Feu",
    "sim_bevy::relief_lointain::TuileLointaine",
];

/// Constructeurs non indispensables à la première image : joués un par un, sur
/// les images suivant la bascule.
#[derive(Resource, Default)]
pub(crate) struct EtapesBascule {
    attente: u32,
    suivante: usize,
    actives: bool,
}

/// Joue l'étape différée suivante de la bascule.
pub(crate) fn etapes_differees(world: &mut World) {
    use bevy::ecs::system::RunSystemOnce;
    let k = {
        let mut e = world.resource_mut::<EtapesBascule>();
        if !e.actives {
            return;
        }
        if e.attente > 0 {
            e.attente -= 1;
            return;
        }
        e.attente = 3;
        e.suivante += 1;
        if e.suivante >= 2 {
            e.actives = false;
        }
        e.suivante - 1
    };
    let avant: HashSet<Entity> = world.iter_entities().map(|e| e.id()).collect();
    let _ = match k {
        0 => world.run_system_once(crate::ronds_points::setup_ronds_points),
        _ => world.run_system_once(crate::eclairage::setup_eclairage),
    };
    let nouvelles: Vec<Entity> = world.iter_entities().filter(|e| !avant.contains(&e.id()) && !e.contains::<Parent>()).map(|e| e.id()).collect();
    for e in nouvelles {
        world.entity_mut(e).insert(Regional);
    }
}

/// Au lancement : construit la région de départ.
pub(crate) fn construire_au_demarrage(world: &mut World) {
    construire(world);
}

/// Bascule vers la région demandée, sans relancer le jeu.
pub(crate) fn basculer(world: &mut World) {
    let Some(id) = world.resource_mut::<BasculeDemandee>().0.take() else { return };
    let t = std::time::Instant::now();
    // Avant de remplacer quoi que ce soit : rien ne sera libéré d'un seul coup.
    ALiberer::retenir(world);
    let ancienne = crate::region::r();
    if !crate::region::activer(&id) {
        warn!("bascule : région {id} introuvable");
        return;
    }
    let nouvelle = crate::region::r();
    // Repère : même point géographique, nouvelle origine (nord, est en m).
    let vers_nouveau = |n: f32, e: f32| -> (f32, f32) {
        let lat = ancienne.lat0 + n as f64 / 110_574.0;
        let lon = ancienne.lon0 + e as f64 / (111_320.0 * ancienne.lat0.to_radians().cos());
        crate::region::geo_to_local(lat, lon)
    };
    // 1. Avion.
    let (dn, de) = {
        let mut sim = world.resource_mut::<crate::flight::Sim>();
        let p = sim.0.state.position;
        let (n, e) = vers_nouveau(p.x, p.y);
        sim.0.state.position.x = n;
        sim.0.state.position.y = e;
        (n - p.x, e - p.y)
    };
    // Décalage du repère Bevy (x = est, z = −nord) pour ce qui suit l'avion.
    let decalage = Vec3::new(de, 0.0, -dn);
    // 2. Décor de l'ancienne région.
    let regionales: Vec<Entity> = world.query_filtered::<Entity, With<Regional>>().iter(world).collect();
    let n_retirees = regionales.len();
    let t_retrait = std::time::Instant::now();
    // Le paysage purement visuel RESTE à l'écran, décalé dans le nouveau repère.
    // Seul ce qui porte une logique de jeu part immédiatement.
    let mut memo = HashMap::new();
    let mut plus_tard = Vec::new();
    for e in regionales {
        if purement_visuel(world, e, &mut memo) {
            // Une ville préparée à l'avance garde son altitude exacte (c'est le
            // sol de demain) ; l'ancien paysage passe juste dessous.
            let enfoui = if world.entity(e).contains::<crate::villes::VilleInvitee>() { 0.0 } else { ENFOUI_ANCIEN };
            if let Some(mut t) = world.get_mut::<Transform>(e) {
                t.translation += decalage - Vec3::Y * enfoui;
            }
            if !world.entity(e).contains::<PaysageConserve>() {
                plus_tard.push(e);
            }
        } else if let Ok(em) = world.get_entity_mut(e) {
            em.despawn_recursive();
        }
    }
    debug!("retrait : {} conservés, {} ms", plus_tard.len(), t_retrait.elapsed().as_millis());
    {
        let mut a = world.resource_mut::<ARetirer>();
        a.0.extend(plus_tard);
        a.1 = DELAI_RETRAIT;
    }
    crate::sol_detail::decaler_motif(decalage);
    // 3. Caméras et nuages suivent l'avion.
    let mut q = world.query_filtered::<&mut Transform, With<crate::camera::ChaseCam>>();
    for mut t in q.iter_mut(world) {
        t.translation += decalage;
    }
    crate::meteo::decaler_nuages(world, decalage);
    world.insert_resource(crate::flight::FlightPose::default());
    // Route du plan de vol (points en m dans le repère de la région).
    if let Some(mut route) = world.get_resource_mut::<crate::plan_vol::RouteActive>() {
        for (_, p) in route.points.iter_mut() {
            let (n, e) = vers_nouveau(p[0], p[1]);
            *p = [n, e];
        }
    }
    // 4. Ressources régionales remises à neuf.
    macro_rules! neuve {
        ($($t:ty),* $(,)?) => {$(
            let r = <$t as FromWorld>::from_world(world);
            world.insert_resource(r);
        )*};
    }
    crate::decor::remplacer_sol(world);
    neuve!(crate::carte::Carte, crate::carte::ChunksActifs, crate::carte::PoiProche, crate::hd::HdSol);
    let reseau = crate::trafic::prendre_reseau(&id).unwrap_or_default();
    world.insert_resource(reseau);
    neuve!(crate::trafic::Circulation);
    neuve!(crate::murs::MursVille, crate::arbres::Arbres);
    let g = world.resource::<Generation>().0;
    world.insert_resource(Generation(g + 1));
    // La ville préparée pendant l'approche devient le décor de la région active.
    let prise = world.resource_mut::<crate::villes::Villes>().prendre(&id);
    let prebati = match prise {
        Ok(racine) => match world.get_entity_mut(racine) {
            Ok(mut em) => {
                em.remove::<(PaysageConserve, crate::villes::VilleInvitee)>();
                Some(id.clone())
            }
            Err(_) => None,
        },
        Err(Some(racine)) => {
            if let Ok(em) = world.get_entity_mut(racine) {
                em.despawn_recursive();
            }
            None
        }
        Err(None) => None,
    };
    info!("bascule : ville {}", if prebati.is_some() { "déjà prête" } else { "à construire" });
    world.insert_resource(Prebati(prebati));
    // 5. Nouveau monde (ronds-points et éclairage suivent sur les images d'après).
    world.insert_resource(EtapesBascule { attente: 2, suivante: 0, actives: true });
    construire(world);
    info!(
        "bascule {} → {} : {n_retirees} entités retirées, décalage {:.0} m N / {:.0} m E, {:.0} ms",
        ancienne.id,
        nouvelle.id,
        dn,
        de,
        t.elapsed().as_secs_f32() * 1000.0
    );
}

/// Dev : `ACADEMIE_PROFIL_MONDE=1` mesure chaque constructeur (journal) au lieu
/// de jouer le planning d'un bloc.
pub(crate) fn profil(world: &mut World) -> bool {
    use bevy::ecs::system::RunSystemOnce;
    if std::env::var("ACADEMIE_PROFIL_MONDE").is_err() {
        return false;
    }
    macro_rules! mesure {
        ($($s:path),* $(,)?) => {$(
            let t = std::time::Instant::now();
            let _ = world.run_system_once($s);
            info!("  {:<40} {:>6.0} ms", stringify!($s), t.elapsed().as_secs_f32() * 1000.0);
        )*};
    }
    mesure!(
        crate::world::setup_relief,
        crate::aerodrome::setup_aerodrome,
        crate::decor::setup_decor,
        crate::region::setup_region,
        crate::carte::placer_monuments,
        crate::maisons::charger_maisons,
        crate::trafic::setup_trafic,
        crate::pietons::setup_pietons,
        crate::eclairage::setup_eclairage,
        crate::balisage::setup_balisage,
        crate::ronds_points::setup_ronds_points,
        crate::passants::setup_passants,
    );
    true
}
