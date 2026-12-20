# Android background notifications

Flint uses Firebase Cloud Messaging so Android vendors can wake the app when a
WebSocket is suspended. Download the Android `google-services.json` for the
Flint Firebase project and place it in this directory as `google-services.json`.
The Gradle build applies the Google Services plugin only when that file exists.

Configure the API service with the same Firebase project and a service account
that has permission to send FCM messages.

```text
ORBITCHAT_FCM_PROJECT_ID=your-project-id
ORBITCHAT_FCM_SERVICE_ACCOUNT_JSON=<complete service-account JSON>
```

Keep both the JSON file and the service-account value outside source control.
Without this configuration, the app continues to use its existing realtime
connection and the optional FCM sender stays disabled.
