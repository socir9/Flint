import { ArrayModel, type ComponentHandle } from "slint-ui";
import type { NativeController } from "./controller";
import type { ChatMessage, CommunityServer, UserProfile } from "../../src/renderer/domain/models";

interface NavRow {
  id: string;
  title: string;
  subtitle: string;
  initials: string;
  unread: number;
  category: boolean;
}
interface MessageRow {
  id: string;
  author: string;
  initials: string;
  time: string;
  content: string;
  reply: string;
  status: string;
  own: boolean;
}
export interface NativeWindow extends ComponentHandle {
  authenticated: boolean;
  busy: boolean;
  error: string;
  connection: string;
  username: string;
  user_initials: string;
  sidebar_title: string;
  conversation_title: string;
  scope_id: string;
  server_id: string;
  draft: string;
  can_send: boolean;
  can_submit: boolean;
  servers: ArrayModel<NavRow>;
  navigation: ArrayModel<NavRow>;
  members: ArrayModel<NavRow>;
  messages: ArrayModel<MessageRow>;
  login_password: string;
  authenticate: (
    username: string,
    password: string,
    displayName: string,
    register: boolean,
  ) => void;
  select_server: (id: string) => void;
  select_scope: (id: string) => void;
  action: (action: string) => void;
  send: (content: string) => void;
  draft_changed: (content: string) => void;
  message_action: (id: string, action: string) => void;
  load_earlier: () => void;
  scroll_to_bottom: () => void;
  friends: ArrayModel<NavRow>;
  home_title: string;
  reply_preview: string;
  typing_text: string;
  dialog_title: string;
  dialog_description: string;
  dialog_kind: string;
  field_label: string;
  second_label: string;
  field_value: string;
  second_value: string;
  dialog_rows: ArrayModel<NavRow>;
  dialog_actions: ArrayModel<string>;
  dialog_action: (action: string) => void;
  dialog_row: (id: string) => void;
  close_dialog: () => void;
  home_action: (id: string) => void;
  Theme: { light: boolean; scale: number };
  voice_channel: boolean;
  call_status: string;
  microphone_on: boolean;
  upload_summary: string;
  has_attachments: boolean;
  server_actions: ArrayModel<string>;
  dialog_busy: boolean;
  incoming_caller: string;
  direct_call_active: boolean;
}

/** Stable model identity and per-row notifications; appending never resets history. */
export function syncRows<T extends { id: string }>(model: ArrayModel<T>, rows: T[]): void {
  // A prepend can insert older history without replacing existing visible rows.
  const first = model.rowData(0)?.id;
  const offset = first ? rows.findIndex((row) => row.id === first) : 0;
  if (offset > 0) model.splice(0, 0, ...rows.slice(0, offset));
  for (let index = 0; index < rows.length; index++) {
    const row = rows[index]!;
    if (index >= model.rowCount()) model.push(row);
    else if (
      model.rowData(index) !== row &&
      JSON.stringify(model.rowData(index)) !== JSON.stringify(row)
    )
      model.setRowData(index, row);
  }
  if (model.rowCount() > rows.length) model.remove(rows.length, model.rowCount() - rows.length);
}

