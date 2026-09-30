#include "upnp_mapping.h"

#include "network_validation.h"

#include <arpa/inet.h>
#include <string.h>

static bool adapter_is_valid(const upnp_mapping_adapter *adapter) {
    return adapter != NULL && adapter->query != NULL &&
           adapter->add_any != NULL && adapter->delete_mapping != NULL &&
           adapter->sleep_ms != NULL;
}

static bool mapping_arguments_are_valid(uint16_t external_port,
                                        const char *protocol,
                                        const upnp_mapping_entry *expected) {
    struct in_addr internal_address;

    return external_port != 0 && network_port_is_allowed(external_port) &&
           network_protocol_is_valid(protocol) && expected != NULL &&
           expected->internal_port != 0 &&
              network_port_is_allowed(expected->internal_port) &&
              expected->enabled &&
              inet_pton(AF_INET, expected->internal_client, &internal_address) == 1 &&
           expected->internal_client[0] != '\0' &&
              strncmp(expected->description, "OrbitChat:", 10) == 0 &&
              expected->description[10] != '\0';
}

bool upnp_mapping_matches_owner(const upnp_mapping_entry *actual,
                                const upnp_mapping_entry *expected) {
    return actual != NULL && expected != NULL && actual->enabled &&
           strcmp(actual->internal_client, expected->internal_client) == 0 &&
           actual->internal_port == expected->internal_port &&
           strcmp(actual->description, expected->description) == 0;
}

static upnp_mapping_result verify_absent(const upnp_mapping_adapter *adapter,
                                         uint16_t external_port,
                                         const char *protocol) {
    unsigned int attempt;

    for (attempt = 0; attempt < ORBITCHAT_UPNP_VERIFY_ATTEMPTS; ++attempt) {
        upnp_mapping_entry actual = {0};
        upnp_query_result query_result = adapter->query(
            adapter->context, external_port, protocol, &actual);
        if (query_result == UPNP_QUERY_ERROR) {
            return UPNP_MAPPING_QUERY_FAILED;
        }
        if (query_result == UPNP_QUERY_ABSENT) {
            return UPNP_MAPPING_SUCCESS;
        }
        if (attempt + 1U < ORBITCHAT_UPNP_VERIFY_ATTEMPTS) {
            adapter->sleep_ms(adapter->context, ORBITCHAT_UPNP_VERIFY_DELAY_MS);
        }
    }
    return UPNP_MAPPING_DELETE_VERIFY_FAILED;
}

upnp_mapping_result upnp_mapping_inspect(
    const upnp_mapping_adapter *adapter, uint16_t external_port,
    const char *protocol, const upnp_mapping_entry *expected,
    uint32_t maximum_lease_seconds, upnp_mapping_entry *actual) {
    upnp_query_result query_result;

    if (!adapter_is_valid(adapter) ||
        !mapping_arguments_are_valid(external_port, protocol, expected) ||
        maximum_lease_seconds == 0 || actual == NULL) {
        return UPNP_MAPPING_INVALID_ARGUMENT;
    }
    memset(actual, 0, sizeof(*actual));
    query_result = adapter->query(adapter->context, external_port, protocol, actual);
    if (query_result == UPNP_QUERY_ERROR) {
        return UPNP_MAPPING_QUERY_FAILED;
    }
    if (query_result == UPNP_QUERY_ABSENT) {
        return UPNP_MAPPING_ABSENT;
    }
    if (!upnp_mapping_matches_owner(actual, expected) ||
        actual->lease_seconds == 0 ||
        actual->lease_seconds > maximum_lease_seconds) {
        return UPNP_MAPPING_CREATE_VERIFY_FAILED;
    }
    return UPNP_MAPPING_SUCCESS;
}

static void cleanup_unrequested_mapping(const upnp_mapping_adapter *adapter,
                                        uint16_t external_port,
                                        const char *protocol,
                                        const upnp_mapping_entry *expected) {
    upnp_mapping_entry actual = {0};

    if (external_port == 0 ||
        adapter->query(adapter->context, external_port, protocol, &actual) !=
            UPNP_MAPPING_PRESENT ||
        !upnp_mapping_matches_owner(&actual, expected)) {
        return;
    }
    if (adapter->delete_mapping(adapter->context, external_port, protocol) == 0) {
        (void)verify_absent(adapter, external_port, protocol);
    }
}

