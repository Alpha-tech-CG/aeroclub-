//! Piétons et véhicules de piste : foules sur les marchés (OSM,
//! `tools/marches_region.py` → `marches.json`) avec étals bâchés, passagers
//! devant l'aérogare de Maya-Maya, agents de piste en gilet orange et
//! véhicules de service sur l'aire de trafic.
//!
//! Tout est masqué au-dessus de `PLAFOND` m sol (une personne n'y fait plus
//! qu'un pixel) ; seuls les groupes à moins de `PORTEE` m de la caméra bougent.

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use serde::Deserialize;

use crate::aerodrome::aire_principale;
use crate::camera::ChaseCam;
use crate::region::geo_to_local;
use crate::world::terrain_mesh_height;

const PLAFOND: f32 = 400.0;
const PORTEE: f32 = 900.0;

/// Marchés de la région active (`marches.json`).
fn marches_json() -> &'static str {
    &crate::region::r().marches
}

#[derive(Deserialize)]
struct Marche {
    nom: String,
    est: f32,
    nord: f32,
    rayon: f32,
}

#[derive(Deserialize)]
struct FichierMarches {
    marches: Vec<Marche>,
}

/// Zone où des piétons (ou véhicules) déambulent : un disque (aéroport), ou
/// des points de trottoir le long des rues (marchés : les halles OSM couvrent
/// le marché lui-même, la foule est dans les rues autour).
#[derive(Clone)]
enum Zone {
    Disque { centre: Vec2, rayon: f32 },
    Trottoirs(std::sync::Arc<Vec<Vec2>>),
}

impl Zone {
    fn centre_rayon(&self) -> (Vec2, f32) {
        match self {
            Zone::Disque { centre, rayon } => (*centre, *rayon),
            Zone::Trottoirs(p) => {
                let c = p.iter().copied().sum::<Vec2>() / p.len().max(1) as f32;
                (c, p.iter().map(|q| q.distance(c)).fold(0.0, f32::max))
            }
        }
    }
}

/// Points de trottoir (tous les 4 m, à 3,5–6 m de l'axe, des deux côtés) sur
/// les rues à moins de `rayon` m de `centre`.
fn trottoirs(reseau: &crate::trafic::Reseau, centre: Vec2, rayon: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let mut k = 0u32;
    for v in reseau.voies.iter() {
        if !v.pts.iter().any(|p| p.distance(centre) < rayon + 200.0) {
            continue;
        }
        let mut s = 0.0;
        while s < v.longueur() {
            let (p, d) = v.point(s);
            if p.distance(centre) < rayon {
                let n = Vec2::new(-d.y, d.x);
                k = k.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let ecart = 3.5 + 2.5 * ((k >> 16) & 0xff) as f32 / 255.0;
                out.push(p + n * ecart);
                out.push(p - n * ecart);
            }
            s += 4.0;
        }
    }
    out
}

/// Groupe (un marché, les passagers, les agents…) : sa racine est masquée
/// quand il est loin de la caméra.
#[derive(Component)]
pub(crate) struct Groupe {
    centre: Vec2,
    rayon: f32,
}

#[derive(Component)]
pub(crate) struct Marcheur {
    zone: Zone,
    pos: Vec2,
    cible: Vec2,
    vitesse: f32,
    phase: f32,
    pause: f32,
}

#[derive(Component)]
pub(crate) struct RacinePietons;

struct Alea(u64);
impl Alea {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
    fn dans(&mut self, z: &Zone) -> Vec2 {
        match z {
            Zone::Disque { centre, rayon } => {
                let (r, a) = (rayon * self.f().sqrt(), self.f() * std::f32::consts::TAU);
                *centre + Vec2::new(a.cos(), a.sin()) * r
            }
            Zone::Trottoirs(p) => p[(self.f() * p.len() as f32) as usize % p.len()] + Vec2::new(self.f() - 0.5, self.f() - 0.5),
        }
    }

    /// Prochaine destination : sur un trottoir, un point pas trop loin.
    fn suivant(&mut self, z: &Zone, depuis: Vec2) -> Vec2 {
        if let Zone::Trottoirs(_) = z {
            for _ in 0..12 {
                let p = self.dans(z);
                if p.distance(depuis) < 45.0 {
                    return p;
                }
            }
        }
        self.dans(z)
    }
}