function person(user: UserProfile): NavRow {
  return {
    id: user.id,
    title: user.displayName,
    subtitle: user.customStatus ?? user.status,
    initials: user.initials,
    unread: 0,
    category: false,
  };
}
function channelRows(server: CommunityServer): NavRow[] {
  const channels = [...server.channels].sort(
    (a, b) => a.position - b.position || a.id.localeCompare(b.id),
  );
  const categories = channels.filter((channel) => channel.kind === "category");
  const heading = (id: string, title: string): NavRow => ({
    id,
    title,
    subtitle: "",
    initials: "",
    unread: 0,
    category: true,
  });
  const row = (channel: CommunityServer["channels"][number]): NavRow => ({
    id: channel.id,
    title: channel.name,
    subtitle: "",
    initials: channel.kind === "text" ? "#" : "♪",
    unread: channel.unreadCount,
    category: false,
  });
  const grouped = categories.flatMap((category) => [
    heading(category.id, category.name),
    ...channels
      .filter((channel) => channel.categoryId === category.id && channel.kind !== "category")
      .map(row),
  ]);
  const uncategorized = channels.filter(
    (channel) =>
      channel.kind !== "category" &&
      !categories.some((category) => category.id === channel.categoryId),
  );
  return [
    ...grouped,
    heading("heading:text", "TEXT CHANNELS"),
    ...uncategorized.filter((channel) => channel.kind === "text").map(row),
    heading("heading:voice", "VOICE ROOMS"),
    ...uncategorized.filter((channel) => channel.kind === "voice").map(row),
  ];
}
function messageRow(message: ChatMessage, userId: string): MessageRow {
  return {
    id: message.id,
    author: message.author.displayName,
    initials: message.author.initials,
    time: new Date(message.createdAt).toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
    }),
    content: message.deletedAt ? "Message deleted" : message.content,
    reply: message.replyTo ? `${message.replyTo.authorName}: ${message.replyTo.excerpt}` : "",
    status: [
      message.delivery === "confirmed" ? "" : message.delivery,
      message.isPinned ? "Pinned" : "",
      ...message.attachments.map((file) => file.filename),
      ...message.reactions.map((reaction) => `${reaction.emoji} ${reaction.count}`),
    ]
      .filter(Boolean)
      .join(" · "),
    own: message.author.id === userId,
  };
}

