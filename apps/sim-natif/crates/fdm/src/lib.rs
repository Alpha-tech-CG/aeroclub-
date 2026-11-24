//! # fdm — Flight Dynamics Model (coeur physique du simulateur)
//!
//! Ce crate ne connait RIEN du rendu 3D. Il ne fait qu'une chose : à partir de
//! l'état d'un avion et de la position des commandes, calculer l'état une
//! fraction de seconde plus tard. C'est exactement ce que fait le coeur de
//! X-Plane ou de MSFS (le reste — graphismes, sons, menus — est "autour").
//!
//! ## La boucle d'un simulateur
//! ```text
//!   commandes (manche, palonnier, gaz)
//!        │
//!        ▼
//!   [ forces & moments aérodynamiques + poussée + gravité ]   ← ce fichier
//!        │
//!        ▼
//!   [ intégration des équations du mouvement 6 DDL ]          ← ce fichier
//!        │
//!        ▼
//!   nouvel état (position, vitesse, attitude, rotation)
//!        │
//!        ▼
//!   [ rendu 3D + instruments ]                                ← crate sim-app
//! ```
//!
//! ## Repères (conventions aéronautiques standard)
//! - **Repère avion (body)** : X = avant (nez), Y = droite (aile droite),
//!   Z = bas (ventre). Rotations : `p` roulis (autour de X), `q` tangage
//!   (autour de Y), `r` lacet (autour de Z).
//! - **Repère monde (NED)** : X = Nord, Y = Est, Z = Bas. L'altitude vaut
//!   donc `-position.z`. La gravité pointe vers +Z.
//!
//! Tout est en unités SI (mètres, m/s, radians, newtons, kg).

use glam::{Quat, Vec3};

mod fichier;
pub use fichier::AircraftDef;

/// Accélération de la pesanteur (m/s²).
pub const G: f32 = 9.80665;

/// Masse volumique du carburant aviation (kg/L, ~essence avgas).
pub const FUEL_DENSITY_KG_PER_L: f32 = 0.72;

// Givrage : constantes du modèle (effets à givre maximal, ice = 1).
/// Vitesse d'accumulation (par seconde) à intensité givrante 1 : ~2 min pour givrer.
const ICE_RATE_PER_S: f32 = 1.0 / 120.0;
/// Vitesse de sublimation (par seconde) hors conditions : ~3 min pour fondre.
const ICE_MELT_PER_S: f32 = 1.0 / 180.0;
/// Perte de portance à givre maximal (−40 %).
const ICE_LIFT_LOSS: f32 = 0.40;
/// Surcroît de traînée parasite (CD) à givre maximal.
const ICE_DRAG: f32 = 0.05;
/// Masse de glace ajoutée à givre maximal (kg).
const ICE_MASS_KG: f32 = 30.0;

// Système électrique.
/// Décharge batterie (par seconde) sur batterie seule : ~5 min pour se vider.
const BATTERY_DRAIN_PER_S: f32 = 1.0 / 300.0;
/// Recharge batterie (par seconde) alternateur en marche : ~2 min pour refaire.
const BATTERY_CHARGE_PER_S: f32 = 1.0 / 120.0;

/// Décalage d'altitude indiquée par hPa de calage (≈ 27 ft près du sol).
pub const METERS_PER_HPA: f32 = 8.23;
/// Pression standard (hPa) au niveau de la mer (atmosphère ISA).
pub const QNH_STANDARD: f32 = 1013.25;

// Réglages du C172 recalés sur le manuel (aussi dans assets/aircraft/C172/avion.toml).
const THRUST_MAX_C172: f32 = 2300.0;
const THRUST_V0_C172: f32 = 91.0;
const THRUST_EXP_C172: f32 = 3.0;
const MU_BRAKE_C172: f32 = 0.15;

/// Paramètres physiques et aérodynamiques d'un avion.
///
/// Les valeurs par défaut (`Aircraft::cessna_172`) décrivent un Cessna 172
/// approximatif. Les coefficients sont des dérivées de stabilité classiques :
/// ce sont les mêmes grandeurs que celles qu'utilise un vrai simulateur, juste
/// simplifiées (pas de compressibilité, effet de sol, souplesse, etc.).
#[derive(Clone, Debug, PartialEq)]
pub struct Aircraft {
    pub mass: f32,       // masse (kg)
    pub wing_area: f32,  // surface alaire S (m²)
    pub wing_span: f32,  // envergure b (m)
    pub chord: f32,      // corde moyenne c (m)
    // Moments d'inertie autour des axes avion (kg·m²).
    pub ixx: f32,
    pub iyy: f32,
    pub izz: f32,
    // Portance : CL = cl0 + cl_alpha·α + cl_q·q̂ + cl_de·δe
    pub cl0: f32,
    pub cl_alpha: f32,
    pub cl_q: f32,
    pub cl_de: f32,
    pub alpha_stall: f32, // incidence de décrochage (rad)
    // Traînée : CD = cd0 + k·CL²
    pub cd0: f32,
    pub k: f32,
    // Force latérale : CY = cy_beta·β + cy_dr·δr
    pub cy_beta: f32,
    pub cy_dr: f32,
    // Moment de tangage : Cm = cm0 + cm_alpha·α + cm_q·q̂ + cm_de·δe
    pub cm0: f32,
    pub cm_alpha: f32,
    pub cm_q: f32,
    pub cm_de: f32,
    // Moment de roulis : Cl = clb·β + clp·p̂ + cl_da·δa
    pub clb: f32,
    pub clp: f32,
    pub cl_da: f32,
    // Moment de lacet : Cn = cnb·β + cnr·r̂ + cn_dr·δr + cn_da·δa
    pub cnb: f32,
    pub cnr: f32,
    pub cn_dr: f32,
    pub cn_da: f32,
    // Moteur/hélice : poussée max statique (N) et vitesse où la poussée s'annule.
    pub thrust_max: f32,
    pub thrust_v0: f32,
    // Forme de la courbe de poussée : T = Tmax·(1 - (v/v0)^n). n = 1 : droite ;
    // n ≈ 2-3 : hélice à pas fixe (poussée presque constante à basse vitesse,
    // qui chute vers la vitesse max).
    pub thrust_exp: f32,
    // Hélice : surface du (des) disque(s) (m²) et coefficient de traînée en
    // moulinet : moteur réduit ou coupé, l'hélice tourne dans le vent et freine.
    pub prop_disk_area: f32,
    pub windmill_cd: f32,
    // Volets : gain de portance et de traînée à pleins volets.
    pub flap_cl: f32,
    pub flap_cd: f32,
    // Train d'atterrissage : points de contact (repère avion, Z vers le bas).
    pub gear: [Vec3; 3],
    pub gear_k: f32,    // raideur ressort (N/m)
    pub gear_c: f32,    // amortissement (N·s/m)
    pub mu_roll: f32,   // frottement de roulement (longitudinal)
    pub mu_brake: f32,  // frottement additionnel au freinage
    pub mu_side: f32,   // frottement latéral (empêche de glisser de côté)
    // Carburant : capacité utilisable (L) et consommation plein gaz (L/h).
    pub fuel_capacity_l: f32,
    pub fuel_burn_lph: f32,
}

impl Aircraft {
    /// Cessna 172 (valeurs approchées, suffisantes pour un vol crédible).
    pub fn cessna_172() -> Self {
        Self {
            // Sans carburant : 1 013 kg + 201 L (145 kg) = 1 158 kg, la masse
            // max du C172S (2 550 lb).
            mass: 1013.0,
            wing_area: 16.2,
            wing_span: 10.9,
            chord: 1.49,
            ixx: 1285.0,
            iyy: 1825.0,
            izz: 2667.0,
            cl0: 0.31,
            cl_alpha: 5.14,
            cl_q: 3.9,
            cl_de: 0.43,
            alpha_stall: 0.28, // ~16°
            cd0: 0.031,
            k: 0.054,
            cy_beta: -0.31,
            cy_dr: 0.187,
            cm0: 0.04,
            cm_alpha: -0.89, // négatif = avion stable en tangage
            cm_q: -12.4,
            cm_de: -1.28,
            clb: -0.089,
            clp: -0.47,
            cl_da: 0.178,
            cnb: 0.065,
            cnr: -0.099,
            cn_dr: -0.0657,
            cn_da: -0.053,
            // Recalé sur le manuel du C172S (16/11/2026) : roulage 293 m,
            // montée 730 ft/min, vitesse max 126 kt (voir tests/vols_de_reference.rs).
            thrust_max: THRUST_MAX_C172,
            thrust_v0: THRUST_V0_C172,
            thrust_exp: THRUST_EXP_C172,
            prop_disk_area: 2.84, // hélice Ø 1,90 m
            windmill_cd: 0.15,
            flap_cl: 0.9,
            flap_cd: 0.08,
            gear: [
                Vec3::new(1.1, 0.0, 1.5),   // roulette de nez
                Vec3::new(-0.5, -1.2, 1.5), // principal gauche
                Vec3::new(-0.5, 1.2, 1.5),  // principal droit
            ],
            gear_k: 150000.0,
            gear_c: 12000.0,
            mu_roll: 0.04,
            mu_brake: MU_BRAKE_C172,
            mu_side: 0.8,
            fuel_capacity_l: 201.0, // 53 gal US utilisables (C172S)
            fuel_burn_lph: 38.0,
        }
    }

    /// Piper PA-28 Cherokee : un peu plus lent et plus traînant que le C172
    /// (aile plus courte, plus de traînée parasite).
    pub fn piper_pa28() -> Self {
        Self {
            mass: 1000.0,
            wing_area: 15.8,
            wing_span: 9.1,
            chord: 1.6,
            cl0: 0.30,
            cl_alpha: 4.9,
            alpha_stall: 0.27,
            cd0: 0.040,
            k: 0.058,
            thrust_max: 2500.0,
            thrust_v0: 105.0, // × 0,75 comme le C172 (était 140)
            thrust_exp: 1.0,
            mu_brake: 0.5,
            prop_disk_area: 2.78, // hélice Ø 1,88 m
            flap_cl: 0.85,
            flap_cd: 0.09,
            fuel_capacity_l: 170.0,
            fuel_burn_lph: 42.0,
            ..Self::cessna_172()
        }
    }

    /// Diamond DA40 : monomoteur composite moderne, plus « lisse » (faible
    /// traînée) et plus rapide en croisière que le C172.
    pub fn diamond_da40() -> Self {
        Self {
            mass: 1150.0,
            wing_area: 13.5,
            wing_span: 11.6,
            chord: 1.16,
            ixx: 1300.0,
            iyy: 1800.0,
            izz: 2600.0,
            cl0: 0.25,
            cl_alpha: 5.3,
            alpha_stall: 0.30,
            cd0: 0.022,
            k: 0.045,
            thrust_max: 2800.0,
            thrust_v0: 158.0, // × 0,75 comme le C172 (était 210)
            thrust_exp: 1.0,
            mu_brake: 0.5,
            prop_disk_area: 2.54, // hélice Ø 1,80 m
            flap_cl: 0.8,
            flap_cd: 0.07,
            fuel_capacity_l: 148.0,
            fuel_burn_lph: 30.0,
            ..Self::cessna_172()
        }
    }

    /// Renvoie le preset correspondant au code catalogue (défaut : C172).
    pub fn from_code(code: &str) -> Self {
        match code.to_ascii_uppercase().as_str() {
            "PA28" => Self::piper_pa28(),
            "DA40" => Self::diamond_da40(),
            _ => Self::cessna_172(),
        }
    }