/// Position au sol (sur l'imagerie HD, comme les véhicules).
fn sol(p: Vec2) -> Vec3 {
    // Au bord des rues : au niveau du trottoir (chaussée OSM + bordure), cf. rues.rs.
    let rue = crate::rues::hauteur_chaussee(p.y, p.x) + crate::rues::TROTTOIR_HAUT;
    Vec3::new(p.x, rue.max(terrain_mesh_height(p.y, p.x) + crate::hd::dessus_hd(p.y, p.x) + 0.12), -p.y)
}

pub(crate) fn setup_pietons(
    reseau: Res<crate::trafic::Reseau>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut al = Alea(0x9E7_0A5);
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let tete = meshes.add(Sphere::new(0.12).mesh().ico(1).expect("icosphère"));
    let bassine = meshes.add(Cylinder::new(0.28, 0.14));
    let mat = |m: &mut Assets<StandardMaterial>, c: [f32; 3], r: f32| {
        m.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: r, ..default() })
    };
    // Tissus wax vifs, chemises, pantalons, peaux.
    let tissus: Vec<_> = [
        [0.85, 0.30, 0.10], [0.95, 0.75, 0.10], [0.10, 0.45, 0.75], [0.15, 0.60, 0.30], [0.75, 0.10, 0.35],
        [0.95, 0.95, 0.95], [0.55, 0.20, 0.60], [0.20, 0.25, 0.45], [0.90, 0.50, 0.65], [0.30, 0.70, 0.75],
    ]
    .into_iter()
    .map(|c| mat(&mut materials, c, 0.8))
    .collect();
    let bas: Vec<_> = [[0.12, 0.12, 0.15], [0.20, 0.22, 0.30], [0.35, 0.30, 0.22], [0.08, 0.08, 0.08]]
        .into_iter()
        .map(|c| mat(&mut materials, c, 0.9))
        .collect();
    let peaux: Vec<_> = [[0.30, 0.19, 0.12], [0.24, 0.15, 0.10], [0.38, 0.25, 0.16]]
        .into_iter()
        .map(|c| mat(&mut materials, c, 0.7))
        .collect();
    let gilet = mat(&mut materials, [1.0, 0.45, 0.05], 0.6);
    let uniforme = mat(&mut materials, [0.15, 0.20, 0.35], 0.8);
    let alu = mat(&mut materials, [0.75, 0.75, 0.78], 0.4);
    let baches: Vec<_> = [[0.15, 0.35, 0.75], [0.85, 0.20, 0.15], [0.95, 0.85, 0.20], [0.20, 0.60, 0.35], [0.92, 0.92, 0.90]]
        .into_iter()
        .map(|c| mat(&mut materials, c, 0.85))
        .collect();
    let bois = mat(&mut materials, [0.40, 0.28, 0.18], 0.9);
    let jaune = mat(&mut materials, [0.95, 0.80, 0.10], 0.5);
    let blanc = mat(&mut materials, [0.92, 0.92, 0.92], 0.5);
    let pneu = mat(&mut materials, [0.04, 0.04, 0.04], 0.9);

    let racine = commands.spawn((RacinePietons, Transform::default(), Visibility::Hidden, Name::new("Piétons"))).id();
    let b = |c: Vec3, s: Vec3| Transform::from_translation(c).with_scale(s);

    // Une personne : jambes (ou pagne long), buste, tête, éventuellement une
    // bassine sur la tête ; agents : gilet orange.
    let personne = |commands: &mut Commands, al: &mut Alea, zone: Zone, parent: Entity, agent: bool, marche: bool| {
        let pick = |al: &mut Alea, v: &Vec<Handle<StandardMaterial>>| v[(al.f() * v.len() as f32) as usize % v.len()].clone();
        let haut = if agent { gilet.clone() } else { pick(al, &tissus) };
        let robe = !agent && al.f() < 0.4;
        let jambes = if agent { uniforme.clone() } else if robe { haut.clone() } else { pick(al, &bas) };
        let peau = pick(al, &peaux);
        let taille = 0.9 + 0.2 * al.f();
        let pos = al.dans(&zone);
        let cible = al.suivant(&zone, pos);
        let e = commands
            .spawn((
                Marcheur { zone, pos, cible, vitesse: 0.9 + 0.6 * al.f(), phase: al.f() * 6.0, pause: al.f() * 4.0 },
                Transform::from_translation(sol(pos)).with_scale(Vec3::splat(taille)),
                Visibility::Inherited,
            ))
            .with_children(|p| {
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(jambes), b(Vec3::new(0.0, 0.42, 0.0), Vec3::new(if robe { 0.42 } else { 0.32 }, 0.84, 0.24)), NotShadowCaster));
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(haut), b(Vec3::new(0.0, 1.13, 0.0), Vec3::new(0.44, 0.6, 0.26)), NotShadowCaster));
                p.spawn((Mesh3d(tete.clone()), MeshMaterial3d(peau), Transform::from_xyz(0.0, 1.57, 0.0), NotShadowCaster));
                if marche && al.f() < 0.2 {
                    p.spawn((Mesh3d(bassine.clone()), MeshMaterial3d(alu.clone()), Transform::from_xyz(0.0, 1.76, 0.0), NotShadowCaster));
                }
            })
            .id();
        commands.entity(parent).add_child(e);
    };

    // --- Marchés : étals bâchés + foule. ---
    let marches: FichierMarches = serde_json::from_str(marches_json()).expect("marches.json");
    for m in &marches.marches {
        // Foule dans les rues jusqu'à 80 m autour du marché.
        let pts = trottoirs(&reseau, Vec2::new(m.est, m.nord), m.rayon + 80.0);
        if pts.len() < 10 {
            continue;
        }
        let n_pts = pts.len();
        let zone = Zone::Trottoirs(std::sync::Arc::new(pts));
        let (gc, gr) = zone.centre_rayon();
        let g = commands
            .spawn((Groupe { centre: gc, rayon: gr }, Transform::default(), Visibility::Hidden, Name::new(m.nom.clone())))
            .id();
        commands.entity(racine).add_child(g);
        // Étals bâchés au bord des rues, foule proportionnelle aux trottoirs.
        for _ in 0..(n_pts / 12).clamp(6, 80) {
            let p = al.dans(&zone);
            let h = terrain_mesh_height(p.y, p.x) + 0.7;
            let bache = baches[(al.f() * baches.len() as f32) as usize % baches.len()].clone();
            let rot = Quat::from_rotation_y(al.f() * 6.28);
            let (w, l) = (2.5 + 1.5 * al.f(), 2.5 + 2.0 * al.f());
            let e = commands
                .spawn((Transform::from_xyz(p.x, h, -p.y).with_rotation(rot), Visibility::Inherited))
                .with_children(|c| {
                    c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(bois.clone()), b(Vec3::new(0.0, 0.45, 0.0), Vec3::new(w * 0.8, 0.9, l * 0.5)), NotShadowCaster));
                    c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(bache), b(Vec3::new(0.0, 2.2, 0.0), Vec3::new(w, 0.05, l))));
                    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(bois.clone()), b(Vec3::new(sx * w * 0.45, 1.1, sz * l * 0.45), Vec3::new(0.06, 2.2, 0.06)), NotShadowCaster));
                    }
                })
                .id();
            commands.entity(g).add_child(e);
        }
        for _ in 0..(n_pts / 5).clamp(20, 220) {
            personne(&mut commands, &mut al, zone.clone(), g, false, true);
        }
    }

    // --- Aéroport : passagers devant l'aérogare, agents et véhicules sur l'aire. ---
    let (centre_aire, rayon_aire) = aire_principale();
    let aire_trafic = Zone::Disque { centre: centre_aire, rayon: rayon_aire * 0.8 };
    let (ac, ar) = aire_trafic.centre_rayon();
    let (tn, te) = geo_to_local(-4.258667, 15.2515); // aérogare (OSM)
    let terminal = Vec2::new(te, tn);
    let parvis = Zone::Disque { centre: terminal + (terminal - ac).normalize_or_zero() * 90.0, rayon: 45.0 };
    // Parking de l'aéroclub : mécaniciens et agents autour des avions école.
    let (pn, pe) = crate::aerodrome::rwy_to_ned(-545.0, 612.0);
    let parking_club = Zone::Disque { centre: Vec2::new(pe, pn), rayon: 95.0 };
    for (zone, n, agent, nom) in [
        (parvis, 60, false, "Passagers"),
        (aire_trafic.clone(), 30, true, "Agents de piste"),
        (parking_club, 8, true, "Mécaniciens de l'aéroclub"),
    ] {
        let (c, r) = zone.centre_rayon();
        let g = commands
            .spawn((Groupe { centre: c, rayon: r }, Transform::default(), Visibility::Hidden, Name::new(nom)))
            .id();
        commands.entity(racine).add_child(g);
        for _ in 0..n {
            personne(&mut commands, &mut al, zone.clone(), g, agent, false);
        }
    }
    // Véhicules de service : tracteurs à bagages, citerne, voiture « follow-me ».
    let g = commands
        .spawn((Groupe { centre: ac, rayon: ar }, Transform::default(), Visibility::Hidden, Name::new("Véhicules de piste")))
        .id();
    commands.entity(racine).add_child(g);
    let pieces = PiecesVehicule {
        cube: cube.clone(),
        roue: meshes.add(Cylinder::new(0.5, 1.0)),
        cuve: meshes.add(Capsule3d::new(0.5, 1.0).mesh().longitudes(16).latitudes(8)),
        jaune: jaune.clone(),
        blanc: blanc.clone(),
        pneu: pneu.clone(),
        alu: alu.clone(),
        vitre: materials.add(StandardMaterial { base_color: Color::srgb(0.05, 0.08, 0.10), perceptual_roughness: 0.1, reflectance: 0.6, ..default() }),
        rouge: mat(&mut materials, [0.75, 0.08, 0.06], 0.5),
        noir: mat(&mut materials, [0.06, 0.06, 0.07], 0.6),
        gyro: materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.55, 0.05), emissive: LinearRgba::rgb(6.0, 2.5, 0.2), ..default() }),
        baches: baches.clone(),
    };
    for k in 0..10 {
        let pos = al.dans(&aire_trafic);
        let cible = al.dans(&aire_trafic);
        let e = commands
            .spawn((
                Marcheur { zone: aire_trafic.clone(), pos, cible, vitesse: 3.0 + 3.0 * al.f(), phase: 0.0, pause: al.f() * 10.0 },
                Transform::from_translation(sol(pos)),
                Visibility::Inherited,
            ))
            .with_children(|p| vehicule(p, k % 4, &pieces))
            .id();
        commands.entity(g).add_child(e);
    }
    info!("piétons : {} marchés, aérogare et aire de trafic", marches.marches.len());
}

