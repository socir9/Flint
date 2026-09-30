#define _POSIX_C_SOURCE 200809L

#include <arpa/inet.h>
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include <miniupnpc.h>
#include <upnpcommands.h>
#include <upnpdev.h>

#include "network_validation.h"
#include "upnp_mapping.h"

#define DISCOVERY_TIMEOUT_MS 2000
#define OWNER_PREFIX "OrbitChat:"
#define BUFFER_SIZE 128

typedef struct {
    struct UPNPUrls urls;
    struct IGDdatas data;
    char gateway_address[40];
    char lan_address[40];
    char wan_address[40];
    struct UPNPDev *devices;
} igd_context;

static void fail(const char *code, int exit_code) {
    fprintf(stderr, "%s\n", code);
    exit(exit_code);
}

static unsigned long parse_number(const char *text, unsigned long minimum,
                                  unsigned long maximum, const char *error_code) {
    char *end = NULL;
    unsigned long value;
    if (text == NULL || *text == '\0' || *text == '-') {
        fail(error_code, 2);
    }
    value = strtoul(text, &end, 10);
    if (end == text || *end != '\0' || value < minimum || value > maximum) {
        fail(error_code, 2);
    }
    return value;
}

static bool url_host_matches(const char *url, const char *expected_host) {
    const char *authority;
    const char *authority_end;
    const char *port_separator;
    char host[INET_ADDRSTRLEN];
    size_t host_length;
    struct in_addr actual;
    struct in_addr expected;

    if (url == NULL || strncmp(url, "http://", 7) != 0 ||
        inet_pton(AF_INET, expected_host, &expected) != 1) {
        return false;
    }
    authority = url + 7;
    authority_end = strpbrk(authority, "/?#");
    if (authority_end == NULL) {
        authority_end = authority + strlen(authority);
    }
    if (authority == authority_end || memchr(authority, '@', (size_t)(authority_end - authority)) != NULL) {
        return false;
    }

    port_separator = memchr(authority, ':', (size_t)(authority_end - authority));
    host_length = port_separator == NULL ? (size_t)(authority_end - authority)
                                         : (size_t)(port_separator - authority);
    if (host_length == 0 || host_length >= sizeof(host)) {
        return false;
    }
    memcpy(host, authority, host_length);
    host[host_length] = '\0';
    if (inet_pton(AF_INET, host, &actual) != 1) {
        return false;
    }
    if (port_separator != NULL) {
        char *end = NULL;
        unsigned long port = strtoul(port_separator + 1, &end, 10);
        if (end != authority_end || port == 0 || port > 65535) {
            return false;
        }
    }
    return actual.s_addr == expected.s_addr;
}

static int open_igd(igd_context *context, const char *gateway,
                    const char *expected_lan_address) {
    struct UPNPDev *device;
    struct UPNPDev *selected = NULL;
    int error = 0;
    int result;

    memset(context, 0, sizeof(*context));
    (void)snprintf(context->gateway_address, sizeof(context->gateway_address),
                   "%s", gateway);
    context->devices = upnpDiscover(DISCOVERY_TIMEOUT_MS, NULL, NULL,
                                    UPNP_LOCAL_PORT_ANY, 0, 2, &error);
    if (context->devices == NULL) {
        return error == 0 ? UPNPDISCOVER_UNKNOWN_ERROR : error;
    }
    for (device = context->devices; device != NULL; device = device->pNext) {
        if (!url_host_matches(device->descURL, gateway)) {
            continue;
        }
        if (selected != NULL) {
            return UPNP_UNKNOWN_DEVICE;
        }
        selected = device;
    }
    if (selected == NULL) {
        return UPNP_NO_IGD;
    }

    result = UPNP_GetIGDFromUrl(selected->descURL, &context->urls,
                                &context->data, context->lan_address,
                                (int)sizeof(context->lan_address));
    if (result != 1) {
        return UPNP_NO_IGD;
    }
    if (strcmp(context->lan_address, expected_lan_address) != 0 ||
        !url_host_matches(context->urls.controlURL, gateway) ||
        strcmp(context->data.first.servicetype,
               "urn:schemas-upnp-org:service:WANIPConnection:2") != 0) {
        return UPNP_UNKNOWN_DEVICE;
    }
    if (UPNP_GetExternalIPAddress(context->urls.controlURL,
                                  context->data.first.servicetype,
                                  context->wan_address) != UPNPCOMMAND_SUCCESS) {
        return UPNPCOMMAND_UNKNOWN_ERROR;
    }
    return UPNPCOMMAND_SUCCESS;
}

