//! Passants dans les rues : des personnages animés (pack Quaternius, CC0 :
//! `personnages/eleve.gltf` en sweat, `personnages/pilote.gltf` en costume)
//! qui marchent le long des rues autour de la caméra — sur le trottoir des
//! rues goudronnées, au bord de la piste dans les rues en terre.
//!
//! Chaque passant reçoit des couleurs de vêtements tirées d'une palette
//! (tissus wax vifs, costumes colorés des « sapeurs », chemises claires) :
//! on remplace au chargement les matériaux glTF « Purple », « LightBlue »,
//! « Suit », « White »… par des matériaux partagés.
//!
//! Comme la circulation : ils n'apparaissent et ne disparaissent qu'à plus de
//! `HORS_DE_VUE` m de la caméra (sauf au premier remplissage), et tout est
//! masqué au-dessus de `PLAFOND` m sol.


use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;

use crate::camera::ChaseCam;
use crate::trafic::{Reseau, DESSERTE};
use crate::world::terrain_mesh_height;

/// Nombre de passants (animés : coûteux, on reste raisonnable).
const N: usize = 140;
/// Rayon (m) autour de la caméra où ils marchent.
const RAYON: f32 = 170.0;
const HORS_DE_VUE: f32 = 90.0;
const PLAFOND: f32 = 150.0;

const MODELES: [&str; 2] = ["personnages/eleve.gltf", "personnages/pilote.gltf"];
/// N° de l'animation de marche (Idle, Idle_Neutral, Interact, Run, Walk, Wave).
const ANIM_MARCHE: usize = 4;

/// Couleurs (sRGB) des vêtements.
const HAUTS: [[f32; 3]; 12] = [
    [0.85, 0.30, 0.10], [0.95, 0.75, 0.10], [0.10, 0.45, 0.75], [0.15, 0.60, 0.30], [0.75, 0.10, 0.35],
    [0.95, 0.95, 0.95], [0.55, 0.20, 0.60], [0.20, 0.25, 0.45], [0.90, 0.50, 0.65], [0.30, 0.70, 0.75],
    [0.85, 0.85, 0.80], [0.60, 0.15, 0.12],
];
const BAS: [[f32; 3]; 6] = [[0.12, 0.12, 0.15], [0.20, 0.22, 0.30], [0.35, 0.30, 0.22], [0.08, 0.08, 0.08], [0.55, 0.50, 0.40], [0.80, 0.78, 0.72]];

#[derive(Component)]
pub(crate) struct Passant {
    voie: u32,
    s: f32,
    sens: f32,
    /// Côté de la rue (+1 / −1).
    cote: f32,
    vitesse: f32,
    place: bool,
    haut: usize,
    bas: usize,
    modele: usize,
}

#[derive(Component)]
pub(crate) struct RacinePassants;

/// Passant dont les matériaux sont déjà recolorés.
#[derive(Component)]
pub(crate) struct Habille;

#[derive(Resource)]
pub(crate) struct RessourcesPassants {
    graphes: [(Handle<AnimationGraph>, AnimationNodeIndex); 2],
    hauts: Vec<Handle<StandardMaterial>>,
    bas: Vec<Handle<StandardMaterial>>,
}