    /// Coefficient de portance pour une incidence donnée, avec décrochage.
    ///
    /// Avant le décrochage la portance croît linéairement avec l'incidence ;
    /// après, elle s'effondre (l'écoulement décolle de l'aile). On modélise ça
    /// par un mélange doux entre la droite de portance et une plaque plane.
    pub fn lift_coefficient(&self, alpha: f32, qhat: f32, elevator: f32, flaps: f32) -> f32 {
        let cl_lin =
            self.cl0 + self.flap_cl * flaps + self.cl_alpha * alpha + self.cl_q * qhat + self.cl_de * elevator;
        // Facteur de décrochage : 1 avant alpha_stall, tend vers 0 après.
        let x = (alpha.abs() - self.alpha_stall) / 0.035;
        let attached = 1.0 / (1.0 + x.exp()); // sigmoïde
        // Après décrochage, l'aile se comporte comme une plaque plane (~portance
        // proportionnelle à sin(2α)).
        let cl_flat = 2.0 * alpha.sin() * alpha.cos();
        attached * cl_lin + (1.0 - attached) * cl_flat
    }
}

/// État dynamique de l'avion à un instant donné.
#[derive(Clone, Copy, Debug)]
pub struct State {
    /// Position dans le repère monde NED (m).
    pub position: Vec3,
    /// Vitesse dans le repère monde NED (m/s).
    pub velocity: Vec3,
    /// Orientation : fait passer du repère avion au repère monde.
    pub orientation: Quat,
    /// Vitesse de rotation dans le repère avion (p, q, r) en rad/s.
    pub ang_vel: Vec3,
}

impl State {
    /// Avion en palier, cap Nord, à une altitude et une vitesse données.
    pub fn level_flight(altitude: f32, speed: f32) -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, -altitude), // Z bas → altitude = -z
            velocity: Vec3::new(speed, 0.0, 0.0),     // plein Nord
            orientation: Quat::IDENTITY,
            ang_vel: Vec3::ZERO,
        }
    }

    /// Avion arrêté sur la piste, roues au sol, cap Nord.
    ///
    /// Le CG est placé à ~1.5 m (hauteur des jambes de train) pour que les roues
    /// touchent le sol (z = 0) sans s'y enfoncer.
    pub fn on_ground() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, -1.48),
            velocity: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            ang_vel: Vec3::ZERO,
        }
    }

    /// Altitude (m) au-dessus du niveau de référence.
    pub fn altitude(&self) -> f32 {
        -self.position.z
    }

    /// Vitesse SOL (m/s). Avec du vent, la vitesse-air (qui crée les forces) en
    /// diffère : elle est exposée dans `Telemetry::airspeed`.
    pub fn airspeed(&self) -> f32 {
        self.velocity.length()
    }

    /// Variomètre : vitesse verticale positive vers le haut (m/s).
    pub fn vertical_speed(&self) -> f32 {
        -self.velocity.z
    }

    /// Cap magnétique approché (0 = Nord, 90 = Est), en degrés.
    pub fn heading_deg(&self) -> f32 {
        let fwd = self.orientation * Vec3::X; // nez dans le repère monde
        let hdg = fwd.y.atan2(fwd.x).to_degrees(); // atan2(Est, Nord)
        (hdg + 360.0) % 360.0
    }

    /// Assiette longitudinale (tangage) en degrés : nez au-dessus de l'horizon.
    pub fn pitch_deg(&self) -> f32 {
        let fwd = self.orientation * Vec3::X;
        (-fwd.z).asin().to_degrees() // -z = vers le haut
    }

    /// Inclinaison latérale (roulis) en degrés.
    pub fn roll_deg(&self) -> f32 {
        let right = self.orientation * Vec3::Y; // aile droite dans le monde
        right.z.atan2((self.orientation * Vec3::Z).z.abs().max(1e-6)).to_degrees()
    }

    // --- Accès « sans glam » pour la couche de rendu (repère monde NED) ---
    /// Axe avant (nez) exprimé dans le monde.
    pub fn forward(&self) -> [f32; 3] {
        let v = self.orientation * Vec3::X;
        [v.x, v.y, v.z]
    }
    /// Axe « haut » de l'avion (toit) exprimé dans le monde.
    pub fn up_dir(&self) -> [f32; 3] {
        let v = self.orientation * (-Vec3::Z);
        [v.x, v.y, v.z]
    }
    /// Axe « droite » (aile droite) exprimé dans le monde.
    pub fn right_dir(&self) -> [f32; 3] {
        let v = self.orientation * Vec3::Y;
        [v.x, v.y, v.z]
    }
    /// Position monde NED sous forme de tableau.
    pub fn position_arr(&self) -> [f32; 3] {
        [self.position.x, self.position.y, self.position.z]
    }
}

/// Position des commandes de vol, chacune normalisée.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// Profondeur : +1 = manche tiré (cabrer), -1 = manche poussé (piquer).
    pub elevator: f32,
    /// Ailerons : +1 = incliner à droite.
    pub aileron: f32,
    /// Palonnier : +1 = pied droit (lacet à droite).
    pub rudder: f32,
    /// Gaz : 0 = ralenti, 1 = plein régime.
    pub throttle: f32,
    /// Volets : 0 = rentrés, 1 = sortis à fond (plus de portance et de traînée).
    pub flaps: f32,
    /// Freins de roue : 0 = relâchés, 1 = serrés à fond.
    pub brake: f32,
}

impl Controls {
    fn clamp(self) -> Self {
        Self {
            elevator: self.elevator.clamp(-1.0, 1.0),
            aileron: self.aileron.clamp(-1.0, 1.0),
            rudder: self.rudder.clamp(-1.0, 1.0),
            throttle: self.throttle.clamp(0.0, 1.0),
            flaps: self.flaps.clamp(0.0, 1.0),
            brake: self.brake.clamp(0.0, 1.0),
        }
    }
}

/// Masse volumique de l'air selon l'altitude (atmosphère standard ISA).
pub fn air_density(altitude_m: f32) -> f32 {
    // Troposphère : T décroît de 6.5 °C/km, ρ suit la loi polytropique.
    let t0 = 288.15; // K au niveau de la mer
    let l = 0.0065; // K/m
    let t = (t0 - l * altitude_m).max(216.65);
    let rho0 = 1.225;
    rho0 * (t / t0).powf(4.256).max(0.0)
}

/// Température ISA (°C) à une altitude : 15 °C au niveau de la mer, −6,5 °C/km,
/// bornée à −56,5 °C (tropopause).
pub fn isa_temperature_c(altitude_m: f32) -> f32 {
    (15.0 - 0.0065 * altitude_m).max(-56.5)
}

/// Masse volumique de l'air réel : pression ISA de l'altitude, mais
/// température ISA + `ecart_isa_c`. Un jour chaud (écart positif) donne un air
/// moins dense : décollage plus long, montée plus molle, moteur moins puissant.
pub fn air_density_ecart(altitude_m: f32, ecart_isa_c: f32) -> f32 {
    let t_isa = isa_temperature_c(altitude_m) + 273.15;
    let t_reel = (t_isa + ecart_isa_c).max(150.0);
    air_density(altitude_m) * t_isa / t_reel
}

/// Pression ISA (hPa) à une altitude (troposphère).
pub fn isa_pressure_hpa(altitude_m: f32) -> f32 {
    QNH_STANDARD * (1.0 - 0.0065 * altitude_m / 288.15).max(0.0).powf(5.2559)
}

/// Masse volumique de l'air humide : la vapeur d'eau est plus légère que l'air
/// sec, donc un air moite (Brazzaville, saison des pluies) porte un peu moins.
/// `humidite` : humidité relative (0..1).
pub fn air_density_humide(altitude_m: f32, ecart_isa_c: f32, humidite: f32) -> f32 {
    let t = isa_temperature_c(altitude_m) + ecart_isa_c;
    // Pression de vapeur saturante (formule de Magnus, hPa).
    let es = 6.1078 * 10f32.powf(7.5 * t / (t + 237.3));
    let e = humidite.clamp(0.0, 1.0) * es;
    let p = isa_pressure_hpa(altitude_m);
    air_density_ecart(altitude_m, ecart_isa_c) * (1.0 - 0.378 * e / p.max(1.0))
}

/// Vitesse verticale (m/s, + vers le haut) d'une thermique à l'instant `t` :
/// ascendances franches et courtes, descendances larges et douces (moyenne
/// nulle). `intensite` 0..1 (1 ≈ +1,9 m/s au cœur, −0,6 m/s entre deux).
pub fn thermique(intensite: f32, t: f32) -> f32 {
    // Moyenne de exp(3(sin x − 1)) ≈ I0(3)·e⁻³ ≈ 0,243.
    intensite * 2.5 * ((3.0 * ((0.11 * t).sin() + 0.35 * (0.047 * t + 1.3).sin() - 1.0)).exp().min(3.0) - 0.243)
}

/// Altitude-densité (m) : altitude ISA qui aurait la même masse volumique.
/// Ce que « ressent » l'avion (performances).
pub fn density_altitude(altitude_m: f32, ecart_isa_c: f32) -> f32 {
    let rho = air_density_ecart(altitude_m, ecart_isa_c);
    // Inverse de `air_density` en troposphère.
    (1.0 - (rho / 1.225).powf(1.0 / 4.256)) * 288.15 / 0.0065
}

/// Effet de sol : fraction de traînée induite subsistant à une hauteur donnée.
///
/// Modèle de McCormick. Vaut ~1 loin du sol (aucun effet) et tend vers 0 au ras
/// du sol (la traînée induite s'effondre quand h/b → 0), ce qui fait « flotter »
/// l'avion à l'arrondi. `height_m` = hauteur de l'aile sol, `span_m` = envergure.
pub fn ground_effect_factor(height_m: f32, span_m: f32) -> f32 {
    let hb = (height_m / span_m.max(1e-3)).max(0.0);
    let x = 16.0 * hb;
    let x2 = x * x;
    x2 / (1.0 + x2)
}

/// Contact de magnétos (clé), comme sur un Cessna 172 : OFF, R, L, BOTH,
/// START (démarreur, position à ressort tenue par le pilote).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Magnetos {
    Off,
    Right,
    Left,
    #[default]
    Both,
    Start,
}

impl Magnetos {
    /// Cran suivant dans le sens horaire (OFF → R → L → BOTH → START).
    pub fn next(self) -> Self {
        match self {
            Magnetos::Off => Magnetos::Right,
            Magnetos::Right => Magnetos::Left,
            Magnetos::Left => Magnetos::Both,
            Magnetos::Both | Magnetos::Start => Magnetos::Start,
        }
    }
    /// Cran précédent (START → BOTH → L → R → OFF).
    pub fn prev(self) -> Self {
        match self {
            Magnetos::Start => Magnetos::Both,
            Magnetos::Both => Magnetos::Left,
            Magnetos::Left => Magnetos::Right,
            Magnetos::Right | Magnetos::Off => Magnetos::Off,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Magnetos::Off => "OFF",
            Magnetos::Right => "R",
            Magnetos::Left => "L",
            Magnetos::Both => "BOTH",
            Magnetos::Start => "START",
        }
    }
    /// Puissance relative : une seule magnéto = allumage moins efficace (chute
    /// d'environ 3 %, les ~75 tr/min du point fixe).
    fn power(self) -> f32 {
        match self {
            Magnetos::Off => 0.0,
            Magnetos::Right | Magnetos::Left => 0.97,
            Magnetos::Both | Magnetos::Start => 1.0,
        }
    }
}