static void close_igd(igd_context *context) {
    FreeUPNPUrls(&context->urls);
    freeUPNPDevlist(context->devices);
}

static bool parse_uint32(const char *text, uint32_t *value) {
    uint32_t parsed = 0;
    const unsigned char *character;

    if (text == NULL || *text == '\0' || value == NULL) {
        return false;
    }
    for (character = (const unsigned char *)text; *character != '\0'; ++character) {
        uint32_t digit;
        if (*character < '0' || *character > '9') {
            return false;
        }
        digit = (uint32_t)(*character - '0');
        if (parsed > (UINT32_MAX - digit) / 10U) {
            return false;
        }
        parsed = parsed * 10U + digit;
    }
    *value = parsed;
    return true;
}

static upnp_query_result adapter_query(void *opaque, uint16_t external_port,
                                       const char *protocol,
                                       upnp_mapping_entry *entry) {
    igd_context *context = opaque;
    char external[6];
    char internal_client[BUFFER_SIZE] = {0};
    char internal_port[BUFFER_SIZE] = {0};
    char description[BUFFER_SIZE] = {0};
    char enabled[BUFFER_SIZE] = {0};
    char lease_duration[BUFFER_SIZE] = {0};
    size_t internal_client_length;
    size_t internal_port_length;
    size_t description_length;
    size_t enabled_length;
    size_t lease_duration_length;
    uint16_t parsed_internal_port;
    uint32_t parsed_lease;
    int result;

    snprintf(external, sizeof(external), "%u", (unsigned int)external_port);
    result = UPNP_GetSpecificPortMappingEntry(
        context->urls.controlURL, context->data.first.servicetype,
        external, protocol, "", internal_client, internal_port, description,
        enabled, lease_duration);
    if (result == 714) {
        return UPNP_QUERY_ABSENT;
    }
    if (result != UPNPCOMMAND_SUCCESS) {
        return UPNP_QUERY_ERROR;
    }
    internal_client_length = strnlen(internal_client, sizeof(internal_client));
    internal_port_length = strnlen(internal_port, sizeof(internal_port));
    description_length = strnlen(description, sizeof(description));
    enabled_length = strnlen(enabled, sizeof(enabled));
    lease_duration_length = strnlen(lease_duration, sizeof(lease_duration));
    if (internal_client_length == sizeof(internal_client) ||
        internal_port_length == sizeof(internal_port) ||
        description_length == sizeof(description) ||
        enabled_length == sizeof(enabled) ||
        lease_duration_length == sizeof(lease_duration) ||
        internal_client_length >= sizeof(entry->internal_client) ||
        description_length >= sizeof(entry->description) ||
        (strcmp(enabled, "0") != 0 && strcmp(enabled, "1") != 0) ||
        !network_parse_port(internal_port, &parsed_internal_port) ||
        !parse_uint32(lease_duration, &parsed_lease)) {
        return UPNP_QUERY_ERROR;
    }
    memcpy(entry->internal_client, internal_client, internal_client_length + 1);
    memcpy(entry->description, description, description_length + 1);
    entry->internal_port = parsed_internal_port;
    entry->enabled = strcmp(enabled, "1") == 0;
    entry->lease_seconds = parsed_lease;
    return UPNP_MAPPING_PRESENT;
}

