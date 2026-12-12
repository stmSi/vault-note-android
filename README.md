# VaultNote

Offline-first notes and files for Android and desktop.

Notes, checklists, packing lists, attachments, search, reminders, and read-only protection.

[Download Android APK](https://github.com/stmSi/vault-note-android/releases/latest/download/VaultNote-Android.apk) · [Desktop downloads and releases](https://github.com/stmSi/vault-note-android/releases/latest)

## Development

- [Android](android/README.md): Java 17 and Android SDK 37.
- [Desktop](desktop/README.md) uses Rust and GPUI. The native macOS build can host sync for Android.
- [Sync server](sync-server/docs/deployment.md): deployment guide.

```sh
cd android
./gradlew assembleDebug
```
