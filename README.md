# ICEPEAR

![Rust](https://img.shields.io/badge/Rust-100%25_Workspace-000000?logo=rust)
![Dioxus Mobile](https://img.shields.io/badge/Dioxus_Mobile-0.7-38BDF8)
![Axum](https://img.shields.io/badge/Backend-Axum_%2B_SQLx-1E3A8A)
![PostgreSQL](https://img.shields.io/badge/Database-PostgreSQL-336791?logo=postgresql&logoColor=white)
![Android](https://img.shields.io/badge/Android-API_26--35_(ARM64)-3DDC84?logo=android&logoColor=white)
![Tests](https://img.shields.io/badge/Workspace_Tests-75%2F75_Passing-16A34A)

ICEPEAR is a personal, single-user mobile application for IELTS Academic preparation.
The project uses a 100% Rust workspace for the Android mobile client, HTTP backend, objective grading engine, and A4 PDF exporter.

> **Documentation Standard:** This document follows ASD-STE100 (Simplified Technical English) rules for clarity and precision.

---

## System Architecture

```mermaid
flowchart LR
    Mobile["Dioxus Mobile APK\n(crates/mobile)"]
    Backend["Axum REST API\n(crates/backend)"]
    Shared["Domain & Grader\n(crates/shared)"]
    Pdf["A4 PDF Exporter\n(crates/nlp-scorer)"]
    DB[("PostgreSQL\n4 Tables")]
    Data[("Question Bank JSON\n48 Suites / 1,311 Items")]
    Media["Google Drive Media\nAudio & Images"]

    Mobile -->|"HTTPS / REST + Bearer Token"| Backend
    Mobile -.->|"Offline Preview & Local PDF"| Pdf
    Backend --> Shared
    Backend --> Pdf
    Backend --> DB
    Backend --> Data
    Backend -->|"HTTP 206 Range Proxy"| Media
```

---

## Core Capabilities

- **Listening Practice:** Plays audio through a sticky player with seek controls, playback speed selection (`0.85x` to `1.25x`), and 40-question navigation.
- **Reading Practice:** Shows passages in serif typography with adjustable text size and `Passage`, `Questions`, and `Split` view modes.
- **Writing Practice & A4 PDF Export:** Records Task 1 and Task 2 essays with a countdown timer and live word count. Exports an A4 PDF with the prompt, passage, stimulus image, essay text, and a 4-criterion rubric sheet for an AI tool or mentor.
- **Objective Auto-Grader:** Grades all 11 IELTS widget types with case-insensitive matching, multi-blank parsing, order-independent pairs, and official Band Score tables (`0` to `40`).
- **Single-User Security:** Protects API routes with Argon2id password hashes and HMAC-SHA256 Bearer tokens. Removes all answer keys from public suite responses.
- **Media Streaming Proxy:** Streams 64 Listening audio files and 23 images through `/api/media/{drive_id}` with HTTP `200`, `206`, and `416` byte-range support and optional local disk cache.

---

## Workspace Structure

| Path | Role |
| --- | --- |
| [`crates/shared`](crates/shared) | Shared IELTS data models, dataset loader, objective auto-grader, Band Score tables, and redacted API DTOs. |
| [`crates/backend`](crates/backend) | Axum and SQLx PostgreSQL backend, SQL migrations, Argon2id owner seeder, Bearer authentication, media proxy, and REST endpoints. |
| [`crates/nlp-scorer`](crates/nlp-scorer) | Pure-Rust A4 PDF 1.7 exporter that embeds prompts, passages, PNG/JPEG/WebP stimulus images, essays, and rubric tables. |
| [`crates/mobile`](crates/mobile) | Dioxus Mobile (`0.7`) Android client with 11 IELTS question widgets, Boreas mascot states, HTTP client, and offline preview fallback. |
| [`data/generated/question-bank.normalized.json`](data/generated/question-bank.normalized.json) | Normalized Cambridge 16-19 IELTS Academic question bank (48 suites, 143 sections, 288 groups, 806 items, 1,311 questions). |
| [`icon/GSM.md`](icon/GSM.md) | Graphic Standard Manual with WCAG AA color tokens and Boreas mascot usage rules. |
| [`releases/ICEPEAR-android-arm64.apk`](releases/ICEPEAR-android-arm64.apk) | 100% offline release-built, 16 KB aligned, v2/v3-signed ARM64 (`arm64-v8a`) Android APK (`79 MB`, `com.icepear.ielts`). |

---

## Dataset Scope and Handled Edge Cases

The question bank includes Cambridge IELTS Academic Books 16 through 19:

- **Listening:** 16 suites (4 parts, 40 questions per suite).
- **Reading:** 16 suites (3 passages, 40 questions per suite).
- **Writing:** 16 suites (Task 1 and Task 2).

The application explicitly handles three known dataset edge cases:

1. **Suite Sort Order:** In Cambridge 18, `C18_T2_*` appears before `C18_T1_*` in the JSON file. The loader always sorts suites by `(book_number, test_number, domain)`.
2. **Single-Task Writing Suite:** `C18_T1_W` contains only Task 1 (`C18_T1_W_T1`). Both the backend and mobile UI handle single-section Writing suites safely.
3. **Incomplete Question Data:** Items in `C18_T3_R_P3_G1` (questions 27 to 30) have `dataIncomplete: true`. The UI shows `warningMessage` and gives fallback `A` to `D` choices.

---

## Prerequisites

Install these tools before you build or run the workspace:

- **Rust toolchain:** `rustup` with stable `rustc`, `cargo`, `clippy`, and `rustfmt`.
- **PostgreSQL:** Version 14 or newer for the backend database.
- **Linux desktop build libraries** (for host checks and tests): `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libxdo-dev`.
- **Android build tools** (only to rebuild the APK):
  - Android SDK (`platforms/android-35`, `build-tools/36.0.0`, NDK `28.x`)
  - OpenJDK (`JAVA_HOME` set)
  - Rust target `aarch64-linux-android`
  - Dioxus CLI (`dx 0.7.x`)

---

## Quick Start

### 1. Configure Environment Variables

Copy the template environment file and set your local values.

```bash
cp .env.example .env
```

Edit `.env` and set a strong `OWNER_PASSWORD` and `AUTH_SECRET`.

### 2. Start the Backend Server

Create the PostgreSQL database, then start the backend crate.

```bash
createdb icepear
cargo run -p backend
```

On startup, the backend runs SQL migrations, seeds the single-user owner account, loads the read-only question bank, and listens on `http://0.0.0.0:8080`.

Check the service status:

```bash
curl http://localhost:8080/health
```

### 3. Install the Prebuilt Android APK

Connect an ARM64 Android device with USB debugging enabled, then run `adb install`.

```bash
adb install releases/ICEPEAR-android-arm64.apk
```

Open **ICEPEAR** on the device to practice all 48 Cambridge 16-19 suites 100% offline with zero internet access.
The APK includes all embedded questions, 63 Opus Listening audio tracks, 20 images, local Band Score grading, and A4 PDF export.
You can also sign in to sync attempts with your backend server.

### 4. Rebuild the Android APK from Source

Add the Android target, set the SDK environment variables, and run `dx bundle`.

```bash
rustup target add aarch64-linux-android

export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/28.2.13676358"
export JAVA_HOME="$(dirname "$(dirname "$(readlink -f "$(which java)")")")"

cd crates/mobile
dx bundle --platform android --target aarch64-linux-android --package-types apk --release
```

Check the APK package metadata and signature with `aapt2` and `apksigner`:

```bash
"$ANDROID_HOME/build-tools/36.0.0/aapt2" dump badging \
  target/dx/mobile/release/android/app/app/build/outputs/apk/debug/app-debug.apk
"$ANDROID_HOME/build-tools/36.0.0/apksigner" verify \
  target/dx/mobile/release/android/app/app/build/outputs/apk/debug/app-debug.apk
```

---

## Environment Variables

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `DATABASE_URL` | Yes | — | PostgreSQL connection URI (`postgres://...` or `postgresql://...`). |
| `OWNER_NAME` | Yes | — | Display name for the seeded single-user owner account. |
| `OWNER_EMAIL` | Yes | — | Login email for the owner account (normalized to lowercase). |
| `OWNER_PASSWORD` | Yes | — | Initial owner password. The backend hashes this value with Argon2id on first start. |
| `OWNER_TARGET_BAND` | No | `7.5` | Personal IELTS target Band Score (`0.0` to `9.0`). |
| `HOST` | No | `0.0.0.0` | TCP bind host for the Axum server. |
| `PORT` | No | `8080` | TCP bind port for the Axum server. |
| `AUTH_SECRET` | No | Ephemeral random key | HMAC-SHA256 signing secret for Bearer tokens. Set a fixed secret in production. |
| `DATASET_PATH` | No | `data/generated/question-bank.normalized.json` | Path to the normalized IELTS question bank file. |
| `MEDIA_CACHE_DIR` | No | Disabled | Optional directory path to cache proxied audio and image bytes on disk. |

---

## REST API Reference

All `/api/v1/*` routes except `/api/v1/auth/login` need an `Authorization: Bearer <token>` header.

| Method | Path | Auth | Purpose |
| --- | --- | --- | --- |
| `GET` | `/health` | No | Returns backend health status. |
| `POST` | `/api/v1/auth/login` | No | Authenticates the owner account and returns a signed Bearer token. |
| `GET` | `/api/v1/auth/me` | Yes | Returns the authenticated owner profile. |
| `GET` | `/api/v1/suites` | Yes | Lists sorted Cambridge 16-19 suite summaries (supports `book` and `domain` filters). |
| `GET` | `/api/v1/suites/{test_key}` | Yes | Returns a redacted `PublicSuite` without answer keys. |
| `GET` | `/api/media/{drive_id}?kind=audio\|image` | No | Proxies Listening audio or visual assets with HTTP `206` byte-range support. |
| `POST` | `/api/v1/attempts` | Yes | Starts a new Listening or Reading exam attempt. |
| `POST` | `/api/v1/attempts/{attempt_id}/submit` | Yes | Grades objective answers in one transaction and returns the Band Score and question review. |
| `POST` | `/api/v1/writing/submit` | Yes | Saves a Writing Task 1 or Task 2 essay submission. |
| `GET` | `/api/v1/writing/submissions/{submission_id}` | Yes | Returns Writing submission metadata and export status. |
| `GET` | `/api/v1/writing/submissions/{submission_id}/pdf` | Yes | Exports an A4 PDF (`application/pdf`) with prompt, passage, stimulus image, essay, and rubric sheet. |

---

## Testing and Quality Checks

Run all workspace checks and tests before you commit changes:

```bash
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
```

Current test summary (**75 passing tests**):

| Crate | Tests | Coverage |
| --- | --- | --- |
| `shared` | 18 | Full dataset schema check, Cambridge 18 sort order, edge cases, Band tables, 40/40 grading across all 32 objective suites, API DTOs. |
| `backend` | 18 | Config validation, Argon2id hashing, SQL migrations, Bearer auth, suites redaction, HTTP `206`/`416` media proxy, objective grading, Writing PDF API. |
| `nlp-scorer` | 5 | A4 PDF 1.7 structure, multi-page essay pagination, PNG/JPEG image XObject embedding, Unicode sanitization, disk export. |
| `mobile` | 34 | GSM tokens, Boreas mascot rules, all 11 question widgets, Listening/Reading/Writing/Result flows, HTTP client, Android manifest checks. |

---

## Visual Design System

The mobile interface follows the Graphic Standard Manual in [`icon/GSM.md`](icon/GSM.md):

| Token | Hex | Role |
| --- | --- | --- |
| Frost White | `#F8FAFC` | Primary surface background |
| Glacier Blue | `#38BDF8` | Primary interactive accent |
| Oxford Navy | `#1E3A8A` | Brand anchor and primary text |
| Amber Gold | `#F59E0B` | Primary CTA and Band `8.0+` highlight |
| Slate Charcoal | `#334155` | Secondary text and dark outlines |

Mascot constraints for **Boreas**:
- Keep at least `15%` clear space around the mascot container.
- Use a minimum display size of `32x32 px` and switch to the head-only badge below `48x48 px`.
- Keep the circular glasses visible in all five emotional states (`IdleWelcome`, `Listening`, `Speaking`, `SupportiveThinking`, `Celebration`).

---

## Scope and License

ICEPEAR is a personal, single-user, non-commercial study project. Do not distribute copyrighted Cambridge IELTS test files publicly.