/// Mixture sous laquelle le moteur s'étouffe (étouffoir / « idle cut-off »).
pub const MIXTURE_CUTOFF: f32 = 0.08;
/// Temps de lancement au démarreur avant que le moteur ne prenne (s).
pub const START_CRANK_S: f32 = 1.5;
/// Vitesse (m/s) au-delà de laquelle l'hélice en moulinet relance le moteur.
pub const WINDMILL_START_MS: f32 = 38.0;
/// Le démarreur tire beaucoup plus que le bus seul.
const STARTER_DRAIN_FACTOR: f32 = 20.0;

/// Puissance relative selon la mixture (1 = plein riche, maximum vers 0,85,
/// chute franche en appauvrissant trop).
pub fn mixture_power(mixture: f32) -> f32 {
    if mixture <= MIXTURE_CUTOFF {
        return 0.0;
    }
    let ecart = mixture - 0.85;
    (1.02 - 1.2 * ecart * ecart).clamp(0.0, 1.0)
}

/// Sélecteur carburant, comme sur un Cessna 172 : BOTH (les deux réservoirs
/// d'aile), LEFT, RIGHT ou OFF (alimentation coupée).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FuelSelector {
    #[default]
    Both,
    Left,
    Right,
    Off,
}

impl FuelSelector {
    /// Position suivante du robinet (BOTH → LEFT → RIGHT → OFF → BOTH).
    pub fn next(self) -> Self {
        match self {
            Self::Both => Self::Left,
            Self::Left => Self::Right,
            Self::Right => Self::Off,
            Self::Off => Self::Both,
        }
    }

    /// Libellé gravé sur le robinet.
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "BOTH",
            Self::Left => "LEFT",
            Self::Right => "RIGHT",
            Self::Off => "OFF",
        }
    }

    /// Le robinet laisse-t-il passer le carburant de ces réservoirs [G, D] ?
    pub fn feeds(self, tanks: [f32; 2]) -> bool {
        match self {
            Self::Both => tanks[0] + tanks[1] > 0.0,
            Self::Left => tanks[0] > 0.0,
            Self::Right => tanks[1] > 0.0,
            Self::Off => false,
        }
    }

    /// Prélève `liters` dans les réservoirs sélectionnés. En BOTH, moitié de
    /// chaque côté (le reste dans l'autre si l'un est vide).
    pub fn draw(self, tanks: &mut [f32; 2], liters: f32) {
        match self {
            Self::Both => {
                let half = liters / 2.0;
                let (l, r) = (tanks[0].min(half), tanks[1].min(half));
                tanks[0] -= l;
                tanks[1] -= r;
                let rest = liters - l - r;
                for t in tanks.iter_mut() {
                    let take = t.min(rest.max(0.0));
                    *t -= take;
                    if take > 0.0 {
                        break;
                    }
                }
            }
            Self::Left => tanks[0] = (tanks[0] - liters).max(0.0),
            Self::Right => tanks[1] = (tanks[1] - liters).max(0.0),
            Self::Off => {}
        }
    }
}

/// Autonomie (s) du carburant contenu dans les canalisations : moteur
/// alimenté puis robinet fermé (ou réservoir sélectionné vide), il tourne
/// encore quelques secondes avant de s'arrêter.
pub const FUEL_LINE_RESERVE_S: f32 = 12.0;

/// Grandeurs aérodynamiques instantanées, utiles pour l'affichage (HUD).
#[derive(Clone, Copy, Debug, Default)]
pub struct Telemetry {
    pub airspeed: f32,
    pub alpha: f32, // incidence (rad)
    pub beta: f32,  // dérapage (rad)
    pub lift: f32,
    pub drag: f32,
    pub thrust: f32,
    pub stalled: bool,
    /// Au moins une roue touche le sol.
    pub on_ground: bool,
    /// Carburant restant (L).
    pub fuel_l: f32,
    /// Réservoir vide : moteur coupé (panne sèche).
    pub out_of_fuel: bool,
    /// Régime moteur disponible (0 = en panne, 1 = plein).
    pub engine_power: f32,
    /// Givre accumulé sur la cellule (0..1).
    pub ice: f32,
    /// Charge de la batterie (0..1).
    pub battery: f32,
    /// Bus électrique alimenté (instruments/feux sous tension).
    pub electrical_on: bool,
    /// Alternateur en marche (moteur tournant).
    pub alternator_on: bool,
    /// Le moteur tourne (combustion entretenue).
    pub engine_running: bool,
    /// Le démarreur entraîne le moteur.
    pub cranking: bool,
    /// Facteur d'effet de sol (1 = aucun, < 1 = proche du sol).
    pub ground_effect: f32,
    /// Altitude indiquée par l'altimètre (m), selon le calage QNH.
    pub indicated_altitude: f32,
}

/// Vecteur vent monde (NED) depuis sa provenance (deg, 0 = Nord) et sa force :
/// le vent « vient de B » donc se déplace vers B + 180°.
fn wind_vector(bearing_from_deg: f32, speed: f32) -> Vec3 {
    let to = (bearing_from_deg + 180.0).to_radians();
    Vec3::new(speed * to.cos(), speed * to.sin(), 0.0)
}

/// Météo par zones : le vent et le givrage dépendent de l'altitude.
///
/// Le vent croît linéairement avec l'altitude (couche limite), et le givrage
/// n'existe qu'entre deux altitudes (une couche de nuages givrante).
#[derive(Clone, Copy, Debug, Default)]
pub struct Weather {
    /// Vent au sol (NED, m/s).
    pub surface_wind: Vec3,
    /// Supplément de vent par km d'altitude (NED, m/s).
    pub wind_per_km: Vec3,
    /// Intensité de turbulence (0..1).
    pub turbulence: f32,
    /// Base de la couche givrante (m).
    pub icing_base_m: f32,
    /// Sommet de la couche givrante (m).
    pub icing_top_m: f32,
    /// Intensité givrante dans la couche (0..1).
    pub icing_intensity: f32,
}

impl Weather {
    /// Construit une météo à partir de la provenance du vent (deg), sa force au
    /// sol (m/s), le gradient (m/s par km), la turbulence et une couche givrante.
    #[allow(clippy::too_many_arguments)]
    pub fn from_bearing(
        surface_from_deg: f32,
        surface_speed: f32,
        speed_per_km: f32,
        turbulence: f32,
        icing_base_m: f32,
        icing_top_m: f32,
        icing_intensity: f32,
    ) -> Self {
        let dir = wind_vector(surface_from_deg, 1.0); // direction unitaire
        Self {
            surface_wind: dir * surface_speed,
            wind_per_km: dir * speed_per_km,
            turbulence,
            icing_base_m,
            icing_top_m,
            icing_intensity,
        }
    }
}

/// Le simulateur : un avion + son état courant + la dernière télémétrie.
pub struct Simulation {
    pub aircraft: Aircraft,
    pub state: State,
    pub telemetry: Telemetry,
    /// Vent moyen (vitesse de la masse d'air, repère monde NED, m/s).
    pub wind: Vec3,
    /// Intensité de turbulence : 0 = air calme, 1 = bien secoué.
    pub turbulence: f32,
    /// Horloge interne (s) pour une turbulence déterministe.
    time: f32,
    /// Carburant restant au total (L) = somme des deux réservoirs (tenu à jour
    /// par la simulation ; pour le modifier, passer par `set_fuel` / `set_tanks`).
    pub fuel_l: f32,
    /// Réservoirs d'aile [gauche, droit] (L).
    pub fuel_tanks: [f32; 2],
    /// Position du sélecteur carburant.
    pub fuel_selector: FuelSelector,
    /// Autonomie restante du carburant des canalisations (s).
    line_s: f32,
    /// Régime moteur disponible (0 = panne totale, 1 = plein régime). Permet de
    /// simuler une panne mécanique indépendante du carburant.
    pub engine_power: f32,
    /// Givre accumulé sur la cellule (0 = propre, 1 = fortement givré).
    pub ice: f32,
    /// Intensité des conditions givrantes de l'air (0 = aucune, 1 = fortes).
    pub icing_rate: f32,
    /// Charge de la batterie (0..1).
    pub battery: f32,
    /// Interrupteur général (master) : alimente le bus électrique.
    pub master_on: bool,
    /// Compensateur de profondeur (-1 = piqueur, +1 = cabreur). S'ajoute à la
    /// commande de profondeur ; permet de tenir une assiette mains lâchées.
    pub trim: f32,
    /// Météo par zones (si active, pilote le vent et le givrage selon l'altitude).
    weather: Option<Weather>,
    /// Pression réelle au niveau de la mer (hPa) — « vraie » QNH du jour.
    pub qnh_actual: f32,
    /// Calage altimétrique réglé par le pilote (hPa).
    pub qnh_set: f32,
    /// Clé de magnétos.
    pub magnetos: Magnetos,
    /// Mixture : 0 = étouffoir, 1 = plein riche.
    pub mixture: f32,
    /// Côté alternateur du master (le côté batterie est `master_on`).
    pub master_alt: bool,
    /// Master avionique (radios, GPS, transpondeur).
    pub avionics_on: bool,
    /// Robinet coupe-carburant tiré (fermé).
    pub fuel_shutoff: bool,
    /// Pompe carburant auxiliaire.
    pub fuel_pump: bool,
    /// Le moteur tourne.
    pub engine_running: bool,
    /// Durée de lancement au démarreur en cours (s).
    crank_s: f32,
    /// Écart de température par rapport à l'atmosphère type (°C) : +15 par
    /// une après-midi de saison chaude à Brazzaville. 0 = atmosphère ISA.
    pub ecart_isa_c: f32,
    /// Humidité relative de l'air (0..1). 0 = air sec (ISA).
    pub humidite: f32,
    /// Intensité des thermiques (0..1) à la position de l'avion : réglée par
    /// le jeu (heure, soleil, nuages, hauteur sous la base des cumulus).
    pub thermique: f32,
}

impl Simulation {
    pub fn new(aircraft: Aircraft, state: State) -> Self {
        let fuel_l = aircraft.fuel_capacity_l;
        Self {
            aircraft,
            state,
            telemetry: Telemetry::default(),
            wind: Vec3::ZERO,
            turbulence: 0.0,
            time: 0.0,
            fuel_l,
            fuel_tanks: [fuel_l / 2.0, fuel_l / 2.0],
            fuel_selector: FuelSelector::Both,
            line_s: FUEL_LINE_RESERVE_S,
            engine_power: 1.0,
            ice: 0.0,
            icing_rate: 0.0,
            battery: 1.0,
            master_on: true,
            trim: 0.0,
            weather: None,
            qnh_actual: QNH_STANDARD,
            qnh_set: QNH_STANDARD,
            magnetos: Magnetos::Both,
            mixture: 1.0,
            master_alt: true,
            avionics_on: true,
            fuel_shutoff: false,
            fuel_pump: false,
            engine_running: true,
            crank_s: 0.0,
            ecart_isa_c: 0.0,
            humidite: 0.0,
            thermique: 0.0,
        }
    }

    /// Température de l'air extérieur (°C) à l'altitude de l'avion.
    pub fn oat_c(&self) -> f32 {
        isa_temperature_c(self.state.altitude()) + self.ecart_isa_c
    }

    /// Altitude-densité (m) à la position de l'avion (température et humidité).
    pub fn density_altitude(&self) -> f32 {
        let rho = air_density_humide(self.state.altitude(), self.ecart_isa_c, self.humidite);
        (1.0 - (rho / 1.225).powf(1.0 / 4.256)) * 288.15 / 0.0065
    }

