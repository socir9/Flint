#include <arpa/inet.h>
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#include <pcpnatpmp.h>
#include "pcp_client_db.h"
#include "network_validation.h"

#define DISCOVERY_TIMEOUT_MS 500
#define PCP_ANNOUNCE_SIZE 24U
#define NATPMP_ADDRESS_REQUEST_SIZE 2U
#define NATPMP_ADDRESS_RESPONSE_SIZE 12U
#define PROBE_RESPONSE_SIZE 64U

typedef enum {
    PROBE_ERROR = -1,
    PROBE_NO_RESPONSE = 0,
    PROBE_RESPONSE = 1,
    PROBE_INVALID_RESPONSE = 2
} probe_result;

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

static unsigned short parse_port(const char *text, const char *error_code) {
    uint16_t port;

    if (!network_parse_port(text, &port)) {
        fail(error_code, 2);
    }
    if (!network_port_is_allowed(port)) {
        fail("FORBIDDEN_PORT", 2);
    }
    return (unsigned short)port;
}

static void parse_nonce(const char *text, uint32_t words[3]) {
    char chunk[9];
    int index;
    if (text == NULL || strlen(text) != 24) {
        fail("INVALID_NONCE", 2);
    }
    chunk[8] = '\0';
    for (index = 0; index < 3; ++index) {
        char *end = NULL;
        unsigned long value;
        memcpy(chunk, text + (index * 8), 8);
        value = strtoul(chunk, &end, 16);
        if (end != chunk + 8) {
            fail("INVALID_NONCE", 2);
        }
        words[index] = htonl((uint32_t)value);
    }
}

static void set_persistent_nonce(pcp_flow_t *flow, const uint32_t nonce[3]) {
    pcp_flow_t *child;
    for (child = flow; child != NULL; child = child->next_child) {
        if (pcp_db_rem_flow(child) != PCP_ERR_SUCCESS) {
            fail("PCP_FLOW_REINDEX_REMOVE_FAILED", 3);
        }
    }
    if (pcp_flow_set_nonce(flow, nonce) != 0) {
        fail("PCP_NONCE_SET_FAILED", 3);
    }
    for (child = flow; child != NULL; child = child->next_child) {
        if (pcp_db_add_flow(child) != PCP_ERR_SUCCESS) {
            fail("PCP_FLOW_REINDEX_ADD_FAILED", 3);
        }
    }
}

static struct in_addr parse_ipv4(const char *text, const char *error_code) {
    struct in_addr address;
    if (inet_pton(AF_INET, text, &address) != 1) {
        fail(error_code, 2);
    }
    return address;
}

static probe_result read_only_udp_probe(
    const char *gateway_text, const char *internal_text, const uint8_t *request,
    size_t request_length, uint8_t response[PROBE_RESPONSE_SIZE],
    size_t *response_length) {
    int socket_fd;
    struct sockaddr_in gateway_address = {0};
    struct sockaddr_in internal_address = {0};
    struct sockaddr_in sender_address = {0};
    struct timeval timeout = {.tv_sec = 0, .tv_usec = DISCOVERY_TIMEOUT_MS * 1000};
    socklen_t sender_length = sizeof(sender_address);
    ssize_t received;

    socket_fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (socket_fd < 0) {
        return PROBE_ERROR;
    }
    gateway_address.sin_family = AF_INET;
    gateway_address.sin_port = htons(5351);
    gateway_address.sin_addr = parse_ipv4(gateway_text, "INVALID_GATEWAY");
    internal_address.sin_family = AF_INET;
    internal_address.sin_port = 0;
    internal_address.sin_addr = parse_ipv4(internal_text, "INVALID_INTERNAL_ADDRESS");

    if (setsockopt(socket_fd, SOL_SOCKET, SO_RCVTIMEO, &timeout, sizeof(timeout)) != 0 ||
        bind(socket_fd, (struct sockaddr *)&internal_address, sizeof(internal_address)) != 0) {
        close(socket_fd);
        return PROBE_ERROR;
    }
    if (sendto(socket_fd, request, request_length, 0,
               (struct sockaddr *)&gateway_address, sizeof(gateway_address)) !=
        (ssize_t)request_length) {
        close(socket_fd);
        return PROBE_ERROR;
    }
    received = recvfrom(socket_fd, response, PROBE_RESPONSE_SIZE, MSG_TRUNC,
                        (struct sockaddr *)&sender_address, &sender_length);
    close(socket_fd);
    if (received < 0) {
        return (errno == EAGAIN || errno == EWOULDBLOCK) ? PROBE_NO_RESPONSE
                                                        : PROBE_ERROR;
    }
    if ((size_t)received > PROBE_RESPONSE_SIZE ||
        sender_address.sin_family != AF_INET ||
        sender_address.sin_addr.s_addr != gateway_address.sin_addr.s_addr ||
        sender_address.sin_port != gateway_address.sin_port) {
        return PROBE_INVALID_RESPONSE;
    }
    *response_length = (size_t)received;
    return PROBE_RESPONSE;
}

