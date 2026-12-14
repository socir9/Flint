# Release process

Review candidates from `integration`. Promotion to `main` requires owner
authorization, applicable tests, security and migration/rollback review, artifact
validation and release notes. Never force-push or rewrite shared history.

Existing backend deployment remains independent of desktop code. Client replacement
requires no backend migration/deployment. Previous client packaging, signing and
updater pipelines were removed locally. Define their replacements with the new
implementation and obtain fresh installation/update/rollback evidence. This reset
prepares no client release and changes no existing published release.
