package dev.flint;

import org.junit.Test;
import static org.junit.Assert.*;

/** Java callers (Service/Activity) use the same token fence as the Kotlin owner. */
public class CallLifecycleJavaTest {
    @Test public void staleEndAfterLogoutCannotControlAnotherAccountCall() {
        CallLifecycle call = new CallLifecycle();
        call.visibility(true); call.start("account-a"); call.acknowledge("account-a");
        call.stop("account-a"); call.start("account-b"); call.acknowledge("account-b");
        assertFalse(call.stop("account-a"));
        assertEquals("account-b", call.getId());
        assertTrue(call.getForeground());
    }
}
