import { createPublicKey } from "node:crypto";

const updateSourceEnvironment = "ORBITCHAT_UPDATE_SOURCE_URL";
const updateKeysEnvironment = "ORBITCHAT_UPDATE_TRUSTED_KEYS_JSON";

export function createUpdateBuildConfig(environment = process.env) {
  const configuredSource = environment[updateSourceEnvironment]?.trim() || null;
  const configuredKeys = environment[updateKeysEnvironment]?.trim() || null;
  if (configuredSource === null && configuredKeys === null)
    return { sourceUrl: null, trustedKeys: {} };
  if (configuredSource === null || configuredKeys === null)
    throw new Error("Update source URL and trusted public keys must be configured together");

  let source;
  try {
    source = new URL(configuredSource);
  } catch {
    throw new Error("Update source URL is invalid");
  }
  if (
    source.protocol !== "https:" ||
    source.username ||
    source.password ||
    source.search ||
    source.hash
  )
    throw new Error("Configured update source must be credential-free HTTPS");
  if (!source.pathname.endsWith("/")) source.pathname += "/";

  let parsedKeys;
  try {
    parsedKeys = JSON.parse(configuredKeys);
  } catch {
    throw new Error("Trusted update keys must be valid JSON");
  }
  if (
    parsedKeys === null ||
    typeof parsedKeys !== "object" ||
    Array.isArray(parsedKeys) ||
    Object.keys(parsedKeys).length === 0 ||
    Object.keys(parsedKeys).length > 8
  )
    throw new Error("Trusted update keys must contain between one and eight key IDs");

  const trustedKeys = {};
  for (const [keyId, encodedKey] of Object.entries(parsedKeys)) {
    if (!/^[A-Za-z0-9._-]{1,64}$/u.test(keyId) || typeof encodedKey !== "string")
      throw new Error("Trusted update key entry is invalid");
    const keyBytes = Buffer.from(encodedKey, "base64");
    if (!encodedKey || keyBytes.toString("base64") !== encodedKey)
      throw new Error(`Trusted update public key ${keyId} is not canonical base64`);
    let key;
    try {
      key = createPublicKey({ key: keyBytes, format: "der", type: "spki" });
    } catch {
      throw new Error(`Trusted update public key ${keyId} is invalid`);
    }
    if (key.asymmetricKeyType !== "ed25519")
      throw new Error(`Trusted update public key ${keyId} must use Ed25519`);
    trustedKeys[keyId] = encodedKey;
  }

  return { sourceUrl: source.href, trustedKeys };
}

export function renderUpdateBuildConfig(config) {
  return `export const updateBuildConfig = ${JSON.stringify(config)} as const;\n`;
}
