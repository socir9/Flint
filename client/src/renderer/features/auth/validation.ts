import { z } from "zod";
import type { RegistrationInput } from "../../services/ports";

// RegisterRequest in contracts/openapi.yaml; backend also strips display_name.
export const registrationSchema = z.object({
  username: z
    .string()
    .min(3, "Username must contain at least 3 characters.")
    .max(32, "Username must contain at most 32 characters.")
    .regex(/^[A-Za-z0-9_.]+$/u, "Use only letters, numbers, underscores, and periods."),
  displayName: z
    .string()
    .min(1, "Enter a display name.")
    .refine((value) => [...value].length <= 64, "Display name must contain at most 64 characters.")
    .refine((value) => value.trim().length > 0, "Display name cannot be blank."),
  password: z
    .string()
    .refine((value) => [...value].length >= 12, "Password must contain at least 12 characters.")
    .refine((value) => [...value].length <= 1024, "Password must contain at most 1024 characters."),
});

export function registrationErrors(input: RegistrationInput): Record<string, string> {
  const result = registrationSchema.safeParse(input);
  const errors: Record<string, string> = {};
  if (!result.success)
    for (const issue of result.error.issues) {
      const field = String(issue.path[0]);
      errors[field] ??= issue.message;
    }
  return errors;
}
