//! Carte mobile en vol, comme sur un GPS aéronautique : la carte de
//! navigation centrée sur l'avion (nord en haut), la route du plan de vol,
//! les espaces aériens, balises et fréquences, et un bandeau de données
//! (vitesse sol, route, altitude, prochain point, espace aérien traversé).
//!
//! Touche Y : rayon de 6 km → 12 km → 25 km → fermée.

use bevy::prelude::*;

use crate::carte_nav::{Cartes, Style, NAV};
use crate::flight::Sim;
use crate::input::SimCommand;
use crate::pages::{AppState, UiFonts};
use crate::plan_vol::{RouteActive, CTR_RAYON_M, ZONES};

pub(crate) struct CarteVolPlugin;

impl Plugin for CarteVolPlugin {
    fn build(&self, app: &mut App) {
        // `ACADEMIE_CARTE_VOL=1|2|3` : carte ouverte au démarrage (captures).
        let zoom = std::env::var("ACADEMIE_CARTE_VOL").ok().and_then(|v| v.parse().ok()).unwrap_or(0usize).min(RAYONS.len() - 1);
        app.insert_resource(CarteVol { zoom })
            .add_systems(OnEnter(AppState::Flight), spawn_carte)
            .add_systems(Update, (touche, maj_carte).chain().run_if(in_state(AppState::Flight)));
    }
}

/// Rayons d'affichage (m) ; 0 = carte fermée.
const RAYONS: [f32; 4] = [0.0, 6000.0, 12000.0, 25000.0];
/// Taille de la carte à l'écran (px).
const TAILLE: f32 = 340.0;

#[derive(Resource, Default)]
pub(crate) struct CarteVol {
    pub(crate) zoom: usize,
}

#[derive(Component)]
struct Racine;
#[derive(Component)]
struct Fond;
#[derive(Component)]
struct Avion;
#[derive(Component)]
struct Bandeau;
#[derive(Component)]
struct Repere(Vec2);

fn spawn_carte(mut commands: Commands, fonts: Res<UiFonts>, cartes: Res<Cartes>) {
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                right: Val::Px(16.0),
                width: Val::Px(TAILLE),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(3.0)),
                ..default()
            },
            BorderColor(Color::srgb(0.12, 0.12, 0.14)),
            BackgroundColor(Color::srgb(0.06, 0.07, 0.09)),
            Visibility::Hidden,
            StateScoped(AppState::Flight),
            Racine,
        ))
        .with_children(|r| {
            // Bandeau de données en haut (le bas de l'écran est pris par les instruments).
            r.spawn((
                Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)), ..default() },
                Text::new(""),
                police(12.0),
                TextColor(Color::srgb(0.85, 1.0, 0.85)),
                Bandeau,
            ));
            r.spawn((Node { width: Val::Px(TAILLE - 6.0), height: Val::Px(TAILLE - 6.0), overflow: Overflow::clip(), ..default() }, ImageNode::new(cartes.nav.clone()), Fond))
                .with_children(|c| {
                    for e in crate::carte_nav::etiquettes_nav() {
                        if e.style == Style::Echelle {
                            continue;
                        }
                        let col = match e.style {
                            Style::Interdit => Color::srgb(0.75, 0.04, 0.04),
                            Style::Aerodrome => Color::srgb(0.55, 0.03, 0.38),
                            Style::Lieu => Color::srgb(0.10, 0.10, 0.12),
                            _ => Color::srgb(0.04, 0.16, 0.55),
                        };
                        c.spawn((
                            Node { position_type: PositionType::Absolute, ..default() },
                            Text::new(e.texte),
                            police(10.5),
                            TextColor(col),
                            Repere(e.pos),
                        ));
                    }
                    c.spawn((
                        Node { position_type: PositionType::Absolute, ..default() },
                        Text::new("▲"),
                        police(22.0),
                        TextColor(Color::srgb(0.02, 0.02, 0.02)),
                        Avion,
                    ));
                });
        });
}

fn touche(mut ev: EventReader<SimCommand>, mut c: ResMut<CarteVol>) {
    for e in ev.read() {
        if *e == SimCommand::CarteVol {
            c.zoom = (c.zoom + 1) % RAYONS.len();
        }
    }
}

/// Flèche (8 directions) pour une route en degrés.
fn fleche(route: f32) -> &'static str {
    ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][(((route + 22.5).rem_euclid(360.0)) / 45.0) as usize % 8]
}

/// Espace aérien traversé (texte) et alerte (zone interdite).
pub(crate) fn espace_aerien(pos: [f32; 2], hauteur_m: f32) -> (String, bool) {
    for (nom, lat, lon, r, interdite) in ZONES {
        let (zn, ze) = crate::region::geo_to_local(lat, lon);
        if (pos[0] - zn).hypot(pos[1] - ze) < r {
            return (format!("Dans {nom} ({})", if interdite { "INTERDITE" } else { "dangereuse, voir TWR" }), interdite);
        }
    }
    let (lat, lon) = crate::plan_vol::vers_geo(pos);
    if crate::atlas::pays_de(lat, lon) == Some("CD") {
        return ("FIR KINSHASA (R. D. Congo) — hors plan de vol !".into(), true);
    }
    let v = crate::instruments::VOR_NE;
    if (pos[0] - v[0]).hypot(pos[1] - v[1]) < CTR_RAYON_M && hauteur_m < 900.0 {
        return (format!("CTR {} (D) · TWR 118.7", crate::region::r().atc.to_uppercase()), false);
    }
    (format!("Classe G · {} INFO", crate::region::r().atc.to_uppercase()), false)
}

