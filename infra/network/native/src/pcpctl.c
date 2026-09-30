#include <arpa/inet.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include <pcpnatpmp.h>
#include "pcp_client_db.h"
#include "network_validation.h"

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
        puts("usage: orbitchat-pcpctl map <gateway-ip> <auto|pcp|natpmp> <tcp|udp> <internal-port> <lease-seconds> <nonce-24-hex> <external-ip> <external-port>");
        puts("       orbitchat-pcpctl delete <gateway-ip> <auto|pcp|natpmp> <tcp|udp> <internal-port> <nonce-24-hex>");
        return 0;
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
