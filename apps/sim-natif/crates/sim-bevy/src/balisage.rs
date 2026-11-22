//! Balisage lumineux de FCBB, selon l'OACI (Annexe 14, piste avec approche de
//! précision CAT I) :
//!
//! - **bords de piste** : blancs tous les 60 m, jaunes sur les 600 derniers
//!   mètres (sens 05) ;
//! - **axe de piste** : tous les 15 m, blancs ; alternés rouge/blanc de 900 à
//!   300 m de la fin, rouges sur les 300 derniers mètres ;
//! - **zone de toucher** (piste 05) : barrettes blanches de 3 feux de part et
//!   d'autre de l'axe, tous les 30 m sur 900 m ;
//! - **seuils et extrémités bidirectionnels** : chaque rangée est verte vue
//!   par l'avion qui arrive et rouge vue par celui qui roule vers la fin de
//!   piste ; barres de flanc vertes aux deux seuils ; bords jaunes et codage
//!   rouge/blanc de l'axe sur la fin de piste, DANS CHAQUE SENS (05 et 23) ;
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

use crate::aerodrome::{rwy_to_ned, Papi, rwy_len, rwy_width, thr05};
use crate::camera::ChaseCam;
use crate::world::{nuit, terrain_mesh_height, GameClock, field_elev};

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
    /// Feu unidirectionnel vu de dos : rien.
    Eteint,
}

impl Couleur {
    fn rgb(self) -> [f32; 3] {
        match self {
            Couleur::Blanc => [1.0, 0.93, 0.80],
            Couleur::Jaune => [1.0, 0.75, 0.15],
            Couleur::Rouge => [1.0, 0.06, 0.04],
            Couleur::Vert => [0.10, 1.0, 0.35],
            Couleur::Bleu => [0.15, 0.30, 1.0],
            Couleur::Eteint => [0.0, 0.0, 0.0],
        }
    }
}

/// Un feu : position (est, nord), hauteur au-dessus de la piste, couleur vue
/// dans le sens 05 (`c`) et, pour un feu bidirectionnel, dans le sens 23.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Point {
    pub(crate) p: Vec2,
    pub(crate) h: f32,
    pub(crate) c: Couleur,
    pub(crate) c23: Option<Couleur>,
}

/// Feu bidirectionnel : sa couleur dépend du côté d'où on le regarde.
#[derive(Component)]
pub(crate) struct Bidir {
    along: f32,
    c05: Couleur,
    c23: Couleur,
    /// Côté vu à la dernière image (vrai = depuis le côté 23).
    vu_du_23: Option<bool>,
}

/// Codage de l'axe de piste selon la distance restante jusqu'à la fin (m).
fn couleur_axe(reste: f32, k: i32) -> Couleur {
    if reste < 300.0 || (reste < 900.0 && k % 2 == 1) {
        Couleur::Rouge
    } else {
        Couleur::Blanc
    }
}

fn rwy(along: f32, lat: f32) -> Vec2 {
    let (n, e) = rwy_to_ned(along, lat);
    Vec2::new(e, n)
}