static const char *probe_status_for_error(probe_result result) {
    switch (result) {
    case PROBE_NO_RESPONSE:
        return "NO_RESPONSE";
    case PROBE_ERROR:
        return "LOCAL_ERROR";
    case PROBE_INVALID_RESPONSE:
        return "MALFORMED_RESPONSE";
    case PROBE_RESPONSE:
        break;
    }
    return "UNKNOWN";
}

static const char *probe_pcp(const char *gateway, const char *internal,
                             uint8_t response[PROBE_RESPONSE_SIZE],
                             size_t *response_length) {
    uint8_t request[PCP_ANNOUNCE_SIZE] = {0};
    struct in_addr internal_address;
    probe_result result;

    request[0] = 2;
    request[1] = 0;
    internal_address = parse_ipv4(internal, "INVALID_INTERNAL_ADDRESS");
    request[18] = 0xff;
    request[19] = 0xff;
    memcpy(&request[20], &internal_address.s_addr, sizeof(internal_address.s_addr));
    result = read_only_udp_probe(gateway, internal, request, sizeof(request),
                                 response, response_length);
    if (result != PROBE_RESPONSE) {
        return probe_status_for_error(result);
    }
    if (*response_length == 8 && response[0] == 0 &&
        response[1] == 128 && response[2] == 0 && response[3] == 1) {
        return "UNSUPPORTED";
    }
    if (*response_length != PCP_ANNOUNCE_SIZE || response[0] != 2 ||
        response[1] != 0x80 || response[2] != 0) {
        return "MALFORMED_RESPONSE";
    }
    if (response[3] == 0) {
        return "PASS";
    }
    if (response[3] == 1) {
        return "UNSUPPORTED";
    }
    return "REJECTED";
}

static const char *probe_natpmp(const char *gateway, const char *internal,
                                char external_ipv4[INET_ADDRSTRLEN]) {
    const uint8_t request[NATPMP_ADDRESS_REQUEST_SIZE] = {0, 0};
    uint8_t response[PROBE_RESPONSE_SIZE] = {0};
    size_t response_length = 0;
    struct in_addr external_address;
    probe_result result = read_only_udp_probe(
        gateway, internal, request, sizeof(request), response, &response_length);

    if (result != PROBE_RESPONSE) {
        return probe_status_for_error(result);
    }
    if (response_length != NATPMP_ADDRESS_RESPONSE_SIZE || response[0] != 0 ||
        response[1] != 128) {
        return "MALFORMED_RESPONSE";
    }
    if (response[2] != 0 || response[3] != 0) {
        return "REJECTED";
    }
    memcpy(&external_address.s_addr, &response[8], sizeof(external_address.s_addr));
    if (inet_ntop(AF_INET, &external_address, external_ipv4, INET_ADDRSTRLEN) == NULL) {
        return "MALFORMED_RESPONSE";
    }
    return "PASS";
}

static int discover_gateway(const char *gateway, const char *internal,
                            const char *preference) {
    uint8_t response[PROBE_RESPONSE_SIZE] = {0};
    size_t response_length = 0;
    char external_ipv4[INET_ADDRSTRLEN] = {0};
    const char *pcp_status = "NOT_PROBED_BY_CONFIGURATION";
    const char *natpmp_status = "NOT_PROBED_BY_CONFIGURATION";
    const char *selected = "none";

    (void)parse_ipv4(gateway, "INVALID_GATEWAY");
    (void)parse_ipv4(internal, "INVALID_INTERNAL_ADDRESS");
    if (strcmp(preference, "auto") != 0 && strcmp(preference, "pcp") != 0 &&
        strcmp(preference, "natpmp") != 0) {
        fail("INVALID_GATEWAY_PROTOCOL", 2);
    }

    if (strcmp(preference, "natpmp") == 0) {
        natpmp_status = probe_natpmp(gateway, internal, external_ipv4);
        if (strcmp(natpmp_status, "PASS") == 0) {
            selected = "natpmp";
        }
    } else {
        pcp_status = probe_pcp(gateway, internal, response, &response_length);
        if (strcmp(pcp_status, "PASS") == 0) {
            selected = "pcp";
            natpmp_status = "NOT_PROBED_PCP_SUCCEEDED";
        } else if (strcmp(pcp_status, "UNSUPPORTED") == 0 &&
                   strcmp(preference, "auto") == 0) {
            natpmp_status = probe_natpmp(gateway, internal, external_ipv4);
            if (strcmp(natpmp_status, "PASS") == 0) {
                selected = "natpmp";
            }
        } else {
            natpmp_status = "NOT_PROBED_PCP_NOT_UNSUPPORTED";
        }
    }

    if (external_ipv4[0] == '\0') {
        printf("{\"status\":\"capabilities\",\"gateway\":\"%s\","
               "\"internal_ipv4\":\"%s\",\"pcp\":\"%s\","
               "\"natpmp\":\"%s\",\"selected\":\"%s\","
               "\"external_ipv4\":null}\n",
               gateway, internal, pcp_status, natpmp_status, selected);
    } else {
        printf("{\"status\":\"capabilities\",\"gateway\":\"%s\","
               "\"internal_ipv4\":\"%s\",\"pcp\":\"%s\","
               "\"natpmp\":\"%s\",\"selected\":\"%s\","
               "\"external_ipv4\":\"%s\"}\n",
               gateway, internal, pcp_status, natpmp_status, selected, external_ipv4);
    }
    return 0;
}