    /// Règle le calage altimétrique du pilote (hPa, borné à une plage réaliste).
    pub fn set_qnh(&mut self, hpa: f32) {
        self.qnh_set = hpa.clamp(900.0, 1100.0);
    }

    /// Ajuste le calage d'un incrément (hPa).
    pub fn adjust_qnh(&mut self, delta: f32) {
        self.set_qnh(self.qnh_set + delta);
    }

    /// Calage altimétrique réglé (hPa).
    pub fn qnh_set(&self) -> f32 {
        self.qnh_set
    }

    /// Règle la pression réelle du jour (hPa).
    pub fn set_qnh_actual(&mut self, hpa: f32) {
        self.qnh_actual = hpa.clamp(900.0, 1100.0);
    }

    /// Pression réelle du jour (hPa).
    pub fn qnh_actual(&self) -> f32 {
        self.qnh_actual
    }

    /// Altitude INDIQUÉE par l'altimètre (m) : l'altitude vraie, décalée selon
    /// l'écart entre le calage réglé et la pression réelle. Mal calé = erreur.
    pub fn indicated_altitude(&self) -> f32 {
        self.state.altitude() + (self.qnh_set - self.qnh_actual) * METERS_PER_HPA
    }

    /// Règle le compensateur de profondeur (-1..1).
    pub fn set_trim(&mut self, value: f32) {
        self.trim = value.clamp(-1.0, 1.0);
    }

    /// Ajuste le compensateur d'un incrément (borné à -1..1).
    pub fn adjust_trim(&mut self, delta: f32) {
        self.set_trim(self.trim + delta);
    }

    /// Position du compensateur de profondeur (-1..1).
    pub fn trim(&self) -> f32 {
        self.trim
    }

    /// Active/coupe l'interrupteur général (master).
    pub fn set_master(&mut self, on: bool) {
        self.master_on = on;
    }

    /// État de l'interrupteur général.
    pub fn master_on(&self) -> bool {
        self.master_on
    }

    /// Charge de la batterie (0..1).
    pub fn battery(&self) -> f32 {
        self.battery
    }

    /// Fixe la charge de la batterie (0..1).
    pub fn set_battery(&mut self, charge: f32) {
        self.battery = charge.clamp(0.0, 1.0);
    }

    /// Bus électrique alimenté ? (master BAT ON et alternateur ou batterie dispo.)
    pub fn electrical_on(&self) -> bool {
        let alternateur = self.master_alt && self.engine_running && self.engine_fed() && self.engine_power > 0.0;
        self.master_on && (alternateur || self.battery > 0.0)
    }

    /// Avion « froid et sombre » : moteur arrêté, clé sur OFF, masters et
    /// avionique coupés, mixture sur étouffoir (avant la check-list).
    pub fn cold_and_dark(&mut self) {
        self.magnetos = Magnetos::Off;
        self.mixture = 0.0;
        self.master_on = false;
        self.master_alt = false;
        self.avionics_on = false;
        self.fuel_pump = false;
        self.engine_running = false;
        self.crank_s = 0.0;
    }

    /// Règle la mixture (0 = étouffoir, 1 = plein riche).
    pub fn set_mixture(&mut self, m: f32) {
        self.mixture = m.clamp(0.0, 1.0);
    }

    /// Règle l'intensité des conditions givrantes de l'air (0..1). Au-dessus de 0,
    /// le givre s'accumule ; à 0, il se sublime lentement.
    pub fn set_icing(&mut self, intensity: f32) {
        self.icing_rate = intensity.clamp(0.0, 1.0);
    }

    /// Enlève tout le givre (dégivreur / sol chaud).
    pub fn deice(&mut self) {
        self.ice = 0.0;
    }

    /// Fixe directement la quantité de givre (0..1) — scénarios, tests.
    pub fn set_ice(&mut self, amount: f32) {
        self.ice = amount.clamp(0.0, 1.0);
    }

    /// Givre accumulé (0..1).
    pub fn ice(&self) -> f32 {
        self.ice
    }

    /// Intensité des conditions givrantes courantes (0..1).
    pub fn icing_rate(&self) -> f32 {
        self.icing_rate
    }

    /// Coupe le moteur (panne mécanique) : plus de poussée malgré le carburant.
    pub fn fail_engine(&mut self) {
        self.engine_power = 0.0;
    }

    /// Redémarre le moteur à plein régime.
    pub fn restart_engine(&mut self) {
        self.engine_power = 1.0;
    }

    /// Règle le régime moteur disponible (0..1) : utile pour une panne partielle.
    pub fn set_engine_power(&mut self, power: f32) {
        self.engine_power = power.clamp(0.0, 1.0);
    }

    /// Régime moteur disponible (0..1).
    pub fn engine_power(&self) -> f32 {
        self.engine_power
    }

    /// Carburant restant (L).
    pub fn fuel_l(&self) -> f32 {
        self.fuel_l
    }

    /// Fraction de carburant restante (0..1).
    pub fn fuel_fraction(&self) -> f32 {
        if self.aircraft.fuel_capacity_l <= 0.0 {
            return 0.0;
        }
        (self.fuel_l / self.aircraft.fuel_capacity_l).clamp(0.0, 1.0)
    }

    /// Masse totale instantanée (avion à vide + carburant), en kg.
    pub fn total_mass(&self) -> f32 {
        self.aircraft.mass + self.fuel_l * FUEL_DENSITY_KG_PER_L
    }

    /// Refait le plein des deux réservoirs.
    pub fn refuel(&mut self) {
        let half = self.aircraft.fuel_capacity_l / 2.0;
        self.set_tanks(half, half);
    }

    /// Règle le carburant total (L), réparti à parts égales, borné à la capacité.
    pub fn set_fuel(&mut self, liters: f32) {
        let l = liters.clamp(0.0, self.aircraft.fuel_capacity_l) / 2.0;
        self.set_tanks(l, l);
    }

    /// Règle chaque réservoir (L), borné à la moitié de la capacité.
    pub fn set_tanks(&mut self, left: f32, right: f32) {
        let half = self.aircraft.fuel_capacity_l / 2.0;
        self.fuel_tanks = [left.clamp(0.0, half), right.clamp(0.0, half)];
        self.fuel_l = self.fuel_tanks[0] + self.fuel_tanks[1];
        if self.fuel_selector.feeds(self.fuel_tanks) {
            self.line_s = FUEL_LINE_RESERVE_S;
        }
    }

    /// Fraction de remplissage de chaque réservoir [G, D] (0..1).
    pub fn tank_fractions(&self) -> [f32; 2] {
        let half = (self.aircraft.fuel_capacity_l / 2.0).max(1e-6);
        [(self.fuel_tanks[0] / half).clamp(0.0, 1.0), (self.fuel_tanks[1] / half).clamp(0.0, 1.0)]
    }

    /// Tourne le robinet carburant.
    pub fn set_fuel_selector(&mut self, s: FuelSelector) {
        self.fuel_selector = s;
    }

    /// Le moteur reçoit-il du carburant (réservoir sélectionné non vide, ou
    /// carburant restant dans les canalisations) ?
    pub fn engine_fed(&self) -> bool {
        self.line_s > 0.0
    }

    /// Règle le vent : direction D'OÙ il vient (deg, 0 = Nord, 90 = Est), force
    /// (m/s) et intensité de turbulence (0 = calme). Convention météo : un
    /// « vent de 270° » souffle de l'Ouest vers l'Est.
    pub fn set_wind(&mut self, bearing_from_deg: f32, speed: f32, turbulence: f32) {
        self.wind = wind_vector(bearing_from_deg, speed);
        self.turbulence = turbulence.max(0.0);
    }

    /// Variante chaînable de [`Self::set_wind`].
    pub fn with_wind(mut self, bearing_from_deg: f32, speed: f32, turbulence: f32) -> Self {
        self.set_wind(bearing_from_deg, speed, turbulence);
        self
    }

    /// Active une météo par zones (vent et givrage fonction de l'altitude).
    pub fn set_weather(&mut self, weather: Weather) {
        self.weather = Some(weather);
    }

    /// Variante chaînable de [`Self::set_weather`].
    pub fn with_weather(mut self, weather: Weather) -> Self {
        self.weather = Some(weather);
        self
    }

    /// Désactive la météo par zones (retour au vent/givrage réglés à la main).
    pub fn clear_weather(&mut self) {
        self.weather = None;
    }

    /// Force du vent moyen horizontal (m/s).
    pub fn wind_speed(&self) -> f32 {
        Vec3::new(self.wind.x, self.wind.y, 0.0).length()
    }

    /// Direction d'où vient le vent moyen (deg, 0 = Nord).
    pub fn wind_bearing_from_deg(&self) -> f32 {
        if self.wind_speed() < 1e-3 {
            return 0.0;
        }
        let travel = self.wind.y.atan2(self.wind.x).to_degrees();
        (travel + 180.0).rem_euclid(360.0)
    }

    /// Avance la simulation de `dt` secondes.
    ///
    /// On découpe `dt` en sous-pas d'au plus 1/240 s : l'intégration d'Euler
    /// est stable et précise tant que le pas reste petit, quelle que soit la
    /// fréquence d'affichage.
    pub fn step(&mut self, dt: f32, controls: Controls) {
        // Sol plat (altitude 0 partout) par défaut.
        self.step_with_terrain(dt, controls, |_, _| 0.0);
    }

    /// Comme [`Self::step`], mais le sol suit un relief : `terrain(nord, est)`
    /// renvoie l'altitude du sol (m) à une position horizontale donnée. On peut
    /// ainsi décoller et atterrir sur un terrain non plat.
    pub fn step_with_terrain(&mut self, dt: f32, controls: Controls, terrain: impl Fn(f32, f32) -> f32) {
        let controls = controls.clamp();
        let max_sub = 1.0 / 240.0;
        let n = (dt / max_sub).ceil().max(1.0) as u32;
        let h = dt / n as f32;
        for _ in 0..n {
            self.substep(h, controls, &terrain);
        }
    }

