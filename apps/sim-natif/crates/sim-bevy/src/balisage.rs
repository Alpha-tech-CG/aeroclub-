//! Balisage lumineux de FCBB, selon l'OACI (Annexe 14, piste avec approche de
//! précision CAT I) :
//!
//! - **bords de piste** : blancs tous les 60 m, jaunes sur les 600 derniers
//!   mètres (sens 05) ;
//! - **axe de piste** : tous les 15 m, blancs ; alternés rouge/blanc de 900 à
//!   300 m de la fin, rouges sur les 300 derniers mètres ;
//! - **zone de toucher** (piste 05) : barrettes blanches de 3 feux de part et
//!   d'autre de l'axe, tous les 30 m sur 900 m ;
//! - **seuil 05** : rangée verte + barres de flanc ; **extrémité** (23) :
//!   rangée rouge ;
//! - **rampe d'approche** piste 05 : barrettes blanches de 5 feux tous les
//!   30 m sur 900 m, barre transversale à 300 m (rampe courte 420 m en 23) ;
//! - **voies de circulation** (OSM) : bords bleus tous les 60 m, axe vert
//!   tous les 30 m ;
//! - **PAPI** : 4 boîtiers rouge/blanc (`aerodrome.rs`).
//!
//! Un vrai feu se voit à des kilomètres alors qu'il ne mesure que 30 cm : la
//! taille affichée de chaque feu grandit avec la distance pour garder au
//! moins ~2,5 pixels à l'écran (comme les « light points » des simulateurs).
//! Le balisage de la rampe et des bords n'existe pas au relevé exact de FCBB :
//! disposition réglementaire type, pas un relevé.

use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

use crate::aerodrome::{rwy_to_ned, Papi, RWY_LEN, RWY_WIDTH, THR05};
use crate::camera::ChaseCam;
use crate::world::{nuit, terrain_mesh_height, GameClock, FIELD_ELEV_M};

/// Feu de balisage : taille au repos (m).
#[derive(Component)]
pub(crate) struct Feu(pub(crate) f32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Couleur {
    Blanc,
    Jaune,
    Rouge,
    Vert,
    Bleu,
}

impl Couleur {
    fn rgb(self) -> [f32; 3] {
        match self {
            Couleur::Blanc => [1.0, 0.93, 0.80],
            Couleur::Jaune => [1.0, 0.75, 0.15],
            Couleur::Rouge => [1.0, 0.06, 0.04],
            Couleur::Vert => [0.10, 1.0, 0.35],
            Couleur::Bleu => [0.15, 0.30, 1.0],
        }
    }
}

/// Un feu : position (est, nord), hauteur au-dessus de la piste, couleur.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Point {
    pub(crate) p: Vec2,
    pub(crate) h: f32,
    pub(crate) c: Couleur,
}

fn rwy(along: f32, lat: f32) -> Vec2 {
    let (n, e) = rwy_to_ned(along, lat);
    Vec2::new(e, n)
}

