//! Profil vertical du terrain devant l'avion et alerte relief (TAWS), dans
//! l'esprit d'Air Navigation Pro : une coupe du relief le long de la route sol,
//! la trajectoire prévue (selon la vitesse verticale actuelle), et un code
//! couleur qui passe à l'ambre puis au rouge là où le relief se rapproche
//! dangereusement. L'alerte sonore est remplacée par un bandeau clignotant.
//!
//! Touche S : afficher / masquer. Le panneau apparaît aussi tout seul dès
//! qu'une alerte relief est active.

use bevy::prelude::*;

use crate::carte_nav::{image, Toile, Vue};
use crate::flight::Sim;
use crate::input::SimCommand;
use crate::pages::{AppState, UiFonts};
use crate::world::{terrain_height, FIELD_ELEV_M};

const FT_PAR_M: f32 = 3.280_84;
/// Portée affichée devant l'avion (m) — échelle fixe (≈ 15 NM).
const PORTEE_M: f32 = 27_780.0;
/// Taille de l'image du profil (px).
const PW: u32 = 560;
const PH: u32 = 168;
/// Marge de garde sol : alerte « attention » et alerte « relief » (m).
const GARDE_ATTENTION: f32 = 150.0;
const GARDE_RELIEF: f32 = 60.0;

pub(crate) struct ProfilVerticalPlugin;

impl Plugin for ProfilVerticalPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ProfilVertical::default())
            .add_systems(OnEnter(AppState::Flight), spawn)
            .add_systems(Update, (touche, maj).chain().run_if(in_state(AppState::Flight)));
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Alerte {
    #[default]
    Aucune,
    Attention,
    Relief,
}

#[derive(Resource)]
pub(crate) struct ProfilVertical {
    /// Affichage demandé par le pilote (touche S).
    demande: bool,
    alerte: Alerte,
    image: Handle<Image>,
    timer: Timer,
    clignote: f32,
}

impl ProfilVertical {
    /// Niveau d'alerte relief (0 aucune, 1 attention, 2 relief) — lu par `alarmes.rs`.
    pub(crate) fn niveau_alerte(&self) -> u8 {
        match self.alerte {
            Alerte::Aucune => 0,
            Alerte::Attention => 1,
            Alerte::Relief => 2,
        }
    }
}

impl Default for ProfilVertical {
    fn default() -> Self {
        Self { demande: false, alerte: Alerte::Aucune, image: Handle::default(), timer: Timer::from_seconds(0.12, TimerMode::Repeating), clignote: 0.0 }
    }
}

#[derive(Component)]
pub(crate) struct Racine;
#[derive(Component)]
struct Bandeau;
#[derive(Component)]
struct Vignette;

fn vue() -> Vue {
    Vue { e0: 0.0, e1: 1.0, n0: 0.0, n1: 1.0, w: PW, h: PH }
}

fn spawn(mut commands: Commands, fonts: Res<UiFonts>, mut pv: ResMut<ProfilVertical>, mut images: ResMut<Assets<Image>>) {
    pv.image = images.add(image(&vue(), vec![0; (PW * PH * 4) as usize]));
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-(PW as f32) / 2.0)),
                width: Val::Px(PW as f32),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor(Color::srgb(0.12, 0.12, 0.14)),
            BackgroundColor(Color::srgb(0.05, 0.06, 0.08)),
            Visibility::Hidden,
            StateScoped(AppState::Flight),
            Racine,
        ))
        .with_children(|r| {
            r.spawn((
                Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), ..default() },
                Text::new(""),
                police(13.0),
                TextColor(Color::srgb(0.85, 1.0, 0.85)),
                Bandeau,
            ));
            r.spawn((Node { width: Val::Px(PW as f32), height: Val::Px(PH as f32), ..default() }, ImageNode::new(pv.image.clone()), Vignette));
        });
}

fn touche(mut ev: EventReader<SimCommand>, mut pv: ResMut<ProfilVertical>) {
    for e in ev.read() {
        if *e == SimCommand::ProfilVertical {
            pv.demande = !pv.demande;
        }
    }
}

/// Direction sol unitaire (nord, est) : route si l'avion avance, sinon cap.
fn direction(s: &fdm::State) -> (f32, f32) {
    let v = s.velocity;
    let gs = v.x.hypot(v.y);
    if gs > 5.0 {
        (v.x / gs, v.y / gs)
    } else {
        let h = s.heading_deg().to_radians();
        (h.cos(), h.sin())
    }
}

