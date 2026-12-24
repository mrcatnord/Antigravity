# Clean-build security audit

Branch: `clean-build`
Audit baseline: commit `676d3a7bbb305ea50a234d0dd09a57d6a7021e08`
Platform target for this cleanup: Windows 10/11 x64.

## Scope and limits

This is an initial static review of the public source tree and selected call paths. It is not a complete security audit: no Windows runtime tracing, packet capture, installer execution, dependency audit, or clean-room build has been performed. No evidence found so far proves credential theft or exfiltration of chat contents. Absence of such evidence is not proof that every build is safe.

## Findings and disposition

| Area | Initial finding | Risk / disposition |
|---|---|---|
| DNS / NRPT | `src/dns.rs` originally removed matching namespaces from NRPT rules owned by other software. In commits `279e9dd` and `340fc5d`, this path was changed to read-only conflict detection and conflicting namespaces are skipped; the `clean-build` branch no longer intentionally modifies foreign NRPT rules in this path. | High system-integrity risk. Change to read-only conflict detection; do not modify foreign rules. Skip conflicting namespaces and explain the conflict to the user. |
| Windows background tasks | `src/background.rs` registers logon-triggered Scheduled Tasks for the DNS forwarder and watchdog; it also has registry Run-key fallback logic. | Persistent system changes. Keep disabled until the user explicitly enables the relevant capability; make install/remove behavior visible and reversible. |
| Clipboard | `src/gui/main_view.rs` previously polled clipboard text every 800 ms while FREE activation was active. Commit `885a0b0` removes that automatic polling and its timer state. Explicit user-triggered clipboard actions remain for now. | Unnecessary background access. Remove periodic polling/auto-activation; retain explicit user-initiated paste only. |
| Claude telemetry | `src/telemetry.rs` edits Claude Code/Desktop settings, registry/policy state and local telemetry queues. The old first-run settlement automatically enabled this behavior when Claude was installed. | Retain only as an explicit user opt-in. First run must never edit Claude settings, registry policy or telemetry queues merely because Claude is present. |
| HWID / group access | Group Proxy uses `src/hwid.rs`, `src/group_key.rs`, and `src/group.rs` for group authorization. `src/paid.rs` also uses the device code to protect the locally stored PAID device credential, so HWID is not exclusively a Group Proxy dependency. | Remove Group Proxy authorization without breaking PAID device binding. Reassess whether PAID device identity can be replaced with a less identifying local key before removing HWID entirely. |
| Group / PAID modules | Group Proxy is a separate retired feature, but `src/group.rs` also supplies generic tunnel traits and TLS-pump helpers used by PAID service routing. `src/paid*.rs` implement the licensed Claude/ChatGPT and related service routes. | Remove Group Proxy UI, keys and authorization while preserving the licensed service integrations required for Gemini, Claude and ChatGPT. Never bypass third-party service subscriptions or licensing. |
| Relay / private build inputs | `build.rs` no longer enables private relay/exit modules. A follow-up cleanup removes the `.group` file read and secret-baking path, writes only zeroed/empty compatibility constants for the retired group parser, and reports relay/exit/group as disabled. | No local `.group` credential is read or embedded by the build script. Legacy parser code remains in the source tree and must still be removed after its call sites are migrated. |
| DNS provider | `src/resolvers.rs` includes DNS-over-HTTPS to `dns.dns-ai.ru` and refreshes endpoint data from the upstream author's GitHub repository. | External DNS provider sees queried hostnames and the client's resolver connection IP. Make provider choice explicit, disclose endpoints, and do not silently depend on the upstream author's endpoint feed. |
| Updates | `src/update.rs` checks upstream `confeden/Antigravity` releases and `nova.gratis` mirror URLs. | Replace with this project's own release source; require HTTPS, strict host allow-listing, size limits and SHA-256/signature verification. No automatic execution of unverified downloads. |
| Proxy / TLS | `src/proxy.rs` implements a loopback CONNECT proxy and TLS handling. | Retain only after focused review and tests confirm loopback-only binding, end-to-end TLS passthrough, no root CA installation, and no TLS validation bypass. |
| Installer / build scripts | Repository contains Windows installer, build and deployment scripts. | Audit separately before running. Do not execute installers or scripts on the host during static review. |

## Initial keep / remove / rewrite map

### Keep, subject to focused review
- GUI framework and basic settings persistence.
- A minimal local HTTP CONNECT proxy bound only to loopback.
- TLS with normal certificate and hostname validation.
- Explicit DNS configuration limited to rules owned by this application.
- Logging that stays local and does not include credentials, full URLs with secrets, or request bodies.

### Remove from the minimal Windows client
- Group proxy, group keys, HWID/device binding.
- PAID routing, subscription activation and related browser/IDE patching.
- Claude telemetry management.
- Automatic clipboard polling and clipboard-based activation detection.
- Relay/exit private modules and encrypted build-time credentials.
- Linux/macOS/WSL/TUI code if the product is Windows-only and dependency mapping confirms it can be removed cleanly.

### Rewrite before release
- DNS conflict handling: read-only detection; never delete or rewrite another application's NRPT rules.
- Scheduled tasks/watchdog: opt-in, clearly named, least privilege, with a reliable uninstall/rollback path.
- DNS provider selection and endpoint refresh: transparent, configurable, and not silently tied to the upstream owner's infrastructure.
- Update mechanism: project-owned releases and verifiable artifacts.
- Product identity, documentation, installer and license notices.

## Work sequence

