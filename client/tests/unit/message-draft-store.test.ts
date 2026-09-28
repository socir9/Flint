import { describe, expect, it, vi } from "vitest";

import {
  MESSAGE_DRAFT_MAX_LENGTH,
  MESSAGE_DRAFT_MAX_ACCOUNTS,
  MESSAGE_DRAFT_MAX_SCOPES,
  MESSAGE_DRAFT_STORAGE_KEY,
  type MessageDraftStorage,
  MessageDraftStore,
} from "../../src/renderer/features/messages/draft-store";

class MemoryDraftStorage implements MessageDraftStorage {
  public readonly values = new Map<string, string>();
  public failWrites = false;

  public getItem(key: string): string | null {
    return this.values.get(key) ?? null;
  }

  public setItem(key: string, value: string): void {
    if (this.failWrites) throw new Error("storage unavailable");
    this.values.set(key, value);
  }

  public removeItem(key: string): void {
    if (this.failWrites) throw new Error("storage unavailable");
    this.values.delete(key);
  }
}

describe("message draft store", () => {
  it("isolates drafts by account and scope and removes empty values", () => {
    const store = new MessageDraftStore();
    store.set("account-a", "channel-a", "first account");
    store.set("account-a", "channel-b", "other scope");

    expect(store.get("account-a", "channel-a")).toBe("first account");
    expect(store.get("account-a", "channel-b")).toBe("other scope");
    expect(store.get("account-b", "channel-a")).toBe("");

    store.clear("account-a", "channel-a");
    expect(store.get("account-a", "channel-a")).toBe("");
    expect(store.get("account-a", "channel-b")).toBe("other scope");
  });

  it("bounds draft length and evicts the oldest scope per account", () => {
    const store = new MessageDraftStore(new MemoryDraftStorage());
    store.set("account-a", "scope-0", "oldest");
    for (let index = 1; index < MESSAGE_DRAFT_MAX_SCOPES; index += 1)
      store.set("account-a", `scope-${index}`, `draft-${index}`);
    store.set("account-b", "scope-0", "other account");
    store.set("account-a", "scope-overflow", "newest");
    store.set("account-a", "bounded", "x".repeat(MESSAGE_DRAFT_MAX_LENGTH + 10));

    expect(store.get("account-a", "scope-0")).toBe("");
    expect(store.get("account-a", "scope-overflow")).toBe("newest");
    expect(store.get("account-a", "bounded")).toHaveLength(MESSAGE_DRAFT_MAX_LENGTH);
    expect(store.get("account-b", "scope-0")).toBe("other account");
  });

  it("persists across store instances and drops empty drafts", () => {
    const storage = new MemoryDraftStorage();
    const firstProcess = new MessageDraftStore(storage);
    firstProcess.set("account-a", "channel-a", "saved on device");

    const afterRestart = new MessageDraftStore(storage);
    expect(afterRestart.get("account-a", "channel-a")).toBe("saved on device");
    expect(afterRestart.get("account-b", "channel-a")).toBe("");

    afterRestart.clear("account-a", "channel-a");
    expect(storage.getItem(MESSAGE_DRAFT_STORAGE_KEY)).toBeNull();
    expect(new MessageDraftStore(storage).get("account-a", "channel-a")).toBe("");
  });

  it("bounds persisted account count and evicts the oldest account", () => {
    const store = new MessageDraftStore(new MemoryDraftStorage());
    for (let index = 0; index < MESSAGE_DRAFT_MAX_ACCOUNTS; index += 1)
      store.set(`account-${index}`, "scope", `draft-${index}`);
    store.set("account-overflow", "scope", "newest");

    expect(store.get("account-0", "scope")).toBe("");
    expect(store.get("account-1", "scope")).toBe("draft-1");
    expect(store.get("account-overflow", "scope")).toBe("newest");
  });

  it("ignores malformed stored data and recovers on the next successful write", () => {
    const storage = new MemoryDraftStorage();
    storage.setItem(
      MESSAGE_DRAFT_STORAGE_KEY,
      '{"version":1,"accounts":[{"accountId":"a","drafts":[{"scopeId":"s","text":false}]}]}',
    );
    const store = new MessageDraftStore(storage);

    expect(store.get("a", "s")).toBe("");
    expect(store.hasPersistenceError()).toBe(true);
    expect(store.set("a", "s", "fresh draft")).toBe(true);
    expect(store.hasPersistenceError()).toBe(false);
  });

  it("keeps a write-failed draft in memory without throwing or logging its contents", () => {
    const storage = new MemoryDraftStorage();
    storage.failWrites = true;
    const store = new MessageDraftStore(storage);

    expect(store.set("account", "scope", "memory only for this write")).toBe(false);
    expect(store.get("account", "scope")).toBe("memory only for this write");
    expect(store.hasPersistenceError()).toBe(true);
  });

  it("notifies only subscribers for the changed account/scope key", () => {
    const store = new MessageDraftStore();
    const currentScope = vi.fn();
    const otherScope = vi.fn();
    store.subscribe("account", "scope", currentScope);
    store.subscribe("account", "other", otherScope);

    store.set("account", "scope", "draft");

    expect(currentScope).toHaveBeenCalledOnce();
    expect(otherScope).not.toHaveBeenCalled();
  });
});