/// Maillages et matériaux partagés des véhicules de piste.
struct PiecesVehicule {
    cube: Handle<Mesh>,
    roue: Handle<Mesh>,
    cuve: Handle<Mesh>,
    jaune: Handle<StandardMaterial>,
    blanc: Handle<StandardMaterial>,
    pneu: Handle<StandardMaterial>,
    alu: Handle<StandardMaterial>,
    vitre: Handle<StandardMaterial>,
    rouge: Handle<StandardMaterial>,
    noir: Handle<StandardMaterial>,
    gyro: Handle<StandardMaterial>,
    baches: Vec<Handle<StandardMaterial>>,
}

/// Véhicule de piste assemblé (avant vers -Z, comme `look_to`) :
/// 0 tracteur à bagages, 1 camion-citerne, 2 voiture « follow-me », 3 chariot.
fn vehicule(p: &mut ChildBuilder, genre: usize, v: &PiecesVehicule) {
    let boite = |p: &mut ChildBuilder, m: &Handle<StandardMaterial>, c: [f32; 3], s: [f32; 3]| {
        p.spawn((Mesh3d(v.cube.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(Vec3::from(c)).with_scale(Vec3::from(s)), NotShadowCaster));
    };
    // Roue : cylindre couché (axe X), rayon r, largeur w.
    let roue = |p: &mut ChildBuilder, x: f32, z: f32, r: f32, w: f32| {
        p.spawn((
            Mesh3d(v.roue.clone()),
            MeshMaterial3d(v.pneu.clone()),
            Transform::from_xyz(x, r, z).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(2.0 * r, w, 2.0 * r)),
            NotShadowCaster,
        ));
    };
    let gyro = |p: &mut ChildBuilder, c: [f32; 3]| {
        p.spawn((Mesh3d(v.cube.clone()), MeshMaterial3d(v.gyro.clone()), Transform::from_translation(Vec3::from(c)).with_scale(Vec3::splat(0.18)), NotShadowCaster));
    };
    match genre {
        0 => {
            // Tracteur à bagages : châssis bas, capot avant, siège ouvert,
            // arceau et toit, crochet d'attelage.
            boite(p, &v.noir, [0.0, 0.45, 0.0], [1.3, 0.25, 2.6]);
            boite(p, &v.jaune, [0.0, 0.85, -0.75], [1.3, 0.55, 1.0]);
            boite(p, &v.noir, [0.0, 0.75, 0.45], [0.6, 0.1, 0.5]); // siège
            boite(p, &v.noir, [0.0, 1.0, 0.68], [0.6, 0.5, 0.1]); // dossier
            boite(p, &v.noir, [0.0, 1.2, -0.15], [0.05, 0.4, 0.05]); // colonne de direction
            for x in [-0.6, 0.6] {
                boite(p, &v.jaune, [x, 1.45, 0.2], [0.07, 1.4, 0.07]);
            }
            boite(p, &v.jaune, [0.0, 2.15, 0.2], [1.27, 0.06, 1.3]); // toit
            boite(p, &v.alu, [0.0, 0.45, 1.45], [0.2, 0.12, 0.4]); // attelage
            gyro(p, [0.0, 2.27, 0.2]);
            for (x, z) in [(-0.62, -0.85), (0.62, -0.85), (-0.62, 0.85), (0.62, 0.85)] {
                roue(p, x, z, 0.32, 0.25);
            }
        }
        1 => {
            // Camion-citerne : cabine avancée, cuve cylindrique, enrouleur.
            boite(p, &v.noir, [0.0, 0.7, 0.0], [2.0, 0.3, 7.2]);
            boite(p, &v.blanc, [0.0, 1.65, -2.9], [2.3, 1.7, 1.6]); // cabine
            boite(p, &v.vitre, [0.0, 2.0, -3.71], [2.1, 0.8, 0.04]); // pare-brise
            for x in [-1.16, 1.16] {
                boite(p, &v.vitre, [x, 2.0, -3.0], [0.04, 0.7, 1.0]);
            }
            boite(p, &v.rouge, [0.0, 1.0, -3.72], [2.3, 0.25, 0.05]); // pare-chocs
            // Capsule : axe Y couché le long de Z ; longueur = 2,6 × (1 + 2 × 0,5).
            p.spawn((
                Mesh3d(v.cuve.clone()),
                MeshMaterial3d(v.blanc.clone()),
                Transform::from_xyz(0.0, 1.95, 0.75).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(2.1, 2.3, 2.0)),
                NotShadowCaster,
            ));
            boite(p, &v.rouge, [0.0, 1.95, 0.75], [2.14, 0.25, 4.0]); // bande
            boite(p, &v.alu, [0.0, 3.0, 0.75], [0.5, 0.15, 3.6]); // passerelle
            boite(p, &v.alu, [0.0, 1.3, 3.4], [1.6, 0.9, 0.3]); // enrouleur arrière
            gyro(p, [0.0, 2.6, -2.9]);
            for z in [-2.6, 1.6, 2.8] {
                for x in [-1.0, 1.0] {
                    roue(p, x, z, 0.5, 0.4);
                }
            }
        }
        2 => {
            // Voiture « follow-me » : caisse, habitacle vitré, panneau en
            // damier sur le toit et rampe de gyrophares.
            boite(p, &v.jaune, [0.0, 0.7, 0.0], [1.8, 0.65, 4.2]);
            boite(p, &v.vitre, [0.0, 1.3, 0.25], [1.65, 0.55, 2.2]);
            boite(p, &v.jaune, [0.0, 1.6, 0.3], [1.66, 0.06, 1.9]); // pavillon
            for k in 0..4 {
                let m = if k % 2 == 0 { &v.noir } else { &v.jaune };
                boite(p, m, [0.0, 1.95, -0.45 + k as f32 * 0.3], [1.4, 0.55, 0.3]);
            }
            for x in [-0.5, 0.0, 0.5] {
                gyro(p, [x, 1.72, 0.9]);
            }
            for (x, z) in [(-0.85, -1.35), (0.85, -1.35), (-0.85, 1.35), (0.85, 1.35)] {
                roue(p, x, z, 0.33, 0.22);
            }
        }
        _ => {
            // Chariot à bagages : plateau, ridelles, timon, bagages bâchés.
            boite(p, &v.alu, [0.0, 0.55, 0.0], [1.4, 0.08, 2.8]);
            for x in [-0.68, 0.68] {
                boite(p, &v.alu, [x, 0.8, 0.0], [0.04, 0.45, 2.8]);
            }
            boite(p, &v.alu, [0.0, 0.45, -1.8], [0.08, 0.06, 0.9]); // timon
            for (i, z) in [-0.9f32, 0.0, 0.9].into_iter().enumerate() {
                let m = &v.baches[i % v.baches.len()];
                boite(p, m, [0.0, 0.9, z], [1.2, 0.6 - 0.12 * i as f32, 0.8]);
            }
            for (x, z) in [(-0.55, -1.05), (0.55, -1.05), (-0.55, 1.05), (0.55, 1.05)] {
                roue(p, x, z, 0.22, 0.15);
            }
        }
    }
}