/// Tous les feux de piste et d'approche (repère monde).
pub(crate) fn feux_piste() -> Vec<Point> {
    let mut f = Vec::new();
    let fin = -thr05(); // extrémité (seuil 23)
    // `c` : couleur vue dans le sens 05 ; `c23` : dans le sens 23 (None = idem).
    let mut push2 = |along: f32, lat: f32, h: f32, c: Couleur, c23: Option<Couleur>| f.push(Point { p: rwy(along, lat), h, c, c23 });
    let bord = rwy_width() / 2.0 + 1.5;
    // Bords : 60 m, jaunes sur les 600 derniers mètres DU SENS DE ROULEMENT.
    let n = (rwy_len() / 60.0).round() as i32;
    for i in 0..=n {
        let a = thr05() + i as f32 * rwy_len() / n as f32;
        let c05 = if fin - a < 600.0 { Couleur::Jaune } else { Couleur::Blanc };
        let c23 = if a - thr05() < 600.0 { Couleur::Jaune } else { Couleur::Blanc };
        push2(a, -bord, 0.35, c05, Some(c23));
        push2(a, bord, 0.35, c05, Some(c23));
    }
    // Axe : 15 m (encastrés), codage de fin de piste dans chaque sens.
    let mut a = thr05() + 7.5;
    let mut k = 0;
    while a < fin {
        push2(a, 0.0, 0.05, couleur_axe(fin - a, k), Some(couleur_axe(a - thr05(), k + 1)));
        a += 15.0;
        k += 1;
    }
    // Zones de toucher (05 et 23) : barrettes de 3 feux tous les 30 m sur
    // 900 m, unidirectionnelles (invisibles de dos).
    for (seuil, sens) in [(thr05(), 1.0), (fin, -1.0)] {
        let mut d = 60.0;
        while d < 900.0 {
            for s in [-1.0, 1.0] {
                for k in 0..3 {
                    let (c05, c23) = if sens > 0.0 { (Couleur::Blanc, Couleur::Eteint) } else { (Couleur::Eteint, Couleur::Blanc) };
                    push2(seuil + sens * d, s * (9.0 + 1.5 * k as f32), 0.05, c05, Some(c23));
                }
            }
            d += 30.0;
        }
    }
    // Seuils / extrémités BIDIRECTIONNELS : vert vu de l'approche, rouge vu
    // de la piste. Venant par la 05 : vert au seuil 05, rouge au bout (23) ;
    // venant par la 23 : l'inverse.
    for k in 0..16 {
        let lat = -rwy_width() / 2.0 + 1.0 + k as f32 * (rwy_width() - 2.0) / 15.0;
        push2(thr05() - 1.0, lat, 0.3, Couleur::Vert, Some(Couleur::Rouge));
        push2(fin + 1.0, lat, 0.3, Couleur::Rouge, Some(Couleur::Vert));
    }
    // Barres de flanc vertes aux deux seuils (vers leur approche seulement).
    for s in [-1.0, 1.0] {
        for k in 0..5 {
            let lat = s * (rwy_width() / 2.0 + 3.0 + 3.0 * k as f32);
            push2(thr05() - 1.0, lat, 0.4, Couleur::Vert, Some(Couleur::Eteint));
            push2(fin + 1.0, lat, 0.4, Couleur::Eteint, Some(Couleur::Vert));
        }
    }
    let mut push = |along: f32, lat: f32, h: f32, c: Couleur| f.push(Point { p: rwy(along, lat), h, c, c23: None });
    // Rampes d'approche : 05 (900 m + barre à 300 m), 23 (420 m).
    for (seuil, sens, longueur) in [(thr05(), 1.0, 900.0), (fin, -1.0, 420.0)] {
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
                if !(al.abs() < rwy_len() / 2.0 + 60.0 && la.abs() < rwy_width() / 2.0 + 30.0) {
                    f.push(Point { p, h: 0.05, c: Couleur::Vert, c23: None });
                    if ((s_tot + s) / 30.0).round() as i32 % 2 == 0 {
                        for k in [-1.0, 1.0] {
                            f.push(Point { p: p + n * k * (v.largeur / 2.0 + 1.0), h: 0.3, c: Couleur::Bleu, c23: None });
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
        let mat = mats.iter().find(|(c, _)| *c == pt.c).map(|(_, m)| m.clone()).unwrap_or_else(|| mats[0].1.clone());
        // Rampe d'approche hors de l'aérodrome : sur le relief.
        let sol = if pt.h >= 1.0 { terrain_mesh_height(pt.p.y, pt.p.x) } else { field_elev() };
        let taille = if pt.h < 0.1 { 0.35 } else { 0.45 };
        let mut e = commands.spawn((
            Mesh3d(globe.clone()),
            MeshMaterial3d(mat),
            Name::new("Feu de balisage"),
            Transform::from_xyz(pt.p.x, sol + 0.15 + crate::aerodrome::REVETEMENT + pt.h, -pt.p.y).with_scale(Vec3::splat(taille)),
            Feu(taille),
            NotShadowCaster,
            NotShadowReceiver,
        ));
        if let Some(c23) = pt.c23 {
            let (along, _) = crate::aerodrome::ned_to_rwy(pt.p.y, pt.p.x);
            e.insert(Bidir { along, c05: pt.c, c23, vu_du_23: None });
        }
        n += 1;
    }
    info!("balisage {} : {n} feux", crate::region::r().oaci);
    commands.insert_resource(MateriauxFeux(mats));
}

/// Feux bidirectionnels : couleur selon le côté d'où regarde la caméra (le
/// long de l'axe de piste), feu éteint s'il est unidirectionnel et vu de dos.
pub(crate) fn maj_bidir(
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    mats: Option<Res<MateriauxFeux>>,
    mut feux: Query<(&mut Bidir, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility)>,
) {
    let (Ok(cam), Some(mats)) = (cam.get_single(), mats) else { return };
    let c = cam.translation();
    let (cam_along, _) = crate::aerodrome::ned_to_rwy(-c.z, c.x);
    for (mut b, mut m, mut v) in &mut feux {
        let du_23 = cam_along > b.along;
        if b.vu_du_23 == Some(du_23) {
            continue;
        }
        b.vu_du_23 = Some(du_23);
        let couleur = if du_23 { b.c23 } else { b.c05 };
        if couleur == Couleur::Eteint {
            *v = Visibility::Hidden;
        } else {
            *v = Visibility::Inherited;
            if let Some((_, h)) = mats.0.iter().find(|(k, _)| *k == couleur) {
                m.0 = h.clone();
            }
        }
    }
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
    fn seuils_bidirectionnels() {
        let f = feux_piste();
        let seuil = |along: f32| {
            f.iter().filter(move |p| {
                let (a, l) = crate::aerodrome::ned_to_rwy(p.p.y, p.p.x);
                (a - along).abs() < 1.5 && l.abs() < rwy_width() / 2.0
            })
        };
        // Venant par la 05 : seuil 05 vert, bout de piste rouge ; par la 23 : l'inverse.
        assert!(seuil(thr05() - 1.0).all(|p| p.c == Couleur::Vert && p.c23 == Some(Couleur::Rouge)));
        assert!(seuil(-thr05() + 1.0).all(|p| p.c == Couleur::Rouge && p.c23 == Some(Couleur::Vert)));
        // Bords jaunes sur les 600 derniers mètres dans chaque sens.
        assert!(f.iter().any(|p| p.c == Couleur::Blanc && p.c23 == Some(Couleur::Jaune)));
        assert!(f.iter().any(|p| p.c == Couleur::Jaune && p.c23 == Some(Couleur::Blanc)));
    }

    #[test]
    fn feux_des_voies_hors_de_la_piste() {
        let f = feux_voies();
        assert!(f.iter().any(|p| p.c == Couleur::Bleu) && f.iter().any(|p| p.c == Couleur::Vert));
        for p in &f {
            let (al, la) = crate::aerodrome::ned_to_rwy(p.p.y, p.p.x);
            assert!(!(al.abs() < rwy_len() / 2.0 && la.abs() < rwy_width() / 2.0), "feu de voie sur la piste");
        }
    }

    #[test]
    fn feux_visibles_de_loin() {
        assert_eq!(taille_feu(0.45, 50.0), 0.45);
        assert!((taille_feu(0.45, 5000.0) - 10.5).abs() < 0.01);
    }
}
