import { z } from "zod";

export const MESSAGE_DRAFT_MAX_LENGTH = 4000;
export const MESSAGE_DRAFT_MAX_SCOPES = 100;
export const MESSAGE_DRAFT_MAX_ACCOUNTS = 8;
export const MESSAGE_DRAFT_STORAGE_KEY = "orbitchat.message-drafts.v1";

type Listener = () => void;

export interface MessageDraftStorage {
  getItem: (key: string) => string | null;
  setItem: (key: string, value: string) => void;
  removeItem: (key: string) => void;
}

const draftEntrySchema = z
  .object({
    scopeId: z.string().min(1).max(256),
    text: z.string().min(1).max(MESSAGE_DRAFT_MAX_LENGTH),
  })
  .strict();
const accountDraftsSchema = z
  .object({
    accountId: z.string().min(1).max(256),
    drafts: z.array(draftEntrySchema).max(MESSAGE_DRAFT_MAX_SCOPES),
  })
  .strict()
  .superRefine((account, context) => {
    const scopes = new Set<string>();
    for (const draft of account.drafts) {
      if (scopes.has(draft.scopeId)) {
        context.addIssue({ code: "custom", message: "Duplicate draft scope" });
        return;
      }
      scopes.add(draft.scopeId);
    }
  });
const storedDraftsSchema = z
  .object({
    version: z.literal(1),
    accounts: z.array(accountDraftsSchema).max(MESSAGE_DRAFT_MAX_ACCOUNTS),
  })
  .strict()
  .superRefine((stored, context) => {
    const accounts = new Set<string>();
    for (const account of stored.accounts) {
      if (accounts.has(account.accountId)) {
        context.addIssue({ code: "custom", message: "Duplicate draft account" });
        return;
      }
      accounts.add(account.accountId);
    }
  });

function browserStorage(): MessageDraftStorage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function keyFor(accountId: string, scopeId: string): string {
  return JSON.stringify([accountId, scopeId]);
}

export class MessageDraftStore {
  private readonly accounts = new Map<string, Map<string, string>>();
  private readonly listeners = new Map<string, Set<Listener>>();
  private loaded = false;
  private persistenceError = false;

  public constructor(private readonly storage: MessageDraftStorage | null = browserStorage()) {}

  public get(accountId: string, scopeId: string): string {
    if (!this.validKey(accountId, scopeId)) return "";
    this.load();
    return this.accounts.get(accountId)?.get(scopeId) ?? "";
  }

  public set(accountId: string, scopeId: string, value: unknown): boolean {
    if (!this.validKey(accountId, scopeId) || typeof value !== "string") return false;
    this.load();
    const key = keyFor(accountId, scopeId);
    const bounded = value.slice(0, MESSAGE_DRAFT_MAX_LENGTH);
    const drafts = new Map(this.accounts.get(accountId) ?? []);
    this.accounts.delete(accountId);
    drafts.delete(scopeId);
    if (bounded) drafts.set(scopeId, bounded);
    while (drafts.size > MESSAGE_DRAFT_MAX_SCOPES) {
      const oldest = drafts.keys().next().value;
      if (oldest === undefined) break;
      drafts.delete(oldest);
      this.notify(keyFor(accountId, oldest));
    }
    if (drafts.size > 0) this.accounts.set(accountId, drafts);
    while (this.accounts.size > MESSAGE_DRAFT_MAX_ACCOUNTS) {
      const oldestAccountId = this.accounts.keys().next().value;
      if (oldestAccountId === undefined) break;
      const evicted = this.accounts.get(oldestAccountId);
      this.accounts.delete(oldestAccountId);
      evicted?.forEach((_text, evictedScopeId) =>
        this.notify(keyFor(oldestAccountId, evictedScopeId)),
      );
    }
    this.notify(key);
    return this.persist();
  }

  public clear(accountId: string, scopeId: string): boolean {
    return this.set(accountId, scopeId, "");
  }

  public hasPersistenceError(): boolean {
    this.load();
    return this.persistenceError;
  }

  public subscribe(accountId: string, scopeId: string, listener: Listener): () => void {
    if (!this.validKey(accountId, scopeId)) return () => undefined;
    const key = keyFor(accountId, scopeId);
    const listeners = this.listeners.get(key) ?? new Set<Listener>();
    listeners.add(listener);
    this.listeners.set(key, listeners);
    return () => {
      listeners.delete(listener);
      if (listeners.size === 0) this.listeners.delete(key);
    };
  }

  private validKey(accountId: string, scopeId: string): boolean {
    return (
      typeof accountId === "string" &&
      accountId.length > 0 &&
      accountId.length <= 256 &&
      typeof scopeId === "string" &&
      scopeId.length > 0 &&
      scopeId.length <= 256
    );
  }

  private load(): void {
    if (this.loaded) return;
    this.loaded = true;
    if (!this.storage) {
      this.persistenceError = true;
      return;
    }
    try {
      const serialized = this.storage.getItem(MESSAGE_DRAFT_STORAGE_KEY);
      if (!serialized) return;
      const parsed = storedDraftsSchema.safeParse(JSON.parse(serialized) as unknown);
      if (!parsed.success) {
        this.persistenceError = true;
        return;
      }
      for (const account of parsed.data.accounts) {
        this.accounts.set(
          account.accountId,
          new Map(account.drafts.map((draft) => [draft.scopeId, draft.text])),
        );
      }
    } catch {
      this.persistenceError = true;
    }
  }

  private persist(): boolean {
    if (!this.storage) {
      this.persistenceError = true;
      return false;
    }
    try {
      if (this.accounts.size === 0) {
        this.storage.removeItem(MESSAGE_DRAFT_STORAGE_KEY);
      } else {
        const accounts = Array.from(this.accounts, ([accountId, drafts]) => ({
          accountId,
          drafts: Array.from(drafts, ([scopeId, text]) => ({ scopeId, text })),
        }));
        this.storage.setItem(MESSAGE_DRAFT_STORAGE_KEY, JSON.stringify({ version: 1, accounts }));
      }
      this.persistenceError = false;
      return true;
    } catch {
      this.persistenceError = true;
      return false;
    }
  }

  private notify(key: string): void {
    this.listeners.get(key)?.forEach((listener) => listener());
  }
}

export const messageDraftStore = new MessageDraftStore();
