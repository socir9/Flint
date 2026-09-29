import { useRef, useState, type DragEvent } from "react";
import { ArrowDown, ArrowUp, ChevronDown, ChevronRight, Hash, Volume2 } from "lucide-react";
import { NavLink } from "react-router-dom";
import type { Channel, CommunityServer, EntityId } from "../../domain/models";
import { useServices } from "../../services/context";
import { useWorkspace } from "../../state/workspace";
import { MentionCount } from "../messages/MentionCount";

type DragPayload = { kind: "channel" | "category"; id: EntityId };

const channelDragType = "application/x-orbitchat-channel";

function ordered(channels: readonly Channel[]): Channel[] {
  return [...channels].sort(
    (left, right) => left.position - right.position || left.id.localeCompare(right.id),
  );
}

function readDragPayload(event: DragEvent<HTMLElement>): DragPayload | null {
  try {
    const parsed: unknown = JSON.parse(event.dataTransfer.getData(channelDragType));
    if (
      parsed &&
      typeof parsed === "object" &&
      "kind" in parsed &&
      "id" in parsed &&
      (parsed.kind === "channel" || parsed.kind === "category") &&
      typeof parsed.id === "string"
    )
      return { kind: parsed.kind, id: parsed.id };
  } catch {
    return null;
  }
  return null;
}

function beginDrag(event: DragEvent<HTMLElement>, payload: DragPayload): void {
  event.dataTransfer.effectAllowed = "move";
  event.dataTransfer.setData(channelDragType, JSON.stringify(payload));
}

