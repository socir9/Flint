import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const GENERATOR_VERSION = "7.13.0";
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
  return `/**
 * Generated from contracts/realtime/*.schema.json by scripts/generate-contracts.mjs.
 * Generator version: orbitchat-realtime-types/1.0.0. Do not edit directly.
 */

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

function generateOpenApi(output) {
  const input = join(contractDirectory, "openapi.yaml");
  const arguments_ = [
    "--yes",
    `openapi-typescript@${GENERATOR_VERSION}`,
    input,
    "--output",
    output,
    "--alphabetize",
    "--immutable",
  ];
  if (process.platform === "win32") {
    const windowsInput = relative(clientDirectory, input);
    const windowsOutput = relative(clientDirectory, output);
    if (windowsInput.includes(" ") || windowsOutput.includes(" ")) {
      throw new Error("Contract generation temporary paths must not contain spaces on Windows");
    }
    const command = `npx --yes openapi-typescript@${GENERATOR_VERSION} ${windowsInput} --output ${windowsOutput} --alphabetize --immutable`;
    execFileSync(process.env.ComSpec ?? "cmd.exe", ["/d", "/s", "/c", command], {
      cwd: clientDirectory,
      stdio: "inherit",
    });
    return;
  }
  execFileSync("npx", arguments_, { cwd: clientDirectory, stdio: "inherit" });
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
  process.stdout.write(
    check ? "Generated contracts are current.\n" : "Generated contracts updated.\n",
  );
} finally {
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
