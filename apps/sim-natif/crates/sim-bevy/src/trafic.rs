//! Circulation routière : voitures, taxis et minibus roulant sur les vraies
//! routes de Brazzaville (OpenStreetMap, `tools/routes_region.py` →
//! `assets/regions/brazzaville/routes.bin`).
//!
//! Simulation légère, centrée sur la caméra : un réservoir de véhicules est
//! réparti sur les routes à moins de `RAYON` m ; un véhicule qui sort du rayon
//! est replacé ailleurs autour de la caméra. Ils roulent à droite, à la vitesse
//! de leur classe de route, enchaînent les voies aux carrefours (extrémités
//! communes) et font demi-tour en cul-de-sac. Le nombre de véhicules suit
//! l'heure (heures de pointe, nuit calme) et les phares s'allument la nuit.
//! Tout est masqué au-dessus de `PLAFOND` m sol (trop petits pour être vus).

use std::collections::HashMap;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::camera::ChaseCam;
use crate::world::{terrain_mesh_height, GameClock};

pub(crate) static ROUTES: &[u8] = include_bytes!("../../../assets/regions/brazzaville/routes.bin");

/// Véhicules au maximum (heure de pointe).
const N_MAX: usize = 1500;
/// Rayon (m) autour de la caméra où circulent les véhicules.
const RAYON: f32 = 1500.0;
/// Au-dessus de cette hauteur sol (m), la circulation est masquée.
const PLAFOND: f32 = 1200.0;
/// Maille de l'index spatial (m).
const MAILLE: f32 = 300.0;

pub(crate) struct Voie {
    pub(crate) classe: u8,
    sens_unique: bool,
    pub(crate) pts: Vec<Vec2>, // (est, nord)
    cum: Vec<f32>,             // abscisse curviligne cumulée
}

impl Voie {
    pub(crate) fn longueur(&self) -> f32 {
        *self.cum.last().unwrap_or(&0.0)
    }

    /// Point et direction (unitaire) à l'abscisse `s`.
    pub(crate) fn point(&self, s: f32) -> (Vec2, Vec2) {
        let s = s.clamp(0.0, self.longueur());
        let i = match self.cum.binary_search_by(|c| c.total_cmp(&s)) {
            Ok(i) => i.min(self.pts.len() - 2),
            Err(i) => (i.max(1) - 1).min(self.pts.len() - 2),
        };
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        let l = (self.cum[i + 1] - self.cum[i]).max(1e-3);
        let t = ((s - self.cum[i]) / l).clamp(0.0, 1.0);
        (a + (b - a) * t, (b - a).normalize_or(Vec2::X))
    }

    /// Vitesse de croisière (m/s) selon la classe.
    fn vitesse(&self) -> f32 {
        [15.0, 12.5, 10.0, 7.0][self.classe.min(3) as usize]
    }
}

/// Lit `routes.bin` (format décrit dans `tools/routes_region.py`).
pub(crate) fn lire_routes(b: &[u8]) -> Vec<Voie> {
    let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let f32_at = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    if b.len() < 8 || &b[..4] != b"ROUT" {
        return Vec::new();
    }
    let n = u32_at(4) as usize;
    let mut o = 8;
    let mut voies = Vec::with_capacity(n);
    for _ in 0..n {
        let (classe, un) = (b[o], b[o + 1] != 0);
        let np = u16::from_le_bytes([b[o + 2], b[o + 3]]) as usize;
        o += 4;
        let mut pts = Vec::with_capacity(np);
        for k in 0..np {
            pts.push(Vec2::new(f32_at(o + 8 * k), f32_at(o + 8 * k + 4)));
        }
        o += 8 * np;
        let mut cum = vec![0.0];
        for k in 1..np {
            cum.push(cum[k - 1] + pts[k].distance(pts[k - 1]));
        }
        voies.push(Voie::nouvelle(classe, un, pts));
    }
    voies
}

impl Voie {
    fn nouvelle(classe: u8, sens_unique: bool, pts: Vec<Vec2>) -> Self {
        let mut cum = vec![0.0];
        for k in 1..pts.len() {
            cum.push(cum[k - 1] + pts[k].distance(pts[k - 1]));
        }
        Self { classe, sens_unique, pts, cum }
    }
}