    fn substep(&mut self, h: f32, c: Controls, terrain: &dyn Fn(f32, f32) -> f32) {
        // Météo par zones : le vent forcit avec l'altitude et le givrage
        // n'existe qu'entre deux altitudes (couche de nuages givrante).
        if let Some(w) = self.weather {
            let alt = self.state.altitude();
            self.wind = w.surface_wind + w.wind_per_km * (alt / 1000.0);
            self.turbulence = w.turbulence;
            self.icing_rate = if alt >= w.icing_base_m && alt <= w.icing_top_m {
                w.icing_intensity
            } else {
                0.0
            };
        }

        // Vent effectif = vent moyen + rafales (turbulence déterministe, bornée).
        self.time += h;
        let t_turb = self.time;
        let mean_wind = self.wind;
        let turbulence = self.turbulence;
        let mut tanks = self.fuel_tanks;
        let selector = self.fuel_selector;
        // Canalisations : pleines tant que le robinet laisse passer du
        // carburant, sinon elles se vident en `FUEL_LINE_RESERVE_S` secondes.
        let feed = selector.feeds(tanks) && !self.fuel_shutoff;
        let line_s = if feed { FUEL_LINE_RESERVE_S } else { (self.line_s - h).max(0.0) };
        let fuel = tanks[0] + tanks[1];
        let engine_power = self.engine_power;
        let mut ice = self.ice;
        let icing_rate = self.icing_rate;
        let mut battery = self.battery;
        let master_on = self.master_on;
        let master_alt = self.master_alt;
        let magnetos = self.magnetos;
        let mixture = self.mixture;
        let mut engine_running = self.engine_running;
        let mut crank_s = self.crank_s;
        let trim = self.trim;

        let ac = &self.aircraft;
        let st = &self.state;

        // Givrage : s'accumule en conditions givrantes, se sublime sinon.
        if icing_rate > 0.0 {
            ice = (ice + icing_rate * ICE_RATE_PER_S * h).min(1.0);
        } else {
            ice = (ice - ICE_MELT_PER_S * h).max(0.0);
        }

        // Masse totale = avion à vide + carburant + glace : l'avion s'allège en
        // brûlant du carburant, mais s'alourdit en givrant.
        let total_mass = ac.mass + fuel * FUEL_DENSITY_KG_PER_L + ICE_MASS_KG * ice;

        let gust = if turbulence > 0.0 {
            let g = turbulence * 4.0; // amplitude max des rafales (m/s)
            Vec3::new(
                g * 0.5 * ((0.7 * t_turb).sin() + 0.5 * (1.9 * t_turb + 1.0).sin()),
                g * 0.5 * ((0.9 * t_turb + 2.0).sin() + 0.5 * (2.3 * t_turb).sin()),
                g * 0.4 * (1.3 * t_turb + 0.5).sin(), // rafales verticales plus faibles
            )
        } else {
            Vec3::ZERO
        };
        // Thermique : courant vertical (NED : z vers le bas, donc signe −).
        let wind = mean_wind + gust - Vec3::Z * thermique(self.thermique, t_turb);

        // 1) Vitesse-AIR dans le repère avion : (vitesse sol − vent), tournée vers
        //    l'avion. C'est l'air qui crée les forces, pas le déplacement/sol.
        let v_body = st.orientation.inverse() * (st.velocity - wind);
        let v = v_body.length();
        let rho = air_density_humide(st.altitude(), self.ecart_isa_c, self.humidite);

        // 2) Incidence (α) et dérapage (β).
        //    α : angle entre l'axe avant et la vitesse, dans le plan vertical avion.
        //    β : composante latérale de la vitesse.
        let (alpha, beta) = if v > 1.0 {
            (v_body.z.atan2(v_body.x), (v_body.y / v).asin())
        } else {
            (0.0, 0.0)
        };

        // 3) Pression dynamique q̄ = ½ρV² et vitesses de rotation adimensionnées.
        let qbar = 0.5 * rho * v * v;
        let (p, q, r) = (st.ang_vel.x, st.ang_vel.y, st.ang_vel.z);
        let (phat, qhat, rhat) = if v > 1.0 {
            (p * ac.wing_span / (2.0 * v), q * ac.chord / (2.0 * v), r * ac.wing_span / (2.0 * v))
        } else {
            (0.0, 0.0, 0.0)
        };

        // Profondeur effective = commande + compensateur (trim), bornée. Le trim
        // décale le neutre : bien réglé, l'avion tient son assiette mains lâchées.
        let elev = (c.elevator + trim).clamp(-1.0, 1.0);
        // Convention : +δe = piquer ; côté pilote +elev = cabrer, d'où l'inversion.
        let de = -elev;

        // 4) Coefficients puis forces aérodynamiques (volets + givrage inclus).
        //    Le givre ampute la portance et ajoute de la traînée parasite.
        let cl = ac.lift_coefficient(alpha, qhat, de, c.flaps) * (1.0 - ICE_LIFT_LOSS * ice);
        // Effet de sol : près du sol, la traînée INDUITE (k·CL²) est réduite.
        let agl = (-st.position.z - terrain(st.position.x, st.position.y)).max(0.0);
        let ge = ground_effect_factor(agl, ac.wing_span);
        let cd = ac.cd0 + ac.flap_cd * c.flaps + ac.k * cl * cl * ge + ICE_DRAG * ice;
        let cy = ac.cy_beta * beta + ac.cy_dr * c.rudder;

        let lift = qbar * ac.wing_area * cl;
        let drag = qbar * ac.wing_area * cd;
        let side = qbar * ac.wing_area * cy;

        // Portance et traînée sont définies dans le repère "vent" ; on les
        // projette sur les axes avion via l'incidence α.
        let (sa, ca) = (alpha.sin(), alpha.cos());
        let fx = -drag * ca + lift * sa;
        let fz = -drag * sa - lift * ca;

        // 5) Poussée hélice : coupée par une panne moteur (engine_power = 0) ou
        //    une panne sèche (réservoir vide) ; sinon elle chute avec la vitesse,
        //    et avec l'altitude (moteur atmosphérique : puissance ∝ densité de l'air).
        //    Allumage (magnétos), mixture et carburant entretiennent la combustion ;
        //    le démarreur (clé sur START, batterie) ou le moulinet en vol la lancent.
        let allumage = magnetos != Magnetos::Off;
        let entretien = allumage && mixture > MIXTURE_CUTOFF && line_s > 0.0 && engine_power > 0.0;
        let demarreur = magnetos == Magnetos::Start && master_on && battery > 0.05;
        crank_s = if demarreur { crank_s + h } else { 0.0 };
        if !engine_running && entretien && (crank_s > START_CRANK_S || v > WINDMILL_START_MS) {
            engine_running = true;
        }
        if !entretien {
            engine_running = false;
        }
        let running = engine_running;
        let puissance = engine_power * magnetos.power() * mixture_power(mixture);
        let sigma = rho / air_density(0.0);
        let thrust = if running {
            puissance * c.throttle * ac.thrust_max * sigma * (1.0 - (v.max(0.0) / ac.thrust_v0).powf(ac.thrust_exp)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Hélice en moulinet : gaz réduits ou moteur arrêté, l'hélice entraînée
        // par le vent relatif freine l'avion (d'où une finesse de plané ≈ 9 et
        // non 12). Nulle plein gaz, maximale moteur coupé.
        let moulinet = if running { 1.0 - c.throttle } else { 1.0 };
        let windmill = qbar * ac.prop_disk_area * ac.windmill_cd * moulinet;
        if running {
            // Consommation (L/h) : un peu au ralenti, maximale plein gaz.
            let lph = ac.fuel_burn_lph * (0.15 + 0.85 * c.throttle) * (0.55 + 0.45 * mixture);
            selector.draw(&mut tanks, lph * h / 3600.0);
        }

        // Système électrique : l'alternateur est entraîné par le moteur et
        // recharge la batterie ; sinon la batterie alimente seule le bus et se
        // décharge. Master coupé = bus isolé (batterie figée, pas d'électricité).
        let alternator_on = running && master_alt && master_on;
        if master_on {
            if alternator_on {
                battery = (battery + BATTERY_CHARGE_PER_S * h).min(1.0);
            } else {
                battery = (battery - BATTERY_DRAIN_PER_S * h).max(0.0);
            }
            if demarreur {
                battery = (battery - BATTERY_DRAIN_PER_S * STARTER_DRAIN_FACTOR * h).max(0.0);
            }
        }
        let electrical_on = master_on && (alternator_on || battery > 0.0);

        // Somme des forces aéro + poussée, dans le repère avion.
        let f_body = Vec3::new(fx + thrust - windmill, side, fz);

        // 6) Moments aérodynamiques (roulis l, tangage m, lacet n) repère avion.
        let l = qbar * ac.wing_area * ac.wing_span * (ac.clb * beta + ac.clp * phat + ac.cl_da * c.aileron);
        let m = qbar * ac.wing_area * ac.chord * (ac.cm0 + ac.cm_alpha * alpha + ac.cm_q * qhat + ac.cm_de * de);
        let n = qbar * ac.wing_area * ac.wing_span * (ac.cnb * beta + ac.cnr * rhat + ac.cn_dr * c.rudder + ac.cn_da * c.aileron);

        // Accumulateurs : forces en repère monde, moments en repère avion.
        let mut force_world = st.orientation * f_body + Vec3::new(0.0, 0.0, total_mass * G);
        let mut moment_body = Vec3::new(l, m, n);

        // 6 bis) Réaction du sol. Pour chaque roue passée sous le sol (z monde > 0) :
        //   - une force normale verticale (ressort + amortisseur),
        //   - un frottement horizontal faible le long de l'axe (roulement) et
        //     fort latéralement (les roues ne glissent pas de côté).
        // Chaque force appliquée à la roue crée aussi un moment autour du CG.
        let world_ang = st.orientation * st.ang_vel;
        let mut on_ground = false;
        for &gp in &ac.gear {
            // Roulette de nez orientable, conjuguée aux palonniers (±10° comme
            // sur un Cessna ; un peu moins d'autorité en accélérant).
            let nez = gp.x > 0.3;
            let lever = st.orientation * gp; // bras de levier roue→CG (monde)
            let contact = st.position + lever;
            // Enfoncement sous le relief : altitude du sol (nord, est) comparée à
            // l'altitude de la roue (= -contact.z). On traite la surface comme
            // localement horizontale (normale verticale) — suffisant en pente douce.
            let pen = terrain(contact.x, contact.y) + contact.z;
            if pen > 0.0 {
                on_ground = true;
                let v_wheel = st.velocity + world_ang.cross(lever);
                let normal = (ac.gear_k * pen + ac.gear_c * v_wheel.z).max(0.0);
                let mut fwd = st.orientation * Vec3::X;
                fwd.z = 0.0;
                let fwd = fwd.normalize_or_zero();
                let mut right = st.orientation * Vec3::Y;
                right.z = 0.0;
                let right = right.normalize_or_zero();
                let slip = Vec3::new(v_wheel.x, v_wheel.y, 0.0);
                let (fwd, right) = if nez {
                    // Convention du modèle : direction positive = nez à gauche.
                    let d = (-c.rudder * 10.0_f32.to_radians() * (1.15 - slip.length() / 25.0).clamp(0.3, 1.0)).sin_cos();
                    (fwd * d.1 + right * d.0, right * d.1 - fwd * d.0)
                } else {
                    (fwd, right)
                };
                let mu_long = ac.mu_roll + ac.mu_brake * c.brake;
                let f_long = -mu_long * normal * (slip.dot(fwd) / 2.0).tanh();
                let f_lat = -ac.mu_side * normal * slip.dot(right).tanh();
                let f_gear = fwd * f_long + right * f_lat + Vec3::new(0.0, 0.0, -normal);
                force_world += f_gear;
                moment_body += st.orientation.inverse() * lever.cross(f_gear);
            }
        }

        let accel = force_world / total_mass;

        // 7) Équation d'Euler pour la rotation : I·ω̇ = M − ω × (I·ω).
        let iw = Vec3::new(ac.ixx * p, ac.iyy * q, ac.izz * r);
        let gyro = st.ang_vel.cross(iw);
        let ang_acc = Vec3::new(
            (moment_body.x - gyro.x) / ac.ixx,
            (moment_body.y - gyro.y) / ac.iyy,
            (moment_body.z - gyro.z) / ac.izz,
        );

        // 8) Intégration (Euler semi-implicite).
        let mut new = *st;
        new.velocity += accel * h;
        new.position += new.velocity * h;
        new.ang_vel += ang_acc * h;

        // Mise à jour de l'orientation : q̇ = ½·q·(0, ω).
        let w = new.ang_vel;
        let omega = Quat::from_xyzw(w.x, w.y, w.z, 0.0);
        let qd = st.orientation * omega;
        let o = st.orientation;
        new.orientation = Quat::from_xyzw(
            o.x + 0.5 * h * qd.x,
            o.y + 0.5 * h * qd.y,
            o.z + 0.5 * h * qd.z,
            o.w + 0.5 * h * qd.w,
        )
        .normalize();

        self.state = new;
        self.fuel_tanks = tanks;
        self.fuel_l = tanks[0] + tanks[1];
        self.line_s = line_s;
        self.ice = ice;
        self.battery = battery;
        self.engine_running = engine_running;
        self.crank_s = crank_s;
        self.telemetry = Telemetry {
            airspeed: v,
            alpha,
            beta,
            lift,
            drag,
            thrust,
            // Décrochage = aile au-delà de l'incidence critique EN VOL. Au sol (ou
            // presque à l'arrêt), un vent de travers donne une « incidence » sans
            // signification : on ne signale rien (sinon alarme et pénalité de
            // mission dès le parking).
            stalled: alpha.abs() > ac.alpha_stall && v > 5.0 && !on_ground,
            on_ground,
            fuel_l: tanks[0] + tanks[1],
            // « Panne sèche » = moteur privé de carburant : réservoirs vides,
            // robinet sur OFF ou sur un réservoir vide.
            out_of_fuel: line_s <= 0.0,
            engine_power,
            ice,
            battery,
            electrical_on,
            alternator_on,
            engine_running,
            cranking: demarreur,
            ground_effect: ge,
            indicated_altitude: new.altitude() + (self.qnh_set - self.qnh_actual) * METERS_PER_HPA,
        };
    }
}

#[cfg(test)]
mod tests_moteur {
    use super::*;

    fn au_sol() -> Simulation {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        sim.cold_and_dark();
        sim
    }

    fn pas(sim: &mut Simulation, s: f32, throttle: f32) {
        let c = Controls { throttle, brake: 1.0, ..Default::default() };
        for _ in 0..(s * 60.0) as usize {
            sim.step(1.0 / 60.0, c);
        }
    }

    #[test]
    fn mise_en_route_a_la_cle() {
        let mut sim = au_sol();
        sim.master_on = true;
        sim.set_mixture(1.0);
        sim.magnetos = Magnetos::Start;
        pas(&mut sim, 0.5, 0.1);
        assert!(sim.telemetry.cranking && !sim.engine_running, "lancement en cours");
        pas(&mut sim, 1.5, 0.1);
        assert!(sim.engine_running, "le moteur doit prendre");
        sim.magnetos = Magnetos::Both;
        sim.master_alt = true;
        pas(&mut sim, 1.0, 0.1);
        assert!(sim.engine_running && sim.telemetry.alternator_on);
    }

    #[test]
    fn pas_de_demarrage_sans_batterie_ni_mixture() {
        let mut sim = au_sol();
        sim.set_mixture(1.0);
        sim.magnetos = Magnetos::Start; // master BAT coupé : pas de démarreur
        pas(&mut sim, 3.0, 0.1);
        assert!(!sim.engine_running);
        sim.master_on = true;
        sim.set_mixture(0.0); // étouffoir : le démarreur tourne, rien ne prend
        pas(&mut sim, 3.0, 0.1);
        assert!(!sim.engine_running);
    }

    #[test]
    fn roulette_de_nez_fait_tourner_au_roulage() {
        // Au roulage (gaz réduits), pied droit à fond (direction négative dans
        // la convention du modèle) : l'avion tourne à DROITE, sur un rayon de taxiway.
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        let cap0 = sim.state.heading_deg();
        for _ in 0..(8.0 * 60.0) as usize {
            sim.step(1.0 / 60.0, Controls { throttle: 0.3, ..Default::default() });
        }
        let p0 = sim.state.position;
        for _ in 0..(12.0 * 60.0) as usize {
            sim.step(1.0 / 60.0, Controls { throttle: 0.18, rudder: -1.0, ..Default::default() });
        }
        let vire = (sim.state.heading_deg() - cap0).rem_euclid(360.0);
        let d = (sim.state.position - p0).length();
        assert!(vire > 60.0 && vire < 200.0, "virage de {vire}° (attendu : à droite)");
        assert!(d > 10.0, "avance de {d} m");
    }

    #[test]
    fn etouffoir_et_cle_off_arretent_le_moteur() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        pas(&mut sim, 0.5, 0.2);
        assert!(sim.engine_running);
        sim.set_mixture(0.0);
        pas(&mut sim, 0.1, 0.2);
        assert!(!sim.engine_running && sim.telemetry.thrust == 0.0);
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        sim.magnetos = Magnetos::Off;
        pas(&mut sim, 0.1, 0.2);
        assert!(!sim.engine_running);
    }

    #[test]
    fn une_seule_magneto_perd_un_peu_de_puissance() {
        assert!(Magnetos::Left.power() < Magnetos::Both.power());
        assert!(mixture_power(0.85) > mixture_power(1.0) && mixture_power(1.0) > 0.95);
        assert_eq!(mixture_power(0.0), 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atmosphere_decroit_avec_altitude() {
        assert!(air_density(0.0) > air_density(3000.0));
        assert!((air_density(0.0) - 1.225).abs() < 0.01);
    }

    #[test]
    fn jour_chaud_air_moins_dense() {
        // ISA pur : rien ne change.
        assert!((air_density_ecart(300.0, 0.0) - air_density(300.0)).abs() < 1e-4);
        assert!((isa_temperature_c(0.0) - 15.0).abs() < 1e-4);
        // Brazzaville l'après-midi : 320 m, ~31 °C, soit ISA + 18.
        let da = density_altitude(320.0, 18.0);
        assert!(da > 850.0 && da < 1050.0, "altitude-densité {da}");
        assert!((density_altitude(500.0, 0.0) - 500.0).abs() < 1.0);
    }

    #[test]
    fn air_humide_un_peu_moins_dense() {
        let sec = air_density_humide(320.0, 18.0, 0.0);
        let moite = air_density_humide(320.0, 18.0, 0.9);
        let perte = 1.0 - moite / sec;
        assert!((0.01..0.03).contains(&perte), "perte {perte}");
        assert!((isa_pressure_hpa(0.0) - 1013.25).abs() < 0.1);
        assert!((isa_pressure_hpa(1000.0) - 898.7).abs() < 1.0);
    }

    #[test]
    fn thermiques_montent_fort_et_descendent_doux() {
        let n = 20_000;
        let v: Vec<f32> = (0..n).map(|i| thermique(1.0, i as f32 * 0.1)).collect();
        let moy = v.iter().sum::<f32>() / n as f32;
        let max = v.iter().cloned().fold(f32::MIN, f32::max);
        let min = v.iter().cloned().fold(f32::MAX, f32::min);
        assert!(moy.abs() < 0.25, "moyenne {moy}");
        assert!(max > 1.5 && min > -0.8 && max > -3.0 * min, "max {max} min {min}");
        assert_eq!(thermique(0.0, 12.0), 0.0);
    }

    #[test]
    fn decollage_plus_long_par_jour_chaud() {
        // Même avion, même poussée : par forte chaleur, il faut plus de piste
        // pour atteindre 55 kt.
        let roulage = |ecart: f32| {
            let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
            sim.ecart_isa_c = ecart;
            let c = Controls { throttle: 1.0, ..Controls::default() };
            let x0 = sim.state.position;
            for _ in 0..6000 {
                sim.step(1.0 / 120.0, c);
                if sim.state.airspeed() > 55.0 * 0.514_44 {
                    break;
                }
            }
            (sim.state.position - x0).length()
        };
        let froid = roulage(0.0);
        let chaud = roulage(20.0);
        assert!(chaud > froid * 1.04, "ISA {froid:.0} m, ISA+20 {chaud:.0} m");
    }

    #[test]
    fn decrochage_fait_chuter_la_portance() {
        let ac = Aircraft::cessna_172();
        let cl_normal = ac.lift_coefficient(0.09, 0.0, 0.0, 0.0); // ~5°
        let cl_pre_stall = ac.lift_coefficient(0.26, 0.0, 0.0, 0.0); // ~15°, proche du max
        let cl_post_stall = ac.lift_coefficient(0.45, 0.0, 0.0, 0.0); // ~26°, décroché
        assert!(cl_pre_stall > cl_normal, "la portance monte avant le décrochage");
        assert!(cl_post_stall < cl_pre_stall, "la portance s'effondre après le décrochage");
    }

    #[test]
    fn volets_augmentent_la_portance() {
        let ac = Aircraft::cessna_172();
        let sans = ac.lift_coefficient(0.09, 0.0, 0.0, 0.0);
        let avec = ac.lift_coefficient(0.09, 0.0, 0.0, 1.0);
        assert!(avec > sans, "les volets doivent augmenter la portance");
    }

    #[test]
    fn manche_a_droite_incline_et_vire_a_droite() {
        // Convention : aileron > 0 = manche à droite → inclinaison > 0 (aile
        // droite basse) → le cap augmente (virage à droite).
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 50.0));
        let c = Controls { throttle: 0.65, aileron: 0.3, ..Controls::default() };
        for _ in 0..60 {
            sim.step(1.0 / 120.0, c);
        }
        let roll = sim.state.roll_deg();
        assert!(roll > 3.0, "inclinaison après 0,5 s : {roll}");
        let neutre = Controls { throttle: 0.65, ..Controls::default() };
        for _ in 0..360 {
            sim.step(1.0 / 120.0, neutre);
        }
        let hdg = sim.state.heading_deg();
        assert!(hdg > 2.0 && hdg < 180.0, "cap après 3,5 s : {hdg}");
    }

    #[test]
    fn au_sol_l_avion_reste_pose() {
        // Moteur coupé, roues au sol : l'avion doit rester posé (ni s'enfoncer,
        // ni décoller tout seul, ni se renverser) sur 8 s.
        let ac = Aircraft::cessna_172();
        let mut sim = Simulation::new(ac, State::on_ground());
        let c = Controls::default(); // tout à zéro
        for _ in 0..(8 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        let alt = sim.state.altitude();
        assert!(alt > 1.2 && alt < 1.8, "le CG devrait rester ~1.5 m : {alt}");
        assert!(sim.state.airspeed() < 2.0, "l'avion ne devrait pas rouler tout seul");
        assert!(sim.telemetry.on_ground, "les roues devraient toucher le sol");
        assert!(sim.state.pitch_deg().abs() < 5.0, "l'avion ne devrait pas basculer");
    }

    #[test]
    fn helice_en_moulinet_freine_gaz_reduits() {
        // Même vol, gaz réduits : avec la traînée de moulinet, l'avion perd plus
        // de vitesse ; plein gaz, cette traînée n'existe pas.
        let vitesse_apres = |windmill_cd: f32, throttle: f32| {
            let ac = Aircraft { windmill_cd, ..Aircraft::cessna_172() };
            let mut sim = Simulation::new(ac, State::level_flight(1000.0, 45.0));
            for _ in 0..(3 * 120) {
                sim.step(1.0 / 120.0, Controls { throttle, ..Controls::default() });
            }
            sim.telemetry.airspeed
        };
        assert!(vitesse_apres(0.15, 0.0) < vitesse_apres(0.0, 0.0) - 0.3, "le moulinet devrait freiner");
        let (a, b) = (vitesse_apres(0.15, 1.0), vitesse_apres(0.0, 1.0));
        assert!((a - b).abs() < 1e-3, "plein gaz, pas de traînée de moulinet ({a} vs {b})");
    }

    #[test]
    fn poussee_baisse_avec_l_altitude() {
        // Moteur atmosphérique : moins d'air, moins de puissance.
        let poussee = |alt: f32| {
            let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(alt, 40.0));
            sim.step(1.0 / 120.0, Controls { throttle: 1.0, ..Controls::default() });
            sim.telemetry.thrust
        };
        let (bas, haut) = (poussee(100.0), poussee(2500.0));
        assert!(haut < 0.85 * bas, "poussée à 2 500 m ({haut:.0} N) vs 100 m ({bas:.0} N)");
    }

    #[test]
    fn pas_de_decrochage_signale_au_parking_par_vent_de_travers() {
        // Avion arrêté au sol, vent de travers de 6 m/s : l'« incidence » mesurée
        // n'a pas de sens, l'alarme de décrochage ne doit pas se déclencher.
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground()).with_wind(270.0, 6.0, 0.0);
        let c = Controls { brake: 1.0, ..Controls::default() };
        for _ in 0..(3 * 120) {
            sim.step(1.0 / 120.0, c);
            assert!(!sim.telemetry.stalled, "décrochage signalé au sol");
        }
    }

