#include "network_validation.h"

#include <string.h>

static const uint16_t forbidden_ports[] = {
    22, 3310, 5432, 6379, 6789, 7880, 8000, 9000, 9001, 2375, 2376};

bool network_parse_port(const char *text, uint16_t *port) {
    uint32_t parsed = 0;
    const unsigned char *character;

    if (text == NULL || *text == '\0' || port == NULL) {
        return false;
    }
    for (character = (const unsigned char *)text; *character != '\0'; ++character) {
        if (*character < '0' || *character > '9') {
            return false;
        }
        uint32_t digit = (uint32_t)(*character - '0');
        if (parsed > (UINT16_MAX - digit) / 10U) {
            return false;
        }
        parsed = parsed * 10U + digit;
    }
    if (parsed == 0) {
        return false;
    }
    *port = (uint16_t)parsed;
    return true;
}

bool network_port_is_allowed(uint16_t port) {
    size_t index;

    if (port == 0) {
        return false;
    }
    for (index = 0; index < sizeof(forbidden_ports) / sizeof(forbidden_ports[0]); ++index) {
        if (port == forbidden_ports[index]) {
            return false;
        }
    }
    return true;
}

bool network_protocol_is_valid(const char *protocol) {
    return protocol != NULL &&
           (strcmp(protocol, "tcp") == 0 || strcmp(protocol, "udp") == 0 ||
            strcmp(protocol, "TCP") == 0 || strcmp(protocol, "UDP") == 0);
}