/// Le terrain de l'aéroport (pistes, herbe, aires) est clos : aucune voiture
/// n'y roule. On coupe les rues OSM qui le traversent ; leurs bouts deviennent
/// des culs-de-sac (même limite que les lampadaires, `eclairage.rs`).
fn hors_aerodrome(voies: Vec<Voie>) -> Vec<Voie> {
    let dehors = |p: Vec2| crate::aerodrome::airfield_distance(p.y, p.x) > 30.0;
    let mut out = Vec::with_capacity(voies.len());
    for v in voies {
        let mut morceau: Vec<Vec2> = Vec::new();
        for s in v.pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            // Segment gardé s'il reste entièrement dehors (sondé tous les 10 m).
            let n = (a.distance(b) / 10.0).ceil().max(1.0) as usize;
            if (0..=n).all(|i| dehors(a.lerp(b, i as f32 / n as f32))) {
                if morceau.is_empty() {
                    morceau.push(a);
                }
                morceau.push(b);
            } else if morceau.len() >= 2 {
                out.push(Voie::nouvelle(v.classe, v.sens_unique, std::mem::take(&mut morceau)));
            } else {
                morceau.clear();
            }
        }
        if morceau.len() >= 2 {
            out.push(Voie::nouvelle(v.classe, v.sens_unique, morceau));
        }
    }
    out
}

fn cle_noeud(p: Vec2) -> (i32, i32) {
    ((p.x * 2.0).round() as i32, (p.y * 2.0).round() as i32)
}

fn cle_maille(p: Vec2) -> (i32, i32) {
    ((p.x / MAILLE).floor() as i32, (p.y / MAILLE).floor() as i32)
}

/// Réseau routier + index (carrefours, mailles).
#[derive(Resource)]
pub(crate) struct Reseau {
    pub(crate) voies: Vec<Voie>,
    /// Extrémité de voie → (voie, extrémité 0 = début / 1 = fin).
    noeuds: HashMap<(i32, i32), Vec<(u32, u8)>>,
    mailles: HashMap<(i32, i32), Vec<u32>>,
}

impl Default for Reseau {
    fn default() -> Self {
        let voies = hors_aerodrome(lire_routes(ROUTES));
        let mut noeuds: HashMap<_, Vec<_>> = HashMap::new();
        let mut mailles: HashMap<_, Vec<u32>> = HashMap::new();
        for (i, v) in voies.iter().enumerate() {
            if v.pts.len() < 2 || v.longueur() < 5.0 {
                continue;
            }
            noeuds.entry(cle_noeud(v.pts[0])).or_default().push((i as u32, 0));
            noeuds.entry(cle_noeud(*v.pts.last().unwrap())).or_default().push((i as u32, 1));
            let mut vues = std::collections::HashSet::new();
            let mut s = 0.0;
            while s <= v.longueur() {
                let (p, _) = v.point(s);
                if vues.insert(cle_maille(p)) {
                    mailles.entry(cle_maille(p)).or_default().push(i as u32);
                }
                s += MAILLE * 0.5;
            }
        }
        info!("circulation : {} voies routières", voies.len());
        Self { voies, noeuds, mailles }
    }
}

impl Reseau {
    /// Point d'axe de route le plus proche de `p` (est, nord) à moins de
    /// `rayon` m : (point, distance, classe).
    pub(crate) fn point_proche(&self, p: Vec2, rayon: f32) -> Option<(Vec2, f32, u8)> {
        let mut best: Option<(Vec2, f32, u8)> = None;
        let mut vues = std::collections::HashSet::new();
        for dx in [-rayon, 0.0, rayon] {
            for dy in [-rayon, 0.0, rayon] {
                for &i in self.mailles.get(&cle_maille(p + Vec2::new(dx, dy))).map(|l| l.as_slice()).unwrap_or(&[]) {
                    if !vues.insert(i) {
                        continue;
                    }
                    let v = &self.voies[i as usize];
                    for s in v.pts.windows(2) {
                        let (a, b) = (s[0], s[1]);
                        let ab = b - a;
                        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                        let q = a + ab * t;
                        let d = q.distance(p);
                        if d <= rayon && best.is_none_or(|b| d < b.1) {
                            best = Some((q, d, v.classe));
                        }
                    }
                }
            }
        }
        best
    }
}

/// Générateur pseudo-aléatoire de la circulation.
#[derive(Resource)]
pub(crate) struct Alea(u64);

impl Default for Alea {
    fn default() -> Self {
        Self(0x7AF1_C0DE)
    }
}

