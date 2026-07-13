import { z } from "zod";

// Portable representation of the currently published shared contract. Expanded
// real-adapter schemas must be generated from backend-owned contracts when available.
export const authResponseSchema = z.object({
  access_token: z.string().min(1),
  token_type: z.literal("Bearer"),
  expires_in: z.number().int().positive(),
});

export const realtimeEnvelopeSchema = z.object({
  version: z.literal(1),
  event_id: z.string().min(1),
  type: z.string().min(1),
  sequence: z.number().int().nonnegative(),
  occurred_at: z.string().datetime(),
  data: z.record(z.string(), z.unknown()),
});

export type AuthResponseContract = z.infer<typeof authResponseSchema>;
export type RealtimeEnvelopeContract = z.infer<typeof realtimeEnvelopeSchema>;
