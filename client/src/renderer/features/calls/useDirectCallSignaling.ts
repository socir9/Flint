import { useCallback, useEffect, useMemo, useRef, type Dispatch } from "react";
import { directCallSchema } from "./signaling";
import type { AppServices } from "../../services/context";
import type { DirectCall } from "../../services/ports";
import type { WorkspaceAction, WorkspaceState } from "../../state/workspace";

export function useDirectCallSignaling(
  services: AppServices,
  state: WorkspaceState,
  dispatch: Dispatch<WorkspaceAction>,
) {
  const current = useRef(state);
  const calls = useRef(new Map<string, DirectCall>());
  const pendingEnds = useRef(new Map<string, DirectCall>());
  const supersededCalls = useRef(new Set<string>());
  const epoch = useRef(0);
  const revision = useRef(0);
  const seenEvents = useRef(new Set<string>());
  const userId = state.session?.user.id;
  const operation = useRef(0);
  const joining = useRef(false);
  useEffect(() => {
    current.current = state;
  }, [state]);
  const report = useCallback(
    (error: unknown) =>
      dispatch({
        type: "error",
        message: error instanceof Error ? error.message : "The call could not be completed.",
      }),
    [dispatch],
  );
  const apply = useCallback(
    (call: DirectCall) => {
      if (supersededCalls.current.has(call.call_id)) return;
      const previous = calls.current.get(call.conversation_id);
      if (previous?.call_id === call.call_id) {
        const wasTerminal = !["ringing", "accepted"].includes(previous.state);
        if (wasTerminal || (previous.state === "accepted" && call.state === "ringing")) return;
      } else if (previous) {
        // REST responses can overtake the outbox replay for an earlier invitation.
        if (
          !["ringing", "accepted"].includes(call.state) &&
          ["ringing", "accepted"].includes(previous.state)
        )
          return;
        if (
          call.state === "ringing" &&
          previous.state === "ringing" &&
          Date.parse(call.expires_at) < Date.parse(previous.expires_at)
        )
          return;
        supersededCalls.current.add(previous.call_id);
        if (supersededCalls.current.size > 512)
          supersededCalls.current.delete(supersededCalls.current.values().next().value!);
      }
      calls.current.set(call.conversation_id, call);
      const snapshot = current.current;
      const conversation = snapshot.snapshot.conversations.find(
        (item) => item.id === call.conversation_id,
      );
      if (!conversation || !snapshot.session) return;
      const terminal =
        !["ringing", "accepted"].includes(call.state) || Date.parse(call.expires_at) <= Date.now();
      if (terminal) {
        dispatch({ type: "dismiss-incoming-call", conversationId: call.conversation_id });
        if (snapshot.activeDirectCallId === call.conversation_id) {
          operation.current += 1;
          void services.calls.leave().catch(report);
          dispatch({ type: "deactivate-direct-call", conversationId: call.conversation_id });
          if (call.state === "declined") report(new Error("The call was declined."));
        }
      } else if (
        call.state === "ringing" &&
        call.caller_id === conversation.participant.id &&
        !snapshot.activeDirectCallId
      ) {
        dispatch({
          type: "incoming-call",
          call: { conversationId: call.conversation_id, caller: conversation.participant },
        });
      } else if (call.state === "accepted") {
        dispatch({ type: "dismiss-incoming-call", conversationId: call.conversation_id });
      }
    },
    [dispatch, report, services.calls],
  );
  const finish = useCallback(
    async (call: DirectCall) => {
      pendingEnds.current.set(call.conversation_id, call);
      try {
        const result = await services.conversations.commandDirectCall(call.conversation_id, {
          call_id: call.call_id,
          action: "end",
        });
        pendingEnds.current.delete(call.conversation_id);
        revision.current += 1;
        apply(result);
      } catch (error) {
        // A terminal/stale invitation or revoked authorization needs no further retry.
        if (
          error &&
          typeof error === "object" &&
          "status" in error &&
          [403, 404, 409].includes(Number(error.status))
        )
          pendingEnds.current.delete(call.conversation_id);
        throw error;
      }
    },
    [apply, services.conversations],
  );

  const revalidate = useCallback(async () => {
    const started = epoch.current;
    const version = revision.current;
    await Promise.all(
      [...pendingEnds.current.values()].map((call) => finish(call).catch(() => undefined)),
    );
    const result = await services.conversations.listDirectCalls();
    if (started !== epoch.current || version !== revision.current) return;
    result.forEach((call) => {
      if (pendingEnds.current.get(call.conversation_id)?.call_id !== call.call_id) apply(call);
    });
  }, [apply, finish, services.conversations]);
  useEffect(() => {
    if (!userId) return;
    let active = true;
    const callMap = calls.current;
    const endMap = pendingEnds.current;
    const superseded = supersededCalls.current;
    const eventIds = seenEvents.current;
    const refresh = () => {
      if (active) void revalidate().catch(() => undefined);
    };
    refresh();
    const unsubscribe = services.realtime.subscribe((event) => {
      if (event.type !== "call.state_changed") return;
      const parsed = directCallSchema.safeParse(event.data.call);
      if (!parsed.success || seenEvents.current.has(event.id)) return;
      seenEvents.current.add(event.id);
      if (seenEvents.current.size > 512)
        seenEvents.current.delete(seenEvents.current.values().next().value!);
      revision.current += 1;
      apply(parsed.data);
    });
    const unsubscribeState = services.realtime.subscribeState((connection) => {
      if (connection === "connected") refresh();
    });
    const interval = window.setInterval(refresh, 30_000);
    return () => {
      active = false;
      epoch.current += 1;
      operation.current += 1;
      callMap.clear();
      endMap.clear();
      superseded.clear();
      eventIds.clear();
      unsubscribe();
      unsubscribeState();
      window.clearInterval(interval);
    };
  }, [apply, revalidate, services.realtime, userId]);
  useEffect(() => {
    calls.current.forEach(apply);
  }, [apply, state.snapshot.conversations]);
  useEffect(() => {
    const id = state.incomingCall?.conversationId ?? state.activeDirectCallId;
    const call = id ? calls.current.get(id) : undefined;
    if (!call || call.state !== "ringing") return;
    const timeout = window.setTimeout(
      () => {
        const latest = calls.current.get(call.conversation_id);
        if (latest?.call_id === call.call_id && latest.state === "ringing")
          apply({ ...latest, state: "expired" });
      },
      Math.max(0, Date.parse(call.expires_at) - Date.now()),
    );
    return () => window.clearTimeout(timeout);
  }, [apply, state.incomingCall, state.activeDirectCallId]);

  return useMemo(() => {
    async function join(conversationId: string, accept: boolean): Promise<boolean> {
      if (joining.current) return false;
      joining.current = true;
      const generation = ++operation.current;
      let call: DirectCall | undefined;
      try {
        if (
          current.current.activeDirectCallId &&
          current.current.activeDirectCallId !== conversationId
        )
          throw new Error("Hang up the current call first.");
        const existing = calls.current.get(conversationId);
        if (accept && !existing) throw new Error("This call is no longer available.");
        call = await services.conversations.commandDirectCall(conversationId, {
          action: accept ? "accept" : "start",
          call_id: accept ? existing!.call_id : crypto.randomUUID(),
        });
        if (generation !== operation.current) {
          await services.conversations.commandDirectCall(conversationId, {
            call_id: call.call_id,
            action: "end",
          });
          return false;
        }
        if (
          !["ringing", "accepted"].includes(call.state) ||
          Date.parse(call.expires_at) <= Date.now()
        )
          throw new Error("This call is no longer available.");
        revision.current += 1;
        apply(call);
        dispatch({ type: "activate-direct-call", conversationId });
        await services.calls.join(conversationId, "direct_call");
        if (generation !== operation.current) {
          await services.calls.leave();
          return false;
        }
        if (services.calls.getSnapshot().status === "failed")
          throw new Error(
            "Could not join the media room. Check your connection and media permissions.",
          );
        return true;
      } catch (error) {
        if (call)
          await services.conversations
            .commandDirectCall(conversationId, { call_id: call.call_id, action: "end" })
            .catch(() => undefined);
        dispatch({ type: "dismiss-incoming-call", conversationId });
        dispatch({ type: "deactivate-direct-call", conversationId });
        report(error);
        return false;
      } finally {
        joining.current = false;
      }
    }
    return {
      startDirectCall: async (conversationId: string) => {
        await join(conversationId, false);
      },
      acceptIncomingCall: async (): Promise<string | null> => {
        const id = current.current.incomingCall?.conversationId;
        return id && (await join(id, true)) ? id : null;
      },
      declineIncomingCall: () => {
        const id = current.current.incomingCall?.conversationId;
        const call = id ? calls.current.get(id) : undefined;
        if (!call) return;
        void services.conversations
          .commandDirectCall(call.conversation_id, { call_id: call.call_id, action: "decline" })
          .then((result) => {
            revision.current += 1;
            apply(result);
          })
          .catch(report);
      },
      endDirectCall: async (conversationId?: string) => {
        operation.current += 1;
        const id = conversationId ?? current.current.activeDirectCallId;
        const call = id ? calls.current.get(id) : undefined;
        try {
          if (call) {
            await finish(call);
          }
        } catch (error) {
          report(error);
        } finally {
          await services.calls.leave();
          dispatch({ type: "deactivate-direct-call" });
        }
      },
    };
  }, [apply, dispatch, finish, report, services]);
}
