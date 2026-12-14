# Headless testing

Set `DISABLE_TELEMETRY=1`. Use isolated Docker backend tests, headless client
tests and owned synthetic media. Do not show host GUIs/prompts/notifications,
access host media/capture devices or mount host display/audio sockets.

Choose the UI harness with the replacement client. Previous harnesses were
removed. Package and physical-device acceptance are separate; report NOT RUN
until actually performed in an authorized environment. Keep reports free of
credentials, cookies and raw user profiles.
