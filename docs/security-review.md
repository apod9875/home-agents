# Security review of the shipped artifacts

This records what a static review with [REA](https://github.com/morluto/rea) found on
Home Agents' own build outputs, plus the transport and permission posture read from
source. It is a static review of the artifacts named below; it does not establish that
the apps are secure, and no signature was cryptographically verified.

Artifacts reviewed (from the green `main` CI run 51907395207):

| Artifact | SHA-256 | Notes |
|---|---|---|
| `app-debug.apk` | `7bfe600f…15af` | Debug build; the release APK is built unsigned by `release.yml`. |
| `Home Agents_0.1.0_x64-setup.exe` | `b4e6e485…8811` | NSIS installer wrapping the Tauri app. |

## Android APK

- **Signing** (`inspect_apk_signature`): one v2 signer (certificate SHA-256
  `37197692…46b2`), schemes agree, self-consistent. This is the Android **debug** key, as
  expected for the debug APK. The release APK that `release.yml` produces is **unsigned**;
  a real upload/signing key is out of scope for v1 (the plan ships unsigned builds) and
  must be added before any store distribution.
- **Permissions** (from `apps/android/app/src/main/AndroidManifest.xml`, authoritative
  source): the app declares **only `android.permission.INTERNET`**. No location, contacts,
  storage, camera, or "all files" access. The single exported component is
  `MainActivity` (the launcher), which must be exported.
- **Token at rest**: kept with the Android Keystore (AES/GCM), keyed per server; no
  `androidx.security` dependency. Decrypt failure falls back to a fresh account rather
  than crashing.

## Windows installer

- **Release exposure** (`audit_release_exposure`): **nothing exposed** in the assessed
  checks — no `.pdb`/`.dSYM`/`.map` debug companions beside the release, no CodeView PDB
  path string in the image, no extractable secret members at the root. `rust.dependency_metadata`
  and `go.build_paths` came back `unknown` (not detected at the installer level).
- **Hardening** (`inspect_binary_hardening`, on the NSIS stub): ASLR (`dynamic_base`),
  DEP (`nx_compat`) and SafeSEH (`no_seh`) are on; `guard_cf` and Authenticode are off.
  The stub is unsigned, as expected for an unsigned release.
- **Limitation**: the audit inventoried the installer's root bytes only; the inner Tauri
  `home-agents.exe` was not individually extracted and audited. Rust/MSVC release binaries
  enable ASLR/DEP/CFG by default. Auditing the extracted inner binary is a follow-up.

## macOS / iOS

- The macOS target sets `ENABLE_HARDENED_RUNTIME: YES`, but the DMG is built **unsigned
  / ad-hoc**, so Gatekeeper warns on first launch (expected for v1; signing needs an Apple
  Developer account).
- The token is kept in the Keychain with `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`
  (never in a backup or synced to another device).
- Transport to a local dev server is permitted narrowly: iOS sets only
  `NSAppTransportSecurity → NSAllowsLocalNetworking`, not a blanket `NSAllowsArbitraryLoads`.

## Posture summary

- Least-privilege permissions (Android: INTERNET only), per-device-only secret storage,
  no secrets or debug paths found in the Windows release, and narrow local-network ATS on
  Apple.
- All releases are **unsigned** by design in v1; this is the main gap before public
  distribution (store signing key for Android, Developer ID for macOS, Authenticode for
  Windows).

## Follow-ups

1. Add signing keys/certs before any store or notarized distribution.
2. Extract and `audit_release_exposure` / `inspect_binary_hardening` the inner Tauri
   `home-agents.exe`, not just the NSIS stub.

Resolved during this review: Android cleartext to a local http server. `targetSdk 37`
blocks cleartext by default, so a `res/xml/network_security_config.xml` now permits it for
local hosts only (`localhost`, `127.0.0.1`, `10.0.2.2`); everything else stays https-only.

## How to reproduce

```
gh run download <run-id> -n home-agents-apk -n windows-installer -D ./artifacts
# then, with REA connected:
inspect_apk_signature  path=./artifacts/home-agents-apk/app-debug.apk
audit_release_exposure path="./artifacts/windows-installer/Home Agents_0.1.0_x64-setup.exe"
inspect_binary_hardening path="./artifacts/windows-installer/Home Agents_0.1.0_x64-setup.exe"
```

`inspect_android_package` (manifest/permissions via decompile) needs a JADX JDK + JAR
install and is not run here; the permissions above are read from the source manifest.
