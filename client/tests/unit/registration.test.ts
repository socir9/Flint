import { describe, expect, it } from "vitest";
import { registrationErrors } from "../../src/renderer/features/auth/validation";
const valid = { username: "new.orbit", displayName: "New Orbit", password: "abcdefghijkl" };
describe("registration contract validation", () => {
  it("accepts the backend minimum password and valid username punctuation", () => {
    expect(registrationErrors(valid)).toEqual({});
    expect(registrationErrors({ ...valid, username: "Ada_1.2" })).toEqual({});
  });
  it.each(["", "abcdefghijk", "🔒".repeat(11)])(
    "rejects short passwords before submission: %s",
    (password) => {
      expect(registrationErrors({ ...valid, password }).password).toContain("12 characters");
    },
  );
  it("checks backend maximums and blank display names", () => {
    expect(
      registrationErrors({
        ...valid,
        username: "a".repeat(33),
        displayName: " ",
        password: "a".repeat(1025),
      }),
    ).toEqual(
      expect.objectContaining({
        username: "Username must contain at most 32 characters.",
        displayName: "Display name cannot be blank.",
        password: "Password must contain at most 1024 characters.",
      }),
    );
    expect(registrationErrors({ ...valid, username: "a-b", displayName: "a".repeat(65) })).toEqual(
      expect.objectContaining({
        username: "Use only letters, numbers, underscores, and periods.",
        displayName: "Display name must contain at most 64 characters.",
      }),
    );
  });
});
