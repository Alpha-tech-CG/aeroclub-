//! Un seul Congo : les villes voisines sont chargées par proximité.
//!
//! En approchant d'une ville, son relief détaillé (avec son image satellite) et
//! ses plans d'eau sont calculés dans des fils à part et posés à leur vraie place,
//! sous une racine `VilleInvitee` placée à l'origine de la ville dans le repère
//! courant : on la voit arriver de loin, comme toute la campagne autour. Au
//! changement de repère (`monde::basculer`), cette racine devient simplement le
//! décor de la région active : rien n'est reconstruit.
//!
//! `ZonesDetail` liste les zones de relief détaillé à l'écran (région active et
//! villes voisines prêtes) : le relief lointain s'enfouit sous chacune.

use std::collections::HashMap;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::region::Region;

/// Distance (km) à laquelle une ville voisine est préparée, puis oubliée.
const PORTEE_KM: f64 = 80.0;
const OUBLI_KM: f64 = 115.0;
const MAX_INVITEES: usize = 2;
/// Tuiles de relief en calcul par ville, et posées par image.
const EN_VOL: usize = 4;
const POSES_PAR_IMAGE: usize = 2;

/// Racine du décor d'une ville voisine.
#[derive(Component)]
pub(crate) struct VilleInvitee;

struct Invitee {
    region: &'static Region,
    racine: Entity,
    file: Vec<(usize, usize, usize, usize)>,
    satellite: bool,
    taches: Vec<Task<Mesh>>,
    eau: Option<Task<Option<Mesh>>>,
    mat: Handle<crate::sol_detail::MatSol>,
    pret: bool,
}

#[derive(Resource, Default)]
pub(crate) struct Villes {
    invitees: HashMap<String, Invitee>,
    /// Préparations demandées (instant de la demande, s).
    demandes: HashMap<String, f32>,
    /// Distance (km) de chaque ville au contrôle précédent : on ne prépare que
    /// celles dont on s'approche (pas celle qu'on vient de quitter).
    dist_prec: HashMap<String, f64>,
    temps: f32,
    horloge: f32,
}

impl Villes {
    /// La ville `id` est-elle en cours de préparation (pas encore prête) ?
    pub(crate) fn en_preparation(&self, id: &str) -> bool {
        self.invitees.get(id).is_some_and(|i| !i.pret)
    }

    /// Prend la ville `id` au changement de repère : Ok(racine) si elle est prête
    /// (elle devient le décor de la région active), Err(racine à retirer) sinon.
    pub(crate) fn prendre(&mut self, id: &str) -> Result<Entity, Option<Entity>> {
        match self.invitees.remove(id) {
            Some(i) if i.pret => Ok(i.racine),
            Some(i) => Err(Some(i.racine)),
            None => Err(None),
        }
    }
}

/// Zones de relief détaillé à l'écran, (est0, nord0, est1, nord1) dans le
/// repère courant, et leurs régions.
#[derive(Resource, Default, Clone, PartialEq)]
pub(crate) struct ZonesDetail {
    pub(crate) liste: Vec<[f32; 4]>,
    pub(crate) noms: Vec<String>,
}

pub(crate) struct VillesPlugin;

impl Plugin for VillesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Villes>().init_resource::<ZonesDetail>().add_systems(Update, maj_villes);
    }
}

/// Origine de la ville `r` dans le repère courant (est, nord).
fn origine(r: &Region) -> Vec2 {
    let (n, e) = crate::region::geo_to_local(r.lat0, r.lon0);
    Vec2::new(e, n)
}

