//! Camion-citerne de l'aéroclub : quand un avion du trafic se gare sur le
//! parking, le camion quitte son dépôt, roule jusqu'à lui, fait le plein (un
//! pompiste en gilet à côté du flexible), puis rentre. L'aéroport vit au
//! rythme des vols.
//!
//! Positions dans le repère piste (along, lat), comme `circulation_aerienne`.

use bevy::prelude::*;

use crate::aerodrome::{rwy_to_ned, REVETEMENT};
use crate::aire_trafic::ModeleAire;
use crate::circulation_aerienne::{AvionIA, Phase};
use crate::world::field_elev;

/// Dépôt carburant (along, lat), derrière la rangée de places de l'aéroclub, au
/// nord-est (l'ancien dépôt à −730 tombait dans le hall de l'aérogare, recalé
/// depuis sur l'empreinte OSM).
const DEPOT: (f32, f32) = (-300.0, 645.0);
/// Places (along, lat) du véhicule incendie et de la voiture « follow-me ».
const GARAGE_POMPIERS: (f32, f32) = (-262.0, 648.0);
const GARAGE_FOLLOW_ME: (f32, f32) = (-280.0, 648.0);
/// Voie de service parallèle au parking (lat).
const VOIE: f32 = 645.0;
/// Écart (lat) entre la place de l'avion et l'arrêt du camion.
const ARRET: f32 = 14.0;
/// Vitesse de roulage (m/s) et durée du plein (s).
const VITESSE: f32 = 4.5;
const DUREE_PLEIN: f32 = 90.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Etat {
    AuDepot,
    Aller,
    Plein(f32),
    Retour,
}

#[derive(Component)]
struct Citerne {
    etat: Etat,
    route: Vec<Vec2>,
    /// Indicatif de l'avion servi, et avions arrivés qui attendent le plein.
    servi: Option<&'static str>,
    a_servir: Vec<&'static str>,
    /// Phase vue à l'image précédente (pour repérer les arrivées).
    vues: Vec<(&'static str, Phase)>,
    pos: Vec2,
    cap: f32,
}

#[derive(Component)]
struct Pompiste;

pub(crate) struct CiternePlugin;

impl Plugin for CiternePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(crate::monde::ConstruireMonde, creer).add_systems(Update, conduire);
    }
}

fn monde(p: Vec2, h: f32) -> Vec3 {
    let (n, e) = rwy_to_ned(p.x, p.y);
    Vec3::new(e, field_elev() + REVETEMENT + h, -n)
}

fn creer(mut commands: Commands) {
    let pos = Vec2::new(DEPOT.0, DEPOT.1);
    // Véhicules garés le long de la voie de service, près du dépôt : véhicule
    // incendie (prêt à sortir, face à la piste) et voiture « follow-me ».
    for (nom, (a, l), (da, dl)) in [("pompiers", GARAGE_POMPIERS, (0.0, -1.0)), ("follow_me", GARAGE_FOLLOW_ME, (0.0, -1.0))] {
        let p = Vec2::new(a, l);
        let (dn, de) = crate::aerodrome::rwy_dir_to_ned(da, dl);
        commands.spawn((
            Transform::from_translation(monde(p, 0.0)).with_rotation(Quat::from_rotation_y(-de.atan2(dn))),
            Visibility::Inherited,
            ModeleAire::avant_moins_z(nom),
            Name::new(nom),
        ));
    }
    commands
        .spawn((
            Citerne { etat: Etat::AuDepot, route: Vec::new(), servi: None, a_servir: Vec::new(), vues: Vec::new(), pos, cap: 0.0 },
            Transform::from_translation(monde(pos, 0.0)),
            Visibility::Inherited,
            Name::new("Camion-citerne"),
        ))
        .with_children(|p| {
            // Camion AVGAS 2 essieux modélisé (aire_trafic.rs, avant = −Z).
            p.spawn((Transform::default(), Visibility::Inherited, ModeleAire::avant_moins_z("citerne_avgas")));
            // Pompiste : à côté de la citerne, visible seulement pendant le plein.
            // Personnage réaliste en gilet (pilotes.rs), tourné vers le camion.
            p.spawn((
                Transform::from_xyz(-1.9, 0.0, 1.0).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
                Visibility::Hidden,
                Pompiste,
                crate::pilotes::Humain::foule(false, crate::pilotes::Tenue::GILET),
            ));
        });
}

/// Route à angles droits (voie de service, puis place) entre deux points.
fn route(depuis: Vec2, vers: Vec2) -> Vec<Vec2> {
    vec![Vec2::new(depuis.x, VOIE), Vec2::new(vers.x, VOIE), vers]
}

