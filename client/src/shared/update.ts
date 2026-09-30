import { z } from "zod";

export const updateDistributionSchema = z.enum([
  "windows-nsis",
  "linux-appimage",
  "linux-deb",
  "linux-pacman",
  "development",
  "unsupported",
]);

const updateBase = {
  currentVersion: z.string().max(64),
  distribution: updateDistributionSchema,
  lastCheckedAt: z.string().datetime({ offset: true }).nullable(),
};

const availableUpdate = {
  ...updateBase,
  availableVersion: z.string().max(64),
};

export const updateErrorCodeSchema = z.enum([
  "source-unavailable",
  "unsupported-distribution",
  "network",
  "manifest-invalid",
  "signature-invalid",
  "rollback",
  "incompatible",
  "download",
  "integrity",
  "apply",
]);

export const updateStateSchema = z.discriminatedUnion("status", [
  z.object({ status: z.literal("idle"), ...updateBase }).strict(),
  z.object({ status: z.literal("checking"), ...updateBase }).strict(),
  z.object({ status: z.literal("up-to-date"), ...updateBase }).strict(),
  z.object({ status: z.literal("available"), ...availableUpdate }).strict(),
  z
    .object({
      status: z.literal("downloading"),
      ...availableUpdate,
      downloadedBytes: z.number().int().nonnegative(),
      totalBytes: z.number().int().positive(),
      progressPercent: z.number().int().min(0).max(100),
    })
    .strict(),
  z
    .object({
      status: z.literal("downloaded"),
      ...availableUpdate,
      size: z.number().int().positive(),
    })
    .strict(),
  z
    .object({
      status: z.literal("ready-to-apply"),
      ...availableUpdate,
      size: z.number().int().positive(),
      applyAction: z.enum(["restart-and-install", "show-verified-package"]),
      instruction: z.string().min(1).max(240),
    })
    .strict(),
  z.object({ status: z.literal("applying"), ...availableUpdate }).strict(),
  z
    .object({
      status: z.literal("failed"),
      ...updateBase,
      errorCode: updateErrorCodeSchema,
      message: z.string().min(1).max(240),
      retryable: z.boolean(),
    })
    .strict(),
]);

export type UpdateDistribution = z.infer<typeof updateDistributionSchema>;
export type UpdateErrorCode = z.infer<typeof updateErrorCodeSchema>;
export type UpdateState = z.infer<typeof updateStateSchema>;
