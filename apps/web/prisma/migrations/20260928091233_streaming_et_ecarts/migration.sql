-- AlterTable
ALTER TABLE "Booking" ADD COLUMN "reminder1hAt" DATETIME;
ALTER TABLE "Booking" ADD COLUMN "reminder24hAt" DATETIME;

-- AlterTable
ALTER TABLE "Flight" ADD COLUMN "bridgeTokenHash" TEXT;
ALTER TABLE "Flight" ADD COLUMN "controlUrl" TEXT;
ALTER TABLE "Flight" ADD COLUMN "simReadyAt" DATETIME;
ALTER TABLE "Flight" ADD COLUMN "streamUrl" TEXT;

-- AlterTable
ALTER TABLE "GpuInstance" ADD COLUMN "host" TEXT;
ALTER TABLE "GpuInstance" ADD COLUMN "providerId" TEXT;

-- AlterTable
ALTER TABLE "Payment" ADD COLUMN "providerStatus" TEXT;

-- AlterTable
ALTER TABLE "Slot" ADD COLUMN "runway" TEXT;
ALTER TABLE "Slot" ADD COLUMN "weather" TEXT;

-- CreateTable
CREATE TABLE "RtcSignal" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "flightId" TEXT NOT NULL,
    "fromRole" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "payload" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- CreateIndex
CREATE INDEX "RtcSignal_flightId_createdAt_idx" ON "RtcSignal"("flightId", "createdAt");