    #[test]
    fn decollage_depuis_la_piste() {
        // Plein gaz depuis l'arrêt, puis rotation : l'avion doit quitter le sol.
        let ac = Aircraft::cessna_172();
        let mut sim = Simulation::new(ac, State::on_ground());
        let mut airborne = false;
        for _ in 0..(35 * 120) {
            // Volets de décollage, et rotation (manche tiré) à la vitesse de
            // rotation (≈ 55 kt = 28 m/s), comme un pilote — pas à un instant fixe.
            let elevator = if sim.telemetry.airspeed > 28.0 { 0.5 } else { 0.0 };
            let c = Controls { throttle: 1.0, elevator, flaps: 0.3, ..Default::default() };
            sim.step(1.0 / 120.0, c);
            if sim.state.altitude() > 8.0 {
                airborne = true;
                break;
            }
        }
        assert!(
            airborne,
            "l'avion aurait dû décoller ; vitesse finale = {:.1} m/s, alt = {:.1} m",
            sim.state.airspeed(),
            sim.state.altitude()
        );
    }

    #[test]
    fn vol_en_palier_reste_a_peu_pres_stable() {
        // Avec un peu de gaz et un vol proche du palier, l'avion ne doit pas
        // partir en vrille ni tomber comme une pierre en 5 s.
        let ac = Aircraft::cessna_172();
        let mut sim = Simulation::new(ac, State::level_flight(1000.0, 52.0));
        let c = Controls { throttle: 0.6, ..Default::default() };
        for _ in 0..(5 * 60) {
            sim.step(1.0 / 60.0, c);
        }
        let alt = sim.state.altitude();
        let spd = sim.state.airspeed();
        assert!(alt > 700.0 && alt < 1300.0, "altitude dérive trop : {alt}");
        assert!(spd > 25.0 && spd < 90.0, "vitesse dérive trop : {spd}");
        assert!(sim.state.orientation.is_finite(), "orientation devenue invalide");
    }

