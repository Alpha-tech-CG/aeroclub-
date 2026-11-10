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