#[allow(clippy::too_many_arguments)]
fn maj_carte(
    carte: Res<CarteVol>,
    sim: Res<Sim>,
    route: Res<RouteActive>,
    mut cartes: ResMut<Cartes>,
    mut images: ResMut<Assets<Image>>,
    mut racine: Query<&mut Visibility, With<Racine>>,
    mut fond: Query<&mut ImageNode, With<Fond>>,
    mut reperes: Query<(&Repere, &mut Node, &mut Visibility), (Without<Racine>, Without<Avion>)>,
    mut avion: Query<(&mut Node, &mut Text), (With<Avion>, Without<Repere>)>,
    mut bandeau: Query<(&mut Text, &mut TextColor), (With<Bandeau>, Without<Avion>, Without<Repere>)>,
) {
    let ouvert = carte.zoom > 0;
    for mut v in &mut racine {
        v.set_if_neq(if ouvert { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !ouvert {
        return;
    }
    // Route du vol en cours sur la carte (magenta).
    let mut trace = vec![[0.0, 0.0]];
    trace.extend(route.points.iter().map(|p| p.1));
    cartes.mettre_a_jour(&mut images, &trace);

    let s = &sim.0.state;
    let pos = [s.position.x, s.position.y];
    let (iw, ih) = (NAV.w as f32, NAV.h as f32);
    let m_par_px = (NAV.e1 - NAV.e0) / iw;
    let demi = RAYONS[carte.zoom] / m_par_px;
    let c = NAV.vers_frac(pos) * Vec2::new(iw, ih);
    // Fenêtre dans l'image, gardée dans ses bords (l'avion se décentre alors).
    let min = Vec2::new((c.x - demi).clamp(0.0, (iw - 2.0 * demi).max(0.0)), (c.y - demi).clamp(0.0, (ih - 2.0 * demi).max(0.0)));
    let cote = 2.0 * demi;
    for mut img in &mut fond {
        if img.image != cartes.nav {
            img.image = cartes.nav.clone();
        }
        img.rect = Some(Rect::from_corners(min, min + Vec2::splat(cote)));
    }
    let ecran = TAILLE - 6.0;
    let vers_ecran = |p: Vec2| (p - min) / cote * ecran;
    for (r, mut n, mut vis) in &mut reperes {
        let q = vers_ecran(r.0 * Vec2::new(iw, ih));
        let dedans = q.x > -20.0 && q.y > -10.0 && q.x < ecran - 30.0 && q.y < ecran - 20.0;
        vis.set_if_neq(if dedans { Visibility::Inherited } else { Visibility::Hidden });
        n.left = Val::Px(q.x);
        n.top = Val::Px(q.y);
    }
    let v = s.velocity;
    let gs_kt = v.x.hypot(v.y) * 1.943_84;
    let trk = crate::instruments::magnetique(v.y.atan2(v.x).to_degrees());
    for (mut n, mut t) in &mut avion {
        let q = vers_ecran(c);
        n.left = Val::Px(q.x - 8.0);
        n.top = Val::Px(q.y - 14.0);
        let f = if gs_kt > 5.0 { fleche(v.y.atan2(v.x).to_degrees()) } else { "▲" };
        if t.0 != f {
            t.0 = f.into();
        }
    }
    // Bandeau de données.
    let alt_ft = sim.0.indicated_altitude() * 3.280_84;
    let hauteur = s.altitude() - crate::world::field_elev();
    let suivant = match route.guidage(pos) {
        Some((nom, rv, d)) => {
            let ete = if gs_kt > 20.0 { d / gs_kt * 60.0 } else { 0.0 };
            format!("→ {nom}   BRG {:03.0}°   {d:.1} NM   ETE {}:{:02}", crate::instruments::magnetique(rv), ete as i32, ((ete.fract()) * 60.0) as i32)
        }
        None => "Pas de route déposée (plan de vol)".into(),
    };
    let (espace, alerte) = espace_aerien(pos, hauteur);
    let txt = format!(
        "GS {gs_kt:>3.0} kt   TRK {trk:03.0}°   ALT {alt_ft:>5.0} ft   ±{:.0} km (Y)\n{suivant}\n{espace}",
        RAYONS[carte.zoom] / 1000.0
    );
    for (mut t, mut col) in &mut bandeau {
        if t.0 != txt {
            t.0 = txt.clone();
        }
        col.0 = if alerte { Color::srgb(1.0, 0.45, 0.35) } else { Color::srgb(0.85, 1.0, 0.85) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fleches_et_espaces() {
        assert_eq!(fleche(0.0), "↑");
        assert_eq!(fleche(90.0), "→");
        assert_eq!(fleche(225.0), "↙");
        assert_eq!(fleche(350.0), "↑");
        // Sur Maya-Maya, à 300 m sol : dans la CTR de Brazzaville.
        assert!(espace_aerien([0.0, 6000.0], 300.0).0.contains("CTR"));
        // Au-dessus de 900 m sol : hors CTR.
        assert!(!espace_aerien([0.0, 6000.0], 1200.0).0.contains("CTR"));
        // À Kinshasa : alerte frontière.
        let (n, e) = crate::region::geo_to_local(-4.40, 15.42);
        assert!(espace_aerien([n, e], 300.0).1);
    }
}
