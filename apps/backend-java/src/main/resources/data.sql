-- Jeu de données initial du catalogue (joué au démarrage sur H2).
-- Les licences des contenus réels doivent être vérifiées avant toute
-- redistribution : ces entrées sont des exemples neutres.

INSERT INTO aircraft (code, name, manufacturer, category, cruise_speed_kt, service_ceiling_ft, description) VALUES
 ('C172', 'Cessna 172 Skyhawk', 'Cessna', 'SEP', 122, 14000, 'Quadriplace école à train fixe, le modèle de vol de référence.'),
 ('PA28', 'Piper PA-28 Cherokee', 'Piper', 'SEP', 108, 14000, 'Monomoteur d''entraînement classique.'),
 ('DA40', 'Diamond DA40', 'Diamond', 'SEP', 150, 16400, 'Monomoteur composite moderne.');

INSERT INTO scenario (code, title, airport_icao, difficulty, description) VALUES
 ('FIRST_SOLO', 'Premier solo', 'LFXX', 1, 'Tour de piste simple par beau temps.'),
 ('ILS_APPROACH', 'Approche ILS', 'LFXX', 3, 'Approche aux instruments, cap Nord, PAPI et glide.'),
 ('NIGHT_VFR', 'VFR de nuit', 'LFXX', 2, 'Navigation de nuit vers l''aérodrome éclairé.');

-- Historique de versions d'assets pour les mises à jour différentielles.
-- Le client envoie sa version courante ; le serveur renvoie les lignes plus
-- récentes (version > sinceVersion).
INSERT INTO asset_version (path, asset_type, version, sha256, size_bytes, url, revoked) VALUES
 ('world/region-alpha/terrain.bin', 'TERRAIN', 1, '0000000000000000000000000000000000000000000000000000000000000000', 1048576, '/assets/world/region-alpha/terrain.bin', false),
 ('aircraft/c172/model.glb', 'MODEL', 1, '1111111111111111111111111111111111111111111111111111111111111111', 524288, '/assets/aircraft/c172/model.glb', false),
 ('aircraft/c172/model.glb', 'MODEL', 2, '2222222222222222222222222222222222222222222222222222222222222222', 530112, '/assets/aircraft/c172/model.glb', false);

