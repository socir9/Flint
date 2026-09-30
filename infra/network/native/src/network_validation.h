#ifndef ORBITCHAT_NETWORK_VALIDATION_H
#define ORBITCHAT_NETWORK_VALIDATION_H

#include <stdbool.h>
#include <stdint.h>

bool network_parse_port(const char *text, uint16_t *port);
bool network_port_is_allowed(uint16_t port);
bool network_protocol_is_valid(const char *protocol);

#endif
