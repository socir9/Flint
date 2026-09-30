#include "network_validation.h"
#include "upnp_mapping.h"

#include <stdio.h>
#include <string.h>

typedef struct {
    upnp_mapping_entry mapping;
    bool present;
    bool delete_pending;
    bool deletion_persists;
    bool create_mismatch;
    bool create_missing;
    bool query_fails;
    bool force_returned_lease;
    uint16_t allocated_external_port;
    unsigned int delayed_delete_polls;
    unsigned int delayed_create_polls;
    unsigned int query_calls;
    unsigned int delete_calls;
    unsigned int add_calls;
    unsigned int sleep_calls;
    uint32_t slept_milliseconds;
    uint32_t returned_lease_seconds;
} fake_gateway;

static unsigned int test_failures;

#define CHECK(condition)                                                               \
    do {                                                                                \
        if (!(condition)) {                                                             \
            fprintf(stderr, "%s:%d: check failed: %s\n", __FILE__, __LINE__,          \
                    #condition);                                                        \
            ++test_failures;                                                            \
        }                                                                               \
    } while (0)

static upnp_query_result fake_query(void *context, uint16_t external_port,
                                    const char *protocol,
                                    upnp_mapping_entry *entry) {
    fake_gateway *gateway = context;
    (void)external_port;
    (void)protocol;
    ++gateway->query_calls;
    if (gateway->query_fails) {
        return UPNP_QUERY_ERROR;
    }
    if (!gateway->present) {
        if (!gateway->create_missing && gateway->delayed_create_polls > 0) {
            --gateway->delayed_create_polls;
            if (gateway->delayed_create_polls == 0) {
                gateway->present = true;
            }
            return UPNP_QUERY_ABSENT;
        }
        return UPNP_QUERY_ABSENT;
    }
    if (gateway->delete_pending && !gateway->deletion_persists) {
        if (gateway->delayed_delete_polls > 0) {
            --gateway->delayed_delete_polls;
        } else {
            gateway->present = false;
            gateway->delete_pending = false;
            return UPNP_QUERY_ABSENT;
        }
    }
    *entry = gateway->mapping;
    return UPNP_MAPPING_PRESENT;
}

static int fake_add_any(void *context, uint16_t external_port,
                        const char *protocol,
                        const upnp_mapping_entry *expected,
                        uint32_t lease_seconds,
                        uint16_t *allocated_external_port) {
    fake_gateway *gateway = context;
    (void)protocol;
    ++gateway->add_calls;
    gateway->mapping = *expected;
    gateway->mapping.lease_seconds = gateway->force_returned_lease
                                         ? gateway->returned_lease_seconds
                                         : lease_seconds;
    if (gateway->create_mismatch) {
        ++gateway->mapping.internal_port;
    }
    gateway->present = !gateway->create_missing &&
                       gateway->delayed_create_polls == 0;
    gateway->delete_pending = false;
    *allocated_external_port = gateway->allocated_external_port != 0
                                   ? gateway->allocated_external_port
                                   : external_port;
    return 0;
}

static int fake_delete(void *context, uint16_t external_port,
                       const char *protocol) {
    fake_gateway *gateway = context;
    (void)external_port;
    (void)protocol;
    ++gateway->delete_calls;
    gateway->delete_pending = true;
    return 0;
}

static void fake_sleep(void *context, uint32_t milliseconds) {
    fake_gateway *gateway = context;
    ++gateway->sleep_calls;
    gateway->slept_milliseconds += milliseconds;
}

static upnp_mapping_adapter adapter_for(fake_gateway *gateway) {
    upnp_mapping_adapter adapter = {
        .context = gateway,
        .query = fake_query,
        .add_any = fake_add_any,
        .delete_mapping = fake_delete,
        .sleep_ms = fake_sleep,
    };
    return adapter;
}

static upnp_mapping_entry expected_mapping(void) {
    upnp_mapping_entry expected = {
        .internal_client = "192.168.1.42",
        .internal_port = 8443,
        .description = "OrbitChat:livekit-signaling-tls",
        .enabled = true,
        .lease_seconds = 900,
    };
    return expected;
}

static fake_gateway owned_gateway(void) {
    fake_gateway gateway = {0};
    gateway.mapping = expected_mapping();
    gateway.mapping.lease_seconds = 300;
    gateway.present = true;
    return gateway;
}

static void test_input_validation(void) {
    uint16_t port = 0;

    CHECK(!network_parse_port("0", &port));
    CHECK(!network_parse_port("65536", &port));
    CHECK(!network_parse_port("-1", &port));
    CHECK(!network_parse_port("443/tcp", &port));
    CHECK(network_parse_port("65535", &port));
    CHECK(port == 65535);
    CHECK(!network_protocol_is_valid("sctp"));
    CHECK(network_protocol_is_valid("TCP"));
    CHECK(!network_port_is_allowed(5432));
    CHECK(!network_port_is_allowed(9001));
    CHECK(network_port_is_allowed(8443));
}

static void test_delete_verifies_immediate_absence(void) {
    fake_gateway gateway = owned_gateway();
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();

    CHECK(upnp_mapping_delete_owned(&adapter, 8443, "TCP", &expected) ==
          UPNP_MAPPING_SUCCESS);
    CHECK(gateway.delete_calls == 1);
    CHECK(gateway.query_calls == 2);
    CHECK(gateway.sleep_calls == 0);
}

static void test_delete_retries_until_delayed_absence(void) {
    fake_gateway gateway = owned_gateway();
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    gateway.delayed_delete_polls = 2;

    CHECK(upnp_mapping_delete_owned(&adapter, 8443, "TCP", &expected) ==
          UPNP_MAPPING_SUCCESS);
    CHECK(gateway.query_calls == 4);
    CHECK(gateway.sleep_calls == 2);
    CHECK(gateway.slept_milliseconds == 2 * ORBITCHAT_UPNP_VERIFY_DELAY_MS);
}

static void test_delete_fails_after_bounded_persistent_presence(void) {
    fake_gateway gateway = owned_gateway();
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    gateway.deletion_persists = true;

    CHECK(upnp_mapping_delete_owned(&adapter, 8443, "TCP", &expected) ==
          UPNP_MAPPING_DELETE_VERIFY_FAILED);
    CHECK(gateway.query_calls == 1 + ORBITCHAT_UPNP_VERIFY_ATTEMPTS);
    CHECK(gateway.sleep_calls == ORBITCHAT_UPNP_VERIFY_ATTEMPTS - 1);
    CHECK(gateway.slept_milliseconds ==
          (ORBITCHAT_UPNP_VERIFY_ATTEMPTS - 1) * ORBITCHAT_UPNP_VERIFY_DELAY_MS);
}

static void test_create_verification_rejects_mismatched_target(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    gateway.create_mismatch = true;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) ==
          UPNP_MAPPING_CREATE_VERIFY_FAILED);
    CHECK(gateway.delete_calls == 0);
    CHECK(gateway.present);
}