-- Cursus : leçons théoriques (programme du centre de formation). Textes
-- originaux, à vocation pédagogique.
INSERT INTO lesson (code, module, title, order_index, summary, content, scenario_code) VALUES
 ('aero-portance', 'AERODYNAMIQUE', 'Portance et décrochage', 1,
  'Comment l''aile crée la portance, et pourquoi elle décroche.',
  'La portance naît de la différence de pression entre l''intrados et l''extrados de l''aile. Elle est proportionnelle à la pression dynamique (½·ρ·V²), à la surface alaire et au coefficient de portance. Ce coefficient croît avec l''incidence jusqu''à une valeur critique : au-delà, l''écoulement décolle de l''aile, la portance s''effondre — c''est le décrochage. On le repousse en abaissant l''incidence.',
  'FIRST_SOLO'),
 ('aero-trainee', 'AERODYNAMIQUE', 'Traînée et finesse', 2,
  'Traînée parasite, traînée induite et effet de sol.',
  'La traînée totale additionne une traînée parasite (forme, frottement) et une traînée induite liée à la portance (proportionnelle au carré du CL). Près du sol, la traînée induite diminue (effet de sol) : l''avion flotte à l''arrondi. La finesse (portance sur traînée) détermine la distance de plané moteur coupé.',
  NULL),
 ('meteo-vent', 'METEO', 'Vent, QNH et vitesse-air', 1,
  'Vitesse sol contre vitesse-air, et le calage altimétrique.',
  'Les forces aérodynamiques dépendent de la vitesse-air (vitesse par rapport à la masse d''air), pas de la vitesse sol : un vent debout augmente la vitesse-air, un vent arrière la diminue. L''altimètre se cale sur une pression de référence (QNH) : mal calé, il indique une altitude fausse (environ 27 ft par hPa d''écart).',
  NULL),
 ('meteo-givrage', 'METEO', 'Givrage', 2,
  'Formation du givre et effets sur le vol.',
  'En conditions givrantes (humidité et températures proches de 0 °C), de la glace s''accumule sur la cellule : la portance baisse, la traînée et la masse augmentent, le décrochage survient plus tôt. On évite la couche givrante ou on utilise le dégivrage.',
  NULL),
 ('nav-cap', 'NAVIGATION', 'Cap, route et dérive', 1,
  'Tenir un cap et corriger la dérive due au vent.',
  'Le cap est l''orientation du nez (0° = Nord, 90° = Est). Sous l''effet d''un vent de travers, la trajectoire sol (route) diffère du cap : on corrige en affichant un cap qui compense la dérive. Le compas et le conservateur de cap servent à tenir cette référence.',
  NULL),
 ('sys-moteur', 'SYSTEMES', 'Moteur, hélice et carburant', 1,
  'Production de la poussée et gestion du carburant.',
  'L''hélice convertit la puissance moteur en poussée, qui chute quand la vitesse augmente. Le carburant se consomme selon le régime et allège l''avion au fil du vol ; réservoir vide, c''est la panne sèche. Une panne moteur impose un plané à la vitesse de finesse maximale.',
  NULL),
 ('sys-elec', 'SYSTEMES', 'Circuit électrique', 2,
  'Batterie, alternateur et interrupteur général.',
  'L''alternateur, entraîné par le moteur, alimente le bus électrique et recharge la batterie. Moteur arrêté, la batterie seule alimente les instruments et se décharge. L''interrupteur général (master) coupe tout le bus : plus d''instruments ni de feux.',
  NULL),
 ('proc-decollage', 'PROCEDURES', 'Décollage', 1,
  'Du roulage à la montée initiale.',
  'Plein gaz, l''avion accélère ; à la vitesse de rotation on tire légèrement sur le manche pour décoller, puis on établit une montée stabilisée. Les volets de décollage réduisent la vitesse de décollage. On surveille la vitesse et l''axe de piste.',
  'FIRST_SOLO'),
 ('proc-ils', 'PROCEDURES', 'Approche ILS', 2,
  'Suivre le localizer et le plan de descente.',
  'L''ILS guide vers la piste : le localizer donne l''alignement latéral, le glide le plan de descente (environ 3°). On centre les deux aiguilles de la croix de guidage ; les feux PAPI confirment le plan (deux blancs et deux rouges = sur le plan). On vise un toucher en douceur.',
  'ILS_APPROACH');

-- Quiz (QCM auto-corrigés) de quelques leçons ; correct_index est 0-basé.
INSERT INTO quiz_question (lesson_code, order_index, prompt, choices, correct_index) VALUES
 ('aero-portance', 1, 'Que se passe-t-il au-delà de l''incidence critique ?',
  'La portance augmente encore|La portance s''effondre (décrochage)|La traînée disparaît|Rien de particulier', 1),
 ('aero-portance', 2, 'De quoi dépend la pression dynamique ?',
  'De la couleur de l''avion|Du carré de la vitesse-air|De l''heure de la journée|Du poids seul', 1),
 ('meteo-vent', 1, 'Un vent debout, par rapport à la vitesse sol, rend la vitesse-air :',
  'Plus faible|Identique|Plus élevée|Nulle', 2),
 ('meteo-vent', 2, 'Un altimètre mal calé (QNH réglé trop bas) indique une altitude :',
  'Exacte|Plus élevée que la réalité|Plus faible que la réalité|Négative', 2),
 ('proc-ils', 1, 'Sur les PAPI, « deux blancs, deux rouges » signifie :',
  'Trop haut|Trop bas|Sur le plan|Hors service', 2);