impl Alea {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

#[derive(Component)]
pub(crate) struct Vehicule {
    voie: u32,
    s: f32,
    sens: f32,
    vitesse: f32,
    place: bool,
}

#[derive(Component)]
pub(crate) struct RacineTrafic;

/// Véhicule en attente de son modèle Blender (`props/ville.glb`).
#[derive(Component)]
pub(crate) struct Habillage {
    modele: &'static str,
    peinture: Handle<StandardMaterial>,
    deco: Handle<StandardMaterial>,
}

/// Matériaux communs (feux allumés la nuit).
#[derive(Resource)]
pub(crate) struct Feux {
    phares: Handle<StandardMaterial>,
    stops: Handle<StandardMaterial>,
    vitres: Handle<StandardMaterial>,
    pneus: Handle<StandardMaterial>,
}

fn ia_present(modele: &str, taxi: &Option<(Handle<Mesh>, Handle<StandardMaterial>)>) -> bool {
    modele == "taxi" && taxi.is_some()
}

/// Type de véhicule tiré au hasard (r dans 0..1) : parc de Brazzaville —
/// autobus, camions, minibus « foula-foula » blancs à bande verte, taxis
/// verts à toit blanc, voitures particulières.
pub(crate) fn type_vehicule(r: f32) -> &'static str {
    match r {
        r if r < 0.03 => "bus",
        r if r < 0.08 => "camion",
        r if r < 0.22 => "minibus",
        r if r < 0.50 => "taxi",
        _ => "berline",
    }
}

/// Habille les véhicules avec les modèles Blender dès que le GLB est chargé.
pub(crate) fn habiller_vehicules(
    mut commands: Commands,
    props: Option<Res<crate::props::PropsVille>>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    gltf_meshes: Res<Assets<bevy::gltf::GltfMesh>>,
    feux: Option<Res<Feux>>,
    ia: Option<Res<crate::props::PropsIa>>,
    q: Query<(Entity, &Habillage)>,
) {
    let (Some(props), Some(feux)) = (props, feux) else { return };
    if q.is_empty() || !crate::props::pret(&props, &gltfs) {
        return;
    }
    // Le taxi IA (s'il est livré) doit être chargé avant d'habiller.
    if ia.as_ref().is_some_and(|ia| gltfs.get(&ia.0).is_none()) {
        return;
    }
    let taxi_ia = ia.as_ref().and_then(|ia| crate::props::modele_ia(ia, &gltfs, &gltf_meshes, "taxi"));
    let mut n = 0;
    for (e, h) in &q {
        let pieces = [
            ("carrosserie", h.peinture.clone()),
            ("deco", h.deco.clone()),
            ("vitres", feux.vitres.clone()),
            ("noir", feux.pneus.clone()),
            ("phares", feux.phares.clone()),
            ("stops", feux.stops.clone()),
        ];
        commands.entity(e).remove::<Habillage>().with_children(|p| {
            // Taxi de Brazzaville modélisé (IA) : caisse entière, feux du modèle Blender.
            let (modele, ia) = match (h.modele, &taxi_ia) {
                ("taxi", Some(t)) => ("berline", Some(t.clone())),
                ("taxi", None) => ("berline", None),
                (m, _) => (m, None),
            };
            if let Some((m, mat)) = ia {
                p.spawn((Mesh3d(m), MeshMaterial3d(mat), NotShadowCaster));
            }
            for (piece, mat) in pieces {
                if ia_present(h.modele, &taxi_ia) && !matches!(piece, "phares" | "stops") {
                    continue;
                }
                if let Some(m) = crate::props::maillage(&props, &gltfs, &gltf_meshes, &format!("{modele}.{piece}")) {
                    p.spawn((Mesh3d(m), MeshMaterial3d(mat), NotShadowCaster));
                }
            }
        });
        n += 1;
    }
    info!("circulation : {n} véhicules habillés (modèles Blender)");
}

/// Part de la flotte en circulation selon l'heure (0..1).
pub(crate) fn densite(h: f32) -> f32 {
    match h {
        h if h < 5.0 => 0.12,
        h if h < 6.5 => 0.35,
        h if h < 9.5 => 1.0,
        h if h < 16.5 => 0.7,
        h if h < 19.5 => 1.0,
        h if h < 22.0 => 0.5,
        _ => 0.2,
    }
}