/// Déplace piétons et véhicules de service (marche, pauses, nouvelle cible).
#[allow(clippy::too_many_arguments)]
pub(crate) fn maj_pietons(
    time: Res<Time>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mut racine: Query<&mut Visibility, (With<RacinePietons>, Without<Groupe>, Without<Marcheur>)>,
    mut groupes: Query<(&Groupe, &mut Visibility, &Children), Without<Marcheur>>,
    mut q: Query<(&mut Marcheur, &mut Transform)>,
    mut graine: Local<u64>,
) {
    let (Ok(cam), Ok(mut vr)) = (cam.get_single(), racine.get_single_mut()) else { return };
    let c = cam.translation();
    let centre = Vec2::new(c.x, -c.z);
    if c.y - terrain_mesh_height(centre.y, centre.x) > PLAFOND {
        vr.set_if_neq(Visibility::Hidden);
        return;
    }
    vr.set_if_neq(Visibility::Inherited);
    let dt = time.delta_secs().min(0.1);
    if *graine == 0 {
        *graine = 0x51ED_2701;
    }
    let mut al = Alea(*graine);
    for (g, mut vis, enfants) in &mut groupes {
        let proche = g.centre.distance(centre) < PORTEE + g.rayon;
        vis.set_if_neq(if proche { Visibility::Inherited } else { Visibility::Hidden });
        if !proche {
            continue;
        }
        for e in enfants.iter() {
            let Ok((mut m, mut t)) = q.get_mut(*e) else { continue };
            if m.pause > 0.0 {
                m.pause -= dt;
                continue;
            }
            let d = m.cible - m.pos;
            if d.length() < 0.5 {
                let (z, p) = (m.zone.clone(), m.pos);
                m.cible = al.suivant(&z, p);
                m.pause = al.f() * 6.0;
                continue;
            }
            let dir = d.normalize();
            let v = m.vitesse;
            m.pos += dir * v * dt;
            m.phase += v * dt * 4.0;
            let mut p = sol(m.pos);
            p.y += 0.03 * m.phase.sin().abs(); // pas
            t.translation = p;
            t.look_to(Vec3::new(dir.x, 0.0, -dir.y), Vec3::Y);
        }
    }
    *graine = al.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marches_lisibles() {
        let f: FichierMarches = serde_json::from_str(marches_json()).unwrap();
        assert!(!f.marches.is_empty());
        assert!(f.marches.iter().all(|m| m.rayon > 0.0));
    }

    #[test]
    fn tirage_dans_la_zone() {
        let mut al = Alea(7);
        let z = Zone::Disque { centre: Vec2::new(10.0, -5.0), rayon: 20.0 };
        for _ in 0..200 {
            assert!(al.dans(&z).distance(Vec2::new(10.0, -5.0)) <= 20.0 + 1e-3);
        }
    }
}
