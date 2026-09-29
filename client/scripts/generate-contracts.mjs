import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const clientDirectory = resolve(scriptDirectory, "..");
const repositoryRoot = resolve(clientDirectory, "..");
const contractDirectory = join(repositoryRoot, "contracts");
const generatedDirectory = join(clientDirectory, "src", "renderer", "generated");
const check = process.argv.includes("--check");
const temporaryDirectory = check ? mkdtempSync(join(tmpdir(), "orbitchat-contracts-")) : null;

function stableJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function quoted(values) {
  return values.map((value) => JSON.stringify(value)).join(" | ");
}

function generateRealtime() {
  const eventSchema = stableJson(join(contractDirectory, "realtime", "event-envelope.schema.json"));
  const commandSchema = stableJson(
    join(contractDirectory, "realtime", "client-command.schema.json"),
  );
  const eventTypes = eventSchema.properties.type.enum;
  const operations = commandSchema.properties.op.enum;
  const statuses = commandSchema.properties.status.enum;
  const version = eventSchema.properties.version.const;
  const messagePayloads = (eventSchema.allOf ?? [])
    .flatMap((rule) => {
      const schema = rule.then?.properties?.data?.properties?.message?.["x-openapi-schema"];
      return schema
        ? rule.if.properties.type.enum.map(
            (type) => `  "${type}": components["schemas"]["${schema}"];`,
          )
        : [];
    })
    .join("\n");

  return `/**
 * Generated from contracts/realtime/*.schema.json by scripts/generate-contracts.mjs.
 * Generator version: orbitchat-realtime-types/1.0.0. Do not edit directly.
 */

import type { components } from "./openapi";

export interface RealtimeMessagePayloads {
${messagePayloads}
}

export const REALTIME_VERSION = ${version} as const;
export const REALTIME_SUBPROTOCOL = "orbitchat.v1" as const;
export const REALTIME_TOKEN_PROTOCOL_PREFIX = "orbitchat.token." as const;
export const REALTIME_EVENT_TYPES = ${JSON.stringify(eventTypes, null, 2)} as const;

export type RealtimeEventType = (typeof REALTIME_EVENT_TYPES)[number];
export type RealtimeOperation = ${quoted(operations)};
export type RealtimePresenceStatus = ${quoted(statuses)};

interface CommandBase {
  request_id?: string;
}

export type RealtimeCommand =
  | (CommandBase & { op: "ack"; sequence: number })
  | (CommandBase & { op: "heartbeat" })
  | (CommandBase & { op: "presence.update"; status: RealtimePresenceStatus })
  | (CommandBase & { op: "typing.start" | "typing.stop"; channel_id: string })
  | (CommandBase & { op: "typing.start" | "typing.stop"; conversation_id: string });

export interface RealtimeEnvelope {
  version: typeof REALTIME_VERSION;
  event_id: string;
  type: RealtimeEventType;
  sequence: number;
  occurred_at: string;
  data: Record<string, unknown>;
}

export interface RealtimeError {
  version: typeof REALTIME_VERSION;
  code: string;
  message: string;
  request_id: string;
  details?: Record<string, unknown> | undefined;
}
`;
}

function generatePermissions() {
  const permissionContract = stableJson(join(contractDirectory, "permissions.json"));
  const definitions = permissionContract.permissions;
  const mask = definitions.reduce((result, permission) => result | permission.bit, 0);
  return `/**
 * Generated from contracts/permissions.json by scripts/generate-contracts.mjs.
 * Do not edit directly.
 */

export const ROLE_PERMISSION_REGISTRY = ${JSON.stringify(definitions, null, 2)} as const;
export type RolePermissionDefinition = (typeof ROLE_PERMISSION_REGISTRY)[number];
export type RolePermissionKey = RolePermissionDefinition["key"];
export type RolePermissionGroup = RolePermissionDefinition["group"];
export const ROLE_PERMISSION_MASK = ${mask};
`;
}

function generateOpenApi(output) {
  const input = join(contractDirectory, "openapi.yaml");
  const cli = join(
    scriptDirectory,
    "contract-generator",
    "node_modules",
    "openapi-typescript",
    "bin",
    "cli.js",
  );
  execFileSync(process.execPath, [cli, input, "--output", output, "--alphabetize", "--immutable"], {
    cwd: clientDirectory,
    stdio: "inherit",
  });
}

function assertOrWrite(name, content) {
  const destination = join(generatedDirectory, name);
  if (!check) {
    writeFileSync(destination, content, "utf8");
    return;
  }
  if (readFileSync(destination, "utf8") !== content) {
    throw new Error(`${name} is stale; run npm run contracts:generate`);
  }
}

try {
  const openApiOutput = check
    ? join(temporaryDirectory, "openapi.ts")
    : join(generatedDirectory, "openapi.ts");
  generateOpenApi(openApiOutput);
  if (check) assertOrWrite("openapi.ts", readFileSync(openApiOutput, "utf8"));
  assertOrWrite("realtime.ts", generateRealtime());
  const permissionOutput = join(generatedDirectory, "role-permissions.ts");
  const permissionFormat = await prettier.resolveConfig(permissionOutput);
  assertOrWrite(
    "role-permissions.ts",
    await prettier.format(generatePermissions(), {
      ...permissionFormat,
      filepath: permissionOutput,
      parser: "typescript",
    }),
  );
  process.stdout.write(
    check ? "Generated contracts are current.\n" : "Generated contracts updated.\n",
  );
} finally {
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
