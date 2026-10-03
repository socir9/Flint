import { CookieJar } from "tough-cookie";

export interface SecretStore {
  read(): Promise<string | undefined>;
  write(value: string): Promise<void>;
  clear(): Promise<void>;
}

export class SessionTransport {
  private jar = new CookieJar();
  private revision = 0;
  private writes: Promise<void> = Promise.resolve();
  public persistenceError = "";
  public hasPersistentSession = false;

  constructor(
    private readonly baseUrl: string,
    private readonly secrets: SecretStore,
    private readonly fetcher: typeof fetch = fetch,
  ) {}

  async restore(): Promise<void> {
    try {
      const value = await this.secrets.read();
      if (value) {
        this.jar = await CookieJar.deserialize(JSON.parse(value));
        this.hasPersistentSession = (await this.jar.serialize()).cookies.length > 0;
      }
    } catch {
      this.persistenceError = "Protected session storage is unavailable. Sign in for this session.";
    }
  }

  readonly fetch: typeof fetch = async (input, init) => {
    const url = new URL(input instanceof Request ? input.url : String(input));
    if (url.origin !== new URL(this.baseUrl).origin) throw new Error("API request changed origin");
    const revision = this.revision;
    const jar = this.jar;
    const headers = new Headers(init?.headers);
    const cookies = await jar.getCookieString(url.href);
    if (cookies) headers.set("Cookie", cookies);
    // Preserve the backend's known desktop origin/CSRF contract. Never forward
    // session credentials on redirects to another origin.
    headers.set("Origin", "orbitchat://app");
    let response: Response;
    try {
      response = await this.fetcher(input, { ...init, headers, redirect: "error" });
    } catch (error) {
      if (init?.signal?.aborted) throw error;
      throw new Error(
        `Could not connect to ${url.origin}. Check the server address and your network connection.`,
        { cause: error },
      );
    }
    if (revision !== this.revision) return response;
    const values = response.headers.getSetCookie();
    for (const cookie of values) await jar.setCookie(cookie, url.href, { ignoreError: true });
    if (revision !== this.revision) return response;
    if (values.length) {
      const snapshot = await jar.serialize();
      const serialized = JSON.stringify(snapshot);
      this.writes = this.writes.then(async () => {
        if (revision !== this.revision) return;
        try {
          await this.secrets.write(serialized);
          this.hasPersistentSession = snapshot.cookies.length > 0;
          this.persistenceError = "";
        } catch {
          this.persistenceError = "Session could not be saved to protected storage.";
        }
      });
      await this.writes;
    }
    return response;
  };

  async clear(): Promise<void> {
    this.revision++;
    this.jar = new CookieJar();
    await this.writes;
    await this.secrets.clear();
    this.hasPersistentSession = false;
  }
}

export async function systemSecretStore(endpoint: string): Promise<SecretStore> {
  const { AsyncEntry } = await import("@napi-rs/keyring");
  const entry = new AsyncEntry("OrbitChat Native", endpoint, {
    linux: { store: "secret-service" },
  });
  return {
    read: () => entry.getPassword(),
    write: (value) => entry.setPassword(value),
    clear: async () => {
      await entry.deleteCredential();
    },
  };
}
