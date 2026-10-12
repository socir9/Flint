# Client integration rollup

Collect published Windows/Linux attachment fixes (e32156d, 6c4367e), Android UI
fixes (1968aab), and their original build, diagnostic and publication evidence.
Shared chat conflicts retain the more complete indexed preview/stable-model
implementation from 6c4367e. Android-specific dialogs, callback bindings, playback
reset and navigation changes from 1968aab remain. Remove a duplicated Android
ChatAttachment import introduced when combining the Slint declarations.

## Test Evidence

Original immutable reports: ATTACHMENT_PREVIEWS.md, MEDIA_PREVIEW_REPAIR.md,
ANDROID_UI_0.2.8.md. Historical results apply to their recorded source commits.
No additional behavioral tests are authorized for this merge. Final combined
source compilation and repository checks are recorded below before PR creation.

Earlier committed 0.2.5 updater packaging/docs (42f982d, 51f9562) are also
retained. Their version-only conflicts keep desktop/Android 0.2.8 and Android
versionCode 20208. Historical release evidence remains tied to its original
source and is not relabeled as validation of the merged tree.