static void test_create_verification_removes_an_infinite_owned_mapping(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    gateway.force_returned_lease = true;
    gateway.returned_lease_seconds = 0;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) ==
          UPNP_MAPPING_CREATE_VERIFY_FAILED);
    CHECK(gateway.add_calls == 1);
    CHECK(gateway.delete_calls == 1);
    CHECK(gateway.present == false);
}

static void test_create_verification_waits_for_delayed_mapping(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    gateway.delayed_create_polls = 3;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) == UPNP_MAPPING_SUCCESS);
    CHECK(granted_lease == 900);
    CHECK(gateway.query_calls == 4);
    CHECK(gateway.sleep_calls == 2);
    CHECK(gateway.present);
}

static void test_create_verification_rejects_missing_mapping(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    gateway.create_missing = true;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) ==
          UPNP_MAPPING_CREATE_VERIFY_FAILED);
    CHECK(gateway.add_calls == 1);
    CHECK(gateway.query_calls == 1 + ORBITCHAT_UPNP_VERIFY_ATTEMPTS);
    CHECK(gateway.present == false);
}

static void test_create_verification_rejects_an_overlong_lease(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    gateway.force_returned_lease = true;
    gateway.returned_lease_seconds = 901;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) ==
          UPNP_MAPPING_CREATE_VERIFY_FAILED);
    CHECK(gateway.delete_calls == 1);
    CHECK(gateway.present == false);
}