    #[test]
    fn cabrer_fait_monter_le_nez() {
        let ac = Aircraft::cessna_172();
        let mut sim = Simulation::new(ac, State::level_flight(1000.0, 55.0));
        let c = Controls { elevator: 0.5, throttle: 0.6, ..Default::default() };
        for _ in 0..30 {
            sim.step(1.0 / 60.0, c);
        }
        assert!(sim.state.pitch_deg() > 2.0, "le nez devrait monter, tangage = {}", sim.state.pitch_deg());
    }

    #[test]
    fn presets_avion_distincts() {
        let c = Aircraft::cessna_172();
        let p = Aircraft::piper_pa28();
        let d = Aircraft::diamond_da40();
        // Traînée parasite croissante : DA40 (lisse) < C172 < PA28.
        assert!(d.cd0 < c.cd0 && c.cd0 < p.cd0, "cd0 : DA40 < C172 < PA28");
        // from_code renvoie le bon preset, insensible à la casse, défaut C172.
        assert_eq!(Aircraft::from_code("DA40").mass, d.mass);
        assert_eq!(Aircraft::from_code("pa28").wing_area, p.wing_area);
        assert_eq!(Aircraft::from_code("inconnu").cd0, c.cd0);
    }

    #[test]
    fn da40_plus_rapide_que_pa28_plein_gaz() {
        // Même poussée plein gaz depuis le même palier : le DA40 (plus lisse,
        // hélice efficace plus haut) atteint une vitesse-air supérieure au PA28.
        let cruise = |ac: Aircraft| {
            let mut sim = Simulation::new(ac, State::level_flight(1000.0, 60.0));
            let c = Controls { throttle: 1.0, ..Default::default() };
            let mut vmax = 0.0_f32;
            for _ in 0..(40 * 120) {
                sim.step(1.0 / 120.0, c);
                vmax = vmax.max(sim.telemetry.airspeed);
            }
            vmax
        };
        let da = cruise(Aircraft::diamond_da40());
        let pa = cruise(Aircraft::piper_pa28());
        // Sim déterministe : l'écart (≈2 m/s) est stable d'un run à l'autre.
        assert!(da > pa + 1.0, "DA40 ({da:.1}) devrait croiser plus vite que PA28 ({pa:.1})");
    }

