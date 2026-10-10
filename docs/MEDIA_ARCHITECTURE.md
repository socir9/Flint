# Media architecture

LiveKit Server remains the SFU/media plane. Existing API authorizes access and
issues time-, room- and scope-limited tokens. This backend boundary is unchanged.
The replacement client consumes those grants and implements media lifecycle with
its selected technology. Previous client media implementations were removed.

Use owned synthetic PCM/video and actual transport/frame assertions for tests.
Physical devices, GPU drivers and host consent need separate authorized acceptance.
See [new client integration](NEW_CLIENT.md).