fn nuit(h: f32) -> bool {
    !(6.3..18.4).contains(&h)
}

/// Crée la flotte (masquée et non placée tant qu'on n'a pas vu la caméra).
pub(crate) fn setup_trafic(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut alea: ResMut<Alea>,
) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let peinture = |m: &mut Assets<StandardMaterial>, c: [f32; 3]| {
        m.add(StandardMaterial {
            base_color: Color::srgb(c[0], c[1], c[2]),
            perceptual_roughness: 0.35,
            metallic: 0.4,
            ..default()
        })
    };
    // Couleurs : taxis verts, blanc, gris, noir, rouge, bleu ; minibus blancs.
    let couleurs = [
        ([0.12, 0.55, 0.25], 22.0),
        ([0.92, 0.92, 0.90], 26.0),
        ([0.60, 0.61, 0.63], 16.0),
        ([0.08, 0.08, 0.09], 12.0),
        ([0.62, 0.10, 0.08], 8.0),
        ([0.12, 0.22, 0.48], 8.0),
        ([0.80, 0.68, 0.22], 8.0),
    ];
    let mats: Vec<_> = couleurs.iter().map(|(c, _)| peinture(&mut materials, *c)).collect();
    let tot: f32 = couleurs.iter().map(|(_, w)| w).sum();
    let vitres = materials.add(StandardMaterial { base_color: Color::srgb(0.06, 0.08, 0.10), perceptual_roughness: 0.1, ..default() });
    let pneus = materials.add(StandardMaterial { base_color: Color::srgb(0.03, 0.03, 0.03), perceptual_roughness: 0.9, ..default() });
    let phares = materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.9, 0.8), ..default() });
    let stops = materials.add(StandardMaterial { base_color: Color::srgb(0.5, 0.05, 0.03), ..default() });
    commands.insert_resource(Feux { phares: phares.clone(), stops: stops.clone(), vitres: vitres.clone(), pneus: pneus.clone() });

    let racine = commands.spawn((RacineTrafic, Transform::default(), Visibility::Hidden, Name::new("Circulation"))).id();
    // Modèles Blender si le GLB est livré (habillés par `habiller_vehicules`), sinon boîtes.
    if crate::fleet::asset_root().join(crate::props::FICHIER).is_file() {
        let vert = peinture(&mut materials, [0.10, 0.52, 0.24]);
        let blanc = mats[1].clone();
        for _ in 0..N_MAX {
            let t = type_vehicule(alea.f());
            let mut x = alea.f() * tot;
            let mut k = 0;
            while k < couleurs.len() - 1 && x > couleurs[k].1 {
                x -= couleurs[k].1;
                k += 1;
            }
            let (modele, peint, deco) = match t {
                "bus" | "minibus" => (t, blanc.clone(), vert.clone()),
                "taxi" => ("taxi", vert.clone(), blanc.clone()),
                "camion" => (t, mats[k].clone(), mats[2].clone()),
                _ => ("berline", mats[k].clone(), mats[k].clone()),
            };
            let v = commands
                .spawn((
                    Vehicule { voie: 0, s: 0.0, sens: 1.0, vitesse: 0.0, place: false },
                    Habillage { modele, peinture: peint, deco },
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            commands.entity(racine).add_child(v);
        }
        return;
    }
    for _ in 0..N_MAX {
        let r = alea.f();
        // 15 % de minibus / camionnettes, 5 % de camions, le reste en voitures.
        let (long, larg, haut, cabine) = if r < 0.05 {
            (8.5, 2.4, 3.0, false)
        } else if r < 0.20 {
            (5.2, 2.0, 2.2, false)
        } else {
            (4.3, 1.8, 0.75, true)
        };
        let mut x = alea.f() * tot;
        let mut k = 0;
        while k < couleurs.len() - 1 && x > couleurs[k].1 {
            x -= couleurs[k].1;
            k += 1;
        }
        let corps = if long > 6.0 { mats[1].clone() } else { mats[k].clone() };
        let v = commands
            .spawn((
                Vehicule { voie: 0, s: 0.0, sens: 1.0, vitesse: 0.0, place: false },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|p| {
                let b = |c: Vec3, s: Vec3| Transform::from_translation(c).with_scale(s);
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(pneus.clone()), b(Vec3::new(0.0, 0.25, 0.0), Vec3::new(larg - 0.1, 0.5, long - 0.6)), NotShadowCaster));
                p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(corps.clone()), b(Vec3::new(0.0, 0.35 + haut / 2.0, 0.0), Vec3::new(larg, haut, long)), NotShadowCaster));
                if cabine {
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(vitres.clone()), b(Vec3::new(0.0, 1.38, 0.25), Vec3::new(larg - 0.2, 0.55, 2.1)), NotShadowCaster));
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(corps.clone()), b(Vec3::new(0.0, 1.68, 0.3), Vec3::new(larg - 0.25, 0.08, 1.8)), NotShadowCaster));
                }
                // Avant du modèle = −Z.
                for sx in [-1.0, 1.0] {
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(phares.clone()), b(Vec3::new(sx * (larg / 2.0 - 0.3), 0.75, -long / 2.0), Vec3::new(0.3, 0.15, 0.05)), NotShadowCaster));
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(stops.clone()), b(Vec3::new(sx * (larg / 2.0 - 0.3), 0.8, long / 2.0), Vec3::new(0.3, 0.15, 0.05)), NotShadowCaster));
                }
            })
            .id();
        commands.entity(racine).add_child(v);
    }
}