/// Tous les feux de piste et d'approche (repère monde).
pub(crate) fn feux_piste() -> Vec<Point> {
    let mut f = Vec::new();
    let fin = -THR05; // extrémité (seuil 23)
    let mut push = |along: f32, lat: f32, h: f32, c: Couleur| f.push(Point { p: rwy(along, lat), h, c });
    let bord = RWY_WIDTH / 2.0 + 1.5;
    // Bords : 60 m, jaunes sur les 600 derniers mètres.
    let n = (RWY_LEN / 60.0).round() as i32;
    for i in 0..=n {
        let a = THR05 + i as f32 * RWY_LEN / n as f32;
        let c = if fin - a < 600.0 { Couleur::Jaune } else { Couleur::Blanc };
        push(a, -bord, 0.35, c);
        push(a, bord, 0.35, c);
    }
    // Axe : 15 m (encastrés), codage couleur de fin de piste.
    let mut a = THR05 + 7.5;
    let mut k = 0;
    while a < fin {
        let reste = fin - a;
        let c = if reste < 300.0 {
            Couleur::Rouge
        } else if reste < 900.0 && k % 2 == 1 {
            Couleur::Rouge
        } else {
            Couleur::Blanc
        };
        push(a, 0.0, 0.05, c);
        a += 15.0;
        k += 1;
    }
    // Zone de toucher piste 05 : barrettes de 3 feux tous les 30 m sur 900 m.
    let mut a = THR05 + 60.0;
    while a < THR05 + 900.0 {
        for s in [-1.0, 1.0] {
            for k in 0..3 {
                push(a, s * (9.0 + 1.5 * k as f32), 0.05, Couleur::Blanc);
            }
        }
        a += 30.0;
    }
    // Un vrai feu de seuil/extrémité est bidirectionnel (vert vers l'approche,
    // rouge vers la piste) ; nos feux rayonnent dans tous les sens : on montre
    // le sens préférentiel 05 — seuil 05 vert (+ barres de flanc), extrémité
    // (seuil 23) rouge.
    for k in 0..16 {
        let lat = -RWY_WIDTH / 2.0 + 1.0 + k as f32 * (RWY_WIDTH - 2.0) / 15.0;
        push(THR05 - 1.0, lat, 0.3, Couleur::Vert);
        push(fin + 1.0, lat, 0.3, Couleur::Rouge);
    }
    for s in [-1.0, 1.0] {
        for k in 0..5 {
            push(THR05 - 1.0, s * (RWY_WIDTH / 2.0 + 3.0 + 3.0 * k as f32), 0.4, Couleur::Vert);
        }
    }
    // Rampes d'approche : 05 (900 m + barre à 300 m), 23 (420 m).
    for (seuil, sens, longueur) in [(THR05, 1.0, 900.0), (fin, -1.0, 420.0)] {
        let mut d = 30.0;
        while d <= longueur {
            for k in -2..=2 {
                push(seuil - sens * d, k as f32 * 1.0, 1.0, Couleur::Blanc);
            }
            if (d - 300.0).abs() < 1.0 {
                for s in [-1.0, 1.0] {
                    for k in 1..=10 {
                        push(seuil - sens * d, s * (2.0 + 1.5 * k as f32), 1.0, Couleur::Blanc);
                    }
                }
            }
            d += 30.0;
        }
    }
    f
}

/// Feux des voies de circulation (OSM) : bords bleus (60 m) et axe vert (30 m),
/// hors de la bande de piste.
pub(crate) fn feux_voies() -> Vec<Point> {
    let mut f = Vec::new();
    let geo = crate::aerodrome::geometrie();
    for v in &geo.voies {
        let pts: Vec<Vec2> = v.axe.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        let mut s_tot = 0.0;
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let l = a.distance(b);
            if l < 0.1 {
                continue;
            }
            let d = (b - a) / l;
            let n = Vec2::new(-d.y, d.x);
            let mut s = (30.0 - s_tot % 30.0) % 30.0;
            while s < l {
                let p = a + d * s;
                let (al, la) = crate::aerodrome::ned_to_rwy(p.y, p.x);
                if !(al.abs() < RWY_LEN / 2.0 + 60.0 && la.abs() < RWY_WIDTH / 2.0 + 30.0) {
                    f.push(Point { p, h: 0.05, c: Couleur::Vert });
                    if ((s_tot + s) / 30.0).round() as i32 % 2 == 0 {
                        for k in [-1.0, 1.0] {
                            f.push(Point { p: p + n * k * (v.largeur / 2.0 + 1.0), h: 0.3, c: Couleur::Bleu });
                        }
                    }
                }
                s += 30.0;
            }
            s_tot += l;
        }
    }
    f
}

/// Matériaux des feux (un par couleur) : intensité selon la nuit.
#[derive(Resource)]
pub(crate) struct MateriauxFeux(Vec<(Couleur, Handle<StandardMaterial>)>);

