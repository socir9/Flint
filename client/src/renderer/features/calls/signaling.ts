import { z } from "zod";
import type { DirectCall } from "../../services/ports";
export const directCallSchema = z.object({
  conversation_id: z.string(),
  call_id: z.string(),
  caller_id: z.string(),
  state: z.enum(["ringing", "accepted", "declined", "ended", "expired"]),
  expires_at: z.iso.datetime({ offset: true }),
}) satisfies z.ZodType<DirectCall>;