upnp_mapping_result upnp_mapping_ensure(
    const upnp_mapping_adapter *adapter, uint16_t external_port,
    const char *protocol, const upnp_mapping_entry *expected,
    uint32_t requested_lease_seconds, bool *reused,
    uint32_t *granted_lease_seconds) {
    upnp_mapping_entry actual = {0};
    upnp_query_result query_result;
    uint16_t allocated_external_port = 0;
    upnp_mapping_result result;
    unsigned int attempt;

    if (!adapter_is_valid(adapter) ||
        !mapping_arguments_are_valid(external_port, protocol, expected) ||
        requested_lease_seconds < 120 || requested_lease_seconds > 86400 ||
        reused == NULL || granted_lease_seconds == NULL) {
        return UPNP_MAPPING_INVALID_ARGUMENT;
    }
    *reused = false;
    *granted_lease_seconds = 0;

    query_result = adapter->query(adapter->context, external_port, protocol, &actual);
    if (query_result == UPNP_QUERY_ERROR) {
        return UPNP_MAPPING_QUERY_FAILED;
    }
    if (query_result == UPNP_MAPPING_PRESENT) {
        if (!upnp_mapping_matches_owner(&actual, expected)) {
            return UPNP_MAPPING_CONFLICT;
        }
        if (adapter->delete_mapping(adapter->context, external_port, protocol) != 0) {
            return UPNP_MAPPING_DELETE_FAILED;
        }
        result = verify_absent(adapter, external_port, protocol);
        if (result != UPNP_MAPPING_SUCCESS) {
            return result;
        }
        *reused = true;
    }

    {
        int add_result = adapter->add_any(adapter->context, external_port, protocol,
                                          expected, requested_lease_seconds,
                                          &allocated_external_port);
        if (add_result == 1) {
            return UPNP_MAPPING_CONFLICT;
        }
        if (add_result != 0) {
            return UPNP_MAPPING_ADD_FAILED;
        }
    }
    if (allocated_external_port != external_port) {
        cleanup_unrequested_mapping(adapter, allocated_external_port, protocol,
                                    expected);
        return UPNP_MAPPING_CREATE_VERIFY_FAILED;
    }

    for (attempt = 0; attempt < ORBITCHAT_UPNP_VERIFY_ATTEMPTS; ++attempt) {
        query_result = adapter->query(adapter->context, external_port, protocol, &actual);
        if (query_result == UPNP_QUERY_ERROR) {
            return UPNP_MAPPING_QUERY_FAILED;
        }
        if (query_result == UPNP_MAPPING_PRESENT) {
            if (!upnp_mapping_matches_owner(&actual, expected)) {
                return UPNP_MAPPING_CREATE_VERIFY_FAILED;
            }
            if (actual.lease_seconds == 0 ||
                actual.lease_seconds > requested_lease_seconds) {
                if (adapter->delete_mapping(adapter->context, external_port,
                                            protocol) == 0) {
                    (void)verify_absent(adapter, external_port, protocol);
                }
                return UPNP_MAPPING_CREATE_VERIFY_FAILED;
            }
            *granted_lease_seconds = actual.lease_seconds;
            return UPNP_MAPPING_SUCCESS;
        }
        if (attempt + 1U < ORBITCHAT_UPNP_VERIFY_ATTEMPTS) {
            adapter->sleep_ms(adapter->context, ORBITCHAT_UPNP_VERIFY_DELAY_MS);
        }
    }
    return UPNP_MAPPING_CREATE_VERIFY_FAILED;
}

upnp_mapping_result upnp_mapping_delete_owned(
    const upnp_mapping_adapter *adapter, uint16_t external_port,
    const char *protocol, const upnp_mapping_entry *expected) {
    upnp_mapping_entry actual = {0};
    upnp_query_result query_result;

    if (!adapter_is_valid(adapter) ||
        !mapping_arguments_are_valid(external_port, protocol, expected)) {
        return UPNP_MAPPING_INVALID_ARGUMENT;
    }
    query_result = adapter->query(adapter->context, external_port, protocol, &actual);
    if (query_result == UPNP_QUERY_ERROR) {
        return UPNP_MAPPING_QUERY_FAILED;
    }
    if (query_result == UPNP_QUERY_ABSENT) {
        return UPNP_MAPPING_ABSENT;
    }
    if (!upnp_mapping_matches_owner(&actual, expected)) {
        return UPNP_MAPPING_CONFLICT;
    }
    if (adapter->delete_mapping(adapter->context, external_port, protocol) != 0) {
        return UPNP_MAPPING_DELETE_FAILED;
    }
    return verify_absent(adapter, external_port, protocol);
}