static int adapter_add_any(void *opaque, uint16_t external_port,
                           const char *protocol,
                           const upnp_mapping_entry *expected,
                           uint32_t lease_seconds,
                           uint16_t *allocated_external_port) {
    igd_context *context = opaque;
    char external[6];
    char internal[6];
    char lease[12];
    char reserved[6] = {0};
    int result;

    snprintf(external, sizeof(external), "%u", (unsigned int)external_port);
    snprintf(internal, sizeof(internal), "%u", (unsigned int)expected->internal_port);
    snprintf(lease, sizeof(lease), "%u", (unsigned int)lease_seconds);
    result = UPNP_AddAnyPortMapping(
        context->urls.controlURL, context->data.first.servicetype, external,
        internal, expected->internal_client, expected->description, protocol,
        "", lease, reserved);
    if (result == 718 || result == 729) {
        return 1;
    }
    if (result != UPNPCOMMAND_SUCCESS ||
        !network_parse_port(reserved, allocated_external_port)) {
        return -1;
    }
    return 0;
}

static int adapter_delete(void *opaque, uint16_t external_port,
                          const char *protocol) {
    igd_context *context = opaque;
    char external[6];
    int result;

    snprintf(external, sizeof(external), "%u", (unsigned int)external_port);
    result = UPNP_DeletePortMapping(context->urls.controlURL,
                                    context->data.first.servicetype,
                                    external, protocol, "");
    return result == UPNPCOMMAND_SUCCESS || result == 714 ? 0 : -1;
}

static void adapter_sleep(void *opaque, uint32_t milliseconds) {
    struct timespec remaining = {
        .tv_sec = (time_t)(milliseconds / 1000U),
        .tv_nsec = (long)(milliseconds % 1000U) * 1000000L,
    };
    (void)opaque;
    while (nanosleep(&remaining, &remaining) != 0 && errno == EINTR) {
    }
}

static upnp_mapping_adapter mapping_adapter(igd_context *context) {
    upnp_mapping_adapter adapter = {
        .context = context,
        .query = adapter_query,
        .add_any = adapter_add_any,
        .delete_mapping = adapter_delete,
        .sleep_ms = adapter_sleep,
    };
    return adapter;
}

static upnp_mapping_entry expected_mapping(const char *internal_client,
                                          uint16_t internal_port,
                                          const char *description) {
    upnp_mapping_entry expected = {0};
    (void)snprintf(expected.internal_client, sizeof(expected.internal_client),
                   "%s", internal_client);
    (void)snprintf(expected.description, sizeof(expected.description), "%s",
                   description);
    expected.internal_port = internal_port;
    expected.enabled = true;
    return expected;
}

static void fail_mapping_result(upnp_mapping_result result) {
    const char *error_code = "UPNP_MAPPING_FAILED";
    int exit_code = 6;

    switch (result) {
    case UPNP_MAPPING_CONFLICT:
        error_code = "PORT_CONFLICT";
        exit_code = 5;
        break;
    case UPNP_MAPPING_QUERY_FAILED:
        error_code = "UPNP_QUERY_FAILED";
        exit_code = 3;
        break;
    case UPNP_MAPPING_DELETE_FAILED:
        error_code = "UPNP_DELETE_FAILED";
        break;
    case UPNP_MAPPING_DELETE_VERIFY_FAILED:
        error_code = "UPNP_DELETE_VERIFY_FAILED";
        break;
    case UPNP_MAPPING_ADD_FAILED:
        error_code = "UPNP_ADD_ANY_FAILED";
        break;
    case UPNP_MAPPING_CREATE_VERIFY_FAILED:
        error_code = "UPNP_CREATE_VERIFY_FAILED";
        break;
    case UPNP_MAPPING_INVALID_ARGUMENT:
        error_code = "INVALID_MAPPING_ARGUMENT";
        exit_code = 2;
        break;
    case UPNP_MAPPING_SUCCESS:
    case UPNP_MAPPING_ABSENT:
        break;
    }
    fail(error_code, exit_code);
}