1. Map module references and feature dependencies before deleting code.
2. [Completed] Make NRPT conflict detection read-only and skip conflicting names; remove automatic clipboard polling; disable private relay/exit build hooks.
3. [Completed, runtime isolation] Disable Group Proxy activation and routing; reject group-key submission.
4. [In progress] Discard legacy Group Proxy credentials during settings migration. Keep the shared tunnel implementation while PAID routes depend on its transport helpers.
5. Remove the obsolete Group Proxy UI and authorization call paths without removing licensed Claude/ChatGPT integrations or their device-binding checks.
6. Disable persistence by default and add explicit enable/disable + rollback.
7. Replace upstream update endpoints and DNS endpoint feed.
8. Run formatting, unit tests, dependency/license checks and Windows x64 CI.
9. Test only in a disposable Windows 11 VM; verify DNS, proxy, uninstall and rollback with packet capture and before/after system-state snapshots.


## Build hygiene update

- Fixed a stale build.rs reference to undefined relay / exits variables that would prevent the build script from compiling.
- Removed build-time AES-GCM and random-number dependencies that were only used to encrypt private build inputs. Runtime AES-GCM remains in the main dependency set because legacy group-key source still references it.
- The build now emits empty GROUP_* compatibility constants; it does not read .group and does not embed a group credential.
- Added .github/workflows/windows.yml for Windows x64 cargo check --all-targets, cargo test --all-targets, release build and artifact upload. No workflow run has been observed yet; CI status and successful compilation are therefore still unverified.
- HWID is not removed yet: active source references remain in the legacy group authorization path and PAID device protection. Removing hwid.rs before those modules/call sites are retired would break compilation or alter the remaining licensing flow.


## Legacy Group Proxy settings migration

- `Settings::parse` now discards the old `group_key`, `group_key_at`, and `group_proxy` values. `Settings::load` detects legacy Group Proxy data and best-effort saves the sanitized settings immediately, removing the old key from disk as well as from the UI/live settings.
- `group_proxy_configured()` and the settings accessor now report no configured Group Proxy key.
- `src/group.rs` is not safe to delete wholesale: PAID transport code reuses its generic `TunnelClient` and TLS-pump helpers. `src/paid.rs` also uses HWID for local PAID device-credential protection, so HWID removal requires a separate design decision.


## Windows CI findings and Group Proxy UI cleanup

- The first Windows `cargo check --all-targets` passed. The first test run executed 755 tests: 708 passed, 43 were ignored, and 4 failed. One failure was the now-retired Group Proxy settings expectation; the other failures exposed brittle Windows test assumptions (CRLF normalization in a fixture and optional `.lnk` description metadata).
- Updated the settings migration test and Group Proxy license UI to reflect that Group Proxy activation through Telegram is unavailable in clean-build. The ordinary DNS/local-proxy path remains separate.
- Normalized the PAID bootstrap CRLF fixture before converting it, and stopped requiring Windows Shell to preserve optional shortcut description metadata in the launch-guard test.
- Windows CI run `51627291571` on the next revision passed `cargo check --all-targets` and ran 710 tests successfully, but one Windows shortcut test failed because it compared the Shell COM-normalized working directory against the original path string. The test now captures the working-directory value returned by COM before retargeting and verifies that exact value is preserved through retarget and restore. This is a test-fixture correction, not a change to shortcut runtime behavior. A new CI run on the corrected commit is still required; do not treat this as a pass.


## First-run defaults

- Fresh settings now leave automatic patching, DNS rule changes and local proxy routing off. These capabilities require an explicit user action before they can alter installed applications or network behavior.
- Existing saved preferences are preserved when present; only missing fields in older settings files inherit the safer defaults. The auto-patch preference test now opts in explicitly when it needs to test the enabled case.


## Update channel isolation

- The update checker now queries GitHub Releases for `mrcatnord/Antigravity` only. The Nova manifest network fetcher was removed; old Nova release cache entries are discarded. The legacy manifest parser remains test-only.
- The download-page link and GitHub API / latest-release fallback now point to this fork. Existing upstream mirror cache entries are ignored and cleared in memory.
- Until this fork publishes its own signed/verified release assets, the updater will not offer an upstream publisher's executable. The DNS-AI endpoint feed remains a separate runtime dependency and is still fetched from the upstream DNS-AI repository over HTTPS; it is not an executable update source.


## Claude telemetry opt-in correction

- First-run settings settlement no longer enables Claude telemetry suppression automatically when Claude Code/Desktop is detected. It records install state but leaves the setting off.
- Legacy `telemetry_disable_claude=true` values without the new explicit `user_choice` marker are reset during settings migration, because older builds could set them automatically. A new explicit user action is persisted with that marker. No Claude file, registry or telemetry queue should be changed solely due to installation detection.
- Updated the unit test to assert the no-implicit-change behavior and preserve explicit opt-in.

## Fail-closed DNS conflict detection

- NRPT conflict detection now returns an error if PowerShell cannot run or exits unsuccessfully. DNS setup stops instead of assuming there are no foreign rules. This preserves the read-only ownership boundary under inspection failure.
- The change is awaiting the next Windows CI run; it has not yet been compiled or tested by CI.

## Release gate

Do not label any build “safe” or “audited” until runtime network behavior, filesystem/registry/task changes, installer behavior, dependency provenance, and update verification have all been tested and documented.


## Windows CI validation follow-up

- The shortcut test now reads the persisted working directory after saving and reopening the `.lnk`. The launcher script explicitly preserves that directory when retargeting and restoring the shortcut.
- The manual update dialog has one GitHub Releases action; duplicate buttons that opened the same destination were removed.
- These follow-up changes require a fresh Windows CI run; they are not considered validated until that run passes.
