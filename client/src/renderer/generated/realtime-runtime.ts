import { z } from "zod";

import {
  REALTIME_EVENT_TYPES,
  REALTIME_VERSION,
  type RealtimeEnvelope,
  type RealtimeError,
} from "./realtime";

export const realtimeEnvelopeSchema: z.ZodType<RealtimeEnvelope> = z.object({
  version: z.literal(REALTIME_VERSION),
  event_id: z.string().min(1),
  type: z.enum(REALTIME_EVENT_TYPES),
  sequence: z.number().int().nonnegative(),
  occurred_at: z.string().datetime(),
  data: z.record(z.string(), z.unknown()),
});

export const realtimeErrorSchema: z.ZodType<RealtimeError> = z.object({
  version: z.literal(REALTIME_VERSION),
  code: z.string().min(1),
  message: z.string().min(1),
  request_id: z.string().min(1),
  details: z.record(z.string(), z.unknown()).optional(),
});
