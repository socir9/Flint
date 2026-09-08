## Summary

Describe the trigger and resulting behavior.

## Test Evidence

Replace the example entries with exact commands or manual steps. List failures and skips with reasons. Both platforms must be acknowledged. ALL PR text is SELF-REPORTED, including links to automated results. Never set source to ci-produced in this form. Only the separate platform machine-evidence gates establish automated execution using downloaded manifests and GitHub run/job/artifact identity; this form cannot satisfy those gates.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"NOT RUN — specify intended command","environment":"Specify runner","result":"NOT RUN","source":"self-reported","artifact":"none — not run","reason":"Explain why not run"},
    {"platform":"Linux","kind":"automated","area":"client","command":"NOT RUN — specify intended command","environment":"Specify runner","result":"NOT RUN","source":"self-reported","artifact":"none — not run","reason":"Explain why not run"}
  ],
  "limitations": ["Replace with remaining coverage gaps"]
}
```

Use area backend, client, integration, visual or infrastructure; kind automated or manual. Add backend/integration/visual entries for affected work. Self-reported references to CI may include run URLs and artifact names, but those fields do not authenticate execution. Do not upload credentials, cookies, raw profiles or unsanitized traces.

## Contract/coordination updates

## Acceptance criteria and remaining limitations