    #[test]
    fn qnh_bien_cale_pas_d_erreur() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 50.0));
        // Calage = pression réelle (toutes deux standard) : pas d'erreur.
        sim.step(1.0 / 120.0, Controls::default());
        assert!(
            (sim.indicated_altitude() - sim.state.altitude()).abs() < 0.5,
            "bien calé, l'altitude indiquée doit coller à la vraie"
        );
    }

    #[test]
    fn qnh_mal_cale_decale_l_altitude() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 50.0));
        // Calage trop bas d'environ 13 hPa : l'altimètre sous-lit (~107 m).
        sim.set_qnh(1000.0); // réel reste 1013.25
        sim.step(1.0 / 120.0, Controls::default());
        let erreur = sim.indicated_altitude() - sim.state.altitude();
        assert!(erreur < -50.0, "calage trop bas => altitude indiquée plus faible : {erreur:.0} m");
        // Caler plus haut remonte l'altitude indiquée.
        sim.set_qnh(1030.0);
        sim.step(1.0 / 120.0, Controls::default());
        assert!(
            sim.indicated_altitude() > sim.state.altitude() + 50.0,
            "calage trop haut => altitude indiquée plus forte"
        );
    }

    #[test]
    fn qnh_borne_dans_une_plage_realiste() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        sim.set_qnh(5000.0);
        assert!(sim.qnh_set() <= 1100.0, "QNH borné en haut");
        sim.set_qnh(0.0);
        assert!(sim.qnh_set() >= 900.0, "QNH borné en bas");
    }

    #[test]
    fn effet_de_sol_facteur_coherent() {
        let b = 10.9;
        let bas = ground_effect_factor(1.0, b); // au ras du sol
        let haut = ground_effect_factor(50.0, b); // loin du sol
        assert!(bas < haut, "près du sol le facteur doit être plus faible : {bas} < {haut}");
        assert!(haut > 0.95, "loin du sol, pas d'effet (facteur ~1) : {haut}");
        assert!(bas < 0.8, "au ras du sol, réduction nette de traînée induite : {bas}");
    }

    #[test]
    fn effet_de_sol_reduit_la_trainee_a_densite_egale() {
        // Même altitude (donc même densité d'air) mais sol plus ou moins bas :
        // en effet de sol, la traînée doit être plus faible.
        let drag_avec_sol = |ground: f32| {
            let sim_state = State::level_flight(2.0, 50.0); // 2 m d'altitude
            let mut sim = Simulation::new(Aircraft::cessna_172(), sim_state);
            let terrain = move |_n: f32, _e: f32| ground;
            sim.step_with_terrain(1.0 / 120.0, Controls { throttle: 0.6, ..Default::default() }, terrain);
            sim.telemetry.drag
        };
        let en_effet_sol = drag_avec_sol(0.0); // sol à 0 -> AGL 2 m (effet de sol marqué)
        let hors_effet = drag_avec_sol(-300.0); // sol très bas -> AGL ~302 m (aucun effet)
        assert!(
            en_effet_sol < hors_effet,
            "effet de sol : moins de traînée à densité égale ({en_effet_sol:.1} < {hors_effet:.1})"
        );
    }

    #[test]
    fn trim_oriente_le_nez_mains_lachees() {
        // Mains lâchées (elevator = 0), le trim seul doit cabrer ou piquer.
        let pitch_after = |trim: f32| {
            let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
            sim.set_trim(trim);
            let c = Controls { throttle: 0.6, ..Default::default() };
            for _ in 0..(4 * 120) {
                sim.step(1.0 / 120.0, c);
            }
            sim.state.pitch_deg()
        };
        let neutre = pitch_after(0.0);
        assert!(pitch_after(0.5) > neutre + 1.0, "trim cabreur => nez plus haut");
        assert!(pitch_after(-0.5) < neutre - 1.0, "trim piqueur => nez plus bas");
    }

    #[test]
    fn trim_borne_et_ajustable() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        sim.set_trim(5.0);
        assert!((sim.trim() - 1.0).abs() < 1e-6, "trim borné à +1");
        sim.set_trim(0.0);
        sim.adjust_trim(-0.3);
        assert!((sim.trim() + 0.3).abs() < 1e-6, "ajustement relatif");
        sim.adjust_trim(-5.0);
        assert!((sim.trim() + 1.0).abs() < 1e-6, "trim borné à -1");
    }

    #[test]
    fn batterie_se_decharge_moteur_coupe() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        sim.fail_engine(); // alternateur à l'arrêt : on tire sur la batterie
        let b0 = sim.battery();
        let c = Controls::default();
        for _ in 0..(60 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!(sim.battery() < b0, "sans alternateur la batterie doit se vider : {} < {}", sim.battery(), b0);
    }

    #[test]
    fn alternateur_recharge_la_batterie() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        sim.set_battery(0.3);
        let c = Controls { throttle: 0.6, ..Default::default() };
        for _ in 0..(30 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!(sim.battery() > 0.3, "l'alternateur doit recharger : {}", sim.battery());
        assert!(sim.telemetry.electrical_on, "le bus doit être alimenté moteur tournant");
        assert!(sim.telemetry.alternator_on, "l'alternateur doit tourner");
    }

    #[test]
    fn master_off_coupe_l_electricite_et_fige_la_batterie() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        sim.set_master(false);
        let c = Controls { throttle: 0.6, ..Default::default() };
        sim.step(1.0 / 120.0, c);
        assert!(!sim.telemetry.electrical_on, "master coupé => pas d'électricité");
        let b = sim.battery();
        for _ in 0..(60 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!((sim.battery() - b).abs() < 1e-3, "batterie figée master coupé : {} vs {}", sim.battery(), b);
    }

    #[test]
    fn givre_degrade_portance_et_augmente_trainee() {
        let step_once = |ice: f32| {
            let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
            sim.set_ice(ice);
            sim.step(1.0 / 120.0, Controls { throttle: 0.6, ..Default::default() });
            (sim.telemetry.lift, sim.telemetry.drag)
        };
        let (l0, d0) = step_once(0.0);
        let (l1, d1) = step_once(1.0);
        assert!(l1 < l0, "le givre doit réduire la portance : {l1:.0} < {l0:.0}");
        assert!(d1 > d0, "le givre doit augmenter la traînée : {d1:.0} > {d0:.0}");
    }

    #[test]
    fn givre_s_accumule_puis_se_sublime() {
        let c = Controls { throttle: 0.6, ..Default::default() };
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(3000.0, 55.0));
        sim.set_icing(1.0); // conditions givrantes fortes
        for _ in 0..(60 * 120) {
            sim.step(1.0 / 120.0, c); // 60 s
        }
        let givre = sim.ice();
        assert!(givre > 0.1, "le givre doit s'accumuler en conditions givrantes : {givre}");
        // On quitte les conditions givrantes : le givre doit diminuer.
        sim.set_icing(0.0);
        for _ in 0..(120 * 120) {
            sim.step(1.0 / 120.0, c); // 120 s
        }
        assert!(sim.ice() < givre, "hors conditions, le givre doit se sublimer : {} < {}", sim.ice(), givre);
    }

    #[test]
    fn degivrage_enleve_le_givre() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        sim.set_ice(0.8);
        sim.deice();
        assert!(sim.ice() < 0.01, "le dégivreur doit tout enlever : {}", sim.ice());
    }

    #[test]
    fn panne_moteur_coupe_la_poussee_sans_consommer() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        sim.fail_engine();
        let c = Controls { throttle: 1.0, ..Default::default() };
        sim.step(1.0 / 120.0, c);
        assert!(sim.telemetry.thrust.abs() < 1.0, "poussée nulle en panne : {}", sim.telemetry.thrust);
        // Un moteur arrêté ne brûle pas de carburant.
        let fuel0 = sim.fuel_l();
        for _ in 0..(20 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!((sim.fuel_l() - fuel0).abs() < 1e-3, "un moteur en panne ne consomme pas");
        assert!(sim.state.orientation.is_finite(), "l'avion devrait planer proprement");
        assert!(sim.telemetry.engine_power <= 0.0 && !sim.telemetry.out_of_fuel, "panne moteur, pas panne sèche");
    }

    #[test]
    fn redemarrage_retablit_la_poussee() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        let c = Controls { throttle: 1.0, ..Default::default() };
        sim.fail_engine();
        sim.step(1.0 / 120.0, c);
        assert!(sim.telemetry.thrust.abs() < 1.0);
        sim.restart_engine();
        sim.step(1.0 / 120.0, c);
        assert!(sim.telemetry.thrust > 100.0, "la poussée doit revenir : {}", sim.telemetry.thrust);
    }

    #[test]
    fn panne_partielle_reduit_la_poussee_de_moitie() {
        let thrust_at = |power: f32| {
            let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
            sim.set_engine_power(power);
            sim.step(1.0 / 120.0, Controls { throttle: 1.0, ..Default::default() });
            sim.telemetry.thrust
        };
        let full = thrust_at(1.0);
        let half = thrust_at(0.5);
        assert!(full > 100.0);
        assert!((half - full * 0.5).abs() < full * 0.05, "mi-régime ≈ mi-poussée : {half} vs {full}");
    }

    #[test]
    fn le_carburant_se_consomme_et_allege_l_avion() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        let plein = sim.fuel_l();
        let m0 = sim.total_mass();
        let c = Controls { throttle: 1.0, ..Default::default() };
        for _ in 0..(120 * 120) {
            sim.step(1.0 / 120.0, c); // 120 s plein gaz
        }
        assert!(sim.fuel_l() < plein, "le carburant doit baisser : {} -> {}", plein, sim.fuel_l());
        assert!(sim.total_mass() < m0, "l'avion doit s'alléger : {} -> {}", m0, sim.total_mass());
        assert!((0.0..=1.0).contains(&sim.fuel_fraction()), "fraction hors bornes");
    }

    #[test]
    fn panne_seche_coupe_le_moteur() {
        // Réservoir presque vide : en quelques secondes plein gaz, panne sèche.
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        sim.set_fuel(0.05);
        let c = Controls { throttle: 1.0, ..Default::default() };
        for _ in 0..(30 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!(sim.fuel_l() <= 0.0, "le réservoir devrait être vide");
        assert!(sim.telemetry.out_of_fuel, "la panne sèche devrait être signalée");
        assert!(sim.telemetry.thrust.abs() < 1.0, "plus de poussée sans carburant : {}", sim.telemetry.thrust);
        assert!(sim.state.orientation.is_finite(), "l'état devrait rester valide (plané)");
    }

    #[test]
    fn selecteur_off_arrete_le_moteur_apres_les_canalisations() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        let c = Controls { throttle: 0.8, ..Default::default() };
        sim.set_fuel_selector(FuelSelector::Off);
        // Quelques secondes : le carburant des canalisations suffit encore.
        for _ in 0..(5 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!(!sim.telemetry.out_of_fuel && sim.telemetry.thrust > 100.0, "encore alimenté");
        // Au-delà de la réserve : arrêt, alors que les réservoirs sont pleins.
        for _ in 0..(10 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!(sim.telemetry.out_of_fuel && sim.telemetry.thrust.abs() < 1.0);
        assert!(sim.fuel_l() > 150.0, "réservoirs toujours pleins : {}", sim.fuel_l());
        // Robinet rouvert : le moteur repart.
        sim.set_fuel_selector(FuelSelector::Both);
        sim.step(1.0 / 120.0, c);
        assert!(!sim.telemetry.out_of_fuel && sim.telemetry.thrust > 100.0);
    }

    #[test]
    fn reservoir_selectionne_vide_panne_meme_si_l_autre_est_plein() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        sim.set_tanks(0.0, 80.0);
        sim.set_fuel_selector(FuelSelector::Left);
        let c = Controls { throttle: 0.8, ..Default::default() };
        for _ in 0..(15 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        assert!(sim.telemetry.out_of_fuel, "réservoir gauche vide : panne");
        sim.set_fuel_selector(FuelSelector::Right);
        sim.step(1.0 / 120.0, c);
        assert!(!sim.telemetry.out_of_fuel);
    }

    #[test]
    fn consommation_sur_le_reservoir_choisi() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 55.0));
        let c = Controls { throttle: 1.0, ..Default::default() };
        sim.set_fuel_selector(FuelSelector::Left);
        for _ in 0..(60 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        let [l, r] = sim.fuel_tanks;
        let plein = sim.aircraft.fuel_capacity_l / 2.0;
        assert!(l < plein && (r - plein).abs() < 1e-3, "gauche {l}, droit {r}");
        // En BOTH, les deux baissent autant.
        sim.refuel();
        sim.set_fuel_selector(FuelSelector::Both);
        for _ in 0..(60 * 120) {
            sim.step(1.0 / 120.0, c);
        }
        let [l, r] = sim.fuel_tanks;
        assert!(l < plein && (l - r).abs() < 1e-3, "gauche {l}, droit {r}");
        assert!((sim.fuel_l() - (l + r)).abs() < 1e-3);
    }

    #[test]
    fn refaire_le_plein_remet_a_capacite() {
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        sim.set_fuel(10.0);
        sim.refuel();
        assert!((sim.fuel_l() - Aircraft::cessna_172().fuel_capacity_l).abs() < 0.01);
        assert!((sim.fuel_fraction() - 1.0).abs() < 0.01);
    }

    #[test]
    fn meteo_le_vent_forcit_avec_altitude() {
        let wind_at = |alt: f32| {
            let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(alt, 50.0));
            sim.set_weather(Weather::from_bearing(270.0, 2.0, 3.0, 0.0, 1500.0, 3000.0, 0.0));
            sim.step(1.0 / 120.0, Controls::default());
            sim.wind_speed()
        };
        assert!(
            wind_at(3000.0) > wind_at(0.0) + 5.0,
            "le vent doit forcir avec l'altitude : {} (3000 m) vs {} (sol)",
            wind_at(3000.0),
            wind_at(0.0)
        );
    }

    #[test]
    fn meteo_couche_givrante_bornee_en_altitude() {
        let icing_at = |alt: f32| {
            let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(alt, 50.0));
            sim.set_weather(Weather::from_bearing(270.0, 2.0, 0.0, 0.0, 1500.0, 3000.0, 1.0));
            sim.step(1.0 / 120.0, Controls::default());
            sim.icing_rate()
        };
        assert!(icing_at(2000.0) > 0.5, "dans la couche : conditions givrantes");
        assert_eq!(icing_at(500.0), 0.0, "sous la couche : pas de givrage");
        assert_eq!(icing_at(4000.0), 0.0, "au-dessus de la couche : pas de givrage");
    }

    #[test]
    fn vent_debout_augmente_la_vitesse_air() {
        // Cap Nord à 50 m/s sol, vent de 10 m/s venant du Nord (debout) :
        // la vitesse-air doit grimper vers 60 m/s.
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 50.0));
        sim.set_wind(0.0, 10.0, 0.0);
        let sol = sim.state.airspeed();
        sim.step(1.0 / 120.0, Controls { throttle: 0.6, ..Default::default() });
        assert!(
            sim.telemetry.airspeed > sol + 5.0,
            "vent debout : vitesse-air {} doit dépasser vitesse sol {}",
            sim.telemetry.airspeed,
            sol
        );
    }

    #[test]
    fn vent_arriere_reduit_la_vitesse_air() {
        // Même cap, vent du Sud (arrière) : la vitesse-air chute vers 40 m/s.
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 50.0));
        sim.set_wind(180.0, 10.0, 0.0);
        let sol = sim.state.airspeed();
        sim.step(1.0 / 120.0, Controls { throttle: 0.6, ..Default::default() });
        assert!(
            sim.telemetry.airspeed < sol - 5.0,
            "vent arrière : vitesse-air {} doit être sous la vitesse sol {}",
            sim.telemetry.airspeed,
            sol
        );
    }

    #[test]
    fn vent_de_travers_cree_du_derapage() {
        // Vent de l'Est pur sur un cap Nord : dérapage (β) non nul.
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::level_flight(1000.0, 50.0));
        sim.set_wind(90.0, 12.0, 0.0);
        sim.step(1.0 / 120.0, Controls { throttle: 0.6, ..Default::default() });
        assert!(
            sim.telemetry.beta.abs() > 0.05,
            "vent de travers : un dérapage est attendu, β = {}",
            sim.telemetry.beta
        );
    }

    #[test]
    fn provenance_du_vent_coherente() {
        // Un vent "de 270°" (Ouest) se déplace vers l'Est (+Y), et la provenance
        // relue doit valoir 270°.
        let mut sim = Simulation::new(Aircraft::cessna_172(), State::on_ground());
        sim.set_wind(270.0, 8.0, 0.0);
        assert!(sim.wind.y > 7.0, "un vent d'Ouest doit souffler vers l'Est (+Y) : {:?}", sim.wind);
        assert!((sim.wind_speed() - 8.0).abs() < 0.01);
        assert!((sim.wind_bearing_from_deg() - 270.0).abs() < 0.5);
    }

    #[test]
    fn repos_sur_un_terrain_en_relief() {
        // Terrain surélevé à 50 m : posé dessus, l'avion doit tenir à ~51.5 m
        // (50 m de sol + 1.5 m de hauteur de train), sans traverser ni être éjecté.
        let ac = Aircraft::cessna_172();
        let mut st = State::on_ground();
        st.position.z = -(50.0 + 1.48); // roues sur le relief
        let mut sim = Simulation::new(ac, st);
        let terrain = |_n: f32, _e: f32| 50.0_f32;
        for _ in 0..(6 * 120) {
            sim.step_with_terrain(1.0 / 120.0, Controls::default(), terrain);
        }
        let alt = sim.state.altitude();
        assert!(alt > 51.0 && alt < 52.0, "devrait rester posé vers 51.5 m : {alt}");
        assert!(sim.telemetry.on_ground, "les roues devraient toucher le relief");
    }
}
