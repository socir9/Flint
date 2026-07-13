# OrbitChat permission evaluation

Permission checks always begin with an active `ServerMember` lookup. A missing, left, or banned
membership is returned as a not-found server so callers cannot enumerate private communities.
Every server owns one managed `@everyone` role at position zero. Increasing role positions have
greater authority.

The evaluator applies these steps in order:

1. Start with the managed `@everyone` role and bitwise-OR all roles assigned to the member.
2. The server owner or a member with `ADMINISTRATOR` receives the known permission mask and skips
   channel overrides. `ADMINISTRATOR` does not create unknown/future bits.
3. For a private channel, clear view, message-send, connect, speak, and stream bits before applying
   explicit grants.
4. Apply the `@everyone` channel override: deny bits first, then allow bits.
5. Aggregate all assigned-role channel overrides, then apply their combined denies followed by
   their combined allows. This prevents role ordering from changing the result.
6. Apply the member-specific channel override last, denies before allows.
7. Mask the result to the known permission set. Callers require the exact permission for the
   operation and never infer access from a client-supplied role or channel ID.

Channel override `target_id` means a `ServerRole.id` for `role` targets and a `ServerMember.id` for
`member` targets. Services verify that the target belongs to the same server before storing it.

## Role and moderation hierarchy

- The owner may manage every non-managed role and non-owner member.
- Other role managers may act only on roles and members strictly below their highest assigned role.
- A manager cannot grant permission bits they do not possess.
- The managed `@everyone` role cannot be edited, deleted, manually assigned, or removed.
- The owner cannot be kicked, banned, or leave without first transferring ownership (ownership
  transfer is outside the MVP); deleting the server is always owner-only.
- Self nickname changes are allowed. Changing another nickname requires `MANAGE_SERVER`; kicking
  requires `KICK_MEMBERS`; banning or unbanning requires `BAN_MEMBERS`.

All mutations write a safe audit entry and, where the client needs synchronization, a per-recipient
transactional outbox row in the same PostgreSQL transaction. Redis delivery cannot expose an event
that was not durably committed.