static void map_port(igd_context *context, uint16_t external_port,
                     const char *protocol, const char *internal_client,
                     uint16_t internal_port, uint32_t lease_seconds,
                     const char *description) {
    upnp_mapping_adapter adapter = mapping_adapter(context);
    upnp_mapping_entry expected = expected_mapping(internal_client, internal_port,
                                                   description);
    uint32_t granted_lease_seconds = 0;
    bool reused = false;
    upnp_mapping_result result = upnp_mapping_ensure(
        &adapter, external_port, protocol, &expected, lease_seconds, &reused,
        &granted_lease_seconds);

    if (result != UPNP_MAPPING_SUCCESS) {
        fail_mapping_result(result);
    }
    printf("{\"status\":\"mapped\",\"reused\":%s,\"gateway\":\"%s\","
           "\"external_ipv4\":\"%s\",\"external_port\":%u,"
           "\"lease_seconds\":%u,\"protocol\":\"upnp-igd2\"}\n",
           reused ? "true" : "false", context->gateway_address,
           context->wan_address, (unsigned int)external_port,
           (unsigned int)granted_lease_seconds);
}

static void inspect_mapping(igd_context *context, uint16_t external_port,
                            const char *protocol, const char *internal_client,
                            uint16_t internal_port, const char *description,
                            uint32_t maximum_lease_seconds) {
    upnp_mapping_adapter adapter = mapping_adapter(context);
    upnp_mapping_entry expected = expected_mapping(internal_client, internal_port,
                                                   description);
    upnp_mapping_entry actual = {0};
    upnp_mapping_result result = upnp_mapping_inspect(
        &adapter, external_port, protocol, &expected, maximum_lease_seconds,
        &actual);

    if (result == UPNP_MAPPING_ABSENT) {
        puts("{\"status\":\"absent\"}");
        return;
    }
    if (result == UPNP_MAPPING_CREATE_VERIFY_FAILED) {
        fail("UPNP_INSPECT_VERIFY_FAILED", 6);
    }
    if (result != UPNP_MAPPING_SUCCESS) {
        fail_mapping_result(result);
    }
        printf("{\"status\":\"inspected\",\"gateway\":\"%s\","
           "\"external_ipv4\":\"%s\",\"external_port\":%u,"
            "\"protocol\":\"upnp-igd2\",\"transport\":\"%s\","
            "\"internal_client\":\"%s\","
           "\"internal_port\":%u,\"description\":\"%s\","
           "\"enabled\":true,\"lease_seconds\":%u}\n",
            context->gateway_address, context->wan_address,
            (unsigned int)external_port, protocol, actual.internal_client,
           (unsigned int)actual.internal_port, actual.description,
           (unsigned int)actual.lease_seconds);
}

static void delete_mapping(igd_context *context, uint16_t external_port,
                           const char *protocol, const char *internal_client,
                           uint16_t internal_port, const char *description) {
    upnp_mapping_adapter adapter = mapping_adapter(context);
    upnp_mapping_entry expected = expected_mapping(internal_client, internal_port,
                                                   description);
    upnp_mapping_result result = upnp_mapping_delete_owned(
        &adapter, external_port, protocol, &expected);

    if (result == UPNP_MAPPING_ABSENT) {
        puts("{\"status\":\"absent\"}");
        return;
    }
    if (result != UPNP_MAPPING_SUCCESS) {
        fail_mapping_result(result);
    }
    puts("{\"status\":\"deleted\"}");
}

static void print_help(void) {
    puts("usage:");
    puts("  orbitchat-upnpctl discover <gateway-ip> <internal-ip>");
    puts("  orbitchat-upnpctl map <gateway-ip> <internal-ip> <external-port> <protocol> <internal-port> <lease-seconds> <name>");
    puts("  orbitchat-upnpctl inspect <gateway-ip> <internal-ip> <external-port> <protocol> <internal-port> <lease-seconds> <name>");
    puts("  orbitchat-upnpctl delete <gateway-ip> <internal-ip> <external-port> <protocol> <internal-port> <name>");
}

