package dev.flint

/** All admission and notification actions carry the unguessable native connection id.
 * CallSession's ownership lock covers composite transitions with pending ACK/FGS.
 * This leaf monitor never calls back into CallSession or RealtimeBridge. */
internal class CallLifecycle {
    enum class Phase { Idle, Starting, Active, BackgroundActive, Stopping }
    enum class Transport { Disconnected, Connected, Reconnecting }
    @Volatile var id = ""; private set
    @Volatile var phase = Phase.Idle; private set
    @Volatile var transport = Transport.Disconnected; private set
    @Volatile var visible = false; private set
    @Volatile var foreground = false; private set
    @Volatile var muted = true; private set
    @Synchronized fun owns(token: String) = token.isNotEmpty() && token == id
    @Synchronized fun start(token: String) {
        check(token.isNotEmpty() && visible) { "Open Flint to start a call." }
        id = token; phase = Phase.Starting; foreground = false; muted = true
        transport = Transport.Disconnected
    }
    @Synchronized fun visibility(value: Boolean) { visible = value; refresh() }
    @Synchronized fun acknowledge(token: String): Boolean {
        if (!owns(token) || phase != Phase.Starting || !visible) return false
        foreground = true; transport = Transport.Connected; refresh(); return true
    }
    @Synchronized fun microphone(token: String, enabled: Boolean) {
        if (owns(token)) { check(!enabled || foreground); muted = !enabled }
    }
    @Synchronized fun reconnect(token: String) {
        if (owns(token)) { transport = Transport.Reconnecting; muted = true }
    }
    @Synchronized fun reconnected(token: String) { if (owns(token)) transport = Transport.Connected }
    @Synchronized fun stop(token: String): Boolean {
        if (!owns(token)) return false
        phase = Phase.Stopping; muted = true; foreground = false
        transport = Transport.Disconnected; id = ""; phase = Phase.Idle; return true
    }
    private fun refresh() {
        if (foreground) phase = if (visible) Phase.Active else Phase.BackgroundActive
    }
}