static void print_ipv4(const struct in6_addr *address, char output[INET_ADDRSTRLEN]) {
    if (!IN6_IS_ADDR_V4MAPPED(address) ||
        inet_ntop(AF_INET, &address->s6_addr[12], output, INET_ADDRSTRLEN) == NULL) {
        fail("GATEWAY_DID_NOT_RETURN_IPV4_MAPPING", 6);
    }
}

static void run_flow(const char *operation, const char *gateway,
                     const char *protocol_text, unsigned short port,
                     unsigned int lease_seconds, const char *nonce_text,
                     const char *gateway_protocol, const char *external_ipv4,
                     unsigned short external_port, pcp_flow_info_t *result_info,
                     uint8_t *selected_version) {
    struct sockaddr_in gateway_address;
    struct sockaddr_in source_address;
    struct sockaddr_in external_address;
    uint32_t nonce[3];
    uint8_t requested_version;
    uint8_t ip_protocol;
    pcp_ctx_t *context;
    pcp_flow_t *flow;
    pcp_fstate_e flow_state;
    size_t result_count = 0;
    pcp_flow_info_t *results;
    pcp_server_t *server;

    memset(&gateway_address, 0, sizeof(gateway_address));
    gateway_address.sin_family = AF_INET;
    gateway_address.sin_port = htons(5351);
    gateway_address.sin_addr = parse_ipv4(gateway, "INVALID_GATEWAY");

    memset(&source_address, 0, sizeof(source_address));
    source_address.sin_family = AF_INET;
    source_address.sin_port = htons(port);
    source_address.sin_addr.s_addr = htonl(INADDR_ANY);

    if (strcmp(protocol_text, "tcp") == 0) {
        ip_protocol = IPPROTO_TCP;
    } else if (strcmp(protocol_text, "udp") == 0) {
        ip_protocol = IPPROTO_UDP;
    } else {
        fail("INVALID_PROTOCOL", 2);
    }
    if (strcmp(gateway_protocol, "natpmp") == 0) {
        requested_version = 0;
    } else if (strcmp(gateway_protocol, "auto") == 0 ||
               strcmp(gateway_protocol, "pcp") == 0) {
        requested_version = 2;
    } else {
        fail("INVALID_GATEWAY_PROTOCOL", 2);
    }

    parse_nonce(nonce_text, nonce);
    memset(&external_address, 0, sizeof(external_address));
    external_address.sin_family = AF_INET;
    if (strcmp(operation, "map") == 0) {
        external_address.sin_addr = parse_ipv4(external_ipv4, "INVALID_EXTERNAL_ADDRESS");
        external_address.sin_port = htons(external_port);
    }

    context = pcp_init(DISABLE_AUTODISCOVERY, NULL);
    if (context == NULL) {
        fail("PCP_CLIENT_INIT_FAILED", 3);
    }
    if (pcp_add_server(context, (struct sockaddr *)&gateway_address,
                       requested_version) < 0) {
        pcp_terminate(context, 0);
        fail("PCP_GATEWAY_INIT_FAILED", 3);
    }

    flow = pcp_new_flow(context, (struct sockaddr *)&source_address, NULL,
                        strcmp(operation, "map") == 0
                            ? (struct sockaddr *)&external_address
                            : NULL,
                        ip_protocol, lease_seconds, NULL);
    if (flow == NULL) {
        pcp_terminate(context, 0);
        fail("PCP_FLOW_INIT_FAILED", 3);
    }
    set_persistent_nonce(flow, nonce);
    if (strcmp(operation, "map") == 0) {
        pcp_flow_set_prefer_failure_opt(flow);
    }

    flow_state = pcp_wait(flow, 20000, 0);
    results = pcp_flow_get_info(flow, &result_count);
    if (flow_state != pcp_state_succeeded || results == NULL || result_count != 1 ||
        results[0].result != pcp_state_succeeded) {
        uint8_t result_code = results != NULL && result_count > 0
                                 ? results[0].pcp_result_code
                                 : 0;
        if (results != NULL) {
            free(results);
        }
        pcp_terminate(context, 0);
        if (result_code == 11 || result_code == 2) {
            fail("PORT_CONFLICT", 5);
        }
        if (flow_state == pcp_state_processing || result_code == 0) {
            fail("PCP_NATPMP_GATEWAY_UNAVAILABLE", 4);
        }
        fail("PCP_NATPMP_MAPPING_FAILED", 6);
    }

    server = get_pcp_server(context, flow->pcp_server_indx);
    if (server == NULL) {
        free(results);
        pcp_terminate(context, 0);
        fail("PCP_NEGOTIATED_SERVER_MISSING", 6);
    }
    *selected_version = server->pcp_version;
    *result_info = results[0];
    free(results);
    pcp_terminate(context, 0);
}