/// Place un véhicule sur une voie tirée au hasard près de `centre`.
fn placer(v: &mut Vehicule, reseau: &Reseau, alea: &mut Alea, centre: Vec2) -> bool {
    for _ in 0..12 {
        let (r, a) = (RAYON * alea.f().sqrt(), alea.f() * std::f32::consts::TAU);
        let p = centre + Vec2::new(a.cos(), a.sin()) * r;
        let Some(liste) = reseau.mailles.get(&cle_maille(p)) else { continue };
        let i = liste[(alea.f() * liste.len() as f32) as usize % liste.len()];
        let voie = &reseau.voies[i as usize];
        // Plus de trafic sur les grands axes.
        if alea.f() > [1.0, 0.85, 0.6, 0.35][voie.classe.min(3) as usize] {
            continue;
        }
        v.voie = i;
        v.s = alea.f() * voie.longueur();
        v.sens = if voie.sens_unique || alea.f() < 0.5 { 1.0 } else { -1.0 };
        v.vitesse = voie.vitesse() * (0.75 + 0.35 * alea.f());
        v.place = true;
        return true;
    }
    false
}

/// Fait avancer la circulation et la place à l'écran.
#[allow(clippy::too_many_arguments)]
pub(crate) fn maj_trafic(
    time: Res<Time>,
    clock: Res<GameClock>,
    reseau: Res<Reseau>,
    feux: Option<Res<Feux>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut alea: ResMut<Alea>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mut racine: Query<&mut Visibility, (With<RacineTrafic>, Without<Vehicule>)>,
    mut q: Query<(&mut Vehicule, &mut Transform, &mut Visibility)>,
    mut nuit_avant: Local<Option<bool>>,
) {
    let (Ok(cam), Ok(mut vis_racine)) = (cam.get_single(), racine.get_single_mut()) else { return };
    let c = cam.translation();
    let centre = Vec2::new(c.x, -c.z);
    let hauteur = c.y - terrain_mesh_height(centre.y, centre.x);
    if hauteur > PLAFOND || reseau.voies.is_empty() {
        vis_racine.set_if_neq(Visibility::Hidden);
        return;
    }
    vis_racine.set_if_neq(Visibility::Inherited);

    // Phares et feux arrière la nuit.
    let n = nuit(clock.hours);
    if *nuit_avant != Some(n) {
        *nuit_avant = Some(n);
        if let Some(f) = feux {
            if let Some(m) = materials.get_mut(&f.phares) {
                m.emissive = if n { LinearRgba::rgb(40.0, 38.0, 30.0) } else { LinearRgba::BLACK };
            }
            if let Some(m) = materials.get_mut(&f.stops) {
                m.emissive = if n { LinearRgba::rgb(12.0, 0.5, 0.2) } else { LinearRgba::BLACK };
            }
        }
    }

    let actifs = (N_MAX as f32 * densite(clock.hours)) as usize;
    let dt = time.delta_secs().min(0.1);
    for (k, (mut v, mut t, mut vis)) in q.iter_mut().enumerate() {
        if k >= actifs {
            vis.set_if_neq(Visibility::Hidden);
            v.place = false;
            continue;
        }
        if !v.place && !placer(&mut v, &reseau, &mut alea, centre) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        // Avance ; au bout de la voie, enchaîne sur une voie voisine.
        v.s += v.vitesse * v.sens * dt;
        let l = reseau.voies[v.voie as usize].longueur();
        if v.s < 0.0 || v.s > l {
            let bout = if v.s > l { 1 } else { 0 };
            let voie = &reseau.voies[v.voie as usize];
            let p = if bout == 1 { *voie.pts.last().unwrap() } else { voie.pts[0] };
            let suites: Vec<_> = reseau
                .noeuds
                .get(&cle_noeud(p))
                .map(|l| {
                    l.iter()
                        .filter(|&&(i, e)| i != v.voie && !(reseau.voies[i as usize].sens_unique && e == 1))
                        .copied()
                        .collect()
                })
                .unwrap_or_default();
            if suites.is_empty() {
                // Cul-de-sac : demi-tour (ou nouvelle place si sens unique).
                if voie.sens_unique {
                    v.place = false;
                    continue;
                }
                v.sens = -v.sens;
                v.s = v.s.clamp(0.0, l);
            } else {
                let (i, e) = suites[(alea.f() * suites.len() as f32) as usize % suites.len()];
                let nv = &reseau.voies[i as usize];
                v.voie = i;
                v.sens = if e == 0 { 1.0 } else { -1.0 };
                v.s = if e == 0 { 0.0 } else { nv.longueur() };
                v.vitesse = nv.vitesse() * (0.75 + 0.35 * alea.f());
            }
        }
        let voie = &reseau.voies[v.voie as usize];
        let (p, d) = voie.point(v.s);
        let dir = d * v.sens;
        if p.distance(centre) > RAYON * 1.1 {
            v.place = false;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        // On roule à droite : décalage vers la droite du sens de marche.
        let droite = Vec2::new(dir.y, -dir.x);
        let ecart = if voie.sens_unique { 0.0 } else if voie.classe <= 1 { 2.2 } else { 1.4 };
        let q = p + droite * ecart;
        // Sur la chaussée OSM (posée au-dessus du sol photo, cf. rues.rs).
        let h = crate::world::terrain_height(q.y, q.x) + crate::rues::CHAUSSEE_DESSUS + 0.01;
        t.translation = Vec3::new(q.x, h, -q.y);
        t.look_to(Vec3::new(dir.x, 0.0, -dir.y), Vec3::Y);
        vis.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reseau_de_brazzaville_lisible() {
        let voies = lire_routes(ROUTES);
        assert!(voies.len() > 1000, "{}", voies.len());
        let km: f32 = voies.iter().map(|v| v.longueur()).sum::<f32>() / 1000.0;
        assert!(km > 500.0, "{km} km");
        // Des grands axes existent.
        assert!(voies.iter().any(|v| v.classe == 0));
    }

    #[test]
    fn aucune_voiture_sur_le_terrain_d_aviation() {
        let brut = lire_routes(ROUTES);
        let voies = hors_aerodrome(lire_routes(ROUTES));
        // Les rues hors de l'aéroport restent : on ne perd que quelques km.
        let km = |v: &[Voie]| v.iter().map(|v| v.longueur()).sum::<f32>() / 1000.0;
        assert!(km(&voies) > 0.97 * km(&brut), "{} / {} km", km(&voies), km(&brut));
        for v in &voies {
            let mut s = 0.0;
            while s <= v.longueur() {
                let (p, _) = v.point(s);
                assert!(crate::aerodrome::airfield_distance(p.y, p.x) > 29.0, "{p:?}");
                s += 5.0;
            }
        }
    }

    #[test]
    fn interpolation_le_long_d_une_voie() {
        let v = Voie {
            classe: 3,
            sens_unique: false,
            pts: vec![Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)],
            cum: vec![0.0, 10.0, 20.0],
        };
        let (p, d) = v.point(15.0);
        assert!((p - Vec2::new(10.0, 5.0)).length() < 1e-4);
        assert!((d - Vec2::Y).length() < 1e-4);
        let (p, _) = v.point(99.0);
        assert!((p - Vec2::new(10.0, 10.0)).length() < 1e-4);
    }

    #[test]
    fn plus_de_trafic_aux_heures_de_pointe() {
        assert!(densite(8.0) > densite(13.0));
        assert!(densite(13.0) > densite(2.0));
        assert!(nuit(21.0) && !nuit(12.0));
    }
}
