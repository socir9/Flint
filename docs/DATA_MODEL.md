# Data model

Core entities: User, Session, Profile, Friendship, Block, DirectConversation, Server, Membership, Role, Permission, Invite, Channel, Message, Reaction, Attachment, VoiceMessage, ReadState, Presence, MediaRoomGrant and AuditEvent. Use UUID/ULID identifiers, UTC timestamps, soft deletion/audit where required, server-side authorization and per-user event sequence cursors.
