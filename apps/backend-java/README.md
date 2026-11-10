# backend-java — services web (Jalon 3)

Backend **Spring Boot** de l'Académie de Pilotage : comptes (JWT), catalogue
(avions / scénarios) et **mises à jour différentielles** des assets. Aucune
logique temps réel ici — le moteur de vol et le rendu restent dans le client
Rust [`sim-bevy`](../sim-natif). C'est la fondation du Jalon 3, à étoffer.

> ⚠️ Fondation. Les endpoints et le modèle de données sont en place et
> cohérents, mais le projet **n'a pas encore été compilé** (ni Maven ni Gradle
> installés sur la machine de dev). Première compilation = téléchargement des
> dépendances Spring depuis Internet.

## Pile

- **Java 21**, **Spring Boot 3.3** (web, security, data-jpa, validation, actuator)
- **JWT** via `jjwt` 0.12 (HMAC-SHA256)
- **H2 en mémoire** par défaut (démarre sans base) · **PostgreSQL** en prod
  (profil `postgres`)

## Lancer

Il faut **Maven** (le JDK 21 suffit pour exécuter, pas pour builder).

```bash
cd apps/backend-java
mvn spring-boot:run
```

Sans Maven installé : ouvrir le dossier dans IntelliJ IDEA / VS Code (extension
Java) et lancer `BackendApplication`. Le serveur écoute sur `http://localhost:8080`.

### Avec PostgreSQL

```bash
SPRING_PROFILES_ACTIVE=postgres \
DB_URL=jdbc:postgresql://localhost:5432/academie \
DB_USER=academie DB_PASSWORD=academie \
APP_JWT_SECRET=un-secret-d-au-moins-32-octets-aleatoire \
mvn spring-boot:run
```

## API

| Méthode | Route | Accès | Rôle |
| --- | --- | --- | --- |
| POST | `/api/auth/register` | public | crée un compte, renvoie jeton d'accès + refresh |
| POST | `/api/auth/login` | public | connexion, renvoie jeton d'accès + refresh |
| POST | `/api/auth/refresh` | public | échange un refresh token contre un nouveau jeton d'accès |
| POST | `/api/auth/logout` | public | révoque un refresh token |
| GET | `/api/me` | **JWT** | profil du compte connecté |
| POST | `/api/me/flights` | **JWT** | enregistre un vol au carnet |
| GET | `/api/me/flights` | **JWT** | carnet de vol du pilote |
| GET | `/api/me/flights/stats` | **JWT** | synthèse (heures, scénarios, meilleur poser) |
| GET | `/api/catalog/lessons` | public | programme : liste des leçons |
| GET | `/api/catalog/lessons/{code}` | public | détail d'une leçon |
| GET | `/api/catalog/lessons/{code}/quiz` | public | questions du quiz (sans réponses) |
| POST | `/api/me/lessons/{code}/complete` | **JWT** | valide une leçon |
| POST | `/api/me/lessons/{code}/quiz` | **JWT** | passe le quiz (corrige + note) |
| GET | `/api/me/syllabus` | **JWT** | cursus de l'élève + % d'avancement |
| GET | `/api/catalog/aircraft` | public | liste des avions |
| GET | `/api/catalog/scenarios` | public | liste des scénarios |
| GET | `/api/updates/manifest?sinceVersion=N` | public | delta d'assets depuis la version N |
| GET | `/actuator/health` | public | état du service |

Console H2 (dev) : `http://localhost:8080/h2-console`
(JDBC URL `jdbc:h2:mem:academie`, user `sa`, mot de passe vide).

### Exemples

```bash
# Créer un compte
curl -s -X POST http://localhost:8080/api/auth/register \
  -H 'Content-Type: application/json' \
  -d '{"username":"pilote1","password":"motdepasse123"}'

# Utiliser le jeton renvoyé
TOKEN=... # champ "token" de la réponse
curl -s http://localhost:8080/api/me -H "Authorization: Bearer $TOKEN"

# Mise à jour différentielle : le client possède la version 1
curl -s "http://localhost:8080/api/updates/manifest?sinceVersion=1"

# Enregistrer un vol au carnet, puis lire la synthèse
curl -s -X POST http://localhost:8080/api/me/flights \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"aircraftCode":"C172","scenarioCode":"FIRST_SOLO","durationMinutes":18.5,"landingSinkFpm":140}'
curl -s http://localhost:8080/api/me/flights/stats -H "Authorization: Bearer $TOKEN"

# Programme (public) puis cursus et quiz (connecté)
curl -s http://localhost:8080/api/catalog/lessons
curl -s http://localhost:8080/api/catalog/lessons/aero-portance/quiz
curl -s -X POST http://localhost:8080/api/me/lessons/aero-portance/quiz \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"answers":[1,1]}'
curl -s http://localhost:8080/api/me/syllabus -H "Authorization: Bearer $TOKEN"
```

## Mises à jour différentielles

Chaque asset téléchargeable a un historique de versions (`asset_version`). La
`version` est un **curseur global monotone**. Le client envoie la version qu'il
possède ; le serveur renvoie les lignes plus récentes (+ la version cible). Le
client ne télécharge donc que le delta ; `revoked = true` signale un asset à
supprimer localement. Vérification d'intégrité via `sha256`.

## Vie privée (contrainte de la spec)

- On ne stocke que le strict nécessaire : identifiant + hash du mot de passe
  (BCrypt, jamais en clair). L'e-mail est **facultatif** et ne doit être
  renseigné qu'avec le consentement explicite de l'utilisateur.
- Aucune donnée personnelle n'est collectée sans consentement explicite ; aucun
  asset sous licence non vérifiée n'est servi (les URL du manifeste pointent
  vers des contenus dont la licence autorise la redistribution).
- Le secret JWT de dev est un placeholder : **toujours** le surcharger en prod
  via `APP_JWT_SECRET` (≥ 32 octets aléatoires).

## Structure

```
apps/backend-java/
├── pom.xml
└── src/main/
    ├── java/fr/academiepilotage/backend/
    │   ├── BackendApplication.java
    │   ├── config/      SecurityConfig
    │   ├── security/    JwtService, JwtAuthFilter, CustomUserDetailsService
    │   ├── user/        User, Role, UserRepository, UserController (/api/me)
    │   ├── auth/        AuthController (register/login/refresh/logout),
    │   │                RefreshToken (+ repo, RefreshTokenService)
    │   ├── catalog/     Aircraft, Scenario (+ repos, CatalogController)
    │   ├── updates/     AssetVersion (+ repo, UpdateController)
    │   ├── content/     Lesson, QuizQuestion (+ repos, LessonController)
    │   ├── progression/ FlightLog, LessonProgress (+ repos, ProgressionController,
    │   │                SyllabusController : /api/me/flights, /api/me/syllabus)
    │   └── common/      ApiExceptionHandler
    └── resources/
        ├── application.yml   (H2 par défaut, profil postgres)
        └── data.sql          (jeu de données du catalogue)
```

## À suivre (Jalon 3+)

- Flyway pour les migrations (au lieu de `ddl-auto`).
- ✅ Refresh tokens + révocation (reste : rôles/permissions plus fins).
- ✅ Progression du joueur (carnet de vol : heures, scénarios, meilleur poser).
- Client : enregistrer le vol au backend après l'atterrissage (nécessite l'auth
  côté client).
- Upload/CDN des assets réels (licences vérifiées) servis par le manifeste.
- Tests d'intégration (MockMvc) et pipeline CI.
- **Non compilé ici** (pas de Maven sur la machine) : à builder avec Maven/IDE.