struct Alea(u64);
impl Alea {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

pub(crate) fn setup_passants(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !crate::fleet::asset_root().join(MODELES[0]).is_file() {
        return;
    }
    let graphes = MODELES.map(|m| {
        let (g, n) = AnimationGraph::from_clip(assets.load(GltfAssetLabel::Animation(ANIM_MARCHE).from_asset(m)));
        (graphs.add(g), n)
    });
    let mat = |m: &mut Assets<StandardMaterial>, c: [f32; 3]| m.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.85, ..default() });
    let hauts = HAUTS.iter().map(|&c| mat(&mut materials, c)).collect();
    let bas = BAS.iter().map(|&c| mat(&mut materials, c)).collect();
    commands.insert_resource(RessourcesPassants { graphes, hauts, bas });

    let racine = commands.spawn((RacinePassants, Transform::default(), Visibility::Hidden, Name::new("Passants"))).id();
    let mut al = Alea(0x9A55_A475);
    for _ in 0..N {
        let modele = (al.f() < 0.75) as usize ^ 1; // 75 % en sweat, 25 % en costume
        let e = commands
            .spawn((
                Passant {
                    voie: 0,
                    s: 0.0,
                    sens: 1.0,
                    cote: 1.0,
                    vitesse: 1.1 + 0.5 * al.f(),
                    place: false,
                    haut: (al.f() * HAUTS.len() as f32) as usize % HAUTS.len(),
                    bas: (al.f() * BAS.len() as f32) as usize % BAS.len(),
                    modele,
                },
                SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(MODELES[modele]))),
                Transform::default().with_scale(Vec3::splat(0.92 + 0.14 * al.f())),
                Visibility::Hidden,
            ))
            .id();
        commands.entity(racine).add_child(e);
    }
}

/// Une fois les scènes chargées : animation de marche et vêtements recolorés.
pub(crate) fn habiller_passants(
    mut commands: Commands,
    res: Option<Res<RessourcesPassants>>,
    mut joueurs: Query<(Entity, &mut AnimationPlayer), Without<AnimationGraphHandle>>,
    mut mats: Query<(Entity, &GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>), Without<Habille>>,
    parents: Query<&Parent>,
    passants: Query<&Passant>,
) {
    let Some(res) = res else { return };
    let passant_de = |e: Entity| parents.iter_ancestors(e).find_map(|a| passants.get(a).ok());
    for (e, mut player) in &mut joueurs {
        let Some(p) = passant_de(e) else { continue };
        let (g, n) = &res.graphes[p.modele];
        player.play(*n).repeat().set_speed(p.vitesse / 1.3).seek_to(p.s * 0.37 % 1.0);
        commands.entity(e).insert(AnimationGraphHandle(g.clone()));
    }
    for (e, nom, mut mat) in &mut mats {
        let Some(p) = passant_de(e) else { continue };
        commands.entity(e).insert(Habille);
        match nom.0.as_str() {
            "Purple" | "Suit" => mat.0 = res.hauts[p.haut].clone(),
            "LightBlue" => mat.0 = res.bas[p.bas].clone(),
            _ => {}
        }
    }
}

/// Place un passant au bord d'une rue tirée au hasard près de `centre`.
fn placer(p: &mut Passant, reseau: &Reseau, al: &mut Alea, centre: Vec2, loin: bool) -> bool {
    for _ in 0..16 {
        let r_min = if loin { HORS_DE_VUE } else { 0.0 };
        let r = r_min + (RAYON - r_min) * al.f().sqrt();
        let a = al.f() * std::f32::consts::TAU;
        let q = centre + Vec2::new(a.cos(), a.sin()) * r;
        let Some((_, d, i, _)) = reseau.plus_proche(q, 40.0) else { continue };
        let voie = &reseau.voies[i as usize];
        if voie.classe > DESSERTE || d > 40.0 || voie.longueur() < 10.0 {
            continue;
        }
        // Abscisse du point le plus proche.
        let s = (0..=((voie.longueur() / 2.0) as usize)).map(|k| k as f32 * 2.0).min_by(|a, b| voie.point(*a).0.distance(q).total_cmp(&voie.point(*b).0.distance(q))).unwrap_or(0.0);
        let cote = if al.f() < 0.5 { 1.0 } else { -1.0 };
        let pos = bord(voie, s, cote);
        if loin && pos.distance(centre) < HORS_DE_VUE {
            continue;
        }
        if crate::aerodrome::airfield_distance(pos.y, pos.x) <= 30.0 {
            continue;
        }
        *p = Passant { voie: i, s, sens: if al.f() < 0.5 { 1.0 } else { -1.0 }, cote, place: true, ..*p };
        return true;
    }
    false
}

