# Afrique centrale — données des cartes aéronautiques

`aerodromes.json` (aérodromes, pistes, fréquences et balises radio des pays de la CEEAC :
Congo, R. D. Congo, Gabon, Cameroun, Centrafrique, Tchad, Guinée équatoriale,
São Tomé-et-Principe, Angola, Rwanda, Burundi) est extrait d'**OurAirports**
(https://ourairports.com, miroir https://github.com/davidmegginson/ourairports-data),
publié dans le **domaine public** (Unlicense).

`geo.json` (frontières, côtes, fleuves et lacs simplifiés) est extrait de
**Natural Earth** 1:10 m (https://www.naturalearthdata.com), **domaine public**.

Régénération : `python tools/afrique_centrale.py` (les fichiers bruts sont téléchargés dans
`cache/`, non versionné).

Points de report, zones réglementées et fréquences de la CTR de Brazzaville
(`crates/sim-bevy/src/plan_vol.rs`) : faits relevés sur la VAC de Maya-Maya (AIP ASECNA,
amendement 12/18), positions à environ 1 km près. Aucune carte officielle (ASECNA, RVA ou
autre) n'est copiée dans le jeu : toutes les cartes sont dessinées par le jeu. Elles sont
destinées à l'entraînement et ne doivent pas servir à un vol réel.
