import type {
  ChatMessage,
  CommunityServer,
  ConversationSummary,
  FriendRequest,
  UserProfile,
  WorkspaceSnapshot,
} from "../../domain/models";

export const currentUser: UserProfile = {
  id: "user-ada",
  username: "ada",
  displayName: "Ada Kestrel",
  initials: "AK",
  bio: "Interface cartographer. I collect quiet corners and bright ideas.",
  status: "online",
  customStatus: "Sketching the next orbit",
};

export const people: UserProfile[] = [
  {
    id: "user-niko",
    username: "niko",
    displayName: "Niko Vale",
    initials: "NV",
    bio: "Sound designer and field-recording enthusiast.",
    status: "online",
    customStatus: "Editing the rain",
  },
  {
    id: "user-luma",
    username: "luma",
    displayName: "Luma Rowan",
    initials: "LR",
    bio: "Builds tiny tools for generous communities.",
    status: "idle",
    customStatus: "Tea, then code",
  },
  {
    id: "user-jules",
    username: "jules",
    displayName: "Jules North",
    initials: "JN",
    bio: "Illustrator, climber, and keeper of too many plants.",
    status: "busy",
    customStatus: "In focus mode",
  },
  {
    id: "user-mara",
    username: "mara",
    displayName: "Mara Sol",
    initials: "MS",
    bio: "Learning systems through stories.",
    status: "offline",
    lastSeenAt: "2026-07-12T20:30:00.000Z",
  },
];

const allPermissions = {
  viewChannel: true,
  sendMessages: true,
  attachFiles: true,
  manageMessages: false,
  connectVoice: true,
  shareVideo: true,
  shareScreen: true,
};

export const servers: CommunityServer[] = [
  {
    id: "server-drift",
    name: "Drift Lab",
    initials: "DL",
    accent: "violet",
    members: [currentUser, ...people.slice(0, 3)],
    channels: [
      {
        id: "channel-lobby",
        serverId: "server-drift",
        name: "landing-pad",
        kind: "text",
        categoryId: null,
        position: 0,
        topic: "Small updates, useful links, and unhurried hello messages.",
        unreadCount: 4,
        muted: false,
        permissions: allPermissions,
      },
      {
        id: "channel-workshop",
        serverId: "server-drift",
        name: "workshop",
        kind: "text",
        categoryId: null,
        position: 1,
        topic: "Share work in progress.",
        unreadCount: 0,
        muted: false,
        permissions: allPermissions,
      },
      {
        id: "channel-hush",
        serverId: "server-drift",
        name: "Hush Room",
        kind: "voice",
        categoryId: null,
        position: 2,
        unreadCount: 0,
        muted: false,
        permissions: allPermissions,
      },
    ],
  },
  {
    id: "server-garden",
    name: "Night Garden",
    initials: "NG",
    accent: "amber",
    members: [currentUser, people[1]!, people[3]!],
    channels: [
      {
        id: "channel-garden",
        serverId: "server-garden",
        name: "after-dark",
        kind: "text",
        categoryId: null,
        position: 0,
        unreadCount: 0,
        muted: true,
        permissions: { ...allPermissions, manageMessages: true },
      },
    ],
  },
];

export const conversations: ConversationSummary[] = [
  {
    id: "dm-niko",
    participant: people[0]!,
    lastMessage: "I left a softer mix in the channel.",
    lastMessageAt: "2026-07-13T08:42:00.000Z",
    unreadCount: 2,
    muted: false,
  },
  {
    id: "dm-luma",
    participant: people[1]!,
    lastMessage: "That empty state feels much clearer now.",
    lastMessageAt: "2026-07-12T19:12:00.000Z",
    unreadCount: 0,
    muted: false,
  },
];

function message(
  id: string,
  scopeId: string,
  author: UserProfile,
  content: string,
  minutes: number,
  extra: Partial<ChatMessage> = {},
): ChatMessage {
  return {
    id,
    scopeId,
    author,
    content,
    createdAt: new Date(Date.UTC(2026, 6, 13, 8, minutes)).toISOString(),
    reactions: [],
    attachments: [],
    delivery: "confirmed",
    ...extra,
  };
}

const nikoMessages = [
  message("msg-n-1", "dm-niko", people[0]!, "Morning, Ada. I tried the quieter room tone.", 2),
  message("msg-n-2", "dm-niko", currentUser, "How does it sit under speech?", 5),
  message(
    "msg-n-3",
    "dm-niko",
    people[0]!,
    "Much better. The consonants stay crisp without feeling sharp.",
    7,
    {
      reactions: [{ emoji: "✨", count: 2, reactedByMe: true }],
    },
  ),
  message("msg-n-4", "dm-niko", people[0]!, "I left a softer mix in the channel.", 42, {
    replyTo: { id: "msg-n-2", authorName: "Ada Kestrel", excerpt: "How does it sit under speech?" },
  }),
];

const channelMessages = Array.from({ length: 72 }, (_, index) => {
  const author = index % 4 === 0 ? currentUser : people[index % 3]!;
  return message(
    `msg-lobby-${String(index + 1).padStart(3, "0")}`,
    "channel-lobby",
    author,
    index === 70
      ? "The prototype feels calm even when the room gets busy."
      : `Field note ${index + 1}: ${index % 3 === 0 ? "leave a little space for the next voice." : "the latest build is ready to explore."}`,
    index,
    index === 12
      ? {
          attachments: [
            {
              id: "attachment-sketch",
              filename: "navigation-sketch.png",
              contentType: "image/png",
              size: 184_320,
              kind: "image",
              thumbnailUrl:
                "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='480' height='240'%3E%3Crect width='480' height='240' fill='%23202c45'/%3E%3Ccircle cx='110' cy='120' r='54' fill='%2367e8ca'/%3E%3Cpath d='M200 80h210M200 120h160M200 160h190' stroke='%237f8da8' stroke-width='16' stroke-linecap='round'/%3E%3C/svg%3E",
            },
          ],
        }
      : {},
  );
});

export function createFixtureSnapshot(): WorkspaceSnapshot {
  const requests: FriendRequest[] = [
    {
      id: "request-jules",
      direction: "incoming",
      user: people[2]!,
      createdAt: "2026-07-13T07:00:00.000Z",
    },
    {
      id: "request-mara",
      direction: "outgoing",
      user: people[3]!,
      createdAt: "2026-07-12T16:30:00.000Z",
    },
  ];
  return structuredClone({
    friends: people.slice(0, 2),
    requests,
    conversations,
    servers,
    messagesByScope: {
      "dm-niko": nikoMessages,
      "dm-luma": [
        message("msg-l-1", "dm-luma", people[1]!, "That empty state feels much clearer now.", 12),
      ],
      "channel-lobby": channelMessages,
      "channel-workshop": [
        message("msg-w-1", "channel-workshop", currentUser, "Bring the rough edges too.", 14),
      ],
      "channel-garden": [
        message("msg-g-1", "channel-garden", people[3]!, "The moonflowers opened early.", 18),
      ],
    },
  });
}