pub(crate) fn setup_balisage(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let couleurs = [Couleur::Blanc, Couleur::Jaune, Couleur::Rouge, Couleur::Vert, Couleur::Bleu];
    let mats: Vec<_> = couleurs
        .iter()
        .map(|&c| {
            let [r, g, b] = c.rgb();
            (c, materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), unlit: true, ..default() }))
        })
        .collect();
    let globe = meshes.add(Sphere::new(0.5).mesh().ico(1).expect("icosphère"));
    let mut n = 0;
    for pt in feux_piste().into_iter().chain(feux_voies()) {
        let mat = mats.iter().find(|(c, _)| *c == pt.c).map(|(_, m)| m.clone()).unwrap();
        // Rampe d'approche hors de l'aérodrome : sur le relief.
        let sol = if pt.h >= 1.0 { terrain_mesh_height(pt.p.y, pt.p.x) } else { FIELD_ELEV_M };
        let taille = if pt.h < 0.1 { 0.35 } else { 0.45 };
        commands.spawn((
            Mesh3d(globe.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(pt.p.x, sol + 0.15 + pt.h, -pt.p.y).with_scale(Vec3::splat(taille)),
            Feu(taille),
            NotShadowCaster,
            NotShadowReceiver,
        ));
        n += 1;
    }
    info!("balisage FCBB : {n} feux");
    commands.insert_resource(MateriauxFeux(mats));
}

/// Taille apparente minimale (rad) d'un feu : ~2,5 pixels.
const ANGLE_MIN: f32 = 0.0021;

/// Taille affichée d'un feu à la distance `d` : au moins `ANGLE_MIN` à l'écran.
pub(crate) fn taille_feu(base: f32, d: f32) -> f32 {
    base.max(d * ANGLE_MIN)
}

/// Grossit les feux lointains et règle leur intensité (de jour ils restent
/// visibles mais pâles ; de nuit, éclatants).
pub(crate) fn maj_balisage(
    clock: Res<GameClock>,
    mats: Option<Res<MateriauxFeux>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mut feux: Query<(&Feu, &mut Transform), Without<Papi>>,
    mut papis: Query<(&mut Transform, &GlobalTransform), (With<Papi>, Without<Feu>)>,
    mut avant: Local<Option<f32>>,
) {
    let Ok(cam) = cam.get_single() else { return };
    let c = cam.translation();
    for (f, mut t) in &mut feux {
        let s = taille_feu(f.0, t.translation.distance(c));
        if (t.scale.x - s).abs() > 0.02 * s {
            t.scale = Vec3::splat(s);
        }
    }
    // PAPI (boîtier de 1,4 m) : idem, grossi au-delà de ~700 m.
    for (mut t, g) in &mut papis {
        let s = (taille_feu(1.4, g.translation().distance(c)) / 1.4).max(1.0);
        if (t.scale.x - s).abs() > 0.02 * s {
            t.scale = Vec3::splat(s);
        }
    }
    let n = nuit(clock.hours);
    if avant.is_some_and(|a| (a - n).abs() < 0.02) {
        return;
    }
    *avant = Some(n);
    let Some(mats) = mats else { return };
    let k = 0.55 + 0.45 * n;
    for (couleur, h) in &mats.0 {
        if let Some(m) = materials.get_mut(h) {
            let [r, g, b] = couleur.rgb();
            m.base_color = Color::srgb(r * k, g * k, b * k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balisage_de_piste_complet() {
        let f = feux_piste();
        let compte = |c: Couleur| f.iter().filter(|p| p.c == c).count();
        assert!(compte(Couleur::Vert) >= 16 + 2 * 5, "seuil 05 + barres de flanc");
        assert!(compte(Couleur::Rouge) >= 16 + 20, "extrémité + fin d'axe");
        assert!(compte(Couleur::Jaune) >= 2 * 9, "600 derniers mètres");
        assert!(compte(Couleur::Blanc) > 400);
        // Le dernier feu d'axe (côté 23) est rouge.
        let (_, lat_ok) = (0, f.iter().any(|p| p.c == Couleur::Rouge && p.h < 0.1));
        assert!(lat_ok);
    }

    #[test]
    fn feux_des_voies_hors_de_la_piste() {
        let f = feux_voies();
        assert!(f.iter().any(|p| p.c == Couleur::Bleu) && f.iter().any(|p| p.c == Couleur::Vert));
        for p in &f {
            let (al, la) = crate::aerodrome::ned_to_rwy(p.p.y, p.p.x);
            assert!(!(al.abs() < RWY_LEN / 2.0 && la.abs() < RWY_WIDTH / 2.0), "feu de voie sur la piste");
        }
    }

    #[test]
    fn feux_visibles_de_loin() {
        assert_eq!(taille_feu(0.45, 50.0), 0.45);
        assert!((taille_feu(0.45, 5000.0) - 10.5).abs() < 0.01);
    }
}
