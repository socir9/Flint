import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const clientDirectory = resolve(scriptDirectory, "..");
const repositoryRoot = resolve(clientDirectory, "..");
const contractDirectory = join(repositoryRoot, "contracts");
const generatedDirectory = join(clientDirectory, "contracts", "generated");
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

function contractGeneratorCli() {
  const declared = join(
    scriptDirectory,
    "contract-generator",
    "node_modules",
    "openapi-typescript",
    "bin",
    "cli.js",
  );
  if (existsSync(declared)) return declared;
  const tools = join(scriptDirectory, "contract-generator");
  const hash = createHash("sha256")
    .update(readFileSync(join(tools, "package.json")))
    .update(readFileSync(join(tools, "package-lock.json")))
    .digest("hex")
    .slice(0, 20);
  const cache = join(repositoryRoot, ".tmp", "contract-generator", hash);
  for (const directory of [join(repositoryRoot, ".tmp"), dirname(cache), cache]) {
    try {
      if (lstatSync(directory).isSymbolicLink()) {
        throw new Error("Private contract tooling cache must not use a host directory link");
      }
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
  }
  mkdirSync(cache, { recursive: true });
  const owned = relative(realpathSync(repositoryRoot), realpathSync(cache));
  if (isAbsolute(owned) || owned.startsWith("..")) {
    throw new Error("Private contract tooling cache escaped this workspace");
  }
  const modules = join(cache, "node_modules");
  if (existsSync(modules) && lstatSync(modules).isSymbolicLink()) {
    throw new Error("Private contract tooling cache must not use a host dependency link");
  }
  const cli = join(modules, "openapi-typescript", "bin", "cli.js");
  if (!existsSync(cli)) {
    for (const name of ["package.json", "package-lock.json"]) {
      copyFileSync(join(tools, name), join(cache, name));
    }
    const args = ["ci", "--prefix", cache, "--ignore-scripts", "--no-audit", "--no-fund"];
    const npmCli = join(dirname(process.execPath), "node_modules", "npm", "bin", "npm-cli.js");
    execFileSync(
      process.platform === "win32" ? process.execPath : "npm",
      process.platform === "win32" ? [npmCli, ...args] : args,
      { cwd: cache, stdio: "inherit", env: { ...process.env, DISABLE_TELEMETRY: "1" } },
    );
  }
  if (!existsSync(cli))
    throw new Error("Pinned private contract generator installation is incomplete");
  return cli;
}

function generateOpenApi(output) {
  const input = join(contractDirectory, "openapi.yaml");
  const cli = contractGeneratorCli();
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