export function bindWindow(
  window: NativeWindow,
  controller: NativeController,
  nativeAction?: (action: string) => Promise<boolean>,
): () => void {
  const servers = new ArrayModel<NavRow>([]),
    navigation = new ArrayModel<NavRow>([]),
    members = new ArrayModel<NavRow>([]),
    messages = new ArrayModel<MessageRow>([]);
  window.servers = servers;
  window.navigation = navigation;
  window.members = members;
  window.messages = messages;
  const friends = new ArrayModel<NavRow>([]),
    dialogRows = new ArrayModel<NavRow>([]);
  window.friends = friends;
  window.dialog_rows = dialogRows;
  let home = "friends";
  let dialogEpoch = 0;
  let dialogCommand: (action: string) => Promise<void> = async () => undefined;
  let rowCommand: (id: string) => Promise<void> = async () => undefined;
  const close = () => {
    dialogEpoch++;
    window.dialog_title = "";
  };
  const open = (
    title: string,
    description: string,
    actions: string[],
    fields: [string, string] = ["", ""],
  ) => {
    dialogEpoch++;
    window.dialog_title = title;
    window.dialog_description = description;
    window.field_label = fields[0];
    window.second_label = fields[1];
    window.field_value = "";
    window.second_value = "";
    window.dialog_actions = new ArrayModel(actions);
    syncRows(dialogRows, []);
    controller.dispatch({ type: "clear-error" });
  };
  const refreshHome = () => {
    window.home_title = home === "requests" ? "Friend requests" : "Friends";
    syncRows(
      friends,
      home === "requests"
        ? controller.state.snapshot.requests.map((request) => ({
            ...person(request.user),
            id: request.id,
            subtitle: request.direction,
          }))
        : controller.state.snapshot.friends.map(person),
    );
  };
  let previousScope = "";
  let previousServerActions = "";
  let previousMessages: ChatMessage[] | undefined;
  const messageRows = new WeakMap<ChatMessage, MessageRow>();
  const run = (operation: () => Promise<unknown>) => {
    void operation().catch((error) => controller.report(error));
  };
  window.close_dialog = close;
  window.dialog_action = (action) => {
    if (window.dialog_busy) return;
    window.dialog_busy = true;
    run(async () => {
      try {
        await dialogCommand(action);
      } finally {
        window.dialog_busy = false;
      }
    });
  };
  window.dialog_row = (id) => run(() => rowCommand(id));
  window.home_action = (id) =>
    run(async () => {
      if (home === "requests") {
        const request = controller.state.snapshot.requests.find((item) => item.id === id);
        if (!request) return;
        open(
          request.user.displayName,
          request.direction === "incoming" ? "Wants to be your friend." : "Friend request sent.",
          request.direction === "incoming" ? ["Accept", "Decline"] : ["Cancel request"],
        );
        dialogCommand = async (action) => {
          if (action === "Accept") await controller.api.acceptRequest(id);
          else if (action === "Decline") await controller.api.declineRequest(id);
          else await controller.api.cancelRequest(id);
          await controller.refresh();
          close();
        };
      } else {
        const conversation = await controller.api.openOrCreate(id);
        await controller.refresh();
        controller.selectScope(conversation.id);
      }
    });
  window.authenticate = (username, password, displayName, register) =>
    run(async () => {
      await controller.authenticate(
        register ? { username, password, displayName } : { identifier: username, password },
      );
      window.login_password = "";
    });
  window.select_server = (id) => controller.selectServer(id);
  window.select_scope = (id) => controller.selectScope(id);
  window.draft_changed = (value) => controller.setDraft(value);
  window.send = (content) =>
    run(async () => {
      if (await controller.send(content)) window.scroll_to_bottom();
    });
  window.load_earlier = () => run(() => controller.earlier());
  window.action = (action) => {
    if (action === "logout") run(() => controller.logout());
    else if (action === "friends" || action === "requests") {
      home = action;
      controller.selectServer("");
      refreshHome();
    } else if (action === "cancel-reply") controller.dispatch({ type: "reply", message: null });
    else if (action === "profile" || action.startsWith("user:"))
      run(async () => {
        const own = action === "profile";
        const id = own ? controller.state.session!.user.id : action.slice(5);
        const user = await controller.api.getProfile(id);
        open(
          user.displayName,
          `@${user.username}\n${user.bio}`,
          own ? ["Save profile", "Sign out", "Sign out all sessions"] : ["Message", "Add friend"],
          own ? ["Display name", "Bio"] : ["", ""],
        );
        window.field_value = user.displayName;
        window.second_value = user.bio;
        dialogCommand = async (command) => {
          if (command === "Save profile") {
            const updated = await controller.api.updateProfile({
              displayName: window.field_value,
              bio: window.second_value,
              ...(user.customStatus ? { customStatus: user.customStatus } : {}),
            });
            controller.dispatch({ type: "update-profile", user: updated });
          }
          if (command === "Sign out" || command === "Sign out all sessions")
            await controller.logout(command.endsWith("all sessions"));
          if (command === "Add friend") {
            await controller.api.sendRequest(id);
            await controller.refresh();
          }
          if (command === "Message") {
            const dm = await controller.api.openOrCreate(id);
            await controller.refresh();
            controller.selectScope(dm.id);
          }
          close();
        };
      });
    else if (action === "uploads") {
      open("Attachments", "Select an attachment to retry or remove it.", []);
      syncRows(
        dialogRows,
        controller.pendingUploads().map((item) => ({
          id: item.id,
          title: item.name,
          subtitle: item.error ?? `${item.status} ${Math.round(item.progress * 100)}%`,
          initials: "",
          unread: 0,
          category: false,
        })),
      );
      rowCommand = async (id) => {
        const item = controller.pendingUploads().find((entry) => entry.id === id);
        if (!item) return;
        open(
          item.name,
          item.error ?? item.status,
          item.status === "failed" ? ["Retry upload", "Remove attachment"] : ["Remove attachment"],
        );
        dialogCommand = async (command) => {
          if (command === "Retry upload") await controller.retryUpload(id);
          else controller.removeUpload(id);
          close();
        };
      };
    } else if (["Invitations", "Create channel", "Manage channels"].includes(action)) {
      const server = controller.state.snapshot.servers.find(
        (item) => item.id === controller.serverId,
      );
      if (!server) return;
      if (action === "Invitations" && server.capabilities?.create_invites) {
        open(
          "Invitations",
          "Create an invitation and share its code.",
          ["Create invitation"],
          ["Expires after seconds (blank: never)", "Maximum uses (blank: unlimited)"],
        );
        window.field_value = "86400";
        const loadInvitations = async () => {
          if (!server.capabilities?.manage_invites) return;
          const epoch = dialogEpoch;
          const invitations = await controller.api.listInvitations(server.id);
          if (epoch === dialogEpoch)
            syncRows(
              dialogRows,
              invitations.map((invite) => ({
                id: invite.id,
                title: invite.code,
                subtitle: `${invite.uses} uses · ${invite.expires_at ?? "Never expires"}`,
                initials: "",
                unread: 0,
                category: false,
              })),
            );
        };
        run(loadInvitations);
        dialogCommand = async () => {
          const expires = window.field_value.trim() ? Number(window.field_value) : null;
          const uses = window.second_value.trim() ? Number(window.second_value) : null;
          if (
            (expires !== null && (!Number.isInteger(expires) || expires <= 0)) ||
            (uses !== null && (!Number.isInteger(uses) || uses <= 0))
          )
            throw new Error("Enter positive whole numbers or leave the fields blank.");
          const invitation = await controller.api.createInvitation(server.id, {
            expires_in_seconds: expires,
            max_uses: uses,
          });
          window.dialog_description = `Invitation code: ${invitation.code}`;
          await loadInvitations();
        };
        rowCommand = async (id) => {
          open("Revoke invitation?", "This code will no longer allow people to join.", [
            "Revoke invitation",
          ]);
          dialogCommand = async () => {
            await controller.api.revokeInvitation(id);
            close();
          };
        };
      } else if (server.capabilities?.manage_channels && action === "Create channel") {
        open(
          "Create channel",
          server.name,
          ["Create text channel", "Create voice room", "Create category"],
          ["Name", ""],
        );
        dialogCommand = async (command) => {
          const name = window.field_value.trim();
          if (!name) throw new Error("Enter a name.");
          await controller.api.createChannel(server.id, {
            name,
            kind:
              command === "Create category"
                ? "category"
                : command === "Create voice room"
                  ? "voice"
                  : "text",
          });
          await controller.refresh();
          close();
        };
      } else if (server.capabilities?.manage_channels) {
        open("Manage channels", "Choose a channel or category.", []);
        syncRows(
          dialogRows,
          server.channels.map((channel) => ({
            id: channel.id,
            title: channel.name,
            subtitle: channel.kind,
            initials: "",
            unread: 0,
            category: false,
          })),
        );
        rowCommand = async (id) => {
          const channel = server.channels.find((item) => item.id === id);
          if (!channel) return;
          open(
            channel.name,
            channel.kind === "category"
              ? "Deleting this category leaves its channels uncategorized."
              : "Edit this channel.",
            ["Rename", ...(channel.kind === "text" ? ["Set slowmode"] : []), "Delete"],
            ["Name", channel.kind === "text" ? "Slowmode seconds (0–21600)" : ""],
          );
          window.field_value = channel.name;
          window.second_value = String(channel.slowmodeSeconds ?? 0);
          dialogCommand = async (command) => {
            if (command === "Delete") {
              open(`Delete ${channel.name}?`, "This cannot be undone.", ["Delete channel"]);
              dialogCommand = async () => {
                await controller.api.deleteChannel(id);
                await controller.refresh();
                close();
              };
              return;
            }
            if (command === "Rename") {
              const name = window.field_value.trim();
              if (!name) throw new Error("Enter a name.");
              await controller.api.updateChannel(id, { name });
            } else {
              const seconds = Number(window.second_value);
              if (!Number.isInteger(seconds) || seconds < 0 || seconds > 21600)
                throw new Error("Enter whole seconds from 0 to 21600.");
              await controller.api.updateSlowmode(id, seconds);
            }
            await controller.refresh();
            close();
          };
        };
      }
    } else if (action === "settings") {
      open("Settings", "Appearance and account", [
        "Toggle light / dark",
        "Larger text",
        "Smaller text",
        "My account",
      ]);
      dialogCommand = async (command) => {
        if (command === "Toggle light / dark") window.Theme.light = !window.Theme.light;
        if (command === "Larger text")
          window.Theme.scale = Math.min(1.35, window.Theme.scale + 0.1);
        if (command === "Smaller text")
          window.Theme.scale = Math.max(0.9, window.Theme.scale - 0.1);
        if (command === "My account") window.action("profile");
      };
    } else if (action === "add-community") {
      open(
        "Add a community",
        "Create a community or join with an invitation code.",
        ["Create community", "Join invitation"],
        ["Community name or invitation code", ""],
      );
      dialogCommand = async (command) => {
        const server =
          command === "Create community"
            ? await controller.api.createServer(window.field_value)
            : await controller.api.joinInvitation(window.field_value);
        await controller.refresh();
        controller.selectServer(server.id);
        close();
      };
    } else if (action === "add-friend") {
      open(
        "Add friend",
        "Find someone by their username or display name.",
        ["Search"],
        ["Search people", ""],
      );
      dialogCommand = async () => {
        const epoch = dialogEpoch;
        const result = await controller.api.searchUsers(window.field_value);
        if (epoch === dialogEpoch) syncRows(dialogRows, result.map(person));
      };
      rowCommand = async (id) => {
        await controller.api.sendRequest(id);
        await controller.refresh();
        close();
      };
    } else if (action === "search" || action === "pins") {
      const scopeId = controller.scopeId;
      if (!scopeId) return;
      const scope = {
        kind: controller.serverId ? ("channel" as const) : ("conversation" as const),
        id: scopeId,
      };
      let cursor: string | undefined;
      open(
        action === "search" ? "Search messages" : "Pinned messages",
        window.conversation_title,
        action === "search" ? ["Search", "Load more"] : ["Load more"],
        action === "search" ? ["Search messages", ""] : ["", ""],
      );
      dialogCommand = async (command) => {
        const epoch = dialogEpoch;
        if (command === "Search") cursor = undefined;
        if (action === "search") {
          const page = await controller.api.searchMessages({
            scope,
            query: window.field_value,
            ...(cursor ? { cursor } : {}),
          });
          if (epoch !== dialogEpoch) return;
          cursor = page.nextCursor;
          syncRows(
            dialogRows,
            page.items.map((item) => ({
              id: item.messageId,
              title: item.excerpt,
              subtitle: item.author?.displayName ?? "Unavailable user",
              initials: "",
              unread: 0,
              category: false,
            })),
          );
        } else {
          const page = await controller.api.listPinnedMessages(scope, cursor);
          if (epoch !== dialogEpoch) return;
          cursor = page.nextCursor;
          syncRows(
            dialogRows,
            page.items.map((item) => ({
              id: item.messageId,
              title: item.content ?? "Message unavailable",
              subtitle: item.author?.displayName ?? "Unavailable user",
              initials: "",
              unread: 0,
              category: false,
            })),
          );
        }
      };
      rowCommand = async (id) => {
        close();
        window.message_action(id, "menu");
      };
      if (action === "pins") run(() => dialogCommand("Load more"));
    } else
      run(async () => {
        if (!(await nativeAction?.(action)))
          throw new Error(`${action}: native view is not implemented yet.`);
      });
  };
  window.message_action = (id, action) => {
    const message = controller.state.snapshot.messagesByScope[controller.scopeId]?.find(
      (item) => item.id === id,
    );
    if (!message) return;
    if (message.delivery === "failed") run(() => controller.retry(message));
    else if (action === "reply") controller.dispatch({ type: "reply", message });
    else {
      const own = message.author.id === controller.state.session?.user.id;
      const server = controller.state.snapshot.servers.find(
        (item) => item.id === controller.serverId,
      );
      const canPin =
        !controller.serverId ||
        server?.capabilities?.manage_messages_channel_ids.includes(controller.scopeId);
      open(
        "Message",
        message.content,
        [
          "Reply",
          "React",
          ...(message.attachments.length ? ["Attachments"] : []),
          ...(canPin ? [message.isPinned ? "Unpin" : "Pin"] : []),
          ...(own ? ["Edit", "Delete"] : []),
        ],
        ["Message text", "Reaction emoji"],
      );
      window.field_value = message.content;
      dialogCommand = async (command) => {
        if (command === "Reply") controller.dispatch({ type: "reply", message });
        else if (command === "Edit")
          controller.dispatch({
            type: "replace-message",
            message: await controller.api.editMessage(id, window.field_value),
          });
        else if (command === "React")
          controller.dispatch({
            type: "replace-message",
            message: await controller.api.toggleReaction(id, window.second_value),
          });
        else if (command === "Attachments") {
          open("Attachments", "Select a file to save a copy.", []);
          syncRows(
            dialogRows,
            message.attachments.map((item) => ({
              id: item.id,
              title: item.filename,
              subtitle: `${item.size} bytes`,
              initials: "",
              unread: 0,
              category: false,
            })),
          );
          rowCommand = async (attachmentId) => {
            await nativeAction?.(`download:${attachmentId}`);
          };
          return;
        } else if (command === "Pin" || command === "Unpin") {
          if (command === "Pin") await controller.api.pinMessage(id);
          else await controller.api.unpinMessage(id);
          controller.dispatch({
            type: "message-pin",
            scopeId: message.scopeId,
            messageId: id,
            isPinned: command === "Pin",
          });
        } else if (command === "Delete") {
          open("Delete message?", "This cannot be undone.", ["Delete message"]);
          dialogCommand = async () => {
            controller.dispatch({
              type: "replace-message",
              message: await controller.api.deleteMessage(id),
            });
            close();
          };
          return;
        }
        close();
      };
    }
  };
  return controller.subscribe(() => {
    const { state, serverId, scopeId } = controller;
    window.authenticated = state.authStatus === "ready";
    window.busy = ["restoring", "authenticating", "loading-workspace"].includes(state.authStatus);
    window.error = state.error ?? "";
    window.connection = state.connection;
    window.username = state.session?.user.displayName ?? "";
    window.user_initials = state.session?.user.initials ?? "";
    const server = state.snapshot.servers.find((item) => item.id === serverId);
    const channel = server?.channels.find((item) => item.id === scopeId);
    const dm = state.snapshot.conversations.find((item) => item.id === scopeId);
    window.sidebar_title = server?.name ?? "OrbitChat";
    const serverActions = [
      ...(server?.capabilities?.create_invites ? ["Invitations"] : []),
      ...(server?.capabilities?.manage_channels ? ["Create channel", "Manage channels"] : []),
    ];
    const serverActionsKey = JSON.stringify(serverActions);
    if (serverActionsKey !== previousServerActions) {
      window.server_actions = new ArrayModel(serverActions);
      previousServerActions = serverActionsKey;
    }
    window.voice_channel = channel?.kind === "voice";
    window.incoming_caller = state.incomingCall?.caller.displayName ?? "";
    window.direct_call_active = Boolean(state.activeDirectCallId);
    window.conversation_title = channel
      ? `# ${channel.name}`
      : (dm?.participant.displayName ?? "Friends");
    window.scope_id = scopeId;
    window.server_id = serverId;
    window.can_send = controller.canSend();
    const uploads = controller.pendingUploads();
    window.has_attachments = uploads.some((item) => item.status === "completed");
    window.upload_summary = uploads
      .map(
        (item) =>
          `${item.name}: ${item.status}${item.status === "uploading" ? ` ${Math.round(item.progress * 100)}%` : ""}`,
      )
      .join(" · ");
    window.can_submit = window.can_send && !uploads.some((item) => item.status !== "completed");
    window.draft = controller.draft();
    refreshHome();
    window.reply_preview =
      state.replyTo?.scopeId === scopeId
        ? `${state.replyTo.author.displayName}: ${state.replyTo.content}`
        : "";
    const typingIds = (state.typingUsers[scopeId] ?? []).filter(
      (id) => id !== state.session?.user.id,
    );
    window.typing_text = typingIds.length
      ? `${typingIds.length} ${typingIds.length === 1 ? "person is" : "people are"} typing…`
      : "";
    syncRows(
      servers,
      state.snapshot.servers.map((item) => ({
        id: item.id,
        title: item.name,
        initials: item.initials,
        subtitle: "",
        unread: 0,
        category: false,
      })),
    );
    syncRows(
      navigation,
      server
        ? channelRows(server)
        : state.snapshot.conversations.map((item) => ({
            ...person(item.participant),
            id: item.id,
            unread: item.unreadCount,
          })),
    );
    syncRows(
      members,
      (server?.members ?? (dm && state.session ? [state.session.user, dm.participant] : [])).map(
        person,
      ),
    );
    const current = state.snapshot.messagesByScope[scopeId];
    if (current !== previousMessages || previousScope !== scopeId)
      syncRows(
        messages,
        (current ?? []).map((message) => {
          let row = messageRows.get(message);
          if (!row) {
            row = messageRow(message, state.session?.user.id ?? "");
            messageRows.set(message, row);
          }
          return row;
        }),
      );
    if (previousScope !== scopeId) window.scroll_to_bottom();
    previousScope = scopeId;
    previousMessages = current;
  });
}