int main(int argc, char **argv) {
    const char *operation;
    const char *gateway;
    const char *protocol;
    const char *nonce;
    const char *external_ipv4 = "0.0.0.0";
    unsigned short port;
    unsigned short external_port = 0;
    unsigned int lease_seconds = 0;
    uint8_t selected_version = 0;
    pcp_flow_info_t result;
    char mapped_ipv4[INET_ADDRSTRLEN];
    unsigned long remaining_lifetime;

    if (argc == 2 && strcmp(argv[1], "--help") == 0) {
        puts("usage: orbitchat-pcpctl discover <gateway-ip> <internal-ip> <auto|pcp|natpmp>");
        puts("usage: orbitchat-pcpctl map <gateway-ip> <auto|pcp|natpmp> <tcp|udp> <internal-port> <lease-seconds> <nonce-24-hex> <external-ip> <external-port>");
        puts("       orbitchat-pcpctl delete <gateway-ip> <auto|pcp|natpmp> <tcp|udp> <internal-port> <nonce-24-hex>");
        return 0;
    }
    if (argc >= 2 && strcmp(argv[1], "discover") == 0) {
        if (argc != 5) {
            fail("INVALID_ARGUMENT_COUNT", 2);
        }
        return discover_gateway(argv[2], argv[3], argv[4]);
    }
    if (argc < 2 ||
        (strcmp(argv[1], "map") == 0 && argc != 10) ||
        (strcmp(argv[1], "delete") == 0 && argc != 7)) {
        fail("INVALID_ARGUMENT_COUNT", 2);
    }
    operation = argv[1];
    gateway = argv[2];
    const char *gateway_protocol = argv[3];
    protocol = argv[4];
    port = parse_port(argv[5], "INVALID_INTERNAL_PORT");

    if (strcmp(operation, "map") == 0) {
        lease_seconds = (unsigned int)parse_number(argv[6], 120, 86400, "INVALID_LEASE");
        nonce = argv[7];
        external_ipv4 = argv[8];
        external_port = parse_port(argv[9], "INVALID_EXTERNAL_PORT");
        if (lease_seconds < 120) {
            fail("INVALID_LEASE", 2);
        }
    } else if (strcmp(operation, "delete") == 0) {
        lease_seconds = 0;
        nonce = argv[6];
        external_ipv4 = "0.0.0.0";
        external_port = 0;
    } else {
        fail("INVALID_OPERATION", 2);
    }

    memset(&result, 0, sizeof(result));
    run_flow(operation, gateway, protocol, port, lease_seconds, nonce,
             gateway_protocol, external_ipv4, external_port, &result,
             &selected_version);

    if (strcmp(operation, "delete") == 0) {
        remaining_lifetime = result.recv_lifetime_end > time(NULL)
                                 ? (unsigned long)(result.recv_lifetime_end - time(NULL))
                                 : 0;
        if (remaining_lifetime != 0) {
            fail("PCP_DELETE_VERIFY_FAILED", 6);
        }
        printf("{\"status\":\"deleted\",\"verification\":\"PROTOCOL_DELETE_ACK\","
               "\"gateway_protocol\":\"%s\",\"lease_seconds\":0}\n",
               selected_version == 0 ? "natpmp" : "pcp");
        return 0;
    }
    print_ipv4(&result.ext_ip, mapped_ipv4);
    remaining_lifetime = result.recv_lifetime_end > time(NULL)
                             ? (unsigned long)(result.recv_lifetime_end - time(NULL))
                             : 0;
    if (remaining_lifetime == 0 || remaining_lifetime > lease_seconds) {
        fail("INVALID_GRANTED_LEASE", 6);
    }
    printf("{\"status\":\"mapped\",\"gateway_protocol\":\"%s\","
           "\"external_ipv4\":\"%s\",\"external_port\":%hu,"
           "\"lease_seconds\":%lu}\n",
           selected_version == 0 ? "natpmp" : "pcp", mapped_ipv4,
           ntohs(result.ext_port), remaining_lifetime);
    return 0;
}
