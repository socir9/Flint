import type { z } from "zod";

export class ValidationError extends Error {
  public constructor(public readonly issues: readonly string[]) {
    super("Invalid request payload");
    this.name = "ValidationError";
  }
}

export function parsePayload<T>(schema: z.ZodType<T>, value: unknown): T {
  const parsed = schema.safeParse(value);
  if (parsed.success) return parsed.data;
  throw new ValidationError(parsed.error.issues.map((issue) => issue.path.join(".") || "payload"));
}