/// Point de marche : sur le trottoir (goudron) ou au bord de la piste (terre).
fn bord(voie: &crate::trafic::Voie, s: f32, cote: f32) -> Vec2 {
    let (p, d) = voie.point(s);
    let n = Vec2::new(-d.y, d.x);
    let ecart = if voie.goudronnee { voie.largeur / 2.0 + 0.9 } else { voie.largeur / 2.0 - 0.6 };
    p + n * cote * ecart
}

/// Hauteur des pieds : trottoir des rues goudronnées, sinon chaussée en terre.
fn hauteur(voie: &crate::trafic::Voie, q: Vec2) -> f32 {
    let base = crate::rues::hauteur_chaussee(q.y, q.x);
    if voie.goudronnee {
        base + crate::rues::TROTTOIR_HAUT
    } else {
        base + 0.01
    }
}

pub(crate) fn maj_passants(
    time: Res<Time>,
    reseau: Res<Reseau>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mut racine: Query<&mut Visibility, (With<RacinePassants>, Without<Passant>)>,
    mut q: Query<(&mut Passant, &mut Transform, &mut Visibility)>,
    mut graine: Local<u64>,
    mut rempli: Local<bool>,
) {
    let (Ok(cam), Ok(mut vr)) = (cam.get_single(), racine.get_single_mut()) else { return };
    let c = cam.translation();
    let centre = Vec2::new(c.x, -c.z);
    if c.y - terrain_mesh_height(centre.y, centre.x) > PLAFOND || reseau.voies.is_empty() {
        vr.set_if_neq(Visibility::Hidden);
        *rempli = false;
        return;
    }
    vr.set_if_neq(Visibility::Inherited);
    if *graine == 0 {
        *graine = 0x7A55_0001;
    }
    let mut al = Alea(*graine);
    let loin = *rempli;
    *rempli = true;
    let dt = time.delta_secs().min(0.1);
    for (mut p, mut t, mut vis) in &mut q {
        if p.place {
            let voie = &reseau.voies[p.voie as usize];
            let pos = bord(voie, p.s, p.cote);
            // Trop loin (la caméra s'est déplacée) : replacé ailleurs, hors de vue.
            if pos.distance(centre) > RAYON * 1.2 {
                p.place = false;
            }
        }
        if !p.place && !placer(&mut p, &reseau, &mut al, centre, loin) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let voie = &reseau.voies[p.voie as usize];
        p.s += p.vitesse * p.sens * dt;
        if p.s < 0.0 || p.s > voie.longueur() {
            // Au bout de la rue : demi-tour.
            p.sens = -p.sens;
            p.s = p.s.clamp(0.0, voie.longueur());
        }
        let (_, d) = voie.point(p.s);
        let dir = d * p.sens;
        let pos = bord(voie, p.s, p.cote);
        t.translation = Vec3::new(pos.x, hauteur(voie, pos), -pos.y);
        // Le modèle Quaternius regarde vers +Z.
        t.rotation = Quat::from_rotation_y((dir.x).atan2(-dir.y));
        vis.set_if_neq(Visibility::Inherited);
    }
    *graine = al.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passant_sur_le_trottoir_ou_au_bord_de_la_piste() {
        let (voies, _) = crate::trafic::lire_reseau(crate::trafic::routes());
        let goudron = voies.iter().find(|v| v.goudronnee && v.classe <= 3 && v.longueur() > 50.0).unwrap();
        let terre = voies.iter().find(|v| !v.goudronnee && v.classe == 3 && v.longueur() > 50.0).unwrap();
        for v in [goudron, terre] {
            let (axe, _) = v.point(20.0);
            let d = bord(v, 20.0, 1.0).distance(axe);
            if v.goudronnee {
                assert!(d > v.largeur / 2.0 && d < v.emprise / 2.0, "{d}");
            } else {
                assert!(d < v.largeur / 2.0 && d > 1.0, "{d}");
            }
        }
    }
}
