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
| Claude telemetry | `src/telemetry.rs` edits Claude Code/Desktop settings, registry/policy state and local telemetry queues; `src/ops.rs` can invoke it from saved settings. | Out of scope for a Gemini/Antigravity-only Windows client. Remove Claude telemetry integration rather than silently changing another application's state. |
| HWID / group access | `src/hwid.rs`, `src/group_key.rs`, and `src/group.rs` derive a device code and use it in group proxy authorization. | Remove with group proxy and group-key functionality; do not keep device fingerprinting in the minimal client. |
| Group / PAID modules | `src/group.rs`, `src/paid*.rs`, `src/group_key.rs`, and related UI contain remote group proxy, paid service routing and licensing flows. | Remove from the intended FREE-only build. Do not bypass third-party service subscriptions or licensing. |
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
3. [Completed, runtime isolation] Disable Group Proxy activation and routing; reject group-key submission. Group implementation and HWID source are still present and will be removed only after remaining references are migrated.
4. Remove group/PAID/Claude features in small commits.
5. Disable persistence by default and add explicit enable/disable + rollback.
6. Replace upstream update endpoints and DNS endpoint feed.
7. Run formatting, unit tests, dependency/license checks and Windows x64 CI.
8. Test only in a disposable Windows 11 VM; verify DNS, proxy, uninstall and rollback with packet capture and before/after system-state snapshots.


## Build hygiene update

- Fixed a stale build.rs reference to undefined relay / exits variables that would prevent the build script from compiling.
- Removed build-time AES-GCM and random-number dependencies that were only used to encrypt private build inputs. Runtime AES-GCM remains in the main dependency set because legacy group-key source still references it.
- The build now emits empty GROUP_* compatibility constants; it does not read .group and does not embed a group credential.
- Added .github/workflows/windows.yml for Windows x64 cargo check --all-targets, cargo test --all-targets, release build and artifact upload. No workflow run has been observed yet; CI status and successful compilation are therefore still unverified.
- HWID is not removed yet: active source references remain in the legacy group authorization path and PAID device protection. Removing hwid.rs before those modules/call sites are retired would break compilation or alter the remaining licensing flow.

## Release gate

Do not label any build “safe” or “audited” until runtime network behavior, filesystem/registry/task changes, installer behavior, dependency provenance, and update verification have all been tested and documented.
