import { Search, X } from "lucide-react";
import { type FormEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";

import type { UserProfile } from "../../domain/models";
import { useServices } from "../../services/context";
import type { MessageSearchResult, SearchScope } from "../../services/ports";
import { useWorkspace } from "../../state/workspace";
import { formatClock, formatDay } from "../../utils/format";
import { localDayRange, timeZoneLabel } from "./search-dates";

interface MessageSearchPanelProps {
  currentScope?: SearchScope | undefined;
  onClose: () => void;
}

type Status =
  { kind: "idle" } | { kind: "loading" } | { kind: "error"; message: string } | { kind: "done" };

function scopeValue(scope: SearchScope | undefined): string {
  return scope ? `${scope.kind}:${scope.id}` : "all";
}

function parseScope(value: string): SearchScope | undefined {
  const [kind, id] = value.split(":");
  if ((kind === "channel" || kind === "conversation") && id) return { kind, id };
  return undefined;
}

function errorMessage(error: unknown): string {
  const message = error instanceof Error ? error.message : "";
  return message ? `Search failed: ${message}` : "Search failed. Try again.";
}

export function MessageSearchPanel({ currentScope, onClose }: MessageSearchPanelProps) {
  const services = useServices();
  const navigate = useNavigate();
  const { state } = useWorkspace();
  const ids = useId();
  const queryInput = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState(scopeValue(currentScope));
  const [authorQuery, setAuthorQuery] = useState("");
  const [author, setAuthor] = useState<UserProfile | null>(null);
  const [activeCandidate, setActiveCandidate] = useState(0);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [hasAttachments, setHasAttachments] = useState(false);
  const [status, setStatus] = useState<Status>({ kind: "idle" });
  const [results, setResults] = useState<MessageSearchResult[]>([]);
  const [nextCursor, setNextCursor] = useState<string | undefined>();
  const zone = useMemo(() => timeZoneLabel(), []);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => queryInput.current?.focus(), []);
  useEffect(() => {
    const element = panel.current;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      onClose();
    };
    element?.addEventListener("keydown", onKeyDown);
    return () => element?.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const people = useMemo(() => {
    const byId = new Map<string, UserProfile>();
    const add = (profile: UserProfile) => byId.set(profile.id, profile);
    if (state.session) add(state.session.user);
    state.snapshot.friends.forEach(add);
    state.snapshot.conversations.forEach((item) => add(item.participant));
    state.snapshot.servers.forEach((server) => server.members.forEach(add));
    return [...byId.values()].sort((a, b) => a.displayName.localeCompare(b.displayName));
  }, [state.session, state.snapshot]);
  const needle = authorQuery.trim().replace(/^@/u, "").toLocaleLowerCase();
  const candidates = needle
    ? people
        .filter(
          (person) =>
            person.displayName.toLocaleLowerCase().includes(needle) ||
            person.username.toLocaleLowerCase().includes(needle),
        )
        .slice(0, 8)
    : [];
  const scopes = [
    ...state.snapshot.conversations.map((item) => ({
      value: `conversation:${item.id}`,
      label: `Direct messages · ${item.participant.displayName}`,
    })),
    ...state.snapshot.servers.flatMap((server) =>
      server.channels
        .filter((channel) => channel.kind === "text")
        .map((channel) => ({
          value: `channel:${channel.id}`,
          label: `${server.name} · #${channel.name}`,
        })),
    ),
  ];
  const range = localDayRange(from, to);
  const invalidRange = Boolean(range.after && range.before && range.after >= range.before);
  const hasCriteria = Boolean(
    query.trim().length >= 2 ||
    author ||
    scope !== "all" ||
    range.after ||
    range.before ||
    hasAttachments,
  );

  function chooseAuthor(person: UserProfile) {
    setAuthor(person);
    setAuthorQuery("");
    setActiveCandidate(0);
  }

  async function run(cursor?: string) {
    if (!hasCriteria || invalidRange) return;
    setStatus({ kind: "loading" });
    try {
      const selectedScope = parseScope(scope);
      const page = await services.messages.searchMessages({
        ...(query.trim() ? { query: query.trim() } : {}),
        ...(author ? { authorId: author.id } : {}),
        ...(selectedScope ? { scope: selectedScope } : {}),
        ...(hasAttachments ? { hasAttachments: true } : {}),
        ...range,
        ...(cursor ? { cursor } : {}),
      });
      setResults((current) => (cursor ? [...current, ...page.items] : page.items));
      setNextCursor(page.nextCursor);
      setStatus({ kind: "done" });
    } catch (error) {
      setStatus({ kind: "error", message: errorMessage(error) });
    }
  }

  function open(result: MessageSearchResult) {
    const search = `?message=${encodeURIComponent(result.messageId)}&at=${globalThis.crypto.randomUUID()}`;
    if (result.scope.kind === "conversation") {
      void navigate(`/app/dm/${encodeURIComponent(result.scope.id)}${search}`);
    } else {
      const serverId =
        result.serverId ??
        state.snapshot.servers.find((server) =>
          server.channels.some((channel) => channel.id === result.scope.id),
        )?.id;
      if (!serverId) return;
      void navigate(
        `/app/server/${encodeURIComponent(serverId)}/${encodeURIComponent(result.scope.id)}${search}`,
      );
    }
    onClose();
  }

  return (
    <section className="message-search" aria-label="Message search" ref={panel}>
      <form
        className="message-search__form"
        onSubmit={(event: FormEvent) => {
          event.preventDefault();
          void run();
        }}
      >
        <label className="search-box">
          <Search size={17} aria-hidden="true" />
          <span className="sr-only">Search text</span>
          <input
            maxLength={200}
            onChange={(event) => setQuery(event.currentTarget.value)}
            placeholder="Search messages"
            ref={queryInput}
            type="search"
            value={query}
          />
        </label>
        <label className="message-search__field">
          <span>In</span>
          <select value={scope} onChange={(event) => setScope(event.currentTarget.value)}>
            <option value="all">All channels and conversations</option>
            {scopes.map((item) => (
              <option key={item.value} value={item.value}>
                {item.label}
              </option>
            ))}
          </select>
        </label>
        <div className="message-search__field message-search__author">
          <label htmlFor={`${ids}-author`}>From</label>
          {author ? (
            <span className="filter-chip">
              {author.displayName} <small>@{author.username}</small>
              <button
                aria-label={`Remove author filter ${author.displayName}`}
                onClick={() => setAuthor(null)}
                type="button"
              >
                <X size={14} />
              </button>
            </span>
          ) : (
            <input
              aria-activedescendant={
                candidates[activeCandidate] ? `${ids}-person-${activeCandidate}` : undefined
              }
              aria-autocomplete="list"
              aria-controls={`${ids}-people`}
              aria-expanded={candidates.length > 0}
              id={`${ids}-author`}
              onChange={(event) => {
                setAuthorQuery(event.currentTarget.value);
                setActiveCandidate(0);
              }}
              onKeyDown={(event) => {
                if (!candidates.length) return;
                if (event.key === "ArrowDown" || event.key === "ArrowUp") {
                  event.preventDefault();
                  const step = event.key === "ArrowDown" ? 1 : -1;
                  setActiveCandidate(
                    (index) => (index + step + candidates.length) % candidates.length,
                  );
                } else if (event.key === "Enter") {
                  event.preventDefault();
                  chooseAuthor(candidates[activeCandidate] ?? candidates[0]!);
                }
              }}
              placeholder="Name or @username"
              role="combobox"
              value={authorQuery}
            />
          )}
          {!author && candidates.length > 0 && (
            <ul className="message-search__people" id={`${ids}-people`} role="listbox">
              {candidates.map((person, index) => (
                <li
                  aria-selected={index === activeCandidate}
                  id={`${ids}-person-${index}`}
                  key={person.id}
                  onClick={() => chooseAuthor(person)}
                  onKeyDown={() => undefined}
                  role="option"
                >
                  {person.displayName} <small>@{person.username}</small>
                </li>
              ))}
            </ul>
          )}
        </div>
        <fieldset className="message-search__dates">
          <legend>Date range, inclusive · {zone}</legend>
          <label>
            <span>On or after</span>
            <input
              onChange={(event) => setFrom(event.currentTarget.value)}
              type="date"
              value={from}
            />
          </label>
          <label>
            <span>On or before</span>
            <input onChange={(event) => setTo(event.currentTarget.value)} type="date" value={to} />
          </label>
        </fieldset>
        <label className="message-search__attachment-filter">
          <input
            checked={hasAttachments}
            onChange={(event) => setHasAttachments(event.currentTarget.checked)}
            type="checkbox"
          />
          <span>Only messages with attachments</span>
        </label>
        <div className="message-search__actions">
          <button
            className="button button--primary button--compact"
            disabled={!hasCriteria || invalidRange || status.kind === "loading"}
            type="submit"
          >
            Search
          </button>
          <button
            aria-label="Close message search"
            className="icon-button"
            onClick={onClose}
            type="button"
          >
            <X size={17} />
          </button>
        </div>
      </form>
      {invalidRange && <p role="alert">The start date must be on or before the end date.</p>}
      {status.kind === "error" && <p role="alert">{status.message}</p>}
      <div aria-live="polite" className="message-search__status" role="status">
        {status.kind === "loading"
          ? "Searching…"
          : status.kind === "done"
            ? results.length
              ? `${results.length}${nextCursor ? "+" : ""} matching message${results.length === 1 && !nextCursor ? "" : "s"}`
              : "No matching messages."
            : ""}
      </div>
      {results.length > 0 && (
        <ol aria-label="Search results" className="message-search__results">
          {results.map((result) => (
            <li key={result.messageId}>
              <button onClick={() => open(result)} type="button">
                <span className="message-search__meta">
                  <strong>
                    {result.scope.kind === "channel"
                      ? `${result.serverName ? `${result.serverName} · ` : ""}#${result.scopeName}`
                      : result.scopeName}
                  </strong>
                  <span>{result.author?.displayName ?? "Unavailable user"}</span>
                  <time dateTime={result.createdAt}>
                    {formatDay(result.createdAt)} {formatClock(result.createdAt)}
                  </time>
                </span>
                <span className="message-search__excerpt">{result.excerpt}</span>
                {result.attachmentCount > 0 && (
                  <small>
                    {result.attachmentCount} attachment{result.attachmentCount === 1 ? "" : "s"}
                  </small>
                )}
                {result.attachmentSummaries && result.attachmentSummaries.length > 0 && (
                  <span className="message-search__attachment-summaries">
                    {result.attachmentSummaries.map((attachment) => (
                      <small key={`${attachment.kind}:${attachment.filename}`}>
                        {attachment.filename} · {attachment.kind}
                      </small>
                    ))}
                  </span>
                )}
              </button>
            </li>
          ))}
        </ol>
      )}
      {nextCursor && status.kind === "done" && (
        <button
          className="button button--quiet button--compact"
          onClick={() => void run(nextCursor)}
          type="button"
        >
          Load more results
        </button>
      )}
    </section>
  );
}
