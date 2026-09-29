import { describe, expect, it } from "vitest";
import type { z } from "zod";

import {
  externalOpenRequestSchema,
  desktopActionSchema,
  desktopPushToTalkReleasedSchema,
  filePickerRequestSchema,
  readFileChunkRequestSchema,
  saveFileRequestSchema,
  screenSelectionRequestSchema,
} from "../../src/shared/ipc";
import { parsePayload, ValidationError } from "../../src/shared/validation";

describe("IPC payload validation", () => {
  it("applies safe picker defaults", () => {
    expect(parsePayload(filePickerRequestSchema, { purpose: "attachment" })).toEqual({
      purpose: "attachment",
      multiple: false,
      accept: [],
    });
  });

  it.each([
    [readFileChunkRequestSchema, { id: "not-a-uuid", offset: 0, length: 1 }],
    [
      readFileChunkRequestSchema,
      { id: "10000000-0000-4000-8000-000000000001", offset: -1, length: 1 },
    ],
    [
      readFileChunkRequestSchema,
      { id: "10000000-0000-4000-8000-000000000001", offset: 0, length: 2_000_000 },
    ],
    [externalOpenRequestSchema, { url: "javascript:alert(1)" }],
    [saveFileRequestSchema, { suggestedName: "../unsafe", bytes: new Uint8Array() }],
    [screenSelectionRequestSchema, { sourceId: "", systemAudioRequested: true }],
    [screenSelectionRequestSchema, { sourceId: "screen:1", systemAudioRequested: "yes" }],
    [desktopActionSchema, { type: "release-push-to-talk", requestId: "not-a-uuid" }],
    [
      desktopActionSchema,
      {
        type: "release-push-to-talk",
        requestId: "10000000-0000-4000-8000-000000000001",
        extra: true,
      },
    ],
    [desktopPushToTalkReleasedSchema, { requestId: "not-a-uuid" }],
    [
      desktopPushToTalkReleasedSchema,
      { requestId: "10000000-0000-4000-8000-000000000001", senderId: 1 },
    ],
  ] as const)("rejects malformed payloads", (schema: z.ZodType, payload: unknown) => {
    expect(() => parsePayload(schema, payload)).toThrow(ValidationError);
  });

  it("does not include rejected values in validation error messages", () => {
    const secret = "never-log-this-secret";
    try {
      parsePayload(externalOpenRequestSchema, { url: secret });
    } catch (error) {
      expect(String(error)).not.toContain(secret);
    }
  });
});