static void test_inspect_reports_an_absent_mapping_without_mutation(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    upnp_mapping_entry actual = {0};

    CHECK(upnp_mapping_inspect(&adapter, 8443, "TCP", &expected, 900,
                               &actual) == UPNP_MAPPING_ABSENT);
    CHECK(gateway.delete_calls == 0);
    CHECK(gateway.add_calls == 0);
}

static void test_malformed_gateway_query_fails_without_mutation(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    gateway.query_fails = true;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) ==
          UPNP_MAPPING_QUERY_FAILED);
    CHECK(gateway.add_calls == 0);
    CHECK(gateway.delete_calls == 0);
}

static void test_forbidden_internal_port_is_rejected_before_query(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    expected.internal_port = 5432;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) ==
          UPNP_MAPPING_INVALID_ARGUMENT);
    CHECK(gateway.query_calls == 0);
}

static void test_owned_mapping_is_renewed_without_duplicate(void) {
    fake_gateway gateway = owned_gateway();
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) == UPNP_MAPPING_SUCCESS);
    CHECK(reused);
    CHECK(granted_lease == 900);
    CHECK(gateway.delete_calls == 1);
    CHECK(gateway.add_calls == 1);
    CHECK(gateway.present);
    CHECK(upnp_mapping_matches_owner(&gateway.mapping, &expected));
}

static void test_foreign_mapping_conflict_is_left_untouched(void) {
    fake_gateway gateway = owned_gateway();
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    (void)snprintf(gateway.mapping.internal_client,
                   sizeof(gateway.mapping.internal_client), "%s", "192.168.1.99");

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) == UPNP_MAPPING_CONFLICT);
    CHECK(gateway.delete_calls == 0);
    CHECK(gateway.add_calls == 0);
    CHECK(gateway.present);
    CHECK(strcmp(gateway.mapping.internal_client, "192.168.1.99") == 0);
}

static void test_foreign_mapping_is_never_deleted_during_release(void) {
    fake_gateway gateway = owned_gateway();
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    (void)snprintf(gateway.mapping.internal_client,
                   sizeof(gateway.mapping.internal_client), "%s", "192.168.1.99");

    CHECK(upnp_mapping_delete_owned(&adapter, 8443, "TCP", &expected) ==
          UPNP_MAPPING_CONFLICT);
    CHECK(gateway.delete_calls == 0);
    CHECK(gateway.present);
    CHECK(strcmp(gateway.mapping.internal_client, "192.168.1.99") == 0);
}

static void test_misallocated_mapping_is_deleted_only_if_exactly_owned(void) {
    fake_gateway gateway = {0};
    upnp_mapping_adapter adapter = adapter_for(&gateway);
    upnp_mapping_entry expected = expected_mapping();
    uint32_t granted_lease = 0;
    bool reused = false;
    gateway.allocated_external_port = 8444;

    CHECK(upnp_mapping_ensure(&adapter, 8443, "TCP", &expected, 900,
                              &reused, &granted_lease) ==
          UPNP_MAPPING_CREATE_VERIFY_FAILED);
    CHECK(gateway.delete_calls == 1);
    CHECK(gateway.present == false);
}

int main(void) {
    test_input_validation();
    test_delete_verifies_immediate_absence();
    test_delete_retries_until_delayed_absence();
    test_delete_fails_after_bounded_persistent_presence();
    test_create_verification_rejects_mismatched_target();
    test_create_verification_waits_for_delayed_mapping();
    test_create_verification_rejects_missing_mapping();
    test_create_verification_rejects_an_overlong_lease();
    test_create_verification_removes_an_infinite_owned_mapping();
    test_inspect_reports_an_absent_mapping_without_mutation();
    test_malformed_gateway_query_fails_without_mutation();
    test_forbidden_internal_port_is_rejected_before_query();
    test_owned_mapping_is_renewed_without_duplicate();
    test_foreign_mapping_is_never_deleted_during_release();
    test_foreign_mapping_conflict_is_left_untouched();
    test_misallocated_mapping_is_deleted_only_if_exactly_owned();

    if (test_failures != 0) {
        fprintf(stderr, "%u native helper test(s) failed\n", test_failures);
        return 1;
    }
    puts("native helper tests passed");
    return 0;
}
