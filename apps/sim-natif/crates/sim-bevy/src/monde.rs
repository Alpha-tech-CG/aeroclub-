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
//! Pas de relance du jeu : l'avion continue de voler ; la reconstruction prend
//! une image plus longue que les autres (quelques centaines de ms à quelques s
//! selon la ville), faite loin des villes, au-dessus du relief national.

use std::collections::HashSet;

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

/// Entité qui appartient à la région active (retirée à la bascule).
#[derive(Component)]
pub(crate) struct Regional;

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
        if crate::region::region(&id).is_some() {
            crate::decor::precharger_sol(&id);
        }
        info!("région {id} préchargée en {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
    });
}

/// Au lancement : construit la région de départ.
pub(crate) fn construire_au_demarrage(world: &mut World) {
    construire(world);
}

/// Bascule vers la région demandée, sans relancer le jeu.
pub(crate) fn basculer(world: &mut World) {
    let Some(id) = world.resource_mut::<BasculeDemandee>().0.take() else { return };
    let t = std::time::Instant::now();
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
    for e in regionales {
        if let Ok(em) = world.get_entity_mut(e) {
            em.despawn_recursive();
        }
    }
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
    neuve!(
        crate::carte::Carte,
        crate::carte::ChunksActifs,
        crate::carte::PoiProche,
        crate::hd::HdSol,
        crate::trafic::Reseau,
        crate::trafic::Circulation,
        crate::murs::MursVille,
        crate::arbres::Arbres,
    );
    let g = world.resource::<Generation>().0;
    world.insert_resource(Generation(g + 1));
    // 5. Nouveau monde.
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