/// Garde sol minimale (m) dans les `look` premiers mètres de la route, en
/// tenant compte de la pente de montée/descente actuelle. Négatif = sous le sol.
fn garde_min(s: &Sim, look: f32) -> f32 {
    let st = &s.0.state;
    let pos = st.position_arr();
    let (dn, de) = direction(st);
    let v = st.velocity;
    let gs = v.x.hypot(v.y).max(1.0);
    let pente = st.vertical_speed() / gs; // m d'altitude par m parcouru
    let mut mini = f32::MAX;
    let n = 60;
    for i in 1..=n {
        let d = look * i as f32 / n as f32;
        let alt = st.altitude() + pente * d;
        let h = terrain_height(pos[0] + dn * d, pos[1] + de * d);
        mini = mini.min(alt - h);
    }
    mini
}

/// Remplit une colonne verticale `x` de `y0` (haut) au bas de l'image.
fn colonne(t: &mut Toile, x: i32, y0: i32, col: [f32; 3]) {
    for y in y0.max(0)..PH as i32 {
        t.melanger(x, y, col, 1.0);
    }
}

#[allow(clippy::type_complexity)]
fn maj(
    time: Res<Time>,
    sim: Res<Sim>,
    mut pv: ResMut<ProfilVertical>,
    mut images: ResMut<Assets<Image>>,
    mut racine: Query<&mut Visibility, With<Racine>>,
    mut bandeau: Query<(&mut Text, &mut TextColor), With<Bandeau>>,
) {
    // Alerte relief : évaluée en continu (même panneau masqué), hors du voisinage
    // immédiat de la piste pour ne pas crier à chaque atterrissage normal.
    let st = &sim.0.state;
    let pos = st.position_arr();
    let v = st.velocity;
    let gs = v.x.hypot(v.y);
    let look = (gs * 75.0).clamp(2000.0, PORTEE_M);
    // Approche de l'une ou l'autre piste : pas d'alerte relief.
    let en_approche = [crate::aerodrome::Piste::P05, crate::aerodrome::Piste::P23].into_iter().any(|p| {
        let app = crate::aerodrome::approche(p, pos[0], pos[1], st.altitude());
        app.to_td < 9000.0 && app.to_td > -2000.0 && app.lat.abs() < 2000.0
    });
    let garde = garde_min(&sim, look);
    pv.alerte = if sim.0.telemetry.on_ground || en_approche {
        Alerte::Aucune
    } else if garde < GARDE_RELIEF {
        Alerte::Relief
    } else if garde < GARDE_ATTENTION {
        Alerte::Attention
    } else {
        Alerte::Aucune
    };

    let visible = pv.demande || pv.alerte != Alerte::Aucune;
    for mut vis in &mut racine {
        vis.set_if_neq(if visible { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !visible {
        return;
    }
    pv.clignote += time.delta_secs();

    // Redessin limité (quelques images par seconde) : économise les téléversements de texture.
    pv.timer.tick(time.delta());
    if pv.timer.just_finished() {
        redessiner(&sim, &pv, &mut images);
    }

    // Bandeau de texte.
    let (dn, de) = direction(st);
    let mut relief_max = FIELD_ELEV_M;
    for i in 0..=30 {
        let d = PORTEE_M * i as f32 / 30.0;
        relief_max = relief_max.max(terrain_height(pos[0] + dn * d, pos[1] + de * d));
    }
    let (txt, col) = match pv.alerte {
        Alerte::Relief => ("⚠ RELIEF DEVANT — MONTER".to_string(), Color::srgb(1.0, 0.30, 0.25)),
        Alerte::Attention => ("△ Relief proche devant — surveiller l'altitude".to_string(), Color::srgb(1.0, 0.75, 0.25)),
        Alerte::Aucune => (
            format!(
                "Profil vertical sur 15 NM · relief max devant {:.0} ft · garde sol {:.0} ft (touche S)",
                relief_max * FT_PAR_M,
                garde * FT_PAR_M
            ),
            Color::srgb(0.85, 1.0, 0.85),
        ),
    };
    // Clignotement du bandeau d'alerte.
    let on = pv.alerte == Alerte::Aucune || (pv.clignote * 2.0).fract() < 0.6;
    for (mut t, mut c) in &mut bandeau {
        if t.0 != txt {
            t.0 = txt.clone();
        }
        c.0 = if on { col } else { Color::srgb(0.25, 0.25, 0.28) };
    }
}

fn redessiner(sim: &Sim, pv: &ProfilVertical, images: &mut Assets<Image>) {
    let st = &sim.0.state;
    let pos = st.position_arr();
    let (dn, de) = direction(st);
    let v = st.velocity;
    let gs = v.x.hypot(v.y).max(1.0);
    let pente = st.vertical_speed() / gs;

    // Échantillons de relief et altitude prévue le long de la route.
    let mut terr = [0.0f32; PW as usize];
    let mut alt_prevue = [0.0f32; PW as usize];
    for x in 0..PW as usize {
        let d = PORTEE_M * x as f32 / (PW - 1) as f32;
        terr[x] = terrain_height(pos[0] + dn * d, pos[1] + de * d);
        alt_prevue[x] = st.altitude() + pente * d;
    }
    // Échelle verticale : englobe relief, altitude actuelle et trajectoire prévue.
    let mut ymin = st.altitude();
    let mut ymax = st.altitude();
    for x in 0..PW as usize {
        ymin = ymin.min(terr[x]).min(alt_prevue[x]);
        ymax = ymax.max(terr[x]).max(alt_prevue[x]);
    }
    ymin -= 80.0;
    ymax += 150.0;
    let span = (ymax - ymin).max(50.0);
    let to_y = |alt: f32| PH as f32 - 6.0 - (alt - ymin) / span * (PH as f32 - 12.0);

    let mut t = Toile::new(PW, PH);
    t.tout([0.05, 0.06, 0.08]);
    // Grille d'altitude tous les 500 ft.
    let pas = 500.0 / FT_PAR_M;
    let mut a = (ymin / pas).ceil() * pas;
    while a < ymax {
        let y = to_y(a);
        t.trait_(Vec2::new(0.0, y), Vec2::new(PW as f32, y), 1.0, [0.14, 0.17, 0.21], 1.0, Some((4.0, 6.0)));
        a += pas;
    }
    // Traits verticaux tous les 5 NM.
    let nm5 = 5.0 * 1852.0 / PORTEE_M * PW as f32;
    let mut xx = nm5;
    while xx < PW as f32 {
        t.trait_(Vec2::new(xx, 0.0), Vec2::new(xx, PH as f32), 1.0, [0.14, 0.17, 0.21], 1.0, Some((4.0, 6.0)));
        xx += nm5;
    }
    // Relief rempli, colonne par colonne, coloré selon la garde sol prévue.
    for x in 0..PW as usize {
        let garde = alt_prevue[x] - terr[x];
        let col = if garde < GARDE_RELIEF {
            [0.80, 0.14, 0.11]
        } else if garde < GARDE_ATTENTION {
            [0.85, 0.62, 0.14]
        } else {
            [0.34, 0.29, 0.20]
        };
        colonne(&mut t, x as i32, to_y(terr[x]) as i32, col);
    }
    // Trajectoire prévue (ligne cyan) et palier de l'altitude actuelle (tireté).
    for x in 1..PW as usize {
        t.trait_(Vec2::new((x - 1) as f32, to_y(alt_prevue[x - 1])), Vec2::new(x as f32, to_y(alt_prevue[x])), 2.0, [0.20, 0.85, 0.95], 1.0, None);
    }
    let y_alt = to_y(st.altitude());
    t.trait_(Vec2::new(0.0, y_alt), Vec2::new(PW as f32, y_alt), 1.0, [0.55, 0.75, 0.85], 1.0, Some((7.0, 6.0)));
    // Avion à gauche.
    t.disque(Vec2::new(6.0, y_alt), 4.0, [0.98, 0.98, 0.20], 1.0);

    if let Some(img) = images.get_mut(&pv.image) {
        img.data = t.octets();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pas_d_alerte_en_palier_tres_haut() {
        // 3 000 m au-dessus du terrain, en palier : aucune menace de relief.
        let st = fdm::State::level_flight(FIELD_ELEV_M + 3000.0, 50.0);
        let s = Sim(fdm::Simulation::new(crate::fleet::aircraft("C172"), st));
        assert!(garde_min(&s, PORTEE_M) > GARDE_ATTENTION);
    }

    #[test]
    fn garde_faible_proche_du_sol() {
        // 20 m au-dessus du terrain, en palier : garde très faible.
        let st = fdm::State::level_flight(FIELD_ELEV_M + 20.0, 50.0);
        let s = Sim(fdm::Simulation::new(crate::fleet::aircraft("C172"), st));
        assert!(garde_min(&s, 5000.0) < GARDE_RELIEF);
    }
}