int main(int argc, char **argv) {
    const char *operation;
    const char *gateway;
    const char *internal_client;
    const char *protocol = "TCP";
    const char *protocol_argument;
    const char *name;
    char expected_description[80];
    struct in_addr parsed_address;
    igd_context context;
    uint16_t external_port = 0;
    uint16_t internal_port = 0;
    uint32_t lease_seconds = 0;
    int result;

    if (argc < 2 || strcmp(argv[1], "--help") == 0) {
        print_help();
        return argc < 2 ? 2 : 0;
    }
    operation = argv[1];
    if (strcmp(operation, "discover") == 0) {
        if (argc != 4) {
            print_help();
            return 2;
        }
    } else if (strcmp(operation, "map") == 0) {
        if (argc != 9) {
            print_help();
            return 2;
        }
    } else if (strcmp(operation, "inspect") == 0) {
        if (argc != 9) {
            print_help();
            return 2;
        }
    } else if (strcmp(operation, "delete") == 0) {
        if (argc != 8) {
            print_help();
            return 2;
        }
    } else {
        fail("INVALID_OPERATION", 2);
    }

    gateway = argv[2];
    internal_client = argv[3];
    if (strcmp(operation, "discover") != 0) {
        protocol_argument = argv[5];
        if (!network_protocol_is_valid(protocol_argument)) {
            fail("INVALID_PROTOCOL", 2);
        }
        protocol = (strcmp(protocol_argument, "tcp") == 0 ||
                    strcmp(protocol_argument, "TCP") == 0)
                       ? "TCP"
                       : "UDP";
        if (!network_parse_port(argv[4], &external_port)) {
            fail("INVALID_EXTERNAL_PORT", 2);
        }
        if (!network_port_is_allowed(external_port)) {
            fail("FORBIDDEN_PORT", 2);
        }
        if (!network_parse_port(argv[6], &internal_port)) {
            fail("INVALID_INTERNAL_PORT", 2);
        }
        if (!network_port_is_allowed(internal_port)) {
            fail("FORBIDDEN_PORT", 2);
        }
        name = strcmp(operation, "map") == 0 ? argv[8]
             : strcmp(operation, "inspect") == 0 ? argv[8]
                                                   : argv[7];
        if (*name == '\0' || strlen(name) > 60) {
            fail("INVALID_MAPPING_NAME", 2);
        }
        if (strspn(name, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_") != strlen(name)) {
            fail("INVALID_MAPPING_NAME", 2);
        }
        if (strcmp(operation, "map") == 0) {
            lease_seconds = (uint32_t)parse_number(argv[7], 120, 86400,
                                                   "INVALID_LEASE");
        } else if (strcmp(operation, "inspect") == 0) {
            lease_seconds = (uint32_t)parse_number(argv[7], 120, 86400,
                                                   "INVALID_LEASE");
        }
        (void)snprintf(expected_description, sizeof(expected_description),
                       OWNER_PREFIX "%s", name);
    }
    if (inet_pton(AF_INET, gateway, &parsed_address) != 1 ||
        inet_pton(AF_INET, internal_client, &parsed_address) != 1) {
        fail("INVALID_GATEWAY_OR_INTERNAL_ADDRESS", 2);
    }
    result = open_igd(&context, gateway, internal_client);
    if (result != UPNPCOMMAND_SUCCESS) {
        if (context.devices != NULL || context.urls.controlURL != NULL) {
            close_igd(&context);
        }
        fail(result == UPNP_NO_IGD ? "NO_UPNP_IGD2_AT_DEFAULT_GATEWAY"
                                  : "UPNP_GATEWAY_VALIDATION_FAILED",
             3);
    }

    if (strcmp(operation, "discover") == 0) {
        printf("{\"status\":\"discovered\",\"gateway\":\"%s\",\"external_ipv4\":\"%s\","
               "\"protocol\":\"upnp-igd2\"}\n",
               context.gateway_address, context.wan_address);
    } else if (strcmp(operation, "map") == 0) {
        map_port(&context, external_port, protocol, internal_client,
             internal_port, lease_seconds, expected_description);
    } else if (strcmp(operation, "inspect") == 0) {
        inspect_mapping(&context, external_port, protocol, internal_client,
                        internal_port, expected_description, lease_seconds);
    } else {
        delete_mapping(&context, external_port, protocol, internal_client,
                       internal_port, expected_description);
    }

    close_igd(&context);
    return 0;
}
