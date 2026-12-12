# VaultNote Desktop

The native client uses Rust and GPUI. It works offline and can host an encrypted relay for the Android app on your local network. This build has been tested on Apple silicon. Windows and Linux builds of the GPUI client are unverified.

## Use the app

Open **VaultNote.app** or run `cargo run --locked` in this directory. On first launch choose **Sync from Android**, **Create a new vault**, or **Import a backup**. All three let you choose how the desktop copy is stored.

- **Encrypted** is the default. Choose a password of 12 to 128 characters. Losing the password or the local vault key file prevents recovery of the encrypted database.
- **Unencrypted** opens without a password. Anyone with access to the vault files can read the notes and attachments. Sync traffic is still encrypted. After restarting, choose **Unlock sync** and enter your separate sync password.
- **Encrypt vault** in the sidebar adds a password later. Keep enough free space for a second copy and leave the app open during conversion. VaultNote checks the new database and each attachment before switching. Previous exports, backups and filesystem snapshots are unaffected. After conversion enter your sync password once to resume an existing pairing.

### Import a backup

Choose **Import a backup** on the welcome screen or in an empty Notes view before pairing. Select the desktop storage mode and a VaultNote `.vnb` file. Encrypted backups require their original password even if desktop storage is unencrypted. Review the file and confirm the import. Imports create independent copies with new IDs. For ongoing two-way sync use **Sync from Android** directly to avoid duplicate notes.

### Write and organize

- Choose **New note** to write. The editor saves locally after you stop typing for about 350 ms. You can also click **Save now**.
- Use **Checklist item** for tasks or **Packing lists → New list** for a reusable packing list. Protected text from Android stays read-only.
- Press Return in the title to move to the first editable line. Use the panel button at the top right for a wider writing area.
- Pin notes at the top of a list. Star notes and packing lists to find them together in **Favorites**. Archived and trashed items stay in their own sections.
- Hover over a toolbar icon for its name. Use **Attach file** to import files. Exported copies are ordinary plaintext files.
- Search across notes, or use the page controls to browse a large library.
- If a phone edit arrives during typing, **Keep text copy** saves your draft separately. Attachments stay with the original. A failed save can leave a draft in memory until you unlock and retry. Force-quitting loses unsaved edits.

| Shortcut on Mac | Action |
| --- | --- |
| ⌘N | Create a note or packing list |
| ⌘K | Focus search |
| ⌘S | Save now |
| ⌘. | Toggle focus mode |
| ⌘L | Lock a password-protected vault |
| ⌘W or ⌘Q | Save and quit |
| Esc | Leave focus mode or Device sync |

Use Ctrl in place of Command on other platforms. The GPUI client displays dates from existing notes. Editing reminders, calendar views, OCR, and backup export have no native controls yet.

## Pair Android

1. Connect the phone and computer to the same trusted Wi-Fi network. On the welcome screen choose **Sync from Android**, pick a storage mode and continue. In an existing vault select **Device sync**.
2. Choose and confirm a separate sync password of at least eight characters. Keep it for manual pairing and recovery. Select **Enable LAN sync**. Allow local network access for VaultNote if prompted.
3. In the Android app, open **Settings → Sync status → Find VaultNote Desktop**. Grant local network access if prompted.
4. Compare the six digits on both devices. Select **Codes match · Approve** on the computer only if the codes match and you initiated this request.
5. Press **Sync now** on Android. Select **Open vault** when the first items arrive. The desktop checks every 3 seconds while waiting for the first items on the setup screen, then every 15 seconds while unlocked and idle between edits. You can also use **Sync now** on the computer.

**If discovery fails**, choose **Reveal manual pairing details** on the computer and **Manual pairing and recovery** on Android. Enter the displayed LAN host, port, vault ID and TLS fingerprint. Compare the complete fingerprint before confirming it. Enter the phone pairing token and the separate sync password. The display hides after 90 seconds. The token remains valid, so keep it private.

Hosting starts again when you open an enabled vault. Locking the vault stops the local client from reading and applying changes. Paired devices can still exchange encrypted data with the relay. **Pause hosting** stops it for the rest of this session or until you resume. Quitting stops the relay. Avoid guest Wi-Fi networks that isolate devices. There is no need to forward ports on your router.

See [sync behavior and limits](docs/production-sync-requirements.md) for authentication, conflict handling, queue retries, and attachment limits.

## Build and verify

Use Rust 1.96 or newer with Cargo. On macOS install the Xcode command line tools. The GPUI build uses runtime shaders and embeds its assets. SQLCipher uses vendored OpenSSL.

```sh
cd desktop
cargo run --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
./scripts/package-macos.sh
```

The script produces an ad hoc signed `target/release/VaultNote.app` and a ZIP for the build machine's architecture. Distribution outside the local machine requires separate signing and notarization work.

For isolated testing, use a fresh directory and a disposable vault password.

```sh
VAULTNOTE_DATA_DIR="$(mktemp -d)" cargo run --locked
```

A useful smoke test is to create one note per device, verify both bodies, quit and unlock the desktop, and edit the same note from the phone. Test automatic discovery on a real LAN. An emulator can use the host alias `10.0.2.2` for manual pairing even if multicast discovery fails.

## Storage and migration

The GPUI executable in `native/` shares the Rust backend declared in `src-tauri/src/core.rs`. It uses the existing desktop app data folder, including the database, key files, attachments, and relay identity. On macOS this is `~/Library/Application Support/com.vaultnote.desktop`. Use only one client at a time. Back up the closed vault directory before trying a new build with existing data. Existing unencrypted vaults stay unencrypted until you select **Encrypt vault**.

The older Svelte/Tauri app remains available during migration. Its Linux bundle workflow still uses `npm ci`, `npm run build`, and `npm run bundle:linux`. For the legacy development UI run `npm run tauri dev`. The GPUI executable builds with Cargo alone.
