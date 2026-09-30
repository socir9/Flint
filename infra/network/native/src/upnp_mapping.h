#ifndef ORBITCHAT_UPNP_MAPPING_H
#define ORBITCHAT_UPNP_MAPPING_H

#include <stdbool.h>
#include <stdint.h>

#define ORBITCHAT_UPNP_VERIFY_ATTEMPTS 5U
#define ORBITCHAT_UPNP_VERIFY_DELAY_MS 100U
#define ORBITCHAT_UPNP_INTERNAL_CLIENT_SIZE 40U
#define ORBITCHAT_UPNP_DESCRIPTION_SIZE 80U

typedef struct {
    char internal_client[ORBITCHAT_UPNP_INTERNAL_CLIENT_SIZE];
    uint16_t internal_port;
    char description[ORBITCHAT_UPNP_DESCRIPTION_SIZE];
    bool enabled;
    uint32_t lease_seconds;
} upnp_mapping_entry;

typedef enum {
    UPNP_QUERY_ERROR = -1,
    UPNP_QUERY_ABSENT = 0,
    UPNP_MAPPING_PRESENT = 1
} upnp_query_result;

typedef struct {
    void *context;
    upnp_query_result (*query)(void *context, uint16_t external_port,
                               const char *protocol, upnp_mapping_entry *entry);
    int (*add_any)(void *context, uint16_t external_port, const char *protocol,
                   const upnp_mapping_entry *expected, uint32_t lease_seconds,
                   uint16_t *allocated_external_port);
    int (*delete_mapping)(void *context, uint16_t external_port,
                          const char *protocol);
    void (*sleep_ms)(void *context, uint32_t milliseconds);
} upnp_mapping_adapter;

typedef enum {
    UPNP_MAPPING_SUCCESS,
    UPNP_MAPPING_ABSENT,
    UPNP_MAPPING_CONFLICT,
    UPNP_MAPPING_QUERY_FAILED,
    UPNP_MAPPING_DELETE_FAILED,
    UPNP_MAPPING_DELETE_VERIFY_FAILED,
    UPNP_MAPPING_ADD_FAILED,
    UPNP_MAPPING_CREATE_VERIFY_FAILED,
    UPNP_MAPPING_INVALID_ARGUMENT
} upnp_mapping_result;

bool upnp_mapping_matches_owner(const upnp_mapping_entry *actual,
                                const upnp_mapping_entry *expected);
upnp_mapping_result upnp_mapping_ensure(
    const upnp_mapping_adapter *adapter, uint16_t external_port,
    const char *protocol, const upnp_mapping_entry *expected,
    uint32_t requested_lease_seconds, bool *reused, uint32_t *granted_lease_seconds);
upnp_mapping_result upnp_mapping_delete_owned(
    const upnp_mapping_adapter *adapter, uint16_t external_port,
    const char *protocol, const upnp_mapping_entry *expected);
upnp_mapping_result upnp_mapping_inspect(
    const upnp_mapping_adapter *adapter, uint16_t external_port,
    const char *protocol, const upnp_mapping_entry *expected,
    uint32_t maximum_lease_seconds, upnp_mapping_entry *actual);

#endif
