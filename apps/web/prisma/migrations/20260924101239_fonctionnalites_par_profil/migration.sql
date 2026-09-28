-- AlterTable
ALTER TABLE "AlertEvent" ADD COLUMN "altitudeFt" REAL;
ALTER TABLE "AlertEvent" ADD COLUMN "iasKt" REAL;
ALTER TABLE "AlertEvent" ADD COLUMN "lat" REAL;
ALTER TABLE "AlertEvent" ADD COLUMN "lon" REAL;
ALTER TABLE "AlertEvent" ADD COLUMN "phase" TEXT;
ALTER TABLE "AlertEvent" ADD COLUMN "pitchDeg" REAL;
ALTER TABLE "AlertEvent" ADD COLUMN "rollDeg" REAL;

-- AlterTable
ALTER TABLE "Option" ADD COLUMN "explanation" TEXT;

-- AlterTable
ALTER TABLE "Question" ADD COLUMN "imageUrl" TEXT;

-- CreateTable
CREATE TABLE "ModuleView" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "moduleId" TEXT NOT NULL,
    "userId" TEXT,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "ModuleView_moduleId_fkey" FOREIGN KEY ("moduleId") REFERENCES "Module" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "SkillValidation" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "userId" TEXT NOT NULL,
    "skillKey" TEXT NOT NULL,
    "validated" BOOLEAN NOT NULL,
    "comment" TEXT,
    "flightId" TEXT,
    "instructorId" TEXT,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "SkillValidation_userId_fkey" FOREIGN KEY ("userId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "SkillValidation_instructorId_fkey" FOREIGN KEY ("instructorId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "StudentNote" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "studentId" TEXT NOT NULL,
    "authorId" TEXT,
    "kind" TEXT NOT NULL DEFAULT 'NOTE',
    "severity" TEXT,
    "content" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "StudentNote_studentId_fkey" FOREIGN KEY ("studentId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "StudentNote_authorId_fkey" FOREIGN KEY ("authorId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "Objective" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "studentId" TEXT NOT NULL,
    "authorId" TEXT,
    "text" TEXT NOT NULL,
    "horizon" TEXT NOT NULL,
    "status" TEXT NOT NULL DEFAULT 'ACTIF',
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Objective_studentId_fkey" FOREIGN KEY ("studentId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "Objective_authorId_fkey" FOREIGN KEY ("authorId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "SlotType" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "name" TEXT NOT NULL,
    "withInstructor" BOOLEAN NOT NULL DEFAULT true,
    "durationMin" INTEGER NOT NULL DEFAULT 45,
    "priceCents" INTEGER NOT NULL DEFAULT 1500000,
    "currency" TEXT NOT NULL DEFAULT 'XAF',
    "exercises" TEXT NOT NULL DEFAULT 'CIRCUIT',
    "priority" INTEGER NOT NULL DEFAULT 0,
    "archived" BOOLEAN NOT NULL DEFAULT false,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- CreateTable
CREATE TABLE "CreditEntry" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "userId" TEXT NOT NULL,
    "amountCents" INTEGER NOT NULL,
    "currency" TEXT NOT NULL DEFAULT 'XAF',
    "reason" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "CreditEntry_userId_fkey" FOREIGN KEY ("userId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "Availability" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "instructorId" TEXT NOT NULL,
    "kind" TEXT NOT NULL DEFAULT 'OUVERTURE',
    "startsAt" DATETIME NOT NULL,
    "endsAt" DATETIME NOT NULL,
    "exercises" TEXT NOT NULL DEFAULT 'CIRCUIT',
    "slotId" TEXT,
    "comment" TEXT,
    "status" TEXT NOT NULL DEFAULT 'PROPOSEE',
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Availability_instructorId_fkey" FOREIGN KEY ("instructorId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "GpuInstance" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "name" TEXT NOT NULL,
    "flavor" TEXT NOT NULL DEFAULT 'L4-90',
    "region" TEXT NOT NULL DEFAULT 'GRA',
    "status" TEXT NOT NULL DEFAULT 'ETEINTE',
    "maxSessions" INTEGER NOT NULL DEFAULT 3,
    "lastStartAt" DATETIME,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- CreateTable
CREATE TABLE "Notification" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "userId" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    "link" TEXT,
    "readAt" DATETIME,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Notification_userId_fkey" FOREIGN KEY ("userId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "ActivityLog" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "userId" TEXT,
    "actorId" TEXT,
    "category" TEXT NOT NULL,
    "level" TEXT NOT NULL DEFAULT 'INFO',
    "action" TEXT NOT NULL,
    "detail" TEXT,
    "ip" TEXT,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "ActivityLog_userId_fkey" FOREIGN KEY ("userId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);

-- CreateTable
CREATE TABLE "Setting" (
    "key" TEXT NOT NULL PRIMARY KEY,
    "value" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- RedefineTables
PRAGMA defer_foreign_keys=ON;
PRAGMA foreign_keys=OFF;
CREATE TABLE "new_Booking" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "userId" TEXT NOT NULL,
    "slotId" TEXT NOT NULL,
    "exercise" TEXT NOT NULL DEFAULT 'CIRCUIT',
    "status" TEXT NOT NULL DEFAULT 'EN_ATTENTE_PAIEMENT',
    "priceCents" INTEGER NOT NULL DEFAULT 1500000,
    "currency" TEXT NOT NULL DEFAULT 'XAF',
    "cancelledAt" DATETIME,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Booking_userId_fkey" FOREIGN KEY ("userId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "Booking_slotId_fkey" FOREIGN KEY ("slotId") REFERENCES "Slot" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);
INSERT INTO "new_Booking" ("createdAt", "currency", "id", "priceCents", "slotId", "status", "userId") SELECT "createdAt", "currency", "id", "priceCents", "slotId", "status", "userId" FROM "Booking";
DROP TABLE "Booking";
ALTER TABLE "new_Booking" RENAME TO "Booking";
CREATE TABLE "new_DebriefNote" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "flightId" TEXT NOT NULL,
    "authorType" TEXT NOT NULL,
    "authorId" TEXT,
    "category" TEXT NOT NULL DEFAULT 'GENERAL',
    "t" REAL,
    "content" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "DebriefNote_flightId_fkey" FOREIGN KEY ("flightId") REFERENCES "Flight" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "DebriefNote_authorId_fkey" FOREIGN KEY ("authorId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);
INSERT INTO "new_DebriefNote" ("authorId", "authorType", "content", "createdAt", "flightId", "id") SELECT "authorId", "authorType", "content", "createdAt", "flightId", "id" FROM "DebriefNote";
DROP TABLE "DebriefNote";
ALTER TABLE "new_DebriefNote" RENAME TO "DebriefNote";
CREATE TABLE "new_Flight" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "bookingId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "instructorId" TEXT,
    "status" TEXT NOT NULL DEFAULT 'PLANIFIE',
    "aircraft" TEXT NOT NULL DEFAULT 'Cessna 172 (c172p)',
    "exercise" TEXT NOT NULL DEFAULT 'CIRCUIT',
    "controlMode" TEXT,
    "assisted" BOOLEAN NOT NULL DEFAULT true,
    "weather" TEXT NOT NULL DEFAULT 'CAVOK, vent 250/08 kt',
    "runway" TEXT NOT NULL DEFAULT 'FCBB piste 23',
    "containerId" TEXT,
    "gpuInstanceId" TEXT,
    "instructorMode" TEXT NOT NULL DEFAULT 'OBSERVATION',
    "instructorControl" BOOLEAN NOT NULL DEFAULT false,
    "instructorJoinedAt" DATETIME,
    "preparingAt" DATETIME,
    "startedAt" DATETIME,
    "endedAt" DATETIME,
    "endedBy" TEXT,
    "aiReport" TEXT,
    "reviewedAt" DATETIME,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Flight_bookingId_fkey" FOREIGN KEY ("bookingId") REFERENCES "Booking" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "Flight_userId_fkey" FOREIGN KEY ("userId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "Flight_instructorId_fkey" FOREIGN KEY ("instructorId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE,
    CONSTRAINT "Flight_gpuInstanceId_fkey" FOREIGN KEY ("gpuInstanceId") REFERENCES "GpuInstance" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);
INSERT INTO "new_Flight" ("aircraft", "bookingId", "containerId", "createdAt", "endedAt", "id", "instructorId", "startedAt", "status", "userId") SELECT "aircraft", "bookingId", "containerId", "createdAt", "endedAt", "id", "instructorId", "startedAt", "status", "userId" FROM "Flight";
DROP TABLE "Flight";
ALTER TABLE "new_Flight" RENAME TO "Flight";
CREATE UNIQUE INDEX "Flight_bookingId_key" ON "Flight"("bookingId");
CREATE TABLE "new_Module" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "slug" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "summary" TEXT NOT NULL,
    "objective" TEXT,
    "content" TEXT NOT NULL,
    "fiche" TEXT,
    "parcours" TEXT NOT NULL DEFAULT 'PPL_LAPL',
    "order" INTEGER NOT NULL DEFAULT 0,
    "archived" BOOLEAN NOT NULL DEFAULT false,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);
INSERT INTO "new_Module" ("content", "createdAt", "id", "order", "slug", "summary", "title") SELECT "content", "createdAt", "id", "order", "slug", "summary", "title" FROM "Module";
DROP TABLE "Module";
ALTER TABLE "new_Module" RENAME TO "Module";
CREATE UNIQUE INDEX "Module_slug_key" ON "Module"("slug");
CREATE TABLE "new_Payment" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "bookingId" TEXT NOT NULL,
    "provider" TEXT NOT NULL DEFAULT 'mobile_money',
    "payerPhone" TEXT,
    "status" TEXT NOT NULL DEFAULT 'EN_ATTENTE',
    "amountCents" INTEGER NOT NULL,
    "currency" TEXT NOT NULL DEFAULT 'XAF',
    "reference" TEXT,
    "refundedAt" DATETIME,
    "refundReason" TEXT,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Payment_bookingId_fkey" FOREIGN KEY ("bookingId") REFERENCES "Booking" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);
INSERT INTO "new_Payment" ("amountCents", "bookingId", "createdAt", "id", "provider", "reference", "status") SELECT "amountCents", "bookingId", "createdAt", "id", "provider", "reference", "status" FROM "Payment";
DROP TABLE "Payment";
ALTER TABLE "new_Payment" RENAME TO "Payment";
CREATE TABLE "new_Quiz" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "moduleId" TEXT NOT NULL,
    "title" TEXT,
    "passingScore" INTEGER NOT NULL DEFAULT 80,
    "archived" BOOLEAN NOT NULL DEFAULT false,
    CONSTRAINT "Quiz_moduleId_fkey" FOREIGN KEY ("moduleId") REFERENCES "Module" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);
INSERT INTO "new_Quiz" ("id", "moduleId", "passingScore") SELECT "id", "moduleId", "passingScore" FROM "Quiz";
DROP TABLE "Quiz";
ALTER TABLE "new_Quiz" RENAME TO "Quiz";
CREATE UNIQUE INDEX "Quiz_moduleId_key" ON "Quiz"("moduleId");
CREATE TABLE "new_QuizAttempt" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "quizId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "scorePct" INTEGER NOT NULL,
    "correct" INTEGER NOT NULL DEFAULT 0,
    "total" INTEGER NOT NULL DEFAULT 0,
    "passed" BOOLEAN NOT NULL,
    "answers" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "QuizAttempt_quizId_fkey" FOREIGN KEY ("quizId") REFERENCES "Quiz" ("id") ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT "QuizAttempt_userId_fkey" FOREIGN KEY ("userId") REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);
INSERT INTO "new_QuizAttempt" ("answers", "createdAt", "id", "passed", "quizId", "scorePct", "userId") SELECT "answers", "createdAt", "id", "passed", "quizId", "scorePct", "userId" FROM "QuizAttempt";
DROP TABLE "QuizAttempt";
ALTER TABLE "new_QuizAttempt" RENAME TO "QuizAttempt";
CREATE TABLE "new_Slot" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "startsAt" DATETIME NOT NULL,
    "endsAt" DATETIME NOT NULL,
    "status" TEXT NOT NULL DEFAULT 'OUVERT',
    "slotTypeId" TEXT,
    "instructorId" TEXT,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Slot_slotTypeId_fkey" FOREIGN KEY ("slotTypeId") REFERENCES "SlotType" ("id") ON DELETE SET NULL ON UPDATE CASCADE,
    CONSTRAINT "Slot_instructorId_fkey" FOREIGN KEY ("instructorId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);
INSERT INTO "new_Slot" ("createdAt", "endsAt", "id", "instructorId", "startsAt", "status") SELECT "createdAt", "endsAt", "id", "instructorId", "startsAt", "status" FROM "Slot";
DROP TABLE "Slot";
ALTER TABLE "new_Slot" RENAME TO "Slot";
CREATE TABLE "new_TelemetrySample" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "flightId" TEXT NOT NULL,
    "t" REAL NOT NULL,
    "lat" REAL NOT NULL,
    "lon" REAL NOT NULL,
    "altitudeFt" REAL NOT NULL,
    "iasKt" REAL NOT NULL,
    "headingDeg" REAL NOT NULL,
    "pitchDeg" REAL NOT NULL,
    "rollDeg" REAL NOT NULL,
    "aoaDeg" REAL NOT NULL,
    "vsFpm" REAL NOT NULL DEFAULT 0,
    "rpm" REAL NOT NULL,
    "throttle" REAL NOT NULL,
    "flaps" REAL NOT NULL,
    "mixture" REAL NOT NULL DEFAULT 1,
    "elevator" REAL NOT NULL DEFAULT 0,
    "aileron" REAL NOT NULL DEFAULT 0,
    "rudder" REAL NOT NULL DEFAULT 0,
    "brakes" REAL NOT NULL DEFAULT 0,
    "phase" TEXT NOT NULL DEFAULT 'CROISIERE',
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "TelemetrySample_flightId_fkey" FOREIGN KEY ("flightId") REFERENCES "Flight" ("id") ON DELETE CASCADE ON UPDATE CASCADE
);
INSERT INTO "new_TelemetrySample" ("altitudeFt", "aoaDeg", "createdAt", "flaps", "flightId", "headingDeg", "iasKt", "id", "lat", "lon", "pitchDeg", "rollDeg", "rpm", "t", "throttle") SELECT "altitudeFt", "aoaDeg", "createdAt", "flaps", "flightId", "headingDeg", "iasKt", "id", "lat", "lon", "pitchDeg", "rollDeg", "rpm", "t", "throttle" FROM "TelemetrySample";
DROP TABLE "TelemetrySample";
ALTER TABLE "new_TelemetrySample" RENAME TO "TelemetrySample";
CREATE INDEX "TelemetrySample_flightId_t_idx" ON "TelemetrySample"("flightId", "t");
CREATE TABLE "new_User" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "email" TEXT NOT NULL,
    "passwordHash" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "phone" TEXT,
    "role" TEXT NOT NULL DEFAULT 'ELEVE',
    "status" TEXT NOT NULL DEFAULT 'ACTIF',
    "lastLoginAt" DATETIME,
    "anonymizedAt" DATETIME,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "assignedInstructorId" TEXT,
    CONSTRAINT "User_assignedInstructorId_fkey" FOREIGN KEY ("assignedInstructorId") REFERENCES "User" ("id") ON DELETE SET NULL ON UPDATE CASCADE
);
INSERT INTO "new_User" ("createdAt", "email", "id", "name", "passwordHash", "role") SELECT "createdAt", "email", "id", "name", "passwordHash", "role" FROM "User";
DROP TABLE "User";
ALTER TABLE "new_User" RENAME TO "User";
CREATE UNIQUE INDEX "User_email_key" ON "User"("email");
PRAGMA foreign_keys=ON;
PRAGMA defer_foreign_keys=OFF;

-- CreateIndex
CREATE UNIQUE INDEX "GpuInstance_name_key" ON "GpuInstance"("name");

-- CreateIndex
CREATE INDEX "ActivityLog_category_createdAt_idx" ON "ActivityLog"("category", "createdAt");
