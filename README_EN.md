[简体中文](README.md) | [English](README_EN.md)

# TapMC

**A Minecraft Java Edition launcher targeting seven platforms: a Rust core handles download, extraction and process management, a Flutter UI keeps behavior identical across all seven.**

> **Description**: `TapMC: a Minecraft Java Edition launcher for desktop (Windows/macOS/Linux) + Android + HarmonyOS (iOS is remote-control only; Web is not built) — a Rust core with a Flutter UI across platforms. The game itself stays Java Edition; the in-game UI and interaction align with the latest Bedrock Edition.`
>
> **Topics** (20, English only): `minecraft`, `minecraft-launcher`, `minecraft-java-edition`, `launcher`, `game-launcher`, `mod-manager`, `modpack`, `modding`, `instance-manager`, `rust`, `dart`, `flutter`, `java`, `cross-platform`, `android`, `ios`, `windows`, `macos`, `linux`, `harmonyos`

![Status](https://img.shields.io/badge/status-M6-M7%20partial-blue?style=flat-square)
[![License](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Flutter](https://img.shields.io/badge/Flutter-3.24%2B-02569B?style=flat-square&logo=flutter&logoColor=white)](https://flutter.dev/)

> **Current state: `1.0.0`, M6–M7 in progress.** The Cargo workspace has **19 packages**: 18 `tapmc-*` business crates plus `tapmc-xtask`. Rust: **79 files / 31901 lines** (63 under `crates/`, 16 in the `app/rust` FFI crate); Dart: **21211 lines** (79 files, `app/lib` + `app/test`). Rust tests: **397 passed / 6 ignored**; Flutter tests: **38 passed / 11 skipped** (`flutter test` needs `cargo build -p tapmc_ffi` first, otherwise the FFI cases die in `setUpAll`); `cargo run -q -p tapmc-xtask -- gate` reports **ALL PASS**.
>
> **Done**: M0–M3 are closed out — install / launch / verify, eight loader routes, mod metadata and dependencies, the Flutter seven-pane desktop UI, persisted accounts and settings, AI FFI permissions and redaction, and the local crash-rule library.
>
> **Still pending on target environments or manual work**: M4 mobile runtime and input injection, selected M5 AI tools, M6 end-to-end remote control, M7 signing / release / performance baseline. The CurseForge path with a key is also unverified.
>
> Gate: `cargo run -q -p tapmc-xtask -- gate` → **ALL PASS**.

---

## 1. Project Name and Positioning

**What it is**: a Minecraft Java Edition launcher covering seven platforms — Android, iOS, Windows, macOS, Linux, Web and HarmonyOS.

| Dimension | Positioning |
|---|---|
| **Subject** | Installing, launching and managing instances of Minecraft Java Edition |
| **Form** | Rust core (download / extract / process) + Flutter UI (identical on all seven) |
| **Stack** | Rust 2021 + Flutter 3.24+ |
| **Solves** | Existing launchers do not reach seven platforms; HarmonyOS and Web have no mature option |
| **Does not produce** | No bundled game files, no redistribution of Mojang assets, no account trading |

**One-line positioning**: a Java Edition launcher that works properly on a phone, with one core shared across seven platforms.

**Current version**: `1.0.0` ｜ **Stage**: M6–M7 in progress ｜ **License**: MIT

### 1.1 The name

`TapMC` = Tap + MC — "one tap and you are in".

### 1.2 18 business crates + `tapmc-xtask`

| Crate | Responsibility |
|---|---|
| `tapmc-paths` | 19 standard directories, instance / assets / versions / Java paths, platform roots |
| `tapmc-meta` | Version manifest parsing + four-level fallback cache (new → official → BMCLAPI → stale) |
| `tapmc-download` | 8-way concurrency, Range resume, SHA1/SHA256 verification, mirror fallback |
| `tapmc-java` | Three-platform Java detection + Adoptium download/extract + version selection |
| `tapmc-install` | Install transaction: libraries / natives / assets / client + `instance.json` |
| `tapmc-launch` | `LaunchSpec` construction, `build_argv`, process-group kill |
| `tapmc-mods` | Mod metadata, dependency / conflict checks, Modrinth source, enable / disable / delete |
| `tapmc-remote` | Remote protocol and pairing codes |
| `tapmc-server` | Server management |
| `tapmc-ai` | AI layer: redaction, capability grants, log slicing, crash rules |
| `tapmc-core` | Shared types and errors |
| `tapmc-cli` | CLI facade: `install` / `launch` / `verify` / `list` / `java` / `mods` / `ai` |
| `tapmc-auth` | Offline, Microsoft device code and authlib-injector accounts |
| `tapmc-settings` | `settings.json` I/O, bad-file protection, atomic writes |
| `tapmc-import` | PCL2 / HMCL / BakaXL / MultiMC·Prism / official launcher import |
| `tapmc-backup` | Instance and save backup, restore, listing |
| `tapmc-http` | Shared HTTP client; IPv4-first DNS, UA and timeout centralised |
| `tapmc-xtask` | Gate and eight-target artefact scripts (not a business crate) |

---

## 2. Introduction

### 2.1 Background

Minecraft Java Edition already has mature launchers: PCL2, HMCL, MultiMC. Their weakness is not features but **platform coverage**. Most are Windows-only; a few cover macOS and Linux; **none works on seven platforms**.

Playing the same instance on your phone, showing a friend your save in a browser, continuing on a HarmonyOS tablet — no existing launcher answers this.

### 2.2 The problem

| Problem | Status quo | This project |
|---|---|---|
| Seven platforms, seven implementations | Business logic rewritten per platform, behaviors diverge | **One Rust core + seven Flutter UIs** |
| Mobile "launches" but is unusable | Missing touch layer, virtual joystick lags, no mod support | Dedicated Android native layer (JNI + EGL + GL4ES) |
| Instance layouts differ per launcher | Switching launchers means rebuilding instances | Strictly fixed instance layout (R-TAP-11), readable by other tools |
| Interrupted download starts over | No resume, no concurrency, no verification | SHA1/SHA256 + 8-way concurrency + transactional file writes |

### 2.3 Approach

```text
┌─────────────────────────────────────────────┐
│  Flutter UI (one per platform, same behavior)│
│  Android / iOS / Windows / macOS / Linux     │
│  / Web / HarmonyOS                           │
└──────────────────┬──────────────────────────┘
                   │ FFI (flutter_rust_bridge)
┌──────────────────▼──────────────────────────┐
│  Rust core (18 business crates, written once)│
│  core paths meta download java install       │
│  mods launch server ai auth settings import   │
│  backup http remote xtask                     │
└─────────────────────────────────────────────┘
```

**Why Rust + Flutter**: download, extraction, process management and file verification are IO- and syscall-bound, where Rust's zero-cost abstractions and the `tokio` ecosystem are mature. Cross-platform UI consistency is only achievable with Flutter. The cost is a strict FFI boundary (see Chapter 4).

### 2.4 When to use it

- Playing the same Java Edition instance across multiple platforms, especially Android and HarmonyOS;
- Driving the launcher from scripts or AI (`tapmc-cli` exposes a top-level CLI; UI actions are not all mapped yet);
- Needing an instance layout that is stable and readable by other tools.

### 2.5 When not to use it

| Scenario | Reason |
|---|---|
| Windows-only, official-launcher features suffice | PCL2 is simpler; the seven-platform abstraction is overhead for one platform |
| Bedrock Edition | This project targets Java Edition only |
| Native rendering for 1.17+ on Android | **GL4ES will most likely fail on 1.17+**; M4 is scoped to 1.16.5 and below |
| Commercial distribution | Mojang's EULA and commercial licensing are out of scope |

### 2.6 Strengths and limitations

**Strengths**

| Strength | Detail | Verification |
|---|---|---|
| One business logic for seven platforms | 18 business crates share the core; platform differences live in `tapmc-paths` and `tapmc-launch` | `grep -rn 'cfg(target_os' crates/` hits only two crates |
| Interoperable instance layout | Compatible with PCL2 / HMCL directory structure | `cargo xtask check-layout` exits 0 |
| Single construction point for launch args | Command line assembled only in `tapmc-launch::build_argv` | `grep -rn '"-cp"' crates/` hits only launch |
| CLI entry point | Seven top-level subcommands cover install, launch, verify, Java, mods and basic AI operations | `tapmc-cli --help` lists 7 subcommands; UI actions are not all mapped yet |

**Limitations**

| Limitation | Impact | Workaround |
|---|---|---|
| No native rendering for 1.17+ on Android | Android limited to 1.16.5 and below | Remote streaming via `tapmc-remote` |
| HarmonyOS build is remote-control only | Cannot launch locally on HarmonyOS | None |
| Web build is remote-control only | Cannot launch a game in the browser | None |
| `1.0.0` with M4–M7 environment / manual items | Mobile runtime, signing, release and performance baseline | Advance per `PROGRESS.md` |

---

## 3. Core Features

### 3.1 Instance management

- **Create instance**: pick game version + loader (vanilla / Forge / Fabric / NeoForge / Quilt / LiteLoader) → independent instance directory with metadata in `instance.json`.
- **Isolation mode**: each instance may have its own `mods/`, `config/`, `saves/`, or share common assets under `<root>/shared/`.
- **Import / export**: `tapmc-cli export <instance>` packages a `.tapmcpack` including metadata and all mods.

### 3.2 Download and install

- **Version manifest**: fetched from Mojang's `version_manifest_v2.json`, cached locally for 24 hours.
- **Concurrent download**: 8-way by default (range 1–32), SHA1 verified, up to 3 retries per file.
- **Transactional writes**: write `<target>.tmp`, verify, then atomic `rename`; an interruption never leaves a half-written file.

### 3.3 Java runtime

- **Automatic matching**: reads `javaVersion.majorVersion` from the version JSON and compares against installed runtimes.
- **Automatic download**: fetches the matching JRE from Adoptium / Zulu when missing.
- **Multiple versions**: `<root>/java/<major>/` are independent; switching instances switches runtimes.

### 3.4 Mod management

- **Dependency resolution**: reads `fabric.mod.json` / `META-INF/mods.toml` from mod JARs to resolve dependencies and conflicts.
- **Enable / disable**: renames to a `.disabled` suffix; file contents untouched.
- **Update check**: queries new versions by Modrinth / CurseForge project ID.

### 3.5 Launch and process management

- **Argument construction**: a single `tapmc-launch::build_argv` produces the full command line — classpath, natives path, JVM args, game args.
- **Process tree reaping**: `killpg` on Unix, Job Object on Windows, so Java's children exit too.
- **Crash analysis**: reads `logs/latest.log` and `crash-reports/`, matches a rule library, suggests remediation.

### 3.6 Server console

- **Seven-pane layout**: overview, console, players, whitelist, properties, backups, scheduled tasks.
- **RCON**: sends commands over RCON rather than scraping the server console.
- **Backups**: scheduled world archiving with N-copy retention.
- **Desktop only**: on Android / iOS / Web / HarmonyOS this is a **placeholder page** — not "limited", not hidden. The reason is not that it cannot be built, but that **building it would corrupt saves**: a server is a long-lived JVM process, mobile background processes get reclaimed by the OS, and being killed mid-write to `region/*.mca` means a broken world. The placeholder has four fixed sections (not offered here / why / what to do instead / whether it will ever ship) and links to "Remote control" — turning "we can't" into "here's the alternative".

### 3.7 Display modes and mobile interaction

How the game frame is placed on screen is a first-class capability, not a toggle buried in settings. The three modes have completely different implementation paths and will collide if specified together.

- **Window behavior (2026-12 caliber: PiP withdrawn, folded into window-behavior settings)**: always-on-top, window position memory on startup, last-monitor memory; on cross-monitor DPI change the three columns re-layout by logical pixels (no blurry self-drawn scaling). The game window and the launcher window do not interfere with each other (no embedding, PCL2/HMCL-style form).
- **Tabs**: several tabs per window, each holding an instance or a page (instance / server console / logs / AI). **Closing a tab is not stopping an instance** — the tab only unloads UI while the process keeps running (otherwise a misclick kills a world you've been idling in for hours). Stopping an instance is a separate action requiring confirmation.
- **Fullscreen / maximized**: fullscreen takes the whole display and hides the menu bar / taskbar / Dock; maximized fits the work area and keeps the title bar. Both toggle via shortcut, the game resolution follows, and **letterboxing, stretching, or a "cannot exit fullscreen" state is a bug**.
- **Mobile edge panel**: swipe inward from the left or right edge while in-game to summon a side panel, matching the system game sidebar interaction (millions of users already have that muscle memory; reinventing it only makes it unlearnable). 12dp edge zone, 24dp trigger distance, no visual feedback before the threshold; the panel **does not pause the game** (pausing drops you from the server when idling); exactly six items (back to launcher / switch instance / touch layout / logs / screenshot / settings) — never more, because the moment items can be added it degenerates into a second home screen.
- **System gesture conflicts must be handled**: the edge zone is active only while a game is running, and offers a left / right / off choice so users can avoid the system back gesture. When a system sidebar is detected, warn on first entry — **never silently disable**, since the user may specifically want ours.

### 3.8 AI layer (optional, off by default)

**The AI layer is not "a chat box bolted on".** There are only two ways a launcher can integrate AI: a floating dialog where users paste logs themselves (no reason to exist), or letting the AI actually read files, edit configs, install mods and spawn processes (real risk). This project only does the latter, so the point of this section is not "what the AI can do" but **who catches it when it gets things wrong**.

- **Six capabilities** (each with its own switch, all off by default): crash analysis, datapack authoring, script authoring, full mod authoring, taking over operations (individually authorized), companion play (an `azalea`-based protocol bot).
- **Bring your own endpoint**: only OpenAI-compatible `/chat/completions` is supported. No bundled model, no bundled API key, no subsidized billing. Local inference (`http://127.1.0.0:1234/v1`) is the recommended default — logs never leave the machine.
- **Per-action authorization**: every action must be authorized individually; grants persist and can be revoked wholesale (R-TAP-07).
- **Tool allowlist**: the AI may only call tools registered in a table; `run_command` (arbitrary shell) is **absent from the model-visible tool list by default** — what the model cannot see cannot be exploited by prompt injection (R-TAP-07b).
- **Egress redaction**: usernames, private IPs, tokens and UUIDs are never sent. Redaction happens inside `AiBackend::infer`, not at each call site (R-TAP-07a).
- **Graceful degradation, and the product works without AI**: an unreachable endpoint falls back to the local rule library; an invalid key degrades to read-only. With AI off and the network down, mod installation, game launch, the seven server panes and local-rule crash analysis all still work (R-TAP-07c).
- **Visible cost**: request count / input tokens / output tokens are always displayed; a hard cap of 50 requests per task by default prevents an overnight companion session from turning into a surprise bill.

### 3.9 Remote control

- **Three clients**: iOS / Web / HarmonyOS are remote-control only, connecting to a desktop host over the `tapmc-remote` WebSocket protocol.
- **Protocol**: JSON-RPC over WebSocket with authentication, heartbeat and reconnection.

---

## 4. Key Features

### 4.1 One business logic for seven platforms

- **Value**: instance, download, mod and Java logic written once, behavior identical everywhere. The alternative is seven equivalent codebases — every bug fix done seven times.
- **Implementation**: 18 business crates share core types and path constraints; platform differences are confined via `#[cfg(target_os)]` to two crates. Key files: `crates/tapmc-core/src/`, `crates/tapmc-paths/src/lib.rs`.
- **Differentiation**: PCL2 is Windows-only; HMCL is cross-platform Java but its Swing UI is poor on mobile; MultiMC covers three desktop platforms. This is the only project that truly launches on Android and remote-controls on HarmonyOS / Web.
- **Evidence**: `grep -rn 'cfg(target_os' crates/` hits only `tapmc-paths` and `tapmc-launch`; see the hard-gate records in `PROGRESS.md`.

### 4.2 Fixed instance layout

- **Value**: instance directories readable and writable by other launchers — switching tools doesn't force a rebuild. Without a fixed structure every launcher invents its own layout and locks users in.
- **Implementation**: three fixed levels `<root>/instances/<id>/{instance.json, .minecraft/, natives/}`; shared assets under `<root>/shared/`. Specification in `crates/tapmc-paths/src/lib.rs`.
- **Differentiation**: PCL2 flattens into `.minecraft/versions/<ver>/` and distinguishes instances by name; this project gives each instance its own directory, isolated by construction.
- **Evidence**: `cargo xtask check-layout` validates every instance directory and exits 0.

### 4.3 Transactional file writes

- **Value**: interrupted downloads, full disks and killed processes never leave a corrupted file. Without transactions a `.jar` interrupted at 90% causes a `ClassFormatError` on next launch.
- **Implementation**: the `Transaction` type in `crates/tapmc-download/src/transaction.rs` writes `.tmp` → verifies SHA → `fs::rename`. `Drop` cleans up uncommitted temp files.
- **Differentiation**: HMCL downloads to a temp directory then moves; across filesystems `rename` degrades to a copy. This project creates the temp file inside the target directory to keep `rename` atomic.
- **Evidence (acceptance target, lands in M1)**: `cargo test transaction` covers 5 interruption scenarios (half-written, checksum failure, name collision, disk full, process killed).

### 4.4 Single construction point for launch arguments

- **Value**: one wrong character in the command line prevents the game from starting, and there are 40+ argument combinations. Scattered construction guarantees divergence.
- **Implementation**: `build_argv(&Instance, &JavaRuntime, &LaunchOptions) -> Vec<String>` in `crates/tapmc-launch/src/argv.rs` is the only construction point.
- **Differentiation**: most launchers assemble `-cp` in several places (launch, debug, export); this project has exactly one.
- **Evidence (acceptance target, lands in M1)**: `grep -rn '"-cp"' crates/` hits only `tapmc-launch`; `cargo test launch_argv` snapshot-tests 12 argument combinations.

---

## 5. Design Details and Engineering Trade-offs

### 5.1 Default download concurrency

- **Scenario**: user bandwidth ranges from 10 Mbps to 1 Gbps; too much concurrency triggers CDN rate limits, too little wastes bandwidth.
- **Decision**: 8-way default, user-configurable 1–32. Out-of-range values are rejected with an error (R-TAP-12), never silently clamped.
- **Rationale**: 8-way saturates a 100 Mbps link in measurement while staying under Mojang CDN limits. Silent clamping makes users believe their setting took effect.

### 5.2 Process tree reaping

- **Scenario**: Java forks children (e.g. `jspawnhelper`); killing only the parent leaves orphans.
- **Decision**: Unix uses `setsid` plus `killpg(-pgid)`; Windows uses a Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
- **Rationale**: without process groups, clicking "Stop" leaves `java` running, the port stays occupied, and the next launch fails.

### 5.3 Centralized path construction

- **Scenario**: `format!("{}/.minecraft", home)` yields `C:\Users\x/.minecraft` on Windows — mixed separators.
- **Decision**: all paths must go through `tapmc-core::paths::Root`; manual joining is forbidden (R-TAP-04).
- **Rationale**: `PathBuf::join` handles separators and normalization; manual joining breaks on non-ASCII usernames, paths with spaces and UNC paths.

### 5.4 FFI boundary discipline

- **Scenario**: every Flutter ↔ Rust call crosses a language boundary; wrong types crash immediately and are hard to trace.
- **Decision**: only use `flutter_rust_bridge`-generated types, never hand-written `extern "C"`. All boundary types carry `#[frb]` and are serializable.
- **Rationale**: hand-written FFI `unsafe` blocks escape Rust's type system; one wrong `*mut u8` lifetime is a segfault.

### 5.5 Platform differences confined

- **Scenario**: seven platforms differ in path rules, process management and Java discovery.
- **Decision**: a `Platform` trait (`paths()` / `spawn()` / `java_home()`) with one implementation per platform; all other crates depend only on the trait.
- **Rationale**: business code stays free of `cfg`; adding a platform means adding one implementation file.

### 5.6 No silent self-update

- **Scenario**: launchers commonly replace their own binary; users may be debugging with an older version.
- **Decision**: on finding a new version, only notify; download and replace after user confirmation (R-TAP-15).
- **Rationale**: silent updates turn "version mismatch" into an unreproducible bug class.

### 5.7 Empty and loading states

- **Scenario**: first launch has no instances; showing an empty list looks broken.
- **Decision**: the empty state offers a primary "Create your first instance" action plus three FAQ links; the loading state shows a percentage and current filename.
- **Rationale**: the first-run experience decides whether there is a second run.

### 5.8 Weak network and offline

- **Scenario**: downloads break on flaky links and users don't want to start over.
- **Decision**: HTTP Range resume + a hash cache of downloaded files + offline mode (skips all network checks).
- **Rationale**: reaching Mojang's CDN is often slow from mainland China; without offline mode the launcher is unusable.

### 5.9 UI thread protection

- **Scenario**: extracting a large modpack on the UI thread freezes the interface.
- **Decision**: any operation exceeding 16 ms runs in a background isolate (R-TAP-16).
- **Rationale**: a Flutter UI thread frozen over 5 seconds is killed by the OS as an ANR.

### 5.10 Backward compatibility

- **Scenario**: the `instance.json` schema evolves; older launchers fail to read newer instances.
- **Decision**: `instance.json` carries `schemaVersion`; compatibility is additive only — unknown fields are ignored, not rejected.
- **Rationale**: users do not upgrade launchers on all devices simultaneously.

---

## 6. Tech Stack and Dependency List

| Category | Component | Version constraint | Purpose |
|---|---|---|---|
| Core language | Rust | edition 2021, MSRV 1.80 | All business logic in 18 crates |
| Async runtime | `tokio` | 1.x | Download, process management, RCON |
| HTTP | `reqwest` | 0.12.x | Version manifest, asset download |
| Serialization | `serde` + `serde_json` | 1.x | Instance metadata, version JSON |
| Hashing | `sha1` / `sha2` | 0.10.x / 0.10.x | File verification |
| Compression | `zip` / `flate2` | 2.x / 1.x | Import/export, asset extraction |
| Logging | `tracing` + `tracing-subscriber` | 0.1.x / 0.3.x | Structured logging |
| UI | Flutter | ≥3.24 (Dart ≥3.5) | Seven-platform UI |
| FFI | `flutter_rust_bridge` | 2.x | Dart ↔ Rust bindings |
| Game protocol | `azalea` | 0.11.x | Bot client for companion play |
| Build | `cargo` + `flutter build` | — | Compilation |
| Test | `cargo test` + `flutter test` | — | Unit and integration tests |

Dependency details and licenses: see [THIRD-PARTY.md](./THIRD-PARTY.md).

---

## 7. Installation and Deployment

### 7.1 Build from source

Requirements: Rust 1.80+, Flutter 3.24+, Java 21 (needed by `tapmc-java` tests).

```bash
git clone https://github.com/ntars/TapMC.git
cd TapMC

# Build the Rust core
cargo build --release

# Build the Flutter UI (macOS shown)
cd app
flutter pub get
flutter build macos --release
```

Verify:

```bash
./target/release/tapmc-cli --version
```

Output:

```text
tapmc-cli 1.0.0
```

### 7.2 Upgrade and uninstall

Upgrade: `git pull && cargo build --release`. Uninstall: remove `target/` and `app/build/`; user data under `<root>/` must be removed manually.

### 7.3 Containerization

No container image is provided. The launcher needs GPU and user filesystem access; containerization offers little benefit.

---

## 8. Quick Start

Verified path for installing, checking and launching a vanilla 1.20.1 instance:

```bash
# Install a vanilla instance
tapmc-cli install --version 1.20.1 --instance 1.20.1

# Verify and list
tapmc-cli verify --instance 1.20.1
tapmc-cli list

# Launch offline
tapmc-cli launch --instance 1.20.1 --offline
```

Recorded result: 1.20.1 installed `737467019` bytes, 58 libraries, 16 natives and 3577 assets; `verify` 3636/0/0; `launch` reached the game's main menu. Loader and mod status is in `PROGRESS.md`.

---

## 9. Configuration

Config file: `<root>/settings.json`. Fields are `snake_case`; the current schema is defined in `crates/tapmc-settings/src/lib.rs`.

| Key | Type | Default | Purpose |
|---|---|---|---|
| `schema` | int | current schema | Settings file version; older values are upgraded |
| `root_override` | string? | `null` | Root override; empty means the platform default |
| `java_path` | string? | `null` | Explicit Java executable |
| `java_major` | int | `0` | Forced Java major version; 0 = automatic |
| `default_memory_mb` | int | `4096` | Default memory for new instances (MB) |
| `auto_memory` | bool | `true` | Automatic memory sizing |
| `max_concurrent` | int | `8` | Download concurrency |
| `download_mirror` | string | `official` | `official` / `bmclapi` |
| `keep_cache` | bool | `true` | Keep install cache |
| `theme_mode` | string | `dark` | `dark` / `light` / `system` |
| `pip_enabled` | bool | `false` | (withdrawn 2026-12: PiP replaced by window-behavior items; key kept for saved-settings compatibility) |
| `tabs_enabled` | bool | `true` | Tabs (desktop) |
| `auto_update_mods` | bool | `true` | Check mod updates at startup |
| `account_id` | string? | `null` | Current account id |
| `ai_enabled` | bool | `false` | AI master switch |
| `ai_features` | string[] | `[]` | Granted AI capability names |

Environment variables: `TAPMC_ROOT` overrides the data root; `RUST_LOG` controls log level. Settings take effect after restart.

---

## 10. API and Module Reference

`tapmc-cli` exposes everything as subcommands.

```bash
tapmc-cli <command> [options]
```

`tapmc-cli --help` currently exposes six subcommands:

| Subcommand | Purpose |
|---|---|
| `install` | Install an instance; `--version <id> --instance <id>`, optional `--loader` / `--name` / `--skip-assets` / `--pool` |
| `launch` | Launch; `--instance <id> [--offline] [--width <px>] [--height <px>]` |
| `verify` | Verify instance files (SHA1) |
| `list` | List instances |
| `java` | `scan` / `match --instance <id>` / `install <major>` |
| `mods` | `list` / `check` / `dir` / `add` / `remove` / `enable` / `disable` / `parse` |
| `ai` | `status` / `perms` / `grant <capability>` / `revoke <capability>` / `diag <log>` |

Capability names: `crash-analysis`, `write-datapack`, `write-script`, `write-full-mod`, `takeover`, `companion`. Many UI operations do not yet have CLI equivalents; do not describe the CLI as complete.

Error codes:

| Code | Meaning | Handling |
|---|---|---|
| `E1001` | Root directory not writable | Check permissions |
| `E1002` | Instance not found | `tapmc-cli instance list` |
| `E2001` | Download checksum failed | Retry; check mirror after repeated failures |
| `E2002` | Insufficient disk space | Free space |
| `E3001` | Java version mismatch | `tapmc-cli java install --instance X` |
| `E4001` | Missing mod dependency | `tapmc-cli mods install <dep>` |
| `E5001` | Launch failed (non-zero exit) | `tapmc-cli crash analyze logs/latest.log` |

Rate limits and quotas: none (local tool).

---

## 11. Directory Structure

```text
TapMC/
├── Cargo.toml              # workspace: 18 business crates + tapmc-xtask
├── VERSION                 # single source of version (1.0.0)
├── crates/
│   ├── tapmc-core/         # core types: Instance / LoaderKind / MemorySpec
│   ├── tapmc-paths/        # path rules (sole definition of R-TAP-04)
│   ├── tapmc-meta/         # version manifest fetch and parsing
│   ├── tapmc-download/     # concurrent download + transactions (R-TAP-03/05)
│   ├── tapmc-java/         # Java runtime matching and download
│   ├── tapmc-install/      # instance creation, import/export
│   ├── tapmc-mods/         # mod metadata, dependencies, source and enable/disable
│   ├── tapmc-launch/       # launch args + process management (R-TAP-09/10)
│   ├── tapmc-server/       # server console
│   ├── tapmc-ai/           # AI layer: backend / tool registry / redact (R-TAP-06/07a/07b/07c)
│   ├── tapmc-remote/       # remote control protocol
│   ├── tapmc-auth/         # offline / Microsoft device code / authlib-injector
│   ├── tapmc-settings/     # settings.json I/O
│   ├── tapmc-import/       # PCL2 / HMCL / BakaXL / MultiMC·Prism import
│   ├── tapmc-backup/       # instance and save backup
│   ├── tapmc-http/         # shared HTTP client, DNS / UA / timeout
│   └── tapmc-xtask/        # gate and eight-target artefact scripts
├── app/                    # Flutter UI (seven platforms; desktop loop verified)
│   ├── lib/                # Dart code
│   ├── android/ ios/ macos/ windows/ linux/ web/
├── PROGRESS.md             # phase state (four sections)
├── ACCEPTANCE.sha256       # acceptance command ledger
├── ERRORS.md               # rework triples
├── TODO.md                 # open decisions (for humans)
├── LICENSE                 # MIT
└── NOTICE                  # third-party dependencies and assets
```

---

## 12. Performance

Test environment: Mac Studio M5 Max / 128 GB / macOS 15.

Method: `cargo bench` plus a local 100 Mbps link.

| Metric | Target | Baseline (HMCL) |
|---|---|---|
| Cold start to main window | < 800 ms | ~1.2 s (JVM startup) |
| 1.20.1 asset download (100 Mbps) | < 60 s | ~90 s (single-threaded) |
| Instance list render (100 instances) | < 16 ms | n/a |
| Peak memory (idle) | < 80 MB | ~350 MB (JVM) |

**Bottleneck**: downloads are bounded by CDN bandwidth; Flutter Web first paint is bounded by CanvasKit loading (~2 MB).

**Tuning**: set `download.mirror` in mainland China; split the root directory beyond 100 instances.

> These are targets. `PROGRESS.md` still lists M7-06 (performance baseline) as a manual item; do not present them as measurements.

---

## 13. Security and Privacy

**Data collection**: none. No telemetry, no analytics, no crash reporting.

**Data storage**: entirely local under `<root>/`. Account data (if enabled) is encrypted in `<root>/accounts/` with keys in the system keychain.

**Transport encryption**: all downloads over HTTPS. RCON listens on `127.1.0.0` only by default.

**Permission model**: each AI-layer action requires individual authorization (R-TAP-07); grants persist and can be revoked wholesale.

**AI egress boundary** (R-TAP-07a):

| Content | Default | Can be disabled |
|---|---|---|
| Log excerpts | sent (required for diagnosis) | yes; then only local rules work |
| Instance config (version / loader / memory) | sent | yes |
| Installed mod list (name + version) | sent | yes |
| Username inside file paths | **replaced with `<user>`** | no |
| Private IPs / server addresses | **replaced with `<server>`** | no |
| Account tokens / UUIDs | **never sent** | no |
| Save data / chat logs | **never sent** | no |

Redaction runs inside `AiBackend::infer` rather than at each call site. With a local inference endpoint, none of the above leaves the machine.

**Known risks**:
- Mod JARs are arbitrary code, executed on launch. This project checks dependencies, not sandboxes.
- The remote protocol has no authentication by default (loopback only); exposing it publicly requires TLS and auth of your own.
- **Prompt injection against the AI layer**: crash logs and mod descriptions are both attack surfaces. Mitigations are "Forbidden-tier tools never enter the model-visible list + Confirm-tier actions must be rendered by the UI (the AI cannot draw its own confirmation dialog) + every tool parameter passes schema validation and path canonicalization". These three do not stop everything, but they bound the damage to "the user clicked confirm once by mistake". **Do not run the AI fully autonomous without human confirmation.**

**Reporting vulnerabilities**: <ntars@qq.com> (subject `[TapMC Security]`).

Security policy: see [SECURITY.md](./SECURITY.md).

---

## 14. Compatibility

| Dimension | Supported | Verification status |
|---|---|---|
| Windows | 10 / 11 (x64) | Rust / CLI and Flutter project landed; installer pending signing verification |
| macOS | 13+ (Apple Silicon / Intel) | Rust / CLI and Flutter project landed; local `xcode-select` points to CommandLineTools, so `build macos` awaits Xcode |
| Linux | glibc 2.31+ (x64 / arm64) | Rust / CLI and Flutter project landed; desktop runtime awaits target environment |
| Android | 8.0+ (arm64-v8a) | Flutter project present; JVM / GL4ES / EGL / input injection await NDK and device testing, ≤1.16.5 only |
| iOS | 16+ | Flutter project present; remote end-to-end awaits target environment |
| Web | Chrome 100+ / Safari 16+ | `flutter build web --release` passes; remote end-to-end awaits verification |
| HarmonyOS | 4.0+ | `dist` target exists; device verification pending |
| Java | 8 / 11 / 17 / 21 | Temurin 21 downloaded and executed `java -version` |
| Minecraft | 1.7.10 – 1.20.x (desktop) · ≤1.16.5 (Android) | 1.20.1 vanilla / Fabric / Quilt / Forge / NeoForge / Legacy Fabric / OptiFine bootstrap and 1.12.2 Forge / LiteLoader verified |

**Explicitly unsupported**: Windows 32-bit, Android x86, Bedrock Edition, native rendering for 1.17+ on Android.

---

## 15. Known Issues and Limitations

**Known issues**

| Issue | Impact | Workaround | Tracking |
|---|---|---|---|
| `xcode-select` points to CommandLineTools | macOS / iOS builds | Install and launch Xcode once, or set `DEVELOPER_DIR` | [TODO.md](./TODO.md) |
| M2-08 CurseForge path with a key is unverified | CurseForge mod source | Use Modrinth, or follow the no-key application guidance | [TODO.md](./TODO.md) |
| M4 JVM / GL4ES / EGL / input injection await NDK and device testing | Android native launch | Treat desktop as the current verification path | [PROGRESS.md](./PROGRESS.md) |
| M5 datapack / script / full-mod / takeover / companion tools await target environment | Advanced AI | Use landed redaction, grants, log slicing and local crash rules | [PROGRESS.md](./PROGRESS.md) |
| M7 signing / release / performance baseline await manual work and certificates | Distribution | Use `cargo xtask dist` artefacts for local verification | [TODO.md](./TODO.md) |

**Current limitation**: `1.0.0` has a working desktop core loop and Flutter seven-pane UI; mobile launch, advanced AI tools, end-to-end remote control and signed release still require target environments or manual verification.

---

## 16. Changelog

Versions follow Semantic Versioning and the Keep a Changelog structure. Current version: `1.0.0`.

Full records: [PROGRESS.md](./PROGRESS.md) (per-card ledger) and [`ERRORS.md`](./ERRORS.md) (defect log).

---

## 17. Future Roadmap

> The items below are plans, not delivery commitments; actual scope and timing follow release records.

| Item | Status | Target version |
|---|---|---|
| M0 baseline: repo reset, gates established | Done | `1.0.0` |
| M1 core domain: launch a vanilla instance | Done | `1.0.0` |
| M2 download and mods: loaders, dependencies and sources | Mostly done; CurseForge with key pending | `0.0.2` |
| M3 Flutter seven-pane UI, accounts, settings, AI FFI | Done | `0.0.3` |
| M4 mobile runtime and touch interaction | UI / FFI landed; NDK and device items pending | `0.0.4` |
| M5 six AI capabilities | Redaction / grants / crash rules landed; tools and companion await environment | `0.0.5` |
| M6 remote protocol and three clients | Protocol and pairing codes landed; end-to-end awaits environment | `0.0.6` |
| M7 release operations | `dist` / update / crash package landed; signing / release / baseline await manual work | `0.0.7` |

---

## 18. Contributing

- Environment setup: see [Chapter 6](#6-installation)
- Branch model: branch `feat/<scope>` or `fix/<scope>` from `main`; trunk merges via PR only
- Commit convention: Conventional Commits (`feat:` / `fix:` / `docs:` / `refactor:` / `test:`)
- PR requirements: single-purpose change, `cargo test` and `flutter test` green, `cargo clippy` with 0 warnings
- Code of conduct: see [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)
- Issue templates: see [.github/ISSUE_TEMPLATE/](./.github/ISSUE_TEMPLATE/)

**Development manual**: `/Users/ntars/Temp/开发手册/TapMC-开发手册.md` (single source of truth, not mirrored in the repo)

---

## 19. License

Copyright © 2026 Ntarstudio. Licensed under the MIT License.

This project is licensed under the **MIT License**; see [LICENSE](./LICENSE). It applies uniformly to all source code, documentation and build scripts.

---

## 20. NOTICE Compliance Statement

This project uses third-party Rust crates and Flutter packages; license and copyright summaries are in [THIRD-PARTY.md](./THIRD-PARTY.md). This section does not replace that file.

**Minecraft**: this project is not affiliated with, sponsored by or endorsed by Mojang Studios or Microsoft. Minecraft is their trademark. Game files downloaded through this project remain subject to the Mojang EULA.

---

<sub>Ntarstudio · ©2026 Ntarstudio. Licensed under the MIT License.</sub>

---

## Related Files

- Progress: [`PROGRESS.md`](./PROGRESS.md) · To-do: [`TODO.md`](./TODO.md)
- Error and correction log: [`ERRORS.md`](./ERRORS.md)
- Security policy (seven high-risk categories: download verification, path traversal, credential handling and more): [`SECURITY.md`](./SECURITY.md)
- Code of conduct: [`CODE_OF_CONDUCT.md`](./CODE_OF_CONDUCT.md)
- Third-party components and trademark notice: [`THIRD-PARTY.md`](./THIRD-PARTY.md)
- Chinese version: [`README.md`](./README.md)