#[allow(clippy::too_many_arguments)]
fn maj_villes(
    mut commands: Commands,
    mut villes: ResMut<Villes>,
    mut zones: ResMut<ZonesDetail>,
    sols: Res<crate::sol_envoi::SolsGpu>,
    mut mats: ResMut<Assets<crate::sol_detail::MatSol>>,
    detail: Res<crate::sol_detail::Detail>,
    textures: Option<Res<crate::decor::Textures>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut eaux: ResMut<Assets<crate::eau::MatEau>>,
    cams: Query<&GlobalTransform, With<crate::camera::ChaseCam>>,
    racines: Query<&Transform, With<VilleInvitee>>,
    time: Res<Time<Real>>,
) {
    let v = &mut *villes;
    let active = crate::region::r();

    // Zones de relief détaillé à l'écran.
    let (e, n) = (crate::region::region_e(), crate::region::region_n());
    let mut nouvelles = ZonesDetail { liste: vec![[e[0], n[0], e[1], n[1]]], noms: vec![active.id.clone()] };
    for (id, inv) in &v.invitees {
        if let (true, Ok(t)) = (inv.pret, racines.get(inv.racine)) {
            let (a, b, c, d) = inv.region.etendue();
            let o = Vec2::new(t.translation.x, -t.translation.z);
            nouvelles.liste.push([a + o.x, b + o.y, c + o.x, d + o.y]);
            nouvelles.noms.push(id.clone());
        }
    }
    if *zones != nouvelles {
        *zones = nouvelles;
    }

    let Ok(cam) = cams.get_single() else { return };
    let p = cam.translation();
    let ici = crate::region::local_to_geo(-p.z, p.x);
    let dt = time.delta_secs();
    v.temps += dt;
    v.horloge += dt;

    if v.horloge >= 1.0 {
        v.horloge = 0.0;
        // Rapprochement de chaque ville depuis le contrôle précédent.
        let mut approche: HashMap<String, (f64, bool)> = HashMap::new();
        for h in crate::region::entetes() {
            let d = crate::transition::distance_km(ici, (h.lat0, h.lon0));
            let s_approche = v.dist_prec.get(&h.id).is_some_and(|p| d < p - 0.02);
            approche.insert(h.id.clone(), (d, s_approche));
            v.dist_prec.insert(h.id.clone(), d);
        }
        // Villes trop loin, qu'on s'éloigne, ou devenues la région active.
        let parties: Vec<String> = v
            .invitees
            .iter()
            .filter(|(id, _)| {
                let (d, s_approche) = approche.get(*id).copied().unwrap_or((f64::MAX, false));
                **id == active.id || d > OUBLI_KM || (!s_approche && d > 45.0)
            })
            .map(|(k, _)| k.clone())
            .collect();
        for k in parties {
            if let Some(i) = v.invitees.remove(&k) {
                commands.entity(i.racine).despawn_recursive();
            }
        }
        // Villes à préparer.
        for h in crate::region::entetes() {
            if h.id == active.id || v.invitees.contains_key(&h.id) || v.invitees.len() >= MAX_INVITEES {
                continue;
            }
            let (d, s_approche) = approche.get(&h.id).copied().unwrap_or((f64::MAX, false));
            if d > PORTEE_KM || !s_approche {
                continue;
            }
            let pret = crate::region::region_chargee(&h.id).filter(|_| sols.pret(&h.id));
            let Some(region) = pret else {
                // Lecture des fichiers et envoi du sol au GPU en arrière-plan.
                let t = v.demandes.get(&h.id).copied();
                if t.is_none_or(|t| v.temps - t > 30.0) {
                    v.demandes.insert(h.id.clone(), v.temps);
                    crate::monde::precharger(h.id.clone());
                }
                continue;
            };
            let Some(textures) = textures.as_ref() else { continue };
            let sat = sols.voir(&h.id);
            let mat = mats.add(detail.sol_nature(StandardMaterial {
                base_color: Color::WHITE,
                base_color_channel: if sat.is_some() { bevy::pbr::UvChannel::Uv0 } else { bevy::pbr::UvChannel::Uv1 },
                base_color_texture: Some(sat.as_ref().map(|s| s.0.clone()).unwrap_or_else(|| textures.grass.clone())),
                perceptual_roughness: 0.95,
                ..default()
            }));
            // Tuiles de 3 km de sa grille, les plus proches de l'avion en dernier (pop).
            let (file, eau) = crate::region::avec_region(region, || {
                let cellule = crate::world::TERRAIN_CELL;
                let (re, rn) = (crate::region::region_e(), crate::region::region_n());
                let nx = ((re[1] - re[0]) / cellule) as usize;
                let ny = ((rn[1] - rn[0]) / cellule) as usize;
                let pas = (3000.0 / cellule) as usize;
                let (an, ae) = crate::region::geo_to_local(ici.0, ici.1);
                let mut f = Vec::new();
                for j0 in (0..ny).step_by(pas) {
                    for i0 in (0..nx).step_by(pas) {
                        let (w, hh) = (pas.min(nx - i0), pas.min(ny - j0));
                        let c = Vec2::new(re[0] + (i0 as f32 + w as f32 / 2.0) * cellule, rn[0] + (j0 as f32 + hh as f32 / 2.0) * cellule);
                        f.push((c.distance(Vec2::new(ae, an)), i0, j0, w, hh));
                    }
                }
                f.sort_by(|a, b| b.0.total_cmp(&a.0));
                (f.into_iter().map(|x| (x.1, x.2, x.3, x.4)).collect::<Vec<_>>(), crate::eau::materiau_eau())
            });
            let o = origine(region);
            let racine = commands
                .spawn((
                    crate::monde::Regional,
                    crate::monde::PaysageConserve,
                    VilleInvitee,
                    Transform::from_xyz(o.x, 0.0, -o.y),
                    Visibility::default(),
                    Name::new(format!("Ville voisine : {}", region.nom)),
                ))
                .id();
            let eau_tache = AsyncComputeTaskPool::get().spawn(async move { crate::region::avec_region(region, crate::region::maillage_eau) });
            // Le matériau de l'eau est créé tout de suite (couleur de la région).
            let mat_eau = eaux.add(eau);
            commands.entity(racine).insert(MatEauVoisine(mat_eau));
            info!("ville voisine {} : préparation de {} tuiles de relief", region.nom, file.len());
            v.invitees.insert(
                h.id.clone(),
                Invitee { region, racine, file, satellite: sat.is_some(), taches: Vec::new(), eau: Some(eau_tache), mat, pret: false },
            );
        }
    }

    // Avancement : relief et eau calculés à part, posés quelques-uns par image.
    let pool = AsyncComputeTaskPool::get();
    for inv in v.invitees.values_mut() {
        if inv.pret {
            continue;
        }
        let (racine, mat) = (inv.racine, inv.mat.clone());
        let mut poses = 0;
        inv.taches.retain_mut(|t| {
            if poses >= POSES_PAR_IMAGE {
                return true;
            }
            let Some(m) = block_on(future::poll_once(t)) else { return true };
            let e = commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), Transform::default(), NotShadowCaster, Name::new("Relief voisin"))).id();
            commands.entity(racine).add_child(e);
            poses += 1;
            false
        });
        let (region, satellite) = (inv.region, inv.satellite);
        while inv.taches.len() < EN_VOL {
            let Some((i0, j0, w, h)) = inv.file.pop() else { break };
            inv.taches.push(pool.spawn(async move { crate::region::avec_region(region, || crate::world::build_terrain_tile(satellite, i0, j0, w, h)) }));
        }
        if let Some(t) = inv.eau.as_mut() {
            if let Some(m) = block_on(future::poll_once(t)) {
                inv.eau = None;
                if let Some(m) = m {
                    commands.queue(move |world: &mut World| {
                        let Some(mat) = world.get::<MatEauVoisine>(racine).map(|m| m.0.clone()) else { return };
                        let mesh = world.resource_mut::<Assets<Mesh>>().add(m);
                        let e = world.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), NotShadowCaster, Name::new("Eau voisine"))).id();
                        world.entity_mut(racine).add_child(e);
                    });
                }
            }
        }
        if inv.file.is_empty() && inv.taches.is_empty() && inv.eau.is_none() {
            inv.pret = true;
            info!("ville voisine {} prête", inv.region.nom);
        }
    }
}

/// Matériau de l'eau d'une ville voisine (posé sur sa racine).
#[derive(Component)]
pub(crate) struct MatEauVoisine(Handle<crate::eau::MatEau>);