export function ChannelNavigation({ server }: { server: CommunityServer }) {
  const services = useServices();
  const { refreshServers } = useWorkspace();
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const pending = useRef(false);
  const canManage = server.capabilities?.manage_channels ?? false;
  const channels = ordered(server.channels);
  const categories = channels.filter((channel) => channel.kind === "category");
  const categoryIds = new Set(categories.map((category) => category.id));
  const uncategorized = channels.filter(
    (channel) =>
      channel.kind !== "category" && (!channel.categoryId || !categoryIds.has(channel.categoryId)),
  );

  async function saveMove(
    channel: Channel,
    categoryId: EntityId | null,
    position: number,
    announcement: string,
  ): Promise<void> {
    if (!canManage || pending.current) return;
    pending.current = true;
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await services.channels.updateChannel(channel.id, {
        ...(channel.kind === "category" ? {} : { categoryId }),
        position,
      });
      await refreshServers();
      setStatus(announcement);
    } catch {
      setError("The server could not save this order. The current server order is unchanged.");
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  function channelsFor(categoryId: EntityId | null): Channel[] {
    return channels.filter(
      (channel) =>
        channel.kind !== "category" &&
        (categoryId === null
          ? !channel.categoryId || !categoryIds.has(channel.categoryId)
          : channel.categoryId === categoryId),
    );
  }

  function positionForInsertion(
    categoryId: EntityId | null,
    siblings: readonly Channel[],
    index: number,
  ): number {
    const next = siblings[index];
    if (next) return next.position;
    const previous = siblings[index - 1];
    if (previous) return previous.position + 1;
    const category = categoryId ? categories.find((item) => item.id === categoryId) : undefined;
    if (category) return category.position + 1;
    return channels.reduce((highest, channel) => Math.max(highest, channel.position), -1) + 1;
  }

  function moveChannel(channelId: EntityId, categoryId: EntityId | null, index: number): void {
    const channel = channels.find((item) => item.id === channelId && item.kind !== "category");
    if (!channel) return;
    const originalGroup = channelsFor(categoryId);
    const siblings = originalGroup.filter((item) => item.id !== channelId);
    const nextIndex = Math.max(0, Math.min(index, siblings.length));
    const reordered = [...siblings];
    reordered.splice(nextIndex, 0, channel);
    if (
      reordered.length === originalGroup.length &&
      reordered.every((item, currentIndex) => item.id === originalGroup[currentIndex]?.id)
    )
      return;
    const position = positionForInsertion(categoryId, siblings, nextIndex);
    const destination = categoryId
      ? (categories.find((item) => item.id === categoryId)?.name ?? "category")
      : "Uncategorized";
    void saveMove(channel, categoryId, position, `Moved ${channel.name} to ${destination}.`);
  }

  function moveCategory(categoryId: EntityId, index: number): void {
    const category = categories.find((item) => item.id === categoryId);
    if (!category) return;
    const remaining = categories.filter((item) => item.id !== categoryId);
    const nextIndex = Math.max(0, Math.min(index, remaining.length));
    if (categories.findIndex((item) => item.id === categoryId) === nextIndex) return;
    const next = remaining[nextIndex];
    const previous = remaining[nextIndex - 1];
    const position = previous ? previous.position + 1 : (next?.position ?? 0);
    void saveMove(category, null, position, `Moved category ${category.name}.`);
  }

  function reorderCategoryAround(categoryId: EntityId, targetId: EntityId, after: boolean): void {
    if (categoryId === targetId) return;
    const category = categories.find((item) => item.id === categoryId);
    const remaining = categories.filter((item) => item.id !== categoryId);
    const targetIndex = remaining.findIndex((item) => item.id === targetId);
    if (!category || targetIndex < 0) return;
    const insertIndex = targetIndex + (after ? 1 : 0);
    const next = remaining[insertIndex];
    const previous = remaining[insertIndex - 1];
    const position = previous ? previous.position + 1 : (next?.position ?? 0);
    void saveMove(category, null, position, `Moved category ${category.name}.`);
  }

  function handleChannelDrop(event: DragEvent<HTMLElement>, target: Channel): void {
    event.preventDefault();
    event.stopPropagation();
    const payload = readDragPayload(event);
    if (!payload) return;
    const after =
      event.clientY >=
      event.currentTarget.getBoundingClientRect().top +
        event.currentTarget.getBoundingClientRect().height / 2;
    if (payload.kind === "category") return;
    const destinationId =
      target.categoryId && categoryIds.has(target.categoryId) ? target.categoryId : null;
    const siblings = channelsFor(destinationId).filter((item) => item.id !== payload.id);
    const targetIndex = siblings.findIndex((item) => item.id === target.id);
    if (targetIndex < 0) return;
    moveChannel(payload.id, destinationId, targetIndex + (after ? 1 : 0));
  }

  function handleCategoryDrop(event: DragEvent<HTMLElement>, target: Channel): void {
    event.preventDefault();
    event.stopPropagation();
    const payload = readDragPayload(event);
    if (!payload) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const after = event.clientY >= rect.top + rect.height / 2;
    if (payload.kind === "category") {
      reorderCategoryAround(payload.id, target.id, after);
      return;
    }
    moveChannel(
      payload.id,
      target.id,
      channelsFor(target.id).filter((item) => item.id !== payload.id).length,
    );
  }

  function handleUncategorizedDrop(event: DragEvent<HTMLElement>): void {
    event.preventDefault();
    const payload = readDragPayload(event);
    if (payload?.kind === "channel")
      moveChannel(
        payload.id,
        null,
        uncategorized.filter((channel) => channel.id !== payload.id).length,
      );
  }

  function renderChannel(channel: Channel, group: readonly Channel[]) {
    const index = group.findIndex((item) => item.id === channel.id);
    const categoryId =
      channel.categoryId && categoryIds.has(channel.categoryId) ? channel.categoryId : null;
    const Icon = channel.kind === "voice" ? Volume2 : Hash;
    return (
      <div
        className="channel-nav__row"
        draggable={canManage}
        key={channel.id}
        onDragStart={(event) => beginDrag(event, { kind: "channel", id: channel.id })}
        onDragOver={(event) => {
          if (canManage) event.preventDefault();
        }}
        onDrop={(event) => handleChannelDrop(event, channel)}
      >
        <NavLink to={`/app/server/${server.id}/${channel.id}`}>
          <Icon size={18} />
          <span>{channel.name}</span>
          {channel.unreadCount > 0 && <span className="nav-count">{channel.unreadCount}</span>}
          {channel.kind === "text" && (
            <MentionCount scopeId={channel.id} unreadCount={channel.unreadCount} />
          )}
        </NavLink>
        {canManage && (
          <div className="channel-nav__row-actions" aria-label={`${channel.name} ordering`}>
            <button
              aria-label={`Move ${channel.name} up`}
              className="channel-nav__action"
              disabled={busy || index <= 0}
              title="Move up"
              type="button"
              onClick={() => moveChannel(channel.id, categoryId, index - 1)}
            >
              <ArrowUp size={14} />
            </button>
            <button
              aria-label={`Move ${channel.name} down`}
              className="channel-nav__action"
              disabled={busy || index < 0 || index >= group.length - 1}
              title="Move down"
              type="button"
              onClick={() => moveChannel(channel.id, categoryId, index + 1)}
            >
              <ArrowDown size={14} />
            </button>
            <select
              aria-label={`Move ${channel.name} to category`}
              className="channel-nav__move-to"
              disabled={busy}
              value={categoryId ?? ""}
              onChange={(event) => {
                const destinationId = event.currentTarget.value || null;
                moveChannel(channel.id, destinationId, channelsFor(destinationId).length);
              }}
            >
              <option value="">Uncategorized</option>
              {categories.map((category) => (
                <option key={category.id} value={category.id}>
                  {category.name}
                </option>
              ))}
            </select>
          </div>
        )}
      </div>
    );
  }

  return (
    <>
      <nav className="channel-nav" aria-label={`${server.name} channels`}>
        {categories.map((category, categoryIndex) => {
          const children = channelsFor(category.id);
          const isCollapsed = collapsed.has(category.id);
          return (
            <section className="channel-nav__group" key={category.id}>
              <div
                className="channel-nav__heading"
                draggable={canManage}
                onDragStart={(event) => beginDrag(event, { kind: "category", id: category.id })}
                onDragOver={(event) => {
                  if (canManage) event.preventDefault();
                }}
                onDrop={(event) => handleCategoryDrop(event, category)}
              >
                <button
                  aria-expanded={!isCollapsed}
                  aria-label={`${isCollapsed ? "Expand" : "Collapse"} category ${category.name}`}
                  className="channel-nav__toggle"
                  type="button"
                  onClick={() =>
                    setCollapsed((current) => {
                      const next = new Set(current);
                      if (next.has(category.id)) next.delete(category.id);
                      else next.add(category.id);
                      return next;
                    })
                  }
                >
                  {isCollapsed ? <ChevronRight size={15} /> : <ChevronDown size={15} />}
                  <span>{category.name}</span>
                </button>
                {canManage && (
                  <div
                    className="channel-nav__row-actions"
                    aria-label={`${category.name} ordering`}
                  >
                    <button
                      aria-label={`Move category ${category.name} up`}
                      className="channel-nav__action"
                      disabled={busy || categoryIndex === 0}
                      title="Move category up"
                      type="button"
                      onClick={() => moveCategory(category.id, categoryIndex - 1)}
                    >
                      <ArrowUp size={14} />
                    </button>
                    <button
                      aria-label={`Move category ${category.name} down`}
                      className="channel-nav__action"
                      disabled={busy || categoryIndex === categories.length - 1}
                      title="Move category down"
                      type="button"
                      onClick={() => moveCategory(category.id, categoryIndex + 1)}
                    >
                      <ArrowDown size={14} />
                    </button>
                  </div>
                )}
              </div>
              {!isCollapsed && children.map((channel) => renderChannel(channel, children))}
            </section>
          );
        })}
        <section
          className="channel-nav__group"
          onDragOver={(event) => {
            if (canManage) event.preventDefault();
          }}
          onDrop={handleUncategorizedDrop}
        >
          <div className="channel-nav__heading">
            <span className="channel-nav__uncategorized">Uncategorized</span>
          </div>
          {uncategorized.map((channel) => renderChannel(channel, uncategorized))}
        </section>
      </nav>
      {status && (
        <p className="sr-only" role="status">
          {status}
        </p>
      )}
      {error && (
        <p className="sr-only" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