#[allow(clippy::type_complexity)]
fn conduire(
    time: Res<Time>,
    avions: Query<&AvionIA>,
    mut camions: Query<(&mut Citerne, &mut Transform, &Children)>,
    mut pompistes: Query<&mut Visibility, With<Pompiste>>,
) {
    let dt = time.delta_secs();
    for (mut c, mut t, enfants) in &mut camions {
        // Arrivées : un avion qui passe au parking attend le plein. Au premier
        // passage, les avions déjà garés sont pleins (sauf essai).
        let premier = c.vues.is_empty();
        let essai = std::env::var("ACADEMIE_CITERNE_ESSAI").is_ok();
        for a in &avions {
            let avant = c.vues.iter().find(|(i, _)| *i == a.indicatif).map(|(_, p)| *p);
            let arrive = a.phase == Phase::Parking && match avant {
                Some(p) => p != Phase::Parking,
                None => premier && essai,
            };
            if arrive && !c.a_servir.contains(&a.indicatif) {
                c.a_servir.push(a.indicatif);
            }
        }
        c.vues = avions.iter().map(|a| (a.indicatif, a.phase)).collect();
        // Un avion reparti n'attend plus.
        let gares: Vec<&'static str> = avions.iter().filter(|a| a.phase == Phase::Parking).map(|a| a.indicatif).collect();
        c.a_servir.retain(|i| gares.contains(i));
        // Plein interrompu si l'avion servi repart (il roule déjà).
        if matches!(c.etat, Etat::Aller | Etat::Plein(_)) && c.servi.is_some_and(|i| !gares.contains(&i)) {
            c.route = route(c.pos, Vec2::new(DEPOT.0, DEPOT.1));
            c.servi = None;
            c.etat = Etat::Retour;
            info!("camion-citerne : l'avion repart, retour au dépôt");
        }
        match c.etat {
            Etat::AuDepot => {
                let suivant = c.a_servir.first().copied();
                if let Some(a) = suivant.and_then(|i| avions.iter().find(|a| a.indicatif == i)) {
                    let place = a.place();
                    let cible = Vec2::new(place.0, place.1 + ARRET);
                    c.route = route(c.pos, cible);
                    c.servi = Some(a.indicatif);
                    c.etat = Etat::Aller;
                    info!("camion-citerne : plein de {} (place {:.0}, {:.0})", a.indicatif, place.0, place.1);
                }
            }
            Etat::Aller | Etat::Retour => {
                let Some(&but) = c.route.first() else { continue };
                let d = but - c.pos;
                let l = d.length();
                if l < 0.3 {
                    c.route.remove(0);
                    if c.route.is_empty() {
                        c.etat = match c.etat {
                            Etat::Aller => {
                                if let Some(i) = c.servi {
                                    c.a_servir.retain(|x| *x != i);
                                }
                                info!("camion-citerne : arrivé, plein en cours");
                                Etat::Plein(DUREE_PLEIN)
                            }
                            _ => Etat::AuDepot,
                        };
                    }
                } else {
                    let pas = (VITESSE * dt).min(l);
                    c.pos += d / l * pas;
                    // Cap lissé (le camion tourne, il ne pivote pas sur place).
                    let (dn, de) = crate::aerodrome::rwy_dir_to_ned(d.x, d.y);
                    let cible = de.atan2(dn);
                    let mut ecart = cible - c.cap;
                    ecart = (ecart + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    c.cap += ecart.clamp(-1.2 * dt, 1.2 * dt);
                }
            }
            Etat::Plein(reste) => {
                let r = reste - dt;
                c.etat = if r <= 0.0 {
                    c.route = route(c.pos, Vec2::new(DEPOT.0, DEPOT.1));
                    Etat::Retour
                } else {
                    Etat::Plein(r)
                };
            }
        }
        t.translation = monde(c.pos, 0.0);
        t.rotation = Quat::from_rotation_y(-c.cap);
        let pendant_plein = matches!(c.etat, Etat::Plein(_));
        for e in enfants.iter() {
            if let Ok(mut v) = pompistes.get_mut(*e) {
                v.set_if_neq(if pendant_plein { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_par_la_voie_de_service() {
        let r = route(Vec2::new(DEPOT.0, DEPOT.1), Vec2::new(-470.0, 604.0));
        assert_eq!(r.len(), 3);
        assert!((r[0].y - VOIE).abs() < 1e-3 && (r[1].y - VOIE).abs() < 1e-3);
        assert_eq!(*r.last().unwrap(), Vec2::new(-470.0, 604.0));
    }
}
